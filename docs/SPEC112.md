# Spec 112 — user-hosted bridge runtime

Spec 112 is the runtime-side support for user-hosted CoCo bridges. It is
**not live on mainnet** until the approved `setCode` in
[`SPEC112_UPGRADE_PLAN.md`](SPEC112_UPGRADE_PLAN.md) (server-side runbook) is
executed.

## Artifacts

| Item | Value |
|---|---|
| Runtime spec | `112` |
| WASM SHA-256 | `3db312dd7aa6427db520468a07ac6feb250fcd70c68df63a7964276202db5966` |
| Spec 111 rollback WASM SHA-256 | `ca9fd206e2c6b849921df437ace19e84f13be641ecac399e2107f4e750c8b4e7` |
| Node binary SHA-256 | `e03a9edc7dc19b58c06f9795840f65dc3fb2321bda88c5343d210a2974b5a3c0` |
| Transaction version | `1` |
| Authoring version | `1` |

The public source for this runtime is the `spec112` branch of
[`tehNate/coco-node`](https://github.com/tehNate/coco-node). The release assets
are published in
[`tehNate/coco-validator-releases`](https://github.com/tehNate/coco-validator-releases).

**Build reproducibility:** Substrate WASM embeds source paths. The published
hash above is the artifact that passed the spec 111 → 112 → 111 → 112
rehearsal. A rebuild from a different checkout path or toolchain produces a
different hash. Use the published artifact for the approved upgrade; if you
rebuild, re-run the full upgrade/rollback rehearsal before submitting it.

## What changed

- New `BridgeHosts` registry: `host_id -> { owner, name, paused }`.
- New `HostAssets` registry: `asset_id -> { host_id, min_amount, per_tx_cap }`.
- New `NextHostId` counter.
- New `BridgePalletId` (`coco/bri`) used as the `pallet-assets` admin for
  per-host wrapped assets.
- `BridgedAssetManager::create_asset` creates a local asset with the bridge
  pallet as admin. A host cannot mint its own backing.
- `deposit` and `withdraw` check the host pause flag and the host asset
  minimum/cap before minting or burning.
- Host assets mint/burn the **full** amount on the CoCo side. The host contract
  enforces the fee split and locked-principal accounting on Avalanche; the
  relayer reports the net amount. Existing global bridge assets keep the
  spec 111 `mint_with_fee` / `burn_with_fee` path.

## Calls

| Index | Call | Who | Purpose |
|---:|---|---|---|
| 13 | `create_host(name)` | any signed account | Create a host owned by the caller. Starts paused. |
| 14 | `register_host_asset(host_id, source_chain, source_token_address, name, symbol, decimals, min_amount, per_tx_cap)` | host owner | Create the local asset and register it inactive. |
| 15 | `configure_host_asset(host_id, asset_id, min_amount, per_tx_cap, active)` | host owner | Update limits and activate/deactivate. |
| 16 | `set_host_paused(host_id, paused)` | host owner | Normal pause/unpause. |
| 17 | `force_pause_host(host_id, paused)` | root | Emergency pause/unpause. |

`register_host_asset` rejects `min_amount > per_tx_cap` (unless the cap is
zero). The asset starts inactive and must be activated with
`configure_host_asset(..., active=true)`.

## Events

- `HostCreated { host_id, owner }`
- `HostPaused { host_id, paused }`
- `HostAssetRegistered { host_id, asset_id, source_chain, symbol }`
- `HostAssetConfigured { host_id, asset_id, min_amount, per_tx_cap, active }`

## Errors

`HostNotFound`, `NotHostOwner`, `HostPaused`, `BelowMinimum`, `NotHostAsset`,
`CapExceeded`, plus the existing bridge errors (`AssetNotFound`,
`AssetNotActive`, `InvalidAmount`, `StringTooLong`, `Overflow`).

## Fee model

The host bridge fee is collected on the Avalanche host contract, not in this
pallet:

| Side | Host | Platform | Total target | Floor |
|---|---:|---:|---:|---:|
| Deposit | 0.20% | 0.10% | 0.30% | 0.05% |
| Withdrawal | 0.20% | 0.10% | 0.30% | 0.05% |

The absolute floor is 0.05% per side. The platform fee is not reduced. Hosts
may set their own fee within the contract's bounds, but cannot undercut the
platform floor. The CoCo pallet enforces the pause and amount limits; the host
contract is the source of truth for locked principal.

## Upgrade procedure

1. Build the release and verify the SHA-256 hashes:

   ```bash
   ./scripts/build-release.sh
   sha256sum -c dist/SHA256SUMS
   ```

2. Confirm the spec 111 rollback WASM hash:
   `ca9fd206e2c6b849921df437ace19e84f13be641ecac399e2107f4e750c8b4e7`.

3. Obtain written approval and a maintenance window. Do not submit this from a
   public CI runner or from the 85/204 web hosts.

4. Submit `system.setCode` (sudo or the approved governance path) with the
   spec 112 WASM. The runtime version changes to 112.

5. Verify:

   ```bash
   curl -fsS -H 'content-type: application/json' \
     -d '{"id":1,"jsonrpc":"2.0","method":"state_getRuntimeVersion","params":[]}' \
     http://127.0.0.1:9944
   ```

   Expect `specVersion: 112`, then confirm blocks are finalizing and a host
   `create_host` / `register_host_asset` round-trip works on a test account.

6. If anything fails, submit `setCode` with the spec 111 rollback WASM, restore
   the previous node binary if needed, and restart the validator. The rollback
   is storage-compatible because spec 112 adds new maps and does not change
   existing layouts.

## Compatibility

- No storage migration is required. New maps start empty and `NextHostId`
  starts at 0.
- Existing global bridge assets, fee config, relayers, pending deposits, and
  pending withdrawals are unchanged.
- The new host calls are additive; old clients that do not use them continue to
  work.
- A spec 112 node binary can sync the live spec 111 chain; the on-chain WASM
  remains authoritative until the upgrade. Do not advertise spec 112 as live
  before the `setCode`.

## Security notes

- The bridge pallet, not the host, is the `pallet-assets` admin for host
  wrapped assets. A host cannot mint unbacked supply.
- The host owner can pause their own host; root can force-pause any host.
- The Avalanche host contract uses 2-of-3 relayer approvals, replay protection,
  min/per-tx/daily caps, and sweep-only-surplus. The CoCo-side checks are a
  second gate, not the only gate.
- Treat the spec 112 WASM hash as the release identity. Do not deploy a WASM
  built from an uncommitted tree.
