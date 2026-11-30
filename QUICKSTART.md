# CoCo Substrate - Quick Start

**Version:** 0.12.0-beta · **SDK:** polkadot-stable2603-1 · **Rust:** 1.88.0  
**Updated:** May 8, 2026

## Project Location

```
/root/proj/coco/coco-substrate/
```

## Key Features

✅ **17 Pallets** — kyc, rewards, product-nft, micro-finance, bridge, rental, swap, oracle, supply-chain, loyalty, dispute, voting  
✅ **105+ Extrinsics** — full product lifecycle, DRM enforcement, micro-finance, swaps, governance, vote coin sessions  
✅ **162 Tests** — all passing, 0 failures  
✅ **Solana Bridge** — USDC/USDT/SOL interoperability  
✅ **Smart Contracts** — ink! WASM contracts with chain extensions (KYC, NFT queries)  
✅ **POS System** — barcode scanner, inventory dashboard, offline checkout  
✅ **Wallets** — Linux CLI + Android (KeyStore, biometric, scan-to-redeem)  
✅ **Website** — MariaDB auth, Google OAuth, TOTP 2FA, one-click coin creation, KYC dashboard  
✅ **Self-Sovereign Mining** — merchants run local validators, earn fees, no buy-in required  

## Quick Commands

```bash
cd /root/proj/coco/coco-substrate

# Build
./scripts/build.sh

# Run dev chain (MUST use --pool-type single-state)
./target/release/coco-node --dev --base-path /tmp/coco-dev \
  --rpc-port 9933 --unsafe-rpc-external --pool-type single-state --no-prometheus

# Run tests (162 total)
./scripts/admin.sh test all

# Run voting tests
cargo test -p pallet-voting

# Start web server (auth, KYC, coin creation, voting)
cd /root/proj/coco/website && npm start

# Run E2E vote demo
cd /root/proj/coco/coco-substrate && node scripts/test-voting.js

# Start POS server (transactions, inventory sync)
cd /root/proj/coco/barcode/Server && npm start

# One-click coin creation (CLI)
cd /root/proj/coco/coco-substrate
node scripts/manage-coins.js create-sub-coin 1 1 "MyCoin" "MYC" 2

# Open POS Lite (standalone HTML, no server)
# Browser → file:///root/proj/coco/pos_and_inv/pos_lite.html

# Open POS Pro (chain-connected)
# Browser → file:///root/proj/coco/pos_and_inv/index.html

# Run mining validator (earn fees)
cd /root/proj/coco/pos_and_inv && node scripts/miner.js
```

## Architecture

```
Chain (Rust/Substrate)     Web Server (Node.js)      POS/Miner (Node.js)
├── 17 pallets              ├── MariaDB auth           ├── Local inventory
├── Aura+Grandpa            ├── TOTP 2FA               ├── Chain sync
├── RPC: ws://9933          ├── KYC document upload    ├── Offline mode
└── Build: 73MB binary      ├── One-click coin create  └── Fee validation
                             ├── Enterprise API
                             ├── Voting (8 endpoints)
      Port 9933              └── Port 4000                  Port 3000
```

POS Lite → standalone HTML, no server needed  
POS Pro + Miner → chain-connected, earn fees

## Fee Structure

| Transaction | Fee | To |
|-------------|-----|-----|
| Sub-token swap (internal) | 0% | Free |
| Sub-token swap (hub) | 0.25% | 70% validators, 30% treasury |
| POS settlement | 0.25% | 80% validators, 20% treasury |
| Governance (coin create) | Gas only | 100% validators |
| KYC/Registration | Gas only | 100% validators |

## Key Accounts (Dev)

| Name | Address | Role |
|------|---------|------|
| Alice | 5GrwvaEF... | Sudo, ~1.15B COCO |
| Bob | 5FHneW46... | KYC Provider |
| Charlie | 5FLSigC9... | Merchant |
| Dave | 5DAAnrj7V... | Merchant |
| Eve | 5HGjWAe3... | Merchant |
| Ferdie | 5CiPPseX... | Merchant |

## Next Steps

1. **Build and run**: `./scripts/build.sh && ./scripts/run-dev.sh`
2. **Full test**: See `docs/COMPREHENSIVE_TESTNET_TESTING_PLAN.md`
3. **API docs**: See `docs/API_REFERENCE.md` (122 endpoints)
4. **Deploy**: See `INSTALL_GUIDE.md` for zero-to-running
5. **Architecture**: See `PRIVATE.SAVE_STATE.md` for full system design

---

**Status:** ✅ BETA RELEASE — All features built, 162/162 tests passing  
**License:** AGPL-3.0
