use crate as pallet_sanctions;
use crate::{SanctionResolver, SanctionableAssets};
use frame_support::{
    derive_impl, dispatch::DispatchResult, traits::ConstU32,
};
use sp_runtime::BuildStorage;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};

type Block = frame_system::mocking::MockBlock<Test>;

frame_support::construct_runtime!(
    pub enum Test {
        System: frame_system,
        Sanctions: pallet_sanctions,
    }
);

#[derive_impl(frame_system::config_preludes::TestDefaultConfig)]
impl frame_system::Config for Test {
    type Block = Block;
}

thread_local! {
    static FROZEN_ASSETS: RefCell<HashSet<u32>> = RefCell::new(HashSet::new());
    static FROZEN_ACCOUNTS: RefCell<HashSet<(u32, u64)>> = RefCell::new(HashSet::new());
    static SEIZED_NATIVE: RefCell<Vec<(u64, u64, u128)>> = RefCell::new(Vec::new());
    static SEIZED_ASSETS: RefCell<Vec<(u32, u64, u64, u128)>> = RefCell::new(Vec::new());
    static ISSUERS: RefCell<BTreeMap<u32, u64>> = RefCell::new(BTreeMap::new());
}

pub struct MockAssets;

impl SanctionableAssets<u64> for MockAssets {
    fn freeze_asset(asset_id: u32) -> DispatchResult {
        FROZEN_ASSETS.with(|s| {
            s.borrow_mut().insert(asset_id);
        });
        Ok(())
    }
    fn thaw_asset(asset_id: u32) -> DispatchResult {
        FROZEN_ASSETS.with(|s| {
            s.borrow_mut().remove(&asset_id);
        });
        Ok(())
    }
    fn freeze_account(asset_id: u32, who: &u64) -> DispatchResult {
        FROZEN_ACCOUNTS.with(|s| {
            s.borrow_mut().insert((asset_id, *who));
        });
        Ok(())
    }
    fn thaw_account(asset_id: u32, who: &u64) -> DispatchResult {
        FROZEN_ACCOUNTS.with(|s| {
            s.borrow_mut().remove(&(asset_id, *who));
        });
        Ok(())
    }
    fn seize_native(from: &u64, to: &u64, amount: u128) -> DispatchResult {
        SEIZED_NATIVE.with(|s| s.borrow_mut().push((*from, *to, amount)));
        Ok(())
    }
    fn seize_asset(asset_id: u32, from: &u64, to: &u64, amount: u128) -> DispatchResult {
        SEIZED_ASSETS.with(|s| s.borrow_mut().push((asset_id, *from, *to, amount)));
        Ok(())
    }
}

pub struct MockResolver;

impl SanctionResolver<u64> for MockResolver {
    fn asset_issuer(asset_id: u32) -> Option<u64> {
        ISSUERS.with(|m| m.borrow().get(&asset_id).copied())
    }
}

impl pallet_sanctions::Config for Test {
    type SanctionOrigin = frame_system::EnsureRoot<u64>;
    type Assets = MockAssets;
    type Resolver = MockResolver;
    type MaxStringLength = ConstU32<100>;
    type MaxCommittee = ConstU32<5>;
}

pub fn new_test_ext() -> sp_io::TestExternalities {
    FROZEN_ASSETS.with(|s| s.borrow_mut().clear());
    FROZEN_ACCOUNTS.with(|s| s.borrow_mut().clear());
    SEIZED_NATIVE.with(|s| s.borrow_mut().clear());
    SEIZED_ASSETS.with(|s| s.borrow_mut().clear());
    ISSUERS.with(|m| m.borrow_mut().clear());
    let t = frame_system::GenesisConfig::<Test>::default()
        .build_storage()
        .unwrap();
    let mut ext = sp_io::TestExternalities::new(t);
    ext.execute_with(|| System::set_block_number(1));
    ext
}

pub fn alice() -> u64 { 1 }
pub fn bob() -> u64 { 2 }
pub fn charlie() -> u64 { 3 }
pub fn dave() -> u64 { 4 }

pub fn set_issuer(asset_id: u32, issuer: u64) {
    ISSUERS.with(|m| {
        m.borrow_mut().insert(asset_id, issuer);
    });
}

pub fn is_frozen_asset(asset_id: u32) -> bool {
    FROZEN_ASSETS.with(|s| s.borrow().contains(&asset_id))
}

pub fn is_frozen_account(asset_id: u32, who: u64) -> bool {
    FROZEN_ACCOUNTS.with(|s| s.borrow().contains(&(asset_id, who)))
}

pub fn seized_native() -> Vec<(u64, u64, u128)> {
    SEIZED_NATIVE.with(|s| s.borrow().clone())
}

pub fn seized_assets() -> Vec<(u32, u64, u64, u128)> {
    SEIZED_ASSETS.with(|s| s.borrow().clone())
}
