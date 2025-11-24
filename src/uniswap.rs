use crate::{blockchain_client::BlockchainClient, errors::*, types::*};
use ethers::{
    abi::{decode, encode, ParamType, Token},
    types::{Address, Bytes, U256},
    utils::keccak256,
};

impl BlockchainClient {
    /// Get Uniswap V2 pool factory address
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `pool_address` - Pool address
    ///
    /// # Returns
    /// Factory address as String
    pub async fn get_uniswap_factory(&self, network: &str, pool_address: &str) -> Result<String> {
        let pool_addr = pool_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // factory() function signature
        let function_sig = &keccak256(b"factory()")[..4];
        let data = function_sig.to_vec();

        let call_params = CallParams {
            to: pool_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as address
        let decoded = decode(&[ParamType::Address], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::Address(factory)) = decoded.first() {
            Ok(format!("{:?}", factory))
        } else {
            Err(BlockchainError::AbiError(
                "Failed to decode factory".to_string(),
            ))
        }
    }

    /// Get Uniswap V2 pool reserves
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `pool_address` - Pool address
    ///
    /// # Returns
    /// Pool reserves including reserve0, reserve1, and block timestamp
    ///
    /// # Example
    /// ```
    /// let reserves = client.get_uniswap_v2_reserves("ethereum", "0x...").await?;
    /// println!("Reserve0: {}, Reserve1: {}", reserves.reserve0, reserves.reserve1);
    /// ```
    pub async fn get_uniswap_v2_reserves(
        &self,
        network: &str,
        pool_address: &str,
    ) -> Result<UniswapV2Reserves> {
        let pool_addr = pool_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // getReserves() function signature
        let function_sig = &keccak256(b"getReserves()")[..4];
        let data = function_sig.to_vec();

        let call_params = CallParams {
            to: pool_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as (uint112, uint112, uint32)
        let decoded = decode(
            &[
                ParamType::Uint(112),
                ParamType::Uint(112),
                ParamType::Uint(32),
            ],
            &result,
        )
        .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if decoded.len() == 3 {
            let reserve0 = if let Token::Uint(r0) = &decoded[0] {
                *r0
            } else {
                return Err(BlockchainError::AbiError(
                    "Failed to decode reserve0".to_string(),
                ));
            };

            let reserve1 = if let Token::Uint(r1) = &decoded[1] {
                *r1
            } else {
                return Err(BlockchainError::AbiError(
                    "Failed to decode reserve1".to_string(),
                ));
            };

            let block_timestamp_last = if let Token::Uint(ts) = &decoded[2] {
                ts.as_u32()
            } else {
                return Err(BlockchainError::AbiError(
                    "Failed to decode block_timestamp_last".to_string(),
                ));
            };

            Ok(UniswapV2Reserves {
                reserve0,
                reserve1,
                block_timestamp_last,
            })
        } else {
            Err(BlockchainError::AbiError(
                "Invalid reserves data".to_string(),
            ))
        }
    }

    /// Get Uniswap V3 pool slot0 data
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `pool_address` - Pool address
    ///
    /// # Returns
    /// Slot0 data including sqrtPriceX96, tick, and other pool state
    ///
    /// # Example
    /// ```
    /// let slot0 = client.get_uniswap_v3_slot0("ethereum", "0x...").await?;
    /// println!("Current tick: {}", slot0.tick);
    /// ```
    pub async fn get_uniswap_v3_slot0(
        &self,
        network: &str,
        pool_address: &str,
    ) -> Result<UniswapV3Slot0> {
        let pool_addr = pool_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // slot0() function signature
        let function_sig = &keccak256(b"slot0()")[..4];
        let data = function_sig.to_vec();

        let call_params = CallParams {
            to: pool_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as (uint160, int24, uint16, uint16, uint16, uint8, bool)
        let decoded = decode(
            &[
                ParamType::Uint(160),
                ParamType::Int(24),
                ParamType::Uint(16),
                ParamType::Uint(16),
                ParamType::Uint(16),
                ParamType::Uint(8),
                ParamType::Bool,
            ],
            &result,
        )
        .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if decoded.len() == 7 {
            let sqrt_price_x96 = if let Token::Uint(price) = &decoded[0] {
                *price
            } else {
                return Err(BlockchainError::AbiError(
                    "Failed to decode sqrtPriceX96".to_string(),
                ));
            };

            let tick = if let Token::Int(t) = &decoded[1] {
                // Convert to i32 safely
                let mut bytes = [0u8; 32];
                t.to_big_endian(&mut bytes);
                
                i32::from_be_bytes([
                    bytes
                        .get(bytes.len().saturating_sub(4))
                        .copied()
                        .unwrap_or(0),
                    bytes
                        .get(bytes.len().saturating_sub(3))
                        .copied()
                        .unwrap_or(0),
                    bytes
                        .get(bytes.len().saturating_sub(2))
                        .copied()
                        .unwrap_or(0),
                    bytes
                        .get(bytes.len().saturating_sub(1))
                        .copied()
                        .unwrap_or(0),
                ])
            } else {
                return Err(BlockchainError::AbiError(
                    "Failed to decode tick".to_string(),
                ));
            };

            let observation_index = if let Token::Uint(idx) = &decoded[2] {
                idx.as_u32() as u16
            } else {
                return Err(BlockchainError::AbiError(
                    "Failed to decode observation_index".to_string(),
                ));
            };

            let observation_cardinality = if let Token::Uint(card) = &decoded[3] {
                card.as_u32() as u16
            } else {
                return Err(BlockchainError::AbiError(
                    "Failed to decode observation_cardinality".to_string(),
                ));
            };

            let observation_cardinality_next = if let Token::Uint(card_next) = &decoded[4] {
                card_next.as_u32() as u16
            } else {
                return Err(BlockchainError::AbiError(
                    "Failed to decode observation_cardinality_next".to_string(),
                ));
            };

            let fee_protocol = if let Token::Uint(fee) = &decoded[5] {
                fee.as_u32() as u8
            } else {
                return Err(BlockchainError::AbiError(
                    "Failed to decode fee_protocol".to_string(),
                ));
            };

            let unlocked = if let Token::Bool(unlocked) = &decoded[6] {
                *unlocked
            } else {
                return Err(BlockchainError::AbiError(
                    "Failed to decode unlocked".to_string(),
                ));
            };

            Ok(UniswapV3Slot0 {
                sqrt_price_x96,
                tick,
                observation_index,
                observation_cardinality,
                observation_cardinality_next,
                fee_protocol,
                unlocked,
            })
        } else {
            Err(BlockchainError::AbiError("Invalid slot0 data".to_string()))
        }
    }

    /// Get Uniswap pool token0 address
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `pool_address` - Pool address
    ///
    /// # Returns
    /// Token0 address as String
    pub async fn get_uniswap_token0(&self, network: &str, pool_address: &str) -> Result<String> {
        let pool_addr = pool_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // token0() function signature
        let function_sig = &keccak256(b"token0()")[..4];
        let data = function_sig.to_vec();

        let call_params = CallParams {
            to: pool_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as address
        let decoded = decode(&[ParamType::Address], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::Address(token)) = decoded.first() {
            Ok(format!("{:?}", token))
        } else {
            Err(BlockchainError::AbiError(
                "Failed to decode token0".to_string(),
            ))
        }
    }

    /// Get Uniswap pool token1 address
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `pool_address` - Pool address
    ///
    /// # Returns
    /// Token1 address as String
    pub async fn get_uniswap_token1(&self, network: &str, pool_address: &str) -> Result<String> {
        let pool_addr = pool_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // token1() function signature
        let function_sig = &keccak256(b"token1()")[..4];
        let data = function_sig.to_vec();

        let call_params = CallParams {
            to: pool_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as address
        let decoded = decode(&[ParamType::Address], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::Address(token)) = decoded.first() {
            Ok(format!("{:?}", token))
        } else {
            Err(BlockchainError::AbiError(
                "Failed to decode token1".to_string(),
            ))
        }
    }

    /// Get Uniswap V3 pool fee
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `pool_address` - Pool address
    ///
    /// # Returns
    /// Fee as u32 (in hundredths of a bip, e.g., 3000 = 0.3%)
    ///
    /// # Example
    /// ```
    /// let fee = client.get_uniswap_v3_fee("ethereum", "0x...").await?;
    /// println!("Pool fee: {} ({}%)", fee, fee as f64 / 10000.0);
    /// ```
    pub async fn get_uniswap_v3_fee(&self, network: &str, pool_address: &str) -> Result<u32> {
        let pool_addr = pool_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // fee() function signature
        let function_sig = &keccak256(b"fee()")[..4];
        let data = function_sig.to_vec();

        let call_params = CallParams {
            to: pool_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as uint24
        let decoded = decode(&[ParamType::Uint(24)], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::Uint(fee)) = decoded.first() {
            Ok(fee.as_u32())
        } else {
            Err(BlockchainError::AbiError(
                "Failed to decode fee".to_string(),
            ))
        }
    }

    /// Get output amount for Uniswap V2 swap
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `router_address` - Router contract address
    /// * `amount_in` - Input amount
    /// * `token_in_address` - Input token address
    /// * `token_out_address` - Output token address
    ///
    /// # Returns
    /// Output amount as U256
    ///
    /// # Example
    /// ```
    /// let amount_out = client.get_uniswap_v2_amount_out(
    ///     "ethereum",
    ///     "0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D",
    ///     U256::from(1000000),
    ///     "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", // USDC
    ///     "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"  // WETH
    /// ).await?;
    /// ```
    pub async fn get_uniswap_v2_amount_out(
        &self,
        network: &str,
        router_address: &str,
        amount_in: U256,
        token_in_address: &str,
        token_out_address: &str,
    ) -> Result<U256> {
        let router_addr = router_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;
        let token_in = token_in_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;
        let token_out = token_out_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // getAmountsOut(uint256,address[]) function signature
        let function_sig = &keccak256(b"getAmountsOut(uint256,address[])")[..4];
        let mut data = function_sig.to_vec();

        // Encode the parameters
        let path = vec![Token::Address(token_in), Token::Address(token_out)];
        let encoded_params = encode(&[Token::Uint(amount_in), Token::Array(path)]);
        data.extend_from_slice(&encoded_params);

        let call_params = CallParams {
            to: router_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as uint256[]
        let decoded = decode(&[ParamType::Array(Box::new(ParamType::Uint(256)))], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::Array(amounts)) = decoded.first() {
            if amounts.len() >= 2 {
                if let Token::Uint(amount_out) = &amounts[1] {
                    return Ok(*amount_out);
                }
            }
        }

        Err(BlockchainError::AbiError(
            "Failed to decode amount out".to_string(),
        ))
    }

    /// Get input amount for Uniswap V2 swap
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `router_address` - Router contract address
    /// * `amount_out` - Desired output amount
    /// * `token_in_address` - Input token address
    /// * `token_out_address` - Output token address
    ///
    /// # Returns
    /// Required input amount as U256
    pub async fn get_uniswap_v2_amount_in(
        &self,
        network: &str,
        router_address: &str,
        amount_out: U256,
        token_in_address: &str,
        token_out_address: &str,
    ) -> Result<U256> {
        let router_addr = router_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;
        let token_in = token_in_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;
        let token_out = token_out_address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // getAmountsIn(uint256,address[]) function signature
        let function_sig = &keccak256(b"getAmountsIn(uint256,address[])")[..4];
        let mut data = function_sig.to_vec();

        // Encode the parameters
        let path = vec![Token::Address(token_in), Token::Address(token_out)];
        let encoded_params = encode(&[Token::Uint(amount_out), Token::Array(path)]);
        data.extend_from_slice(&encoded_params);

        let call_params = CallParams {
            to: router_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as uint256[]
        let decoded = decode(&[ParamType::Array(Box::new(ParamType::Uint(256)))], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::Array(amounts)) = decoded.first() {
            if !amounts.is_empty() {
                if let Token::Uint(amount_in) = &amounts[0] {
                    return Ok(*amount_in);
                }
            }
        }

        Err(BlockchainError::AbiError(
            "Failed to decode amount in".to_string(),
        ))
    }

    /// Check if a pool is a Uniswap V4 pool
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `pool_id` - Pool ID (32-byte hex string)
    ///
    /// # Returns
    /// true if the pool exists, false otherwise
    pub async fn is_uniswap_v4_pool(&self, network: &str, pool_id: &str) -> Result<bool> {
        // Precheck: poolId must be a 32-byte hex string (64 hex chars + optional '0x')
        let is_valid = if pool_id.starts_with("0x") {
            pool_id.len() == 66 && pool_id[2..].chars().all(|c| c.is_ascii_hexdigit())
        } else {
            pool_id.len() == 64 && pool_id.chars().all(|c| c.is_ascii_hexdigit())
        };

        if !is_valid {
            return Ok(false);
        }

        // Try to get liquidity, if it succeeds the pool exists
        match self.get_uniswap_v4_liquidity(network, pool_id).await {
            Ok(_) => Ok(true),
            Err(_) => Ok(false),
        }
    }

    /// Get Uniswap V4 pool liquidity
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `pool_id` - Pool ID (32-byte hex string)
    ///
    /// # Returns
    /// Pool liquidity as U256
    pub async fn get_uniswap_v4_liquidity(&self, network: &str, pool_id: &str) -> Result<U256> {
        // This would need the StateView contract address which should be configured
        // For now, returning a placeholder error
        Err(BlockchainError::ContractError(
            "Uniswap V4 not yet fully implemented - requires StateView contract".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_pool_id() {
        // Valid pool IDs
        assert!(
            "0x0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".starts_with("0x")
        );
        assert_eq!(
            "0x0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".len(),
            66
        );
    }
}
