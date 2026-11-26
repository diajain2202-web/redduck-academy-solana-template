use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{self, Mint, Token, TokenAccount, Transfer},
};

use crate::{
    state::{Claim, Config},
    MerkleAirdropError, CLAIM_SEED, CONFIG_SEED, VAULT_SEED,
};

const CLAIM_MESSAGE_PREFIX: &[u8] = b"redduck:merkle-airdrop:claim:v1";

#[derive(Accounts)]
pub struct ClaimWithSignature<'info> {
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
    /// CHECK: The address is constrained to Solana's instructions sysvar.
    #[account(address = anchor_lang::solana_program::sysvar::instructions::ID)]
    pub instructions: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn claim_with_signature(ctx: Context<ClaimWithSignature>, amount: u64) -> Result<()> {
    require!(amount > 0, MerkleAirdropError::InvalidAmount);
    require!(
        ctx.accounts.claim.claimant == Pubkey::default(),
        MerkleAirdropError::AlreadyClaimed
    );
    verify_signature_instruction(
        &ctx.accounts.instructions,
        ctx.accounts.config.signer,
        ctx.accounts.claimant.key(),
        amount,
        crate::ID,
    )?;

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

fn verify_signature_instruction(
    instructions_sysvar: &AccountInfo,
    trusted_signer: Pubkey,
    claimant: Pubkey,
    amount: u64,
    program_id: Pubkey,
) -> Result<()> {
    let instruction = anchor_lang::solana_program::sysvar::instructions::get_instruction_relative(
        -1,
        instructions_sysvar,
    )
    .map_err(|_| error!(MerkleAirdropError::InvalidSignature))?;
    require_keys_eq!(
        instruction.program_id,
        anchor_lang::solana_program::ed25519_program::ID,
        MerkleAirdropError::InvalidSignature
    );

    let data = instruction.data;
    require!(
        data.len() >= 16 && data[0] == 1 && data[1] == 0,
        MerkleAirdropError::InvalidSignature
    );

    let signature_offset = read_u16(&data, 2)?;
    let signature_instruction_index = read_u16(&data, 4)?;
    let public_key_offset = read_u16(&data, 6)?;
    let public_key_instruction_index = read_u16(&data, 8)?;
    let message_offset = read_u16(&data, 10)?;
    let message_size = read_u16(&data, 12)?;
    let message_instruction_index = read_u16(&data, 14)?;
    require!(
        signature_instruction_index == u16::MAX
            && public_key_instruction_index == u16::MAX
            && message_instruction_index == u16::MAX,
        MerkleAirdropError::InvalidSignature
    );

    let message = [
        CLAIM_MESSAGE_PREFIX,
        program_id.as_ref(),
        claimant.as_ref(),
        &amount.to_le_bytes(),
    ]
    .concat();
    let signature_range = usize::from(signature_offset)..usize::from(signature_offset) + 64;
    let public_key_range = usize::from(public_key_offset)..usize::from(public_key_offset) + 32;
    let signed_message_range =
        usize::from(message_offset)..usize::from(message_offset) + usize::from(message_size);
    require!(
        data.get(signature_range).is_some()
            && data.get(public_key_range) == Some(trusted_signer.as_ref())
            && data.get(signed_message_range) == Some(message.as_slice()),
        MerkleAirdropError::InvalidSignature
    );
    Ok(())
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or(MerkleAirdropError::InvalidSignature)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}
