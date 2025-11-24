import { run } from "hardhat";
import * as fs from "fs";
import * as path from "path";

interface DeploymentInfo {
  network: string;
  contracts: {
    UniversalArbitrageRouter?: {
      address: string;
    };
    UniversalArbitrageSimulator?: {
      address: string;
      constructorArgs?: {
        quoterV3: string;
        quoterV4: string;
      };
    };
  };
}

async function main(): Promise<void> {
  console.log("🔍 Verifying Contracts on Block Explorer...\n");

  const network = process.env.HARDHAT_NETWORK || "hardhat";

  if (network === "hardhat" || network === "localhost") {
    console.log("❌ Cannot verify contracts on local network");
    process.exit(1);
  }

  // Try to load deployment info
  const deploymentsDir = path.join(__dirname, "../deployments");
  const deploymentFile = path.join(deploymentsDir, `all-${network}.json`);

  if (!fs.existsSync(deploymentFile)) {
    console.log("❌ No deployment file found for this network");
    console.log("   Looking for:", deploymentFile);
    console.log("\n   Please deploy contracts first or provide addresses manually");
    process.exit(1);
  }

  const deploymentInfo: DeploymentInfo = JSON.parse(fs.readFileSync(deploymentFile, "utf8"));

  console.log("📊 Network:", network);
  console.log("📄 Loaded deployment info from:", deploymentFile);
  console.log();

  // Verify Router
  if (deploymentInfo.contracts.UniversalArbitrageRouter) {
    const routerAddress = deploymentInfo.contracts.UniversalArbitrageRouter.address;
    console.log("🔍 Verifying UniversalArbitrageRouter...");
    console.log("   Address:", routerAddress);

    try {
      await run("verify:verify", {
        address: routerAddress,
        constructorArguments: [],
      });
      console.log("✅ UniversalArbitrageRouter verified successfully");
    } catch (error: any) {
      if (error.message.includes("Already Verified")) {
        console.log("ℹ️  UniversalArbitrageRouter already verified");
      } else {
        console.error("❌ Verification failed:", error.message);
      }
    }
    console.log();
  }

  // Verify Simulator
  if (deploymentInfo.contracts.UniversalArbitrageSimulator) {
    const simulatorAddress = deploymentInfo.contracts.UniversalArbitrageSimulator.address;
    const constructorArgs = deploymentInfo.contracts.UniversalArbitrageSimulator.constructorArgs;

    console.log("🔍 Verifying UniversalArbitrageSimulator...");
    console.log("   Address:", simulatorAddress);
    if (constructorArgs) {
      console.log("   QuoterV3:", constructorArgs.quoterV3);
      console.log("   QuoterV4:", constructorArgs.quoterV4);
    }

    try {
      await run("verify:verify", {
        address: simulatorAddress,
        constructorArguments: constructorArgs ? [constructorArgs.quoterV3, constructorArgs.quoterV4] : [],
      });
      console.log("✅ UniversalArbitrageSimulator verified successfully");
    } catch (error: any) {
      if (error.message.includes("Already Verified")) {
        console.log("ℹ️  UniversalArbitrageSimulator already verified");
      } else {
        console.error("❌ Verification failed:", error.message);
      }
    }
    console.log();
  }

  console.log("=".repeat(60));
  console.log("✅ Verification complete");
  console.log("=".repeat(60));
}

main()
  .then(() => {
    console.log("\n✅ Verification script completed successfully");
    process.exit(0);
  })
  .catch((error) => {
    console.error("\n❌ Verification failed:");
    console.error(error);
    process.exit(1);
  });
