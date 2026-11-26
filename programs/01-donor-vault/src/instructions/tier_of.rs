use anchor_lang::prelude::*;

use crate::{
    state::{DonorRecord, Tier},
    DONOR_SEED,
};

#[derive(Accounts)]
pub struct TierOf<'info> {
    /// CHECK: This account is used only as the seed for the donor record PDA.
    pub donor: UncheckedAccount<'info>,
    #[account(
        seeds = [DONOR_SEED, donor.key().as_ref()],
        bump
    )]
    pub donor_record: Account<'info, DonorRecord>,
}

pub fn tier_of(ctx: Context<TierOf>) -> Result<Tier> {
    Ok(Tier::from_total(ctx.accounts.donor_record.total))
}
