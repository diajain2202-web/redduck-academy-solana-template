use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::{
    state::{Config, StakePosition, UserState},
    StakingError, CONFIG_SEED, STAKE_SEED, USER_SEED, VAULT_SEED,
};

#[derive(Accounts)]
#[instruction(amount: u64)]
pub struct Stake<'info> {
    #[account(seeds = [CONFIG_SEED], bump)]
    pub config: Account<'info, Config>,
    #[account(
        mut,
        seeds = [VAULT_SEED],
        bump,
        token::mint = rddk_mint,
        token::authority = config
    )]
    pub vault: Account<'info, TokenAccount>,
    #[account(address = config.rddk_mint)]
    pub rddk_mint: Account<'info, Mint>,
    #[account(
        init_if_needed,
        payer = user,
        space = 8 + UserState::INIT_SPACE,
        seeds = [USER_SEED, user.key().as_ref()],
        bump
    )]
    pub user_state: Account<'info, UserState>,
    #[account(
        init,
        payer = user,
        space = 8 + StakePosition::INIT_SPACE,
        seeds = [
            STAKE_SEED,
            user.key().as_ref(),
            &user_state.stake_count.to_le_bytes()
        ],
        bump
    )]
    pub stake_position: Account<'info, StakePosition>,
    #[account(
        mut,
        token::mint = rddk_mint,
        token::authority = user
    )]
    pub user_rddk_ata: Account<'info, TokenAccount>,
    #[account(mut)]
    pub user: Signer<'info>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn stake(ctx: Context<Stake>, amount: u64) -> Result<()> {
    require!(amount > 0, StakingError::ZeroStake);

    let new_stake_count = ctx
        .accounts
        .user_state
        .stake_count
        .checked_add(1)
        .ok_or(StakingError::ArithmeticOverflow)?;
    let clock = Clock::get()?;

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.user_rddk_ata.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
    )?;

    ctx.accounts.user_state.user = ctx.accounts.user.key();
    ctx.accounts.user_state.stake_count = new_stake_count;
    ctx.accounts.stake_position.set_inner(StakePosition {
        user: ctx.accounts.user.key(),
        amount,
        staked_at: clock.unix_timestamp,
        claimed: false,
    });

    Ok(())
}
