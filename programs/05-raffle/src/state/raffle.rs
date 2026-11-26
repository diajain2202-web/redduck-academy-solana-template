use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct Raffle {
    pub mint: Pubkey,
    pub total_weight: u64,
    pub entry_count: u64,
    pub draw_time: i64,
    pub draw_requested: bool,
    pub claimed: bool,
}

/// One weighted interval in the raffle's cumulative ticket space.
#[account]
#[derive(InitSpace)]
pub struct Entry {
    pub depositor: Pubkey,
    pub cumulative_start: u64,
    pub cumulative_end: u64,
}
