use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};
use solana_program::{instruction::Instruction, program::invoke_signed};

#[program]
pub mod jupiter_arbitrage {
    use super::*;

    pub fn execute_swap(
        ctx: Context<ExecuteSwap>,
        amount_in: u64,
        min_amount_out: u64,
        swap_data: Vec<u8>,
    ) -> Result<()> {
        let fee_bps = ctx.accounts.config.fee_bps;
        let fee_amount = amount_in
            .checked_mul(fee_bps as u64)
            .unwrap()
            .checked_div(10_000)
            .unwrap();

        let amount_for_swap = amount_in.checked_sub(fee_amount).unwrap();

        // Снятие комиссии
        let cpi_ctx_fee = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.user_source_token.to_account_info(),
                to: ctx.accounts.fee_token_account.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        );
        token::transfer(cpi_ctx_fee, fee_amount)?;

        // Подготовка инструкции для Jupiter
        let ix = Instruction {
            program_id: ctx.accounts.jupiter_program.key(),
            accounts: ctx.remaining_accounts
                .iter()
                .map(|acc| solana_program::instruction::AccountMeta {
                    pubkey: acc.key(),
                    is_signer: acc.is_signer,
                    is_writable: acc.is_writable,
                })
                .collect(),
            data: swap_data,
        };

        invoke_signed(
            &ix,
            &ctx.remaining_accounts
                .iter()
                .map(|acc| acc.to_account_info())
                .collect::<Vec<_>>(),
            &[],
        )?;

        // Проверка результата свапа (если необходимо)
        // TODO: Проверить, что amount_out >= min_amount_out

        Ok(())
    }
}

#[derive(Accounts)]
pub struct ExecuteSwap<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(mut)]
    pub user_source_token: Account<'info, TokenAccount>,

    #[account(mut)]
    pub fee_token_account: Account<'info, TokenAccount>,

    #[account(mut)]
    pub config: Account<'info, SwapConfig>,

    pub jupiter_program: AccountInfo<'info>,

    pub token_program: Program<'info, Token>,
}

#[account]
pub struct SwapConfig {
    pub fee_bps: u16,
    pub admin: Pubkey,
}
