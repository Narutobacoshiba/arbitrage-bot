// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/**
 * @title IUniswapV4PoolManager
 * @notice Simplified interface for Uniswap V4 PoolManager
 */
interface IUniswapV4PoolManager {
    struct PoolKey {
        address currency0;
        address currency1;
        uint24 fee;
        int24 tickSpacing;
        address hooks;
    }

    struct SwapParams {
        bool zeroForOne;
        int256 amountSpecified;
        uint160 sqrtPriceLimitX96;
    }

    function swap(
        PoolKey memory key,
        SwapParams memory params,
        bytes calldata hookData
    ) external returns (int256 amount0Delta, int256 amount1Delta);

    function take(address currency, address to, uint256 amount) external;
    function settle(address currency) external payable returns (uint256);
}
