use anchor_lang::prelude::*;
use anchor_spl::{
    token_2022::{self, Token2022},
    token_interface::{Mint, TokenAccount},
};

use crate::{
    state::{Config, StakePosition},
    StakingError, CONFIG_SEED, LOCK_DURATION_SECONDS, STAKE_SEED,
};

#[derive(Accounts)]
#[instruction(index: u64)]
pub struct Claim<'info> {
    #[account(seeds = [CONFIG_SEED], bump)]
    pub config: Account<'info, Config>,
    #[account(
        mut,
        seeds = [STAKE_SEED, user.key().as_ref(), &index.to_le_bytes()],
        bump,
        has_one = user
    )]
    pub stake_position: Account<'info, StakePosition>,
    #[account(mut)]
    #[account(address = config.vrddk_mint, owner = token2022_program.key())]
    pub vrddk_mint: InterfaceAccount<'info, Mint>,
    #[account(
        mut,
        constraint = user_vrddk_ata.mint == vrddk_mint.key(),
        constraint = user_vrddk_ata.owner == user.key()
    )]
    pub user_vrddk_ata: InterfaceAccount<'info, TokenAccount>,
    pub user: Signer<'info>,
    pub token2022_program: Program<'info, Token2022>,
}

pub fn claim(ctx: Context<Claim>, _index: u64) -> Result<()> {
    require!(
        ctx.accounts.vrddk_mint.key() == ctx.accounts.config.vrddk_mint,
        StakingError::InvalidVrddkMint
    );
    require!(
        !ctx.accounts.stake_position.claimed,
        StakingError::StakeAlreadyClaimed
    );

    let unlock_at = ctx
        .accounts
        .stake_position
        .staked_at
        .checked_add(LOCK_DURATION_SECONDS)
        .ok_or(StakingError::ArithmeticOverflow)?;
    let clock = Clock::get()?;
    require!(
        clock.unix_timestamp >= unlock_at,
        StakingError::StakeNotMature
    );

    let signer_seeds: &[&[u8]] = &[CONFIG_SEED, &[ctx.bumps.config]];
    token_2022::mint_to(
        CpiContext::new_with_signer(
            ctx.accounts.token2022_program.to_account_info(),
            token_2022::MintTo {
                mint: ctx.accounts.vrddk_mint.to_account_info(),
                to: ctx.accounts.user_vrddk_ata.to_account_info(),
                authority: ctx.accounts.config.to_account_info(),
            },
            &[signer_seeds],
        ),
        ctx.accounts.stake_position.amount,
    )?;

    ctx.accounts.stake_position.claimed = true;
    Ok(())
}
