use anchor_lang::prelude::*;
use anchor_spl::{
    token::{self, Mint, Token, TokenAccount, Transfer},
    token_2022::{self, Token2022},
    token_interface::{Mint as TokenInterfaceMint, TokenAccount as TokenInterfaceAccount},
};

use crate::{state::Config, StakingError, CONFIG_SEED, VAULT_SEED};

#[derive(Accounts)]
pub struct Unstake<'info> {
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
    #[account(address = config.vrddk_mint)]
    #[account(owner = token2022_program.key())]
    pub vrddk_mint: InterfaceAccount<'info, TokenInterfaceMint>,
    #[account(
        mut,
        token::mint = rddk_mint,
        token::authority = user
    )]
    pub user_rddk_ata: Account<'info, TokenAccount>,
    #[account(
        mut,
        constraint = user_vrddk_ata.mint == vrddk_mint.key(),
        constraint = user_vrddk_ata.owner == user.key()
    )]
    pub user_vrddk_ata: InterfaceAccount<'info, TokenInterfaceAccount>,
    pub user: Signer<'info>,
    pub token_program: Program<'info, Token>,
    pub token2022_program: Program<'info, Token2022>,
}

pub fn unstake(ctx: Context<Unstake>, amount: u64) -> Result<()> {
    require!(amount > 0, StakingError::ZeroUnstake);

    token_2022::burn(
        CpiContext::new(
            ctx.accounts.token2022_program.to_account_info(),
            token_2022::Burn {
                mint: ctx.accounts.vrddk_mint.to_account_info(),
                from: ctx.accounts.user_vrddk_ata.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
    )?;

    let signer_seeds: &[&[u8]] = &[CONFIG_SEED, &[ctx.bumps.config]];
    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.vault.to_account_info(),
                to: ctx.accounts.user_rddk_ata.to_account_info(),
                authority: ctx.accounts.config.to_account_info(),
            },
            &[signer_seeds],
        ),
        amount,
    )?;

    Ok(())
}
