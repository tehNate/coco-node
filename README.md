# CoCo node / runtime

Source for the CoCo Substrate node and runtime. This is the chain code behind
`companycoin.org` / `cocoio.cc`.

## Branches

| Branch | Runtime | Use |
|---|---|---|
| `main` | **spec 111** | **Live mainnet** — sanctions, per-asset bridge, swap guard, tax hooks. |
| `spec112` | **spec 112** | Host-bridge release candidate. Not live until the approved `setCode`. |
| `spec110` | **spec 110** | Historical rollback source only. Not the live runtime. |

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

## Spec 112 — user-hosted bridges

Spec 112 adds the on-chain side of the user-hosted bridge model:

- `create_host(name)` registers a host owned by the caller.
- `register_host_asset(...)` creates a per-host wrapped asset in `pallet-assets`
  with the bridge pallet as admin, then records the source chain, token address,
  symbol, decimals, minimum, and per-transaction cap.
- `configure_host_asset(...)` updates the minimum, cap, and active state.
- `set_host_paused(...)` lets the owner pause a host; the bridge admin can pause
  any host.
- Withdrawals for host assets enforce the host pause flag, minimum, and cap on
  the CoCo side before burning, so a custom relayer cannot burn an amount the
  Avalanche contract will refuse to release.

Existing global bridge assets keep the spec 111 fee path. Host assets use the
host fee split (host 0.20% per side, platform 0.10% per side, absolute floor
0.05% per side). The host contract is the source of truth for locked principal;
the CoCo side only tracks ownership, wrapped supply, pause state, and caps.

See [`docs/SPEC112.md`](docs/SPEC112.md) for storage, calls, events, and the
upgrade/rollback procedure.

> **Do not submit a mainnet `setCode` from this repository.** The runtime
> upgrade requires written approval, a maintenance window, the WASM hash below,
> and the spec 111 rollback WASM.

## Build

```bash
# Rust stable (1.8x), clang, make, protobuf compiler
rustup target add wasm32-unknown-unknown
cargo build --release --locked -p coco-substrate
# binary: target/release/coco-node
# wasm:   target/release/wbuild/coco-substrate-runtime/
#         coco_substrate_runtime.compact.compressed.wasm

# Reproducible release directory + checksums
./scripts/build-release.sh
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

## Install

The supported path is the one-command installer in
[`coco-validator`](https://github.com/tehNate/coco-validator):

```bash
curl -fsSL https://raw.githubusercontent.com/tehNate/coco-validator/main/install-coco-validator.sh \
  | sudo bash -s -- --network mainnet --profile validator
```

The installer downloads the matching release from
[`coco-validator-releases`](https://github.com/tehNate/coco-validator-releases),
verifies the SHA-256, installs the pinned chain spec and systemd unit, and
refuses to start a validator without Aura/GRANDPA keys. It does not create or
print keys.

## Crypto and runtime

- Consensus: Aura block production + GRANDPA finality.
- Accounts: SS58 prefix 42, 12 COCO decimals, existential deposit 500 planck.
- Signatures: `MultiSignature` accepts Ed25519, Sr25519, and ECDSA; the mobile
  wallet uses Ed25519 (`mnemonicToMiniSecret`), the operational hot wallet uses
  Sr25519.
- Signed extensions include `CheckNonZeroSender`, `CheckSpecVersion`,
  `CheckTxVersion`, `CheckGenesis`, `CheckMortality`, `CheckNonce`,
  `CheckWeight`, `SanctionsCheck`, and `ChargeTransactionPayment`.
- Runtime spec: **111 on `main` (live)**; **112 on `spec112`**. Transaction
  version 1; authoring version 1.

## Tests

```bash
cargo test -p pallet-bridge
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
