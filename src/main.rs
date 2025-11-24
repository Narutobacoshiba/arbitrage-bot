use arbitrage_bot::{
    Address, ArbitrageExecutor, BlockchainClient, BotConfig, EventAnalyzer, EventHandler, EventListener, OrderListener, PoolInfo, PoolType, TokenInfo, create_shared_datastore, globals::ENV_CONFIG
};
use dotenv::dotenv;
use ethers::signers::{LocalWallet, Signer};
use sea_orm::Database;
use std::env;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();

    println!("=== Arbitrage Bot ===\n");

    let db = Database::connect(&ENV_CONFIG.database_url).await?;
    println!("✓ Database connected");
    println!();

    // TODO: Decrypt the private key - for now assuming plaintext
    let wallet: LocalWallet = encrypted_private_key
        .parse()
        .expect("Invalid private key format");

    println!("Step 8: Setting up order listener...");
    let temp_listener = EventListener::new(&config.wss).await?;
    let listener_shared = Arc::new(RwLock::new(temp_listener));

    let order_listener = Arc::new(
        OrderListener::new(&database_url, listener_shared.clone(), 5).await?
    );

    println!("✓ Order listener created (polling every 5 seconds)");
    println!();

    println!("Step 9: Starting order listener...");
    order_listener.clone().start().await;
    println!("✓ Order listener running and monitoring database");
    println!();

    // Wait a moment for initial orders to be loaded
    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;

    println!("Step 10: Setting up event listener with order info...");
    let mut listener = EventListener::new(&config.wss).await?;
    listener.set_order_listener(order_listener.clone());

    // Add all LP addresses from orders
    for order in &config.orders {
        for (_, lp_address, lp_version) in &order.main_lp_pairs {
            match lp_version.as_str() {
                "v2" => listener.add_v2_pool(*lp_address),
                "v3" => listener.add_v3_pool(*lp_address),
                "v4" => {
                    let pool_id = ethers::types::H256::from_slice(&lp_address.as_bytes()[..32]);
                    listener.add_v4_pool(pool_id);
                }
                _ => listener.add_v2_pool(*lp_address),
            }
        }
    }

    println!("✓ Event listener configured:");
    println!("    {} V2 pools", listener.v2_pools.len());
    println!("    {} V3 pools", listener.v3_pools.len());
    println!("    {} V4 pools", listener.v4_pools.len());
    println!();

    let (event_tx, event_rx) = mpsc::unbounded_channel();
    let (swap_tx, swap_rx) = mpsc::unbounded_channel();

    println!("Step 11: Starting event listener (WebSocket)...");
    listener.start_listening(event_tx).await?;
    println!("✓ Event listener running on '{}'", config.network_name);
    println!();

    println!("Step 12: Starting event analyzer...");
    let analyzer = EventAnalyzer::new(datastore.clone()).with_zero_amounts(true);
    analyzer.start_analyzing(event_rx, swap_tx).await;
    println!("✓ Event analyzer running with per-token thresholds");
    println!();

    println!("Step 13: Creating arbitrage executor...");
    // Use a dummy config for executor (it will use datastore)
    let executor_config = arbitrage_bot::arbitrage_executor::BotConfig {
        network_name: config.network_name.clone(),
        wss: config.wss.clone(),
        rpc: config.rpc.clone(),
        router_address: Address::zero(), // TODO: Add to database config
        simulator_address: Address::zero(), // TODO: Add to database config
        max_path_length: 3,
        pools: vec![],
        profit_tokens: vec![],
    };

    let executor = Arc::new(ArbitrageExecutor::new(
        executor_config,
        client.clone(),
        datastore.clone(),
        wallet,
    ));
    println!("✓ Executor created");
    println!();

    println!("Step 14: Starting event handler...");
    let handler = EventHandler::new(datastore.clone())
        .with_logging(true)
        .with_executor(executor);

    handler.start_handling(swap_rx).await;
    println!("✓ Event handler running with arbitrage executor");
    println!();

    println!("=== System Status ===");
    println!("✓ All components running:");
    println!("  - Order Listener (Database polling every 5s)");
    println!("  - Event Listener (WebSocket on '{}')", config.network_name);
    println!("  - Event Analyzer (Filtering)");
    println!("  - Event Handler (Arbitrage Logic)");
    println!();
    println!("Data Store:");
    println!("  - {} pools loaded", {
        let guard = datastore.read().await;
        guard.pools.len()
    });
    println!("  - {} tokens loaded", {
        let guard = datastore.read().await;
        guard.tokens.len()
    });
    println!();
    println!("Press Ctrl+C to stop\n");

    tokio::signal::ctrl_c().await?;
    println!("\n✓ Shutting down gracefully...");

    Ok(())
}
