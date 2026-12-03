#!/usr/bin/env bash
# Verify a locally built or downloaded CoCo spec release. Read-only.
# SPDX-License-Identifier: AGPL-3.0-or-later
set -euo pipefail

SPEC="${SPEC:-112}"
DIST="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/dist"
RPC=""
EXPECTED_GENESIS="${EXPECTED_GENESIS:-0xb5fa1bef946096bd2cf814d3a284702583b248f4db8d8d1e13dc027239dd0e2f}"

usage() {
  cat <<USAGE
usage: $0 [options]
  --spec N              expected runtime spec (default $SPEC)
  --dir DIR             release directory (default $DIST)
  --rpc URL             optional live RPC to verify state_getRuntimeVersion
  --genesis HASH        expected genesis (default $EXPECTED_GENESIS)
USAGE
}
while [ $# -gt 0 ]; do
  case "$1" in
    --spec) SPEC="$2"; shift 2 ;;
    --dir) DIST="$2"; shift 2 ;;
    --rpc) RPC="$2"; shift 2 ;;
    --genesis) EXPECTED_GENESIS="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown arg: $1" >&2; usage; exit 2 ;;
  esac
done

SUMS="$DIST/SHA256SUMS.spec${SPEC}"
[ -f "$SUMS" ] || { echo "missing checksum file: $SUMS" >&2; exit 1; }
[ -f "$DIST/spec${SPEC}.compact.compressed.wasm" ] || {
  echo "missing WASM: $DIST/spec${SPEC}.compact.compressed.wasm" >&2
  exit 1
}

echo "==> verifying checksums in $DIST"
(
  cd "$DIST"
  sha256sum -c "SHA256SUMS.spec${SPEC}"
)

WASM_HASH="$(sha256sum "$DIST/spec${SPEC}.compact.compressed.wasm" | awk '{print $1}')"
echo "spec${SPEC} WASM SHA-256: $WASM_HASH"

if [ -n "$RPC" ]; then
  command -v python3 >/dev/null 2>&1 || { echo "python3 required for --rpc" >&2; exit 1; }
  echo "==> querying $RPC"
  BODY="$(curl -fsS -m 8 -H 'content-type: application/json' \
    -d '{"id":1,"jsonrpc":"2.0","method":"state_getRuntimeVersion","params":[]}' "$RPC")"
  LIVE_SPEC="$(printf '%s' "$BODY" | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["specVersion"])')"
  echo "live specVersion: $LIVE_SPEC"
  [ "$LIVE_SPEC" = "$SPEC" ] || {
    echo "FAIL: live spec $LIVE_SPEC != expected $SPEC" >&2
    exit 1
  }
  GENESIS="$(curl -fsS -m 8 -H 'content-type: application/json' \
    -d '{"id":1,"jsonrpc":"2.0","method":"chain_getBlockHash","params":[0]}' "$RPC" \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"])')"
  echo "genesis: $GENESIS"
  [ "$GENESIS" = "$EXPECTED_GENESIS" ] || {
    echo "FAIL: genesis $GENESIS != expected $EXPECTED_GENESIS" >&2
    exit 1
  }
fi

echo "PASS: spec${SPEC} release artifacts verified"
