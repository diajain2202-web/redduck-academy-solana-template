# Merkle Airdrop Test Results

Run on 2026-11-27 with Node.js 26.13.1:

```text
SBF_OUT_DIR="$PWD/target/deploy" BPF_OUT_DIR="$PWD/target/deploy" npm run test:merkleAirdrop
```

The local Node 26 run required a temporary, untracked yargs CommonJS export adjustment. No dependency manifests or tracked yargs files were changed.

```text
✔ does not allow the same airdrop config to be initialized twice
✔ claims an allocation with a valid Merkle proof
✔ rejects an invalid Merkle proof without consuming the claim marker
✔ claims with the trusted signer's signature
✔ rejects signatures from an untrusted signer
✔ rejects signatures created for another program deployment
✔ rejects claimant 0's signature for claimant 3, then allows claimant 3's own signature
✔ prevents a second claim through the other path

8 passing (112ms)
```
