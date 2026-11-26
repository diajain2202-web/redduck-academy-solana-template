use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::{self, Mint, Token, TokenAccount, TransferChecked};

use crate::constants::{ENTRY_SEED, RAFFLE_SEED, RANDOMNESS_SEED, VAULT_SEED};
use crate::error::RaffleError;
use crate::state::{Entry, Raffle, Randomness};

#[derive(Accounts)]
#[instruction(entry_index: u64)]
pub struct ClaimPrize<'info> {
    #[account(mut)]
    pub winner: Signer<'info>,

    #[account(
        mut,
        seeds = [RAFFLE_SEED],
        bump,
        has_one = mint
    )]
    pub raffle: Account<'info, Raffle>,

    #[account(
        seeds = [ENTRY_SEED, raffle.key().as_ref(), &entry_index.to_le_bytes()],
        bump,
        constraint = entry.depositor == winner.key() @ RaffleError::NotWinner
    )]
    pub entry: Account<'info, Entry>,

    #[account(
        seeds = [RANDOMNESS_SEED],
        bump,
        constraint = randomness.fulfilled @ RaffleError::RandomnessNotFulfilled
    )]
    pub randomness: Account<'info, Randomness>,

    #[account(
        mut,
        seeds = [VAULT_SEED, raffle.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = raffle
    )]
    pub vault: Account<'info, TokenAccount>,

    #[account(
        init_if_needed,
        payer = winner,
        associated_token::mint = mint,
        associated_token::authority = winner,
        associated_token::token_program = token_program
    )]
    pub winner_tokens: Account<'info, TokenAccount>,

    pub mint: Account<'info, Mint>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn claim(ctx: Context<ClaimPrize>, _entry_index: u64) -> Result<()> {
    require!(
        Clock::get()?.unix_timestamp >= ctx.accounts.raffle.draw_time,
        RaffleError::DrawNotReady
    );
    require!(
        !ctx.accounts.raffle.claimed,
        RaffleError::PrizeAlreadyClaimed
    );

    let total_weight = ctx.accounts.raffle.total_weight;
    require!(total_weight > 0, RaffleError::NoEntries);
    let mut random_bytes = [0u8; 8];
    random_bytes.copy_from_slice(&ctx.accounts.randomness.value[..8]);
    // Each entry owns a half-open interval in this cumulative ticket space.
    let winning_ticket = u64::from_le_bytes(random_bytes) % total_weight;
    require!(
        winning_ticket >= ctx.accounts.entry.cumulative_start
            && winning_ticket < ctx.accounts.entry.cumulative_end,
        RaffleError::NotWinner
    );

    ctx.accounts.raffle.claimed = true;
    let raffle_bump = ctx.bumps.raffle;
    let raffle_seeds: &[&[u8]] = &[RAFFLE_SEED, &[raffle_bump]];
    let signer_seeds = &[raffle_seeds];
    token::transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.vault.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.winner_tokens.to_account_info(),
                authority: ctx.accounts.raffle.to_account_info(),
            },
            signer_seeds,
        ),
        ctx.accounts.vault.amount,
        ctx.accounts.mint.decimals,
    )?;
    Ok(())
}
