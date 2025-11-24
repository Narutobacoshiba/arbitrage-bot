# Arbitrage Bot - Blockchain Client (Rust)

A high-performance Rust implementation of an EVM blockchain client for interacting with Ethereum and other EVM-compatible networks. This is a port of the TypeScript EVM RPC implementation from `/src/shared/network/rpc`.

## Features

### Core RPC Operations
- ✅ Network connection management with multiple RPC endpoints
- ✅ Native token balance queries
- ✅ Transaction operations (get, send, wait for receipt)
- ✅ Block queries (by number or hash)
- ✅ Gas price and gas estimation
- ✅ Contract calls (single and batch)
- ✅ Event log queries

### ERC20 Token Operations
- ✅ Get token balance
- ✅ Get token decimals
- ✅ Get token name
- ✅ Get token symbol
- ✅ Get token allowance
- ✅ Build approve transaction data
- ✅ Build transfer transaction data

### Uniswap/DEX Operations
- ✅ Uniswap V2 pool reserves
- ✅ Uniswap V2 token queries (token0, token1)
- ✅ Uniswap V2 amount calculations (getAmountsOut, getAmountsIn)
- ✅ Uniswap V3 slot0 data
- ✅ Uniswap V3 pool fee
- ✅ Uniswap V3 token queries
- ✅ Uniswap V4 pool validation
- 🔄 PancakeSwap support (can be added similarly)
- 🔄 StoryHunt support (can be added similarly)

## Architecture

The client is organized into modular components:

```
src/
├── lib.rs                  # Main library exports
├── blockchain_client.rs    # Core blockchain client with RPC methods
├── erc20.rs               # ERC20 token operations
├── uniswap.rs             # Uniswap/DEX operations
├── types.rs               # Type definitions
├── errors.rs              # Error handling
└── main.rs                # Demo application
```

## Usage

### Basic Setup

```rust
use arbitrage_bot::BlockchainClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a new client
    let mut client = BlockchainClient::new();

    // Add network connection
    client.add_network("ethereum", "https://eth.llamarpc.com").await?;

    Ok(())
}
```

### Get ETH Balance

```rust
let balance = client.get_balance(
    "ethereum",
    "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"
).await?;

println!("Balance: {} wei", balance);
```

### Get ERC20 Token Balance

```rust
let usdc_address = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";
let holder_address = "0x47ac0Fb4F2D84898e4D9E7b4DaB3C24507a6D503";

let balance = client.get_token_balance(
    "ethereum",
    usdc_address,
    holder_address
).await?;

let decimals = client.get_token_decimals("ethereum", usdc_address).await?;
let human_readable = balance.as_u128() as f64 / 10_f64.powi(decimals as i32);

println!("USDC Balance: {}", human_readable);
```

### Get Uniswap V2 Pool Reserves

```rust
let pool_address = "0xB4e16d0168e52d35CaCD2c6185b44281Ec28C9Dc"; // USDC-WETH

let reserves = client.get_uniswap_v2_reserves("ethereum", pool_address).await?;

println!("Reserve0: {}", reserves.reserve0);
println!("Reserve1: {}", reserves.reserve1);
```

### Get Uniswap V3 Pool Data

```rust
let pool_address = "0x88e6A0c2dDD26FEEb64F039a2c41296FcB3f5640"; // USDC-WETH 0.05%

let slot0 = client.get_uniswap_v3_slot0("ethereum", pool_address).await?;

println!("Current tick: {}", slot0.tick);
println!("SqrtPriceX96: {}", slot0.sqrt_price_x96);

let fee = client.get_uniswap_v3_fee("ethereum", pool_address).await?;
println!("Pool fee: {}%", fee as f64 / 10000.0);
```

### Calculate Swap Amounts

```rust
use ethers::types::U256;

let router_address = "0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D";
let amount_in = U256::from(1_000_000); // 1 USDC

let amount_out = client.get_uniswap_v2_amount_out(
    "ethereum",
    router_address,
    amount_in,
    "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", // USDC
    "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"  // WETH
).await?;

println!("Amount out: {} wei", amount_out);
```

### Batch Calls

```rust
use arbitrage_bot::CallParams;
use ethers::types::Bytes;

let calls = vec![
    CallParams { to: token_address, data: balance_call_data },
    CallParams { to: token_address, data: decimals_call_data },
];

let results = client.batch_call("ethereum", &calls).await?;
```

## Running the Demo

```bash
cd ~/arbitrage-bot
cargo run
```

The demo will showcase:
1. Getting ETH balance
2. Getting current block number
3. Getting gas price
4. Getting ERC20 token balance
5. Getting token decimals
6. Getting token symbol
7. Getting Uniswap V2 pool reserves
8. Getting Uniswap V3 pool data
9. Getting Uniswap V3 pool fee
10. Building ERC20 approve transaction data

## Building for Production

```bash
# Build optimized binary
cargo build --release

# Run tests
cargo test

# Check code
cargo check
```

## Dependencies

- **ethers** (v2.0) - Ethereum library for Rust
- **tokio** (v1.0) - Async runtime
- **serde** (v1.0) - Serialization framework
- **thiserror** (v1.0) - Error handling
- **hex** (v0.4) - Hex encoding/decoding
- **futures** (v0.3) - Async utilities

## Differences from TypeScript Implementation

1. **Type Safety**: Rust's strong type system provides compile-time guarantees
2. **Performance**: Native compiled code offers better performance than JavaScript
3. **Memory Safety**: No garbage collector, manual memory management with compile-time checks
4. **Async Model**: Uses Rust's async/await with tokio runtime instead of Node.js event loop
5. **Error Handling**: Uses Result types instead of try/catch
6. **ABI Encoding**: Manual ABI encoding using ethers-rs instead of Web3.js

## Extending the Client

### Adding a New Network

```rust
client.add_network("polygon", "https://polygon-rpc.com").await?;
```

### Adding Custom Contract Calls

```rust
use ethers::utils::keccak256;
use ethers::abi::{encode, Token};

// Build custom function call
let function_sig = &keccak256(b"myFunction(uint256)")[..4];
let mut data = function_sig.to_vec();
data.extend_from_slice(&encode(&[Token::Uint(U256::from(123))]));

let call_params = CallParams {
    to: contract_address,
    data: Bytes::from(data),
};

let result = client.call("ethereum", &call_params, None).await?;
```

## Error Handling

The client uses a custom error type `BlockchainError` with variants for different error categories:

```rust
pub enum BlockchainError {
    ProviderError(String),
    ContractError(String),
    TransactionError(String),
    AbiError(String),
    NetworkError(String),
    TimeoutError(String),
    InvalidAddress(String),
    EthersError(ProviderError),
    ParseError(String),
}
```

## Testing

Run the test suite:

```bash
cargo test
```

Run with verbose output:

```bash
cargo test -- --nocapture
```

## Performance Considerations

- Connection pooling: Reuses provider connections across calls
- Batch calls: Reduces RPC round trips
- Async operations: Non-blocking I/O for concurrent operations
- Zero-copy parsing where possible

## Future Enhancements

- [ ] PancakeSwap V2/V3 operations
- [ ] StoryHunt operations
- [ ] Permit2 support
- [ ] Uniswap V4 full implementation
- [ ] Transaction signing and wallet management
- [ ] Retry logic with exponential backoff
- [ ] RPC endpoint health checking and fallback
- [ ] WebSocket support for real-time updates
- [ ] Multi-call aggregation contracts (e.g., Multicall3)

## License

MIT

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.
