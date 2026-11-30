use crate as pallet_analysis;
use frame_support::{
    derive_impl, parameter_types,
    traits::{ConstU16, ConstU32, ConstU64, ConstU128},
};
use sp_core::H256;
use sp_runtime::{
    traits::{BlakeTwo256, IdentityLookup},
    BuildStorage,
};

type Block = frame_system::mocking::MockBlock<Test>;
type AccountId = u64;

frame_support::construct_runtime!(
    pub enum Test {
        System: frame_system,
        Balances: pallet_balances,
        CoCoXAnalysis: pallet_analysis,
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
    type AccountId = AccountId;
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

parameter_types! {
    pub const MaxEntities: u32 = 100;
    pub const MaxMovements: u32 = 1000;
    pub const SubTokenLifetime: u32 = 1000;
    pub const MaxColumns: u32 = 10;
    pub const MaxChunks: u32 = 100;
    pub const MaxInputs: u32 = 8;
    pub const MaxSteps: u32 = 16;
    pub const MaxScriptLen: u32 = 1024;
    pub const MaxNameLen: u32 = 32;
    pub const StepDispatchInterval: u32 = 1;
}

impl pallet_analysis::Config for Test {
    type RuntimeEvent = RuntimeEvent;
    type Currency = Balances;
    type Assets = ();
    type MaxEntitiesPerWorker = MaxEntities;
    type MaxMovementsPerSubtoken = MaxMovements;
    type SubTokenLifetime = SubTokenLifetime;
    type MaxColumns = MaxColumns;
    type MaxChunks = MaxChunks;
    type MaxInputs = MaxInputs;
    type MaxSteps = MaxSteps;
    type MaxScriptLen = MaxScriptLen;
    type MaxNameLen = MaxNameLen;
    type StepDispatchInterval = StepDispatchInterval;
    type WeightInfo = ();
}

use crate::AssetsProvider;
impl AssetsProvider<AccountId, u32, u128> for () {
    fn create(_a: u32, _admin: &AccountId, _min: u128) -> sp_runtime::DispatchResult { Ok(()) }
    fn mint_into(_a: u32, _d: &AccountId, _amt: u128) -> sp_runtime::DispatchResult { Ok(()) }
    fn burn_from(_a: u32, _s: &AccountId, _amt: u128) -> sp_runtime::DispatchResult { Ok(()) }
    fn transfer(_a: u32, _f: &AccountId, _t: &AccountId, _amt: u128) -> sp_runtime::DispatchResult { Ok(()) }
}

pub fn new_test_ext() -> sp_io::TestExternalities {
    let t = frame_system::GenesisConfig::<Test>::default().build_storage().unwrap();
    let mut ext = sp_io::TestExternalities::new(t);
    ext.execute_with(|| System::set_block_number(1));
    ext
}
