// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./UniversalArbitrageRouter.sol";
import "./Commands.sol";
import "./interfaces/IERC20.sol";
import "./interfaces/IUniswapV4PoolManager.sol";

/**
 * @title ExampleUsage
 * @notice Example contract demonstrating how to use the UniversalArbitrageRouter
 * @dev This contract shows various arbitrage patterns across V2, V3, and V4
 */
contract ExampleUsage {
    UniversalArbitrageRouter public immutable router;

    constructor(address _router) {
        router = UniversalArbitrageRouter(payable(_router));
    }

    /**
     * @notice Example 1: Simple V2 to V3 arbitrage
     * @dev USDC → WETH (V2) → USDC (V3)
     */
    function example1_V2ToV3Arbitrage(
        address usdc,
        address weth,
        address v2Pair,
        address v3Pool,
        uint256 amountIn,
        uint256 minProfit
    ) external returns (uint256 profit) {
        // Step 1: Approve router to spend USDC
        IERC20(usdc).approve(address(router), amountIn);

        // Step 2: Build commands - two swaps
        bytes memory commands = abi.encodePacked(
            uint8(Commands.V2_SWAP_EXACT_IN),  // USDC → WETH on V2
            uint8(Commands.V3_SWAP_EXACT_IN)   // WETH → USDC on V3
        );

        // Step 3: Build inputs for each command
        bytes[] memory inputs = new bytes[](2);

        // V2 input: (pair address, token in, token out)
        inputs[0] = abi.encodePacked(
            v2Pair,  // USDC-WETH pair
            usdc,    // token in
            weth     // token out
        );

        // V3 input: (pool address, token in, token out)
        inputs[1] = abi.encodePacked(
            v3Pool,  // WETH-USDC pool
            weth,    // token in
            usdc     // token out
        );

        // Step 4: Execute arbitrage
        uint256 amountOut = router.execute(
            commands,
            inputs,
            amountIn,
            amountIn + minProfit,  // Require profit
            address(this)
        );

        // Calculate profit
        profit = amountOut - amountIn;

        return profit;
    }

    /**
     * @notice Example 2: Three-way arbitrage (triangular)
     * @dev USDC → WETH (V2) → DAI (V3) → USDC (V2)
     */
    function example2_TriangularArbitrage(
        address usdc,
        address weth,
        address dai,
        address usdcWethV2Pair,
        address wethDaiV3Pool,
        address daiUsdcV2Pair,
        uint256 amountIn,
        uint256 minProfit
    ) external returns (uint256 profit) {
        IERC20(usdc).approve(address(router), amountIn);

        // Three swaps in sequence
        bytes memory commands = abi.encodePacked(
            uint8(Commands.V2_SWAP_EXACT_IN),  // USDC → WETH
            uint8(Commands.V3_SWAP_EXACT_IN),  // WETH → DAI
            uint8(Commands.V2_SWAP_EXACT_IN)   // DAI → USDC
        );

        bytes[] memory inputs = new bytes[](3);
        inputs[0] = abi.encodePacked(usdcWethV2Pair, usdc, weth);
        inputs[1] = abi.encodePacked(wethDaiV3Pool, weth, dai);
        inputs[2] = abi.encodePacked(daiUsdcV2Pair, dai, usdc);

        uint256 amountOut = router.execute(
            commands,
            inputs,
            amountIn,
            amountIn + minProfit,
            address(this)
        );

        profit = amountOut - amountIn;
        return profit;
    }

    /**
     * @notice Example 3: V3 only arbitrage
     * @dev USDC → WETH (V3 0.05%) → USDC (V3 0.3%)
     */
    function example3_V3OnlyArbitrage(
        address usdc,
        address weth,
        address v3Pool005,  // 0.05% fee pool
        address v3Pool030,  // 0.30% fee pool
        uint256 amountIn,
        uint256 minProfit
    ) external returns (uint256 profit) {
        IERC20(usdc).approve(address(router), amountIn);

        bytes memory commands = abi.encodePacked(
            uint8(Commands.V3_SWAP_EXACT_IN),
            uint8(Commands.V3_SWAP_EXACT_IN)
        );

        bytes[] memory inputs = new bytes[](2);
        inputs[0] = abi.encodePacked(v3Pool005, usdc, weth);
        inputs[1] = abi.encodePacked(v3Pool030, weth, usdc);

        uint256 amountOut = router.execute(
            commands,
            inputs,
            amountIn,
            amountIn + minProfit,
            address(this)
        );

        profit = amountOut - amountIn;
        return profit;
    }

    /**
     * @notice Example 4: V4 swap (when V4 is available)
     * @dev USDC → WETH using Uniswap V4
     */
    function example4_V4Swap(
        address poolManager,
        address usdc,
        address weth,
        uint24 fee,
        int24 tickSpacing,
        address hooks,
        uint256 amountIn,
        uint256 minAmountOut
    ) external returns (uint256 amountOut) {
        IERC20(usdc).approve(address(router), amountIn);

        // Single V4 swap
        bytes memory commands = abi.encodePacked(
            uint8(Commands.V4_SWAP_EXACT_IN)
        );

        // Build V4 PoolKey
        IUniswapV4PoolManager.PoolKey memory poolKey = IUniswapV4PoolManager.PoolKey({
            currency0: usdc < weth ? usdc : weth,  // Lower address first
            currency1: usdc < weth ? weth : usdc,  // Higher address second
            fee: fee,
            tickSpacing: tickSpacing,
            hooks: hooks
        });

        bool zeroForOne = usdc < weth;  // Swap direction
        bytes memory hookData = "";     // No hook data

        // Encode V4 input
        bytes[] memory inputs = new bytes[](1);
        inputs[0] = abi.encode(poolManager, poolKey, zeroForOne, hookData);

        amountOut = router.execute(
            commands,
            inputs,
            amountIn,
            minAmountOut,
            address(this)
        );

        return amountOut;
    }

    /**
     * @notice Example 5: Cross-version arbitrage (V2 → V3 → V4)
     * @dev Demonstrates using all three Uniswap versions in one transaction
     */
    function example5_CrossVersionArbitrage(
        address usdc,
        address weth,
        address dai,
        address v2PairUsdcWeth,
        address v3PoolWethDai,
        address v4PoolManager,
        IUniswapV4PoolManager.PoolKey memory v4PoolKey,
        uint256 amountIn,
        uint256 minAmountOut
    ) external returns (uint256 amountOut) {
        IERC20(usdc).approve(address(router), amountIn);

        // Three swaps across three versions
        bytes memory commands = abi.encodePacked(
            uint8(Commands.V2_SWAP_EXACT_IN),  // USDC → WETH (V2)
            uint8(Commands.V3_SWAP_EXACT_IN),  // WETH → DAI (V3)
            uint8(Commands.V4_SWAP_EXACT_IN)   // DAI → USDC (V4)
        );

        bytes[] memory inputs = new bytes[](3);

        // V2 input
        inputs[0] = abi.encodePacked(v2PairUsdcWeth, usdc, weth);

        // V3 input
        inputs[1] = abi.encodePacked(v3PoolWethDai, weth, dai);

        // V4 input
        bool zeroForOne = dai < usdc;
        inputs[2] = abi.encode(v4PoolManager, v4PoolKey, zeroForOne, "");

        amountOut = router.execute(
            commands,
            inputs,
            amountIn,
            minAmountOut,
            address(this)
        );

        return amountOut;
    }

    /**
     * @notice Example 6: Batch execution helper
     * @dev Helper function to execute multiple arbitrage attempts
     */
    function example6_BatchArbitrage(
        address tokenIn,
        bytes[] calldata commandsList,
        bytes[][] calldata inputsList,
        uint256[] calldata amountsIn,
        uint256[] calldata minAmountsOut,
        address recipient
    ) external returns (uint256[] memory profits) {
        require(commandsList.length == inputsList.length, "Length mismatch");
        require(commandsList.length == amountsIn.length, "Length mismatch");
        require(commandsList.length == minAmountsOut.length, "Length mismatch");

        profits = new uint256[](commandsList.length);

        for (uint256 i = 0; i < commandsList.length; i++) {
            IERC20(tokenIn).approve(address(router), amountsIn[i]);

            try router.execute(
                commandsList[i],
                inputsList[i],
                amountsIn[i],
                minAmountsOut[i],
                recipient
            ) returns (uint256 amountOut) {
                profits[i] = amountOut > amountsIn[i] ? amountOut - amountsIn[i] : 0;
            } catch {
                profits[i] = 0;  // Failed, no profit
            }
        }

        return profits;
    }

    /**
     * @notice Example 7: Simulate before executing
     * @dev Use the router's simulate() function to estimate output
     */
    function example7_SimulateBeforeExecute(
        address usdc,
        address weth,
        address v2Pair1,
        address v2Pair2,
        uint256 amountIn,
        uint256 minProfit
    ) external returns (uint256 profit) {
        // Step 1: Simulate to estimate output (V2 only)
        bytes memory commands = abi.encodePacked(
            uint8(Commands.V2_SWAP_EXACT_IN),
            uint8(Commands.V2_SWAP_EXACT_IN)
        );

        bytes[] memory inputs = new bytes[](2);
        inputs[0] = abi.encodePacked(v2Pair1, usdc, weth);
        inputs[1] = abi.encodePacked(v2Pair2, weth, usdc);

        // Simulate (view function, no gas cost off-chain)
        uint256 estimatedOut = router.simulate(commands, inputs, amountIn);

        // Check if profitable
        require(estimatedOut > amountIn + minProfit, "Not profitable");

        // Step 2: Execute only if profitable
        IERC20(usdc).approve(address(router), amountIn);

        uint256 actualOut = router.execute(
            commands,
            inputs,
            amountIn,
            amountIn + minProfit, // Minimum includes desired profit
            address(this)
        );

        profit = actualOut - amountIn;
        return profit;
    }

    /**
     * @notice Example 8: Compare multiple paths and execute best
     * @dev Simulates multiple V2 paths and chooses the most profitable
     */
    function example8_CompareAndExecuteBestPath(
        address usdc,
        address weth,
        address dai,
        address v2PairUsdcWeth1, // Path 1: USDC -> WETH
        address v2PairWethUsdc1, // Path 1: WETH -> USDC
        address v2PairUsdcWeth2, // Path 2: USDC -> WETH
        address v2PairWethUsdc2, // Path 2: WETH -> USDC
        address v2PairUsdcDai,   // Path 3: USDC -> DAI
        address v2PairDaiUsdc,   // Path 3: DAI -> USDC
        uint256 amountIn
    ) external returns (uint256 profit) {
        // Build multiple paths
        bytes[] memory commandsList = new bytes[](3);
        bytes[][] memory inputsList = new bytes[][](3);

        // Path 1
        commandsList[0] = abi.encodePacked(
            uint8(Commands.V2_SWAP_EXACT_IN),
            uint8(Commands.V2_SWAP_EXACT_IN)
        );
        inputsList[0] = new bytes[](2);
        inputsList[0][0] = abi.encodePacked(v2PairUsdcWeth1, usdc, weth);
        inputsList[0][1] = abi.encodePacked(v2PairWethUsdc1, weth, usdc);

        // Path 2
        commandsList[1] = abi.encodePacked(
            uint8(Commands.V2_SWAP_EXACT_IN),
            uint8(Commands.V2_SWAP_EXACT_IN)
        );
        inputsList[1] = new bytes[](2);
        inputsList[1][0] = abi.encodePacked(v2PairUsdcWeth2, usdc, weth);
        inputsList[1][1] = abi.encodePacked(v2PairWethUsdc2, weth, usdc);

        // Path 3
        commandsList[2] = abi.encodePacked(
            uint8(Commands.V2_SWAP_EXACT_IN),
            uint8(Commands.V2_SWAP_EXACT_IN)
        );
        inputsList[2] = new bytes[](2);
        inputsList[2][0] = abi.encodePacked(v2PairUsdcDai, usdc, dai);
        inputsList[2][1] = abi.encodePacked(v2PairDaiUsdc, dai, usdc);

        // Find best path using simulation
        (uint256 bestAmount, uint256 bestIndex) = router.simulateMultiplePaths(
            commandsList,
            inputsList,
            amountIn
        );

        require(bestAmount > amountIn, "No profitable path");

        // Execute best path
        IERC20(usdc).approve(address(router), amountIn);

        uint256 actualOut = router.execute(
            commandsList[bestIndex],
            inputsList[bestIndex],
            amountIn,
            bestAmount * 99 / 100, // 1% slippage tolerance
            address(this)
        );

        profit = actualOut - amountIn;
        return profit;
    }

    /**
     * @notice Utility: Estimate profit before executing
     * @dev This is a view function that simulates the arbitrage (V2 only)
     */
    function estimateProfit(
        bytes calldata commands,
        bytes[] calldata inputs,
        uint256 amountIn
    ) external view returns (uint256 estimatedProfit) {
        // Use router's simulate function for V2 paths
        uint256 estimatedOut = router.simulate(commands, inputs, amountIn);

        if (estimatedOut > amountIn) {
            estimatedProfit = estimatedOut - amountIn;
        } else {
            estimatedProfit = 0;
        }

        return estimatedProfit;
    }

    /**
     * @notice Helper: Calculate minimum output with slippage tolerance
     * @param expectedOutput The expected output amount
     * @param slippageBps Slippage tolerance in basis points (e.g., 50 = 0.5%)
     */
    function calculateMinOutput(
        uint256 expectedOutput,
        uint256 slippageBps
    ) public pure returns (uint256) {
        require(slippageBps <= 10000, "Invalid slippage");
        return expectedOutput * (10000 - slippageBps) / 10000;
    }

    /**
     * @notice Allow contract to receive tokens
     */
    receive() external payable {}
}
