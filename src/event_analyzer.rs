use crate::{event_types::*, OrderListener};
use ethers::types::U256;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};

pub struct EventAnalyzer {
    order_listener: Arc<RwLock<Option<Arc<OrderListener>>>>,
}

impl EventAnalyzer {
    pub fn new() -> Self {
        Self {
            order_listener: Arc::new(RwLock::new(None)),
        }
    }

    pub async fn set_order_listener(&self, order_listener: Arc<OrderListener>) {
        *self.order_listener.write().await = Some(order_listener);
    }

    pub async fn start_analyzing(
        self,
        mut event_rx: mpsc::UnboundedReceiver<SwapEvent>,
        swap_tx: mpsc::UnboundedSender<SwapEvent>,
    ) {
        tokio::spawn(async move {
            while let Some(event) = event_rx.recv().await {
                if self.is_valid_swap(&event).await {
                    let _ = swap_tx.send(event);
                }
            }
        });
    }

    async fn is_valid_swap(&self, event: &SwapEvent) -> bool {
        match event {
            SwapEvent::V2(e) => self.is_valid_v2_swap(e).await,
            SwapEvent::V3(e) => self.is_valid_v3_swap(e).await,
            SwapEvent::V4(e) => self.is_valid_v4_swap(e).await,
        }
    }

    async fn is_valid_v2_swap(&self, event: &UniswapV2SwapEvent) -> bool {
        let has_input = event.amount0_in > U256::zero() || event.amount1_in > U256::zero();
        let has_output = event.amount0_out > U256::zero() || event.amount1_out > U256::zero();

        if !has_input || !has_output {
            return false;
        }

        let order_listener = self.order_listener.clone();
        if let Some(ref ol) = *order_listener.read().await {
            let order_info = ol
                .get_order_info_for_id(&event.related_order)
                .await;

            if let Some(pool_info) = datastore.get_pool(&event.pool_address) {
            // Determine which token is being output
            if event.amount0_out > U256::zero() {
                // token0 is output
                if let Some(token0_info) = datastore.get_token(&pool_info.token0) {
                    return event.amount0_out >= token0_info.min_amount_trade;
                }
            }

            if event.amount1_out > U256::zero() {
                // token1 is output
                if let Some(token1_info) = datastore.get_token(&pool_info.token1) {
                    return event.amount1_out >= token1_info.min_amount_trade;
                }
            }
        }
        } else {
            // No order listener, just send the raw event
            let _ = event_tx.send(SwapEvent::V2(event));
        }

        false
    }

    async fn is_valid_v3_swap(&self, event: &UniswapV3SwapEvent) -> bool {
        if self.filter_zero_amounts {
            if event.amount0.is_zero() && event.amount1.is_zero() {
                return false;
            }
        }

        let datastore = self.datastore.read().await;

        if let Some(pool_info) = datastore.get_pool(&event.pool_address) {
            // In V3, negative amount means token is being output (received by user)
            if event.amount0.is_negative() {
                // token0 is output
                let amount_out = event.amount0.overflowing_neg().0.into_raw();
                if let Some(token0_info) = datastore.get_token(&pool_info.token0) {
                    return amount_out >= token0_info.min_amount_trade;
                }
            }

            if event.amount1.is_negative() {
                // token1 is output
                let amount_out = event.amount1.overflowing_neg().0.into_raw();
                if let Some(token1_info) = datastore.get_token(&pool_info.token1) {
                    return amount_out >= token1_info.min_amount_trade;
                }
            }
        }

        false
    }

    async fn is_valid_v4_swap(&self, event: &UniswapV4SwapEvent) -> bool {
        if self.filter_zero_amounts {
            if event.amount0 == 0 && event.amount1 == 0 {
                return false;
            }
        }

        let abs_amount0 = U256::from(event.amount0.unsigned_abs());
        let abs_amount1 = U256::from(event.amount1.unsigned_abs());

        abs_amount0 > U256::zero() || abs_amount1 > U256::zero()
    }
}
