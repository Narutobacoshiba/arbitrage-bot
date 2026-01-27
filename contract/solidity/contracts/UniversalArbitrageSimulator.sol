// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./Commands.sol";
import "./interfaces/IERC20.sol";
import "./interfaces/IUniswapV2Pair.sol";
import "./interfaces/IUniswapV3Pool.sol";
import "./interfaces/IQuoterV2.sol";
import "./interfaces/IQuoterV4.sol";
import "./interfaces/IUniswapV4PoolManager.sol";

/**
 * @title UniversalArbitrageSimulator
 * @notice Off-chain helper contract for simulating arbitrage paths including V3/V4
 * @dev This contract is meant to be used with eth_call (staticcall) for simulation
 *      - Supports V2, V3, and V4 simulations
 *      - Uses Uniswap V3 QuoterV2 for V3 swaps
 *      - Uses Uniswap V4 Quoter for V4 swaps
 *      - Can compare multiple paths and return the best one
 */
contract UniversalArbitrageSimulator {
    /// @notice Thrown when an invalid command is provided
    error InvalidCommand();

    /// @notice Thrown when simulation fails
    error SimulationFailed();

    /// @notice Thrown when quoter is not configured
    error QuoterNotConfigured();

    /// @notice Uniswap V3 QuoterV2 address
    address public immutable quoterV3;

    /// @notice Uniswap V4 Quoter address
    address public immutable quoterV4;

    /**
     * @param _quoterV3 Address of Uniswap V3 QuoterV2 contract
     * @param _quoterV4 Address of Uniswap V4 Quoter contract (address(0) if not available)
     */
    constructor(address _quoterV3, address _quoterV4) {
        quoterV3 = _quoterV3;
        quoterV4 = _quoterV4;
    }

    /**
     * @notice Simulate execution to estimate final output amount
     * @dev Works with V2, V3, and V4 swaps using appropriate quoter contracts
     *      NOTE: This function is not view because quoters use state-changing calls
     *      that revert. Use with eth_call (staticcall) off-chain for zero gas cost.
     * @param commands The commands to simulate
     * @param inputs The encoded inputs for each command
     * @param amountIn The initial input amount
     * @return estimatedAmountOut The estimated final output amount
     */
    function simulate(
        bytes calldata commands,
        bytes[] calldata inputs,
        uint256 amountIn
    ) external returns (uint256 estimatedAmountOut) {
        require(commands.length == inputs.length, "Length mismatch");
        require(commands.length > 0, "Empty commands");

        uint256 currentAmount = amountIn;

        // Simulate each command in sequence
        for (uint256 i = 0; i < commands.length; i++) {
            uint256 commandType = uint8(commands[i]);

            if (commandType == Commands.V2_SWAP_EXACT_IN) {
                currentAmount = _simulateV2SwapExactIn(inputs[i], currentAmount);
            } else if (commandType == Commands.V3_SWAP_EXACT_IN) {
                currentAmount = _simulateV3SwapExactIn(inputs[i], currentAmount);
            } else if (commandType == Commands.V4_SWAP_EXACT_IN) {
                currentAmount = _simulateV4SwapExactIn(inputs[i], currentAmount);
            } else {
                revert InvalidCommand();
            }
        }

        return currentAmount;
    }

    /**
     * @notice Simulate a Uniswap V2 exact input swap
     * @dev Uses constant product formula (x * y = k) with 0.3% fee
     * @param input Encoded input: (address pair, address tokenIn, address tokenOut)
     * @param amountIn The input amount
     * @return amountOut The calculated output amount
     */
    function _simulateV2SwapExactIn(
        bytes calldata input,
        uint256 amountIn
    ) internal view returns (uint256 amountOut) {
        address pair;
        address tokenIn;

        assembly {
            let inputPtr := input.offset
            pair := shr(96, calldataload(inputPtr))
            tokenIn := shr(96, calldataload(add(inputPtr, 20)))
        }

        // Get reserves
        (uint112 reserve0, uint112 reserve1,) = IUniswapV2Pair(pair).getReserves();

        address token0 = IUniswapV2Pair(pair).token0();
        bool isToken0 = tokenIn == token0;

        (uint112 reserveIn, uint112 reserveOut) = isToken0
            ? (reserve0, reserve1)
            : (reserve1, reserve0);

        // Calculate output amount using V2 formula: amountOut = (amountIn * 997 * reserveOut) / (reserveIn * 1000 + amountIn * 997)
        uint256 amountInWithFee = amountIn * 997;
        amountOut = (amountInWithFee * reserveOut) / (reserveIn * 1000 + amountInWithFee);

        return amountOut;
    }

    /**
     * @notice Simulate a Uniswap V2 exact output swap
     * @dev Uses inverse constant product formula (x * y = k) with 0.3% fee
     * @param input Encoded input: (address pair, address tokenIn, address tokenOut)
     * @param amountOut The desired output amount
     * @return amountIn The calculated input amount required
     */
    function _simulateV2SwapExactOut(
        bytes calldata input,
        uint256 amountOut
    ) internal view returns (uint256 amountIn) {
        address pair;
        address tokenIn;

        assembly {
            let inputPtr := input.offset
            pair := shr(96, calldataload(inputPtr))
            tokenIn := shr(96, calldataload(add(inputPtr, 20)))
        }

        // Get reserves
        (uint112 reserve0, uint112 reserve1,) = IUniswapV2Pair(pair).getReserves();

        address token0 = IUniswapV2Pair(pair).token0();
        bool isToken0 = tokenIn == token0;

        (uint112 reserveIn, uint112 reserveOut) = isToken0
            ? (reserve0, reserve1)
            : (reserve1, reserve0);

        // Calculate input amount using V2 inverse formula
        // amountIn = (reserveIn * amountOut * 1000) / ((reserveOut - amountOut) * 997) + 1
        require(amountOut < reserveOut, "Insufficient liquidity");
        uint256 numerator = uint256(reserveIn) * amountOut * 1000;
        uint256 denominator = (uint256(reserveOut) - amountOut) * 997;
        amountIn = (numerator / denominator) + 1;

        return amountIn;
    }

    /**
     * @notice Simulate a Uniswap V3 exact input swap using QuoterV2
     * @dev Calls Uniswap V3 QuoterV2 contract to get accurate quote
     * @param input Encoded input: (address pool, address tokenIn, address tokenOut)
     * @param amountIn The input amount
     * @return amountOut The estimated output amount from QuoterV2
     */
    function _simulateV3SwapExactIn(
        bytes calldata input,
        uint256 amountIn
    ) internal returns (uint256 amountOut) {
        if (quoterV3 == address(0)) {
            revert QuoterNotConfigured();
        }

        address pool;
        address tokenIn;
        address tokenOut;

        assembly {
            let inputPtr := input.offset
            pool := shr(96, calldataload(inputPtr))
            tokenIn := shr(96, calldataload(add(inputPtr, 20)))
            tokenOut := shr(96, calldataload(add(inputPtr, 40)))
        }

        // Get pool fee
        uint24 fee = IUniswapV3Pool(pool).fee();

        // Prepare QuoterV2 params
        IQuoterV2.QuoteExactInputSingleParams memory params = IQuoterV2
            .QuoteExactInputSingleParams({
            tokenIn: tokenIn,
            tokenOut: tokenOut,
            amountIn: amountIn,
            fee: fee,
            sqrtPriceLimitX96: 0 // No price limit
        });

        // Call QuoterV2 to get quote
        try IQuoterV2(quoterV3).quoteExactInputSingle(params) returns (
            uint256 _amountOut,
            uint160,
            uint32,
            uint256
        ) {
            return _amountOut;
        } catch {
            // QuoterV2 reverts with the quote data, we need to handle it
            // For simulation purposes, if it fails, we revert
            revert SimulationFailed();
        }
    }

    /**
     * @notice Simulate a Uniswap V3 exact output swap using QuoterV2
     * @dev Calls Uniswap V3 QuoterV2 contract to get accurate quote
     * @param input Encoded input: (address pool, address tokenIn, address tokenOut)
     * @param amountOut The desired output amount
     * @return amountIn The estimated input amount required from QuoterV2
     */
    function _simulateV3SwapExactOut(
        bytes calldata input,
        uint256 amountOut
    ) internal returns (uint256 amountIn) {
        if (quoterV3 == address(0)) {
            revert QuoterNotConfigured();
        }

        address pool;
        address tokenIn;
        address tokenOut;

        assembly {
            let inputPtr := input.offset
            pool := shr(96, calldataload(inputPtr))
            tokenIn := shr(96, calldataload(add(inputPtr, 20)))
            tokenOut := shr(96, calldataload(add(inputPtr, 40)))
        }

        // Get pool fee
        uint24 fee = IUniswapV3Pool(pool).fee();

        // Prepare QuoterV2 params for exact output
        IQuoterV2.QuoteExactOutputSingleParams memory params = IQuoterV2
            .QuoteExactOutputSingleParams({
            tokenIn: tokenIn,
            tokenOut: tokenOut,
            amount: amountOut,
            fee: fee,
            sqrtPriceLimitX96: 0 // No price limit
        });

        // Call QuoterV2 to get quote
        try IQuoterV2(quoterV3).quoteExactOutputSingle(params) returns (
            uint256 _amountIn,
            uint160,
            uint32,
            uint256
        ) {
            return _amountIn;
        } catch {
            revert SimulationFailed();
        }
    }

    /**
     * @notice Simulate a Uniswap V4 exact input swap using V4 Quoter
     * @dev Calls Uniswap V4 Quoter contract to get accurate quote
     * @param input Encoded input: (address poolManager, PoolKey, bool zeroForOne, bytes hookData)
     * @param amountIn The input amount
     * @return amountOut The estimated output amount from V4 Quoter
     */
    function _simulateV4SwapExactIn(
        bytes calldata input,
        uint256 amountIn
    ) internal returns (uint256 amountOut) {
        if (quoterV4 == address(0)) {
            revert QuoterNotConfigured();
        }

        // Decode V4 input
        (
            ,
            IUniswapV4PoolManager.PoolKey memory poolKey,
            bool zeroForOne,
            bytes memory hookData
        ) = abi.decode(input, (address, IUniswapV4PoolManager.PoolKey, bool, bytes));

        // Prepare V4 Quoter params
        IQuoterV4.QuoteExactSingleParams memory params = IQuoterV4
            .QuoteExactSingleParams({
            poolKey: poolKey,
            zeroForOne: zeroForOne,
            exactAmount: uint128(amountIn),
            sqrtPriceLimitX96: zeroForOne
                ? 4295128740  // MIN_SQRT_RATIO + 1
                : 1461446703485210103287273052203988822378723970341, // MAX_SQRT_RATIO - 1
            hookData: hookData
        });

        // Call V4 Quoter to get quote
        try IQuoterV4(quoterV4).quoteExactInputSingle(params) returns (
            uint256 _amountOut,
            uint256
        ) {
            return _amountOut;
        } catch {
            revert SimulationFailed();
        }
    }

    /**
     * @notice Simulate a Uniswap V4 exact output swap using V4 Quoter
     * @dev Calls Uniswap V4 Quoter contract to get accurate quote
     * @param input Encoded input: (address poolManager, PoolKey, bool zeroForOne, bytes hookData)
     * @param amountOut The desired output amount
     * @return amountIn The estimated input amount required from V4 Quoter
     */
    function _simulateV4SwapExactOut(
        bytes calldata input,
        uint256 amountOut
    ) internal returns (uint256 amountIn) {
        if (quoterV4 == address(0)) {
            revert QuoterNotConfigured();
        }

        // Decode V4 input
        (
            ,
            IUniswapV4PoolManager.PoolKey memory poolKey,
            bool zeroForOne,
            bytes memory hookData
        ) = abi.decode(input, (address, IUniswapV4PoolManager.PoolKey, bool, bytes));

        // Prepare V4 Quoter params for exact output
        IQuoterV4.QuoteExactSingleParams memory params = IQuoterV4
            .QuoteExactSingleParams({
            poolKey: poolKey,
            zeroForOne: zeroForOne,
            exactAmount: uint128(amountOut),
            sqrtPriceLimitX96: zeroForOne
                ? 4295128740  // MIN_SQRT_RATIO + 1
                : 1461446703485210103287273052203988822378723970341, // MAX_SQRT_RATIO - 1
            hookData: hookData
        });

        // Call V4 Quoter to get quote
        try IQuoterV4(quoterV4).quoteExactOutputSingle(params) returns (
            uint256 _amountIn,
            uint256
        ) {
            return _amountIn;
        } catch {
            revert SimulationFailed();
        }
    }

    /**
     * @notice Simulate exact output execution to estimate required input amount
     * @dev Works with V2, V3, and V4 swaps using appropriate quoter contracts
     *      Commands are processed in REVERSE order for exact output calculation
     *      NOTE: This function is not view because quoters use state-changing calls
     *      that revert. Use with eth_call (staticcall) off-chain for zero gas cost.
     * @param commands The commands to simulate (must be exact out commands)
     * @param inputs The encoded inputs for each command
     * @param amountOut The desired final output amount
     * @return estimatedAmountIn The estimated required input amount
     */
    function simulateExactOut(
        bytes calldata commands,
        bytes[] calldata inputs,
        uint256 amountOut
    ) external returns (uint256 estimatedAmountIn) {
        require(commands.length == inputs.length, "Length mismatch");
        require(commands.length > 0, "Empty commands");

        uint256 currentAmount = amountOut;

        // Process commands in REVERSE order for exact output
        for (uint256 i = commands.length; i > 0; i--) {
            uint256 commandType = uint8(commands[i - 1]);

            if (commandType == Commands.V2_SWAP_EXACT_OUT) {
                currentAmount = _simulateV2SwapExactOut(inputs[i - 1], currentAmount);
            } else if (commandType == Commands.V3_SWAP_EXACT_OUT) {
                currentAmount = _simulateV3SwapExactOut(inputs[i - 1], currentAmount);
            } else if (commandType == Commands.V4_SWAP_EXACT_OUT) {
                currentAmount = _simulateV4SwapExactOut(inputs[i - 1], currentAmount);
            } else {
                revert InvalidCommand();
            }
        }

        return currentAmount;
    }

    /**
     * @notice Simulate multiple paths and return the best one
     * @dev Only returns paths that successfully simulate
     * @param commandsList Array of command sequences to simulate
     * @param inputsList Array of input arrays for each command sequence
     * @param amountIn The input amount for all paths
     * @return bestAmountOut The best output amount found
     * @return bestPathIndex The index of the best path
     */
    function simulateMultiplePaths(
        bytes[] calldata commandsList,
        bytes[][] calldata inputsList,
        uint256 amountIn
    ) external returns (uint256 bestAmountOut, uint256 bestPathIndex) {
        require(commandsList.length == inputsList.length, "Length mismatch");
        require(commandsList.length > 0, "Empty paths");

        bestAmountOut = 0;
        bestPathIndex = 0;

        for (uint256 i = 0; i < commandsList.length; i++) {
            try this.simulate(commandsList[i], inputsList[i], amountIn) returns (
                uint256 estimatedOut
            ) {
                if (estimatedOut > bestAmountOut) {
                    bestAmountOut = estimatedOut;
                    bestPathIndex = i;
                }
            } catch {
                // Skip failed simulations
                continue;
            }
        }

        return (bestAmountOut, bestPathIndex);
    }

    /**
     * @notice Simulate and calculate expected profit
     * @param commands The commands to simulate
     * @param inputs The encoded inputs for each command
     * @param amountIn The initial input amount
     * @return profit The expected profit (0 if loss)
     * @return profitBps The profit in basis points (10000 = 100%)
     */
    function simulateProfit(
        bytes calldata commands,
        bytes[] calldata inputs,
        uint256 amountIn
    ) external returns (uint256 profit, uint256 profitBps) {
        uint256 amountOut = this.simulate(commands, inputs, amountIn);

        if (amountOut > amountIn) {
            profit = amountOut - amountIn;
            profitBps = (profit * 10000) / amountIn;
        } else {
            profit = 0;
            profitBps = 0;
        }

        return (profit, profitBps);
    }

    /**
     * @notice Batch simulate multiple arbitrage opportunities
     * @dev Useful for comparing many paths at once
     * @param commandsList Array of command sequences
     * @param inputsList Array of input arrays
     * @param amountsIn Array of input amounts
     * @return amountsOut Array of estimated output amounts
     * @return profits Array of estimated profits
     */
    function batchSimulate(
        bytes[] calldata commandsList,
        bytes[][] calldata inputsList,
        uint256[] calldata amountsIn
    ) external returns (uint256[] memory amountsOut, uint256[] memory profits) {
        require(commandsList.length == inputsList.length, "Length mismatch");
        require(commandsList.length == amountsIn.length, "Length mismatch");

        amountsOut = new uint256[](commandsList.length);
        profits = new uint256[](commandsList.length);

        for (uint256 i = 0; i < commandsList.length; i++) {
            try this.simulate(commandsList[i], inputsList[i], amountsIn[i]) returns (
                uint256 estimatedOut
            ) {
                amountsOut[i] = estimatedOut;
                profits[i] = estimatedOut > amountsIn[i]
                    ? estimatedOut - amountsIn[i]
                    : 0;
            } catch {
                amountsOut[i] = 0;
                profits[i] = 0;
            }
        }

        return (amountsOut, profits);
    }

    /**
     * @notice Get detailed simulation info for a path
     * @dev Returns step-by-step amounts through the path
     * @param commands The commands to simulate
     * @param inputs The encoded inputs for each command
     * @param amountIn The initial input amount
     * @return amounts Array of amounts at each step (including input)
     * @return totalProfit The total profit
     * @return profitBps The profit in basis points
     */
    function simulateWithDetails(
        bytes calldata commands,
        bytes[] calldata inputs,
        uint256 amountIn
    ) external returns (
        uint256[] memory amounts,
        uint256 totalProfit,
        uint256 profitBps
    ) {
        require(commands.length == inputs.length, "Length mismatch");
        require(commands.length > 0, "Empty commands");

        amounts = new uint256[](commands.length + 1);
        amounts[0] = amountIn;

        uint256 currentAmount = amountIn;

        // Simulate each command and record amounts
        for (uint256 i = 0; i < commands.length; i++) {
            uint256 commandType = uint8(commands[i]);

            if (commandType == Commands.V2_SWAP_EXACT_IN) {
                currentAmount = _simulateV2SwapExactIn(inputs[i], currentAmount);
            } else if (commandType == Commands.V3_SWAP_EXACT_IN) {
                currentAmount = _simulateV3SwapExactIn(inputs[i], currentAmount);
            } else if (commandType == Commands.V4_SWAP_EXACT_IN) {
                currentAmount = _simulateV4SwapExactIn(inputs[i], currentAmount);
            } else {
                revert InvalidCommand();
            }

            amounts[i + 1] = currentAmount;
        }

        // Calculate profit
        if (currentAmount > amountIn) {
            totalProfit = currentAmount - amountIn;
            profitBps = (totalProfit * 10000) / amountIn;
        } else {
            totalProfit = 0;
            profitBps = 0;
        }

        return (amounts, totalProfit, profitBps);
    }

    /**
     * @notice Simulate multiple paths for exact output and return the best one
     * @dev Only returns paths that successfully simulate. For exact out, "best" means lowest input required
     * @param commandsList Array of command sequences to simulate (must be exact out commands)
     * @param inputsList Array of input arrays for each command sequence
     * @param amountOut The desired output amount for all paths
     * @return bestAmountIn The lowest input amount required
     * @return bestPathIndex The index of the best path
     */
    function simulateMultiplePathsExactOut(
        bytes[] calldata commandsList,
        bytes[][] calldata inputsList,
        uint256 amountOut
    ) external returns (uint256 bestAmountIn, uint256 bestPathIndex) {
        require(commandsList.length == inputsList.length, "Length mismatch");
        require(commandsList.length > 0, "Empty paths");

        bestAmountIn = type(uint256).max;
        bestPathIndex = 0;

        for (uint256 i = 0; i < commandsList.length; i++) {
            try this.simulateExactOut(commandsList[i], inputsList[i], amountOut) returns (
                uint256 estimatedIn
            ) {
                // For exact out, lower input is better
                if (estimatedIn < bestAmountIn && estimatedIn > 0) {
                    bestAmountIn = estimatedIn;
                    bestPathIndex = i;
                }
            } catch {
                // Skip failed simulations
                continue;
            }
        }

        // If no valid path found, revert
        if (bestAmountIn == type(uint256).max) {
            revert SimulationFailed();
        }

        return (bestAmountIn, bestPathIndex);
    }

    /**
     * @notice Simulate exact output and calculate expected profit
     * @param commands The commands to simulate (must be exact out commands)
     * @param inputs The encoded inputs for each command
     * @param amountOut The desired final output amount
     * @return profit The expected profit (0 if loss)
     * @return profitBps The profit in basis points (10000 = 100%)
     */
    function simulateProfitExactOut(
        bytes calldata commands,
        bytes[] calldata inputs,
        uint256 amountOut
    ) external returns (uint256 profit, uint256 profitBps) {
        uint256 amountIn = this.simulateExactOut(commands, inputs, amountOut);

        // For exact out, profit = output - input
        if (amountOut > amountIn) {
            profit = amountOut - amountIn;
            profitBps = (profit * 10000) / amountIn;
        } else {
            profit = 0;
            profitBps = 0;
        }

        return (profit, profitBps);
    }

    /**
     * @notice Batch simulate multiple exact output arbitrage opportunities
     * @dev Useful for comparing many exact out paths at once
     * @param commandsList Array of command sequences (must be exact out commands)
     * @param inputsList Array of input arrays
     * @param amountsOut Array of desired output amounts
     * @return amountsIn Array of estimated required input amounts
     * @return profits Array of estimated profits
     */
    function batchSimulateExactOut(
        bytes[] calldata commandsList,
        bytes[][] calldata inputsList,
        uint256[] calldata amountsOut
    ) external returns (uint256[] memory amountsIn, uint256[] memory profits) {
        require(commandsList.length == inputsList.length, "Length mismatch");
        require(commandsList.length == amountsOut.length, "Length mismatch");

        amountsIn = new uint256[](commandsList.length);
        profits = new uint256[](commandsList.length);

        for (uint256 i = 0; i < commandsList.length; i++) {
            try this.simulateExactOut(commandsList[i], inputsList[i], amountsOut[i]) returns (
                uint256 estimatedIn
            ) {
                amountsIn[i] = estimatedIn;
                // For exact out, profit = output - input
                profits[i] = amountsOut[i] > estimatedIn
                    ? amountsOut[i] - estimatedIn
                    : 0;
            } catch {
                amountsIn[i] = 0;
                profits[i] = 0;
            }
        }

        return (amountsIn, profits);
    }

    /**
     * @notice Get detailed simulation info for exact output path
     * @dev Returns step-by-step amounts through the path in reverse order
     * @param commands The commands to simulate (must be exact out commands)
     * @param inputs The encoded inputs for each command
     * @param amountOut The desired final output amount
     * @return amounts Array of amounts at each step (amounts[0] = required input, amounts[last] = output)
     * @return totalProfit The total profit
     * @return profitBps The profit in basis points
     */
    function simulateExactOutWithDetails(
        bytes calldata commands,
        bytes[] calldata inputs,
        uint256 amountOut
    ) external returns (
        uint256[] memory amounts,
        uint256 totalProfit,
        uint256 profitBps
    ) {
        require(commands.length == inputs.length, "Length mismatch");
        require(commands.length > 0, "Empty commands");

        amounts = new uint256[](commands.length + 1);
        amounts[commands.length] = amountOut;

        uint256 currentAmount = amountOut;

        // Process commands in REVERSE order for exact output
        for (uint256 i = commands.length; i > 0; i--) {
            uint256 commandType = uint8(commands[i - 1]);

            if (commandType == Commands.V2_SWAP_EXACT_OUT) {
                currentAmount = _simulateV2SwapExactOut(inputs[i - 1], currentAmount);
            } else if (commandType == Commands.V3_SWAP_EXACT_OUT) {
                currentAmount = _simulateV3SwapExactOut(inputs[i - 1], currentAmount);
            } else if (commandType == Commands.V4_SWAP_EXACT_OUT) {
                currentAmount = _simulateV4SwapExactOut(inputs[i - 1], currentAmount);
            } else {
                revert InvalidCommand();
            }

            amounts[i - 1] = currentAmount;
        }

        // amounts[0] is the required input
        uint256 amountIn = amounts[0];

        // Calculate profit: output - input
        if (amountOut > amountIn) {
            totalProfit = amountOut - amountIn;
            profitBps = (totalProfit * 10000) / amountIn;
        } else {
            totalProfit = 0;
            profitBps = 0;
        }

        return (amounts, totalProfit, profitBps);
    }
}
