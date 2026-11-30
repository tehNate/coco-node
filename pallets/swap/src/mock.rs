use crate as pallet_swap;
use crate::{AssetManager, BridgeAssetGuard};
use frame_support::{
    derive_impl, parameter_types,
    traits::{ConstU16, ConstU32, ConstU64, ConstU128},
    PalletId,
};
use sp_core::H256;
use sp_runtime::{
    traits::{BlakeTwo256, IdentityLookup},
    BuildStorage, DispatchResult,
};
use sp_std::collections::btree_map::BTreeMap;

type Block = frame_system::mocking::MockBlock<Test>;

frame_support::construct_runtime!(
    pub enum Test {
        System: frame_system,
        Balances: pallet_balances,
        Swap: pallet_swap,
    }
);

#[derive_impl(frame_system::config_preludes::TestDefaultConfig)]
impl frame_system::Config for Test {
    type BaseCallFilter = frame_support::traits::Everything;
    type BlockWeights = ();
    type BlockLength = ();
    type DbWeight = ();
    type RuntimeCall = RuntimeCall;
    type RuntimeEvent = RuntimeEvent;
    type RuntimeOrigin = RuntimeOrigin;
    type RuntimeTask = RuntimeTask;
    type Hash = H256;
    type Hashing = BlakeTwo256;
    type AccountId = u64;
    type Lookup = IdentityLookup<Self::AccountId>;
    type Block = Block;
    type Nonce = u64;
    type BlockHashCount = ConstU64<250>;
    type Version = ();
    type PalletInfo = PalletInfo;
    type AccountData = pallet_balances::AccountData<u128>;
    type OnNewAccount = ();
    type OnKilledAccount = ();
    type SystemWeightInfo = ();
    type SS58Prefix = ConstU16<42>;
    type OnSetCode = ();
    type MaxConsumers = ConstU32<16>;
}

impl pallet_balances::Config for Test {
    type MaxLocks = ConstU32<50>;
    type Balance = u128;
    type RuntimeEvent = RuntimeEvent;
    type DustRemoval = ();
    type ExistentialDeposit = ConstU128<1>;
    type AccountStore = System;
    type WeightInfo = ();
    type MaxReserves = ConstU32<50>;
    type ReserveIdentifier = [u8; 8];
    type RuntimeHoldReason = ();
    type RuntimeFreezeReason = ();
    type FreezeIdentifier = ();
    type MaxFreezes = ConstU32<1>;
    type DoneSlashHandler = ();
}

use core::cell::RefCell;
thread_local! {
    static TEST_ASSETS: RefCell<BTreeMap<(u32, u64), u128>> = RefCell::new(BTreeMap::new());
    static TEST_SUPPLIES: RefCell<BTreeMap<u32, u128>> = RefCell::new(BTreeMap::new());
    static BRIDGED: RefCell<BTreeMap<u32, bool>> = RefCell::new(BTreeMap::new());
}

pub struct MockBridgeGuard;

impl BridgeAssetGuard for MockBridgeGuard {
    fn is_bridged(asset_id: u32) -> bool {
        BRIDGED.with(|b| b.borrow().get(&asset_id).copied().unwrap_or(false))
    }
}

pub fn set_bridged(asset_id: u32, value: bool) {
    BRIDGED.with(|b| {
        b.borrow_mut().insert(asset_id, value);
    });
}

pub struct TestAssetManager;
impl AssetManager<u64> for TestAssetManager {
    type Balance = u128;

    fn transfer(asset_id: u32, from: &u64, to: &u64, amount: u128) -> DispatchResult {
        TEST_ASSETS.with(|a| {
            let mut assets = a.borrow_mut();
            let from_bal = assets.get(&(asset_id, *from)).copied().unwrap_or(0);
            if from_bal < amount {
                return Err(sp_runtime::DispatchError::from("insufficient balance"));
            }
            assets.insert((asset_id, *from), from_bal - amount);
            let to_bal = assets.get(&(asset_id, *to)).copied().unwrap_or(0);
            assets.insert((asset_id, *to), to_bal + amount);
            Ok(())
        })
    }

    fn mint_into(asset_id: u32, to: &u64, amount: u128) -> DispatchResult {
        TEST_ASSETS.with(|a| {
            let mut assets = a.borrow_mut();
            let bal = assets.get(&(asset_id, *to)).copied().unwrap_or(0);
            assets.insert((asset_id, *to), bal + amount);
        });
        TEST_SUPPLIES.with(|s| {
            let mut supplies = s.borrow_mut();
            let total = supplies.get(&asset_id).copied().unwrap_or(0);
            supplies.insert(asset_id, total + amount);
        });
        Ok(())
    }

    fn burn_from(asset_id: u32, from: &u64, amount: u128) -> DispatchResult {
        TEST_ASSETS.with(|a| {
            let mut assets = a.borrow_mut();
            let bal = assets.get(&(asset_id, *from)).copied().unwrap_or(0);
            if bal < amount {
                return Err(sp_runtime::DispatchError::from("insufficient balance"));
            }
            assets.insert((asset_id, *from), bal - amount);
            Ok(())
        })?;
        TEST_SUPPLIES.with(|s| {
            let mut supplies = s.borrow_mut();
            let total = supplies.get(&asset_id).copied().unwrap_or(0);
            supplies.insert(asset_id, total.saturating_sub(amount));
        });
        Ok(())
    }

    fn balance(asset_id: u32, who: &u64) -> u128 {
        TEST_ASSETS.with(|a| {
            a.borrow().get(&(asset_id, *who)).copied().unwrap_or(0)
        })
    }

    fn total_supply(asset_id: u32) -> u128 {
        TEST_SUPPLIES.with(|s| {
            s.borrow().get(&asset_id).copied().unwrap_or(0)
        })
    }

    fn create(_asset_id: u32, _creator: &u64, _min_balance: u128) -> DispatchResult {
        // No-op in test
        Ok(())
    }
}

parameter_types! {
    pub const SwapPalletId: PalletId = PalletId(*b"py/swap!");
    pub const MaxPools: u32 = 100;
    pub const NativeAssetId: u32 = 0;
    pub const HubAssetId: u32 = 1;
}

impl pallet_swap::Config for Test {
    type RuntimeEvent = RuntimeEvent;
    type AssetManager = TestAssetManager;
    type PalletId = SwapPalletId;
    type MaxPools = MaxPools;
    type NativeAssetId = NativeAssetId;
    type HubAssetId = HubAssetId;
    type BridgeGuard = MockBridgeGuard;
    type Sanctions = ();
    type WeightInfo = ();
}

pub fn new_test_ext() -> sp_io::TestExternalities {
    TEST_ASSETS.with(|a| a.borrow_mut().clear());
    TEST_SUPPLIES.with(|s| s.borrow_mut().clear());
    BRIDGED.with(|b| b.borrow_mut().clear());
    let t = frame_system::GenesisConfig::<Test>::default().build_storage().unwrap();
    let mut ext = sp_io::TestExternalities::new(t);
    ext.execute_with(|| System::set_block_number(1));
    ext
}

pub fn create_asset(who: u64, asset_id: u32, supply: u128) {
    TestAssetManager::mint_into(asset_id, &who, supply).unwrap();
}

pub fn balance_of(asset_id: u32, who: u64) -> u128 {
    <TestAssetManager as AssetManager<u64>>::balance(asset_id, &who)
}
