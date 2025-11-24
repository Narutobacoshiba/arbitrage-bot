use crate::{ArbitragePathBuilder, BlockchainClient};
use ethers::signers::{LocalWallet, Signer};
use ethers::types::{Address, U256};
use std::sync::Arc;

// Compatibility: BotConfig structure for executor
#[derive(Debug, Clone)]
pub struct BotConfig {
    pub network_name: String,
    pub wss: String,
    pub rpc: String,
    pub router_address: Address,
    pub simulator_address: Address,
    pub max_path_length: usize,
    pub pools: Vec<PoolConfig>,
    pub profit_tokens: Vec<ProfitToken>,
}

#[derive(Debug, Clone)]
pub struct PoolConfig {
    pub address: Address,
}

#[derive(Debug, Clone)]
pub struct ProfitToken {
    pub token: Address,
}

#[derive(Clone)]
pub struct CyclePath {
    pub pools: Vec<Address>,
    pub tokens: Vec<Address>,
}

pub struct ArbitragePath {
    pub pools: Vec<Address>,
    pub tokens: Vec<Address>,
    pub optimal_amount_in: U256,
    pub estimated_output: U256,
    pub estimated_profit: U256,
}

#[derive(Clone)]
pub struct ArbitrageResult {
    pub profit_token: Address,
    pub event_pool: Address,
    pub event_amount_out: U256,
    pub arbitrage_amount_in: U256,
    pub arbitrage_pools: Vec<Address>,
    pub estimated_profit: U256,
    pub tx_hash: Option<String>,
}

pub struct ArbitrageExecutor {
    config: BotConfig,
    client: Arc<BlockchainClient>,
    datastore: SharedDataStore,
    wallet: LocalWallet,
}

impl ArbitrageExecutor {
    pub fn new(
        config: BotConfig,
        client: Arc<BlockchainClient>,
        datastore: SharedDataStore,
        wallet: LocalWallet,
    ) -> Self {
        Self {
            config,
            client,
            datastore,
            wallet,
        }
    }

    pub async fn find_and_execute_best_cycle(
        &self,
        profit_token: Address,
        event_pool: Address,
        event_amount_out: U256,
    ) -> Result<Option<ArbitrageResult>, Box<dyn std::error::Error>> {
        println!("[EXECUTOR] ====================================");
        println!("[EXECUTOR] Analyzing arbitrage opportunity");
        println!("[EXECUTOR] Token: {:?}", profit_token);
        println!("[EXECUTOR] Event pool: {:?}", event_pool);
        println!("[EXECUTOR] Event output: {} wei", event_amount_out);

        // Step 1: Find all possible cycle paths (no simulation yet)
        let cycle_paths = self.find_all_cycle_paths(profit_token, event_pool).await?;

        if cycle_paths.is_empty() {
            println!("[EXECUTOR] No cycle paths found");
            return Ok(None);
        }

        println!("[EXECUTOR] Found {} cycle paths", cycle_paths.len());

        let datastore = self.datastore.read().await;
        let mut max_amount_in = event_amount_out * 7 / 2;
        if let Some(token_config) = datastore.get_token(&profit_token) {
            max_amount_in = token_config.max_amount_in;
        }

        // Step 2: Test multiple amounts and simulate all path+amount combinations in parallel
        let mut test_amounts: Vec<U256> = vec![
            event_amount_out * 3 / 5,
            event_amount_out * 4 / 5,
            event_amount_out,
            event_amount_out * 6 / 5,
            event_amount_out * 7 / 5,
        ]
        .into_iter()
        .filter(|&amt| amt <= max_amount_in)
        .collect();

        // If no valid test amounts, fall back to max_amount_in
        if test_amounts.is_empty() {
            test_amounts.push(max_amount_in);
        }

        println!("[EXECUTOR] Testing with amounts: {:?} wei", test_amounts);

        let total_simulations = cycle_paths.len() * test_amounts.len();
        println!(
            "[EXECUTOR] Simulating {} total path+amount combinations in parallel...",
            total_simulations
        );

        // Create all simulation tasks for all path+amount combinations
        use futures::future::join_all;

        let simulation_futures: Vec<_> = test_amounts
            .into_iter()
            .flat_map(|amount| {
                cycle_paths.iter().map(move |cycle_path| {
                    let executor = self.clone_for_simulation();
                    let cycle_path = cycle_path.clone();
                    async move {
                        match executor
                            .simulate_path(&cycle_path.pools, &cycle_path.tokens, amount)
                            .await
                        {
                            Ok(estimated_output) => {
                                println!(
                                    "[ARBITRAGE] Simulated output for pools {:?} tokens {:?} amount {} wei: {} wei",
                                    cycle_path.pools, cycle_path.tokens, amount, estimated_output
                                );

                                if estimated_output > amount {
                                    Some(ArbitragePath {
                                        pools: cycle_path.pools,
                                        tokens: cycle_path.tokens,
                                        optimal_amount_in: amount,
                                        estimated_output,
                                        estimated_profit: estimated_output - amount,
                                    })
                                } else {
                                    None
                                }
                            }
                            Err(_) => None,
                        }
                    }
                })
            })
            .collect();

        // Execute all simulations in parallel
        let results = join_all(simulation_futures).await;
        let all_simulated_paths: Vec<ArbitragePath> = results.into_iter().flatten().collect();

        if all_simulated_paths.is_empty() {
            println!("[EXECUTOR] No profitable paths after simulation");
            return Ok(None);
        }

        println!(
            "[EXECUTOR] {} profitable path+amount combinations found",
            all_simulated_paths.len()
        );

        // Step 3: Find best path+amount combination
        let best_cycle = all_simulated_paths
            .iter()
            .max_by_key(|c| c.estimated_profit)
            .unwrap();

        let datastore = self.datastore.read().await;
        let token_info = datastore.get_token(&profit_token);

        let min_profit = token_info.map(|t| t.min_profit).unwrap_or(U256::zero());

        println!("[EXECUTOR] Best path found:");
        println!("[EXECUTOR]   Pools: {:?}", best_cycle.pools);
        println!(
            "[EXECUTOR]   Optimal amount in: {} wei",
            best_cycle.optimal_amount_in
        );
        println!(
            "[EXECUTOR]   Expected output: {} wei",
            best_cycle.estimated_output
        );
        println!(
            "[EXECUTOR]   Expected profit: {} wei",
            best_cycle.estimated_profit
        );
        println!("[EXECUTOR]   Min profit required: {} wei", min_profit);

        if best_cycle.estimated_profit >= min_profit {
            println!("[EXECUTOR] ✓ PROFITABLE! Executing arbitrage...");

            // Execute the transaction
            let tx_hash_result = self
                .execute_arbitrage_transaction(
                    &best_cycle.pools,
                    &best_cycle.tokens,
                    best_cycle.optimal_amount_in,
                    best_cycle.estimated_output,
                )
                .await;

            let tx_hash = match tx_hash_result {
                Ok(hash) => {
                    println!("[EXECUTOR] ✓ Transaction sent: 0x{:x}", hash);
                    Some(format!("0x{:x}", hash))
                }
                Err(e) => {
                    println!("[EXECUTOR] ✗ Transaction failed: {}", e);
                    None
                }
            };

            Ok(Some(ArbitrageResult {
                profit_token,
                event_pool,
                event_amount_out,
                arbitrage_amount_in: best_cycle.optimal_amount_in,
                arbitrage_pools: best_cycle.pools.clone(),
                estimated_profit: best_cycle.estimated_profit,
                tx_hash,
            }))
        } else {
            println!(
                "[EXECUTOR] ✗ Not profitable enough ({} < {}). Skipping.",
                best_cycle.estimated_profit, min_profit
            );
            Ok(None)
        }
    }

    async fn find_all_cycle_paths(
        &self,
        start_token: Address,
        start_pool: Address,
    ) -> Result<Vec<CyclePath>, Box<dyn std::error::Error>> {
        let datastore = self.datastore.read().await;
        let mut cycle_paths = Vec::new();

        // Get all pools
        let pools: Vec<&PoolInfo> = datastore.pools.values().collect();

        // Initialize path with start pool and token
        let initial_path_pools = vec![start_pool];
        let initial_path_tokens = vec![start_token];
        let current_pool = datastore.get_pool(&start_pool).unwrap();
        let current_token = if current_pool.token0 == start_token {
            current_pool.token1
        } else if current_pool.token1 == start_token {
            current_pool.token0
        } else {
            Address::zero()
        };

        // Start DFS
        self.find_cycles_recursive(
            current_token,
            start_token,
            initial_path_pools,
            initial_path_tokens,
            1,
            &pools,
            &mut cycle_paths,
        )
        .await;

        Ok(cycle_paths)
    }

    #[allow(clippy::too_many_arguments)]
    async fn find_cycles_recursive(
        &self,
        current_token: Address,
        target_token: Address,
        path_pools: Vec<Address>,
        path_tokens: Vec<Address>,
        depth: usize,
        all_pools: &[&PoolInfo],
        cycle_paths: &mut Vec<CyclePath>,
    ) {
        if depth >= self.config.max_path_length {
            return;
        }

        for pool in all_pools {
            if path_pools.contains(&pool.address) {
                continue;
            }

            let (contains_token, other_token) = if pool.token0 == current_token {
                (true, pool.token1)
            } else if pool.token1 == current_token {
                (true, pool.token0)
            } else {
                (false, Address::zero())
            };

            if !contains_token {
                continue;
            }

            let mut new_path_pools = path_pools.clone();
            new_path_pools.push(pool.address);

            let mut new_path_tokens = path_tokens.clone();
            new_path_tokens.push(current_token);

            // Found a cycle: back to target token and start pool
            if depth > 0 && other_token == target_token {
                new_path_tokens.push(other_token);
                cycle_paths.push(CyclePath {
                    pools: new_path_pools,
                    tokens: new_path_tokens,
                });
            } else {
                Box::pin(self.find_cycles_recursive(
                    other_token,
                    target_token,
                    new_path_pools,
                    new_path_tokens,
                    depth + 1,
                    all_pools,
                    cycle_paths,
                ))
                .await;
            }
        }
    }

    async fn find_all_revert_paths(
        &self,
        start_token: Address,
        start_pool: Address,
    ) -> Result<Vec<CyclePath>, Box<dyn std::error::Error>> {
        let datastore = self.datastore.read().await;
        let mut cycle_paths = Vec::new();

        let pools: Vec<&PoolInfo> = datastore.pools.values().collect();

        // Start from all pools that contain start_token but are not start_pool
        for pool in &pools {
            if pool.address == start_pool {
                continue;
            }

            if pool.token0 == start_token || pool.token1 == start_token {
                let initial_path_pools = vec![pool.address];
                let initial_path_tokens = vec![start_token];
                let current_pool = datastore.get_pool(&start_pool).unwrap();
                let current_token = if current_pool.token0 == start_token {
                    current_pool.token1
                } else if current_pool.token1 == start_token {
                    current_pool.token0
                } else {
                    Address::zero()
                };

                self.find_revert_paths_recursive(
                    current_token,
                    start_token,
                    initial_path_pools,
                    initial_path_tokens,
                    1,
                    &pools,
                    &mut cycle_paths,
                )
                .await;
            }
        }

        Ok(cycle_paths)
    }

    #[allow(clippy::too_many_arguments)]
    async fn find_revert_paths_recursive(
        &self,
        current_token: Address,
        target_token: Address,
        path_pools: Vec<Address>,
        path_tokens: Vec<Address>,
        depth: usize,
        all_pools: &[&PoolInfo],
        cycle_paths: &mut Vec<CyclePath>,
    ) {
        if depth >= self.config.max_path_length {
            return;
        }

        for pool in all_pools {
            if path_pools.contains(&pool.address) {
                continue;
            }

            let (contains_token, other_token) = if pool.token0 == current_token {
                (true, pool.token1)
            } else if pool.token1 == current_token {
                (true, pool.token0)
            } else {
                (false, Address::zero())
            };

            if !contains_token {
                continue;
            }

            let mut new_path_pools = path_pools.clone();
            new_path_pools.push(pool.address);

            let mut new_path_tokens = path_tokens.clone();
            new_path_tokens.push(current_token);

            // Found a revert path: ends at target token and target pool
            if depth > 0 && other_token == target_token {
                new_path_tokens.push(other_token);
                cycle_paths.push(CyclePath {
                    pools: new_path_pools,
                    tokens: new_path_tokens,
                });
            } else {
                Box::pin(self.find_revert_paths_recursive(
                    other_token,
                    target_token,
                    new_path_pools,
                    new_path_tokens,
                    depth + 1,
                    all_pools,
                    cycle_paths,
                ))
                .await;
            }
        }
    }

    fn clone_for_simulation(&self) -> Self {
        Self {
            config: self.config.clone(),
            client: self.client.clone(),
            datastore: self.datastore.clone(),
            wallet: self.wallet.clone(),
        }
    }

    async fn simulate_path(
        &self,
        pools: &[Address],
        tokens: &[Address],
        amount_in: U256,
    ) -> Result<U256, Box<dyn std::error::Error>> {
        if pools.is_empty() || tokens.len() < 2 {
            return Ok(U256::zero());
        }

        let datastore = self.datastore.read().await;
        let mut builder = ArbitragePathBuilder::new(
            self.client.clone(),
            self.config.network_name.clone(),
            self.config.router_address,
            self.config.simulator_address,
        );

        // Build the path
        for (i, pool_addr) in pools.iter().enumerate() {
            if i >= tokens.len() - 1 {
                break;
            }

            let token_in = tokens[i];
            let token_out = tokens[i + 1];

            if let Some(pool_info) = datastore.get_pool(pool_addr) {
                match pool_info.pool_type {
                    crate::PoolType::UniswapV2 => {
                        builder = builder.add_v2_swap(*pool_addr, token_in, token_out);
                    }
                    crate::PoolType::UniswapV3 => {
                        builder = builder.add_v3_swap(*pool_addr, token_in, token_out);
                    }
                    crate::PoolType::UniswapV4 => {
                        // V4 not fully implemented
                    }
                }
            }
        }

        let path = builder.build();

        // Simulate
        match path.simulate(amount_in).await {
            Ok(output) => Ok(output),
            Err(_) => Ok(U256::zero()),
        }
    }

    async fn execute_arbitrage_transaction(
        &self,
        pools: &[Address],
        tokens: &[Address],
        amount_in: U256,
        estimated_output: U256,
    ) -> Result<ethers::types::H256, Box<dyn std::error::Error>> {
        if pools.is_empty() || tokens.len() < 2 {
            return Err("Invalid path: empty pools or tokens".into());
        }

        let datastore = self.datastore.read().await;
        let mut builder = ArbitragePathBuilder::new(
            self.client.clone(),
            self.config.network_name.clone(),
            self.config.router_address,
            self.config.simulator_address,
        );

        // Build the path
        for (i, pool_addr) in pools.iter().enumerate() {
            if i >= tokens.len() - 1 {
                break;
            }

            let token_in = tokens[i];
            let token_out = tokens[i + 1];

            if let Some(pool_info) = datastore.get_pool(pool_addr) {
                match pool_info.pool_type {
                    crate::PoolType::UniswapV2 => {
                        builder = builder.add_v2_swap(*pool_addr, token_in, token_out);
                    }
                    crate::PoolType::UniswapV3 => {
                        builder = builder.add_v3_swap(*pool_addr, token_in, token_out);
                    }
                    crate::PoolType::UniswapV4 => {
                        // V4 not fully implemented
                    }
                }
            }
        }

        let path = builder.build();

        // Apply slippage protection:
        // Accept the lesser of:
        // - 2% more than the input amount (to cap over-execution)
        // - 0.5% less than the estimated output (to tolerate minor slippage)
        let min_output = std::cmp::min(amount_in * 102 / 100, estimated_output * 995 / 1000);
        // Recipient is the wallet address (arbitrage returns to sender)
        let recipient = self.wallet.address();

        println!("[EXECUTOR] Executing transaction:");
        println!("[EXECUTOR]   Amount in: {} wei", amount_in);
        println!("[EXECUTOR]   Min output: {} wei", min_output);
        println!("[EXECUTOR]   Recipient: {:?}", recipient);

        // Execute the transaction
        let tx_hash = path
            .execute(self.wallet.clone(), amount_in, min_output, recipient)
            .await?;

        Ok(tx_hash)
    }
}
