use anchor_lang::prelude::*;

#[error_code]
pub enum RaffleError {
    #[msg("the random value did not come from the trusted oracle")]
    UntrustedOracle,
    #[msg("the draw deadline must be in the future")]
    InvalidDrawTime,
    #[msg("the raffle is closed")]
    RaffleClosed,
    #[msg("deposit amount must be greater than zero")]
    ZeroDeposit,
    #[msg("raffle arithmetic overflowed")]
    ArithmeticOverflow,
    #[msg("the draw deadline has not passed")]
    DrawNotReady,
    #[msg("the raffle has no entries")]
    NoEntries,
    #[msg("randomness has already been requested")]
    RandomnessAlreadyRequested,
    #[msg("randomness has not been fulfilled")]
    RandomnessNotFulfilled,
    #[msg("randomness has already been fulfilled")]
    RandomnessAlreadyFulfilled,
    #[msg("the supplied entry did not win")]
    NotWinner,
    #[msg("the raffle prize has already been claimed")]
    PrizeAlreadyClaimed,
}
