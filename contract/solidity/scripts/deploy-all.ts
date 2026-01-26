import { ethers } from "hardhat";
import * as fs from "fs";
import * as path from "path";

// Import quoter addresses from deploy-simulator
const QUOTER_ADDRESSES: Record<string, { v3: string; v4: string }> = {
  mainnet: { v3: "0x61fFE014bA17989E743c5F6cB21bF9697530B21e", v4: "0x0000000000000000000000000000000000000000" },
  arbitrum: { v3: "0x61fFE014bA17989E743c5F6cB21bF9697530B21e", v4: "0x0000000000000000000000000000000000000000" },
  optimism: { v3: "0x61fFE014bA17989E743c5F6cB21bF9697530B21e", v4: "0x0000000000000000000000000000000000000000" },
  polygon: { v3: "0x61fFE014bA17989E743c5F6cB21bF9697530B21e", v4: "0x0000000000000000000000000000000000000000" },
  base: { v3: "0x3d4e44Eb1374240CE5F1B871ab261CD16335B76a", v4: "0x0000000000000000000000000000000000000000" },
  bsc: { v3: "0x78D78E420Da98ad378D7799bE8f4AF69033EB077", v4: "0x0000000000000000000000000000000000000000" },
  sepolia: { v3: "0xEd1f6473345F45b75F8179591dd5bA1888cf2FB3", v4: "0x0000000000000000000000000000000000000000" },
  arbitrumSepolia: { v3: "0x1dd92b83591781D0C6d98d07391eea4b9a6008FA", v4: "0x0000000000000000000000000000000000000000" },
  localhost: { v3: "0x61fFE014bA17989E743c5F6cB21bF9697530B21e", v4: "0x0000000000000000000000000000000000000000" },
};

interface DeploymentInfo {
  network: string;
  deployer: string;
  timestamp: string;
  contracts: {
    UniversalArbitrageRouter: {
      address: string;
      transactionHash: string;
    };
    UniversalArbitrageSimulator: {
      address: string;
      transactionHash: string;
      constructorArgs: {
        quoterV3: string;
        quoterV4: string;
      };
    };
  };
}

async function main(): Promise<{ routerAddress: string; simulatorAddress: string }> {
  console.log("🚀 Deploying All Contracts...\n");
  console.log("=".repeat(60));

  // Get network info
  const network = (await ethers.provider.getNetwork()).name;
  const [deployer] = await ethers.getSigners();
  const balance = await ethers.provider.getBalance(deployer.address);

  console.log("📊 Deployment Info:");
  console.log("  Network:", network);
  console.log("  Deployer:", deployer.address);
  console.log("  Balance:", ethers.formatEther(balance), "ETH");
  console.log("=".repeat(60));
  console.log();

  const quoters = QUOTER_ADDRESSES[network] || QUOTER_ADDRESSES.mainnet;
  const quoterV3 = process.env[`${network.toUpperCase()}_QUOTER_V3`] || quoters.v3;
  const quoterV4 = process.env[`${network.toUpperCase()}_QUOTER_V4`] || quoters.v4;

  // ============================
  // Deploy UniversalArbitrageRouter
  // ============================
  console.log("📝 [1/2] Deploying UniversalArbitrageRouter...");
  const UniversalArbitrageRouter = await ethers.getContractFactory("UniversalArbitrageRouter");
  const router = await UniversalArbitrageRouter.deploy(quoterV3, quoterV4);
  await router.waitForDeployment();
  const routerAddress = await router.getAddress();
  console.log("✅ UniversalArbitrageRouter deployed to:", routerAddress);
  console.log();

  // ============================
  // Deploy UniversalArbitrageSimulator
  // ============================

  console.log("📝 [2/2] Deploying UniversalArbitrageSimulator...");
  console.log("  V3 Quoter:", quoterV3);
  console.log("  V4 Quoter:", quoterV4);

  const UniversalArbitrageSimulator = await ethers.getContractFactory("UniversalArbitrageSimulator");
  const simulator = await UniversalArbitrageSimulator.deploy(quoterV3, quoterV4);
  await simulator.waitForDeployment();
  const simulatorAddress = await simulator.getAddress();
  console.log("✅ UniversalArbitrageSimulator deployed to:", simulatorAddress);
  console.log();

  // Wait for confirmations
  console.log("⏳ Waiting for block confirmations...");
  const routerTx = router.deploymentTransaction();
  const simulatorTx = simulator.deploymentTransaction();

  if (routerTx) await routerTx.wait(5);
  if (simulatorTx) await simulatorTx.wait(5);
  console.log("✅ Transactions confirmed");
  console.log();

  // Verify contracts on block explorer
  if (network !== "hardhat" && network !== "localhost" && process.env.VERIFY_CONTRACTS === "true") {
    console.log("🔍 Verifying contracts on block explorer...");

    // Verify Router
    try {
      console.log("  Verifying UniversalArbitrageRouter...");
      await run("verify:verify", {
        address: routerAddress,
        constructorArguments: [],
      });
      console.log("  ✅ Router verified");
    } catch (error: any) {
      if (error.message.includes("Already Verified")) {
        console.log("  ℹ️  Router already verified");
      } else {
        console.error("  ❌ Router verification failed:", error.message);
      }
    }

    // Verify Simulator
    try {
      console.log("  Verifying UniversalArbitrageSimulator...");
      await run("verify:verify", {
        address: simulatorAddress,
        constructorArguments: [quoterV3, quoterV4],
      });
      console.log("  ✅ Simulator verified");
    } catch (error: any) {
      if (error.message.includes("Already Verified")) {
        console.log("  ℹ️  Simulator already verified");
      } else {
        console.error("  ❌ Simulator verification failed:", error.message);
      }
    }
    console.log();
  }

  // Save deployment info
  const deploymentInfo: DeploymentInfo = {
    network: network,
    deployer: deployer.address,
    timestamp: new Date().toISOString(),
    contracts: {
      UniversalArbitrageRouter: {
        address: routerAddress,
        transactionHash: routerTx?.hash || "",
      },
      UniversalArbitrageSimulator: {
        address: simulatorAddress,
        transactionHash: simulatorTx?.hash || "",
        constructorArgs: {
          quoterV3: quoterV3,
          quoterV4: quoterV4,
        },
      },
    },
  };

  const deploymentsDir = path.join(__dirname, "../deployments");
  if (!fs.existsSync(deploymentsDir)) {
    fs.mkdirSync(deploymentsDir, { recursive: true });
  }

  const deploymentFile = path.join(deploymentsDir, `all-${network}.json`);
  fs.writeFileSync(deploymentFile, JSON.stringify(deploymentInfo, null, 2));

  console.log("📄 Deployment info saved to:", deploymentFile);
  console.log();

  // Print summary
  console.log("=".repeat(60));
  console.log("🎉 ALL CONTRACTS DEPLOYED SUCCESSFULLY");
  console.log("=".repeat(60));
  console.log("Network:", network);
  console.log();
  console.log("UniversalArbitrageRouter:");
  console.log(" ", routerAddress);
  console.log();
  console.log("UniversalArbitrageSimulator:");
  console.log(" ", simulatorAddress);
  console.log("  QuoterV3:", quoterV3);
  console.log("  QuoterV4:", quoterV4);
  console.log("=".repeat(60));
  console.log();

  // Print next steps
  console.log("📋 Next Steps:");
  console.log();
  console.log("1. Update your .env file with deployed addresses:");
  console.log(`   ROUTER_ADDRESS=${routerAddress}`);
  console.log(`   SIMULATOR_ADDRESS=${simulatorAddress}`);
  console.log();
  console.log("2. Test the contracts:");
  console.log("   npx hardhat test --network", network);
  console.log();
  console.log("3. Start your arbitrage bot with the new addresses");
  console.log();
  console.log("4. View contracts on block explorer:");

  const explorerUrls: Record<string, string> = {
    mainnet: "https://etherscan.io",
    sepolia: "https://sepolia.etherscan.io",
    arbitrum: "https://arbiscan.io",
    arbitrumSepolia: "https://sepolia.arbiscan.io",
    optimism: "https://optimistic.etherscan.io",
    optimismSepolia: "https://sepolia-optimism.etherscan.io",
    polygon: "https://polygonscan.com",
    polygonAmoy: "https://amoy.polygonscan.com",
    base: "https://basescan.org",
    baseSepolia: "https://sepolia.basescan.org",
    bsc: "https://bscscan.com",
    bscTestnet: "https://testnet.bscscan.com",
  };

  if (explorerUrls[network]) {
    console.log(`   Router: ${explorerUrls[network]}/address/${routerAddress}`);
    console.log(`   Simulator: ${explorerUrls[network]}/address/${simulatorAddress}`);
  }
  console.log();

  return { routerAddress, simulatorAddress };
}

// Execute deployment
main()
  .then((addresses) => {
    console.log("✅ Deployment script completed successfully");
    process.exit(0);
  })
  .catch((error) => {
    console.error("❌ Deployment failed:");
    console.error(error);
    process.exit(1);
  });
