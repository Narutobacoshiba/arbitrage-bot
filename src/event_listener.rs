use crate::errors::*;
use crate::event_types::*;
use crate::order_listener::OrderListener;
use ethers::{
    providers::{Middleware, Provider, Ws},
    types::{Filter, Log, H256},
};
use uuid::Uuid;
use std::sync::Arc;
use tokio::sync::{mpsc, watch, RwLock};

pub struct EventListener {
    provider: Arc<Provider<Ws>>,
    v2_pools: Arc<RwLock<Vec<ethers::types::Address>>>,
    v3_pools: Arc<RwLock<Vec<ethers::types::Address>>>,
    v4_pools: Arc<RwLock<Vec<H256>>>,
    // Task handles to manage subscriptions
    v2_task_handle: Arc<RwLock<Option<tokio::task::JoinHandle<()>>>>,
    v3_task_handle: Arc<RwLock<Option<tokio::task::JoinHandle<()>>>>,
    v4_task_handle: Arc<RwLock<Option<tokio::task::JoinHandle<()>>>>,
    // Watch channels to signal subscription restarts
    v2_restart_tx: Arc<RwLock<Option<watch::Sender<()>>>>,
    v3_restart_tx: Arc<RwLock<Option<watch::Sender<()>>>>,
    v4_restart_tx: Arc<RwLock<Option<watch::Sender<()>>>>,
    // Event channel
    event_tx: Arc<RwLock<Option<mpsc::UnboundedSender<SwapEvent>>>>,
    order_listener: Arc<RwLock<Option<Arc<OrderListener>>>>,
}

impl EventListener {
    pub async fn new(ws_url: &str) -> Result<Self> {
        let provider = Provider::<Ws>::connect(ws_url)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(Self {
            provider: Arc::new(provider),
            v2_pools: Arc::new(RwLock::new(Vec::new())),
            v3_pools: Arc::new(RwLock::new(Vec::new())),
            v4_pools: Arc::new(RwLock::new(Vec::new())),
            v2_task_handle: Arc::new(RwLock::new(None)),
            v3_task_handle: Arc::new(RwLock::new(None)),
            v4_task_handle: Arc::new(RwLock::new(None)),
            v2_restart_tx: Arc::new(RwLock::new(None)),
            v3_restart_tx: Arc::new(RwLock::new(None)),
            v4_restart_tx: Arc::new(RwLock::new(None)),
            event_tx: Arc::new(RwLock::new(None)),
            order_listener: Arc::new(RwLock::new(None)),
        })
    }

    pub async fn set_order_listener(&self, order_listener: Arc<OrderListener>) {
        *self.order_listener.write().await = Some(order_listener);
    }

    pub async fn add_v2_pool(&self, pool_address: ethers::types::Address) {
        let mut pools = self.v2_pools.write().await;
        if !pools.contains(&pool_address) {
            pools.push(pool_address);
            drop(pools); // Release lock before restarting
            self.restart_v2_subscription().await;
        }
    }

    pub async fn add_v3_pool(&self, pool_address: ethers::types::Address) {
        let mut pools = self.v3_pools.write().await;
        if !pools.contains(&pool_address) {
            pools.push(pool_address);
            drop(pools); // Release lock before restarting
            self.restart_v3_subscription().await;
        }
    }

    pub async fn add_v4_pool(&self, pool_id: H256) {
        let mut pools = self.v4_pools.write().await;
        if !pools.contains(&pool_id) {
            pools.push(pool_id);
            drop(pools); // Release lock before restarting
            self.restart_v4_subscription().await;
        }
    }

    pub async fn remove_v2_pool(&self, pool_address: ethers::types::Address) {
        let mut pools = self.v2_pools.write().await;
        pools.retain(|&addr| addr != pool_address);
        drop(pools); // Release lock before restarting
        self.restart_v2_subscription().await;
    }

    pub async fn remove_v3_pool(&self, pool_address: ethers::types::Address) {
        let mut pools = self.v3_pools.write().await;
        pools.retain(|&addr| addr != pool_address);
        drop(pools); // Release lock before restarting
        self.restart_v3_subscription().await;
    }

    pub async fn remove_v4_pool(&self, pool_id: H256) {
        let mut pools = self.v4_pools.write().await;
        pools.retain(|&id| id != pool_id);
        drop(pools); // Release lock before restarting
        self.restart_v4_subscription().await;
    }

    pub async fn start_listening(&self, event_tx: mpsc::UnboundedSender<SwapEvent>) -> Result<()> {
        // Store event channel
        *self.event_tx.write().await = Some(event_tx);

        // Start subscriptions
        self.restart_v2_subscription().await;
        self.restart_v3_subscription().await;
        self.restart_v4_subscription().await;

        Ok(())
    }

    async fn restart_v2_subscription(&self) {
        // Cancel existing subscription
        if let Some(handle) = self.v2_task_handle.write().await.take() {
            handle.abort();
        }

        let pools = self.v2_pools.read().await.clone();
        if pools.is_empty() {
            return;
        }

        let event_tx = match self.event_tx.read().await.clone() {
            Some(tx) => tx,
            None => return, // Not started yet
        };

        let provider = self.provider.clone();
        let order_listener = self.order_listener.clone();

        // Create restart channel
        let (restart_tx, mut restart_rx) = watch::channel(());
        *self.v2_restart_tx.write().await = Some(restart_tx);

        let handle = tokio::spawn(async move {
            let v2_filter = Filter::new()
                .address(pools)
                .event("Swap(address,uint256,uint256,uint256,uint256,address)");

            if let Ok(mut stream) = provider.subscribe_logs(&v2_filter).await {
                use futures::StreamExt;
                loop {
                    tokio::select! {
                        Some(log) = stream.next() => {
                            if let Ok(event) = EventListener::parse_v2_swap_event(log) {
                                if let Some(ref ol) = *order_listener.read().await {
                                    // Fetch all related orders for this pool
                                    let related_orders = ol.get_order_event_info_for_lp(&event.pool_address.to_string()).await;

                                    // For each related order, clone the event and attach that order
                                    for order_info in related_orders {
                                        let mut cloned_event = event.clone();
                                        cloned_event.related_order = order_info.order_id;
                                        let _ = event_tx.send(SwapEvent::V2(cloned_event));
                                    }
                                } else {
                                    // No order listener, just send the raw event
                                    let _ = event_tx.send(SwapEvent::V2(event));
                                }
                            }
                        }
                        _ = restart_rx.changed() => {
                            // Restart signal received, exit task
                            break;
                        }
                    }
                }
            }
        });

        *self.v2_task_handle.write().await = Some(handle);
    }

    async fn restart_v3_subscription(&self) {
        // Cancel existing subscription
        if let Some(handle) = self.v3_task_handle.write().await.take() {
            handle.abort();
        }

        let pools = self.v3_pools.read().await.clone();
        if pools.is_empty() {
            return;
        }

        let event_tx = match self.event_tx.read().await.clone() {
            Some(tx) => tx,
            None => return, // Not started yet
        };

        let provider = self.provider.clone();
        let order_listener = self.order_listener.clone();

        // Create restart channel
        let (restart_tx, mut restart_rx) = watch::channel(());
        *self.v3_restart_tx.write().await = Some(restart_tx);

        let handle = tokio::spawn(async move {
            let v3_filter = Filter::new()
                .address(pools)
                .event("Swap(address,address,int256,int256,uint160,uint128,int24)");

            if let Ok(mut stream) = provider.subscribe_logs(&v3_filter).await {
                use futures::StreamExt;
                loop {
                    tokio::select! {
                        Some(log) = stream.next() => {
                            if let Ok(event) = EventListener::parse_v3_swap_event(log) {
                                if let Some(ref ol) = *order_listener.read().await {
                                    // Fetch all related orders for this pool
                                    let related_orders = ol.get_order_event_info_for_lp(&event.pool_address.to_string()).await;

                                    // For each related order, clone the event and attach that order
                                    for order_info in related_orders {
                                        let mut cloned_event = event.clone();
                                        cloned_event.related_order = order_info.order_id;
                                        let _ = event_tx.send(SwapEvent::V3(cloned_event));
                                    }
                                } else {
                                    // No order listener, just send the raw event
                                    let _ = event_tx.send(SwapEvent::V3(event));
                                }
                            }
                        }
                        _ = restart_rx.changed() => {
                            // Restart signal received, exit task
                            break;
                        }
                    }
                }
            }
        });

        *self.v3_task_handle.write().await = Some(handle);
    }

    async fn restart_v4_subscription(&self) {
        // Cancel existing subscription
        if let Some(handle) = self.v4_task_handle.write().await.take() {
            handle.abort();
        }

        let pools = self.v4_pools.read().await.clone();
        if pools.is_empty() {
            return;
        }

        // V4 subscription logic would go here
        // For now, just a placeholder since V4 isn't fully implemented
        let (restart_tx, _restart_rx) = watch::channel(());
        *self.v4_restart_tx.write().await = Some(restart_tx);
    }

    fn parse_v2_swap_event(log: Log) -> Result<UniswapV2SwapEvent> {
        if log.topics.len() < 3 {
            return Err(BlockchainError::ParseError(
                "Invalid V2 swap event".to_string(),
            ));
        }

        let sender = ethers::types::Address::from(log.topics[1]);
        let to = ethers::types::Address::from(log.topics[2]);

        let data = log.data.to_vec();
        if data.len() < 128 {
            return Err(BlockchainError::ParseError(
                "Invalid V2 swap data".to_string(),
            ));
        }

        let amount0_in = ethers::types::U256::from_big_endian(&data[0..32]);
        let amount1_in = ethers::types::U256::from_big_endian(&data[32..64]);
        let amount0_out = ethers::types::U256::from_big_endian(&data[64..96]);
        let amount1_out = ethers::types::U256::from_big_endian(&data[96..128]);

        Ok(UniswapV2SwapEvent {
            pool_address: log.address,
            sender,
            amount0_in,
            amount1_in,
            amount0_out,
            amount1_out,
            to,
            block_number: log.block_number.map(|b| b.as_u64()).unwrap_or(0),
            transaction_hash: log.transaction_hash.unwrap_or_default(),
            log_index: log.log_index.unwrap_or_default(),
            related_order: Uuid::parse_str("123e4567-e89b-12d3-a456-426614174000").unwrap(), // Will be populated by event listener
        })
    }

    fn parse_v3_swap_event(log: Log) -> Result<UniswapV3SwapEvent> {
        if log.topics.len() < 3 {
            return Err(BlockchainError::ParseError(
                "Invalid V3 swap event".to_string(),
            ));
        }

        let sender = ethers::types::Address::from(log.topics[1]);
        let recipient = ethers::types::Address::from(log.topics[2]);

        let data = log.data.to_vec();
        if data.len() < 160 {
            return Err(BlockchainError::ParseError(
                "Invalid V3 swap data".to_string(),
            ));
        }

        let amount0_bytes: [u8; 32] = data[0..32].try_into().unwrap();
        let amount1_bytes: [u8; 32] = data[32..64].try_into().unwrap();
        let amount0 =
            ethers::types::I256::from_raw(ethers::types::U256::from_big_endian(&amount0_bytes));
        let amount1 =
            ethers::types::I256::from_raw(ethers::types::U256::from_big_endian(&amount1_bytes));
        let sqrt_price_x96 = ethers::types::U256::from_big_endian(&data[64..96]);
        let liquidity = u128::from_be_bytes(data[96..112].try_into().unwrap());
        let tick = i32::from_be_bytes(data[112..116].try_into().unwrap());

        Ok(UniswapV3SwapEvent {
            pool_address: log.address,
            sender,
            recipient,
            amount0,
            amount1,
            sqrt_price_x96,
            liquidity,
            tick,
            block_number: log.block_number.map(|b| b.as_u64()).unwrap_or(0),
            transaction_hash: log.transaction_hash.unwrap_or_default(),
            log_index: log.log_index.unwrap_or_default(),
            related_order: Uuid::parse_str("123e4567-e89b-12d3-a456-426614174000").unwrap(), // Will be populated by event listener
        })
    }
}
