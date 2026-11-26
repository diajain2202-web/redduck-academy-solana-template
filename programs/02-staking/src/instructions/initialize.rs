use anchor_lang::prelude::*;
use anchor_lang::solana_program::program_option::COption;
use anchor_spl::token_2022::spl_token_2022::extension::BaseStateWithExtensions;
use anchor_spl::{
    token::{Mint, Token, TokenAccount},
    token_2022::{self, spl_token_2022},
    token_interface::Mint as TokenInterfaceMint,
};

use crate::{state::Config, StakingError, CONFIG_SEED, VAULT_SEED};

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(
        init,
        payer = payer,
        space = 8 + Config::INIT_SPACE,
        seeds = [CONFIG_SEED],
        bump
    )]
    pub config: Account<'info, Config>,
    #[account(
        init,
        payer = payer,
        seeds = [VAULT_SEED],
        bump,
        token::mint = rddk_mint,
        token::authority = config
    )]
    pub vault: Account<'info, TokenAccount>,
    pub rddk_mint: Account<'info, Mint>,
    pub vrddk_mint: InterfaceAccount<'info, TokenInterfaceMint>,
    #[account(mut)]
    pub payer: Signer<'info>,
    pub token_program: Program<'info, Token>,
    pub token2022_program: Program<'info, token_2022::Token2022>,
    pub system_program: Program<'info, System>,
}

pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
    let vrddk_mint = &ctx.accounts.vrddk_mint;
    require!(
        vrddk_mint.to_account_info().owner == &ctx.accounts.token2022_program.key(),
        StakingError::InvalidVrddkMint
    );
    let mint_info = vrddk_mint.to_account_info();
    let mint_data = mint_info.try_borrow_data()?;
    let mint_state =
        spl_token_2022::extension::StateWithExtensions::<spl_token_2022::state::Mint>::unpack(
            &mint_data,
        )
        .map_err(|_| error!(StakingError::InvalidVrddkMint))?;
    let has_non_transferable_extension = mint_state
        .get_extension::<spl_token_2022::extension::non_transferable::NonTransferable>()
        .is_ok();

    require!(
        has_non_transferable_extension
            && vrddk_mint.mint_authority == COption::Some(ctx.accounts.config.key())
            && vrddk_mint.decimals == ctx.accounts.rddk_mint.decimals,
        StakingError::InvalidVrddkMint
    );

    ctx.accounts.config.rddk_mint = ctx.accounts.rddk_mint.key();
    ctx.accounts.config.vrddk_mint = vrddk_mint.key();

    Ok(())
}
