use thiserror::Error;

#[derive(Error, Debug)]
pub enum BlockchainError {
    #[error("Provider error: {0}")]
    ProviderError(String),

    #[error("Contract error: {0}")]
    ContractError(String),

    #[error("Transaction error: {0}")]
    TransactionError(String),

    #[error("ABI error: {0}")]
    AbiError(String),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("Timeout error: {0}")]
    TimeoutError(String),

    #[error("Invalid address: {0}")]
    InvalidAddress(String),

    #[error("Ethers error: {0}")]
    EthersError(#[from] ethers::providers::ProviderError),

    #[error("Parse error: {0}")]
    ParseError(String),
}

pub type Result<T> = std::result::Result<T, BlockchainError>;
