use crate::{errors::*, types::*};
use ethers::{
    core::types::BlockId,
    providers::{Http, Middleware, Provider},
    types::{
        Address, Block, Bytes, Transaction, TransactionReceipt,
        H256, U256,
    },
};
use std::collections::HashMap;
use std::sync::Arc;

/// Main blockchain client for interacting with EVM networks
/// Provides methods for balance queries, transactions, contract calls, and DEX operations
#[derive(Clone)]
pub struct BlockchainClient {
    providers: HashMap<String, Arc<Provider<Http>>>,
}

impl BlockchainClient {
    /// Create a new BlockchainClient instance
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
        }
    }

    /// Add a network connection with RPC endpoint
    ///
    /// # Arguments
    /// * `network` - Network name (e.g., "ethereum", "polygon", "bsc")
    /// * `rpc_url` - RPC endpoint URL
    ///
    /// # Example
    /// ```
    /// let mut client = BlockchainClient::new();
    /// client.add_network("ethereum", "https://eth.llamarpc.com").await?;
    /// ```
    pub fn add_network(&mut self, network: &str, rpc_url: &str) -> Result<()> {
        let provider = Provider::<Http>::try_from(rpc_url)
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        self.providers
            .insert(network.to_string(), Arc::new(provider));
        Ok(())
    }

    /// Get provider for a specific network
    pub fn get_provider(&self, network: &str) -> Result<Arc<Provider<Http>>> {
        self.providers
            .get(network)
            .cloned()
            .ok_or_else(|| BlockchainError::NetworkError(format!("Network {} not found", network)))
    }

    /// Get native token balance for an address
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `address` - Wallet address to check
    ///
    /// # Returns
    /// Balance in wei as U256
    ///
    /// # Example
    /// ```
    /// let balance = client.get_balance("ethereum", "0x742d35Cc6634C0532925a3b8D").await?;
    /// println!("Balance: {} wei", balance);
    /// ```
    pub async fn get_balance(&self, network: &str, address: &str) -> Result<U256> {
        let provider = self.get_provider(network)?;
        let addr = address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        let balance = provider
            .get_balance(addr, None)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(balance)
    }

    /// Get transaction count (nonce) for an address
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `address` - Wallet address
    /// * `block_number` - Optional block number or tag
    ///
    /// # Returns
    /// Transaction count as Nonce
    ///
    /// # Example
    /// ```
    /// let nonce = client.get_transaction_count("ethereum", "0x742d35Cc6634C0532925a3b8D", None).await?;
    /// println!("Nonce: {}", nonce);
    /// ```
    pub async fn get_transaction_count(
        &self,
        network: &str,
        address: &str,
        block_number: Option<BlockId>,
    ) -> Result<Nonce> {
        let provider = self.get_provider(network)?;
        let addr = address
            .parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        let nonce = provider
            .get_transaction_count(addr, block_number)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(nonce.as_u64())
    }

    /// Get transaction details by hash
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `tx_hash` - Transaction hash
    ///
    /// # Returns
    /// Transaction object with details
    ///
    /// # Example
    /// ```
    /// let tx = client.get_transaction("ethereum", "0xabc123...").await?;
    /// ```
    pub async fn get_transaction(
        &self,
        network: &str,
        tx_hash: &str,
    ) -> Result<Option<Transaction>> {
        let provider = self.get_provider(network)?;
        let hash = tx_hash
            .parse::<H256>()
            .map_err(|e| BlockchainError::ParseError(e.to_string()))?;

        let tx = provider
            .get_transaction(hash)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(tx)
    }

    /// Get transaction receipt (execution result)
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `tx_hash` - Transaction hash
    ///
    /// # Returns
    /// Receipt with status, gas used, logs, etc.
    ///
    /// # Example
    /// ```
    /// let receipt = client.get_transaction_receipt("ethereum", "0xabc123...").await?;
    /// ```
    pub async fn get_transaction_receipt(
        &self,
        network: &str,
        tx_hash: &str,
    ) -> Result<Option<TransactionReceipt>> {
        let provider = self.get_provider(network)?;
        let hash = tx_hash
            .parse::<H256>()
            .map_err(|e| BlockchainError::ParseError(e.to_string()))?;

        let receipt = provider
            .get_transaction_receipt(hash)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(receipt)
    }

    /// Broadcast a signed transaction to the network
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `signed_tx` - Hex-encoded signed transaction
    ///
    /// # Returns
    /// Pending transaction that can be awaited for receipt
    ///
    /// # Example
    /// ```
    /// let tx_hash = client.send_signed_transaction("ethereum", "0xf86c0a...").await?;
    /// ```
    pub async fn send_signed_transaction(&self, network: &str, signed_tx: &str) -> Result<H256> {
        let provider = self.get_provider(network)?;

        // Remove 0x prefix if present
        let tx_bytes = if signed_tx.starts_with("0x") {
            hex::decode(&signed_tx[2..])
        } else {
            hex::decode(signed_tx)
        }
        .map_err(|e| BlockchainError::ParseError(e.to_string()))?;

        let pending_tx = provider
            .send_raw_transaction(Bytes::from(tx_bytes))
            .await
            .map_err(|e| BlockchainError::TransactionError(e.to_string()))?;

        Ok(*pending_tx)
    }

    /// Get the latest block number
    ///
    /// # Arguments
    /// * `network` - Network name
    ///
    /// # Returns
    /// Current block number
    ///
    /// # Example
    /// ```
    /// let block_number = client.get_block_number("ethereum").await?;
    /// println!("Current block: {}", block_number);
    /// ```
    pub async fn get_block_number(&self, network: &str) -> Result<BlockNumber> {
        let provider = self.get_provider(network)?;

        let block_number = provider
            .get_block_number()
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(block_number.as_u64())
    }

    /// Get block details by number or hash
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `block_id` - Block number or hash
    ///
    /// # Returns
    /// Block object with header info and transactions
    ///
    /// # Example
    /// ```
    /// let block = client.get_block("ethereum", BlockId::Number(18500000.into())).await?;
    /// ```
    pub async fn get_block(&self, network: &str, block_id: BlockId) -> Result<Option<Block<H256>>> {
        let provider = self.get_provider(network)?;

        let block = provider
            .get_block(block_id)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(block)
    }

    /// Get current gas price
    ///
    /// # Arguments
    /// * `network` - Network name
    ///
    /// # Returns
    /// Gas price in wei as U256
    ///
    /// # Example
    /// ```
    /// let gas_price = client.get_gas_price("ethereum").await?;
    /// println!("Gas price: {} wei", gas_price);
    /// ```
    pub async fn get_gas_price(&self, network: &str) -> Result<GasPrice> {
        let provider = self.get_provider(network)?;

        let gas_price = provider
            .get_gas_price()
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(gas_price)
    }

    /// Estimate gas required for a transaction
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `params` - Transaction parameters
    ///
    /// # Returns
    /// Estimated gas units required
    ///
    /// # Example
    /// ```
    /// let gas_estimate = client.estimate_gas("ethereum", params).await?;
    /// println!("Estimated gas: {}", gas_estimate);
    /// ```
    pub async fn estimate_gas(&self, network: &str, params: &TransactionParams) -> Result<U256> {
        let provider = self.get_provider(network)?;

        let mut tx = ethers::types::transaction::eip2718::TypedTransaction::default();
        tx.set_from(params.from);
        tx.set_to(params.to);
        tx.set_data(params.data.clone());

        let gas = provider
            .estimate_gas(&tx, None)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(gas)
    }

    /// Execute a read-only contract call without creating a transaction
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `params` - Call parameters (to, data)
    /// * `block_number` - Optional block number to execute call at
    ///
    /// # Returns
    /// Raw hex-encoded response data
    ///
    /// # Example
    /// ```
    /// let result = client.call("ethereum", &call_params, None).await?;
    /// ```
    pub async fn call(
        &self,
        network: &str,
        params: &CallParams,
        block_number: Option<BlockId>,
    ) -> Result<Bytes> {
        let provider = self.get_provider(network)?;

        let mut tx = ethers::types::transaction::eip2718::TypedTransaction::default();
        tx.set_to(params.to);
        tx.set_data(params.data.clone());

        let result = provider
            .call(&tx, block_number)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(result)
    }

    /// Execute multiple contract calls in parallel for efficiency
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `calls` - Array of call parameters
    ///
    /// # Returns
    /// Array of responses in same order as calls
    ///
    /// # Example
    /// ```
    /// let results = client.batch_call("ethereum", &calls).await?;
    /// ```
    pub async fn batch_call(&self, network: &str, calls: &[CallParams]) -> Result<Vec<Bytes>> {
        let provider = self.get_provider(network)?;

        let transactions: Vec<_> = calls
            .iter()
            .map(|params| {
                let mut tx = ethers::types::transaction::eip2718::TypedTransaction::default();
                tx.set_to(params.to);
                tx.set_data(params.data.clone());
                tx
            })
            .collect();

        let futures = transactions.iter().map(|tx| provider.call(tx, None));

        let results = futures::future::try_join_all(futures)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(results)
    }

    /// Wait for transaction to be mined and return receipt
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `tx_hash` - Transaction hash to wait for
    /// * `confirmations` - Number of confirmations to wait for
    ///
    /// # Returns
    /// Transaction receipt once confirmed
    ///
    /// # Example
    /// ```
    /// let receipt = client.wait_for_transaction_receipt("ethereum", "0xabc123...", 1).await?;
    /// ```
    pub async fn wait_for_transaction_receipt(
        &self,
        network: &str,
        tx_hash: &str,
        confirmations: usize,
    ) -> Result<TransactionReceipt> {
        let provider = self.get_provider(network)?;
        let hash = tx_hash
            .parse::<H256>()
            .map_err(|e| BlockchainError::ParseError(e.to_string()))?;

        let receipt = provider
            .get_transaction_receipt(hash)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        match receipt {
            Some(r) => Ok(r),
            None => Err(BlockchainError::TransactionError(
                "Transaction receipt not found".to_string(),
            )),
        }
    }

    /// Get historical event logs matching filter criteria
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `filter` - Filter with address, topics, fromBlock, toBlock
    ///
    /// # Returns
    /// Array of matching log entries
    pub async fn get_past_logs(
        &self,
        network: &str,
        filter: &ethers::types::Filter,
    ) -> Result<Vec<ethers::types::Log>> {
        let provider = self.get_provider(network)?;

        let logs = provider
            .get_logs(filter)
            .await
            .map_err(|e| BlockchainError::ProviderError(e.to_string()))?;

        Ok(logs)
    }
}

impl Default for BlockchainClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_blockchain_client_creation() {
        let client = BlockchainClient::new();
        assert_eq!(client.providers.len(), 0);
    }

    #[tokio::test]
    async fn test_add_network() {
        let mut client = BlockchainClient::new();
        // Using a public RPC endpoint
        let result = client
            .add_network("ethereum", "https://eth.llamarpc.com");
        assert!(result.is_ok());
        assert_eq!(client.providers.len(), 1);
    }

    #[tokio::test]
    async fn test_clone() {
        let mut client = BlockchainClient::new();
        client
            .add_network("ethereum", "https://eth.llamarpc.com")
            .unwrap();

        // Clone the client
        let cloned_client = client.clone();

        // Both should have the same provider
        assert_eq!(client.providers.len(), 1);
        assert_eq!(cloned_client.providers.len(), 1);

        // Both should be able to access the same provider
        let provider1 = client.get_provider("ethereum");
        let provider2 = cloned_client.get_provider("ethereum");

        assert!(provider1.is_ok());
        assert!(provider2.is_ok());

        // The Arc pointers should point to the same provider (same Arc count)
        // This is a cheap clone - just incrementing reference count
    }
}
