// Структура смарт-контракта для атомарных мультихоп свопов на Solana
// -------------------------------------------------------------------

// Cargo.toml
[package]
name = "multihop_swap"
version = "0.1.0"
description = "Атомарный мультихоп арбитраж смарт-контракт для Solana"
edition = "2021"

[lib]
crate-type = ["cdylib", "lib"]

[features]
no-entrypoint = []
no-idl = []
cpi = ["no-entrypoint"]
default = []

[dependencies]
anchor-lang = "0.28.0"
anchor-spl = "0.28.0"
solana-program = "1.16.0"
spl-token = { version = "4.0.0", features = ["no-entrypoint"] }

# Зависимости для интеграции с DEX-протоколами
raydium-contract-instructions = { git = "https://github.com/raydium-io/raydium-contract-instructions", branch = "master" }
# Для других DEX потребуются либо их официальные библиотеки, либо реализация CPI самостоятельно

[dev-dependencies]
solana-program-test = "1.16.0"
solana-sdk = "1.16.0"

// lib.rs - основной файл смарт-контракта
use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer, Mint};
use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint::ProgramResult,
    program::{invoke, invoke_signed},
    pubkey::Pubkey,
    system_instruction,
};

declare_id!("111111111111111111111111111111111111111111111111");

/// Главный модуль программы
#[program]
pub mod multihop_swap {
    use super::*;

    /// Инициализирует настройки программы 
    pub fn initialize(
        ctx: Context<Initialize>,
        fee_bps: u16,
    ) -> Result<()> {
        let settings = &mut ctx.accounts.settings;
        settings.owner = ctx.accounts.owner.key();
        settings.fee_bps = fee_bps;
        
        Ok(())
    }

    /// Обновляет настройки программы (только владелец)
    pub fn update_settings(
        ctx: Context<UpdateSettings>,
        fee_bps: u16,
    ) -> Result<()> {
        let settings = &mut ctx.accounts.settings;
        
        require!(
            ctx.accounts.owner.key() == settings.owner,
            SwapError::Unauthorized
        );
        
        settings.fee_bps = fee_bps;
        
        Ok(())
    }

    /// Главная функция для выполнения мультихоп арбитража
    pub fn execute_multihop_swap(
        ctx: Context<ExecuteMultihopSwap>,
        path: Vec<SwapInstruction>,
        route_params: RouteParameters,
    ) -> Result<()> {
        // Проверка дедлайна
        let clock = Clock::get()?;
        require!(
            clock.unix_timestamp <= route_params.deadline,
            SwapError::DeadlineExceeded
        );

        // Проверяем кэш цен
        let price_cache = &ctx.accounts.price_cache;
        require!(
            price_cache.is_valid(clock.unix_timestamp),
            SwapError::InvalidPriceData
        );

        let user = &ctx.accounts.user;
        let token_program = &ctx.accounts.token_program;
        let accounts_iter = &mut ctx.remaining_accounts.iter();
        
        require!(!path.is_empty(), SwapError::EmptySwapPath);
        
        let input_token_account: Account<TokenAccount> = Account::try_from(&input_token_account)?;
        let initial_balance = input_token_account.amount;
        
        // Последовательно выполняем все свопы
        for swap_instruction in path.iter() {
            match swap_instruction.dex_type {
                DexType::JupiterAggregator => execute_jupiter_swap(accounts_iter, swap_instruction)?,
                DexType::RaydiumAMM => execute_raydium_amm_swap(accounts_iter, swap_instruction)?,
                DexType::RaydiumCPMM => execute_raydium_cpmm_swap(accounts_iter, swap_instruction)?,
                DexType::RaydiumCLMM => execute_raydium_clmm_swap(accounts_iter, swap_instruction)?,
                DexType::MeteoraLMM => execute_meteora_lmm_swap(accounts_iter, swap_instruction)?,
            }

            // Проверяем проскальзывание после каждого свопа
            check_slippage(
                swap_instruction.min_token_out_amount,
                get_token_balance(&ctx.accounts.user_token_account)?,
                route_params.slippage_tolerance,
            )?;
        }
        
        // Получаем конечный баланс
        let output_token_account = next_account_info(accounts_iter)?;
        let final_balance = token::accessor::amount(output_token_account)?;
        
        // Проверяем прибыльность
        let profit = final_balance.checked_sub(initial_balance)
            .ok_or(SwapError::ArithmeticError)?;
            
        let profit_usd = calculate_profit_in_usd(
            profit,
            &ctx.accounts.price_cache,
            &ctx.accounts.user_token_account.mint
        )?;

        require!(
            profit_usd >= route_params.min_profit_usd,
            SwapError::InsufficientProfit
        );

        // Обработка комиссий и рефералов
        if let Some(referrer) = route_params.referrer {
            process_referral_fee(ctx, referrer, profit)?;
        }

        emit!(SwapExecuted {
            path_length: path.len() as u8,
            profit_usd,
            timestamp: clock.unix_timestamp,
        });
        
        msg!("Арбитражный свап выполнен успешно! Прибыль: {} USD", profit_usd);
        
        Ok(())
    }
}

/// Структуры для определения аккаунтов в инструкциях
#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(
        init,
        payer = owner,
        space = 8 + Settings::LEN
    )]
    pub settings: Account<'info, Settings>,
    
    #[account(mut)]
    pub owner: Signer<'info>,
    
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UpdateSettings<'info> {
    #[account(mut)]
    pub settings: Account<'info, Settings>,
    
    #[account(mut)]
    pub owner: Signer<'info>,
}

#[derive(Accounts)]
pub struct ExecuteMultihopSwap<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    
    #[account()]
    pub settings: Account<'info, Settings>,
    
    // Общие программы, которые будут использованы во всех свопах 
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
    
    // Остальные аккаунты передаются в remaining_accounts и обрабатываются
    // в зависимости от типа свопа
}

/// Настройки программы
#[account]
#[derive(Default)]
pub struct Settings {
    pub owner: Pubkey,
    pub fee_bps: u16,
    pub is_executing: bool,
    pub paused: bool,  // Флаг экстренной остановки
}

impl Settings {
    pub const LEN: usize = 32 + 2 + 1; // Размер структуры в байтах
}

/// Перечисление типов DEX для свопов
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub enum DexType {
    JupiterAggregator,
    RaydiumAMM,
    RaydiumCPMM,
    RaydiumCLMM,
    MeteoraLMM,
}

/// Структура для описания одного свопа в мультихоп цепочке
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct SwapInstruction {
    pub dex_type: DexType,
    pub instruction_data: [u8; 32],
    pub token_in_amount: u64,
    pub min_token_out_amount: u64,
}

/// Структура для маршрутных параметров
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct RouteParameters {
    pub slippage_tolerance: u16,  // В базисных пунктах (например, 50 = 0.5%)
    pub deadline: i64,            // Unix timestamp
    pub min_profit_usd: u64,     // Минимальный профит в USD (в decimal)
    pub referrer: Option<Pubkey>, // Опциональный рефералльный адрес
}

/// Кэш цен токенов
#[account]
pub struct PriceCache {
    pub last_update: i64,
    pub prices: Vec<TokenPrice>,
    pub validity_period: i64,  // Период валидности кэша в секундах
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct TokenPrice {
    pub mint: Pubkey,
    pub usd_price: u64,  // Цена в USD с 9 десятичными знаками
    pub confidence: u16, // Уверенность в цене в базисных пунктах
}

impl PriceCache {
    pub fn is_valid(&self, current_timestamp: i64) -> bool {
        current_timestamp - self.last_update <= self.validity_period
    }
}

/// События для мониторинга
#[event]
pub struct SwapExecuted {
    pub path_length: u8,
    pub profit_usd: u64,
    pub timestamp: i64,
}

#[event]
pub struct SlippageExceeded {
    pub expected_amount: u64,
    pub actual_amount: u64,
    pub dex_type: DexType,
}

#[event]
pub struct SwapDetails {
    pub timestamp: i64,
    pub path: Vec<DexType>,
    pub amounts_in: Vec<u64>,
    pub amounts_out: Vec<u64>,
    pub total_fee_paid: u64,
}

/// Функции для выполнения свопов через разные протоколы
/// Эти функции вызывают соответствующие инструкции через CPI

fn execute_jupiter_swap<'a, 'b>(
    accounts_iter: &mut std::slice::Iter<'a, AccountInfo<'b>>,
    swap_instruction: &SwapInstruction,
) -> Result<()> {
    // Jupiter работает через IX, которую мы получаем извне, поэтому нам нужно
    // десериализовать ее и выполнить через CPI
    
    // В данном контексте мы просто перенаправляем инструкцию на программу Jupiter
    // и передаем все необходимые аккаунты, которые предоставляются через remaining_accounts
    
    let program_id = next_account_info(accounts_iter)?;
    
    // Собираем все аккаунты для инструкции Jupiter
    let mut jupiter_accounts = Vec::new();
    
    // Число аккаунтов должно быть закодировано в начале инструкции
    let accounts_count = u8::from_le_bytes([swap_instruction.instruction_data[0]]) as usize;
    
    for _ in 0..accounts_count {
        jupiter_accounts.push(next_account_info(accounts_iter)?);
    }
    
    // Получаем данные инструкции без счетчика аккаунтов
    let instruction_data = swap_instruction.instruction_data[1..].to_vec();
    
    // Вызываем Jupiter через CPI
    invoke(
        &solana_program::instruction::Instruction {
            program_id: program_id.key(),
            accounts: jupiter_accounts.iter().map(|a| 
                solana_program::instruction::AccountMeta {
                    pubkey: *a.key,
                    is_signer: a.is_signer,
                    is_writable: a.is_writable,
                }
            ).collect(),
            data: instruction_data,
        },
        jupiter_accounts.as_slice(),
    )?;
    
    Ok(())
}

fn execute_raydium_amm_swap<'a, 'b>(
    accounts_iter: &mut std::slice::Iter<'a, AccountInfo<'b>>,
    swap_instruction: &SwapInstruction,
) -> Result<()> {
    // Получаем необходимые аккаунты для Raydium AMM свопа
    let raydium_program = next_account_info(accounts_iter)?;
    let amm_id = next_account_info(accounts_iter)?;
    let amm_authority = next_account_info(accounts_iter)?;
    let amm_open_orders = next_account_info(accounts_iter)?;
    let amm_target_orders = next_account_info(accounts_iter)?;
    let pool_coin_token_account = next_account_info(accounts_iter)?;
    let pool_pc_token_account = next_account_info(accounts_iter)?;
    let serum_program = next_account_info(accounts_iter)?;
    let serum_market = next_account_info(accounts_iter)?;
    let serum_bids = next_account_info(accounts_iter)?;
    let serum_asks = next_account_info(accounts_iter)?;
    let serum_event_queue = next_account_info(accounts_iter)?;
    let serum_coin_vault = next_account_info(accounts_iter)?;
    let serum_pc_vault = next_account_info(accounts_iter)?;
    let serum_vault_signer = next_account_info(accounts_iter)?;
    let user_source_token_account = next_account_info(accounts_iter)?;
    let user_destination_token_account = next_account_info(accounts_iter)?;
    let user_owner = next_account_info(accounts_iter)?;
    
    // Импортируем необходимые инструкции Raydium
    use raydium_contract_instructions::amm_instruction;
    
    // Формируем инструкцию для свопа через Raydium AMM
    let swap_instruction = amm_instruction::swap(
        raydium_program.key,
        amm_id.key,
        amm_authority.key,
        amm_open_orders.key,
        amm_target_orders.key,
        pool_coin_token_account.key,
        pool_pc_token_account.key,
        serum_program.key,
        serum_market.key,
        serum_bids.key,
        serum_asks.key,
        serum_event_queue.key,
        serum_coin_vault.key,
        serum_pc_vault.key,
        serum_vault_signer.key,
        user_source_token_account.key,
        user_destination_token_account.key,
        user_owner.key,
        swap_instruction.token_in_amount,
        swap_instruction.min_token_out_amount,
    );
    
    // Собираем аккаунты для CPI вызова
    let swap_accounts = [
        amm_id.clone(),
        amm_authority.clone(),
        amm_open_orders.clone(),
        amm_target_orders.clone(),
        pool_coin_token_account.clone(),
        pool_pc_token_account.clone(),
        serum_program.clone(),
        serum_market.clone(),
        serum_bids.clone(),
        serum_asks.clone(),
        serum_event_queue.clone(),
        serum_coin_vault.clone(),
        serum_pc_vault.clone(),
        serum_vault_signer.clone(),
        user_source_token_account.clone(),
        user_destination_token_account.clone(),
        user_owner.clone(),
    ];
    
    // Выполняем свап через CPI
    invoke(
        &swap_instruction,
        &swap_accounts,
    )?;
    
    Ok(())
}

fn execute_raydium_cpmm_swap<'a, 'b>(
    accounts_iter: &mut std::slice::Iter<'a, AccountInfo<'b>>,
    swap_instruction: &SwapInstruction,
) -> Result<()> {
    // Примечание: Raydium CPMM (Constant Product Market Maker) это новая версия AMM
    // Здесь будет реализация для взаимодействия с CPMM пулами Raydium
    
    // Получаем необходимые аккаунты
    let raydium_program = next_account_info(accounts_iter)?;
    let pool_id = next_account_info(accounts_iter)?;
    let pool_authority = next_account_info(accounts_iter)?;
    let token_a_vault = next_account_info(accounts_iter)?;
    let token_b_vault = next_account_info(accounts_iter)?;
    let user_source_token_account = next_account_info(accounts_iter)?;
    let user_destination_token_account = next_account_info(accounts_iter)?;
    let user_owner = next_account_info(accounts_iter)?;
    
    // Формируем инструкцию для свопа через Raydium CPMM
    // Примечание: конкретный формат инструкции зависит от API Raydium CPMM
    // Здесь приводится примерная структура
    
    let data = [
        // ID инструкции свопа для CPMM (зависит от Raydium API)
        0x01, 
        // Данные о количестве токена для свопа (сериализация u64)
        (swap_instruction.token_in_amount & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 8) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 16) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 24) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 32) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 40) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 48) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 56) & 0xFF) as u8,
        // Данные о минимальном количестве выходного токена
        (swap_instruction.min_token_out_amount & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 8) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 16) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 24) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 32) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 40) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 48) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 56) & 0xFF) as u8,
    ];
    
    // Собираем аккаунты для CPI вызова
    let swap_accounts = [
        pool_id.clone(),
        pool_authority.clone(),
        token_a_vault.clone(),
        token_b_vault.clone(),
        user_source_token_account.clone(),
        user_destination_token_account.clone(),
        user_owner.clone(),
    ];
    
    // Выполняем свап через CPI
    invoke(
        &solana_program::instruction::Instruction {
            program_id: raydium_program.key(),
            accounts: swap_accounts.iter().map(|a| 
                solana_program::instruction::AccountMeta {
                    pubkey: *a.key,
                    is_signer: a.is_signer,
                    is_writable: a.is_writable,
                }
            ).collect(),
            data: data.to_vec(),
        },
        &swap_accounts,
    )?;
    
    Ok(())
}

fn execute_raydium_clmm_swap<'a, 'b>(
    accounts_iter: &mut std::slice::Iter<'a, AccountInfo<'b>>,
    swap_instruction: &SwapInstruction,
) -> Result<()> {
    // Raydium CLMM (Concentrated Liquidity Market Maker) - это аналог UniswapV3
    // Здесь будет реализация для взаимодействия с CLMM пулами Raydium
    
    // Получаем необходимые аккаунты
    let clmm_program = next_account_info(accounts_iter)?;
    let pool_state = next_account_info(accounts_iter)?;
    let pool_authority = next_account_info(accounts_iter)?;
    let token_vault_a = next_account_info(accounts_iter)?;
    let token_vault_b = next_account_info(accounts_iter)?;
    let tick_array_0 = next_account_info(accounts_iter)?;
    let tick_array_1 = next_account_info(accounts_iter)?;
    let tick_array_2 = next_account_info(accounts_iter)?;
    let oracle = next_account_info(accounts_iter)?;
    let user_source_token_account = next_account_info(accounts_iter)?;
    let user_destination_token_account = next_account_info(accounts_iter)?;
    let user_owner = next_account_info(accounts_iter)?;
    
    // Формируем инструкцию для свопа через Raydium CLMM
    // Примечание: конкретный формат инструкции зависит от API Raydium CLMM
    
    let data = [
        // ID инструкции свопа для CLMM (зависит от Raydium API)
        0x02, 
        // Данные о количестве токена для свопа (сериализация u64)
        (swap_instruction.token_in_amount & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 8) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 16) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 24) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 32) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 40) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 48) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 56) & 0xFF) as u8,
        // Данные о минимальном количестве выходного токена
        (swap_instruction.min_token_out_amount & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 8) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 16) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 24) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 32) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 40) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 48) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 56) & 0xFF) as u8,
        // Другие параметры, специфичные для CLMM
        0x00, // a_to_b: bool (0 = false, 1 = true)
        0x00, // На будущее
    ];
    
    // Собираем аккаунты для CPI вызова
    let swap_accounts = [
        pool_state.clone(),
        pool_authority.clone(),
        token_vault_a.clone(),
        token_vault_b.clone(),
        tick_array_0.clone(),
        tick_array_1.clone(),
        tick_array_2.clone(),
        oracle.clone(),
        user_source_token_account.clone(),
        user_destination_token_account.clone(),
        user_owner.clone(),
    ];
    
    // Выполняем свап через CPI
    invoke(
        &solana_program::instruction::Instruction {
            program_id: clmm_program.key(),
            accounts: swap_accounts.iter().map(|a| 
                solana_program::instruction::AccountMeta {
                    pubkey: *a.key,
                    is_signer: a.is_signer,
                    is_writable: a.is_writable,
                }
            ).collect(),
            data: data.to_vec(),
        },
        &swap_accounts,
    )?;
    
    Ok(())
}

fn execute_meteora_lmm_swap<'a, 'b>(
    accounts_iter: &mut std::slice::Iter<'a, AccountInfo<'b>>,
    swap_instruction: &SwapInstruction,
) -> Result<()> {
    // Meteora DLMM (Dynamic Liquidity Market Maker)
    // Здесь будет реализация для взаимодействия с Meteora DLMM пулами
    
    // Получаем необходимые аккаунты
    let meteora_program = next_account_info(accounts_iter)?;
    let lbm_state = next_account_info(accounts_iter)?;
    let lbm_authority = next_account_info(accounts_iter)?;
    let token_vault_a = next_account_info(accounts_iter)?;
    let token_vault_b = next_account_info(accounts_iter)?;
    let bin_array_bitmap = next_account_info(accounts_iter)?;
    let bin_array = next_account_info(accounts_iter)?;
    let user_source_token_account = next_account_info(accounts_iter)?;
    let user_destination_token_account = next_account_info(accounts_iter)?;
    let user_owner = next_account_info(accounts_iter)?;
    
    // Формируем инструкцию для свопа через Meteora DLMM
    // Примечание: конкретный формат инструкции зависит от API Meteora
    
    let data = [
        // ID инструкции свопа для Meteora (зависит от Meteora API)
        0x03, 
        // Данные о количестве токена для свопа (сериализация u64)
        (swap_instruction.token_in_amount & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 8) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 16) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 24) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 32) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 40) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 48) & 0xFF) as u8,
        ((swap_instruction.token_in_amount >> 56) & 0xFF) as u8,
        // Данные о минимальном количестве выходного токена
        (swap_instruction.min_token_out_amount & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 8) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 16) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 24) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 32) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 40) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 48) & 0xFF) as u8,
        ((swap_instruction.min_token_out_amount >> 56) & 0xFF) as u8,
        // Другие параметры, специфичные для Meteora
        0x00, // a_to_b: bool (0 = false, 1 = true)
    ];
    
    // Собираем аккаунты для CPI вызова
    let swap_accounts = [
        lbm_state.clone(),
        lbm_authority.clone(),
        token_vault_a.clone(),
        token_vault_b.clone(),
        bin_array_bitmap.clone(),
        bin_array.clone(),
        user_source_token_account.clone(),
        user_destination_token_account.clone(),
        user_owner.clone(),
    ];
    
    // Выполняем свап через CPI
    invoke(
        &solana_program::instruction::Instruction {
            program_id: meteora_program.key(),
            accounts: swap_accounts.iter().map(|a| 
                solana_program::instruction::AccountMeta {
                    pubkey: *a.key,
                    is_signer: a.is_signer,
                    is_writable: a.is_writable,
                }
            ).collect(),
            data: data.to_vec(),
        },
        &swap_accounts,
    )?;
    
    Ok(())
}

// Нужно добавить проверку владения токенами перед свопом
fn check_token_ownership(account: &AccountInfo, owner: &Pubkey) -> Result<()> {
    require!(
        account.owner == owner,
        SwapError::Unauthorized
    );
    Ok(())
}

fn check_slippage(
    expected: u64,
    actual: u64,
    slippage_tolerance: u16
) -> Result<()> {
    let min_amount = expected.saturating_sub(
        expected.checked_mul(slippage_tolerance as u64)
            .ok_or(SwapError::ArithmeticError)?
            .checked_div(10000)
            .ok_or(SwapError::ArithmeticError)?
    );
    require!(
        actual >= min_amount,
        SwapError::SlippageExceeded
    );
    Ok(())
}

fn estimate_gas_cost(path: &[SwapInstruction]) -> Result<u64> {
    let base_cost = 20000;
    let per_swap_cost = 80000;
    
    Ok(base_cost + (per_swap_cost * path.len() as u64))
}

/// Ошибки программы
#[error_code]
pub enum SwapError {
    #[msg("Ошибка арифметической операции")]
    ArithmeticError,
    
    #[msg("Недостаточное количество выходного токена")]
    InsufficientOutputAmount,
    
    #[msg("Отсутствует путь для свопа")]
    EmptySwapPath,
    
    #[msg("Пользователь не авторизован для данного действия")]
    Unauthorized,
    
    #[msg("Превышен дедлайн для свопа")]
    DeadlineExceeded,
    
    #[msg("Недействительные данные о цене")]
    InvalidPriceData,
    
    #[msg("Недостаточный профит для арбитража")]
    InsufficientProfit,
    
    #[msg("Превышен лимит проскальзывания")]
    SlippageExceeded,
    
    #[msg("Недостаточная ликвидность в пуле")]
    InsufficientLiquidity,
    
    #[msg("Некорректный маршрут свопа")]
    InvalidSwapRoute,
    
    #[msg("Ошибка при выполнении CPI")]
    CPIError,
}
