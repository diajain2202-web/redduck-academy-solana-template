use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub merkle_root: [u8; 32],
    pub signer: Pubkey,
    pub mint: Pubkey,
}
