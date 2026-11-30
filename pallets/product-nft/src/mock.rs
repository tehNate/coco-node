use crate as pallet_product_nft;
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
        ProductNft: pallet_product_nft,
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

pub struct MockKyc;
impl pallet_product_nft::pallet::KycInterface<u64> for MockKyc {
    fn is_kyc_approved(address: &u64) -> bool {
        // Accounts 1-10 are KYC approved
        *address >= 1 && *address <= 10
    }
}

parameter_types! {
    pub const MaxNameLength: u32 = 50;
    pub const MaxStringLength: u32 = 100;
    pub const MaxCompanies: u32 = 100;
    pub const MaxCustodyHistory: u32 = 50;
    pub const MaxPortfolioSize: u32 = 100;
    pub const MaxClaimDescriptionLength: u32 = 500;
    pub const TreasuryAccountValue: u64 = 99;
}

impl pallet_product_nft::Config for Test {
    type RuntimeEvent = RuntimeEvent;
    type Balance = u128;
    type KycProvider = MockKyc;
    type MaxNameLength = MaxNameLength;
    type MaxStringLength = MaxStringLength;
    type MaxCompanies = MaxCompanies;
    type MaxCustodyHistory = MaxCustodyHistory;
    type MaxPortfolioSize = MaxPortfolioSize;
    type MaxClaimDescriptionLength = MaxClaimDescriptionLength;
    type NativeCurrency = Balances;
    type TreasuryAccount = TreasuryAccountValue;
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
        Balances::make_free_balance_be(&99, 1_000_000_000_000_000_000_000u128);
    });
    ext
}

pub fn alice() -> u64 { 1 }
pub fn bob() -> u64 { 2 }
pub fn charlie() -> u64 { 3 }
pub fn dave() -> u64 { 4 }
pub fn non_kyc() -> u64 { 99 }
