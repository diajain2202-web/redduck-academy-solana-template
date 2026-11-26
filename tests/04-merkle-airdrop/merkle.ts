import { BN } from "@coral-xyz/anchor";
import { PublicKey } from "@solana/web3.js";
import { createHash } from "crypto";

export interface AirdropEntry {
  account: PublicKey;
  amount: BN;
}

const LEAF_PREFIX = Buffer.from("merkle-airdrop-leaf-v1");
const NODE_PREFIX = Buffer.from("merkle-airdrop-node-v1");

const sha256 = (...chunks: Buffer[]) =>
  createHash("sha256").update(Buffer.concat(chunks)).digest();

export const hashLeaf = (entry: AirdropEntry): Buffer =>
  sha256(
    LEAF_PREFIX,
    entry.account.toBuffer(),
    entry.amount.toArrayLike(Buffer, "le", 8),
  );

const hashNode = (left: Buffer, right: Buffer) =>
  Buffer.compare(left, right) <= 0
    ? sha256(NODE_PREFIX, left, right)
    : sha256(NODE_PREFIX, right, left);

export class MerkleTree {
  private readonly layers: Buffer[][];

  constructor(entries: AirdropEntry[]) {
    if (entries.length === 0) {
      throw new Error("Merkle tree requires at least one entry");
    }

    this.layers = [entries.map(hashLeaf)];
    while (this.layers[this.layers.length - 1].length > 1) {
      const current = this.layers[this.layers.length - 1];
      const next: Buffer[] = [];
      for (let i = 0; i < current.length; i += 2) {
        next.push(hashNode(current[i], current[i + 1] ?? current[i]));
      }
      this.layers.push(next);
    }
  }

  get root(): Buffer {
    return Buffer.from(this.layers[this.layers.length - 1][0]);
  }

  getProof(index: number): Buffer[] {
    if (
      !Number.isInteger(index) ||
      index < 0 ||
      index >= this.layers[0].length
    ) {
      throw new RangeError("Merkle leaf index is out of range");
    }

    const proof: Buffer[] = [];
    let nodeIndex = index;
    for (let level = 0; level < this.layers.length - 1; level++) {
      const layer = this.layers[level];
      const siblingIndex = nodeIndex ^ 1;
      proof.push(Buffer.from(layer[siblingIndex] ?? layer[nodeIndex]));
      nodeIndex = Math.floor(nodeIndex / 2);
    }
    return proof;
  }
}
