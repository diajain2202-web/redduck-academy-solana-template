import {
  Keypair,
  PublicKey,
  SYSVAR_INSTRUCTIONS_PUBKEY,
} from "@solana/web3.js";
import {
  AccountLayout,
  TOKEN_PROGRAM_ID,
  getAssociatedTokenAddressSync,
} from "@solana/spl-token";
import { assert } from "chai";

import { expectReverted, findPDA, numToHex, sendIxs } from "../helpers";
import { setupAirdrop, MerkleFixture } from "./fixture";
import { buildClaimSignatureIx } from "./signatures";

describe("04-merkle-airdrop", () => {
  let env: MerkleFixture;

  const claimPda = (claimant: PublicKey) =>
    findPDA(["claim", claimant], env.program)[0];

  const claimantAta = (claimant: PublicKey) =>
    getAssociatedTokenAddressSync(env.mint, claimant);

  const merkleClaimIx = async (
    claimantIndex: number,
    proofIndex = claimantIndex,
  ) => {
    const claimant = env.claimants[claimantIndex];
    const amount = env.entries[claimantIndex].amount;
    return env.program.methods
      .claim(
        amount,
        env.tree.getProof(proofIndex).map((node) => [...node]),
      )
      .accountsPartial({
        claim: claimPda(claimant.publicKey),
        claimantAta: claimantAta(claimant.publicKey),
        claimant: claimant.publicKey,
        mint: env.mint,
        vault: env.vault,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .instruction();
  };

  const signatureClaimIx = async (
    claimantIndex: number,
    signedForIndex = claimantIndex,
    programId = env.program.programId,
    signer = env.signer,
  ) => {
    const claimant = env.claimants[claimantIndex];
    const amount = env.entries[claimantIndex].amount;
    const ed25519Ix = buildClaimSignatureIx(
      signer,
      env.claimants[signedForIndex].publicKey,
      amount,
      programId,
    );
    const claimIx = await env.program.methods
      .claimWithSignature(amount)
      .accountsPartial({
        claim: claimPda(claimant.publicKey),
        claimantAta: claimantAta(claimant.publicKey),
        claimant: claimant.publicKey,
        mint: env.mint,
        vault: env.vault,
        instructions: SYSVAR_INSTRUCTIONS_PUBKEY,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .instruction();
    return [ed25519Ix, claimIx] as const;
  };

  before(async () => {
    env = await setupAirdrop();
  });

  it("does not allow the same airdrop config to be initialized twice", async () => {
    const initializeIx = await env.program.methods
      .initialize([...env.tree.root], env.signer.publicKey)
      .accountsPartial({
        mint: env.mint,
        payer: env.payer.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .instruction();

    let reinitializationRejected = false;
    try {
      await sendIxs(env.context, [env.payer], initializeIx);
    } catch {
      reinitializationRejected = true;
    }
    assert.isTrue(
      reinitializationRejected,
      "existing config must prevent reinitialization",
    );
  });

  it("claims an allocation with a valid Merkle proof", async () => {
    const claimant = env.claimants[0];
    await sendIxs(env.context, [claimant], await merkleClaimIx(0));

    const account = await env.context.banksClient.getAccount(
      claimantAta(claimant.publicKey),
    );
    assert.equal(
      AccountLayout.decode(account!.data).amount.toString(),
      env.entries[0].amount.toString(),
    );
  });

  it("rejects an invalid Merkle proof without consuming the claim marker", async () => {
    const claimant = env.claimants[1];
    await expectReverted(
      { revertedWith: { message: numToHex(6000) } },
      sendIxs(env.context, [claimant], await merkleClaimIx(1, 2)),
    );

    await sendIxs(env.context, [claimant], await merkleClaimIx(1));
    const account = await env.context.banksClient.getAccount(
      claimantAta(claimant.publicKey),
    );
    assert.equal(
      AccountLayout.decode(account!.data).amount.toString(),
      env.entries[1].amount.toString(),
    );
  });

  it("claims with the trusted signer's signature", async () => {
    const claimant = env.claimants[2];
    const [ed25519Ix, claimIx] = await signatureClaimIx(2);
    await sendIxs(env.context, [claimant], ed25519Ix, claimIx);

    const account = await env.context.banksClient.getAccount(
      claimantAta(claimant.publicKey),
    );
    assert.equal(
      AccountLayout.decode(account!.data).amount.toString(),
      env.entries[2].amount.toString(),
    );
  });

  it("rejects a signature authorizing a different claimant", async () => {
    const claimant = env.claimants[3];
    const [ed25519Ix, claimIx] = await signatureClaimIx(3, 0);
    await expectReverted(
      { revertedWith: { message: numToHex(6002) } },
      sendIxs(env.context, [claimant], ed25519Ix, claimIx),
    );

    assert.isNull(
      await env.context.banksClient.getAccount(claimPda(claimant.publicKey)),
      "rejected replay must not create the claim marker",
    );
  });

  it("rejects signatures from an untrusted signer", async () => {
    const claimant = env.claimants[3];
    const [ed25519Ix, claimIx] = await signatureClaimIx(
      3,
      3,
      env.program.programId,
      Keypair.generate(),
    );
    await expectReverted(
      { revertedWith: { message: numToHex(6002) } },
      sendIxs(env.context, [claimant], ed25519Ix, claimIx),
    );
  });

  it("rejects signatures created for another program deployment", async () => {
    const claimant = env.claimants[3];
    const otherProgramId = PublicKey.findProgramAddressSync(
      [Buffer.from("other")],
      env.program.programId,
    )[0];
    const [ed25519Ix, claimIx] = await signatureClaimIx(3, 3, otherProgramId);
    await expectReverted(
      { revertedWith: { message: numToHex(6002) } },
      sendIxs(env.context, [claimant], ed25519Ix, claimIx),
    );
  });

  it("allows the intended claimant to claim after a replay attempt is rejected", async () => {
    const claimant = env.claimants[3];
    const [ed25519Ix, claimIx] = await signatureClaimIx(3, 3);
    await sendIxs(env.context, [claimant], ed25519Ix, claimIx);

    const account = await env.context.banksClient.getAccount(
      claimantAta(claimant.publicKey),
    );
    assert.equal(
      AccountLayout.decode(account!.data).amount.toString(),
      env.entries[3].amount.toString(),
    );
  });

  it("prevents a second claim through the other path", async () => {
    const claimant = env.claimants[0];
    const [ed25519Ix, claimIx] = await signatureClaimIx(0);
    let duplicateRejected = false;
    try {
      await sendIxs(env.context, [claimant], ed25519Ix, claimIx);
    } catch {
      duplicateRejected = true;
    }
    assert.isTrue(
      duplicateRejected,
      "existing claim marker must prevent a second payout",
    );
  });
});
