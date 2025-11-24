// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./IERC20.sol";

/**
 * @title IWETH
 * @notice Interface for Wrapped IP token (similar to WETH)
 */
interface IWETH is IERC20 {
    /**
     * @notice Deposit native IP and receive wrapped IP tokens
     */
    function deposit() external payable;

    /**
     * @notice Withdraw wrapped IP tokens and receive native IP
     * @param amount The amount to withdraw
     */
    function withdraw(uint256 amount) external;
}
