use crate::entities::order_proxy_lp_pair;
use crate::entities::{
    lp_pair, order, order_main_lp_pair, order_wallet, sea_orm_active_enums::OrderStatus, token,
    wallet,
};
use crate::event_listener::EventListener;
use crate::event_types::OrderEventInfo;
use chrono::Utc;
use ethers::types::{Address, H256};
use sea_orm::{DatabaseConnection, DbErr, EntityTrait, ModelTrait};
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration};
use uuid::Uuid;

/// Represents an order in RAM with its associated LP pairs
#[derive(Debug, Clone)]
pub struct OrderInfo {
    pub order_id: Uuid,
    pub status: OrderStatus,
    pub main_lp_addresses: Vec<(String, String)>,
    pub proxy_lp_addresses: Vec<String>,
    pub token_quote_address: Address,
    pub min_amount_trade: String,
    pub max_amount_in: String,
    pub min_profit: String,
    pub wallet_pks: Vec<String>,
}

/// Tracks LP address subscriptions and which orders need them
#[derive(Debug, Default)]
struct LpSubscriptionTracker {
    /// Maps LP address -> Set of order IDs that need this LP address
    lp_to_orders: HashMap<String, HashSet<Uuid>>,
}

impl LpSubscriptionTracker {
    fn new() -> Self {
        Self {
            lp_to_orders: HashMap::new(),
        }
    }

    /// Add an LP address subscription for an order
    fn subscribe(&mut self, lp_address: String, order_id: Uuid) {
        self.lp_to_orders
            .entry(lp_address)
            .or_insert_with(HashSet::new)
            .insert(order_id);
    }

    /// Remove an LP address subscription for an order
    /// Returns true if no other orders need this LP address
    fn unsubscribe(&mut self, lp_address: String, order_id: Uuid) -> bool {
        if let Some(orders) = self.lp_to_orders.get_mut(&lp_address) {
            orders.remove(&order_id);
            if orders.is_empty() {
                self.lp_to_orders.remove(&lp_address);
                return true;
            }
        }
        false
    }

    /// Get all orders that need a specific LP address
    fn get_orders_for_lp(&self, lp_address: &String) -> Vec<Uuid> {
        self.lp_to_orders
            .get(lp_address)
            .map(|orders| orders.iter().copied().collect())
            .unwrap_or_default()
    }
}

/// OrderListener monitors the database for order changes and manages event listener subscriptions
pub struct OrderListener {
    db: DatabaseConnection,
    /// In-memory cache of active orders
    orders: Arc<RwLock<HashMap<Uuid, OrderInfo>>>,
    /// Tracks which LP addresses are subscribed and which orders need them
    lp_tracker: Arc<RwLock<LpSubscriptionTracker>>,
    /// Reference to the event listener for dynamic subscription management
    event_listener: Arc<RwLock<EventListener>>,
    /// Polling interval for checking database changes
    poll_interval: Duration,
}

impl OrderListener {
    /// Create a new OrderListener
    pub async fn new(
        db: DatabaseConnection,
        event_listener: Arc<RwLock<EventListener>>,
        poll_interval_secs: u64,
    ) -> Result<Self, sea_orm::DbErr> {
        Ok(Self {
            db,
            orders: Arc::new(RwLock::new(HashMap::new())),
            lp_tracker: Arc::new(RwLock::new(LpSubscriptionTracker::new())),
            event_listener,
            poll_interval: Duration::from_secs(poll_interval_secs),
        })
    }

    /// Start listening for order changes
    pub async fn start(self: Arc<Self>) {
        let mut interval_timer = interval(self.poll_interval);

        // Initial load of all active orders
        if let Err(e) = self.load_all_orders().await {
            eprintln!("[ORDER_LISTENER] Failed to load initial orders: {}", e);
        }

        tokio::spawn(async move {
            loop {
                interval_timer.tick().await;

                if let Err(e) = self.check_for_order_changes().await {
                    eprintln!("[ORDER_LISTENER] Error checking for order changes: {}", e);
                }
            }
        });
    }

    /// Load all orders from database on startup
    async fn load_all_orders(&self) -> Result<(), sea_orm::DbErr> {
        use sea_orm::prelude::*;

        let orders = order::Entity::find().all(&self.db).await?;

        println!("[ORDER_LISTENER] Loading {} orders", orders.len());

        for order_model in orders {
            self.activate_order(&order_model).await?;
        }

        Ok(())
    }

    /// Check for order changes in the database
    async fn check_for_order_changes(&self) -> Result<(), sea_orm::DbErr> {
        use sea_orm::prelude::*;

        let one_day_ago = Utc::now() - Duration::from_hours(24);
        let recent_orders = order::Entity::find()
            .filter(order::Column::UpdatedAt.gte(one_day_ago))
            .all(&self.db)
            .await?;

        let mut orders_guard = self.orders.write().await;
        let current_order_ids: HashSet<Uuid> = orders_guard.keys().copied().collect();
        let db_order_ids: HashSet<Uuid> = recent_orders.iter().map(|o| o.order_id).collect();

        // Find new or changed orders
        for order_model in recent_orders {
            let order_id = order_model.order_id;

            // Check if order exists in RAM
            if let Some(existing_order) = orders_guard.get(&order_id) {
                // Check if status changed
                if existing_order.status != order_model.status {
                    let old_status = existing_order.status.clone();
                    drop(orders_guard); // Release lock before async operations

                    match (&old_status, &order_model.status) {
                        // Paused/Cancelled -> Active: Subscribe to LP addresses
                        (OrderStatus::Paused | OrderStatus::Cancelled, OrderStatus::Active) => {
                            println!(
                                "[ORDER_LISTENER] Order {} reactivated: {:?} -> {:?}",
                                order_id, old_status, order_model.status
                            );
                            self.activate_order(&order_model).await?;
                        }
                        // Active -> Paused/Cancelled: Unsubscribe from LP addresses
                        (OrderStatus::Active, OrderStatus::Paused | OrderStatus::Cancelled) => {
                            println!(
                                "[ORDER_LISTENER] Order {} deactivated: {:?} -> {:?}",
                                order_id, old_status, order_model.status
                            );
                            self.deactivate_order(order_id).await?;
                        }
                        _ => {}
                    }

                    orders_guard = self.orders.write().await; // Re-acquire lock
                }
            } else if order_model.status == OrderStatus::Active {
                // New active order not in RAM
                drop(orders_guard); // Release lock before async operations

                println!("[ORDER_LISTENER] New active order detected: {}", order_id);
                self.activate_order(&order_model).await?;

                orders_guard = self.orders.write().await; // Re-acquire lock
            }
        }

        // Remove orders that no longer exist in database
        let deleted_order_ids: Vec<Uuid> = current_order_ids
            .difference(&db_order_ids)
            .copied()
            .collect();

        for deleted_id in deleted_order_ids {
            drop(orders_guard); // Release lock before async operations

            println!(
                "[ORDER_LISTENER] Order deleted from database: {}",
                deleted_id
            );
            self.deactivate_order(deleted_id).await?;

            orders_guard = self.orders.write().await; // Re-acquire lock
        }

        Ok(())
    }

    /// Activate an order: add to RAM and subscribe to LP addresses
    async fn activate_order(&self, order_model: &order::Model) -> Result<(), sea_orm::DbErr> {
        // Fetch main LP pairs for this order
        let main_lp_pairs = order_model
            .find_related(order_main_lp_pair::Entity)
            .all(&self.db)
            .await?;

        let mut lp_addresses = Vec::new();
        for main_lp in main_lp_pairs {
            // Fetch the actual LP pair data
            if let Some(lp_pair_model) = lp_pair::Entity::find_by_id(main_lp.lp_pair_id)
                .one(&self.db)
                .await?
            {
                if let Some(lp_address_str) = lp_pair_model.lp_address {
                    lp_addresses.push((lp_address_str, lp_pair_model.lp_version));
                }
            }
        }

        // Fetch proxy LP pairs for this order
        let proxy_lp_pairs = order_model
            .find_related(order_proxy_lp_pair::Entity)
            .all(&self.db)
            .await?;

        let mut proxy_lp_addresses = Vec::new();

        for proxy_lp in proxy_lp_pairs {
            // Fetch the actual LP pair data
            if let Some(lp_pair_model) = lp_pair::Entity::find_by_id(proxy_lp.lp_pair_id)
                .one(&self.db)
                .await?
            {
                if let Some(lp_address_str) = lp_pair_model.lp_address {
                    proxy_lp_addresses.push(lp_address_str);
                }
            }
        }

        // Get token quote address
        let token_quote_address = if let Some(token_model) =
            token::Entity::find_by_id(order_model.token_quote_id)
                .one(&self.db)
                .await?
        {
            Address::from_str(&token_model.address).unwrap_or(Address::zero())
        } else {
            Address::zero()
        };

        // Get wallet pk for this order
        let order_wallets = order_model
            .find_related(order_wallet::Entity)
            .all(&self.db)
            .await?;

        let mut wallet_pks = Vec::new();
        for ow in order_wallets {
            if let Some(wallet_model) = wallet::Entity::find_by_id(ow.wallet_id)
                .one(&self.db)
                .await?
            {
                wallet_pks.push(wallet_model.encrypted_private_key);
            }
        }

        // Create OrderInfo
        let order_info = OrderInfo {
            order_id: order_model.order_id,
            status: order_model.status.clone(),
            main_lp_addresses: lp_addresses.clone(),
            proxy_lp_addresses: proxy_lp_addresses.clone(),
            token_quote_address,
            min_amount_trade: order_model.min_amount_trade.clone(),
            max_amount_in: order_model.max_amount_in.clone(),
            min_profit: order_model.min_profit.clone(),
            wallet_pks,
        };

        // Add to RAM
        let mut orders_guard = self.orders.write().await;
        orders_guard.insert(order_model.order_id, order_info);
        drop(orders_guard);

        // Subscribe to LP addresses
        let mut lp_tracker = self.lp_tracker.write().await;
        let event_listener = self.event_listener.write().await;

        let lp_count = lp_addresses.len();

        for lp_address in &lp_addresses {
            // Check if this is a new subscription
            let is_new = !lp_tracker.lp_to_orders.contains_key(&lp_address.0);

            lp_tracker.subscribe(lp_address.0.clone(), order_model.order_id);

            // Only add to event listener if this is the first order needing this LP
            if is_new {
                match lp_address.1.as_str() {
                    "uniswap_v2" => {
                        event_listener
                            .add_v2_pool(
                                Address::from_str(&lp_address.0).map_err(|e| {
                                    DbErr::Custom(format!("Invalid address: {}", e))
                                })?,
                            )
                            .await
                    }
                    "uniswap_v3" => {
                        event_listener
                            .add_v3_pool(
                                Address::from_str(&lp_address.0).map_err(|e| {
                                    DbErr::Custom(format!("Invalid address: {}", e))
                                })?,
                            )
                            .await
                    }
                    "uniswap_v4" => {
                        event_listener
                            .add_v4_pool(
                                H256::from_str(&lp_address.0).map_err(|e| {
                                    DbErr::Custom(format!("Invalid address: {}", e))
                                })?,
                            )
                            .await
                    }
                    other => return Err(DbErr::Custom(format!("Unknown LP version: {}", other))),
                }

                println!(
                    "[ORDER_LISTENER] Subscribed to LP address: {:?}",
                    lp_address
                );
            }
        }

        println!(
            "[ORDER_LISTENER] Activated order: {} with {} LP addresses",
            order_model.order_id, lp_count
        );

        Ok(())
    }

    /// Deactivate an order: remove from RAM and unsubscribe from LP addresses if no longer needed
    async fn deactivate_order(&self, order_id: Uuid) -> Result<(), sea_orm::DbErr> {
        // Get the order info before removing
        let mut orders_guard = self.orders.write().await;
        let order_info = orders_guard.remove(&order_id);
        drop(orders_guard);

        if let Some(order_info) = order_info {
            let mut lp_tracker = self.lp_tracker.write().await;
            let event_listener = self.event_listener.write().await;

            // Unsubscribe from LP addresses
            for lp_address in order_info.main_lp_addresses {
                let should_remove = lp_tracker.unsubscribe(lp_address.0.clone(), order_id);

                // Remove from event listener if no other orders need this LP
                if should_remove {
                    match lp_address.1.as_str() {
                        "uniswap_v2" => {
                            event_listener
                                .remove_v2_pool(Address::from_str(&lp_address.0).map_err(|e| {
                                    DbErr::Custom(format!("Invalid address: {}", e))
                                })?)
                                .await
                        }
                        "uniswap_v3" => {
                            event_listener
                                .remove_v3_pool(Address::from_str(&lp_address.0).map_err(|e| {
                                    DbErr::Custom(format!("Invalid address: {}", e))
                                })?)
                                .await
                        }
                        "uniswap_v4" => {
                            event_listener
                                .remove_v4_pool(H256::from_str(&lp_address.0).map_err(|e| {
                                    DbErr::Custom(format!("Invalid address: {}", e))
                                })?)
                                .await
                        }
                        other => {
                            return Err(DbErr::Custom(format!("Unknown LP version: {}", other)))
                        }
                    }

                    println!(
                        "[ORDER_LISTENER] Unsubscribed from LP address: {:?}",
                        lp_address
                    );
                }
            }

            println!("[ORDER_LISTENER] Deactivated order: {}", order_id);
        }

        Ok(())
    }

    /// Get all active orders
    pub async fn get_active_orders(&self) -> HashMap<Uuid, OrderInfo> {
        self.orders.read().await.clone()
    }

    /// Get orders associated with a specific LP address
    pub async fn get_orders_for_lp(&self, lp_address: &String) -> Vec<OrderInfo> {
        let lp_tracker = self.lp_tracker.read().await;
        let order_ids = lp_tracker.get_orders_for_lp(lp_address);

        let orders = self.orders.read().await;
        order_ids
            .into_iter()
            .filter_map(|id| orders.get(&id).cloned())
            .collect()
    }

    /// Get order event info for a specific LP address
    pub async fn get_order_event_info_for_lp(&self, lp_address: &String) -> Vec<OrderEventInfo> {
        let orders = self.get_orders_for_lp(lp_address).await;

        orders
            .into_iter()
            .map(|order| OrderEventInfo {
                order_id: order.order_id,
                main_lp_addresses: order.main_lp_addresses,
                proxy_lp_addresses: order.proxy_lp_addresses,
                token_quote_address: order.token_quote_address,
                min_amount_trade: order.min_amount_trade,
                max_amount_in: order.max_amount_in,
                min_profit: order.min_profit,
                wallet_pks: order.wallet_pks,
            })
            .collect()
    }

    pub async fn get_order_info_for_id(&self, order_id: &Uuid) -> Vec<OrderEventInfo> {
        let orders = self.orders.read().await;

        if let Some(order) = orders.get(order_id) {
            vec![OrderEventInfo {
                order_id: order.order_id,
                main_lp_addresses: order.main_lp_addresses.clone(),
                proxy_lp_addresses: order.proxy_lp_addresses.clone(),
                token_quote_address: order.token_quote_address.clone(),
                min_amount_trade: order.min_amount_trade.clone(),
                max_amount_in: order.max_amount_in.clone(),
                min_profit: order.min_profit.clone(),
                wallet_pks: order.wallet_pks.clone(),
            }]
        } else {
            Vec::new()
        }
    }
}
