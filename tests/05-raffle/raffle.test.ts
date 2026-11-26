import { BN } from "@coral-xyz/anchor";
import {
  AccountLayout,
  TOKEN_PROGRAM_ID,
  createAssociatedTokenAccountInstruction,
  createMintToInstruction,
  getAssociatedTokenAddressSync,
} from "@solana/spl-token";
import {
  BPF_LOADER_PROGRAM_ID,
  Keypair,
  PublicKey,
  SYSVAR_SLOT_HASHES_PUBKEY,
  SystemProgram,
  Transaction,
} from "@solana/web3.js";
import { assert } from "chai";

import {
  expectReverted,
  findPDA,
  getTime,
  numToHex,
  oneToken,
  sendIxs,
  timeTravel,
} from "../helpers";
import { fulfillRandomness, RaffleFixture, setupRaffle } from "./fixture";

describe("05-raffle", () => {
  let env: RaffleFixture;
  let drawTime: bigint;

  const rafflePda = () => findPDA(["raffle"], env.program)[0];
  const randomnessPda = () => findPDA(["randomness"], env.program)[0];
  const vaultPda = () => findPDA(["vault", rafflePda()], env.program)[0];
  const oracleQueue = new PublicKey(
    "Cuj97ggrhhidhbu39TijNVqE74xvKJ69gDervRUXAxGh",
  );
  const vrfProgram = new PublicKey(
    "Vrf1RNUjXmQGjmQrQLvJHs9SNkvDJEsRVFPkfSQUwGz",
  );
  const entryPda = (index: number) => {
    const seed = Buffer.alloc(8);
    seed.writeBigUInt64LE(BigInt(index));
    return findPDA(["entry", rafflePda(), seed], env.program)[0];
  };
  const ata = (owner: PublicKey) =>
    getAssociatedTokenAddressSync(env.mint, owner);

  const initialize = async () => {
    const ix = await env.program.methods
      .initialize(new BN(drawTime.toString()), env.oracle.publicKey)
      .accountsPartial({
        payer: env.payer.publicKey,
        raffle: rafflePda(),
        randomness: randomnessPda(),
        mint: env.mint,
        vault: vaultPda(),
      })
      .instruction();
    await sendIxs(env.context, [env.payer], ix);
  };

  const fund = async (owner: Keypair, amount: BN) => {
    await sendIxs(
      env.context,
      [env.payer],
      createAssociatedTokenAccountInstruction(
        env.payer.publicKey,
        ata(owner.publicKey),
        owner.publicKey,
        env.mint,
      ),
      createMintToInstruction(
        env.mint,
        ata(owner.publicKey),
        env.payer.publicKey,
        BigInt(amount.toString()),
      ),
    );
  };

  const deposit = async (owner: Keypair, amount: BN, index: number) => {
    const ix = await env.program.methods
      .deposit(amount)
      .accountsPartial({
        depositor: owner.publicKey,
        raffle: rafflePda(),
        entry: entryPda(index),
        depositorTokens: ata(owner.publicKey),
        mint: env.mint,
        vault: vaultPda(),
      })
      .instruction();
    await sendIxs(env.context, [owner], ix);
  };

  const claim = async (owner: Keypair, index: number) => {
    const ix = await env.program.methods
      .claim(new BN(index))
      .accountsPartial({
        winner: owner.publicKey,
        raffle: rafflePda(),
        entry: entryPda(index),
        randomness: randomnessPda(),
        vault: vaultPda(),
        winnerTokens: ata(owner.publicKey),
        mint: env.mint,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .instruction();
    await sendIxs(env.context, [owner], ix);
  };

  const submitRandomnessRequest = async () => {
    const ix = await env.program.methods
      .requestRandomness()
      .accountsPartial({
        payer: env.payer.publicKey,
        randomness: randomnessPda(),
        raffle: rafflePda(),
        oracleQueue,
        programIdentity: findPDA(["identity"], env.program)[0],
        vrfProgram,
        slotHashes: SYSVAR_SLOT_HASHES_PUBKEY,
        systemProgram: SystemProgram.programId,
      })
      .instruction();
    env.context.warpToSlot((await env.context.banksClient.getSlot()) + 1n);
    const transaction = new Transaction().add(ix);
    transaction.recentBlockhash = env.context.lastBlockhash;
    transaction.feePayer = env.payer.publicKey;
    transaction.sign(env.payer);
    return env.context.banksClient.tryProcessTransaction(transaction);
  };

  beforeEach(async () => {
    env = await setupRaffle();
    env.context.setAccount(vrfProgram, {
      lamports: 1,
      data: Buffer.alloc(0),
      owner: BPF_LOADER_PROGRAM_ID,
      executable: true,
      rentEpoch: 0,
    });
    drawTime = (await getTime(env.context)) + 10n;
    await initialize();
  });

  it("draws a weighted winner who takes the whole pot", async () => {
    const entrants = env.funded.slice(0, 3);
    const amounts = [2, 5, 3].map((n) => oneToken().muln(n));
    for (let i = 0; i < entrants.length; i++) {
      await fund(entrants[i], amounts[i]);
      await deposit(entrants[i], amounts[i], i);
    }

    await timeTravel(env.context, drawTime);
    // Bankrun does not load MagicBlock's VRF program, so the CPI fails there;
    // still submit the real request instruction before mocking its callback.
    const requestResult = await submitRandomnessRequest();
    assert.isNotNull(requestResult.result);
    assert.include(
      requestResult.meta?.logMessages.join("\n") ?? "",
      vrfProgram.toBase58(),
      "request must reach the configured VRF program",
    );
    const afterFailedRequest =
      await env.program.account.raffle.fetch(rafflePda());
    assert.isFalse(
      afterFailedRequest.drawRequested,
      "failed VRF CPI must roll back the pre-CPI request marker",
    );

    const value = Buffer.alloc(32);
    value.writeBigUInt64LE(3n * BigInt(oneToken().toString()));
    await fulfillRandomness(env, [...value]);
    await claim(entrants[1], 1);

    const winnerAccount = await env.context.banksClient.getAccount(
      ata(entrants[1].publicKey),
    );
    assert.equal(
      AccountLayout.decode(winnerAccount!.data).amount.toString(),
      oneToken().muln(10).toString(),
    );

    const raffleAccount = await env.program.account.raffle.fetch(rafflePda());
    assert.equal(
      raffleAccount.totalWeight.toString(),
      oneToken().muln(10).toString(),
    );
    assert.isTrue(raffleAccount.claimed);
  });

  it("rejects zero-value deposits", async () => {
    const entrant = env.funded[0];
    await fund(entrant, oneToken());
    await expectReverted(
      { revertedWith: { message: numToHex(6003) } },
      deposit(entrant, new BN(0), 0),
    );
  });

  it("rejects deposits after the deadline", async () => {
    const entrant = env.funded[0];
    await fund(entrant, oneToken());
    await timeTravel(env.context, drawTime);
    await expectReverted(
      { revertedWith: { message: numToHex(6002) } },
      deposit(entrant, oneToken(), 0),
    );
  });

  it("requires the deadline and entries before requesting randomness", async () => {
    const ix = await env.program.methods
      .requestRandomness()
      .accountsPartial({
        payer: env.payer.publicKey,
        randomness: randomnessPda(),
        raffle: rafflePda(),
        oracleQueue,
        programIdentity: findPDA(["identity"], env.program)[0],
        vrfProgram,
        slotHashes: SYSVAR_SLOT_HASHES_PUBKEY,
        systemProgram: SystemProgram.programId,
      })
      .instruction();
    await expectReverted(
      { revertedWith: { message: numToHex(6005) } },
      sendIxs(env.context, [env.payer], ix),
    );

    await timeTravel(env.context, drawTime);
    await expectReverted(
      { revertedWith: { message: numToHex(6006) } },
      sendIxs(env.context, [env.payer], ix),
    );
  });

  it("rejects a claim before randomness is fulfilled", async () => {
    const entrant = env.funded[0];
    await fund(entrant, oneToken());
    await deposit(entrant, oneToken(), 0);
    await expectReverted(
      { revertedWith: { message: numToHex(6008) } },
      claim(entrant, 0),
    );
  });

  it("does not allow a prize claim before the deadline", async () => {
    const entrant = env.funded[0];
    const amount = oneToken();
    await fund(entrant, amount);
    await deposit(entrant, amount, 0);
    await fulfillRandomness(env, Array(32).fill(0));
    await expectReverted(
      { revertedWith: { message: numToHex(6005) } },
      claim(entrant, 0),
    );
  });

  it("rejects a claim from an entry outside the winning weight interval", async () => {
    const entrants = env.funded.slice(0, 2);
    const amount = oneToken();
    for (let i = 0; i < entrants.length; i++) {
      await fund(entrants[i], amount);
      await deposit(entrants[i], amount, i);
    }
    await timeTravel(env.context, drawTime);
    const value = Array(32).fill(0);
    value[0] = 0;
    await fulfillRandomness(env, value);
    await expectReverted(
      { revertedWith: { message: numToHex(6010) } },
      claim(entrants[1], 1),
    );
  });

  it("allows only the trusted oracle to fulfill randomness", async () => {
    const attacker = Keypair.generate();
    const ix = await env.program.methods
      .consumeRandomness(Array(32).fill(1))
      .accountsPartial({
        oracle: attacker.publicKey,
        randomness: randomnessPda(),
      })
      .instruction();
    await expectReverted(
      { revertedWith: { message: numToHex(6000) } },
      sendIxs(env.context, [env.payer, attacker], ix),
    );
  });

  it("does not allow a second prize claim", async () => {
    const entrant = env.funded[0];
    const amount = oneToken();
    await fund(entrant, amount);
    await deposit(entrant, amount, 0);
    await timeTravel(env.context, drawTime);
    await fulfillRandomness(env, Array(32).fill(0));
    await claim(entrant, 0);
    await expectReverted(
      { revertedWith: { message: numToHex(6011) } },
      claim(entrant, 0),
    );
  });
});
