use ethers::{
    abi::{decode, encode, Token, ParamType},
    providers::Middleware,
    types::{Address, Bytes, U256},
    utils::keccak256,
};
use crate::{blockchain_client::BlockchainClient, errors::*, types::CallParams};

impl BlockchainClient {
    /// Get ERC20 token balance for an address
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `token_address` - ERC20 token contract address
    /// * `owner_address` - Wallet address to check balance for
    ///
    /// # Returns
    /// Token balance in smallest unit (e.g., wei) as U256
    ///
    /// # Example
    /// ```
    /// let balance = client.get_token_balance(
    ///     "ethereum",
    ///     "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", // USDC
    ///     "0x742d35Cc6634C0532925a3b8D"
    /// ).await?;
    /// ```
    pub async fn get_token_balance(
        &self,
        network: &str,
        token_address: &str,
        owner_address: &str,
    ) -> Result<U256> {
        // Check if it's native token (zero address)
        if token_address == "0x0000000000000000000000000000000000000000" {
            return self.get_balance(network, owner_address).await;
        }

        let token_addr = token_address.parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;
        let owner_addr = owner_address.parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // balanceOf(address) function signature
        let function_sig = &keccak256(b"balanceOf(address)")[..4];
        let mut data = function_sig.to_vec();

        // Encode the owner address parameter
        let encoded_params = encode(&[Token::Address(owner_addr)]);
        data.extend_from_slice(&encoded_params);

        let call_params = CallParams {
            to: token_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as uint256
        let decoded = decode(&[ParamType::Uint(256)], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::Uint(balance)) = decoded.first() {
            Ok(*balance)
        } else {
            Err(BlockchainError::AbiError("Failed to decode balance".to_string()))
        }
    }

    /// Get ERC20 token decimals
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `token_address` - ERC20 token contract address
    ///
    /// # Returns
    /// Number of decimals as u8
    ///
    /// # Example
    /// ```
    /// let decimals = client.get_token_decimals("ethereum", "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48").await?;
    /// // Returns 6 for USDC
    /// ```
    pub async fn get_token_decimals(&self, network: &str, token_address: &str) -> Result<u8> {
        let token_addr = token_address.parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // decimals() function signature
        let function_sig = &keccak256(b"decimals()")[..4];
        let data = function_sig.to_vec();

        let call_params = CallParams {
            to: token_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as uint8
        let decoded = decode(&[ParamType::Uint(8)], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::Uint(decimals)) = decoded.first() {
            Ok(decimals.as_u32() as u8)
        } else {
            Err(BlockchainError::AbiError("Failed to decode decimals".to_string()))
        }
    }

    /// Get ERC20 token name
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `token_address` - ERC20 token contract address
    ///
    /// # Returns
    /// Token name as String
    ///
    /// # Example
    /// ```
    /// let name = client.get_token_name("ethereum", "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48").await?;
    /// // Returns "USD Coin"
    /// ```
    pub async fn get_token_name(&self, network: &str, token_address: &str) -> Result<String> {
        let token_addr = token_address.parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // name() function signature
        let function_sig = &keccak256(b"name()")[..4];
        let data = function_sig.to_vec();

        let call_params = CallParams {
            to: token_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as string
        let decoded = decode(&[ParamType::String], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::String(name)) = decoded.first() {
            Ok(name.clone())
        } else {
            Err(BlockchainError::AbiError("Failed to decode name".to_string()))
        }
    }

    /// Get ERC20 token symbol
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `token_address` - ERC20 token contract address
    ///
    /// # Returns
    /// Token symbol as String
    ///
    /// # Example
    /// ```
    /// let symbol = client.get_token_symbol("ethereum", "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48").await?;
    /// // Returns "USDC"
    /// ```
    pub async fn get_token_symbol(&self, network: &str, token_address: &str) -> Result<String> {
        let token_addr = token_address.parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // symbol() function signature
        let function_sig = &keccak256(b"symbol()")[..4];
        let data = function_sig.to_vec();

        let call_params = CallParams {
            to: token_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as string
        let decoded = decode(&[ParamType::String], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::String(symbol)) = decoded.first() {
            Ok(symbol.clone())
        } else {
            Err(BlockchainError::AbiError("Failed to decode symbol".to_string()))
        }
    }

    /// Get ERC20 token allowance
    ///
    /// # Arguments
    /// * `network` - Network name
    /// * `token_address` - ERC20 token contract address
    /// * `owner` - Owner address
    /// * `spender` - Spender address
    ///
    /// # Returns
    /// Allowance amount as U256
    ///
    /// # Example
    /// ```
    /// let allowance = client.get_token_allowance(
    ///     "ethereum",
    ///     "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48",
    ///     "0x742d35Cc6634C0532925a3b8D",
    ///     "0x1111111254fb6c44bAC0beD2854e76F90643097d"
    /// ).await?;
    /// ```
    pub async fn get_token_allowance(
        &self,
        network: &str,
        token_address: &str,
        owner: &str,
        spender: &str,
    ) -> Result<U256> {
        let token_addr = token_address.parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;
        let owner_addr = owner.parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;
        let spender_addr = spender.parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // allowance(address,address) function signature
        let function_sig = &keccak256(b"allowance(address,address)")[..4];
        let mut data = function_sig.to_vec();

        // Encode the parameters
        let encoded_params = encode(&[
            Token::Address(owner_addr),
            Token::Address(spender_addr),
        ]);
        data.extend_from_slice(&encoded_params);

        let call_params = CallParams {
            to: token_addr,
            data: Bytes::from(data),
        };

        let result = self.call(network, &call_params, None).await?;

        // Decode the result as uint256
        let decoded = decode(&[ParamType::Uint(256)], &result)
            .map_err(|e| BlockchainError::AbiError(e.to_string()))?;

        if let Some(Token::Uint(allowance)) = decoded.first() {
            Ok(*allowance)
        } else {
            Err(BlockchainError::AbiError("Failed to decode allowance".to_string()))
        }
    }

    /// Build ERC20 approve transaction data
    ///
    /// # Arguments
    /// * `spender` - Spender address
    /// * `amount` - Amount to approve
    ///
    /// # Returns
    /// Transaction data as Bytes
    ///
    /// # Example
    /// ```
    /// let data = BlockchainClient::build_erc20_approve(
    ///     "0x1111111254fb6c44bAC0beD2854e76F90643097d",
    ///     U256::max_value()
    /// )?;
    /// ```
    pub fn build_erc20_approve(spender: &str, amount: U256) -> Result<Bytes> {
        let spender_addr = spender.parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // approve(address,uint256) function signature
        let function_sig = &keccak256(b"approve(address,uint256)")[..4];
        let mut data = function_sig.to_vec();

        // Encode the parameters
        let encoded_params = encode(&[
            Token::Address(spender_addr),
            Token::Uint(amount),
        ]);
        data.extend_from_slice(&encoded_params);

        Ok(Bytes::from(data))
    }

    /// Build ERC20 transfer transaction data
    ///
    /// # Arguments
    /// * `recipient` - Recipient address
    /// * `amount` - Amount to transfer
    ///
    /// # Returns
    /// Transaction data as Bytes
    ///
    /// # Example
    /// ```
    /// let data = BlockchainClient::build_erc20_transfer(
    ///     "0x742d35Cc6634C0532925a3b8D",
    ///     U256::from(1000000) // 1 USDC (6 decimals)
    /// )?;
    /// ```
    pub fn build_erc20_transfer(recipient: &str, amount: U256) -> Result<Bytes> {
        let recipient_addr = recipient.parse::<Address>()
            .map_err(|e| BlockchainError::InvalidAddress(e.to_string()))?;

        // transfer(address,uint256) function signature
        let function_sig = &keccak256(b"transfer(address,uint256)")[..4];
        let mut data = function_sig.to_vec();

        // Encode the parameters
        let encoded_params = encode(&[
            Token::Address(recipient_addr),
            Token::Uint(amount),
        ]);
        data.extend_from_slice(&encoded_params);

        Ok(Bytes::from(data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_erc20_approve() {
        let data = BlockchainClient::build_erc20_approve(
            "0x1111111254fb6c44bAC0beD2854e76F90643097d",
            U256::max_value(),
        );
        assert!(data.is_ok());
        let bytes = data.unwrap();
        // First 4 bytes should be the function selector
        assert_eq!(bytes.len(), 68); // 4 bytes selector + 32 bytes address + 32 bytes amount
    }

    #[test]
    fn test_build_erc20_transfer() {
        let data = BlockchainClient::build_erc20_transfer(
            "0x742d35Cc6634C0532925a3b8D00000000000000",
            U256::from(1000000),
        );
        assert!(data.is_ok());
        let bytes = data.unwrap();
        assert_eq!(bytes.len(), 68);
    }
}
