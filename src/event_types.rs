use ethers::types::{Address, H256, I256, U256};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderEventInfo {
    pub order_id: Uuid,
    pub main_lp_addresses: Vec<(String, String)>,
    pub proxy_lp_addresses: Vec<String>,
    pub token_quote_address: Address,
    pub min_amount_trade: String,
    pub max_amount_in: String,
    pub min_profit: String,
    pub wallet_pks: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniswapV2SwapEvent {
    pub pool_address: Address,
    pub sender: Address,
    pub amount0_in: U256,
    pub amount1_in: U256,
    pub amount0_out: U256,
    pub amount1_out: U256,
    pub to: Address,
    pub block_number: u64,
    pub transaction_hash: H256,
    pub log_index: U256,
    pub related_order: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniswapV3SwapEvent {
    pub pool_address: Address,
    pub sender: Address,
    pub recipient: Address,
    pub amount0: I256,
    pub amount1: I256,
    pub sqrt_price_x96: U256,
    pub liquidity: u128,
    pub tick: i32,
    pub block_number: u64,
    pub transaction_hash: H256,
    pub log_index: U256,
    pub related_order: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniswapV4SwapEvent {
    pub pool_id: H256,
    pub sender: Address,
    pub amount0: i128,
    pub amount1: i128,
    pub sqrt_price_x96: U256,
    pub liquidity: u128,
    pub tick: i32,
    pub block_number: u64,
    pub transaction_hash: H256,
    pub log_index: U256,
    pub related_order: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SwapEvent {
    V2(UniswapV2SwapEvent),
    V3(UniswapV3SwapEvent),
    V4(UniswapV4SwapEvent),
}

impl SwapEvent {
    pub fn block_number(&self) -> u64 {
        match self {
            SwapEvent::V2(event) => event.block_number,
            SwapEvent::V3(event) => event.block_number,
            SwapEvent::V4(event) => event.block_number,
        }
    }

    pub fn transaction_hash(&self) -> H256 {
        match self {
            SwapEvent::V2(event) => event.transaction_hash,
            SwapEvent::V3(event) => event.transaction_hash,
            SwapEvent::V4(event) => event.transaction_hash,
        }
    }

    pub fn description(&self) -> String {
        match self {
            SwapEvent::V2(event) => {
                format!(
                    "V2 Swap at {} | In: ({}, {}) Out: ({}, {}) | Block: {}",
                    event.pool_address,
                    event.amount0_in,
                    event.amount1_in,
                    event.amount0_out,
                    event.amount1_out,
                    event.block_number
                )
            }
            SwapEvent::V3(event) => {
                format!(
                    "V3 Swap at {} | Amounts: ({}, {}) | Tick: {} | Block: {}",
                    event.pool_address, event.amount0, event.amount1, event.tick, event.block_number
                )
            }
            SwapEvent::V4(event) => {
                format!(
                    "V4 Swap (PoolID: {:?}) | Amounts: ({}, {}) | Tick: {} | Block: {}",
                    event.pool_id, event.amount0, event.amount1, event.tick, event.block_number
                )
            }
        }
    }
}

pub mod event_signatures {
    use ethers::types::H256;

    pub fn uniswap_v2_swap() -> H256 {
        "0xd78ad95fa46c994b6551d0da85fc275fe613ce37657fb8d5e3d130840159d822"
            .parse()
            .unwrap()
    }

    pub fn uniswap_v3_swap() -> H256 {
        "0xc42079f94a6350d7e6235f29174924f928cc2ac818eb64fed8004e115fbcca67"
            .parse()
            .unwrap()
    }

    pub fn uniswap_v4_swap() -> H256 {
        "0x19b47279256b2a23a1665c810c8d55a1758940ee09377d4f8d26497a3577dc83"
            .parse()
            .unwrap()
    }
}
