# Security

Report vulnerabilities through GitHub private vulnerability reporting. Do not
open a public issue for key handling, consensus, runtime-upgrade, or bridge
vulnerabilities.

## Repository rules

- The repository must never contain seeds, keystores, `.env` files, SSH keys,
  RPC credentials, API tokens, or personal identifying information.
- Validator keys belong in a local keystore with mode 600 and root ownership.
  Production keys need encrypted offline backups and a tested restore.
- Do not add production authority/sudo keys to `chain_spec.rs`, tests, docs, or
  examples. Use public addresses only.
- The live chain spec is `coco-validator/chain-spec/mainnet-spec.json`; do not
  use test/dev genesis as a production deployment source.

## Supply chain

- Pin Rust and dependency versions; run `cargo audit` and `cargo deny`.
- Release binaries must include a SHA-256, source commit, and ideally a signed
  tag. Installers must verify the hash before installing.
- Runtime upgrades need a wasm hash, a rollback wasm, a written per-change
  approval, and a second reviewer.
- Do not enable `--rpc-methods=unsafe`, `--unsafe-rpc-external`, or
  `--rpc-cors=all` on a validator. RPC is localhost/safe by default.

## Personal information

No names, email addresses, phone numbers, government IDs, home addresses, or
private account data belong in this repository or its Git history. Public
on-chain addresses are acceptable. Secret/PII scans run in CI and before every
release.
