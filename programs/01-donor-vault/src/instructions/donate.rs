use anchor_lang::prelude::*;

use crate::{
    constants::MAX_MESSAGE_LEN,
    state::{Donation, DonorRecord, Vault},
    DonorVaultError, DONATION_SEED, DONOR_SEED, VAULT_SEED,
};

#[derive(Accounts)]
#[instruction(amount: u64, message: String)]
pub struct Donate<'info> {
    #[account(
        mut,
        seeds = [VAULT_SEED],
        bump
    )]
    pub vault: Account<'info, Vault>,
    #[account(
        init_if_needed,
        payer = donor,
        space = 8 + DonorRecord::INIT_SPACE,
        seeds = [DONOR_SEED, donor.key().as_ref()],
        bump
    )]
    pub donor_record: Account<'info, DonorRecord>,
    #[account(
        init,
        payer = donor,
        space = 8 + Donation::INIT_SPACE,
        seeds = [
            DONATION_SEED,
            donor.key().as_ref(),
            &donor_record.donation_count.to_le_bytes()
        ],
        bump
    )]
    pub donation: Account<'info, Donation>,
    #[account(mut)]
    pub donor: Signer<'info>,
    pub system_program: Program<'info, System>,
}

pub fn donate(ctx: Context<Donate>, amount: u64, message: String) -> Result<()> {
    require!(amount > 0, DonorVaultError::ZeroDonation);
    require!(
        message.len() <= MAX_MESSAGE_LEN,
        DonorVaultError::MessageTooLong
    );

    let new_total = ctx
        .accounts
        .donor_record
        .total
        .checked_add(amount)
        .ok_or(DonorVaultError::ArithmeticOverflow)?;
    let new_donation_count = ctx
        .accounts
        .donor_record
        .donation_count
        .checked_add(1)
        .ok_or(DonorVaultError::ArithmeticOverflow)?;
    let is_first_donation = ctx.accounts.donor_record.donation_count == 0;
    let new_unique_donor_count = if is_first_donation {
        Some(
            ctx.accounts
                .vault
                .unique_donor_count
                .checked_add(1)
                .ok_or(DonorVaultError::ArithmeticOverflow)?,
        )
    } else {
        None
    };

    let transfer_accounts = anchor_lang::system_program::Transfer {
        from: ctx.accounts.donor.to_account_info(),
        to: ctx.accounts.vault.to_account_info(),
    };
    anchor_lang::system_program::transfer(
        CpiContext::new(
            ctx.accounts.system_program.to_account_info(),
            transfer_accounts,
        ),
        amount,
    )?;

    let clock = Clock::get()?;
    ctx.accounts.donation.set_inner(Donation {
        donor: ctx.accounts.donor.key(),
        amount,
        message,
        timestamp: clock.unix_timestamp,
    });
    ctx.accounts.donor_record.donor = ctx.accounts.donor.key();
    ctx.accounts.donor_record.total = new_total;
    ctx.accounts.donor_record.donation_count = new_donation_count;
    if let Some(unique_donor_count) = new_unique_donor_count {
        ctx.accounts.vault.unique_donor_count = unique_donor_count;
    }

    Ok(())
}
