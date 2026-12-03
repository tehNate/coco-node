#![recursion_limit = "512"]
#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(not(feature = "std"))]
extern crate alloc;

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec, format};

// WASM binary is included via a separate wasm_binary module for re-export
#[cfg(feature = "std")]
mod wasm_binary {
    include!(concat!(env!("OUT_DIR"), "/wasm_binary.rs"));
}
#[cfg(feature = "std")]
pub use wasm_binary::*;

#[cfg(feature = "std")]
pub mod genesis_config_presets;
mod sanctions_filter;

use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use frame_support::{
    derive_impl,
    dispatch::DispatchClass,
    genesis_builder_helper::{build_state, get_preset},
    parameter_types,
    traits::{ConstBool, ConstU32, ConstU64, ConstU8, ConstU128, TransformOrigin, VariantCount},
    weights::{
        constants::{BlockExecutionWeight, ExtrinsicBaseWeight, RocksDbWeight, WEIGHT_REF_TIME_PER_SECOND},
        Weight, ConstantMultiplier,
    },
    BoundedVec, PalletId,
};
use frame_support::traits::tokens::{
    fungibles::{Mutate, Inspect},
    Fortitude, Precision, Preservation,
};
use frame_system::limits::{BlockLength, BlockWeights};
use pallet_grandpa::AuthorityId as GrandpaId;
use sp_api::impl_runtime_apis;
use sp_consensus_aura::sr25519::AuthorityId as AuraId;
use sp_core::{crypto::KeyTypeId, OpaqueMetadata, H256};
use sp_runtime::{
    create_runtime_str, generic, impl_opaque_keys,
    traits::{AccountIdConversion, BlakeTwo256, Block as BlockT, IdentifyAccount, NumberFor, One, Verify},
    transaction_validity::{TransactionSource, TransactionValidity},
    ApplyExtrinsicResult, MultiSignature,
};
use sp_std::prelude::*;
use sp_version::RuntimeVersion;

#[cfg(feature = "std")]
use sp_version::NativeVersion;

// A few exports that help ease life for downstream crates.
pub use frame_support::{
    construct_runtime,
    traits::StorageInfoTrait,
    StorageValue,
};
pub use frame_system::Call as SystemCall;
pub use pallet_balances::Call as BalancesCall;
pub use pallet_timestamp::Call as TimestampCall;
use sp_runtime::{Perbill, Permill};

#[cfg(any(feature = "std", test))]
pub use sp_runtime::BuildStorage;

/// Import the KYC pallet.
pub use pallet_kyc;
pub use pallet_rewards;
pub use pallet_product_nft;
pub use pallet_micro_finance;
pub use pallet_bridge;
pub use pallet_authority_rotation;
pub use pallet_sanctions;
pub use pallet_rental;
pub use pallet_swap;
pub use pallet_oracle;
pub use pallet_supply_chain;
pub use pallet_loyalty;
pub use pallet_dispute;
pub use pallet_voting;
pub use pallet_shielded_coin;
pub use pallet_analysis;



/// pallet-contracts & chain_extension REMOVED for beta build.
/// polkadot-stable2407 → staging-xcm → environmental 1.1.4 → broken on Rust 1.95.
/// TODO: Upgrade SDK to re-enable.

/// An index to a block.
pub type BlockNumber = u32;

/// Alias to 512-bit hash when used in the context of a signature on the chain.
pub type Signature = MultiSignature;

/// Some way of identifying an account on the chain.
pub type AccountId = <<Signature as Verify>::Signer as IdentifyAccount>::AccountId;

/// The address format for describing accounts.
pub type Address = sp_runtime::MultiAddress<AccountId, ()>;

/// Block header type as expected by this runtime.
pub type Header = generic::Header<BlockNumber, BlakeTwo256>;

/// Balance of an account.
pub type Balance = u128;

/// Index of a transaction in the chain.
pub type Nonce = u32;

/// A hash of some data used by the chain.
pub type Hash = sp_core::H256;

/// The hashing algorithm used by the chain.
pub type Hashing = BlakeTwo256;

/// The TransactionExtension to the basic transaction logic.
pub type SignedExtra = (
    frame_system::CheckNonZeroSender<Runtime>,
    frame_system::CheckSpecVersion<Runtime>,
    frame_system::CheckTxVersion<Runtime>,
    frame_system::CheckGenesis<Runtime>,
    frame_system::CheckEra<Runtime>,
    frame_system::CheckNonce<Runtime>,
    frame_system::CheckWeight<Runtime>,
    sp_runtime::traits::transaction_extension::AsTransactionExtension<sanctions_filter::SanctionsCheck<Runtime>>,
    pallet_transaction_payment::ChargeTransactionPayment<Runtime>,
);

/// Unchecked extrinsic type as expected by this runtime.
pub type UncheckedExtrinsic =
    generic::UncheckedExtrinsic<Address, RuntimeCall, Signature, SignedExtra>;

/// The payload being signed in transactions.
pub type SignedPayload = generic::SignedPayload<RuntimeCall, SignedExtra>;

/// Block type as expected by this runtime.
pub type Block = generic::Block<Header, UncheckedExtrinsic>;

/// A Block signed with a Justification
pub type SignedBlock = generic::SignedBlock<Block>;

/// BlockId type as expected by this runtime.
pub type BlockId = generic::BlockId<Block>;

/// The `TransactionExtension` to the basic transaction logic.
pub type TxExtension = (
    frame_system::CheckNonZeroSender<Runtime>,
    frame_system::CheckSpecVersion<Runtime>,
    frame_system::CheckTxVersion<Runtime>,
    frame_system::CheckGenesis<Runtime>,
    frame_system::CheckEra<Runtime>,
    frame_system::CheckNonce<Runtime>,
    frame_system::CheckWeight<Runtime>,
    sp_runtime::traits::transaction_extension::AsTransactionExtension<sanctions_filter::SanctionsCheck<Runtime>>,
    pallet_transaction_payment::ChargeTransactionPayment<Runtime>,
);

/// Executive: handles dispatch to the various modules.
pub type Executive = frame_executive::Executive<
    Runtime,
    Block,
    frame_system::ChainContext<Runtime>,
    Runtime,
    AllPalletsWithSystem,
>;

/// Opaque types. These are used by the CLI to instantiate machinery that don't need to know
/// the specifics of the runtime. They can then be made to be agnostic over specific formats
/// of data like extrinsics, allowing for them to continue syncing the network through upgrades
/// to even the core data structures.
pub mod opaque {
    use super::*;

    pub use sp_runtime::OpaqueExtrinsic as UncheckedExtrinsic;

    /// Opaque block header type.
    pub type Header = generic::Header<BlockNumber, BlakeTwo256>;
    /// Opaque block type.
    pub type Block = generic::Block<Header, UncheckedExtrinsic>;
    /// Opaque block identifier type.
    pub type BlockId = generic::BlockId<Block>;
    /// Opaque block hash type.
    pub type Hash = sp_core::H256;

    impl_opaque_keys! {
        pub struct SessionKeys {
            pub aura: Aura,
            pub grandpa: Grandpa,
        }
    }
}

// To learn more about runtime versioning, see:
// https://docs.substrate.io/main-docs/build/upgrade#runtime-versioning
#[sp_version::runtime_version]
pub const VERSION: RuntimeVersion = RuntimeVersion {
    spec_name: create_runtime_str!("coco-substrate"),
    impl_name: create_runtime_str!("coco-substrate"),
    authoring_version: 1,
    // The version of the runtime specification. A full node will not attempt to use its native
    //   runtime in substitute for the on-chain Wasm runtime unless all of `spec_name`,
    //   `spec_version`, and `authoring_version` are the same between Wasm and native.
    // This value is set to 100 to notify Polkadot-JS App (wss://polkadot.js.org/apps) to use
    //   the compatible custom types.
    spec_version: 112,
    impl_version: 1,
    apis: RUNTIME_API_VERSIONS,
    transaction_version: 1,
    system_version: 1,
};

mod block_times {
    use super::BlockNumber;
    /// This determines the average expected block time that we are targeting.
    /// Blocks will be produced at a minimum duration defined by `SLOT_DURATION`.
    /// `SLOT_DURATION` is picked up by `pallet_timestamp` which is in turn picked
    /// up by `pallet_aura` to implement `fn slot_duration()`.
    ///
    /// Change this to adjust the block time.
    pub const MILLI_SECS_PER_BLOCK: u64 = 3000;

    // NOTE: Currently it is not possible to change the slot duration after the chain has started.
    //       Attempting to do so will brick block production.
    pub const SLOT_DURATION: u64 = MILLI_SECS_PER_BLOCK;

    // Time is measured by number of blocks.
    pub const MINUTES: BlockNumber = 60_000 / (MILLI_SECS_PER_BLOCK as BlockNumber);
    pub const HOURS: BlockNumber = MINUTES * 60;
    pub const DAYS: BlockNumber = HOURS * 24;
}

// Time is measured by number of blocks.
pub const MINUTES: BlockNumber = 60_000 / (block_times::MILLI_SECS_PER_BLOCK as BlockNumber);
pub const HOURS: BlockNumber = MINUTES * 60;
pub const DAYS: BlockNumber = HOURS * 24;

/// The version information used to identify this runtime when compiled natively.
#[cfg(feature = "std")]
pub fn native_version() -> NativeVersion {
    NativeVersion {
        runtime_version: VERSION,
        can_author_with: Default::default(),
    }
}

/// We assume that ~5% of the block weight is consumed by `on_initialize` handlers. This is
/// used to limit the maximal weight of a single extrinsic.
const AVERAGE_ON_INITIALIZE_RATIO: Perbill = Perbill::from_percent(5);

/// We allow `Normal` extrinsics to fill up the block up to 75%, the rest can be used by
/// `Operational` extrinsics.
const NORMAL_DISPATCH_RATIO: Perbill = Perbill::from_percent(75);

/// We allow for 5 seconds of compute with a 6 second average block time.
/// Set to 5s to accommodate large extrinsics like setCode (~3MB WASM blob).
const MAXIMUM_BLOCK_WEIGHT: Weight = Weight::from_parts(
    5u64 * WEIGHT_REF_TIME_PER_SECOND,
    5 * 1024 * 1024,
);

parameter_types! {
    pub const Version: RuntimeVersion = VERSION;

    // This part is copied from Substrate's `bin/node/runtime/src/lib.rs`.
    //  The `RuntimeBlockLength` and `RuntimeBlockWeights` exist here because the
    // `DeletionWeightLimit` and `DeletionQueueDepth` depend on those to parameterize
    // the lazy contract deletion.
    pub RuntimeBlockLength: BlockLength =
        BlockLength::max_with_normal_ratio(5 * 1024 * 1024, NORMAL_DISPATCH_RATIO);
    pub RuntimeBlockWeights: BlockWeights = BlockWeights::builder()
        .base_block(BlockExecutionWeight::get())
        .for_class(DispatchClass::all(), |weights| {
            weights.base_extrinsic = ExtrinsicBaseWeight::get();
        })
        .for_class(DispatchClass::Normal, |weights| {
            weights.max_total = Some(NORMAL_DISPATCH_RATIO * MAXIMUM_BLOCK_WEIGHT);
        })
        .for_class(DispatchClass::Operational, |weights| {
            weights.max_total = Some(MAXIMUM_BLOCK_WEIGHT);
            // Operational transactions have some extra reserved space, so that they
            // are included even if block reached `MAXIMUM_BLOCK_WEIGHT`.
            weights.reserved = Some(
                MAXIMUM_BLOCK_WEIGHT - NORMAL_DISPATCH_RATIO * MAXIMUM_BLOCK_WEIGHT
            );
        })
        .avg_block_initialization(AVERAGE_ON_INITIALIZE_RATIO)
        .build_or_panic();
    pub const SS58Prefix: u16 = 42;
}

// Configure FRAME pallets to include in runtime.

#[derive_impl(frame_system::config_preludes::SolochainDefaultConfig as frame_system::DefaultConfig)]
impl frame_system::Config for Runtime {
    /// The identifier used to distinguish between accounts.
    type AccountId = AccountId;
    /// The aggregated dispatch type that is available for extrinsics.
    type RuntimeCall = RuntimeCall;
    /// The lookup mechanism to get account ID from whatever is passed in dispatchers.
    type Lookup = sp_runtime::traits::AccountIdLookup<AccountId, ()>;
    /// The index type for storing how many extrinsics an account has signed.
    type Nonce = Nonce;
    /// The type for hashing blocks and tries.
    type Hash = Hash;
    /// The hashing algorithm used.
    type Hashing = Hashing;
    /// The block type.
    type Block = Block;
    /// The ubiquitous event type.
    type RuntimeEvent = RuntimeEvent;
    /// The ubiquitous origin type.
    type RuntimeOrigin = RuntimeOrigin;
    /// Maximum number of block number to block hash mappings to keep (oldest pruned first).
    type BlockHashCount = ConstU32<2400>;
    /// Runtime version.
    type Version = Version;
    /// Converts a module to an index of this module in the runtime.
    type PalletInfo = PalletInfo;
    /// The data to be stored in an account.
    type AccountData = pallet_balances::AccountData<Balance>;
    /// What to do if a new account is created.
    type OnNewAccount = ();
    /// What to do if an account is fully reaped from the system.
    type OnKilledAccount = ();
    /// The weight of database operations that the runtime can invoke.
    type DbWeight = RocksDbWeight;
    /// The basic call filter to use in dispatchable.
    type BaseCallFilter = sanctions_filter::SanctionsCallFilter;
    /// Weight information for the extrinsics of this pallet.
    type SystemWeightInfo = ();
    /// Block & extrinsics weights: base values and limits.
    type BlockWeights = RuntimeBlockWeights;
    /// The maximum length of a block (in bytes).
    type BlockLength = RuntimeBlockLength;
    /// This is used as an identifier of the chain. 42 is the generic substrate prefix.
    type SS58Prefix = SS58Prefix;
    /// The action to take on a Runtime Upgrade
    type OnSetCode = ();
    /// The maximum number of consumers allowed on a single account.
    type MaxConsumers = ConstU32<16>;
}

impl pallet_aura::Config for Runtime {
    type AuthorityId = AuraId;
    type DisabledValidators = ();
    type MaxAuthorities = ConstU32<32>;
    type AllowMultipleBlocksPerSlot = ConstBool<false>;
    type SlotDuration = pallet_aura::MinimumPeriodTimesTwo<Runtime>;
}

impl pallet_grandpa::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type WeightInfo = ();
    type MaxAuthorities = ConstU32<32>;
    type MaxNominators = ConstU32<0>;
    type MaxSetIdSessionEntries = ConstU64<0>;
    type KeyOwnerProof = sp_core::Void;
    type EquivocationReportSystem = ();
}

impl pallet_timestamp::Config for Runtime {
    /// A timestamp: milliseconds since the unix epoch.
    type Moment = u64;
    type OnTimestampSet = Aura;
    type MinimumPeriod = ConstU64<{ block_times::SLOT_DURATION / 2 }>;
    type WeightInfo = ();
}

/// Existential deposit.
pub const EXISTENTIAL_DEPOSIT: u128 = 500;

impl pallet_balances::Config for Runtime {
    type MaxLocks = ConstU32<50>;
    type Balance = Balance;
    type RuntimeEvent = RuntimeEvent;
    type RuntimeHoldReason = RuntimeHoldReason;
    type RuntimeFreezeReason = RuntimeFreezeReason;
    type DustRemoval = ();
    type ExistentialDeposit = ConstU128<EXISTENTIAL_DEPOSIT>;
    type AccountStore = System;
    type WeightInfo = pallet_balances::weights::SubstrateWeight<Runtime>;
    type MaxReserves = ConstU32<50>;
    type ReserveIdentifier = [u8; 8];
    type FreezeIdentifier = RuntimeFreezeReason;
    type MaxFreezes = ConstU32<10>;
    type DoneSlashHandler = ();
}

parameter_types! {
    pub const TransactionByteFee: Balance = 1;
    pub const OperationalFeeMultiplier: u8 = 5;
}

impl pallet_transaction_payment::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type OnChargeTransaction = pallet_transaction_payment::FungibleAdapter<Balances, ()>;
    type WeightToFee = ConstantMultiplier<Balance, TransactionByteFee>;
    type LengthToFee = ConstantMultiplier<Balance, TransactionByteFee>;
    type FeeMultiplierUpdate = ();
    type OperationalFeeMultiplier = OperationalFeeMultiplier;
    type WeightInfo = ();
}

impl pallet_sudo::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type RuntimeCall = RuntimeCall;
    type WeightInfo = pallet_sudo::weights::SubstrateWeight<Runtime>;
}

parameter_types! {
    pub const AssetDeposit: Balance = 100 * (COCO as u128);
    pub const ApprovalDeposit: Balance = COCO as u128;
    pub const StringLimit: u32 = 50;
    pub const MetadataDepositBase: Balance = 10 * (COCO as u128);
    pub const MetadataDepositPerByte: Balance = COCO as u128;
    pub const AssetsPalletId: PalletId = PalletId(*b"py/assts");
}

impl pallet_assets::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type Balance = Balance;
    type AssetId = u32;
    type AssetIdParameter = codec::Compact<u32>;
    type Currency = Balances;
    type CreateOrigin = frame_system::EnsureSigned<AccountId>;
    type ForceOrigin = frame_system::EnsureRoot<AccountId>;
    type AssetDeposit = AssetDeposit;
    type AssetAccountDeposit = ConstU128<{ COCO as u128 }>;
    type MetadataDepositBase = MetadataDepositBase;
    type MetadataDepositPerByte = MetadataDepositPerByte;
    type ApprovalDeposit = ApprovalDeposit;
    type StringLimit = StringLimit;
    type Freezer = ();
    type Holder = ();
    type ReserveData = ();
    type Extra = ();
    type CallbackHandle = ();
    type WeightInfo = pallet_assets::weights::SubstrateWeight<Runtime>;
    type RemoveItemsLimit = ConstU32<1000>;
    #[cfg(feature = "runtime-benchmarks")]
    type BenchmarkHelper = ();
}

/// CoCo unit helper - 1 COCO = 10^12 plancks
pub const COCO: u128 = 1_000_000_000_000;

// KYC Pallet Configuration
parameter_types! {
    pub const MaxKycProviders: u32 = 100;
    pub const MaxApprovedAddresses: u32 = 100_000;
}

impl pallet_kyc::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type ProviderAuthority = frame_system::EnsureRoot<AccountId>;
    type MaxProviders = MaxKycProviders;
    type MaxApprovedAddresses = MaxApprovedAddresses;
    type WeightInfo = ();
}

// Rewards Pallet Configuration  
parameter_types! {
    pub const MaxTreasuryManagers: u32 = 10;
    pub const MaxStakers: u32 = 100_000;
    pub const DefaultDistributionInterval: BlockNumber = DAYS * 30; // 30 days
}

impl pallet_rewards::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type RewardCurrency = Assets;
    type StakingCurrency = Assets;
    type AssetId = u32;
    type Balance = Balance;
    type ManagerAuthority = frame_system::EnsureRoot<AccountId>;
    type KycProvider = KycProviderWrapper;
    type MaxManagers = MaxTreasuryManagers;
    type MaxStakers = MaxStakers;
    type DefaultDistributionInterval = DefaultDistributionInterval;
    type WeightInfo = ();
}

// KycProvider wrapper to satisfy orphan rules
pub struct KycProviderWrapper;
impl pallet_rewards::KycProvider<AccountId> for KycProviderWrapper {
    fn is_kyc_approved(address: &AccountId) -> bool {
        Kyc::is_kyc_approved(address)
    }
}

impl pallet_product_nft::pallet::KycInterface<AccountId> for KycProviderWrapper {
    fn is_kyc_approved(address: &AccountId) -> bool {
        Kyc::is_kyc_approved(address)
    }
}

impl pallet_voting::KycCheck<AccountId> for KycProviderWrapper {
    fn is_kyc_approved(address: &AccountId) -> bool {
        Kyc::is_kyc_approved(address)
    }
}

// Product NFT Pallet Configuration
parameter_types! {
    pub const MaxNameLength: u32 = 50;
    pub const MaxStringLength: u32 = 100;
    pub const MaxCompanies: u32 = 1000;
    pub const MaxCustodyHistory: u32 = 100;
    pub const MaxPortfolioSize: u32 = 1000;
    pub const MaxClaimDescriptionLength: u32 = 500;
}

pub struct TreasuryAccountValue;
impl frame_support::traits::Get<AccountId> for TreasuryAccountValue {
    fn get() -> AccountId {
        get_account_id_from_public_key([
            0xd4, 0x35, 0x93, 0xc7, 0x15, 0xfd, 0xd3, 0x1c,
            0x61, 0x14, 0x1a, 0xbd, 0x04, 0xa9, 0x9f, 0xd6,
            0x82, 0x2c, 0x85, 0x58, 0x85, 0x4c, 0xcd, 0xe3,
            0x9a, 0x56, 0x84, 0xe7, 0xa5, 0x6d, 0xa2, 0x7d,
        ])
    }
}

impl pallet_product_nft::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type Balance = Balance;
    type KycProvider = KycProviderWrapper;
    type MaxNameLength = MaxNameLength;
    type MaxStringLength = MaxStringLength;
    type MaxCompanies = MaxCompanies;
    type MaxCustodyHistory = MaxCustodyHistory;
    type MaxPortfolioSize = MaxPortfolioSize;
    type MaxClaimDescriptionLength = MaxClaimDescriptionLength;
    type NativeCurrency = Balances;
    type TreasuryAccount = TreasuryAccountValue;
}

// DrmInterface implementation for Rental pallet
impl pallet_rental::pallet::DrmInterface<AccountId> for Runtime {
    fn lock_product_for_non_payment(product_id: u128) -> sp_runtime::DispatchResult {
        ProductNft::internal_lock_product_for_non_payment(product_id)
    }
    fn unlock_product(product_id: u128) -> sp_runtime::DispatchResult {
        ProductNft::internal_unlock_product(product_id)
    }
    fn is_drm_enabled(product_id: &u128) -> bool {
        ProductNft::internal_is_drm_enabled(product_id)
    }
    fn is_product_owner(product_id: &u128, who: &AccountId) -> bool {
        ProductNft::internal_is_product_owner(product_id, who)
    }
}

// DrmInterface implementation for Micro-Finance pallet
impl pallet_micro_finance::pallet::DrmInterface<AccountId> for Runtime {
    fn lock_product_for_non_payment(product_id: u128) -> sp_runtime::DispatchResult {
        ProductNft::internal_lock_product_for_non_payment(product_id)
    }

    fn unlock_product(product_id: u128) -> sp_runtime::DispatchResult {
        ProductNft::internal_unlock_product(product_id)
    }

    fn repossess_product(product_id: u128, to: AccountId) -> sp_runtime::DispatchResult {
        ProductNft::internal_repossess_product(product_id, to)
    }

    fn is_drm_enabled(product_id: &u128) -> bool {
        ProductNft::internal_is_drm_enabled(product_id)
    }

    fn is_product_owner(product_id: &u128, who: &AccountId) -> bool {
        ProductNft::internal_is_product_owner(product_id, who)
    }
}

parameter_types! {
    pub const MaxPaymentHistory: u32 = 50;
    pub const MaxSubscriptionProducts: u32 = 100;
    pub const MaxLoanProducts: u32 = 100;
    pub const MaxLeaseProducts: u32 = 100;
}

impl pallet_micro_finance::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type Balance = Balance;
    type DrmProvider = Runtime;
    type NativeCurrency = Balances;
    type MaxPaymentHistory = MaxPaymentHistory;
    type MaxSubscriptionProducts = MaxSubscriptionProducts;
    type MaxLoanProducts = MaxLoanProducts;
    type MaxLeaseProducts = MaxLeaseProducts;
}

pub const BridgePalletId: PalletId = PalletId(*b"coco/bri");

parameter_types! {
    pub const BridgeMaxStringLength: u32 = 100;
    pub const BridgeMaxRelayers: u32 = 10;
    pub const BridgeMaxPendingDeposits: u32 = 1000;
    pub const BridgeMaxPendingWithdrawals: u32 = 1000;
}

parameter_types! {
    pub const MaxRentalAgreements: u32 = 1000;
    pub const RentalMaxDescriptionLength: u32 = 200;
}

impl pallet_rental::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type Balance = Balance;
    type DrmProvider = Runtime;
    type NativeCurrency = Balances;
    type MaxRentalAgreements = MaxRentalAgreements;
    type MaxDescriptionLength = RentalMaxDescriptionLength;
}

impl pallet_bridge::AutoStakeHook<AccountId, Balance> for Runtime {
    fn on_deposit(_recipient: &AccountId, _amount: Balance) {
        // Auto-staking is handled server-side by the bridge relayer service.
        // The relayer watches for DepositCompleted events and calls
        // rewards.stake() on behalf of KYC-approved recipients.
    }
}

pub struct BridgeAssetsAdapter;
impl pallet_bridge::BridgedAssetManager<AccountId, Balance> for BridgeAssetsAdapter {
    fn mint_into(asset_id: u32, who: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        <Assets as Mutate<AccountId>>::mint_into(asset_id, who, amount)?;
        Ok(())
    }
    fn burn_from(asset_id: u32, who: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        <Assets as Mutate<AccountId>>::burn_from(
            asset_id,
            who,
            amount,
            Preservation::Expendable,
            Precision::BestEffort,
            Fortitude::Polite,
        )?;
        Ok(())
    }
    fn transfer(
        asset_id: u32,
        from: &AccountId,
        to: &AccountId,
        amount: Balance,
    ) -> sp_runtime::DispatchResult {
        <Assets as Mutate<AccountId>>::transfer(
            asset_id,
            from,
            to,
            amount,
            Preservation::Expendable,
        )?;
        Ok(())
    }
    fn asset_exists(asset_id: u32) -> bool {
        <Assets as Inspect<AccountId>>::asset_exists(asset_id)
    }
    fn create_asset(asset_id: u32, min_balance: Balance) -> sp_runtime::DispatchResult {
        let admin: AccountId = BridgePalletId.into_account_truncating();
        pallet_assets::Pallet::<Runtime>::force_create(
            frame_system::RawOrigin::Root.into(),
            asset_id.into(),
            sp_runtime::MultiAddress::Id(admin),
            true,
            min_balance,
        )
    }
}

pub struct BridgeSanctionsAdapter;
impl pallet_bridge::SanctionsChecker<AccountId> for BridgeSanctionsAdapter {
    fn is_sanctioned(asset_id: u32, who: &AccountId) -> bool {
        pallet_sanctions::Pallet::<Runtime>::is_sanctioned(asset_id, who)
    }
}

impl pallet_bridge::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type Balance = Balance;
    type BridgedAssets = BridgeAssetsAdapter;
    type Sanctions = BridgeSanctionsAdapter;
    type AutoStake = Runtime;
    type MaxStringLength = BridgeMaxStringLength;
    type MaxRelayers = BridgeMaxRelayers;
    type MaxApprovals = ConstU32<16>;
    type MaxPendingDeposits = BridgeMaxPendingDeposits;
    type MaxPendingWithdrawals = BridgeMaxPendingWithdrawals;
}

pub struct SanctionsAssetsAdapter;
impl pallet_sanctions::SanctionableAssets<AccountId> for SanctionsAssetsAdapter {
    fn freeze_asset(asset_id: u32) -> sp_runtime::DispatchResult {
        pallet_assets::Asset::<Runtime>::try_mutate(asset_id, |maybe| -> sp_runtime::DispatchResult {
            let asset = maybe
                .as_mut()
                .ok_or(pallet_assets::Error::<Runtime>::Unknown)?;
            asset.status = pallet_assets::AssetStatus::Frozen;
            Ok(())
        })
    }
    fn thaw_asset(asset_id: u32) -> sp_runtime::DispatchResult {
        pallet_assets::Asset::<Runtime>::try_mutate(asset_id, |maybe| -> sp_runtime::DispatchResult {
            let asset = maybe
                .as_mut()
                .ok_or(pallet_assets::Error::<Runtime>::Unknown)?;
            asset.status = pallet_assets::AssetStatus::Live;
            Ok(())
        })
    }
    fn freeze_account(asset_id: u32, who: &AccountId) -> sp_runtime::DispatchResult {
        // The registry flag is the source of truth. If the account has no
        // balance yet, still record the sanction so the first deposit is
        // blocked by the bridge's `is_sanctioned` check.
        pallet_assets::Account::<Runtime>::mutate(asset_id, who, |maybe| {
            if let Some(account) = maybe {
                account.status = pallet_assets::AccountStatus::Frozen;
            }
        });
        Ok(())
    }
    fn thaw_account(asset_id: u32, who: &AccountId) -> sp_runtime::DispatchResult {
        pallet_assets::Account::<Runtime>::mutate(asset_id, who, |maybe| {
            if let Some(account) = maybe {
                account.status = pallet_assets::AccountStatus::Liquid;
            }
        });
        Ok(())
    }
    fn seize_native(from: &AccountId, to: &AccountId, amount: u128) -> sp_runtime::DispatchResult {
        pallet_balances::Pallet::<Runtime>::force_transfer(
            frame_system::RawOrigin::Root.into(),
            sp_runtime::MultiAddress::Id(from.clone()),
            sp_runtime::MultiAddress::Id(to.clone()),
            amount,
        )
    }
    fn seize_asset(
        asset_id: u32,
        from: &AccountId,
        to: &AccountId,
        amount: u128,
    ) -> sp_runtime::DispatchResult {
        let details = pallet_assets::Asset::<Runtime>::get(asset_id)
            .ok_or(pallet_assets::Error::<Runtime>::Unknown)?;
        let admin = details.admin.clone();
        let original_status = details.status.clone();
        let mut original_account_status = None;

        // Temporarily make the asset and source account transferable. This is
        // all inside one extrinsic, so no external transfer can slip through.
        pallet_assets::Asset::<Runtime>::mutate(asset_id, |maybe| {
            if let Some(asset) = maybe {
                asset.status = pallet_assets::AssetStatus::Live;
            }
        });
        pallet_assets::Account::<Runtime>::mutate(asset_id, from, |maybe| {
            if let Some(account) = maybe {
                original_account_status = Some(account.status.clone());
                account.status = pallet_assets::AccountStatus::Liquid;
            }
        });

        let result = pallet_assets::Pallet::<Runtime>::force_transfer(
            frame_system::RawOrigin::Signed(admin).into(),
            asset_id.into(),
            sp_runtime::MultiAddress::Id(from.clone()),
            sp_runtime::MultiAddress::Id(to.clone()),
            amount,
        );

        pallet_assets::Asset::<Runtime>::mutate(asset_id, |maybe| {
            if let Some(asset) = maybe {
                asset.status = original_status.clone();
            }
        });
        if let Some(status) = original_account_status {
            pallet_assets::Account::<Runtime>::mutate(asset_id, from, |maybe| {
                if let Some(account) = maybe {
                    account.status = status;
                }
            });
        }
        result
    }
}

pub struct SanctionsResolverAdapter;
impl pallet_sanctions::SanctionResolver<AccountId> for SanctionsResolverAdapter {
    fn asset_issuer(asset_id: u32) -> Option<AccountId> {
        pallet_assets::Asset::<Runtime>::get(asset_id).map(|asset| asset.issuer)
    }
}

impl pallet_sanctions::Config for Runtime {
    type SanctionOrigin = frame_system::EnsureRoot<AccountId>;
    type Assets = SanctionsAssetsAdapter;
    type Resolver = SanctionsResolverAdapter;
    type MaxStringLength = ConstU32<100>;
    type MaxCommittee = ConstU32<5>;
}

impl pallet_authority_rotation::Config for Runtime {
    type MaxApprovers = ConstU32<16>;
    type MaxProposals = ConstU32<64>;
    type MinDelay = ConstU32<60>;
    type MaxDelay = ConstU32<432_000>;
    type MaxProposalAge = ConstU32<432_000>;
    type GrandpaChangeDelay = ConstU32<10>;
}

parameter_types! {
    pub const SwapPalletId: PalletId = PalletId(*b"py/swap!");
    pub const SwapMaxPools: u32 = 100;
    pub const SwapNativeAssetId: u32 = 0;
    pub const SwapHubAssetId: u32 = 1;
}

fn ensure_not_sanctioned(asset_id: u32, who: &AccountId) -> sp_runtime::DispatchResult {
    if pallet_sanctions::Pallet::<Runtime>::is_sanctioned(asset_id, who) {
        Err(sp_runtime::DispatchError::Other("sanctioned"))
    } else {
        Ok(())
    }
}

pub struct SwapAssetManager;
impl pallet_swap::AssetManager<AccountId> for SwapAssetManager {
    type Balance = Balance;
    fn transfer(asset_id: u32, from: &AccountId, to: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        ensure_not_sanctioned(asset_id, from)?;
        ensure_not_sanctioned(asset_id, to)?;
        <Assets as Mutate<AccountId>>::transfer(asset_id, from, to, amount, Preservation::Expendable)?;
        Ok(())
    }
    fn mint_into(asset_id: u32, to: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        ensure_not_sanctioned(asset_id, to)?;
        <Assets as Mutate<AccountId>>::mint_into(asset_id, to, amount)?;
        Ok(())
    }
    fn burn_from(asset_id: u32, from: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        ensure_not_sanctioned(asset_id, from)?;
        <Assets as Mutate<AccountId>>::burn_from(asset_id, from, amount, Preservation::Expendable, Precision::BestEffort, Fortitude::Polite)?;
        Ok(())
    }
    fn balance(asset_id: u32, who: &AccountId) -> Balance {
        <Assets as Inspect<AccountId>>::balance(asset_id, who)
    }
    fn total_supply(asset_id: u32) -> Balance {
        <Assets as Inspect<AccountId>>::total_issuance(asset_id)
    }
    fn create(asset_id: u32, _creator: &AccountId, _min_balance: Balance) -> sp_runtime::DispatchResult {
        pallet_assets::Pallet::<Runtime>::force_create(
            frame_system::RawOrigin::Root.into(),
            asset_id.into(),
            sp_runtime::MultiAddress::Id(_creator.clone()),
            true,
            1u128,
        )
    }
}

impl pallet_loyalty::AssetManager<AccountId> for SwapAssetManager {
    type Balance = Balance;
    fn transfer(asset_id: u32, from: &AccountId, to: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        ensure_not_sanctioned(asset_id, from)?;
        ensure_not_sanctioned(asset_id, to)?;
        <Assets as Mutate<AccountId>>::transfer(asset_id, from, to, amount, Preservation::Expendable)?;
        Ok(())
    }
    fn mint_into(asset_id: u32, to: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        ensure_not_sanctioned(asset_id, to)?;
        <Assets as Mutate<AccountId>>::mint_into(asset_id, to, amount)?;
        Ok(())
    }
    fn burn_from(asset_id: u32, from: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        ensure_not_sanctioned(asset_id, from)?;
        <Assets as Mutate<AccountId>>::burn_from(asset_id, from, amount, Preservation::Expendable, Precision::BestEffort, Fortitude::Polite)?;
        Ok(())
    }
    fn balance(asset_id: u32, who: &AccountId) -> Balance {
        <Assets as Inspect<AccountId>>::balance(asset_id, who)
    }
    fn total_supply(asset_id: u32) -> Balance {
        <Assets as Inspect<AccountId>>::total_issuance(asset_id)
    }
    fn create(asset_id: u32, creator: &AccountId, min_balance: Balance) -> sp_runtime::DispatchResult {
        pallet_assets::Pallet::<Runtime>::force_create(
            frame_system::RawOrigin::Root.into(),
            asset_id.into(),
            sp_runtime::MultiAddress::Id(creator.clone()),
            true,
            1u128,
        )
    }
}

pub struct BridgeGuardAdapter;
impl pallet_swap::BridgeAssetGuard for BridgeGuardAdapter {
    fn is_bridged(asset_id: u32) -> bool {
        pallet_bridge::BridgeAssets::<Runtime>::contains_key(asset_id)
    }
}

pub struct SwapSanctionsAdapter;
impl pallet_swap::SanctionsChecker<AccountId> for SwapSanctionsAdapter {
    fn is_sanctioned(asset_id: u32, who: &AccountId) -> bool {
        pallet_sanctions::Pallet::<Runtime>::is_sanctioned(asset_id, who)
    }
}

impl pallet_swap::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type AssetManager = SwapAssetManager;
    type PalletId = SwapPalletId;
    type MaxPools = SwapMaxPools;
    type NativeAssetId = SwapNativeAssetId;
    type HubAssetId = SwapHubAssetId;
    type BridgeGuard = BridgeGuardAdapter;
    type Sanctions = SwapSanctionsAdapter;
    type WeightInfo = ();
}

parameter_types! {
    pub const OracleMaxPairs: u32 = 100;
    pub const OracleRateExpiryBlocks: u32 = 600;
}

impl pallet_oracle::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type AuthorityOrigin = frame_system::EnsureRoot<AccountId>;
    type MaxPairs = OracleMaxPairs;
    type RateExpiryBlocks = OracleRateExpiryBlocks;
    type WeightInfo = ();
}

parameter_types! {
    pub const SupplyChainMaxOrders: u32 = 10000;
}

impl pallet_supply_chain::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type AssetManager = SwapAssetManager;
    type WeightInfo = ();
}

parameter_types! {
    pub const LoyaltyRewardAssetId: u32 = 0;
    pub const LoyaltyReferralPayoutAmount: u128 = 50_000_000_000_000; // 50 COCO
}

impl pallet_loyalty::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type AssetManager = SwapAssetManager;
    type RewardAssetId = LoyaltyRewardAssetId;
    type ReferralPayoutAmount = LoyaltyReferralPayoutAmount;
    type WeightInfo = ();
}

parameter_types! {
    pub const DisputePalletId: PalletId = PalletId(*b"py/dspt!");
    pub const DisputeMaxEscrows: u32 = 10000;
    pub const DisputeMaxMediators: u32 = 100;
    pub const DisputeMediatorStake: u128 = 10_000_000_000_000; // 10 COCO
}

impl pallet_dispute::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type AssetManager = SwapAssetManager;
    type PalletId = DisputePalletId;
    type MaxEscrows = DisputeMaxEscrows;
    type MaxMediators = DisputeMaxMediators;
    type MediatorStake = DisputeMediatorStake;
    type WeightInfo = ();
}

// Voting Pallet Configuration
parameter_types! {
    pub const VotingMaxOptions: u32 = 20;
    pub const VotingMaxNameLen: u32 = 100;
    pub const VotingMaxOptionLen: u32 = 200;
    pub const VoteSessionPrice: Balance = 0;  // Free by default, set non-zero for paid sessions
}

impl pallet_voting::AssetManager<AccountId> for SwapAssetManager {
    type Balance = Balance;
    fn transfer(asset_id: u32, from: &AccountId, to: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        <Assets as Mutate<AccountId>>::transfer(asset_id, from, to, amount, Preservation::Expendable)?;
        Ok(())
    }
    fn mint_into(asset_id: u32, to: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        <Assets as Mutate<AccountId>>::mint_into(asset_id, to, amount)?;
        Ok(())
    }
    fn burn_from(asset_id: u32, from: &AccountId, amount: Balance) -> sp_runtime::DispatchResult {
        <Assets as Mutate<AccountId>>::burn_from(asset_id, from, amount, Preservation::Expendable, Precision::BestEffort, Fortitude::Polite)?;
        Ok(())
    }
    fn balance(asset_id: u32, who: &AccountId) -> Balance {
        <Assets as Inspect<AccountId>>::balance(asset_id, who)
    }
    fn total_supply(asset_id: u32) -> Balance {
        <Assets as Inspect<AccountId>>::total_issuance(asset_id)
    }
    fn exists(asset_id: u32) -> bool {
        pallet_assets::Asset::<Runtime>::contains_key(asset_id)
    }
    fn create(asset_id: u32, creator: &AccountId, _min_balance: Balance) -> sp_runtime::DispatchResult {
        pallet_assets::Pallet::<Runtime>::force_create(
            frame_system::RawOrigin::Root.into(),
            asset_id.into(),
            sp_runtime::MultiAddress::Id(creator.clone()),
            true,
            1u128,
        )
    }
}

parameter_types! {
    pub const UnionDeposit: Balance = 1_000 * (COCO as u128); // 1000 COCO
    pub const MinUnionMembers: u32 = 10;
    pub const VotePalletId: PalletId = PalletId(*b"py/vote!");
}

impl pallet_org::Config for Runtime {}

pub struct VotingProposalCheck;
impl pallet_contract_registry::ProposalCheck for VotingProposalCheck {
    fn passed(proposal_id: u64) -> bool {
        pallet_voting::Pallet::<Runtime>::proposal_passed(proposal_id)
    }
}

impl pallet_contract_registry::Config for Runtime {
    type ProposalCheck = VotingProposalCheck;
}

impl pallet_voting::Config for Runtime {
    type WeightInfo = ();
    type AssetManager = SwapAssetManager;
    type NativeCurrency = Balances;
    type TreasuryAccount = TreasuryAccountValue;
    type AdminOrigin = frame_system::EnsureRoot<AccountId>;
    type VoteSessionPrice = VoteSessionPrice;
    type MaxOptions = VotingMaxOptions;
    type MaxNameLen = VotingMaxNameLen;
    type MaxOptionLen = VotingMaxOptionLen;
    type UnionDeposit = UnionDeposit;
    type MinUnionMembers = MinUnionMembers;
    type PalletId = VotePalletId;
    type KycChecker = KycProviderWrapper;
}

parameter_types! {
    pub const ShieldedCoinPalletId: PalletId = PalletId(*b"py/shld!");
}

impl pallet_shielded_coin::Config for Runtime {
    type Balance = Balance;
    type NativeCurrency = Balances;
    type PalletId = ShieldedCoinPalletId;
}

parameter_types! {
    pub const AnalysisMaxEntitiesPerWorker: u32 = 1000;
    pub const AnalysisMaxMovementsPerSubtoken: u32 = 10000;
    pub const AnalysisSubTokenLifetime: u32 = 43200;
    pub const AnalysisMaxColumns: u32 = 32;
    pub const AnalysisMaxChunks: u32 = 10000;
    pub const AnalysisMaxInputs: u32 = 16;
    pub const AnalysisMaxSteps: u32 = 64;
    pub const AnalysisMaxScriptLen: u32 = 65536;
    pub const AnalysisMaxNameLen: u32 = 64;
    pub const AnalysisStepDispatchInterval: u32 = 1;
}

pub struct CoCoXAssetManager;
impl pallet_analysis::AssetsProvider<AccountId, u32, u128> for CoCoXAssetManager {
    fn create(asset: u32, admin: &AccountId, _min_balance: u128) -> sp_runtime::DispatchResult {
        pallet_assets::Pallet::<Runtime>::force_create(
            frame_system::RawOrigin::Root.into(),
            asset.into(),
            sp_runtime::MultiAddress::Id(admin.clone()),
            true,
            1u128,
        )
    }
    fn mint_into(asset: u32, dest: &AccountId, amount: u128) -> sp_runtime::DispatchResult {
        <Assets as Mutate<AccountId>>::mint_into(asset, dest, amount)?;
        Ok(())
    }
    fn burn_from(asset: u32, src: &AccountId, amount: u128) -> sp_runtime::DispatchResult {
        <Assets as Mutate<AccountId>>::burn_from(asset, src, amount, Preservation::Expendable, Precision::BestEffort, Fortitude::Polite)?;
        Ok(())
    }
    fn transfer(asset: u32, from: &AccountId, to: &AccountId, amount: u128) -> sp_runtime::DispatchResult {
        <Assets as Mutate<AccountId>>::transfer(asset, from, to, amount, Preservation::Expendable)?;
        Ok(())
    }
}

impl pallet_analysis::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type Currency = Balances;
    type Assets = CoCoXAssetManager;
    type MaxEntitiesPerWorker = AnalysisMaxEntitiesPerWorker;
    type MaxMovementsPerSubtoken = AnalysisMaxMovementsPerSubtoken;
    type SubTokenLifetime = AnalysisSubTokenLifetime;
    type MaxColumns = AnalysisMaxColumns;
    type MaxChunks = AnalysisMaxChunks;
    type MaxInputs = AnalysisMaxInputs;
    type MaxSteps = AnalysisMaxSteps;
    type MaxScriptLen = AnalysisMaxScriptLen;
    type MaxNameLen = AnalysisMaxNameLen;
    type StepDispatchInterval = AnalysisStepDispatchInterval;
    type WeightInfo = ();
}

// ── Smart Contracts (pallet-contracts) — REMOVED for beta ──────
// TODO: Re-enable after upgrading polkadot-sdk to stable2512+

// Create the runtime by composing the FRAME pallets that were previously configured.
construct_runtime!(
    pub enum Runtime {
        System: frame_system,
        Timestamp: pallet_timestamp,
        Aura: pallet_aura,
        Grandpa: pallet_grandpa,
        Balances: pallet_balances,
        TransactionPayment: pallet_transaction_payment,
        Sudo: pallet_sudo,
        Assets: pallet_assets,
        Kyc: pallet_kyc,
        Rewards: pallet_rewards,
        ProductNft: pallet_product_nft,
        MicroFinance: pallet_micro_finance,
        Rental: pallet_rental,
        Bridge: pallet_bridge,
        Swap: pallet_swap,
        Oracle: pallet_oracle,
        SupplyChain: pallet_supply_chain,
        Loyalty: pallet_loyalty,
        Dispute: pallet_dispute,
        Voting: pallet_voting,
        ContractRegistry: pallet_contract_registry,
        Org: pallet_org,
        ShieldedCoin: pallet_shielded_coin,
        Analysis: pallet_analysis,
        AuthorityRotation: pallet_authority_rotation,
        Sanctions: pallet_sanctions,
        // // Contracts: pallet_contracts,  // REMOVED for beta (SDK compat)
    }
);

/// The address information for chain signing.
pub type AccountPublic = <Signature as Verify>::Signer;

/// Get account ID from sr25519 public key
pub fn get_account_id_from_public_key(public_key: [u8; 32]) -> AccountId {
    let public = sp_runtime::MultiSigner::Sr25519(public_key.into());
    AccountPublic::from(public).into_account()
}

#[cfg(feature = "runtime-benchmarks")]
mod benches {
    frame_benchmarking::define_benchmarks!(
        [frame_benchmarking, BaselineBench::<Runtime>]
        [frame_system, SystemBench::<Runtime>]
        [pallet_balances, Balances]
        [pallet_timestamp, Timestamp]
        [pallet_sudo, Sudo]
        [pallet_assets, Assets]
        [pallet_kyc, Kyc]
        [pallet_rewards, Rewards]
        [pallet_product_nft, ProductNft]
        [pallet_micro_finance, MicroFinance]
        [pallet_bridge, Bridge]
        [pallet_rental, Rental]
        [pallet_swap, Swap]
        [pallet_oracle, Oracle]
        [pallet_supply_chain, SupplyChain]
        [pallet_loyalty, Loyalty]
        [pallet_dispute, Dispute]
        [pallet_voting, Voting]
        [pallet_shielded_coin, ShieldedCoin]
        [pallet_analysis, Analysis]
        // [pallet_contracts, Contracts]  // REMOVED for beta
    );
}

impl_runtime_apis! {
    impl sp_api::Core<Block> for Runtime {
        fn version() -> RuntimeVersion {
            VERSION
        }

        fn execute_block(block: <Block as BlockT>::LazyBlock) {
            Executive::execute_block(block)
        }

        fn initialize_block(header: &<Block as BlockT>::Header) -> sp_runtime::ExtrinsicInclusionMode {
            Executive::initialize_block(header)
        }
    }

    impl sp_api::Metadata<Block> for Runtime {
        fn metadata() -> OpaqueMetadata {
            OpaqueMetadata::new(Runtime::metadata().into())
        }

        fn metadata_at_version(version: u32) -> Option<OpaqueMetadata> {
            Runtime::metadata_at_version(version)
        }

        fn metadata_versions() -> sp_std::vec::Vec<u32> {
            Runtime::metadata_versions()
        }
    }

    impl sp_block_builder::BlockBuilder<Block> for Runtime {
        fn apply_extrinsic(extrinsic: <Block as BlockT>::Extrinsic) -> ApplyExtrinsicResult {
            Executive::apply_extrinsic(extrinsic)
        }

        fn finalize_block() -> <Block as BlockT>::Header {
            Executive::finalize_block()
        }

        fn inherent_extrinsics(data: sp_inherents::InherentData) -> Vec<<Block as BlockT>::Extrinsic> {
            data.create_extrinsics()
        }

        fn check_inherents(
            block: <Block as BlockT>::LazyBlock,
            data: sp_inherents::InherentData,
        ) -> sp_inherents::CheckInherentsResult {
            data.check_extrinsics(&block)
        }
    }

    impl sp_transaction_pool::runtime_api::TaggedTransactionQueue<Block> for Runtime {
        fn validate_transaction(
            source: TransactionSource,
            tx: <Block as BlockT>::Extrinsic,
            block_hash: <Block as BlockT>::Hash,
        ) -> TransactionValidity {
            Executive::validate_transaction(source, tx, block_hash)
        }
    }

    impl sp_offchain::OffchainWorkerApi<Block> for Runtime {
        fn offchain_worker(header: &<Block as BlockT>::Header) {
            Executive::offchain_worker(header)
        }
    }

    impl sp_consensus_aura::AuraApi<Block, AuraId> for Runtime {
        fn slot_duration() -> sp_consensus_aura::SlotDuration {
            sp_consensus_aura::SlotDuration::from_millis(Aura::slot_duration())
        }

        fn authorities() -> Vec<AuraId> {
            pallet_aura::Authorities::<Runtime>::get().into_inner()
        }
    }

    impl sp_session::SessionKeys<Block> for Runtime {
        fn generate_session_keys(owner: Vec<u8>, seed: Option<Vec<u8>>) -> sp_session::OpaqueGeneratedSessionKeys {
            opaque::SessionKeys::generate(&owner, seed).into()
        }

        fn decode_session_keys(
            encoded: Vec<u8>,
        ) -> Option<Vec<(Vec<u8>, KeyTypeId)>> {
            opaque::SessionKeys::decode_into_raw_public_keys(&encoded)
        }
    }

    impl sp_consensus_grandpa::GrandpaApi<Block> for Runtime {
        fn grandpa_authorities() -> sp_consensus_grandpa::AuthorityList {
            Grandpa::grandpa_authorities()
        }

        fn current_set_id() -> sp_consensus_grandpa::SetId {
            Grandpa::current_set_id()
        }

        fn submit_report_equivocation_unsigned_extrinsic(
            _equivocation_proof: sp_consensus_grandpa::EquivocationProof<
                <Block as BlockT>::Hash,
                NumberFor<Block>,
            >,
            _key_owner_proof: sp_consensus_grandpa::OpaqueKeyOwnershipProof,
        ) -> Option<()> {
            None
        }

        fn generate_key_ownership_proof(
            _set_id: sp_consensus_grandpa::SetId,
            _authority_id: GrandpaId,
        ) -> Option<sp_consensus_grandpa::OpaqueKeyOwnershipProof> {
            // NOTE: authorities are not required to prove ownership
            None
        }
    }

    impl frame_system_rpc_runtime_api::AccountNonceApi<Block, AccountId, Nonce> for Runtime {
        fn account_nonce(account: AccountId) -> Nonce {
            System::account_nonce(account)
        }
    }

    // ContractsApi REMOVED for beta — re-enable after SDK upgrade

    impl pallet_transaction_payment_rpc_runtime_api::TransactionPaymentApi<Block, Balance> for Runtime {
        fn query_info(
            uxt: <Block as BlockT>::Extrinsic,
            len: u32,
        ) -> pallet_transaction_payment_rpc_runtime_api::RuntimeDispatchInfo<Balance> {
            TransactionPayment::query_info(uxt, len)
        }
        fn query_fee_details(
            uxt: <Block as BlockT>::Extrinsic,
            len: u32,
        ) -> pallet_transaction_payment::FeeDetails<Balance> {
            TransactionPayment::query_fee_details(uxt, len)
        }
        fn query_weight_to_fee(weight: Weight) -> Balance {
            TransactionPayment::weight_to_fee(weight)
        }
        fn query_length_to_fee(length: u32) -> Balance {
            TransactionPayment::length_to_fee(length)
        }
    }

    #[cfg(feature = "runtime-benchmarks")]
    impl frame_benchmarking::Benchmark<Block> for Runtime {
        fn benchmark_metadata(extra: bool) -> (
            Vec<frame_benchmarking::BenchmarkList>,
            Vec<frame_support::traits::StorageInfo>,
        ) {
            use frame_benchmarking::{baseline, Benchmarking, BenchmarkList};
            use frame_support::traits::StorageInfoTrait;
            use frame_system_benchmarking::Pallet as SystemBench;
            use baseline::Pallet as BaselineBench;

            let mut list = Vec::<BenchmarkList>::new();
            list_benchmarks!(list, extra);

            let storage_info = AllPalletsWithSystem::storage_info();

            (list, storage_info)
        }

        fn dispatch_benchmark(
            config: frame_benchmarking::BenchmarkConfig
        ) -> Result<Vec<frame_benchmarking::BenchmarkBatch>, sp_runtime::RuntimeString> {
            use frame_benchmarking::{baseline, Benchmarking, BenchmarkBatch};
            use sp_storage::TrackedStorageKey;
            use frame_system_benchmarking::Pallet as SystemBench;
            use baseline::Pallet as BaselineBench;

            impl frame_system_benchmarking::Config for Runtime {}
            impl baseline::Config for Runtime {}

            use frame_support::traits::WhitelistedStorageKeys;
            let whitelist: Vec<TrackedStorageKey> = AllPalletsWithSystem::whitelisted_storage_keys();

            let mut batches = Vec::<BenchmarkBatch>::new();
            let params = (&config, &whitelist);
            add_benchmarks!(params, batches);

            Ok(batches)
        }
    }

    #[cfg(feature = "try-runtime")]
    impl frame_try_runtime::TryRuntime<Block> for Runtime {
        fn on_runtime_upgrade(checks: frame_try_runtime::UpgradeCheckSelect) -> (Weight, Weight) {
            let weight = Executive::try_runtime_upgrade(checks).unwrap();
            (weight, RuntimeBlockWeights::get().max_block)
        }

        fn execute_block(
            block: Block,
            state_root_check: bool,
            signature_check: bool,
            select: frame_try_runtime::TryStateSelect
        ) -> Weight {
            sp_tracing::info!(
                target: "node-runtime",
                "try-runtime: executing block {:?} / root checks: {:?} / signature check: {:?} / try-state-select: {:?}",
                block.header.hash(),
                state_root_check,
                signature_check,
                select,
            );
            let weight = Executive::try_execute_block(block, state_root_check, signature_check, select).expect("execute-block failed");
            weight
        }
    }

    impl sp_genesis_builder::GenesisBuilder<Block> for Runtime {
        fn build_state(config: Vec<u8>) -> sp_genesis_builder::Result {
            build_state::<RuntimeGenesisConfig>(config)
        }

        fn get_preset(id: &Option<sp_genesis_builder::PresetId>) -> Option<Vec<u8>> {
            #[cfg(feature = "std")]
            {
                genesis_config_presets::get_preset(
                    id.as_ref().expect("preset name should be present")
                )
            }
            #[cfg(not(feature = "std"))]
            {
                let json_bytes: &[u8] = if let Some(name) = id {
                    if name.as_str() == sp_genesis_builder::DEV_RUNTIME_PRESET {
                        include_bytes!("../genesis/dev.json")
                    } else if name.as_str() == sp_genesis_builder::LOCAL_TESTNET_RUNTIME_PRESET {
                        include_bytes!("../genesis/local.json")
                    } else {
                        return None
                    }
                } else {
                    include_bytes!("../genesis/dev.json")
                };
                Some(json_bytes.to_vec())
            }
        }

        fn preset_names() -> Vec<sp_genesis_builder::PresetId> {
            #[cfg(feature = "std")]
            {
                genesis_config_presets::preset_names()
            }
            #[cfg(not(feature = "std"))]
            {
                vec![
                    sp_genesis_builder::DEV_RUNTIME_PRESET.into(),
                    sp_genesis_builder::LOCAL_TESTNET_RUNTIME_PRESET.into(),
                ]
            }
        }
    }
}
