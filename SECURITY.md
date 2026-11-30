# Security

Report vulnerabilities through GitHub private vulnerability reporting. Do not
open a public issue for key handling, consensus, runtime-upgrade, or bridge
vulnerabilities.

The repository must never contain seeds, keystores, `.env` files, or production
RPC credentials. Validator keys belong in a local keystore with mode 600 and
root ownership.
