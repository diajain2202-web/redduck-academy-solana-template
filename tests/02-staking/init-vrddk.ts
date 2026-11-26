import {
  ExtensionType,
  TOKEN_2022_PROGRAM_ID,
  createInitializeMint2Instruction,
  createInitializeNonTransferableMintInstruction,
  getMintLen,
} from "@solana/spl-token";
import {
  Keypair,
  PublicKey,
  SystemProgram,
  Transaction,
} from "@solana/web3.js";
import { ProgramTestContext } from "solana-bankrun";

import { processTransaction } from "../helpers/bankrun";

/**
 * Create the vRDDK Token-2022 mint with its required non-transferable
 * extension and program-controlled mint authority.
 */
export const createVrddkMint = async (
  context: ProgramTestContext,
  payer: Keypair,
  mintAuthority: PublicKey,
  decimals: number,
): Promise<PublicKey> => {
  const mint = Keypair.generate();
  const rent = await context.banksClient.getRent();
  const space = getMintLen([ExtensionType.NonTransferable]);
  const lamports = Number(rent.minimumBalance(BigInt(space)));

  await processTransaction(
    context,
    new Transaction().add(
      SystemProgram.createAccount({
        fromPubkey: payer.publicKey,
        newAccountPubkey: mint.publicKey,
        space,
        lamports,
        programId: TOKEN_2022_PROGRAM_ID,
      }),
      createInitializeNonTransferableMintInstruction(
        mint.publicKey,
        TOKEN_2022_PROGRAM_ID,
      ),
      createInitializeMint2Instruction(
        mint.publicKey,
        decimals,
        mintAuthority,
        null,
        TOKEN_2022_PROGRAM_ID,
      ),
    ),
    [payer, mint],
  );

  return mint.publicKey;
};
