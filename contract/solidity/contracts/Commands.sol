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

    // Uniswap V2 swap exact output
    uint256 constant V2_SWAP_EXACT_OUT = 0x03;

    // Uniswap V3 swap exact output
    uint256 constant V3_SWAP_EXACT_OUT = 0x04;

    // Uniswap V4 swap exact output
    uint256 constant V4_SWAP_EXACT_OUT = 0x05;
}
