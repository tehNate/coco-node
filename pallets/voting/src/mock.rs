use crate as pallet_voting;
use crate::AssetManager;
use frame_support::{
    derive_impl, parameter_types, PalletId,
    traits::{ConstU16, ConstU32, ConstU64, ConstU128,
        tokens::fungible::Mutate as _,
    },
};
use sp_core::H256;
use sp_runtime::{
    traits::{BlakeTwo256, IdentityLookup},
    BuildStorage, DispatchResult,
};
use sp_std::collections::btree_map::BTreeMap;
use sp_std::collections::btree_set::BTreeSet;

pub struct MockKycChecker;
impl crate::KycCheck<u64> for MockKycChecker {
    fn is_kyc_approved(who: &u64) -> bool {
        // In tests, accounts 1..=6 are KYC'd
        *who >= 1 && *who <= 20
    }
}

type Block = frame_system::mocking::MockBlock<Test>;

frame_support::construct_runtime!(
    pub enum Test {
        System: frame_system,
        Balances: pallet_balances,
        Voting: pallet_voting,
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
    static TEST_CREATED: RefCell<BTreeSet<u32>> = RefCell::new(BTreeSet::new());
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

    fn exists(asset_id: u32) -> bool {
        TEST_CREATED.with(|c| c.borrow().contains(&asset_id))
    }

    fn create(asset_id: u32, _creator: &u64, _min_balance: u128) -> DispatchResult {
        TEST_CREATED.with(|c| { c.borrow_mut().insert(asset_id); });
        Ok(())
    }
}

parameter_types! {
    pub const TreasuryAccount: u64 = 99;
    pub const VoteSessionPrice: u128 = 100;
    pub const MaxOptions: u32 = 20;
    pub const MaxNameLen: u32 = 100;
    pub const MaxOptionLen: u32 = 200;
    pub const UnionDeposit: u128 = 1_000; // small for tests
    pub const MinUnionMembers: u32 = 5;
    pub const VotePalletId: PalletId = PalletId(*b"py/vote!");
}

impl pallet_voting::Config for Test {
    type WeightInfo = ();
    type AssetManager = TestAssetManager;
    type NativeCurrency = Balances;
    type TreasuryAccount = TreasuryAccount;
    type AdminOrigin = frame_system::EnsureRoot<u64>;
    type VoteSessionPrice = VoteSessionPrice;
    type MaxOptions = MaxOptions;
    type MaxNameLen = MaxNameLen;
    type MaxOptionLen = MaxOptionLen;
    type UnionDeposit = UnionDeposit;
    type MinUnionMembers = MinUnionMembers;
    type PalletId = VotePalletId;
    type KycChecker = MockKycChecker;
}

pub type TestName = crate::NameVec;
pub type TestOption = crate::OptionVec;
pub type TestOptions = crate::ElectionOptions;
pub type TestRecipients = crate::RecipientsVec<u64>;
pub type TestAddress = crate::AddressVec;
pub type TestSector = crate::SectorVec;
pub type TestUri = crate::UriVec;

pub fn bv_name(s: &str) -> TestName {
    let bytes = s.as_bytes();
    let len = bytes.len().min(100);
    TestName::try_from(bytes[..len].to_vec()).unwrap()
}

pub fn bv_option(s: &str) -> TestOption {
    let bytes = s.as_bytes();
    let len = bytes.len().min(200);
    TestOption::try_from(bytes[..len].to_vec()).unwrap()
}

pub fn bv_address(s: &str) -> TestAddress {
    let bytes = s.as_bytes();
    let len = bytes.len().min(200);
    TestAddress::try_from(bytes[..len].to_vec()).unwrap()
}

pub fn bv_sector(s: &str) -> TestSector {
    let bytes = s.as_bytes();
    let len = bytes.len().min(100);
    TestSector::try_from(bytes[..len].to_vec()).unwrap()
}

pub fn bv_uri(s: &str) -> TestUri {
    let bytes = s.as_bytes();
    let len = bytes.len().min(256);
    TestUri::try_from(bytes[..len].to_vec()).unwrap()
}

pub fn new_test_ext() -> sp_io::TestExternalities {
    TEST_ASSETS.with(|a| a.borrow_mut().clear());
    TEST_SUPPLIES.with(|s| s.borrow_mut().clear());
    TEST_CREATED.with(|c| c.borrow_mut().clear());
    let t = frame_system::GenesisConfig::<Test>::default().build_storage().unwrap();
    let mut ext = sp_io::TestExternalities::new(t);
    ext.execute_with(|| {
        System::set_block_number(1);
        let _ = Balances::mint_into(&1, 10_000_000);
        let _ = Balances::mint_into(&2, 10_000_000);
        let _ = Balances::mint_into(&3, 10_000_000);
    });
    ext
}
