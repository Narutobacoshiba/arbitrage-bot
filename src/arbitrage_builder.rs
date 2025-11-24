use crate::{errors::*, types::*, BlockchainClient};
use ethers::{
    abi::{encode, Token},
    contract::abigen,
    middleware::SignerMiddleware,
    providers::{Middleware},
    signers::{LocalWallet, Signer},
    types::{
        transaction::eip2718::TypedTransaction, Address, Bytes, TransactionReceipt, H256, U256,
    },
};
use std::sync::Arc;

// Generate contract bindings
abigen!(
    UniversalArbitrageRouter,
    r#"[
        function execute(bytes calldata commands, bytes[] calldata inputs, uint256 amountIn, uint256 amountOutMinimum, address recipient) external returns (uint256 amountOut)
        function simulate(bytes calldata commands, bytes[] calldata inputs, uint256 amountIn) external view returns (uint256 estimatedAmountOut)
    ]"#,
);

abigen!(
    UniversalArbitrageSimulator,
    r#"[
        function simulate(bytes calldata commands, bytes[] calldata inputs, uint256 amountIn) external view returns (uint256 estimatedAmountOut)
        function simulateWithDetails(bytes calldata commands, bytes[] calldata inputs, uint256 amountIn) external view returns (uint256[] memory amountsOut)
    ]"#,
);

/// Command types matching the Solidity Commands library
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    V2SwapExactIn = 0x00,
    V3SwapExactIn = 0x01,
    V4SwapExactIn = 0x02,
}

impl Command {
    pub fn as_byte(&self) -> u8 {
        *self as u8
    }
}

/// Represents a single swap step in the arbitrage path
#[derive(Debug, Clone)]
pub struct SwapStep {
    pub command: Command,
    pub encoded_input: Vec<u8>,
}

/// Uniswap V4 PoolKey structure
#[derive(Debug, Clone)]
pub struct PoolKey {
    pub currency0: Address,
    pub currency1: Address,
    pub fee: u32,
    pub tick_spacing: i32,
    pub hooks: Address,
}

/// Builder for constructing arbitrage paths with fluent API
///
/// # Example
/// ```rust
/// let builder = ArbitragePathBuilder::new(client, network, router_address, simulator_address);
///
/// let path = builder
///     .add_v2_swap(pair_address, token_a, token_b)
///     .add_v3_swap(pool_address, token_b, token_c)
///     .add_v2_swap(pair_address_2, token_c, token_a)
///     .build();
///
/// let estimated_output = path.simulate(amount_in).await?;
/// let tx_hash = path.execute(amount_in, min_output, recipient).await?;
/// ```
pub struct ArbitragePathBuilder {
    client: Arc<BlockchainClient>,
    network: String,
    router_address: Address,
    simulator_address: Address,
    steps: Vec<SwapStep>,
}

impl ArbitragePathBuilder {
    /// Create a new ArbitragePathBuilder
    ///
    /// # Arguments
    /// * `client` - Blockchain client for making calls
    /// * `network` - Network name (e.g., "ethereum", "base", "arbitrum")
    /// * `router_address` - Address of the UniversalArbitrageRouter contract
    /// * `simulator_address` - Address of the UniversalArbitrageSimulator contract
    pub fn new(
        client: Arc<BlockchainClient>,
        network: String,
        router_address: Address,
        simulator_address: Address,
    ) -> Self {
        Self {
            client,
            network,
            router_address,
            simulator_address,
            steps: Vec::new(),
        }
    }

    /// Add a Uniswap V2 swap to the arbitrage path
    ///
    /// # Arguments
    /// * `pair` - Address of the Uniswap V2 pair contract
    /// * `token_in` - Address of the input token
    /// * `token_out` - Address of the output token
    ///
    /// # Returns
    /// Self for method chaining
    ///
    /// # Example
    /// ```rust
    /// builder.add_v2_swap(
    ///     "0x1234...".parse()?,
    ///     "0xA0b8...".parse()?,  // WETH
    ///     "0x6B17...".parse()?   // USDC
    /// )
    /// ```
    pub fn add_v2_swap(mut self, pair: Address, token_in: Address, token_out: Address) -> Self {
        // Encode as: abi.encodePacked(address pair, address tokenIn, address tokenOut)
        let mut encoded = Vec::new();
        encoded.extend_from_slice(&pair.as_bytes());
        encoded.extend_from_slice(&token_in.as_bytes());
        encoded.extend_from_slice(&token_out.as_bytes());

        self.steps.push(SwapStep {
            command: Command::V2SwapExactIn,
            encoded_input: encoded,
        });

        self
    }

    /// Add a Uniswap V3 swap to the arbitrage path
    ///
    /// # Arguments
    /// * `pool` - Address of the Uniswap V3 pool contract
    /// * `token_in` - Address of the input token
    /// * `token_out` - Address of the output token
    ///
    /// # Returns
    /// Self for method chaining
    ///
    /// # Example
    /// ```rust
    /// builder.add_v3_swap(
    ///     "0x5678...".parse()?,
    ///     "0xA0b8...".parse()?,  // WETH
    ///     "0x6B17...".parse()?   // USDC
    /// )
    /// ```
    pub fn add_v3_swap(mut self, pool: Address, token_in: Address, token_out: Address) -> Self {
        // Encode as: abi.encodePacked(address pool, address tokenIn, address tokenOut)
        let mut encoded = Vec::new();
        encoded.extend_from_slice(&pool.as_bytes());
        encoded.extend_from_slice(&token_in.as_bytes());
        encoded.extend_from_slice(&token_out.as_bytes());

        self.steps.push(SwapStep {
            command: Command::V3SwapExactIn,
            encoded_input: encoded,
        });

        self
    }

    /// Add a Uniswap V4 swap to the arbitrage path
    ///
    /// # Arguments
    /// * `pool_manager` - Address of the Uniswap V4 PoolManager contract
    /// * `pool_key` - Pool key structure containing currency pair, fee, tick spacing, and hooks
    /// * `zero_for_one` - True if swapping currency0 for currency1, false otherwise
    /// * `hook_data` - Optional hook data bytes
    ///
    /// # Returns
    /// Self for method chaining
    ///
    /// # Example
    /// ```rust
    /// builder.add_v4_swap(
    ///     "0x9abc...".parse()?,
    ///     PoolKey {
    ///         currency0: "0xA0b8...".parse()?,
    ///         currency1: "0x6B17...".parse()?,
    ///         fee: 3000,
    ///         tick_spacing: 60,
    ///         hooks: Address::zero(),
    ///     },
    ///     true,
    ///     vec![]
    /// )
    /// ```
    pub fn add_v4_swap(
        mut self,
        pool_manager: Address,
        pool_key: PoolKey,
        zero_for_one: bool,
        hook_data: Vec<u8>,
    ) -> Self {
        // Encode as: abi.encodePacked(
        //   address poolManager,
        //   address currency0,
        //   address currency1,
        //   uint24 fee,
        //   int24 tickSpacing,
        //   address hooks,
        //   bool zeroForOne,
        //   bytes hookData
        // )
        let mut encoded = Vec::new();
        encoded.extend_from_slice(&pool_manager.as_bytes());
        encoded.extend_from_slice(&pool_key.currency0.as_bytes());
        encoded.extend_from_slice(&pool_key.currency1.as_bytes());

        // Encode fee as 3 bytes (uint24)
        encoded.extend_from_slice(&pool_key.fee.to_be_bytes()[1..4]);

        // Encode tick_spacing as 3 bytes (int24)
        let tick_bytes = pool_key.tick_spacing.to_be_bytes();
        encoded.extend_from_slice(&tick_bytes[1..4]);

        encoded.extend_from_slice(&pool_key.hooks.as_bytes());
        encoded.push(if zero_for_one { 1 } else { 0 });
        encoded.extend_from_slice(&hook_data);

        self.steps.push(SwapStep {
            command: Command::V4SwapExactIn,
            encoded_input: encoded,
        });

        self
    }

    /// Get the number of swap steps in the path
    pub fn step_count(&self) -> usize {
        self.steps.len()
    }

    /// Check if the path is empty
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// Build the final ArbitragePath that can be simulated or executed
    ///
    /// # Returns
    /// ArbitragePath instance with encoded commands and inputs
    pub fn build(self) -> ArbitragePath {
        let commands: Vec<u8> = self.steps.iter().map(|step| step.command.as_byte()).collect();
        let inputs: Vec<Vec<u8>> = self.steps.iter().map(|step| step.encoded_input.clone()).collect();

        ArbitragePath {
            client: self.client,
            network: self.network,
            router_address: self.router_address,
            simulator_address: self.simulator_address,
            commands,
            inputs,
        }
    }
}

/// Finalized arbitrage path ready for simulation or execution
pub struct ArbitragePath {
    client: Arc<BlockchainClient>,
    network: String,
    router_address: Address,
    simulator_address: Address,
    commands: Vec<u8>,
    inputs: Vec<Vec<u8>>,
}

impl ArbitragePath {
    /// Simulate the arbitrage path to estimate output amount
    ///
    /// # Arguments
    /// * `amount_in` - Input amount in smallest token units
    ///
    /// # Returns
    /// Estimated output amount
    ///
    /// # Example
    /// ```rust
    /// let estimated_out = path.simulate(U256::from(1_000_000)).await?;
    /// println!("Expected output: {}", estimated_out);
    /// ```
    pub async fn simulate(&self, amount_in: U256) -> Result<U256> {
        let call_params = CallParams {
            to: self.simulator_address,
            data: self.encode_simulate_call(amount_in),
        };

        let result = self.client.call(&self.network, &call_params, None).await?;

        // Decode uint256 from result
        if result.len() < 32 {
            return Err(BlockchainError::ParseError("Invalid response length".to_string()));
        }

        Ok(U256::from_big_endian(&result[..32]))
    }

    /// Simulate with step-by-step details showing output at each swap
    ///
    /// # Arguments
    /// * `amount_in` - Input amount in smallest token units
    ///
    /// # Returns
    /// Vector of output amounts at each step
    ///
    /// # Example
    /// ```rust
    /// let step_outputs = path.simulate_with_details(U256::from(1_000_000)).await?;
    /// for (i, amount) in step_outputs.iter().enumerate() {
    ///     println!("After step {}: {}", i, amount);
    /// }
    /// ```
    pub async fn simulate_with_details(&self, amount_in: U256) -> Result<Vec<U256>> {
        let call_params = CallParams {
            to: self.simulator_address,
            data: self.encode_simulate_with_details_call(amount_in),
        };

        let result = self.client.call(&self.network, &call_params, None).await?;

        // Decode uint256[] from result
        // First 32 bytes: offset to array
        // Next 32 bytes: array length
        // Then: array elements (32 bytes each)
        if result.len() < 64 {
            return Err(BlockchainError::ParseError("Invalid response length".to_string()));
        }

        let array_length = U256::from_big_endian(&result[32..64]).as_usize();
        let mut amounts = Vec::with_capacity(array_length);

        for i in 0..array_length {
            let offset = 64 + (i * 32);
            if result.len() < offset + 32 {
                return Err(BlockchainError::ParseError("Invalid array length".to_string()));
            }
            amounts.push(U256::from_big_endian(&result[offset..offset + 32]));
        }

        Ok(amounts)
    }

    /// Get the encoded commands bytes
    pub fn get_commands(&self) -> Bytes {
        Bytes::from(self.commands.clone())
    }

    /// Get the encoded inputs as bytes array
    pub fn get_inputs(&self) -> Vec<Bytes> {
        self.inputs.iter().map(|input| Bytes::from(input.clone())).collect()
    }

    /// Encode the simulate() function call
    fn encode_simulate_call(&self, amount_in: U256) -> Bytes {
        // Function selector: simulate(bytes,bytes[],uint256)
        let selector = &ethers::utils::keccak256(b"simulate(bytes,bytes[],uint256)")[..4];

        let tokens = vec![
            Token::Bytes(self.commands.clone()),
            Token::Array(
                self.inputs.iter().map(|input| Token::Bytes(input.clone())).collect()
            ),
            Token::Uint(amount_in),
        ];

        let mut data = selector.to_vec();
        data.extend_from_slice(&encode(&tokens));

        Bytes::from(data)
    }

    /// Encode the simulateWithDetails() function call
    fn encode_simulate_with_details_call(&self, amount_in: U256) -> Bytes {
        // Function selector: simulateWithDetails(bytes,bytes[],uint256)
        let selector = &ethers::utils::keccak256(b"simulateWithDetails(bytes,bytes[],uint256)")[..4];

        let tokens = vec![
            Token::Bytes(self.commands.clone()),
            Token::Array(
                self.inputs.iter().map(|input| Token::Bytes(input.clone())).collect()
            ),
            Token::Uint(amount_in),
        ];

        let mut data = selector.to_vec();
        data.extend_from_slice(&encode(&tokens));

        Bytes::from(data)
    }

    /// Encode the execute() function call data for transaction submission
    ///
    /// # Arguments
    /// * `amount_in` - Input amount in smallest token units
    /// * `amount_out_minimum` - Minimum acceptable output amount (slippage protection)
    /// * `recipient` - Address to receive the output tokens
    ///
    /// # Returns
    /// Encoded transaction data ready to be signed and sent
    ///
    /// # Example
    /// ```rust
    /// let tx_data = path.encode_execute(
    ///     U256::from(1_000_000),
    ///     U256::from(950_000), // 5% slippage
    ///     recipient_address
    /// );
    /// // Use tx_data with your wallet to sign and send the transaction
    /// ```
    pub fn encode_execute(
        &self,
        amount_in: U256,
        amount_out_minimum: U256,
        recipient: Address,
    ) -> Bytes {
        // Function selector: execute(bytes,bytes[],uint256,uint256,address)
        let selector = &ethers::utils::keccak256(b"execute(bytes,bytes[],uint256,uint256,address)")[..4];

        let tokens = vec![
            Token::Bytes(self.commands.clone()),
            Token::Array(
                self.inputs.iter().map(|input| Token::Bytes(input.clone())).collect()
            ),
            Token::Uint(amount_in),
            Token::Uint(amount_out_minimum),
            Token::Address(recipient),
        ];

        let mut data = selector.to_vec();
        data.extend_from_slice(&encode(&tokens));

        Bytes::from(data)
    }

    /// Execute the arbitrage transaction on-chain
    ///
    /// # Arguments
    /// * `wallet` - Wallet to sign and send the transaction
    /// * `amount_in` - Input amount in smallest token units
    /// * `amount_out_minimum` - Minimum acceptable output amount (slippage protection)
    /// * `recipient` - Address to receive the output tokens
    ///
    /// # Returns
    /// Transaction hash (H256)
    ///
    /// # Example
    /// ```rust
    /// use ethers::signers::LocalWallet;
    ///
    /// let wallet: LocalWallet = "your_private_key".parse()?;
    /// let tx_hash = path.execute(
    ///     wallet,
    ///     U256::from(1_000_000),
    ///     U256::from(950_000), // 5% slippage
    ///     recipient_address
    /// ).await?;
    ///
    /// println!("Transaction sent: 0x{:x}", tx_hash);
    /// ```
    pub async fn execute(
        &self,
        wallet: LocalWallet,
        amount_in: U256,
        amount_out_minimum: U256,
        recipient: Address,
    ) -> Result<H256> {
        // Get provider
        let provider = self
            .client
            .get_provider(&self.network)
            .map_err(|e| BlockchainError::NetworkError(e.to_string()))?;

        // Create signer middleware
        let chain_id = provider
            .get_chainid()
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        let wallet = wallet.with_chain_id(chain_id.as_u64());
        let client = SignerMiddleware::new(provider.as_ref().clone(), wallet);

        // Build transaction
        let tx_data = self.encode_execute(amount_in, amount_out_minimum, recipient);

        let mut tx = TypedTransaction::default();
        tx.set_to(self.router_address);
        tx.set_data(tx_data);
        tx.set_from(client.address());

        // Estimate gas
        let gas_estimate = client
            .estimate_gas(&tx, None)
            .await
            .map_err(|e| BlockchainError::ProviderError(format!("Gas estimation failed: {}", e)))?;

        // Add 20% buffer to gas estimate
        let gas_limit = gas_estimate * 120 / 100;
        tx.set_gas(gas_limit);

        // Get gas price
        let gas_price = client
            .get_gas_price()
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;
        tx.set_gas_price(gas_price);

        // Send transaction
        let pending_tx = client
            .send_transaction(tx, None)
            .await
            .map_err(|e| BlockchainError::TransactionError(format!("Failed to send transaction: {}", e)))?;

        Ok(*pending_tx)
    }

    /// Execute the arbitrage transaction and wait for confirmation
    ///
    /// # Arguments
    /// * `wallet` - Wallet to sign and send the transaction
    /// * `amount_in` - Input amount in smallest token units
    /// * `amount_out_minimum` - Minimum acceptable output amount (slippage protection)
    /// * `recipient` - Address to receive the output tokens
    /// * `confirmations` - Number of block confirmations to wait for (recommended: 1-3)
    ///
    /// # Returns
    /// Transaction receipt with execution details
    ///
    /// # Example
    /// ```rust
    /// let receipt = path.execute_and_wait(
    ///     wallet,
    ///     amount_in,
    ///     amount_out_minimum,
    ///     recipient,
    ///     1  // Wait for 1 confirmation
    /// ).await?;
    ///
    /// if receipt.status == Some(1.into()) {
    ///     println!("✅ Transaction successful!");
    ///     println!("Gas used: {}", receipt.gas_used.unwrap_or_default());
    /// } else {
    ///     println!("❌ Transaction failed");
    /// }
    /// ```
    pub async fn execute_and_wait(
        &self,
        wallet: LocalWallet,
        amount_in: U256,
        amount_out_minimum: U256,
        recipient: Address,
        confirmations: usize,
    ) -> Result<TransactionReceipt> {
        // Get provider
        let provider = self
            .client
            .get_provider(&self.network)
            .map_err(|e| BlockchainError::NetworkError(e.to_string()))?;

        // Create signer middleware
        let chain_id = provider
            .get_chainid()
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        let wallet = wallet.with_chain_id(chain_id.as_u64());
        let client = SignerMiddleware::new(provider.as_ref().clone(), wallet);

        // Build transaction
        let tx_data = self.encode_execute(amount_in, amount_out_minimum, recipient);

        let mut tx = TypedTransaction::default();
        tx.set_to(self.router_address);
        tx.set_data(tx_data);
        tx.set_from(client.address());

        // Estimate gas
        let gas_estimate = client
            .estimate_gas(&tx, None)
            .await
            .map_err(|e| BlockchainError::ProviderError(format!("Gas estimation failed: {}", e)))?;

        // Add 20% buffer to gas estimate
        let gas_limit = gas_estimate * 120 / 100;
        tx.set_gas(gas_limit);

        // Get gas price
        let gas_price = client
            .get_gas_price()
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;
        tx.set_gas_price(gas_price);

        // Send transaction and wait for confirmation
        let pending_tx = client
            .send_transaction(tx, None)
            .await
            .map_err(|e| BlockchainError::TransactionError(format!("Failed to send transaction: {}", e)))?;

        let receipt = pending_tx
            .confirmations(confirmations)
            .await
            .map_err(|e| BlockchainError::TransactionError(format!("Failed to get receipt: {}", e)))?
            .ok_or_else(|| BlockchainError::TransactionError("Receipt not found".to_string()))?;

        Ok(receipt)
    }

    /// Execute with custom gas parameters for advanced users
    ///
    /// # Arguments
    /// * `wallet` - Wallet to sign and send the transaction
    /// * `amount_in` - Input amount in smallest token units
    /// * `amount_out_minimum` - Minimum acceptable output amount (slippage protection)
    /// * `recipient` - Address to receive the output tokens
    /// * `gas_limit` - Optional custom gas limit (None = auto estimate + 20%)
    /// * `gas_price` - Optional custom gas price (None = current network gas price)
    ///
    /// # Returns
    /// Transaction hash (H256)
    ///
    /// # Example
    /// ```rust
    /// // Execute with custom gas price (e.g., for faster inclusion)
    /// let tx_hash = path.execute_with_gas(
    ///     wallet,
    ///     amount_in,
    ///     amount_out_minimum,
    ///     recipient,
    ///     Some(U256::from(500_000)),  // Custom gas limit
    ///     Some(U256::from(50_000_000_000u64))  // 50 gwei
    /// ).await?;
    /// ```
    pub async fn execute_with_gas(
        &self,
        wallet: LocalWallet,
        amount_in: U256,
        amount_out_minimum: U256,
        recipient: Address,
        gas_limit: Option<U256>,
        gas_price: Option<U256>,
    ) -> Result<H256> {
        // Get provider
        let provider = self
            .client
            .get_provider(&self.network)
            .map_err(|e| BlockchainError::NetworkError(e.to_string()))?;

        // Create signer middleware
        let chain_id = provider
            .get_chainid()
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        let wallet = wallet.with_chain_id(chain_id.as_u64());
        let client = SignerMiddleware::new(provider.as_ref().clone(), wallet);

        // Build transaction
        let tx_data = self.encode_execute(amount_in, amount_out_minimum, recipient);

        let mut tx = TypedTransaction::default();
        tx.set_to(self.router_address);
        tx.set_data(tx_data);
        tx.set_from(client.address());

        // Set gas limit
        let gas = if let Some(limit) = gas_limit {
            limit
        } else {
            let gas_estimate = client
                .estimate_gas(&tx, None)
                .await
                .map_err(|e| BlockchainError::ProviderError(format!("Gas estimation failed: {}", e)))?;
            gas_estimate * 120 / 100
        };
        tx.set_gas(gas);

        // Set gas price
        let price = if let Some(p) = gas_price {
            p
        } else {
            client
                .get_gas_price()
                .await
                .map_err(|e| BlockchainError::ProviderError(e.to_string()))?
        };
        tx.set_gas_price(price);

        // Send transaction
        let pending_tx = client
            .send_transaction(tx, None)
            .await
            .map_err(|e| BlockchainError::TransactionError(format!("Failed to send transaction: {}", e)))?;

        Ok(*pending_tx)
    }

    /// Get router contract address
    pub fn router_address(&self) -> Address {
        self.router_address
    }

    /// Get simulator contract address
    pub fn simulator_address(&self) -> Address {
        self.simulator_address
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_encoding() {
        assert_eq!(Command::V2SwapExactIn.as_byte(), 0x00);
        assert_eq!(Command::V3SwapExactIn.as_byte(), 0x01);
        assert_eq!(Command::V4SwapExactIn.as_byte(), 0x02);
    }

    #[test]
    fn test_builder_empty() {
        let client = Arc::new(BlockchainClient::new());
        let builder = ArbitragePathBuilder::new(
            client,
            "ethereum".to_string(),
            Address::zero(),
            Address::zero(),
        );

        assert_eq!(builder.step_count(), 0);
        assert!(builder.is_empty());
    }

    #[test]
    fn test_builder_add_swaps() {
        let client = Arc::new(BlockchainClient::new());
        let builder = ArbitragePathBuilder::new(
            client,
            "ethereum".to_string(),
            Address::zero(),
            Address::zero(),
        );

        let builder = builder
            .add_v2_swap(Address::zero(), Address::zero(), Address::zero())
            .add_v3_swap(Address::zero(), Address::zero(), Address::zero());

        assert_eq!(builder.step_count(), 2);
        assert!(!builder.is_empty());

        let path = builder.build();
        assert_eq!(path.commands.len(), 2);
        assert_eq!(path.commands[0], 0x00); // V2
        assert_eq!(path.commands[1], 0x01); // V3
    }

    #[test]
    fn test_v2_encoding() {
        let pair = "0x1234567890123456789012345678901234567890".parse::<Address>().unwrap();
        let token_in = "0xabcdefabcdefabcdefabcdefabcdefabcdefabcd".parse::<Address>().unwrap();
        let token_out = "0x9876543210987654321098765432109876543210".parse::<Address>().unwrap();

        let client = Arc::new(BlockchainClient::new());
        let builder = ArbitragePathBuilder::new(
            client,
            "ethereum".to_string(),
            Address::zero(),
            Address::zero(),
        );

        let builder = builder.add_v2_swap(pair, token_in, token_out);
        let path = builder.build();

        // V2 input should be 60 bytes (3 addresses * 20 bytes)
        assert_eq!(path.inputs[0].len(), 60);
    }
}
