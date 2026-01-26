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
import "./interfaces/IQuoterV2.sol";
import "./interfaces/IQuoterV4.sol";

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

    /// @notice Uniswap V3 QuoterV2 address
    address public immutable quoterV3;

    /// @notice Uniswap V4 Quoter address
    address public immutable quoterV4;

    /// @notice Thrown when the final output amount is less than the minimum
    error InsufficientOutputAmount();

    /// @notice Thrown when an invalid command is provided
    error InvalidCommand();

    /// @notice Thrown when V3 callback is called by unauthorized address
    error UnauthorizedCallback();

    /// @notice Thrown when input amount exceeds maximum for exact out swap
    error ExcessiveInputAmount();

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
     * @param _quoterV3 Address of Uniswap V3 QuoterV2 contract
     * @param _quoterV4 Address of Uniswap V4 Quoter contract
     */
    constructor(address _quoterV3, address _quoterV4) {
        quoterV3 = _quoterV3;
        quoterV4 = _quoterV4;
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
        
        IERC20(tokenOut).transfer(recipient, currentAmount);

        emit ArbitrageExecuted(recipient, tokenIn, tokenOut, amountIn, currentAmount);

        return currentAmount;
    }

    /**
     * @notice Execute a series of swap commands with exact output
     * @dev Commands are processed in REVERSE order to calculate required inputs
     * @param commands The commands to execute (each byte is a command type - must be exact out commands)
     * @param inputs The encoded inputs for each command
     * @param amountOut The desired final output amount
     * @param amountInMaximum The maximum acceptable input amount (slippage protection)
     * @param recipient The address to receive the final output tokens
     * @return amountIn The actual input amount used
     */
    function executeExactOut(
        bytes calldata commands,
        bytes[] calldata inputs,
        uint256 amountOut,
        uint256 amountInMaximum,
        address recipient
    ) external returns (uint256 amountIn) {
        require(commands.length == inputs.length, "Length mismatch");
        require(commands.length > 0, "Empty commands");

        // Calculate required amounts by processing in reverse
        uint256[] memory amounts = new uint256[](commands.length + 1);
        amounts[commands.length] = amountOut;

        // Calculate required input amounts in reverse order
        for (uint256 i = commands.length; i > 0; i--) {
            uint256 commandType = uint8(commands[i - 1]);
            uint256 requiredIn = _calculateRequiredInput(
                commandType,
                inputs[i - 1],
                amounts[i]
            );
            amounts[i - 1] = requiredIn;
        }

        // Check if required input exceeds maximum
        amountIn = amounts[0];
        if (amountIn > amountInMaximum) {
            revert ExcessiveInputAmount();
        }

        // Get initial token
        address tokenIn = _getTokenIn(uint8(commands[0]), inputs[0]);

        // Transfer initial input tokens from sender
        IERC20(tokenIn).transferFrom(msg.sender, address(this), amountIn);

        // Execute swaps in forward order using calculated amounts
        for (uint256 i = 0; i < commands.length; i++) {
            uint256 commandType = uint8(commands[i]);

            if (commandType == Commands.V2_SWAP_EXACT_OUT) {
                _v2SwapExactOut(inputs[i], amounts[i + 1]);
            } else if (commandType == Commands.V3_SWAP_EXACT_OUT) {
                _v3SwapExactOut(inputs[i], amounts[i + 1]);
            } else if (commandType == Commands.V4_SWAP_EXACT_OUT) {
                _v4SwapExactOut(inputs[i], amounts[i + 1]);
            } else {
                revert InvalidCommand();
            }
        }

        // Get final token
        uint256 lastCommand = uint8(commands[commands.length - 1]);
        address tokenOut = _getTokenOut(lastCommand, inputs[inputs.length - 1]);

        IERC20(tokenOut).transfer(recipient, amountOut);

        emit ArbitrageExecuted(recipient, tokenIn, tokenOut, amountIn, amountOut);

        return amountIn;
    }

    /**
     * @notice Calculate required input for exact output
     */
    function _calculateRequiredInput(
        uint256 commandType,
        bytes calldata input,
        uint256 amountOut
    ) internal returns (uint256 amountIn) {
        if (commandType == Commands.V2_SWAP_EXACT_OUT) {
            return _calculateV2ExactOut(input, amountOut);
        } else if (commandType == Commands.V3_SWAP_EXACT_OUT) {
            return _calculateV3ExactOut(input, amountOut);
        } else if (commandType == Commands.V4_SWAP_EXACT_OUT) {
            return _calculateV4ExactOut(input, amountOut);
        }
        revert InvalidCommand();
    }

    /**
     * @notice Calculate required input for V2 exact output
     */
    function _calculateV2ExactOut(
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

        (uint112 reserve0, uint112 reserve1,) = IUniswapV2Pair(pair).getReserves();
        address token0 = IUniswapV2Pair(pair).token0();
        bool isToken0 = tokenIn == token0;

        (uint112 reserveIn, uint112 reserveOut) = isToken0
            ? (reserve0, reserve1)
            : (reserve1, reserve0);

        require(amountOut < reserveOut, "Insufficient liquidity");
        uint256 numerator = uint256(reserveIn) * amountOut * 1000;
        uint256 denominator = (uint256(reserveOut) - amountOut) * 997;
        amountIn = (numerator / denominator) + 1;

        return amountIn;
    }

    /**
     * @notice Calculate required input for V3 exact output using QuoterV2
     */
    function _calculateV3ExactOut(
        bytes calldata input,
        uint256 amountOut
    ) internal returns (uint256 amountIn) {
        require(quoterV3 != address(0), "Quoter not configured");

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

        // Determine swap direction
        address token0 = IUniswapV3Pool(pool).token0();
        bool zeroForOne = tokenIn == token0;

        // Prepare QuoterV2 params for exact output
        IQuoterV2.QuoteExactOutputSingleParams memory params = IQuoterV2
            .QuoteExactOutputSingleParams({
            tokenIn: tokenIn,
            tokenOut: tokenOut,
            amount: amountOut,
            fee: fee,
            sqrtPriceLimitX96: zeroForOne
                ? 4295128740  // MIN_SQRT_RATIO + 1
                : 1461446703485210103287273052203988822378723970341 // MAX_SQRT_RATIO - 1
        });

        // Call QuoterV2 to get quote
        (uint256 _amountIn, , , ) = IQuoterV2(quoterV3).quoteExactOutputSingle(params);
        return _amountIn;
    }

    /**
     * @notice Calculate required input for V4 exact output using QuoterV4
     */
    function _calculateV4ExactOut(
        bytes calldata input,
        uint256 amountOut
    ) internal returns (uint256 amountIn) {
        require(quoterV4 != address(0), "Quoter V4 not configured");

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

        // Call V4 Quoter to get quote for exact output
        (uint256 _amountIn, ) = IQuoterV4(quoterV4).quoteExactOutputSingle(params);
        return _amountIn;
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
     * @notice Execute a Uniswap V2 exact output swap
     * @param input Encoded input: (address pair, address tokenIn, address tokenOut)
     * @param amountOut The desired output amount
     * @return amountIn The input amount used
     */
    function _v2SwapExactOut(
        bytes calldata input,
        uint256 amountOut
    ) internal returns (uint256 amountIn) {
        address pair;
        address tokenIn;
        address tokenOut;

        assembly {
            let inputPtr := input.offset
            pair := shr(96, calldataload(inputPtr))
            tokenIn := shr(96, calldataload(add(inputPtr, 20)))
            tokenOut := shr(96, calldataload(add(inputPtr, 40)))
        }

        // Calculate required input
        (uint112 reserve0, uint112 reserve1,) = IUniswapV2Pair(pair).getReserves();
        address token0 = IUniswapV2Pair(pair).token0();
        bool isToken0 = tokenIn == token0;

        (uint112 reserveIn, uint112 reserveOut) = isToken0
            ? (reserve0, reserve1)
            : (reserve1, reserve0);

        require(amountOut < reserveOut, "Insufficient liquidity");
        uint256 numerator = uint256(reserveIn) * amountOut * 1000;
        uint256 denominator = (uint256(reserveOut) - amountOut) * 997;
        amountIn = (numerator / denominator) + 1;

        // Transfer tokens to pair
        IERC20(tokenIn).transfer(pair, amountIn);

        // Execute swap
        (uint256 amount0Out, uint256 amount1Out) = isToken0
            ? (uint256(0), amountOut)
            : (amountOut, uint256(0));

        IUniswapV2Pair(pair).swap(amount0Out, amount1Out, address(this), "");

        emit SwapExecuted(Commands.V2_SWAP_EXACT_OUT, tokenIn, tokenOut, amountIn, amountOut);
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
     * @notice Execute a Uniswap V3 exact output swap
     * @param input Encoded input: (address pool, address tokenIn, address tokenOut)
     * @param amountOut The desired output amount
     * @return amountIn The input amount used
     */
    function _v3SwapExactOut(
        bytes calldata input,
        uint256 amountOut
    ) internal returns (uint256 amountIn) {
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

        // Execute swap with negative amountSpecified for exact output
        uint160 sqrtPriceLimitX96 = zeroForOne
            ? 4295128740
            : 1461446703485210103287273052203988822378723970341;

        bytes memory data = abi.encode(pool, tokenIn);

        (int256 amount0, int256 amount1) = IUniswapV3Pool(pool).swap(
            address(this),
            zeroForOne,
            -int256(amountOut), // Negative for exact output
            sqrtPriceLimitX96,
            data
        );

        // The input is the positive delta for the input token
        amountIn = uint256(zeroForOne ? amount0 : amount1);

        emit SwapExecuted(Commands.V3_SWAP_EXACT_OUT, tokenIn, tokenOut, amountIn, amountOut);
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
     * @notice Execute a Uniswap V4 exact output swap
     * @param input Encoded input: (address poolManager, PoolKey, bool zeroForOne, bytes hookData)
     * @param amountOut The desired output amount
     * @return amountIn The input amount used
     */
    function _v4SwapExactOut(
        bytes calldata input,
        uint256 amountOut
    ) internal returns (uint256 amountIn) {
        // Decode input
        (
            address poolManager,
            IUniswapV4PoolManager.PoolKey memory poolKey,
            bool zeroForOne,
            bytes memory hookData
        ) = abi.decode(input, (address, IUniswapV4PoolManager.PoolKey, bool, bytes));

        address tokenIn = zeroForOne ? poolKey.currency0 : poolKey.currency1;
        address tokenOut = zeroForOne ? poolKey.currency1 : poolKey.currency0;

        // Approve pool manager (will be adjusted after swap)
        IERC20(tokenIn).approve(poolManager, type(uint256).max);

        // Setup swap params with negative amount for exact output
        IUniswapV4PoolManager.SwapParams memory params = IUniswapV4PoolManager.SwapParams({
            zeroForOne: zeroForOne,
            amountSpecified: -int256(amountOut), // Negative for exact output
            sqrtPriceLimitX96: zeroForOne
                ? 4295128739
                : 1461446703485210103287273052203988822378723970342
        });

        // Execute swap
        (int256 amount0Delta, int256 amount1Delta) = IUniswapV4PoolManager(poolManager).swap(
            poolKey,
            params,
            hookData
        );

        // Get actual input amount
        amountIn = uint256(zeroForOne ? amount0Delta : amount1Delta);

        // Settle input token
        IUniswapV4PoolManager(poolManager).settle{value: 0}(tokenIn);

        // Take output token
        IUniswapV4PoolManager(poolManager).take(tokenOut, address(this), amountOut);

        emit SwapExecuted(Commands.V4_SWAP_EXACT_OUT, tokenIn, tokenOut, amountIn, amountOut);
    }

    /**
     * @notice Helper to extract input token from command input
     */
    function _getTokenIn(uint256 commandType, bytes calldata input) internal pure returns (address) {
        if (commandType == Commands.V2_SWAP_EXACT_IN || commandType == Commands.V3_SWAP_EXACT_IN ||
            commandType == Commands.V2_SWAP_EXACT_OUT || commandType == Commands.V3_SWAP_EXACT_OUT) {
            // TokenIn is at offset 20 (after pool/pair address)
            address tokenIn;
            assembly {
                tokenIn := shr(96, calldataload(add(input.offset, 20)))
            }
            return tokenIn;
        } else if (commandType == Commands.V4_SWAP_EXACT_IN || commandType == Commands.V4_SWAP_EXACT_OUT) {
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
        if (commandType == Commands.V2_SWAP_EXACT_IN || commandType == Commands.V3_SWAP_EXACT_IN ||
            commandType == Commands.V2_SWAP_EXACT_OUT || commandType == Commands.V3_SWAP_EXACT_OUT) {
            // TokenOut is at offset 40 (after pool/pair address and tokenIn)
            address tokenOut;
            assembly {
                tokenOut := shr(96, calldataload(add(input.offset, 40)))
            }
            return tokenOut;
        } else if (commandType == Commands.V4_SWAP_EXACT_IN || commandType == Commands.V4_SWAP_EXACT_OUT) {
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
