// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/**
 * @title Commands
 * @notice Command types for the Universal Arbitrage Router
 * @dev Each command represents a different type of swap operation
 */
library Commands {
    // Uniswap V2 swap exact input
    uint256 constant V2_SWAP_EXACT_IN = 0x00;

    // Uniswap V3 swap exact input
    uint256 constant V3_SWAP_EXACT_IN = 0x01;

    // Uniswap V4 swap exact input
    uint256 constant V4_SWAP_EXACT_IN = 0x02;
}
