use crate::arbitrage_executor::{ArbitrageExecutor, ArbitrageResult};
use crate::event_types::*;
use crate::SharedDataStore;
use ethers::types::{Address, U256};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;
use chrono::Local;

pub type SwapEventCallback = Arc<dyn Fn(SwapEvent) + Send + Sync>;

pub struct EventHandler {
    callbacks: Vec<SwapEventCallback>,
    log_events: bool,
    executor: Option<Arc<ArbitrageExecutor>>,
    datastore: SharedDataStore,
}

impl EventHandler {
    pub fn new(datastore: SharedDataStore) -> Self {
        Self {
            callbacks: Vec::new(),
            log_events: true,
            executor: None,
            datastore,
        }
    }

    pub fn with_logging(mut self, enabled: bool) -> Self {
        self.log_events = enabled;
        self
    }

    pub fn with_executor(mut self, executor: Arc<ArbitrageExecutor>) -> Self {
        self.executor = Some(executor);
        self
    }

    pub fn add_callback<F>(mut self, callback: F) -> Self
    where
        F: Fn(SwapEvent) + Send + Sync + 'static,
    {
        self.callbacks.push(Arc::new(callback));
        self
    }

    pub async fn start_handling(self, mut swap_rx: mpsc::UnboundedReceiver<SwapEvent>) {
        tokio::spawn(async move {
            while let Some(event) = swap_rx.recv().await {
                if self.log_events {
                    println!("[EVENT] {}", event.description());
                }

                // Extract output token, pool address, and amount
                let (output_token, event_pool, output_amount) = self.extract_output_info(&event).await;

                if output_token != Address::zero() && output_amount > U256::zero() {
                    // Find and execute arbitrage
                    if let Some(ref executor) = self.executor {
                        let executor_clone = executor.clone();
                        tokio::spawn(async move {
                            let result_opt = {
                                let arb_result = executor_clone
                                    .find_and_execute_best_cycle(output_token, event_pool, output_amount)
                                    .await;

                                // Extract the result value and drop the error immediately
                                match arb_result {
                                    Ok(opt) => opt,
                                    Err(e) => {
                                        println!("[ERROR] Arbitrage execution failed: {}", e);
                                        None
                                    }
                                }
                            }; // arb_result is dropped here

                            if let Some(result) = result_opt {
                                println!("[SUCCESS] ===================================");
                                println!("[SUCCESS] Arbitrage executed successfully!");
                                println!("[SUCCESS] Profit token: {:?}", result.profit_token);
                                println!("[SUCCESS] Event pool: {:?}", result.event_pool);
                                println!("[SUCCESS] Event amount out: {} wei", result.event_amount_out);
                                println!("[SUCCESS] Arbitrage amount in: {} wei", result.arbitrage_amount_in);
                                println!("[SUCCESS] Arbitrage pools: {:?}", result.arbitrage_pools);
                                println!("[SUCCESS] Estimated profit: {} wei", result.estimated_profit);
                                if let Some(ref tx_hash) = result.tx_hash {
                                    println!("[SUCCESS] Transaction hash: {}", tx_hash);
                                }
                                println!("[SUCCESS] ===================================");

                                // Log to file
                                Self::log_profit_to_file(&result).await;
                            }
                        });
                    }
                }

                // Execute callbacks
                for callback in &self.callbacks {
                    callback(event.clone());
                }
            }
        });
    }

    async fn extract_output_info(&self, event: &SwapEvent) -> (Address, Address, U256) {
        let datastore = self.datastore.read().await;

        match event {
            SwapEvent::V2(v2) => {
                if let Some(pool) = datastore.get_pool(&v2.pool_address) {
                    // Check which token is output
                    if v2.amount0_out > U256::zero() {
                        // Check if token0 is a profit token
                        if datastore.get_token(&pool.token0).is_some() {
                            return (pool.token0, v2.pool_address, v2.amount0_out);
                        }
                    }
                    if v2.amount1_out > U256::zero() {
                        // Check if token1 is a profit token
                        if datastore.get_token(&pool.token1).is_some() {
                            return (pool.token1, v2.pool_address, v2.amount1_out);
                        }
                    }
                }
            }
            SwapEvent::V3(v3) => {
                if let Some(pool) = datastore.get_pool(&v3.pool_address) {
                    // Negative amount means output in V3
                    if v3.amount0.is_negative() {
                        let amount_out = v3.amount0.overflowing_neg().0.into_raw();
                        if datastore.get_token(&pool.token0).is_some() {
                            return (pool.token0, v3.pool_address, amount_out);
                        }
                    }
                    if v3.amount1.is_negative() {
                        let amount_out = v3.amount1.overflowing_neg().0.into_raw();
                        if datastore.get_token(&pool.token1).is_some() {
                            return (pool.token1, v3.pool_address, amount_out);
                        }
                    }
                }
            }
            SwapEvent::V4(_) => {
                // V4 not fully implemented yet
            }
        }

        (Address::zero(), Address::zero(), U256::zero())
    }

    async fn log_profit_to_file(result: &ArbitrageResult) {
        let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f");

        let log_entry = format!(
            "{} | Profit Token: {:?} | Event Pool: {:?} | Arbitrage Path: {:?} | Profit: {} wei | TX Hash: {}\n",
            timestamp,
            result.profit_token,
            result.event_pool,
            result.arbitrage_pools,
            result.estimated_profit,
            result.tx_hash.as_ref().unwrap_or(&"pending".to_string())
        );

        match OpenOptions::new()
            .create(true)
            .append(true)
            .open("arbitrage_profits.log")
            .await
        {
            Ok(mut file) => {
                if let Err(e) = file.write_all(log_entry.as_bytes()).await {
                    eprintln!("[ERROR] Failed to write to log file: {}", e);
                }
            }
            Err(e) => {
                eprintln!("[ERROR] Failed to open log file: {}", e);
            }
        }
    }
}

impl Default for EventHandler {
    fn default() -> Self {
        use crate::create_shared_datastore;
        Self::new(create_shared_datastore())
    }
}

pub struct EventStatistics {
    pub total_v2_swaps: u64,
    pub total_v3_swaps: u64,
    pub total_v4_swaps: u64,
    pub last_block_processed: u64,
}

impl EventStatistics {
    pub fn new() -> Self {
        Self {
            total_v2_swaps: 0,
            total_v3_swaps: 0,
            total_v4_swaps: 0,
            last_block_processed: 0,
        }
    }

    pub fn update(&mut self, event: &SwapEvent) {
        match event {
            SwapEvent::V2(_) => self.total_v2_swaps += 1,
            SwapEvent::V3(_) => self.total_v3_swaps += 1,
            SwapEvent::V4(_) => self.total_v4_swaps += 1,
        }

        let block_num = event.block_number();
        if block_num > self.last_block_processed {
            self.last_block_processed = block_num;
        }
    }

    pub fn total_swaps(&self) -> u64 {
        self.total_v2_swaps + self.total_v3_swaps + self.total_v4_swaps
    }

    pub fn print_summary(&self) {
        println!("=== Event Statistics ===");
        println!("Total Swaps: {}", self.total_swaps());
        println!("  V2 Swaps: {}", self.total_v2_swaps);
        println!("  V3 Swaps: {}", self.total_v3_swaps);
        println!("  V4 Swaps: {}", self.total_v4_swaps);
        println!("Last Block: {}", self.last_block_processed);
        println!("========================");
    }
}

impl Default for EventStatistics {
    fn default() -> Self {
        Self::new()
    }
}
