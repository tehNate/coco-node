use crate as pallet_micro_finance;
use frame_support::{
    derive_impl,
    parameter_types,
    traits::{ConstU128, ConstU16, ConstU32, ConstU64, Currency},
};
use sp_core::H256;
use sp_runtime::{
    traits::{BlakeTwo256, IdentityLookup},
    BuildStorage,
};

type Block = frame_system::mocking::MockBlock<Test>;

frame_support::construct_runtime!(
    pub enum Test {
        System: frame_system,
        Balances: pallet_balances,
        MicroFinance: pallet_micro_finance,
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

pub struct MockDrm;
impl pallet_micro_finance::pallet::DrmInterface<u64> for MockDrm {
    fn lock_product_for_non_payment(_product_id: u128) -> sp_runtime::DispatchResult {
        Ok(())
    }
    fn unlock_product(_product_id: u128) -> sp_runtime::DispatchResult {
        Ok(())
    }
    fn repossess_product(_product_id: u128, _to: u64) -> sp_runtime::DispatchResult {
        Ok(())
    }
    fn is_drm_enabled(_product_id: &u128) -> bool {
        true
    }
    fn is_product_owner(_product_id: &u128, _who: &u64) -> bool {
        true
    }
}

parameter_types! {
    pub const MaxPaymentHistory: u32 = 50;
    pub const MaxSubscriptionProducts: u32 = 100;
    pub const MaxLoanProducts: u32 = 100;
    pub const MaxLeaseProducts: u32 = 100;
}

impl pallet_micro_finance::Config for Test {
    type RuntimeEvent = RuntimeEvent;
    type Balance = u128;
    type DrmProvider = MockDrm;
    type NativeCurrency = Balances;
    type MaxPaymentHistory = MaxPaymentHistory;
    type MaxSubscriptionProducts = MaxSubscriptionProducts;
    type MaxLoanProducts = MaxLoanProducts;
    type MaxLeaseProducts = MaxLeaseProducts;
}

pub fn new_test_ext() -> sp_io::TestExternalities {
    let t = frame_system::GenesisConfig::<Test>::default()
        .build_storage()
        .unwrap();
    let mut ext = sp_io::TestExternalities::new(t);
    ext.execute_with(|| {
        System::set_block_number(1);
        for i in 1..=10 {
            Balances::make_free_balance_be(&i, 1_000_000_000_000_000_000_000u128);
        }
    });
    ext
}

pub fn alice() -> u64 { 1 }
pub fn bob() -> u64 { 2 }
pub fn charlie() -> u64 { 3 }
