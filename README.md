# CoCo node / runtime

Source for the CoCo Substrate node and runtime. This is the chain code behind
`companycoin.org` / `cocoio.cc`.

## Branches

| Branch | Runtime | Use |
|---|---|---|
| `main` | **spec 111** (development, not deployed) | Sanctions, per-asset bridge, swap guard, tax hooks. |
| `spec110` | **spec 110** (live mainnet) | Source for the published `coco-node-spec110` binary. |

The live mainnet is **spec 110**. Do not run `main` against mainnet; it has not
been deployed. The spec 110 binary is in
[coco-validator-releases](https://github.com/tehNate/coco-validator-releases),
and its source is the `spec110` branch here.

## Build

```bash
# Rust stable (1.8x), clang, make, protobuf compiler
cargo build --release
# binary: target/release/coco-node
```

Then use the deployment toolkit:
[tehNate/coco-validator](https://github.com/tehNate/coco-validator).

```bash
coco-node --chain mainnet --base-path /var/lib/coco-chain ...
```

For mainnet, use the pinned `mainnet-spec.json` and verify the genesis hash
`0xb5fa1bef946096bd2cf814d3a284702583b248f4db8d8d1e13dc027239dd0e2f`
before starting a validator.

## Keys

Validator Aura/GRANDPA keys live in the node's local keystore (for example
`/var/lib/coco-chain/chains/coco-mainnet/keystore`). This repository contains
**no** production seeds, keystores, or `.env` files. Never commit them.

## License

The node/runtime source is **AGPL-3.0** (see `LICENSE`), the existing license of
the CoCo substrate codebase. The deployment toolkit in
[tehNate/coco-validator](https://github.com/tehNate/coco-validator) is
**GPL-3.0**. The published binary is distributed with the corresponding source
on the `spec110` branch.

Copyright (C) 2026 CoCo Project.
