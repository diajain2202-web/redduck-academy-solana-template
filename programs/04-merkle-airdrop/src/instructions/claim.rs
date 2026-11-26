use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{self, Mint, Token, TokenAccount, Transfer},
};

use crate::{
    state::{Claim, Config},
    MerkleAirdropError, CLAIM_SEED, CONFIG_SEED, VAULT_SEED,
};

#[derive(Accounts)]
pub struct ClaimMerkle<'info> {
    #[account(seeds = [CONFIG_SEED], bump)]
    pub config: Account<'info, Config>,
    #[account(
        init_if_needed,
        payer = claimant,
        space = 8 + Claim::INIT_SPACE,
        seeds = [CLAIM_SEED, claimant.key().as_ref()],
        bump
    )]
    pub claim: Account<'info, Claim>,
    #[account(
        init_if_needed,
        payer = claimant,
        associated_token::token_program = token_program,
        associated_token::mint = mint,
        associated_token::authority = claimant
    )]
    pub claimant_ata: Account<'info, TokenAccount>,
    #[account(mut)]
    pub claimant: Signer<'info>,
    #[account(address = config.mint)]
    pub mint: Account<'info, Mint>,
    #[account(
        mut,
        seeds = [VAULT_SEED],
        bump,
        token::mint = mint,
        token::authority = config
    )]
    pub vault: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn claim(ctx: Context<ClaimMerkle>, amount: u64, proof: Vec<[u8; 32]>) -> Result<()> {
    require!(amount > 0, MerkleAirdropError::InvalidAmount);
    require!(
        ctx.accounts.claim.claimant == Pubkey::default(),
        MerkleAirdropError::AlreadyClaimed
    );

    let mut node = anchor_lang::solana_program::hash::hashv(&[
        b"merkle-airdrop-leaf-v1",
        ctx.accounts.claimant.key().as_ref(),
        &amount.to_le_bytes(),
    ])
    .to_bytes();

    for sibling in proof {
        node = if node <= sibling {
            anchor_lang::solana_program::hash::hashv(&[b"merkle-airdrop-node-v1", &node, &sibling])
                .to_bytes()
        } else {
            anchor_lang::solana_program::hash::hashv(&[b"merkle-airdrop-node-v1", &sibling, &node])
                .to_bytes()
        };
    }

    require!(
        node == ctx.accounts.config.merkle_root,
        MerkleAirdropError::InvalidProof
    );

    let signer_seeds: &[&[u8]] = &[CONFIG_SEED, &[ctx.bumps.config]];
    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.vault.to_account_info(),
                to: ctx.accounts.claimant_ata.to_account_info(),
                authority: ctx.accounts.config.to_account_info(),
            },
            &[signer_seeds],
        ),
        amount,
    )?;

    ctx.accounts.claim.claimant = ctx.accounts.claimant.key();
    ctx.accounts.claim.amount = amount;
    Ok(())
}
