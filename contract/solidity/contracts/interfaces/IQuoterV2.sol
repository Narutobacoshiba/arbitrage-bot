// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/**
 * @title IQuoterV2
 * @notice Interface for Uniswap V3 QuoterV2 contract
 * @dev Used for simulating V3 swaps to get expected output amounts
 */
interface IQuoterV2 {
    struct QuoteExactInputSingleParams {
        address tokenIn;
        address tokenOut;
        uint256 amountIn;
        uint24 fee;
        uint160 sqrtPriceLimitX96;
    }

    struct QuoteExactInputParams {
        bytes path;
        uint256 amountIn;
    }

    struct QuoteExactOutputSingleParams {
        address tokenIn;
        address tokenOut;
        uint256 amount;
        uint24 fee;
        uint160 sqrtPriceLimitX96;
    }

    struct QuoteExactOutputParams {
        bytes path;
        uint256 amountOut;
    }

    /// @notice Returns the amount out received for a given exact input swap without executing the swap
    /// @param params The params for the quote, encoded as QuoteExactInputSingleParams
    /// @return amountOut The amount of tokenOut that would be received
    /// @return sqrtPriceX96After The sqrt price of the pool after the swap
    /// @return initializedTicksCrossed The number of initialized ticks the swap crossed
    /// @return gasEstimate The estimate of the gas used
    function quoteExactInputSingle(QuoteExactInputSingleParams memory params)
        external
        returns (
            uint256 amountOut,
            uint160 sqrtPriceX96After,
            uint32 initializedTicksCrossed,
            uint256 gasEstimate
        );

    /// @notice Returns the amount out received for a given exact input swap without executing the swap
    /// @param params The params for the quote, encoded as QuoteExactInputParams
    /// @return amountOut The amount of the output token that would be received
    /// @return sqrtPriceX96AfterList The sqrt price of the pool after each hop
    /// @return initializedTicksCrossedList The number of initialized ticks each hop crossed
    /// @return gasEstimate The estimate of the gas used
    function quoteExactInput(QuoteExactInputParams memory params)
        external
        returns (
            uint256 amountOut,
            uint160[] memory sqrtPriceX96AfterList,
            uint32[] memory initializedTicksCrossedList,
            uint256 gasEstimate
        );

    /// @notice Returns the amount in required for a given exact output swap without executing the swap
    /// @param params The params for the quote, encoded as QuoteExactOutputSingleParams
    /// @return amountIn The amount of tokenIn that would be required
    /// @return sqrtPriceX96After The sqrt price of the pool after the swap
    /// @return initializedTicksCrossed The number of initialized ticks the swap crossed
    /// @return gasEstimate The estimate of the gas used
    function quoteExactOutputSingle(QuoteExactOutputSingleParams memory params)
        external
        returns (
            uint256 amountIn,
            uint160 sqrtPriceX96After,
            uint32 initializedTicksCrossed,
            uint256 gasEstimate
        );

    /// @notice Returns the amount in required for a given exact output swap without executing the swap
    /// @param params The params for the quote, encoded as QuoteExactOutputParams
    /// @return amountIn The amount of the input token that would be required
    /// @return sqrtPriceX96AfterList The sqrt price of the pool after each hop
    /// @return initializedTicksCrossedList The number of initialized ticks each hop crossed
    /// @return gasEstimate The estimate of the gas used
    function quoteExactOutput(QuoteExactOutputParams memory params)
        external
        returns (
            uint256 amountIn,
            uint160[] memory sqrtPriceX96AfterList,
            uint32[] memory initializedTicksCrossedList,
            uint256 gasEstimate
        );
}
