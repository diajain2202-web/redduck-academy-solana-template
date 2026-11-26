use anchor_lang::prelude::*;

#[error_code]
pub enum StakingError {
    #[msg("Stake amount must be greater than zero")]
    ZeroStake,
    #[msg("Unstake amount must be greater than zero")]
    ZeroUnstake,
    #[msg("The vRDDK mint must be non-transferable and controlled by this program")]
    InvalidVrddkMint,
    #[msg("This stake has not completed its lock period")]
    StakeNotMature,
    #[msg("This stake has already been claimed")]
    StakeAlreadyClaimed,
    #[msg("A staking counter or timestamp overflowed")]
    ArithmeticOverflow,
}
