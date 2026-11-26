import { Keypair, PublicKey } from "@solana/web3.js";
import {
  AccountLayout,
  TOKEN_2022_PROGRAM_ID,
  TOKEN_PROGRAM_ID,
  createAssociatedTokenAccountInstruction,
  createTransferInstruction,
  getAssociatedTokenAddressSync,
} from "@solana/spl-token";
import { assert } from "chai";

import {
  expectReverted,
  findPDA,
  numToHex,
  oneToken,
  sendIxs,
  timeTravel,
  toBN,
} from "../helpers";
import { setupStaking, StakingFixture } from "./fixture";

describe("02-staking", () => {
  let env: StakingFixture;
  let userVrddkAta: PublicKey;
  let firstStakedAt: bigint;
  let secondStakedAt: bigint;

  const userState = (user: PublicKey) =>
    findPDA(["user", user], env.program)[0];

  const stakePosition = (user: PublicKey, index: number) =>
    findPDA(
      ["stake", user, toBN(index).toArrayLike(Buffer, "le", 8)],
      env.program,
    )[0];

  before(async () => {
    env = await setupStaking();
    userVrddkAta = getAssociatedTokenAddressSync(
      env.vrddkMint,
      env.payer.publicKey,
      false,
      TOKEN_2022_PROGRAM_ID,
    );
    await sendIxs(
      env.context,
      [env.payer],
      createAssociatedTokenAccountInstruction(
        env.payer.publicKey,
        userVrddkAta,
        env.payer.publicKey,
        env.vrddkMint,
        TOKEN_2022_PROGRAM_ID,
      ),
    );
  });

  it("creates a separate indexed position for each stake", async () => {
    const { context, program, payer, rddkMint, userRddkAta, vault } = env;

    const firstIx = await program.methods
      .stake(oneToken())
      .accountsPartial({
        stakePosition: stakePosition(payer.publicKey, 0),
        userRddkAta,
        rddkMint,
        user: payer.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .instruction();
    await sendIxs(context, [payer], firstIx);

    const first = await program.account.stakePosition.fetch(
      stakePosition(payer.publicKey, 0),
    );
    firstStakedAt = BigInt(first.stakedAt.toString());
    assert.equal(first.amount.toString(), oneToken().toString());
    assert.isAbove(first.stakedAt.toNumber(), 0);
    assert.isFalse(first.claimed);

    const nextStakeTime = firstStakedAt + 1n;
    await timeTravel(context, nextStakeTime);
    const secondIx = await program.methods
      .stake(oneToken().muln(2))
      .accountsPartial({
        stakePosition: stakePosition(payer.publicKey, 1),
        userRddkAta,
        rddkMint,
        user: payer.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .instruction();
    await sendIxs(context, [payer], secondIx);

    const second = await program.account.stakePosition.fetch(
      stakePosition(payer.publicKey, 1),
    );
    secondStakedAt = BigInt(second.stakedAt.toString());
    assert.equal(second.amount.toString(), oneToken().muln(2).toString());
    assert.equal(secondStakedAt, nextStakeTime);

    const user = await program.account.userState.fetch(
      userState(payer.publicKey),
    );
    assert.equal(user.stakeCount.toNumber(), 2);

    const vaultAccount = await context.banksClient.getAccount(vault);
    assert.equal(
      AccountLayout.decode(vaultAccount!.data).amount.toString(),
      oneToken().muln(3).toString(),
    );
  });

  it("enforces each stake's lock and allows each position to be claimed once", async () => {
    const { context, program, payer, vrddkMint } = env;
    const claim = async (index: number) => {
      const ix = await program.methods
        .claim(toBN(index))
        .accountsPartial({
          stakePosition: stakePosition(payer.publicKey, index),
          vrddkMint,
          userVrddkAta,
          user: payer.publicKey,
          token2022Program: TOKEN_2022_PROGRAM_ID,
        })
        .instruction();
      await sendIxs(context, [payer], ix);
    };

    await expectReverted(
      { revertedWith: { message: numToHex(6003) } },
      claim(0),
    );

    await timeTravel(context, firstStakedAt + 3n * 24n * 60n * 60n);
    await claim(0);
    await expectReverted(
      { revertedWith: { message: numToHex(6004) } },
      claim(0),
    );
    await expectReverted(
      { revertedWith: { message: numToHex(6003) } },
      claim(1),
    );

    await timeTravel(context, secondStakedAt + 3n * 24n * 60n * 60n);
    await claim(1);

    const first = await program.account.stakePosition.fetch(
      stakePosition(payer.publicKey, 0),
    );
    const second = await program.account.stakePosition.fetch(
      stakePosition(payer.publicKey, 1),
    );
    assert.isTrue(first.claimed);
    assert.isTrue(second.claimed);

    const vBalance = await context.banksClient.getAccount(userVrddkAta);
    assert.equal(
      AccountLayout.decode(vBalance!.data).amount.toString(),
      oneToken().muln(3).toString(),
    );
  });

  it("prevents vRDDK transfers and returns RDDK only by burning vRDDK", async () => {
    const { context, payer, rddkMint, userRddkAta, vrddkMint, vault, program } =
      env;
    const recipient = Keypair.generate().publicKey;
    const recipientVrddkAta = getAssociatedTokenAddressSync(
      vrddkMint,
      recipient,
      false,
      TOKEN_2022_PROGRAM_ID,
    );
    await sendIxs(
      context,
      [payer],
      createAssociatedTokenAccountInstruction(
        payer.publicKey,
        recipientVrddkAta,
        recipient,
        vrddkMint,
        TOKEN_2022_PROGRAM_ID,
      ),
    );

    let transferRejected = false;
    try {
      await sendIxs(
        context,
        [payer],
        createTransferInstruction(
          userVrddkAta,
          recipientVrddkAta,
          payer.publicKey,
          BigInt(oneToken().toString()),
          [],
          TOKEN_2022_PROGRAM_ID,
        ),
      );
    } catch {
      transferRejected = true;
    }
    assert.isTrue(transferRejected, "vRDDK should be non-transferable");

    const unstakeAmount = oneToken().muln(3);
    const unstakeIx = await program.methods
      .unstake(unstakeAmount)
      .accountsPartial({
        vault,
        rddkMint,
        userRddkAta,
        vrddkMint,
        userVrddkAta,
        user: payer.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
        token2022Program: TOKEN_2022_PROGRAM_ID,
      })
      .instruction();
    await sendIxs(context, [payer], unstakeIx);

    const rddkBalance = await context.banksClient.getAccount(userRddkAta);
    const vrddkBalance = await context.banksClient.getAccount(userVrddkAta);
    const vaultBalance = await context.banksClient.getAccount(vault);
    assert.equal(
      AccountLayout.decode(rddkBalance!.data).amount.toString(),
      oneToken().muln(1000).toString(),
    );
    assert.equal(
      AccountLayout.decode(vrddkBalance!.data).amount.toString(),
      "0",
    );
    assert.equal(
      AccountLayout.decode(vaultBalance!.data).amount.toString(),
      "0",
    );

    const zeroUnstakeIx = await program.methods
      .unstake(toBN(0))
      .accountsPartial({
        vault,
        rddkMint,
        userRddkAta,
        vrddkMint,
        userVrddkAta,
        user: payer.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
        token2022Program: TOKEN_2022_PROGRAM_ID,
      })
      .instruction();
    await expectReverted(
      { revertedWith: { message: numToHex(6001) } },
      sendIxs(context, [payer], zeroUnstakeIx),
    );
  });
});
