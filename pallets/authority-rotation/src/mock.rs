use crate as pallet_authority_rotation;
use frame_support::{
    derive_impl,
    traits::{ConstBool, ConstU32, ConstU64},
};
use sp_runtime::BuildStorage;

pub type AccountId = u64;
pub type AuraId = sp_consensus_aura::sr25519::AuthorityId;
pub type GrandpaId = sp_consensus_grandpa::AuthorityId;

type Block = frame_system::mocking::MockBlock<Test>;

frame_support::construct_runtime!(
    pub enum Test {
        System: frame_system,
        Timestamp: pallet_timestamp,
        Aura: pallet_aura,
        Grandpa: pallet_grandpa,
        AuthorityRotation: pallet_authority_rotation,
    }
);

#[derive_impl(frame_system::config_preludes::TestDefaultConfig)]
impl frame_system::Config for Test {
    type Block = Block;
}

impl pallet_timestamp::Config for Test {
    type Moment = u64;
    type OnTimestampSet = Aura;
    type MinimumPeriod = ConstU64<3000>;
    type WeightInfo = ();
}

impl pallet_aura::Config for Test {
    type AuthorityId = AuraId;
    type DisabledValidators = ();
    type MaxAuthorities = ConstU32<32>;
    type AllowMultipleBlocksPerSlot = ConstBool<false>;
    type SlotDuration = ConstU64<6000>;
}

impl pallet_grandpa::Config for Test {
    type RuntimeEvent = RuntimeEvent;
    type WeightInfo = ();
    type MaxAuthorities = ConstU32<32>;
    type MaxNominators = ConstU32<0>;
    type MaxSetIdSessionEntries = ConstU64<0>;
    type KeyOwnerProof = sp_core::Void;
    type EquivocationReportSystem = ();
}

impl pallet_authority_rotation::Config for Test {
    type MaxApprovers = ConstU32<16>;
    type MaxProposals = ConstU32<64>;
    type MinDelay = ConstU64<60>;
    type MaxDelay = ConstU64<432_000>;
    type MaxProposalAge = ConstU64<432_000>;
    type GrandpaChangeDelay = ConstU64<10>;
}

pub fn new_test_ext() -> sp_io::TestExternalities {
    let t = frame_system::GenesisConfig::<Test>::default()
        .build_storage()
        .unwrap();
    let mut ext = sp_io::TestExternalities::new(t);
    ext.execute_with(|| System::set_block_number(1_u64));
    ext
}

pub fn aura(n: u8) -> AuraId {
    sp_core::sr25519::Public::from_raw([n; 32]).into()
}

pub fn grandpa(n: u8) -> GrandpaId {
    sp_core::ed25519::Public::from_raw([n; 32]).into()
}
