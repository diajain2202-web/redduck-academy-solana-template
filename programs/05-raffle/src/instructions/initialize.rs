use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::constants::{RAFFLE_SEED, RANDOMNESS_SEED, VAULT_SEED};
use crate::state::{Raffle, Randomness};

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(
        init,
        payer = payer,
        space = 8 + Raffle::INIT_SPACE,
        seeds = [RAFFLE_SEED],
        bump
    )]
    pub raffle: Account<'info, Raffle>,

    #[account(
        init,
        payer = payer,
        space = 8 + Randomness::INIT_SPACE,
        seeds = [RANDOMNESS_SEED],
        bump
    )]
    pub randomness: Account<'info, Randomness>,

    pub mint: Account<'info, Mint>,

    #[account(
        init,
        payer = payer,
        seeds = [VAULT_SEED, raffle.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = raffle
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

pub fn initialize(ctx: Context<Initialize>, draw_time: i64, oracle: Pubkey) -> Result<()> {
    require!(
        draw_time > Clock::get()?.unix_timestamp,
        crate::error::RaffleError::InvalidDrawTime
    );

    let raffle = &mut ctx.accounts.raffle;
    raffle.mint = ctx.accounts.mint.key();
    raffle.total_weight = 0;
    raffle.entry_count = 0;
    raffle.draw_time = draw_time;
    raffle.draw_requested = false;
    raffle.claimed = false;

    let randomness = &mut ctx.accounts.randomness;
    randomness.oracle = oracle;
    randomness.value = [0; 32];
    randomness.fulfilled = false;
    Ok(())
}
