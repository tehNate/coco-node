use crate as pallet_bridge;
use frame_support::{
    derive_impl,
    dispatch::DispatchResult,
    parameter_types,
    traits::ConstU16,
};
use sp_runtime::BuildStorage;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

type Block = frame_system::mocking::MockBlock<Test>;

frame_support::construct_runtime!(
    pub enum Test {
        System: frame_system,
        Bridge: pallet_bridge,
    }
);

#[derive_impl(frame_system::config_preludes::TestDefaultConfig)]
impl frame_system::Config for Test {
    type Block = Block;
    type SS58Prefix = ConstU16<42>;
}

parameter_types! {
    pub const MaxStringLength: u32 = 100;
    pub const MaxRelayers: u32 = 10;
    pub const MaxApprovals: u32 = 16;
    pub const MaxPendingDeposits: u32 = 1000;
    pub const MaxPendingWithdrawals: u32 = 1000;
}

impl pallet_bridge::Config for Test {
    type RuntimeEvent = RuntimeEvent;
    type Balance = u128;
    type BridgedAssets = MockAssets;
    type Sanctions = MockSanctions;
    type MaxStringLength = MaxStringLength;
    type MaxRelayers = MaxRelayers;
    type MaxApprovals = MaxApprovals;
    type MaxPendingDeposits = MaxPendingDeposits;
    type MaxPendingWithdrawals = MaxPendingWithdrawals;
    type AutoStake = ();
}

thread_local! {
    static BALANCES: RefCell<HashMap<(u32, u64), u128>> = RefCell::new(HashMap::new());
    static SANCTIONED: RefCell<HashSet<(u32, u64)>> = RefCell::new(HashSet::new());
}

pub struct MockAssets;

impl pallet_bridge::BridgedAssetManager<u64, u128> for MockAssets {
    fn mint_into(asset_id: u32, who: &u64, amount: u128) -> DispatchResult {
        BALANCES.with(|b| {
            *b.borrow_mut().entry((asset_id, *who)).or_insert(0) += amount;
        });
        Ok(())
    }

    fn burn_from(asset_id: u32, who: &u64, amount: u128) -> DispatchResult {
        BALANCES.with(|b| {
            let mut balances = b.borrow_mut();
            let entry = balances.entry((asset_id, *who)).or_insert(0);
            if *entry < amount {
                return Err(crate::Error::<Test>::InsufficientBalance.into());
            }
            *entry -= amount;
            Ok(())
        })
    }

    fn transfer(asset_id: u32, from: &u64, to: &u64, amount: u128) -> DispatchResult {
        BALANCES.with(|b| {
            let mut balances = b.borrow_mut();
            let from_bal = balances.get(&(asset_id, *from)).copied().unwrap_or(0);
            if from_bal < amount {
                return Err(crate::Error::<Test>::InsufficientBalance.into());
            }
            balances.insert((asset_id, *from), from_bal - amount);
            *balances.entry((asset_id, *to)).or_insert(0) += amount;
            Ok(())
        })
    }

    fn asset_exists(_asset_id: u32) -> bool {
        true
    }

    fn create_asset(_asset_id: u32, _min_balance: u128) -> DispatchResult {
        Ok(())
    }
}

pub fn balance_of(asset_id: u32, who: u64) -> u128 {
    BALANCES.with(|b| *b.borrow().get(&(asset_id, who)).unwrap_or(&0))
}

pub struct MockSanctions;

impl pallet_bridge::SanctionsChecker<u64> for MockSanctions {
    fn is_sanctioned(asset_id: u32, who: &u64) -> bool {
        SANCTIONED.with(|s| s.borrow().contains(&(asset_id, *who)))
    }
}

pub fn set_sanctioned(asset_id: u32, who: u64) {
    SANCTIONED.with(|s| {
        s.borrow_mut().insert((asset_id, who));
    });
}

pub fn new_test_ext() -> sp_io::TestExternalities {
    BALANCES.with(|b| b.borrow_mut().clear());
    SANCTIONED.with(|s| s.borrow_mut().clear());
    let t = frame_system::GenesisConfig::<Test>::default()
        .build_storage()
        .unwrap();
    let mut ext = sp_io::TestExternalities::new(t);
    ext.execute_with(|| System::set_block_number(1));
    ext
}

pub fn alice() -> u64 {
    1
}

pub fn bob() -> u64 {
    2
}

pub fn charlie() -> u64 {
    3
}
