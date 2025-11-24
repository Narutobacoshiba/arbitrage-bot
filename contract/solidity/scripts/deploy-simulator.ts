import { ethers } from "hardhat";
import * as fs from "fs";
import * as path from "path";

interface DeploymentInfo {
  network: string;
  deployer: string;
  timestamp: string;
  contracts: {
    UniversalArbitrageSimulator: {
      address: string;
      transactionHash: string;
      constructorArgs: {
        quoterV3: string | undefined;
        quoterV4: string | undefined;
      };
    };
  };
}

async function main(): Promise<string> {
  console.log("🚀 Deploying UniversalArbitrageSimulator...\n");

  // Get network info
  const network = (await ethers.provider.getNetwork()).name;
  const [deployer] = await ethers.getSigners();
  const balance = await ethers.provider.getBalance(deployer.address);

  console.log("📊 Deployment Info:");
  console.log("  Network:", network);
  console.log("  Deployer:", deployer.address);
  console.log("  Balance:", ethers.formatEther(balance), "ETH");
  console.log();

  // Allow override from environment variables
  const quoterV3 = process.env[`${network.toUpperCase()}_QUOTER_V3`];
  const quoterV4 = process.env[`${network.toUpperCase()}_QUOTER_V4`];

  console.log("📍 Quoter Addresses:");
  console.log("  V3 QuoterV2:", quoterV3);
  console.log("  V4 Quoter:", quoterV4);
  console.log();

  if (quoterV3 === "0x0000000000000000000000000000000000000000") {
    console.warn("⚠️  Warning: V3 Quoter not configured for this network");
    console.warn("   V3 simulations will not work");
    console.log();
  }

  // Deploy UniversalArbitrageSimulator
  console.log("📝 Deploying UniversalArbitrageSimulator contract...");
  const UniversalArbitrageSimulator = await ethers.getContractFactory("UniversalArbitrageSimulator");
  const simulator = await UniversalArbitrageSimulator.deploy(quoterV3, quoterV4);

  await simulator.waitForDeployment();
  const simulatorAddress = await simulator.getAddress();

  console.log("✅ UniversalArbitrageSimulator deployed to:", simulatorAddress);
  console.log();

  // Wait for a few block confirmations
  console.log("⏳ Waiting for block confirmations...");
  const deploymentTx = simulator.deploymentTransaction();
  if (deploymentTx) {
    await deploymentTx.wait(5);
    console.log("✅ Transaction confirmed");
  }
  console.log();

  // Save deployment info
  const deploymentInfo: DeploymentInfo = {
    network: network,
    deployer: deployer.address,
    timestamp: new Date().toISOString(),
    contracts: {
      UniversalArbitrageSimulator: {
        address: simulatorAddress,
        transactionHash: deploymentTx?.hash || "",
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

  const deploymentFile = path.join(deploymentsDir, `simulator-${network}.json`);
  fs.writeFileSync(deploymentFile, JSON.stringify(deploymentInfo, null, 2));

  console.log("📄 Deployment info saved to:", deploymentFile);
  console.log();

  // Print summary
  console.log("=".repeat(60));
  console.log("🎉 DEPLOYMENT COMPLETE");
  console.log("=".repeat(60));
  console.log("Network:", network);
  console.log("UniversalArbitrageSimulator:", simulatorAddress);
  console.log("V3 Quoter:", quoterV3);
  console.log("V4 Quoter:", quoterV4);
  console.log("=".repeat(60));
  console.log();

  // Print next steps
  console.log("📋 Next Steps:");
  console.log("1. Save the simulator address to your .env file:");
  console.log(`   SIMULATOR_ADDRESS=${simulatorAddress}`);
  console.log();
  console.log("2. Test the simulator with a sample simulation:");
  console.log("   npx hardhat test");
  console.log();
  console.log("3. Integrate with your arbitrage bot");
  console.log();

  return simulatorAddress;
}

// Execute deployment
main()
  .then((address) => {
    console.log("✅ Deployment script completed successfully");
    process.exit(0);
  })
  .catch((error) => {
    console.error("❌ Deployment failed:");
    console.error(error);
    process.exit(1);
  });
