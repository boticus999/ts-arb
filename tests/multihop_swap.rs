use {
    anchor_lang::prelude::*,
    anchor_spl::token::{self, Token},
    solana_program_test::*,
    solana_sdk::{signature::Keypair, signer::Signer},
};

#[tokio::test]
async fn test_multihop_swap() {
    let program = ProgramTest::new(
        "multihop_swap",
        id(),
        processor!(process_instruction),
    );

    let (mut banks_client, payer, recent_blockhash) = program.start().await;

    // Тест 1: Инициализация настроек
    let settings = Keypair::new();
    let fee_bps = 30; // 0.3%
    
    let ix = initialize(
        &id(),
        &settings.pubkey(),
        &payer.pubkey(),
        fee_bps,
    );

    let mut transaction = Transaction::new_with_payer(
        &[ix],
        Some(&payer.pubkey()),
    );
    transaction.sign(&[&payer, &settings], recent_blockhash);
    
    banks_client.process_transaction(transaction).await.unwrap();

    // Тест 2: Проверка маршрута свопов
    let route_params = RouteParameters {
        slippage_tolerance: 50, // 0.5%
        deadline: Clock::get().unwrap().unix_timestamp + 60,
        min_profit_usd: 1000000, // $1 с 6 десятичными
        referrer: None,
    };

    let swap_path = vec![
        SwapInstruction {
            dex_type: DexType::RaydiumAMM,
            instruction_data: vec![],
            token_in_amount: 1000000000,
            min_token_out_amount: 990000000,
        },
        SwapInstruction {
            dex_type: DexType::MeteoraLMM, 
            instruction_data: vec![],
            token_in_amount: 990000000,
            min_token_out_amount: 1010000000,
        },
    ];

    let ix = execute_multihop_swap(
        &id(),
        &payer.pubkey(),
        &settings.pubkey(),
        route_params,
        swap_path,
    );

    let mut transaction = Transaction::new_with_payer(
        &[ix],
        Some(&payer.pubkey()),
    );
    transaction.sign(&[&payer], recent_blockhash);
    
    banks_client.process_transaction(transaction).await.unwrap();
}