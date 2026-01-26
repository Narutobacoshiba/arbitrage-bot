// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./Commands.sol";
import "./BytesLib.sol";
import "./interfaces/IERC20.sol";
import "./interfaces/IWETH.sol";
import "./interfaces/IUniswapV2Pair.sol";
import "./interfaces/IUniswapV3Pool.sol";
import "./interfaces/IUniswapV3SwapCallback.sol";
import "./interfaces/IUniswapV4PoolManager.sol";

/**
 * @title UniversalArbitrageRouter
 * @notice A universal router for executing arbitrage across Uniswap V2, V3, and V4
 * @dev Follows Uniswap V4 Universal Router design pattern
 *      - Supports chained swaps where output of one becomes input of next
 *      - Only performs slippage check on final output amount
 *      - All swaps are "exact in" mode
 */
contract UniversalArbitrageRouter is IUniswapV3SwapCallback {
    using BytesLib for bytes;

    /// @notice Address of the wrapped IP token (e.g., WIP)
    address public immutable wrappedIP;

    /// @notice Thrown when the final output amount is less than the minimum
    error InsufficientOutputAmount();

    /// @notice Thrown when an invalid command is provided
    error InvalidCommand();

    /// @notice Thrown when V3 callback is called by unauthorized address
    error UnauthorizedCallback();

    /// @notice Emitted when a swap is executed
    event SwapExecuted(
        uint256 indexed commandType,
        address indexed tokenIn,
        address indexed tokenOut,
        uint256 amountIn,
        uint256 amountOut
    );

    /// @notice Emitted when arbitrage execution completes
    event ArbitrageExecuted(
        address indexed recipient,
        address indexed tokenIn,
        address indexed tokenOut,
        uint256 amountIn,
        uint256 finalAmountOut
    );

    /**
     * @notice Constructor
     * @param _wrappedIP Address of the wrapped IP token
     */
    constructor(address _wrappedIP) {
        wrappedIP = _wrappedIP;
    }

    /**
     * @notice Execute a series of swap commands
     * @param commands The commands to execute (each byte is a command type)
     * @param inputs The encoded inputs for each command
     * @param amountIn The initial input amount
     * @param amountOutMinimum The minimum acceptable final output amount (slippage protection)
     * @param recipient The address to receive the final output tokens
     * @return amountOut The final output amount
     */
    function execute(
        bytes calldata commands,
        bytes[] calldata inputs,
        uint256 amountIn,
        uint256 amountOutMinimum,
        address recipient
    ) external returns (uint256 amountOut) {
        require(commands.length == inputs.length, "Length mismatch");
        require(commands.length > 0, "Empty commands");

        uint256 currentAmount = amountIn;
        address tokenIn;
        address tokenOut;

        // Store initial token for event
        if (commands.length > 0) {
            uint256 commandType = uint8(commands[0]);
            tokenIn = _getTokenIn(commandType, inputs[0]);
        }

        // Transfer initial input tokens from sender
        if (currentAmount > 0) {
            IERC20(tokenIn).transferFrom(msg.sender, address(this), currentAmount);
        }

        // Execute each command in sequence
        for (uint256 i = 0; i < commands.length; i++) {
            uint256 commandType = uint8(commands[i]);

            if (commandType == Commands.V2_SWAP_EXACT_IN) {
                currentAmount = _v2SwapExactIn(inputs[i], currentAmount);
            } else if (commandType == Commands.V3_SWAP_EXACT_IN) {
                currentAmount = _v3SwapExactIn(inputs[i], currentAmount);
            } else if (commandType == Commands.V4_SWAP_EXACT_IN) {
                currentAmount = _v4SwapExactIn(inputs[i], currentAmount);
            } else {
                revert InvalidCommand();
            }
        }

        // Final slippage check - only check at the end
        if (currentAmount < amountOutMinimum) {
            revert InsufficientOutputAmount();
        }

        // Get final token for event
        uint256 lastCommand = uint8(commands[commands.length - 1]);
        tokenOut = _getTokenOut(lastCommand, inputs[inputs.length - 1]);

        // Check if output token is wrapped IP - if so, unwrap and transfer native IP
        if (tokenOut == wrappedIP) {
            // Unwrap wrapped IP to native IP
            IWETH(wrappedIP).withdraw(currentAmount);

            // Transfer native IP to recipient
            (bool success, ) = recipient.call{value: currentAmount}("");
            require(success, "IP transfer failed");
        } else {
            // Transfer ERC20 token to recipient
            IERC20(tokenOut).transfer(recipient, currentAmount);
        }

        emit ArbitrageExecuted(recipient, tokenIn, tokenOut, amountIn, currentAmount);

        return currentAmount;
    }

    /**
     * @notice Execute a Uniswap V2 exact input swap
     * @param input Encoded input: (address pair, address tokenIn, address tokenOut)
     * @param amountIn The input amount
     * @return amountOut The output amount
     */
    function _v2SwapExactIn(
        bytes calldata input,
        uint256 amountIn
    ) internal returns (uint256 amountOut) {
        address pair;
        address tokenIn;
        address tokenOut;

        assembly {
            // Load the calldata pointer
            let inputPtr := input.offset

            // Read pair (20 bytes)
            pair := shr(96, calldataload(inputPtr))

            // Read tokenIn (20 bytes at offset 20)
            tokenIn := shr(96, calldataload(add(inputPtr, 20)))

            // Read tokenOut (20 bytes at offset 40)
            tokenOut := shr(96, calldataload(add(inputPtr, 40)))
        }

        // Transfer tokens to pair
        IERC20(tokenIn).transfer(pair, amountIn);

        // Get reserves to calculate output
        (uint112 reserve0, uint112 reserve1,) = IUniswapV2Pair(pair).getReserves();

        address token0 = IUniswapV2Pair(pair).token0();
        bool isToken0 = tokenIn == token0;

        (uint112 reserveIn, uint112 reserveOut) = isToken0
            ? (reserve0, reserve1)
            : (reserve1, reserve0);

        // Calculate output amount using V2 formula: amountOut = (amountIn * 997 * reserveOut) / (reserveIn * 1000 + amountIn * 997)
        uint256 amountInWithFee = amountIn * 997;
        amountOut = (amountInWithFee * reserveOut) / (reserveIn * 1000 + amountInWithFee);

        // Execute swap
        (uint256 amount0Out, uint256 amount1Out) = isToken0
            ? (uint256(0), amountOut)
            : (amountOut, uint256(0));

        IUniswapV2Pair(pair).swap(amount0Out, amount1Out, address(this), "");

        emit SwapExecuted(Commands.V2_SWAP_EXACT_IN, tokenIn, tokenOut, amountIn, amountOut);
    }

    /**
     * @notice Execute a Uniswap V3 exact input swap
     * @param input Encoded input: (address pool, address tokenIn, address tokenOut)
     * @param amountIn The input amount
     * @return amountOut The output amount
     */
    function _v3SwapExactIn(
        bytes calldata input,
        uint256 amountIn
    ) internal returns (uint256 amountOut) {
        address pool;
        address tokenIn;
        address tokenOut;

        assembly {
            let inputPtr := input.offset
            pool := shr(96, calldataload(inputPtr))
            tokenIn := shr(96, calldataload(add(inputPtr, 20)))
            tokenOut := shr(96, calldataload(add(inputPtr, 40)))
        }

        // Determine swap direction
        address token0 = IUniswapV3Pool(pool).token0();
        bool zeroForOne = tokenIn == token0;

        // Execute swap
        // sqrtPriceLimitX96: 0 means no price limit
        uint160 sqrtPriceLimitX96 = zeroForOne
            ? 4295128740  // MIN_SQRT_RATIO + 1
            : 1461446703485210103287273052203988822378723970341; // MAX_SQRT_RATIO - 1

        // Encode callback data: pool address and tokenIn
        bytes memory data = abi.encode(pool, tokenIn);

        (int256 amount0, int256 amount1) = IUniswapV3Pool(pool).swap(
            address(this),
            zeroForOne,
            int256(amountIn),
            sqrtPriceLimitX96,
            data
        );

        // The output is the negative of the delta for the output token
        amountOut = uint256(-(zeroForOne ? amount1 : amount0));

        emit SwapExecuted(Commands.V3_SWAP_EXACT_IN, tokenIn, tokenOut, amountIn, amountOut);
    }

    /**
     * @notice Callback for Uniswap V3 swap
     * @param amount0Delta The change in token0 balance
     * @param amount1Delta The change in token1 balance
     * @param data Encoded callback data (pool address, tokenIn address)
     */
    function uniswapV3SwapCallback(
        int256 amount0Delta,
        int256 amount1Delta,
        bytes calldata data
    ) external override {
        // Decode callback data
        (address expectedPool, address tokenIn) = abi.decode(data, (address, address));

        // Verify callback is from expected pool
        if (msg.sender != expectedPool) {
            revert UnauthorizedCallback();
        }

        // Pay the pool
        uint256 amountToPay = amount0Delta > 0 ? uint256(amount0Delta) : uint256(amount1Delta);
        IERC20(tokenIn).transfer(msg.sender, amountToPay);
    }

    function storyHuntV3SwapCallback(
        int256 amount0Delta,
        int256 amount1Delta,
        bytes calldata data
    ) external {
        // Decode callback data
        (address expectedPool, address tokenIn) = abi.decode(data, (address, address));

        // Verify callback is from expected pool
        if (msg.sender != expectedPool) {
            revert UnauthorizedCallback();
        }

        // Pay the pool
        uint256 amountToPay = amount0Delta > 0 ? uint256(amount0Delta) : uint256(amount1Delta);
        IERC20(tokenIn).transfer(msg.sender, amountToPay);
    }

    /**
     * @notice Execute a Uniswap V4 exact input swap
     * @param input Encoded input: (address poolManager, PoolKey, bool zeroForOne, bytes hookData)
     * @param amountIn The input amount
     * @return amountOut The output amount
     */
    function _v4SwapExactIn(
        bytes calldata input,
        uint256 amountIn
    ) internal returns (uint256 amountOut) {
        // Decode input
        (
            address poolManager,
            IUniswapV4PoolManager.PoolKey memory poolKey,
            bool zeroForOne,
            bytes memory hookData
        ) = abi.decode(input, (address, IUniswapV4PoolManager.PoolKey, bool, bytes));

        address tokenIn = zeroForOne ? poolKey.currency0 : poolKey.currency1;
        address tokenOut = zeroForOne ? poolKey.currency1 : poolKey.currency0;

        // Approve pool manager
        IERC20(tokenIn).approve(poolManager, amountIn);

        // Setup swap params
        IUniswapV4PoolManager.SwapParams memory params = IUniswapV4PoolManager.SwapParams({
            zeroForOne: zeroForOne,
            amountSpecified: int256(amountIn),
            sqrtPriceLimitX96: zeroForOne
                ? 4295128739  // MIN_SQRT_RATIO + 1
                : 1461446703485210103287273052203988822378723970342 // MAX_SQRT_RATIO - 1
        });

        // Execute swap
        (int256 amount0Delta, int256 amount1Delta) = IUniswapV4PoolManager(poolManager).swap(
            poolKey,
            params,
            hookData
        );

        // Settle input token
        IUniswapV4PoolManager(poolManager).settle{value: 0}(tokenIn);

        // Take output token
        amountOut = uint256(-(zeroForOne ? amount1Delta : amount0Delta));
        IUniswapV4PoolManager(poolManager).take(tokenOut, address(this), amountOut);

        emit SwapExecuted(Commands.V4_SWAP_EXACT_IN, tokenIn, tokenOut, amountIn, amountOut);
    }

    /**
     * @notice Helper to extract input token from command input
     */
    function _getTokenIn(uint256 commandType, bytes calldata input) internal pure returns (address) {
        if (commandType == Commands.V2_SWAP_EXACT_IN || commandType == Commands.V3_SWAP_EXACT_IN) {
            // TokenIn is at offset 20 (after pool/pair address)
            address tokenIn;
            assembly {
                tokenIn := shr(96, calldataload(add(input.offset, 20)))
            }
            return tokenIn;
        } else if (commandType == Commands.V4_SWAP_EXACT_IN) {
            (
                ,
                IUniswapV4PoolManager.PoolKey memory poolKey,
                bool zeroForOne,
            ) = abi.decode(input, (address, IUniswapV4PoolManager.PoolKey, bool, bytes));
            return zeroForOne ? poolKey.currency0 : poolKey.currency1;
        }
        revert InvalidCommand();
    }

    /**
     * @notice Helper to extract output token from command input
     */
    function _getTokenOut(uint256 commandType, bytes calldata input) internal pure returns (address) {
        if (commandType == Commands.V2_SWAP_EXACT_IN || commandType == Commands.V3_SWAP_EXACT_IN) {
            // TokenOut is at offset 40 (after pool/pair address and tokenIn)
            address tokenOut;
            assembly {
                tokenOut := shr(96, calldataload(add(input.offset, 40)))
            }
            return tokenOut;
        } else if (commandType == Commands.V4_SWAP_EXACT_IN) {
            (
                ,
                IUniswapV4PoolManager.PoolKey memory poolKey,
                bool zeroForOne,
            ) = abi.decode(input, (address, IUniswapV4PoolManager.PoolKey, bool, bytes));
            return zeroForOne ? poolKey.currency1 : poolKey.currency0;
        }
        revert InvalidCommand();
    }

    /**
     * @notice Simulate execution to estimate final output amount
     * @dev This is a view function that calculates expected outputs without executing trades
     *      - V2: Accurate calculation using reserves
     *      - V3/V4: Returns 0 (use off-chain simulation or Quoter contracts)
     * @param commands The commands to simulate
     * @param inputs The encoded inputs for each command
     * @param amountIn The initial input amount
     * @return estimatedAmountOut The estimated final output amount
     */
    function simulate(
        bytes calldata commands,
        bytes[] calldata inputs,
        uint256 amountIn
    ) external view returns (uint256 estimatedAmountOut) {
        require(commands.length == inputs.length, "Length mismatch");
        require(commands.length > 0, "Empty commands");

        uint256 currentAmount = amountIn;

        // Simulate each command in sequence
        for (uint256 i = 0; i < commands.length; i++) {
            uint256 commandType = uint8(commands[i]);

            if (commandType == Commands.V2_SWAP_EXACT_IN) {
                currentAmount = _simulateV2SwapExactIn(inputs[i], currentAmount);
            } else if (commandType == Commands.V3_SWAP_EXACT_IN) {
                // V3 requires callback mechanism, cannot simulate in view function
                // Return 0 to indicate simulation not available
                // Users should use Uniswap V3 Quoter contract for accurate quotes
                return 0;
            } else if (commandType == Commands.V4_SWAP_EXACT_IN) {
                // V4 requires PoolManager interaction, cannot simulate in view function
                // Return 0 to indicate simulation not available
                // Users should use Uniswap V4 Quoter contract for accurate quotes
                return 0;
            } else {
                revert InvalidCommand();
            }
        }

        return currentAmount;
    }

    /**
     * @notice Simulate a Uniswap V2 exact input swap
     * @dev Uses the same calculation as the actual swap for accuracy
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

        // Calculate output amount using V2 formula
        uint256 amountInWithFee = amountIn * 997;
        amountOut = (amountInWithFee * reserveOut) / (reserveIn * 1000 + amountInWithFee);

        return amountOut;
    }

    /**
     * @notice Simulate multiple V2-only paths and return best output
     * @dev Only works for V2 swaps. For V3/V4, use Quoter contracts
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
    ) external view returns (uint256 bestAmountOut, uint256 bestPathIndex) {
        require(commandsList.length == inputsList.length, "Length mismatch");
        require(commandsList.length > 0, "Empty paths");

        bestAmountOut = 0;
        bestPathIndex = 0;

        for (uint256 i = 0; i < commandsList.length; i++) {
            uint256 estimatedOut = this.simulate(commandsList[i], inputsList[i], amountIn);

            // Skip paths that returned 0 (V3/V4 or errors)
            if (estimatedOut > bestAmountOut) {
                bestAmountOut = estimatedOut;
                bestPathIndex = i;
            }
        }

        return (bestAmountOut, bestPathIndex);
    }

    /**
     * @notice Allow contract to receive ETH (in case needed for V4 native currency)
     */
    receive() external payable {}
}
