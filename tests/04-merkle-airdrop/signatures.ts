import { BN } from "@coral-xyz/anchor";
import {
  Ed25519Program,
  Keypair,
  PublicKey,
  TransactionInstruction,
} from "@solana/web3.js";

const CLAIM_MESSAGE_PREFIX = Buffer.from("redduck:merkle-airdrop:claim:v1");

export const claimMessage = (
  claimant: PublicKey,
  amount: BN,
  programId: PublicKey,
) =>
  Buffer.concat([
    CLAIM_MESSAGE_PREFIX,
    programId.toBuffer(),
    claimant.toBuffer(),
    amount.toArrayLike(Buffer, "le", 8),
  ]);

export const buildClaimSignatureIx = (
  signer: Keypair,
  claimant: PublicKey,
  amount: BN,
  programId: PublicKey,
): TransactionInstruction =>
  Ed25519Program.createInstructionWithPrivateKey({
    privateKey: signer.secretKey,
    message: claimMessage(claimant, amount, programId),
  });
