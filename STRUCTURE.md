# Project Structure

```
arbitrage-bot/
├── src/                           # Rust source code
│   ├── lib.rs                     # Library exports
│   ├── blockchain_client.rs       # Blockchain RPC client
│   ├── arbitrage_builder.rs       # Arbitrage path builder
│   ├── erc20.rs                   # ERC20 operations
│   ├── uniswap.rs                 # Uniswap operations
│   ├── types.rs                   # Type definitions
│   ├── errors.rs                  # Error types
│   └── main.rs                    # Main entry point
│
├── examples/                      # Rust examples
│   ├── arbitrage_builder_example.rs
│   ├── clone_client.rs
│   └── execute_arbitrage.rs
│
├── docs/                          # Documentation
│   ├── guides/
│   │   ├── ARBITRAGE_BUILDER_GUIDE.md
│   │   ├── CLONE_USAGE.md
│   │   └── EXECUTE_GUIDE.md
│   ├── BUILDER_QUICKSTART.md
│   └── README.md                  # Source code documentation
│
├── contract/                      # Smart contracts
│   └── solidity/
│       ├── contracts/             # Solidity contracts
│       │   ├── UniversalArbitrageRouter.sol
│       │   ├── UniversalArbitrageSimulator.sol
│       │   ├── Commands.sol
│       │   ├── BytesLib.sol
│       │   ├── ExampleUsage.sol
│       │   └── interfaces/        # Contract interfaces
│       │       ├── IERC20.sol
│       │       ├── IUniswapV2Pair.sol
│       │       ├── IUniswapV3Pool.sol
│       │       ├── IUniswapV3SwapCallback.sol
│       │       ├── IUniswapV4PoolManager.sol
│       │       ├── IQuoterV2.sol
│       │       └── IQuoterV4.sol
│       ├── scripts/               # Deployment scripts
│       │   ├── deploy-router.ts
│       │   ├── deploy-simulator.ts
│       │   ├── deploy-all.ts
│       │   └── verify-contracts.ts
│       ├── docs/                  # Solidity documentation
│       │   ├── README.md
│       │   ├── CONTRACTS.md
│       │   ├── DEPLOYMENT.md
│       │   ├── HARDHAT_DEPLOYMENT.md
│       │   ├── QUICKSTART.md
│       │   ├── QUOTER_ADDRESSES.md
│       │   ├── SIMULATION_GUIDE.md
│       │   ├── TEST_GUIDE.md
│       │   ├── TYPESCRIPT_MIGRATION.md
│       │   └── STRUCTURE_FIX.md
│       ├── deployments/           # Deployment info
│       ├── hardhat.config.ts      # Hardhat configuration
│       ├── tsconfig.json          # TypeScript config
│       └── package.json           # Node dependencies
│
├── Cargo.toml                     # Rust dependencies
├── Cargo.lock                     # Rust lock file
└── README.md                      # Project README
```

## Directory Purposes

### `/src`
Rust source code for the arbitrage bot. Contains the core logic for:
- Blockchain client
- Arbitrage path builder with fluent API
- ERC20 and Uniswap operations

### `/examples`
Runnable examples demonstrating how to use the arbitrage bot:
- Building arbitrage paths
- Executing transactions
- Cloning clients for concurrent use

### `/docs`
All Rust-related documentation:
- `/docs/guides` - In-depth guides
- Quick references and API docs

### `/contract/solidity`
Smart contract implementation:
- `/contracts` - Solidity source files
- `/scripts` - Deployment and verification scripts
- `/docs` - Contract-specific documentation

## Running Examples

```bash
# Rust examples
cargo run --example arbitrage_builder_example
cargo run --example execute_arbitrage
cargo run --example clone_client

# Solidity deployment
cd contract/solidity
npx hardhat compile
npx hardhat run scripts/deploy-all.ts --network sepolia
```

## Testing

```bash
# Rust tests
cargo test

# Solidity tests
cd contract/solidity
npx hardhat test
```
