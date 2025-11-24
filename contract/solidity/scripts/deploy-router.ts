import { ethers } from "hardhat";
import * as fs from "fs";
import * as path from "path";

interface DeploymentInfo {
  network: string;
  deployer: string;
  timestamp: string;
  contracts: {
    UniversalArbitrageRouter: string;
  };
  transactionHash: string;
}

async function main(): Promise<string> {
  console.log("🚀 Deploying UniversalArbitrageRouter...\n");

  // Get network info
  const network = (await ethers.provider.getNetwork()).name;
  const [deployer] = await ethers.getSigners();
  const balance = await ethers.provider.getBalance(deployer.address);

  console.log("📊 Deployment Info:");
  console.log("  Network:", network);
  console.log("  Deployer:", deployer.address);
  console.log("  Balance:", ethers.formatEther(balance), "ETH");
  console.log();

  // Deploy UniversalArbitrageRouter
  console.log("📝 Deploying UniversalArbitrageRouter contract...");
  const UniversalArbitrageRouter = await ethers.getContractFactory("UniversalArbitrageRouter");
  const router = await UniversalArbitrageRouter.deploy("0x1514000000000000000000000000000000000000");

  await router.waitForDeployment();
  const routerAddress = await router.getAddress();

  console.log("✅ UniversalArbitrageRouter deployed to:", routerAddress);
  console.log();

  // Wait for a few block confirmations
  console.log("⏳ Waiting for block confirmations...");
  const deploymentTx = router.deploymentTransaction();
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
      UniversalArbitrageRouter: routerAddress,
    },
    transactionHash: deploymentTx?.hash || "",
  };

  const deploymentsDir = path.join(__dirname, "../deployments");
  if (!fs.existsSync(deploymentsDir)) {
    fs.mkdirSync(deploymentsDir, { recursive: true });
  }

  const deploymentFile = path.join(deploymentsDir, `router-${network}.json`);
  fs.writeFileSync(deploymentFile, JSON.stringify(deploymentInfo, null, 2));

  console.log("📄 Deployment info saved to:", deploymentFile);
  console.log();

  // Print summary
  console.log("=".repeat(60));
  console.log("🎉 DEPLOYMENT COMPLETE");
  console.log("=".repeat(60));
  console.log("Network:", network);
  console.log("UniversalArbitrageRouter:", routerAddress);
  console.log("=".repeat(60));
  console.log();

  // Print next steps
  console.log("📋 Next Steps:");
  console.log("1. Save the router address to your .env file:");
  console.log(`   ROUTER_ADDRESS=${routerAddress}`);
  console.log();
  console.log("2. Deploy the simulator (optional):");
  console.log(`   npx hardhat run scripts/deploy-simulator.ts --network ${network}`);
  console.log();
  console.log("3. Test the router with a small transaction");
  console.log();

  return routerAddress;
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
