use anchor_lang::prelude::*;

#[error_code]
pub enum MerkleAirdropError {
    #[msg("Merkle proof is invalid")]
    InvalidProof,
    #[msg("This claimant has already claimed")]
    AlreadyClaimed,
    #[msg("The trusted signer did not authorize this claim")]
    InvalidSignature,
    #[msg("Claim amount must be greater than zero")]
    InvalidAmount,
}
