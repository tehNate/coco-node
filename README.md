# CoCo node / runtime

Source for the CoCo Substrate node and runtime. This is the chain code behind
`companycoin.org` / `cocoio.cc`.

## Branches

| Branch | Runtime | Use |
|---|---|---|
| `main` | **spec 111** | **Live mainnet** — sanctions, per-asset bridge, swap guard, tax hooks. |
| `spec112` | **spec 112** | Host-bridge release candidate; not live until the approved `setCode`. |
| `spec110` | **spec 110** | Historical rollback source only. Not the live runtime. |

> **Spec 112 release:** the host-bridge runtime, tests, and release tooling are
> on the `spec112` branch and in the `spec112-20261203` release. Mainnet remains
> spec 111 until the approved `setCode`; see `docs/SPEC112.md` on that branch.

The live mainnet is **spec 111**. The public chain spec is published in
[`coco-validator`](https://github.com/tehNate/coco-validator) as
`chain-spec/mainnet-spec.json`; it is the authoritative genesis for deployment.
The genesis hash is:

```text
0xb5fa1bef946096bd2cf814d3a284702583b248f4db8d8d1e13dc027239dd0e2f
```

Do not use the Rust `mainnet_chain_spec()` helper as a deployment source. It is
a historical test/dev-shaped genesis builder; the live chain's genesis is the
pinned JSON spec. Production authorities and sudo are rotated on chain and are
not the Substrate development keyring.

## Build

```bash
# Rust stable (1.8x), clang, make, protobuf compiler
cargo build --release
# binary: target/release/coco-node
```

Then use the deployment toolkit:
[tehNate/coco-validator](https://github.com/tehNate/coco-validator).

```bash
coco-node --chain /etc/coco/mainnet-spec.json \
  --base-path /var/lib/coco-chain \
  --rpc-methods safe --rpc-port 9944 \
  --port 30333 --sync full ...
```

For mainnet, use the pinned `mainnet-spec.json` and verify the genesis hash
above before starting a validator. Do not enable unsafe/external RPC on a
validator.

## Crypto and runtime

- Consensus: Aura block production + GRANDPA finality.
- Accounts: SS58 prefix 42, 12 COCO decimals, existential deposit 500 planck.
- Signatures: `MultiSignature` accepts Ed25519, Sr25519, and ECDSA; the mobile
  wallet uses Ed25519 (`mnemonicToMiniSecret`), the operational hot wallet uses
  Sr25519.
- Signed extensions include `CheckNonZeroSender`, `CheckSpecVersion`,
  `CheckTxVersion`, `CheckGenesis`, `CheckMortality`, `CheckNonce`,
  `CheckWeight`, `SanctionsCheck`, and `ChargeTransactionPayment`.
- Runtime spec: **111**; transaction version 1; authoring version 1.

## Tests

```bash
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

The pallet test suite covers bridge, swap, sanctions, voting, treasury,
authority rotation, and the domain pallets. Any runtime change needs a
per-change approval, a second reviewer, a wasm hash, and a rollback build.

## Security

See [`SECURITY.md`](SECURITY.md). The repository contains **no** production
seeds, keystores, `.env` files, or personal data. Validator keys live in the
node's local keystore with mode 600, root ownership, and an encrypted offline
backup.

## License

The node/runtime source is **AGPL-3.0** (see `LICENSE`). The deployment toolkit
is **GPL-3.0**.

Copyright (C) 2026 CoCo Project.
