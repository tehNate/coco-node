# CoCo node / runtime — spec 110 (live mainnet)

This branch is the **spec 110** source used to build the live mainnet
`coco-node-spec110` binary:

- source commit in the private history: `d05b7f5`
- runtime `spec_version: 110`
- binary: [coco-validator-releases/spec110-20261130](https://github.com/tehNate/coco-validator-releases/releases/tag/spec110-20261130)

`main` is spec 111 (development, not deployed). Do not run `main` on mainnet.

## Build

```bash
cargo build --release
# target/release/coco-node
```

Verify the mainnet genesis hash before starting a validator:

```
0xb5fa1bef946096bd2cf814d3a284702583b248f4db8d8d1e13dc027239dd0e2f
```

Use the deployment toolkit:
[tehNate/coco-validator](https://github.com/tehNate/coco-validator).

## Keys

No production seeds or keystores are in this repository. Validator keys are in
the local keystore, mode 600, root-owned.

## License

AGPL-3.0 (`LICENSE`), the existing CoCo substrate license. The deployment
toolkit is GPL-3.0. Copyright (C) 2026 CoCo Project.
