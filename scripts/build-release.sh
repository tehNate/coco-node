#!/usr/bin/env bash
# Build the node and runtime WASM, copy the release artifacts, and write
# SHA-256 checksums. Does not publish or deploy anything.
# SPDX-License-Identifier: AGPL-3.0-or-later
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SPEC="${SPEC:-112}"
DIST="${DIST:-$ROOT/dist}"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"

cd "$ROOT"

command -v cargo >/dev/null 2>&1 || {
  echo "cargo not found; install Rust stable first" >&2
  exit 1
}
if command -v rustup >/dev/null 2>&1; then
  if ! rustup target list --installed 2>/dev/null | grep -qx wasm32-unknown-unknown; then
    echo "missing wasm target; run: rustup target add wasm32-unknown-unknown" >&2
    exit 1
  fi
fi
if ! grep -q "spec_version: $SPEC" runtime/src/lib.rs; then
  echo "runtime/src/lib.rs does not declare spec_version: $SPEC" >&2
  exit 1
fi

mkdir -p "$DIST"

echo "==> building coco-node (release, locked)"
cargo build --release --locked -p coco-substrate

BIN="$TARGET/release/coco-node"
WASM_DIR="$TARGET/release/wbuild/coco-substrate-runtime"
WASM="$WASM_DIR/coco_substrate_runtime.compact.compressed.wasm"
WASM_RAW="$WASM_DIR/coco_substrate_runtime.wasm"

[ -x "$BIN" ] || { echo "missing binary: $BIN" >&2; exit 1; }
[ -f "$WASM" ] || { echo "missing compact WASM: $WASM" >&2; exit 1; }

BIN_OUT="$DIST/coco-node-spec${SPEC}-linux-x86_64"
WASM_OUT="$DIST/spec${SPEC}.compact.compressed.wasm"
RAW_OUT="$DIST/spec${SPEC}.wasm"

install -m 0755 "$BIN" "$BIN_OUT"
install -m 0644 "$WASM" "$WASM_OUT"
FILES=( "coco-node-spec${SPEC}-linux-x86_64" "spec${SPEC}.compact.compressed.wasm" )
OUTS=( "$BIN_OUT" "$WASM_OUT" )
if [ -f "$WASM_RAW" ]; then
  install -m 0644 "$WASM_RAW" "$RAW_OUT"
  FILES+=( "spec${SPEC}.wasm" )
  OUTS+=( "$RAW_OUT" )
fi

(
  cd "$DIST"
  sha256sum "${FILES[@]}" > "SHA256SUMS.spec${SPEC}"
)

echo
echo "==> release artifacts in $DIST"
ls -lh "${OUTS[@]}" "$DIST/SHA256SUMS.spec${SPEC}"
echo
cat "$DIST/SHA256SUMS.spec${SPEC}"
echo
echo "Record the compact WASM hash in the release notes. Do not submit a"
echo "mainnet setCode without written approval and a maintenance window."
echo "A fresh build is path/toolchain-sensitive; re-run the upgrade rehearsal"
echo "before using it on mainnet."
