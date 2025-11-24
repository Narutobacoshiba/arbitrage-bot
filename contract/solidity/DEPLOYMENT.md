# Deployment Guide

This guide covers deploying the Universal Arbitrage Router to various EVM networks.

## Prerequisites

- Node.js 16+ or Foundry installed
- Private key with ETH for gas fees
- RPC endpoint for target network

## Method 1: Using Hardhat

### Setup

```bash
npm install --save-dev hardhat @nomicfoundation/hardhat-toolbox
npx hardhat init
```

### hardhat.config.js

```javascript
require("@nomicfoundation/hardhat-toolbox");

module.exports = {
  solidity: {
    version: "0.8.20",
    settings: {
      optimizer: {
        enabled: true,
        runs: 1000000  // Optimize for gas efficiency
      }
    }
  },
  networks: {
    mainnet: {
      url: process.env.MAINNET_RPC_URL,
      accounts: [process.env.PRIVATE_KEY]
    },
    arbitrum: {
      url: process.env.ARBITRUM_RPC_URL,
      accounts: [process.env.PRIVATE_KEY]
    },
    base: {
      url: process.env.BASE_RPC_URL,
      accounts: [process.env.PRIVATE_KEY]
    }
  }
};
```

### scripts/deploy.js

```javascript
const hre = require("hardhat");

async function main() {
  console.log("Deploying UniversalArbitrageRouter...");

  const UniversalArbitrageRouter = await hre.ethers.getContractFactory("UniversalArbitrageRouter");
  const router = await UniversalArbitrageRouter.deploy();

  await router.deployed();

  console.log("UniversalArbitrageRouter deployed to:", router.address);

  // Wait for a few block confirmations
  console.log("Waiting for block confirmations...");
  await router.deployTransaction.wait(5);

  // Verify on Etherscan
  if (process.env.ETHERSCAN_API_KEY) {
    console.log("Verifying contract on Etherscan...");
    await hre.run("verify:verify", {
      address: router.address,
      constructorArguments: []
    });
  }

  console.log("Deployment complete!");
}

main()
  .then(() => process.exit(0))
  .catch((error) => {
    console.error(error);
    process.exit(1);
  });
```

### Deploy

```bash
# Set environment variables
export MAINNET_RPC_URL="https://eth-mainnet.alchemyapi.io/v2/YOUR-KEY"
export PRIVATE_KEY="your-private-key"
export ETHERSCAN_API_KEY="your-etherscan-api-key"

# Deploy to mainnet
npx hardhat run scripts/deploy.js --network mainnet

# Deploy to testnet (e.g., Sepolia)
npx hardhat run scripts/deploy.js --network sepolia
```

## Method 2: Using Foundry

### Setup

```bash
forge init
forge install
```

### foundry.toml

```toml
[profile.default]
src = "src"
out = "out"
libs = ["lib"]
solc = "0.8.20"
optimizer = true
optimizer_runs = 1000000

[rpc_endpoints]
mainnet = "${MAINNET_RPC_URL}"
arbitrum = "${ARBITRUM_RPC_URL}"
base = "${BASE_RPC_URL}"
```

### Deploy Script

```bash
# Load environment variables
source .env

# Deploy to mainnet
forge create \
    --rpc-url $MAINNET_RPC_URL \
    --private-key $PRIVATE_KEY \
    --etherscan-api-key $ETHERSCAN_API_KEY \
    --verify \
    src/UniversalArbitrageRouter.sol:UniversalArbitrageRouter

# Or use cast
forge script script/Deploy.s.sol:DeployScript \
    --rpc-url $MAINNET_RPC_URL \
    --private-key $PRIVATE_KEY \
    --broadcast \
    --verify
```

### script/Deploy.s.sol

```solidity
// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "forge-std/Script.sol";
import "../src/UniversalArbitrageRouter.sol";

contract DeployScript is Script {
    function run() external {
        uint256 deployerPrivateKey = vm.envUint("PRIVATE_KEY");
        vm.startBroadcast(deployerPrivateKey);

        UniversalArbitrageRouter router = new UniversalArbitrageRouter();
        console.log("Router deployed at:", address(router));

        vm.stopBroadcast();
    }
}
```

## Method 3: Using Remix

1. Go to https://remix.ethereum.org
2. Create a new workspace
3. Upload all `.sol` files from this directory
4. Compile `UniversalArbitrageRouter.sol`
5. Deploy using MetaMask or WalletConnect
6. Copy the deployed address

## Verification

### Verify on Etherscan (Hardhat)

```bash
npx hardhat verify --network mainnet DEPLOYED_ADDRESS
```

### Verify on Etherscan (Foundry)

```bash
forge verify-contract \
    --chain-id 1 \
    --compiler-version v0.8.20+commit.a1b79de6 \
    --optimizer-runs 1000000 \
    DEPLOYED_ADDRESS \
    src/UniversalArbitrageRouter.sol:UniversalArbitrageRouter \
    --etherscan-api-key $ETHERSCAN_API_KEY
```

## Post-Deployment Checklist

- [ ] Save deployed contract address
- [ ] Verify contract on block explorer
- [ ] Test with small amounts first
- [ ] Set up monitoring/alerts
- [ ] Document contract address for frontend integration

## Network-Specific Considerations

### Ethereum Mainnet
- High gas costs - optimize command batching
- Use flashbots for MEV protection
- Consider gas price strategies

### Arbitrum
- Lower gas costs
- Faster block times
- Similar Uniswap deployments

### Base
- Very low gas costs
- Good for testing
- Growing liquidity

### Optimism
- Low gas costs
- OP token incentives
- Active Uniswap markets

## Gas Estimates

| Operation | Estimated Gas |
|-----------|---------------|
| Deploy contract | ~2,500,000 |
| V2 swap (single) | ~100,000 |
| V3 swap (single) | ~150,000 |
| V4 swap (single) | ~180,000 |
| Two-hop arbitrage | ~250,000 |
| Three-hop arbitrage | ~350,000 |

*Note: Actual gas usage varies based on token addresses and pool states*

## Security Recommendations

1. **Audit**: Get the contract audited before mainnet deployment
2. **Testing**: Thoroughly test on testnet first
3. **Monitoring**: Set up transaction monitoring
4. **Key Management**: Use hardware wallet or MPC for private keys
5. **Upgradability**: Consider using a proxy pattern for upgrades

## Testing Deployment

### Local Hardhat Network

```bash
# Terminal 1: Start local node
npx hardhat node

# Terminal 2: Deploy
npx hardhat run scripts/deploy.js --network localhost

# Terminal 3: Test
npx hardhat test
```

### Mainnet Fork

```bash
# Start forked network
npx hardhat node --fork https://eth-mainnet.alchemyapi.io/v2/YOUR-KEY

# Deploy and test against real pools
npx hardhat run scripts/deploy.js --network localhost
```

## Troubleshooting

### "Out of gas" error
- Increase gas limit
- Check optimizer settings
- Simplify command chain

### "Insufficient output amount" error
- Check slippage settings
- Verify pool liquidity
- Consider sandwich attack protection

### "Unauthorized callback" error
- Verify V3 pool address
- Check callback implementation
- Ensure pool is legitimate

## Example .env File

```bash
# RPC Endpoints
MAINNET_RPC_URL=https://eth-mainnet.alchemyapi.io/v2/YOUR-KEY
ARBITRUM_RPC_URL=https://arb-mainnet.g.alchemy.com/v2/YOUR-KEY
BASE_RPC_URL=https://mainnet.base.org

# Private Keys (NEVER commit this!)
PRIVATE_KEY=0x...

# API Keys
ETHERSCAN_API_KEY=YOUR-ETHERSCAN-API-KEY
ARBISCAN_API_KEY=YOUR-ARBISCAN-API-KEY
BASESCAN_API_KEY=YOUR-BASESCAN-API-KEY
```

## Support

For deployment issues:
1. Check the logs for error messages
2. Verify you have enough ETH for gas
3. Ensure RPC endpoint is working
4. Review Solidity version compatibility

## Additional Resources

- [Hardhat Documentation](https://hardhat.org/docs)
- [Foundry Book](https://book.getfoundry.sh/)
- [Etherscan Verification Guide](https://etherscan.io/verifyContract)
- [OpenZeppelin Deployment Best Practices](https://docs.openzeppelin.com/learn/)
