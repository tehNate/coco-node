use crate as pallet_rewards;
use core::cell::RefCell;
use frame_support::{derive_impl, traits::{ConstU128, ConstU32, ConstU64}};
use sp_runtime::BuildStorage;

thread_local! {
    pub static KYC_APPROVED: RefCell<bool> = RefCell::new(true);
}

pub struct MockKycApproved;
impl MockKycApproved {
    pub fn set(val: bool) {
        KYC_APPROVED.with(|v| *v.borrow_mut() = val);
    }
}

type Block = frame_system::mocking::MockBlock<Test>;
type Balance = u128;

frame_support::construct_runtime!(
    pub enum Test {
        System: frame_system,
        Balances: pallet_balances,
        Assets: pallet_assets,
        Rewards: pallet_rewards,
    }
);

pub struct KycProvider;
impl pallet_rewards::KycProvider<u64> for KycProvider {
    fn is_kyc_approved(_address: &u64) -> bool {
        KYC_APPROVED.with(|v| *v.borrow())
    }
}

#[derive_impl(frame_system::config_preludes::TestDefaultConfig)]
impl frame_system::Config for Test {
    type Block = Block;
    type AccountData = pallet_balances::AccountData<Balance>;
}

impl pallet_balances::Config for Test {
    type MaxLocks = ConstU32<50>;
    type Balance = Balance;
    type RuntimeEvent = RuntimeEvent;
    type RuntimeHoldReason = ();
    type RuntimeFreezeReason = ();
    type DustRemoval = ();
    type ExistentialDeposit = ConstU128<1>;
    type AccountStore = System;
    type WeightInfo = ();
    type MaxReserves = ConstU32<50>;
    type ReserveIdentifier = [u8; 8];
    type FreezeIdentifier = ();
    type MaxFreezes = ConstU32<1>;
    type DoneSlashHandler = ();
}

impl pallet_assets::Config for Test {
    type RuntimeEvent = RuntimeEvent;
    type Balance = Balance;
    type AssetId = u32;
    type AssetIdParameter = u32;
    type Currency = Balances;
    type CreateOrigin = frame_system::EnsureSigned<Self::AccountId>;
    type ForceOrigin = frame_system::EnsureRoot<Self::AccountId>;
    type AssetDeposit = ConstU128<0>;
    type AssetAccountDeposit = ConstU128<0>;
    type MetadataDepositBase = ConstU128<0>;
    type MetadataDepositPerByte = ConstU128<0>;
    type ApprovalDeposit = ConstU128<0>;
    type StringLimit = ConstU32<50>;
    type Freezer = ();
    type Holder = ();
    type ReserveData = ();
    type Extra = ();
    type CallbackHandle = ();
    type WeightInfo = ();
    type RemoveItemsLimit = ConstU32<1000>;
}

impl pallet_rewards::Config for Test {
    type RuntimeEvent = RuntimeEvent;
    type RewardCurrency = Assets;
    type StakingCurrency = Assets;
    type AssetId = u32;
    type Balance = Balance;
    type ManagerAuthority = frame_system::EnsureRoot<Self::AccountId>;
    type KycProvider = KycProvider;
    type MaxManagers = ConstU32<10>;
    type MaxStakers = ConstU32<100>;
    type DefaultDistributionInterval = ConstU64<100>;
    type WeightInfo = ();
}

pub fn new_test_ext() -> sp_io::TestExternalities {
    let t = frame_system::GenesisConfig::<Test>::default()
        .build_storage()
        .unwrap();
    t.into()
}
