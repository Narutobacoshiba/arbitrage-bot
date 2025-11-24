// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./IUniswapV4PoolManager.sol";

/**
 * @title IQuoterV4
 * @notice Interface for Uniswap V4 Quoter contract
 * @dev Used for simulating V4 swaps to get expected output amounts
 */
interface IQuoterV4 {
    struct QuoteExactSingleParams {
        IUniswapV4PoolManager.PoolKey poolKey;
        bool zeroForOne;
        uint128 exactAmount;
        uint160 sqrtPriceLimitX96;
        bytes hookData;
    }

    struct QuoteExactParams {
        address currency;
        IUniswapV4PoolManager.PoolKey[] path;
        uint128 exactAmount;
    }

    /// @notice Returns the amount out for a given exact input but for a swap of a single pool
    /// @param params The params for the quote, encoded as QuoteExactSingleParams
    /// @return amountOut The amount of the output token that would be received
    /// @return gasEstimate The estimate of the gas used
    function quoteExactInputSingle(QuoteExactSingleParams memory params)
        external
        returns (uint256 amountOut, uint256 gasEstimate);

    /// @notice Returns the amount out for a given exact input swap without executing the swap
    /// @param params The params for the quote, encoded as QuoteExactParams
    /// @return amountOut The amount of the output token that would be received
    /// @return gasEstimate The estimate of the gas used
    function quoteExactInput(QuoteExactParams memory params)
        external
        returns (uint256 amountOut, uint256 gasEstimate);

    /// @notice Returns the amount in for a given exact output but for a swap of a single pool
    /// @param params The params for the quote
    /// @return amountIn The amount of the input token that would be required
    /// @return gasEstimate The estimate of the gas used
    function quoteExactOutputSingle(QuoteExactSingleParams memory params)
        external
        returns (uint256 amountIn, uint256 gasEstimate);
}
