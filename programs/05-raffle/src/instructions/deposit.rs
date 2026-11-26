use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, TransferChecked};

use crate::constants::{ENTRY_SEED, RAFFLE_SEED, VAULT_SEED};
use crate::error::RaffleError;
use crate::state::{Entry, Raffle};

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub depositor: Signer<'info>,

    #[account(
        mut,
        seeds = [RAFFLE_SEED],
        bump,
        has_one = mint
    )]
    pub raffle: Account<'info, Raffle>,

    #[account(
        init,
        payer = depositor,
        space = 8 + Entry::INIT_SPACE,
        seeds = [ENTRY_SEED, raffle.key().as_ref(), &raffle.entry_count.to_le_bytes()],
        bump
    )]
    pub entry: Account<'info, Entry>,

    #[account(mut, token::mint = mint, token::authority = depositor)]
    pub depositor_tokens: Account<'info, TokenAccount>,

    pub mint: Account<'info, Mint>,

    #[account(
        mut,
        seeds = [VAULT_SEED, raffle.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = raffle
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
    require!(amount > 0, RaffleError::ZeroDeposit);
    require!(
        Clock::get()?.unix_timestamp < ctx.accounts.raffle.draw_time,
        RaffleError::RaffleClosed
    );
    require!(
        !ctx.accounts.raffle.draw_requested,
        RaffleError::RaffleClosed
    );

    let raffle = &mut ctx.accounts.raffle;
    let cumulative_end = raffle
        .total_weight
        .checked_add(amount)
        .ok_or(RaffleError::ArithmeticOverflow)?;
    let entry = &mut ctx.accounts.entry;
    entry.depositor = ctx.accounts.depositor.key();
    entry.cumulative_start = raffle.total_weight;
    entry.cumulative_end = cumulative_end;

    raffle.total_weight = cumulative_end;
    raffle.entry_count = raffle
        .entry_count
        .checked_add(1)
        .ok_or(RaffleError::ArithmeticOverflow)?;

    token::transfer_checked(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.depositor_tokens.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
                authority: ctx.accounts.depositor.to_account_info(),
            },
        ),
        amount,
        ctx.accounts.mint.decimals,
    )?;
    Ok(())
}
