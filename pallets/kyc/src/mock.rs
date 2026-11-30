use crate as pallet_kyc;
use frame_support::{derive_impl, traits::ConstU32};
use sp_runtime::BuildStorage;

type Block = frame_system::mocking::MockBlock<Test>;

frame_support::construct_runtime!(
    pub enum Test {
        System: frame_system,
        Kyc: pallet_kyc,
    }
);

#[derive_impl(frame_system::config_preludes::TestDefaultConfig)]
impl frame_system::Config for Test {
    type Block = Block;
}

impl pallet_kyc::Config for Test {
    type RuntimeEvent = RuntimeEvent;
    type ProviderAuthority = frame_system::EnsureRoot<Self::AccountId>;
    type MaxProviders = ConstU32<10>;
    type MaxApprovedAddresses = ConstU32<100>;
    type WeightInfo = ();
}

pub fn new_test_ext() -> sp_io::TestExternalities {
    let t = frame_system::GenesisConfig::<Test>::default()
        .build_storage()
        .unwrap();
    t.into()
}
