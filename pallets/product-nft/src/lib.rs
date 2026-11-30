#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(feature = "std")]
extern crate std;

extern crate alloc;

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

#[cfg(feature = "runtime-benchmarks")]
mod benchmarking;

use codec::Codec;
use frame_support::{
    dispatch::DispatchResult,
    ensure,
    pallet_prelude::*,
    traits::Get,
};
use scale_info::TypeInfo;
use sp_runtime::traits::{AtLeast32BitUnsigned, MaybeSerializeDeserialize, Member, Saturating, Zero, SaturatedConversion};
use frame_support::traits::tokens::Preservation;
use frame_support::traits::tokens::fungible::Mutate;
use sp_std::vec::Vec;

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_support::traits::ConstU32;
    use frame_system::pallet_prelude::*;
    use sp_runtime::Permill;



    pub trait KycInterface<AccountId> {
        fn is_kyc_approved(address: &AccountId) -> bool;
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Default, Debug, TypeInfo, MaxEncodedLen)]
    pub struct CompanyInfo<AccountId, BoundedString> {
        pub account: AccountId,
        pub name: BoundedString,
        pub is_active: bool,
        pub registered_at: u32,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum ProductStatus {
        InProduction,
        InTransit,
        AtDistributor,
        InStore,
        Sold,
        ListedForResale,
        Recalled,
        ReportedStolen,
        EndOfLife,
    }

    impl Default for ProductStatus {
        fn default() -> Self {
            Self::InProduction
        }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum ProductCategory {
        Luxury,
        Electronics,
        Pharmaceuticals,
        Apparel,
        Collectibles,
        Automotive,
        Other,
    }

    impl Default for ProductCategory {
        fn default() -> Self {
            Self::Other
        }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Default, Debug, TypeInfo, MaxEncodedLen)]
    pub struct Location<BoundedString> {
        pub latitude: i32,
        pub longitude: i32,
        pub description: BoundedString,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct CustodyRecord<AccountId, BlockNumber, BoundedString> {
        pub owner: AccountId,
        pub location: Location<BoundedString>,
        pub timestamp: BlockNumber,
        pub action: CustodyAction,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum CustodyAction {
        Manufactured,
        Shipped,
        Received,
        Stored,
        Sold,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Default, Debug, TypeInfo, MaxEncodedLen)]
    pub struct WarrantyInfo<BlockNumber> {
        pub duration: BlockNumber,
        pub start_block: BlockNumber,
    }

    // --- DRM / PRODUCT RIGHTS MANAGEMENT (v0.5) ---

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum DRMState {
        Unlocked,
        Licensed,
        FeatureLocked,
        FullyLocked,
        Repossessed,
        Burned,
    }

    impl Default for DRMState {
        fn default() -> Self { Self::Unlocked }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum FeatureState {
        Unlocked,
        Locked,
    }

    impl Default for FeatureState {
        fn default() -> Self { Self::Unlocked }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct FeatureLock<BlockNumber> {
        pub feature_id: u128,
        pub state: FeatureState,
        pub unlock_until: Option<BlockNumber>,
    }

    impl<BN: Default> Default for FeatureLock<BN> {
        fn default() -> Self {
            Self { feature_id: 0, state: FeatureState::Unlocked, unlock_until: None }
        }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum DRMEnforcementType {
        None,
        FeatureOnly,
        FullLock,
        LeaseToOwn,
    }

    impl Default for DRMEnforcementType {
        fn default() -> Self { Self::None }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum EnforcementAction {
        Payment,
        MissedPayment,
        MicroUnlock,
        FeatureUnlock,
        FeatureLock,
        FullLock,
        Unlock,
        Repossess,
        Burn,
        EmergencyOverride,
        Recall,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct EnforcementRecord<AccountId, BlockNumber> {
        pub action: EnforcementAction,
        pub from: DRMState,
        pub to: DRMState,
        pub actor: AccountId,
        pub block: BlockNumber,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct DRMConfig {
        pub drm_enabled: bool,
        pub enforcement_type: DRMEnforcementType,
        pub payment_token_id: u32,
        pub max_feature_count: u32,
    }

    impl Default for DRMConfig {
        fn default() -> Self {
            Self {
                drm_enabled: false,
                enforcement_type: DRMEnforcementType::None,
                payment_token_id: 0,
                max_feature_count: 10,
            }
        }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct DRMStatus<AccountId, BlockNumber> {
        pub drm_config: DRMConfig,
        pub drm_state: DRMState,
        pub features: BoundedVec<FeatureLock<BlockNumber>, ConstU32<10>>,
        pub enforcement_history: BoundedVec<EnforcementRecord<AccountId, BlockNumber>, ConstU32<50>>,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct ProductNFT<AccountId, BlockNumber, BoundedString, BoundedHistory, Balance> {
        pub product_id: u128,
        pub gtin: BoundedString,
        pub serial_number: BoundedString,
        pub batch_id: BoundedString,
        pub name: BoundedString,
        pub category: ProductCategory,
        pub manufacturer: AccountId,
        pub manufactured_at: BlockNumber,
        pub current_owner: AccountId,
        pub status: ProductStatus,
        pub custody_chain: BoundedHistory,
        pub sale_price: Option<Balance>,
        pub warranty: Option<WarrantyInfo<BlockNumber>>,
        pub drm: Option<DRMStatus<AccountId, BlockNumber>>,
    }

    // --- AUTHENTICATION (TODO-013) ---

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Default, Debug, TypeInfo, MaxEncodedLen)]
    pub struct AuthenticationRecord<AccountId, BlockNumber> {
        pub authenticated_by: AccountId,
        pub authenticated_at: BlockNumber,
        pub method: AuthMethod,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum AuthMethod {
        ManufacturerVerification,
        NFCChallenge,
        ThirdPartyInspection,
    }

    impl Default for AuthMethod {
        fn default() -> Self {
            Self::ManufacturerVerification
        }
    }

    // --- RECALL MANAGEMENT (TODO-014) ---

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum RecallAction {
        Return,
        Dispose,
        Replace,
        Refund,
    }

    impl Default for RecallAction {
        fn default() -> Self {
            Self::Return
        }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct RecallInfo<AccountId, BlockNumber, BoundedString> {
        pub recalled_by: AccountId,
        pub recalled_at: BlockNumber,
        pub reason: BoundedString,
        pub action: RecallAction,
        pub is_resolved: bool,
        pub resolved_at: Option<BlockNumber>,
    }

    // --- WARRANTY CLAIMS (TODO-015) ---

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct WarrantyClaim<AccountId, BlockNumber, BoundedString> {
        pub claimant: AccountId,
        pub submitted_at: BlockNumber,
        pub description: BoundedString,
        pub is_resolved: bool,
        pub resolution: Option<BoundedString>,
        pub resolved_at: Option<BlockNumber>,
    }

    // --- MARKETPLACE / RESALE (TODO-016) ---

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct MarketListing<AId, Balance, BlockNumber> {
        pub seller: AId,
        pub price: Balance,
        pub listed_at: BlockNumber,
        pub royalty_percent: Option<u8>,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct FeeConfiguration<AccountId> {
        pub fee_collector: AccountId,
        pub sale_fee_rate: Permill,
        pub resale_fee_rate: Permill,
        pub mint_fee_rate: Permill,
    }
    impl<AccountId: Default> Default for FeeConfiguration<AccountId> {
        fn default() -> Self {
            Self {
                fee_collector: AccountId::default(),
                sale_fee_rate: Permill::from_parts(2500),
                resale_fee_rate: Permill::from_parts(2500),
                mint_fee_rate: Permill::from_parts(1000),
            }
        }
    }

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;

        type Balance: Parameter + Member + AtLeast32BitUnsigned + Codec + Default + Copy + MaybeSerializeDeserialize + MaxEncodedLen + TypeInfo;

        type KycProvider: KycInterface<Self::AccountId>;

        #[pallet::constant]
        type MaxNameLength: Get<u32>;

        #[pallet::constant]
        type MaxStringLength: Get<u32>;

        #[pallet::constant]
        type MaxCompanies: Get<u32>;

        #[pallet::constant]
        type MaxCustodyHistory: Get<u32>;

        #[pallet::constant]
        type MaxPortfolioSize: Get<u32>;

        #[pallet::constant]
        type MaxClaimDescriptionLength: Get<u32>;

        /// Currency for COCO fee transfers
        type NativeCurrency: Mutate<Self::AccountId, Balance = Self::Balance>;

        /// Treasury account that receives protocol fees
        type TreasuryAccount: Get<Self::AccountId>;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    // --- COMPANIES ---

    #[pallet::storage]
    pub type Companies<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        CompanyInfo<T::AccountId, BoundedVec<u8, T::MaxNameLength>>,
    >;

    #[pallet::storage]
    pub type CompanyCount<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    pub type NextProductId<T: Config> = StorageValue<_, u128, ValueQuery>;

    #[pallet::storage]
    pub type Products<T: Config> = StorageMap<
        _,
        Twox64Concat,
        u128,
        ProductNFT<
            T::AccountId,
            BlockNumberFor<T>,
            BoundedVec<u8, T::MaxStringLength>,
            BoundedVec<CustodyRecord<T::AccountId, BlockNumberFor<T>, BoundedVec<u8, T::MaxStringLength>>, T::MaxCustodyHistory>,
            T::Balance
        >,
    >;

    #[pallet::storage]
    pub type ProductLookup<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        (BoundedVec<u8, T::MaxStringLength>, BoundedVec<u8, T::MaxStringLength>),
        u128,
    >;

    // --- AUTHENTICATION STORAGE (TODO-013) ---

    #[pallet::storage]
    pub type Authentications<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u128,
        AuthenticationRecord<T::AccountId, BlockNumberFor<T>>,
    >;

    // --- RECALL STORAGE (TODO-014) ---

    #[pallet::storage]
    pub type RecalledProducts<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u128,
        RecallInfo<T::AccountId, BlockNumberFor<T>, BoundedVec<u8, T::MaxStringLength>>,
    >;

    // --- CONSUMER PORTFOLIO (TODO-007) ---

    #[pallet::storage]
    pub type ConsumerPortfolio<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        BoundedVec<u128, T::MaxPortfolioSize>,
        ValueQuery,
    >;

    // --- WARRANTY CLAIMS (TODO-015) ---

    #[pallet::storage]
    pub type WarrantyClaimCount<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    pub type WarrantyClaims<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        (u128, u32),
        WarrantyClaim<T::AccountId, BlockNumberFor<T>, BoundedVec<u8, T::MaxClaimDescriptionLength>>,
    >;

    // --- MARKETPLACE (TODO-016) ---

    #[pallet::storage]
    pub type MarketListings<T: Config> = StorageMap<
        _,
        Twox64Concat,
        u128,
        MarketListing<T::AccountId, T::Balance, BlockNumberFor<T>>,
    >;

    #[pallet::storage]
    pub type FeeConfig<T: Config> = StorageValue<_, FeeConfiguration<T::AccountId>>;

    // --- DRM STORAGE (v0.5) ---

    #[pallet::storage]
    pub type ProductDRM<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u128,
        DRMStatus<T::AccountId, BlockNumberFor<T>>,
    >;

    // --- DRM CONSENT STORAGE (TODO-DRM-006) ---

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct DrmConsentInfo<BlockNumber> {
        pub consented_at: BlockNumber,
        pub terms_hash: BlockNumber,
        pub is_active: bool,
    }

    #[pallet::storage]
    pub type DrmConsents<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        (T::AccountId, u128),
        DrmConsentInfo<BlockNumberFor<T>>,
    >;

    // --- DRM EMERGENCY OVERRIDE CONFIG (TODO-DRM-007) ---

    #[pallet::storage]
    pub type EmergencyOverrideCount<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u128,
        u32,
        ValueQuery,
    >;

    #[pallet::storage]
    pub type EmergencyAuthorities<T: Config> = StorageValue<
        _,
        BoundedVec<T::AccountId, ConstU32<10>>,
        ValueQuery,
    >;

    #[pallet::storage]
    pub type ConsumerBreakGlassCount<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        (T::AccountId, u128),
        u32,
        ValueQuery,
    >;

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum FeeType { Sale, Resale, Mint }
    impl Default for FeeType { fn default() -> Self { Self::Sale } }

    // --- EVENTS ---

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        CompanyRegistered { account: T::AccountId, name: Vec<u8> },
        CompanyDeactivated { account: T::AccountId },
        CompanyActivated { account: T::AccountId },
        ProductMinted { product_id: u128, manufacturer: T::AccountId, gtin: Vec<u8>, serial_number: Vec<u8> },
        ProductBatchMinted { start_id: u128, end_id: u128, manufacturer: T::AccountId, gtin: Vec<u8>, quantity: u32 },
        ProductTransferred { product_id: u128, from: T::AccountId, to: T::AccountId, status: ProductStatus },
        ProductSold { product_id: u128, consumer: T::AccountId, price: T::Balance },
        ProductAuthenticated { product_id: u128, authenticated_by: T::AccountId },
        ProductRecalled { product_id: u128, recalled_by: T::AccountId, reason: Vec<u8>, action: RecallAction },
        RecallResolved { product_id: u128 },
        ProductRegistered { product_id: u128, consumer: T::AccountId },
        WarrantyClaimSubmitted { product_id: u128, claim_index: u32, claimant: T::AccountId },
        WarrantyClaimResolved { product_id: u128, claim_index: u32 },
        ProductListedForSale { product_id: u128, seller: T::AccountId, price: T::Balance },
        ProductListingCancelled { product_id: u128, seller: T::AccountId },
        ProductPurchased { product_id: u128, seller: T::AccountId, buyer: T::AccountId, price: T::Balance },
        FeeCollected { from: T::AccountId, product_id: u128, amount: T::Balance, fee_type: FeeType },
        FeeConfigUpdated { new_collector: T::AccountId, sale_fee: Permill },

        // --- DRM Events (v0.5) ---
        DRMConfigured { product_id: u128, manufacturer: T::AccountId, enforcement_type: DRMEnforcementType },
        DRMLocked { product_id: u128, new_state: DRMState, reason: Vec<u8> },
        DRMUnlocked { product_id: u128, new_state: DRMState },
        DRMFeatureUnlocked { product_id: u128, feature_id: u128, unlock_until: Option<BlockNumberFor<T>> },
        DRMFeatureLocked { product_id: u128, feature_id: u128 },
        DRMRepossessed { product_id: u128, from: T::AccountId, to: T::AccountId },
        DRMBurned { product_id: u128 },
        DRMEmergencyOverride { product_id: u128, actor: T::AccountId },
        DRMConsentProvided { consumer: T::AccountId, product_id: u128 },
        DRMConsentRevoked { consumer: T::AccountId, product_id: u128 },
        DRMFeatureExpired { product_id: u128, feature_id: u128 },
        DRMEmergencyAuthoritySet { authority: T::AccountId },
        DRMBreakGlassOverride { product_id: u128, consumer: T::AccountId },
        DRMAutoLocked { product_id: u128, reason: Vec<u8> },
    }

    // --- ERRORS ---

    #[pallet::error]
    pub enum Error<T> {
        AlreadyRegistered,
        NotRegistered,
        KycRequired,
        TooManyCompanies,
        NameTooLong,
        NotAuthorized,
        StringTooLong,
        DuplicateProduct,
        InvalidQuantity,
        QuantityTooLarge,
        TooManyHistoryItems,
        ProductNotFound,
        NotOwner,
        AlreadyAuthenticated,
        NotManufacturer,
        ProductNotRecalled,
        ProductAlreadyRecalled,
        CannotTransferRecalledProduct,
        ProductNotSold,
        ProductAlreadyRegistered,
        PortfolioFull,
        WarrantyNotActive,
        WarrantyExpired,
        ClaimDescriptionTooLong,
        NotProductOwner,
        ClaimNotFound,
        AlreadyListed,
        NotListed,
        CannotBuyOwnListing,
        PriceMustBePositive,
        FeeCalculationError,
        InsufficientBalanceForFee,

        // --- DRM Errors (v0.5) ---
        DRMNotEnabled,
        DRMAlreadyEnabled,
        DrmNotConfigured,
        DrmAlreadyBurned,
        DrmAlreadyUnlocked,
        DrmFeatureNotFound,
        DrmFeatureNotLocked,
        DrmFeatureAlreadyUnlocked,
        DrmCannotLock,
        DrmCannotUnlock,
        DrmNotFinancingEntity,
        DrmEmergencyOverrideLimitReached,
        DrmNotLicensed,
        DrmConsentRequired,
        DrmConsentRevokedError,
        DrmConsentAlreadyProvided,
        NotEmergencyAuthority,
        BreakGlassLimitReached,
        FeatureNotExpired,
    }

    // --- EXTRINSICS ---

    #[pallet::call]
    impl<T: Config> Pallet<T> {

        #[pallet::call_index(0)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn register_company(
            origin: OriginFor<T>,
            name: Vec<u8>,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            ensure!(T::KycProvider::is_kyc_approved(&sender), Error::<T>::KycRequired);
            ensure!(!Companies::<T>::contains_key(&sender), Error::<T>::AlreadyRegistered);
            let count = CompanyCount::<T>::get();
            ensure!(count < T::MaxCompanies::get(), Error::<T>::TooManyCompanies);
            let bounded_name: BoundedVec<u8, T::MaxNameLength> = name.clone().try_into()
                .map_err(|_| Error::<T>::NameTooLong)?;
            Companies::<T>::insert(&sender, CompanyInfo {
                account: sender.clone(),
                name: bounded_name,
                is_active: true,
                registered_at: frame_system::Pallet::<T>::block_number().try_into().unwrap_or(0),
            });
            CompanyCount::<T>::set(count.saturating_add(1));
            Self::deposit_event(Event::CompanyRegistered { account: sender, name });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn deactivate_company(origin: OriginFor<T>) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut company = Companies::<T>::get(&sender).ok_or(Error::<T>::NotRegistered)?;
            company.is_active = false;
            Companies::<T>::insert(&sender, company);
            Self::deposit_event(Event::CompanyDeactivated { account: sender });
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn activate_company(origin: OriginFor<T>) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut company = Companies::<T>::get(&sender).ok_or(Error::<T>::NotRegistered)?;
            company.is_active = true;
            Companies::<T>::insert(&sender, company);
            Self::deposit_event(Event::CompanyActivated { account: sender });
            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(Weight::from_parts(100_000_000, 0))]
        pub fn mint_product(
            origin: OriginFor<T>,
            gtin: Vec<u8>,
            serial_number: Vec<u8>,
            batch_id: Vec<u8>,
            name: Vec<u8>,
            category: ProductCategory,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let company = Companies::<T>::get(&sender).ok_or(Error::<T>::NotRegistered)?;
            ensure!(company.is_active, Error::<T>::NotAuthorized);
            let b_gtin: BoundedVec<u8, T::MaxStringLength> = gtin.clone().try_into().map_err(|_| Error::<T>::StringTooLong)?;
            let b_serial: BoundedVec<u8, T::MaxStringLength> = serial_number.clone().try_into().map_err(|_| Error::<T>::StringTooLong)?;
            let b_batch: BoundedVec<u8, T::MaxStringLength> = batch_id.try_into().map_err(|_| Error::<T>::StringTooLong)?;
            let b_name: BoundedVec<u8, T::MaxStringLength> = name.try_into().map_err(|_| Error::<T>::StringTooLong)?;
            ensure!(!ProductLookup::<T>::contains_key((&b_gtin, &b_serial)), Error::<T>::DuplicateProduct);
            let product_id = NextProductId::<T>::get();
            let mut custody_chain = BoundedVec::default();
            custody_chain.try_push(Self::create_initial_custody(sender.clone())).map_err(|_| Error::<T>::TooManyHistoryItems)?;
            Products::<T>::insert(product_id, ProductNFT {
                product_id,
                gtin: b_gtin.clone(),
                serial_number: b_serial.clone(),
                batch_id: b_batch,
                name: b_name,
                category,
                manufacturer: sender.clone(),
                manufactured_at: frame_system::Pallet::<T>::block_number(),
                current_owner: sender.clone(),
                status: ProductStatus::InProduction,
                custody_chain,
                sale_price: None,
                warranty: None,
                drm: None,
            });
            ProductLookup::<T>::insert((b_gtin, b_serial), product_id);
            NextProductId::<T>::set(product_id.saturating_add(1));
            Self::deposit_event(Event::ProductMinted { product_id, manufacturer: sender, gtin, serial_number });
            Ok(())
        }

        #[pallet::call_index(4)]
        #[pallet::weight(Weight::from_parts(500_000_000, 0))]
        pub fn batch_mint_products(
            origin: OriginFor<T>,
            gtin: Vec<u8>,
            batch_id: Vec<u8>,
            name: Vec<u8>,
            category: ProductCategory,
            quantity: u32,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let company = Companies::<T>::get(&sender).ok_or(Error::<T>::NotRegistered)?;
            ensure!(company.is_active, Error::<T>::NotAuthorized);
            ensure!(quantity > 0, Error::<T>::InvalidQuantity);
            ensure!(quantity <= 1000, Error::<T>::QuantityTooLarge);
            let b_gtin: BoundedVec<u8, T::MaxStringLength> = gtin.clone().try_into().map_err(|_| Error::<T>::StringTooLong)?;
            let b_batch: BoundedVec<u8, T::MaxStringLength> = batch_id.try_into().map_err(|_| Error::<T>::StringTooLong)?;
            let b_name: BoundedVec<u8, T::MaxStringLength> = name.try_into().map_err(|_| Error::<T>::StringTooLong)?;
            let start_id = NextProductId::<T>::get();
            let mut current_id = start_id;
            for i in 0..quantity {
                let mut serial_vec = b_batch.to_vec();
                serial_vec.extend_from_slice(b"-");
                serial_vec.extend_from_slice(alloc::format!("{}", i).as_bytes());
                let b_serial: BoundedVec<u8, T::MaxStringLength> = serial_vec.try_into().map_err(|_| Error::<T>::StringTooLong)?;
                if ProductLookup::<T>::contains_key((b_gtin.clone(), b_serial.clone())) { continue; }
                let mut custody_chain = BoundedVec::default();
                custody_chain.try_push(Self::create_initial_custody(sender.clone())).map_err(|_| Error::<T>::TooManyHistoryItems)?;
                Products::<T>::insert(current_id, ProductNFT {
                    product_id: current_id,
                    gtin: b_gtin.clone(),
                    serial_number: b_serial.clone(),
                    batch_id: b_batch.clone(),
                    name: b_name.clone(),
                    category: category.clone(),
                    manufacturer: sender.clone(),
                    manufactured_at: frame_system::Pallet::<T>::block_number(),
                    current_owner: sender.clone(),
                    status: ProductStatus::InProduction,
                    custody_chain,
                    sale_price: None,
                    warranty: None,
                    drm: None,
                });
                ProductLookup::<T>::insert((b_gtin.clone(), b_serial.clone()), current_id);
                current_id = current_id.saturating_add(1);
            }
            NextProductId::<T>::set(current_id);
            Self::deposit_event(Event::ProductBatchMinted {
                start_id,
                end_id: current_id.saturating_sub(1),
                manufacturer: sender,
                gtin,
                quantity,
            });
            Ok(())
        }

        #[pallet::call_index(5)]
        #[pallet::weight(Weight::from_parts(80_000_000, 0))]
        pub fn transfer(
            origin: OriginFor<T>,
            product_id: u128,
            to: T::AccountId,
            new_status: ProductStatus,
            latitude: i32,
            longitude: i32,
            location_description: Vec<u8>,
            action: CustodyAction,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.current_owner == sender, Error::<T>::NotOwner);
            if RecalledProducts::<T>::contains_key(&product_id) && new_status != ProductStatus::EndOfLife {
                return Err(Error::<T>::CannotTransferRecalledProduct.into());
            }
            let old_owner = product.current_owner.clone();
            product.current_owner = to.clone();
            product.status = new_status.clone();
            let b_loc: BoundedVec<u8, T::MaxStringLength> = location_description.try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;
            product.custody_chain.try_push(CustodyRecord {
                owner: to.clone(),
                location: Location { latitude, longitude, description: b_loc },
                timestamp: frame_system::Pallet::<T>::block_number(),
                action,
            }).map_err(|_| Error::<T>::TooManyHistoryItems)?;
            Products::<T>::insert(product_id, product);
            Self::deposit_event(Event::ProductTransferred { product_id, from: old_owner, to, status: new_status });
            Ok(())
        }

        #[pallet::call_index(6)]
        #[pallet::weight(Weight::from_parts(120_000_000, 0))]
        pub fn sell_to_consumer(
            origin: OriginFor<T>,
            product_id: u128,
            consumer: T::AccountId,
            price: T::Balance,
            warranty_duration: BlockNumberFor<T>,
            latitude: i32,
            longitude: i32,
            store_description: Vec<u8>,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.current_owner == sender, Error::<T>::NotOwner);
            ensure!(!RecalledProducts::<T>::contains_key(&product_id), Error::<T>::CannotTransferRecalledProduct);
            product.current_owner = consumer.clone();
            product.status = ProductStatus::Sold;
            product.sale_price = Some(price);
            if product.drm.is_some() {
                ensure!(Self::has_drm_consent(&consumer, &product_id), Error::<T>::DrmConsentRequired);
            }
            if warranty_duration != 0u32.into() {
                product.warranty = Some(WarrantyInfo {
                    duration: warranty_duration,
                    start_block: frame_system::Pallet::<T>::block_number(),
                });
            }
            let b_loc: BoundedVec<u8, T::MaxStringLength> = store_description.try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;
            product.custody_chain.try_push(CustodyRecord {
                owner: consumer.clone(),
                location: Location { latitude, longitude, description: b_loc },
                timestamp: frame_system::Pallet::<T>::block_number(),
                action: CustodyAction::Sold,
            }).map_err(|_| Error::<T>::TooManyHistoryItems)?;
            Products::<T>::insert(product_id, product);
            Self::charge_fee(&sender, product_id, price, FeeType::Sale)?;
            Self::deposit_event(Event::ProductSold { product_id, consumer, price });
            Ok(())
        }

        // =====================================================================
        // AUTHENTICATE PRODUCT (TODO-013)
        // =====================================================================

        #[pallet::call_index(7)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn authenticate_product(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.manufacturer == sender, Error::<T>::NotManufacturer);
            ensure!(!Authentications::<T>::contains_key(&product_id), Error::<T>::AlreadyAuthenticated);
            Authentications::<T>::insert(&product_id, AuthenticationRecord {
                authenticated_by: sender.clone(),
                authenticated_at: frame_system::Pallet::<T>::block_number(),
                method: AuthMethod::ManufacturerVerification,
            });
            Self::deposit_event(Event::ProductAuthenticated { product_id, authenticated_by: sender });
            Ok(())
        }

        // =====================================================================
        // RECALL MANAGEMENT (TODO-014)
        // =====================================================================

        #[pallet::call_index(8)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn recall_product(
            origin: OriginFor<T>,
            product_id: u128,
            reason: Vec<u8>,
            action: RecallAction,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.manufacturer == sender, Error::<T>::NotManufacturer);
            ensure!(!RecalledProducts::<T>::contains_key(&product_id), Error::<T>::ProductAlreadyRecalled);
            let b_reason: BoundedVec<u8, T::MaxStringLength> = reason.clone().try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;
            let action_clone = action.clone();
            RecalledProducts::<T>::insert(&product_id, RecallInfo {
                recalled_by: sender.clone(),
                recalled_at: frame_system::Pallet::<T>::block_number(),
                reason: b_reason,
                action,
                is_resolved: false,
                resolved_at: None,
            });
            let mut product = product;
            product.status = ProductStatus::Recalled;
            Products::<T>::insert(product_id, product);
            Self::deposit_event(Event::ProductRecalled { product_id, recalled_by: sender, reason, action: action_clone });
            Ok(())
        }

        #[pallet::call_index(9)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn resolve_recall(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.manufacturer == sender, Error::<T>::NotManufacturer);
            let mut recall = RecalledProducts::<T>::get(&product_id).ok_or(Error::<T>::ProductNotRecalled)?;
            recall.is_resolved = true;
            recall.resolved_at = Some(frame_system::Pallet::<T>::block_number());
            RecalledProducts::<T>::insert(&product_id, recall);
            let mut product = product;
            product.status = ProductStatus::EndOfLife;
            Products::<T>::insert(product_id, product);
            Self::deposit_event(Event::RecallResolved { product_id });
            Ok(())
        }

        // =====================================================================
        // CONSUMER REGISTRATION (TODO-007)
        // =====================================================================

        #[pallet::call_index(10)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn register_product(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.status == ProductStatus::Sold, Error::<T>::ProductNotSold);
            ensure!(product.current_owner == sender, Error::<T>::NotOwner);
            let mut portfolio = ConsumerPortfolio::<T>::get(&sender);
            if portfolio.contains(&product_id) {
                return Err(Error::<T>::ProductAlreadyRegistered.into());
            }
            portfolio.try_push(product_id).map_err(|_| Error::<T>::PortfolioFull)?;
            ConsumerPortfolio::<T>::insert(&sender, portfolio);
            Self::deposit_event(Event::ProductRegistered { product_id, consumer: sender });
            Ok(())
        }

        // =====================================================================
        // WARRANTY CLAIMS (TODO-015)
        // =====================================================================

        #[pallet::call_index(11)]
        #[pallet::weight(Weight::from_parts(70_000_000, 0))]
        pub fn submit_warranty_claim(
            origin: OriginFor<T>,
            product_id: u128,
            description: Vec<u8>,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.current_owner == sender, Error::<T>::NotProductOwner);
            let warranty = product.warranty.as_ref().ok_or(Error::<T>::WarrantyNotActive)?;
            let current_block = frame_system::Pallet::<T>::block_number();
            let expiry = warranty.start_block.saturating_add(warranty.duration);
            ensure!(current_block <= expiry, Error::<T>::WarrantyExpired);
            let b_desc: BoundedVec<u8, T::MaxClaimDescriptionLength> = description.clone().try_into()
                .map_err(|_| Error::<T>::ClaimDescriptionTooLong)?;
            let claim_index = WarrantyClaimCount::<T>::get();
            WarrantyClaims::<T>::insert((product_id, claim_index), WarrantyClaim {
                claimant: sender.clone(),
                submitted_at: current_block,
                description: b_desc,
                is_resolved: false,
                resolution: None,
                resolved_at: None,
            });
            WarrantyClaimCount::<T>::set(claim_index.saturating_add(1));
            Self::deposit_event(Event::WarrantyClaimSubmitted { product_id, claim_index, claimant: sender });
            Ok(())
        }

        #[pallet::call_index(12)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn resolve_warranty_claim(
            origin: OriginFor<T>,
            product_id: u128,
            claim_index: u32,
            resolution: Vec<u8>,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.manufacturer == sender, Error::<T>::NotManufacturer);
            let mut claim = WarrantyClaims::<T>::get((product_id, claim_index)).ok_or(Error::<T>::ClaimNotFound)?;
            let b_res: BoundedVec<u8, T::MaxClaimDescriptionLength> = resolution.try_into()
                .map_err(|_| Error::<T>::ClaimDescriptionTooLong)?;
            claim.is_resolved = true;
            claim.resolution = Some(b_res);
            claim.resolved_at = Some(frame_system::Pallet::<T>::block_number());
            WarrantyClaims::<T>::insert((product_id, claim_index), claim);
            Self::deposit_event(Event::WarrantyClaimResolved { product_id, claim_index });
            Ok(())
        }

        // =====================================================================
        // PEER-TO-PEER RESALE (TODO-016)
        // =====================================================================

        #[pallet::call_index(13)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn list_for_sale(
            origin: OriginFor<T>,
            product_id: u128,
            price: T::Balance,
            royalty_percent: Option<u8>,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.current_owner == sender, Error::<T>::NotOwner);
            ensure!(!MarketListings::<T>::contains_key(&product_id), Error::<T>::AlreadyListed);
            ensure!(!RecalledProducts::<T>::contains_key(&product_id), Error::<T>::CannotTransferRecalledProduct);
            ensure!(price > 0u32.into(), Error::<T>::PriceMustBePositive);
            MarketListings::<T>::insert(&product_id, MarketListing {
                seller: sender.clone(),
                price,
                listed_at: frame_system::Pallet::<T>::block_number(),
                royalty_percent,
            });
            let mut product = product;
            product.status = ProductStatus::ListedForResale;
            Products::<T>::insert(product_id, product);
            Self::deposit_event(Event::ProductListedForSale { product_id, seller: sender, price });
            Ok(())
        }

        #[pallet::call_index(14)]
        #[pallet::weight(Weight::from_parts(100_000_000, 0))]
        pub fn buy_listing(
            origin: OriginFor<T>,
            product_id: u128,
            latitude: i32,
            longitude: i32,
            location_description: Vec<u8>,
        ) -> DispatchResult {
            let buyer = ensure_signed(origin)?;
            let listing = MarketListings::<T>::get(&product_id).ok_or(Error::<T>::NotListed)?;
            ensure!(buyer != listing.seller, Error::<T>::CannotBuyOwnListing);
            let mut product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            let old_owner = product.current_owner.clone();
            product.current_owner = buyer.clone();
            product.status = ProductStatus::Sold;
            product.sale_price = Some(listing.price);
            let b_loc: BoundedVec<u8, T::MaxStringLength> = location_description.try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;
            product.custody_chain.try_push(CustodyRecord {
                owner: buyer.clone(),
                location: Location { latitude, longitude, description: b_loc },
                timestamp: frame_system::Pallet::<T>::block_number(),
                action: CustodyAction::Sold,
            }).map_err(|_| Error::<T>::TooManyHistoryItems)?;
            Products::<T>::insert(product_id, product);
            MarketListings::<T>::remove(&product_id);
            let mut seller_portfolio = ConsumerPortfolio::<T>::get(&old_owner);
            seller_portfolio.retain(|id| id != &product_id);
            ConsumerPortfolio::<T>::insert(&old_owner, seller_portfolio);
            let mut buyer_portfolio = ConsumerPortfolio::<T>::get(&buyer);
            let _ = buyer_portfolio.try_push(product_id);
            ConsumerPortfolio::<T>::insert(&buyer, buyer_portfolio);
            Self::charge_fee(&buyer, product_id, listing.price, FeeType::Resale)?;
            Self::deposit_event(Event::ProductPurchased {
                product_id, seller: listing.seller, buyer, price: listing.price,
            });
            Ok(())
        }

        #[pallet::call_index(15)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn cancel_listing(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let listing = MarketListings::<T>::get(&product_id).ok_or(Error::<T>::NotListed)?;
            ensure!(sender == listing.seller, Error::<T>::NotAuthorized);
            MarketListings::<T>::remove(&product_id);
            let mut product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            product.status = ProductStatus::Sold;
            Products::<T>::insert(product_id, product);
            Self::deposit_event(Event::ProductListingCancelled { product_id, seller: sender });
            Ok(())
        }

        #[pallet::call_index(16)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn set_fee_config(
            origin: OriginFor<T>,
            fee_collector: T::AccountId,
            sale_fee_rate: Permill,
            resale_fee_rate: Permill,
            mint_fee_rate: Permill,
        ) -> DispatchResult {
            ensure_root(origin)?;
            ensure!(sale_fee_rate <= Permill::from_percent(10), Error::<T>::NotAuthorized);
            let new_collector = fee_collector.clone();
            FeeConfig::<T>::put(FeeConfiguration {
                fee_collector,
                sale_fee_rate,
                resale_fee_rate,
                mint_fee_rate,
            });
            Self::deposit_event(Event::FeeConfigUpdated { new_collector, sale_fee: sale_fee_rate });
            Ok(())
        }

        // =====================================================================
        // DRM EXTRINSICS (v0.5)
        // =====================================================================

        #[pallet::call_index(17)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn set_drm_config(
            origin: OriginFor<T>,
            product_id: u128,
            enforcement_type: DRMEnforcementType,
            payment_token_id: u32,
            max_feature_count: u32,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.manufacturer == sender, Error::<T>::NotManufacturer);
            ensure!(product.drm.is_none(), Error::<T>::DRMAlreadyEnabled);
            let et = enforcement_type.clone();
            let drm_status = DRMStatus {
                drm_config: DRMConfig {
                    drm_enabled: true,
                    enforcement_type,
                    payment_token_id,
                    max_feature_count,
                },
                drm_state: DRMState::Unlocked,
                features: BoundedVec::default(),
                enforcement_history: BoundedVec::default(),
            };
            let mut product = product;
            let drm_clone = drm_status.clone();
            product.drm = Some(drm_status);
            Products::<T>::insert(product_id, product);
            ProductDRM::<T>::insert(product_id, drm_clone);
            Self::deposit_event(Event::DRMConfigured {
                product_id,
                manufacturer: sender,
                enforcement_type: et,
            });
            Ok(())
        }

        #[pallet::call_index(18)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn lock_product(
            origin: OriginFor<T>,
            product_id: u128,
            reason: Vec<u8>,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.manufacturer == sender, Error::<T>::NotManufacturer);
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            ensure!(drm.drm_state != DRMState::Burned, Error::<T>::DrmAlreadyBurned);
            let old_state = drm.drm_state.clone();
            let new_state = match drm.drm_config.enforcement_type {
                DRMEnforcementType::FeatureOnly => DRMState::FeatureLocked,
                _ => DRMState::FullyLocked,
            };
            drm.drm_state = new_state.clone();
            drm.enforcement_history.try_push(EnforcementRecord {
                action: EnforcementAction::FullLock,
                from: old_state,
                to: new_state.clone(),
                actor: sender.clone(),
                block: frame_system::Pallet::<T>::block_number(),
            }).ok();
            ProductDRM::<T>::insert(product_id, drm);
            Self::deposit_event(Event::DRMLocked { product_id, new_state, reason });
            Ok(())
        }

        #[pallet::call_index(19)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn unlock_product(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.manufacturer == sender, Error::<T>::NotManufacturer);
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            ensure!(drm.drm_state != DRMState::Unlocked, Error::<T>::DrmAlreadyUnlocked);
            ensure!(drm.drm_state != DRMState::Burned, Error::<T>::DrmAlreadyBurned);
            let old_state = drm.drm_state.clone();
            drm.drm_state = DRMState::Unlocked;
            drm.enforcement_history.try_push(EnforcementRecord {
                action: EnforcementAction::Unlock,
                from: old_state,
                to: DRMState::Unlocked,
                actor: sender.clone(),
                block: frame_system::Pallet::<T>::block_number(),
            }).ok();
            ProductDRM::<T>::insert(product_id, drm);
            Self::deposit_event(Event::DRMUnlocked { product_id, new_state: DRMState::Unlocked });
            Ok(())
        }

        #[pallet::call_index(20)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn unlock_feature(
            origin: OriginFor<T>,
            product_id: u128,
            feature_id: u128,
            duration_blocks: BlockNumberFor<T>,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.current_owner == sender || product.manufacturer == sender, Error::<T>::NotAuthorized);
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            ensure!(drm.drm_state != DRMState::Burned, Error::<T>::DrmAlreadyBurned);
            let unlock_block = frame_system::Pallet::<T>::block_number().saturating_add(duration_blocks);
            let mut found = false;
            for feature in drm.features.iter_mut() {
                if feature.feature_id == feature_id {
                    feature.state = FeatureState::Unlocked;
                    feature.unlock_until = Some(unlock_block);
                    found = true;
                    break;
                }
            }
            if !found {
                drm.features.try_push(FeatureLock {
                    feature_id,
                    state: FeatureState::Unlocked,
                    unlock_until: Some(unlock_block),
                }).map_err(|_| Error::<T>::DrmFeatureNotFound)?;
            }
            if drm.drm_state == DRMState::FeatureLocked {
                drm.drm_state = DRMState::Licensed;
            }
            ProductDRM::<T>::insert(product_id, drm);
            Self::deposit_event(Event::DRMFeatureUnlocked {
                product_id,
                feature_id,
                unlock_until: Some(unlock_block),
            });
            Ok(())
        }

        #[pallet::call_index(21)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn lock_feature(
            origin: OriginFor<T>,
            product_id: u128,
            feature_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.manufacturer == sender, Error::<T>::NotManufacturer);
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            for feature in drm.features.iter_mut() {
                if feature.feature_id == feature_id {
                    feature.state = FeatureState::Locked;
                    feature.unlock_until = None;
                    ProductDRM::<T>::insert(product_id, drm);
                    Self::deposit_event(Event::DRMFeatureLocked { product_id, feature_id });
                    return Ok(());
                }
            }
            Err(Error::<T>::DrmFeatureNotFound.into())
        }

        #[pallet::call_index(22)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn repossess_product(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            ensure!(product.manufacturer == sender, Error::<T>::NotManufacturer);
            let old_owner = product.current_owner.clone();
            let manufacturer = product.manufacturer.clone();
            let old_state = drm.drm_state.clone();
            product.current_owner = manufacturer.clone();
            drm.drm_state = DRMState::Repossessed;
            drm.enforcement_history.try_push(EnforcementRecord {
                action: EnforcementAction::Repossess,
                from: old_state,
                to: DRMState::Repossessed,
                actor: sender.clone(),
                block: frame_system::Pallet::<T>::block_number(),
            }).ok();
            Products::<T>::insert(product_id, product);
            ProductDRM::<T>::insert(product_id, drm);
            Self::deposit_event(Event::DRMRepossessed {
                product_id,
                from: old_owner,
                to: manufacturer,
            });
            Ok(())
        }

        #[pallet::call_index(23)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn burn_drm(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.manufacturer == sender || product.current_owner == sender, Error::<T>::NotAuthorized);
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            ensure!(drm.drm_state != DRMState::Burned, Error::<T>::DrmAlreadyBurned);
            let old_state = drm.drm_state.clone();
            drm.drm_state = DRMState::Burned;
            drm.enforcement_history.try_push(EnforcementRecord {
                action: EnforcementAction::Burn,
                from: old_state,
                to: DRMState::Burned,
                actor: sender.clone(),
                block: frame_system::Pallet::<T>::block_number(),
            }).ok();
            ProductDRM::<T>::insert(product_id, drm);
            Self::deposit_event(Event::DRMBurned { product_id });
            Ok(())
        }

        #[pallet::call_index(24)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn emergency_drm_override(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            let is_authority = EmergencyAuthorities::<T>::get().into_iter().any(|a| a == sender);
            ensure!(is_authority, Error::<T>::NotEmergencyAuthority);
            let count = EmergencyOverrideCount::<T>::get(&product_id);
            ensure!(count < 3, Error::<T>::DrmEmergencyOverrideLimitReached);
            EmergencyOverrideCount::<T>::insert(&product_id, count.saturating_add(1));
            let old_state = drm.drm_state.clone();
            drm.drm_state = DRMState::Unlocked;
            drm.enforcement_history.try_push(EnforcementRecord {
                action: EnforcementAction::EmergencyOverride,
                from: old_state,
                to: DRMState::Unlocked,
                actor: sender.clone(),
                block: frame_system::Pallet::<T>::block_number(),
            }).ok();
            ProductDRM::<T>::insert(product_id, drm);
            Self::deposit_event(Event::DRMEmergencyOverride { product_id, actor: sender });
            Ok(())
        }

        // =====================================================================
        // DRM CONSUMER CONSENT (TODO-DRM-006)
        // =====================================================================

        #[pallet::call_index(25)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn provide_drm_consent(
            origin: OriginFor<T>,
            product_id: u128,
            terms_hash: BlockNumberFor<T>,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            let drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            let key = (sender.clone(), product_id);
            ensure!(!DrmConsents::<T>::contains_key(&key), Error::<T>::DrmConsentAlreadyProvided);
            DrmConsents::<T>::insert(&key, DrmConsentInfo {
                consented_at: frame_system::Pallet::<T>::block_number(),
                terms_hash,
                is_active: true,
            });
            Self::deposit_event(Event::DRMConsentProvided { consumer: sender, product_id });
            Ok(())
        }

        #[pallet::call_index(26)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn revoke_drm_consent(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let key = (sender.clone(), product_id);
            let mut consent = DrmConsents::<T>::get(&key).ok_or(Error::<T>::DrmConsentRevokedError)?;
            consent.is_active = false;
            DrmConsents::<T>::insert(&key, consent);
            Self::deposit_event(Event::DRMConsentRevoked { consumer: sender, product_id });
            Ok(())
        }

        #[pallet::call_index(27)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn set_emergency_authority(
            origin: OriginFor<T>,
            authority: T::AccountId,
        ) -> DispatchResult {
            ensure_root(origin)?;
            let mut authorities = EmergencyAuthorities::<T>::get();
            if !authorities.contains(&authority) {
                authorities.try_push(authority.clone()).ok();
            }
            EmergencyAuthorities::<T>::put(authorities);
            Self::deposit_event(Event::DRMEmergencyAuthoritySet { authority });
            Ok(())
        }

        #[pallet::call_index(28)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn consumer_break_glass_override(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.current_owner == sender, Error::<T>::NotOwner);
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            let glass_key = (sender.clone(), product_id);
            let glass_count = ConsumerBreakGlassCount::<T>::get(&glass_key);
            ensure!(glass_count < 1, Error::<T>::BreakGlassLimitReached);
            ConsumerBreakGlassCount::<T>::insert(&glass_key, 1u32);
            let old_state = drm.drm_state.clone();
            drm.drm_state = DRMState::Unlocked;
            drm.enforcement_history.try_push(EnforcementRecord {
                action: EnforcementAction::EmergencyOverride,
                from: old_state,
                to: DRMState::Unlocked,
                actor: sender.clone(),
                block: frame_system::Pallet::<T>::block_number(),
            }).ok();
            ProductDRM::<T>::insert(product_id, drm);
            Self::deposit_event(Event::DRMBreakGlassOverride { product_id, consumer: sender });
            Ok(())
        }

        // =====================================================================
        // DRM AUTO-EXPIRY / CHECK EXPIRED FEATURES (TODO-DRM-003)
        // =====================================================================

        #[pallet::call_index(29)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn expire_feature(
            origin: OriginFor<T>,
            product_id: u128,
            feature_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            ensure!(product.manufacturer == sender || product.current_owner == sender, Error::<T>::NotAuthorized);
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            let current_block = frame_system::Pallet::<T>::block_number();
            for feature in drm.features.iter_mut() {
                if feature.feature_id == feature_id {
                    if let Some(until) = feature.unlock_until {
                        ensure!(current_block > until, Error::<T>::FeatureNotExpired);
                    }
                    feature.state = FeatureState::Locked;
                    feature.unlock_until = None;
                    let any_unlocked = drm.features.iter().any(|f| f.state == FeatureState::Unlocked);
                    if !any_unlocked && drm.drm_state == DRMState::Licensed {
                        drm.drm_state = DRMState::FeatureLocked;
                    }
                    ProductDRM::<T>::insert(product_id, drm);
                    Self::deposit_event(Event::DRMFeatureExpired { product_id, feature_id });
                    return Ok(());
                }
            }
            Err(Error::<T>::DrmFeatureNotFound.into())
        }
    }

    impl<T: Config> Pallet<T> {
        fn charge_fee(
            from: &T::AccountId,
            product_id: u128,
            amount: T::Balance,
            fee_type: FeeType,
        ) -> DispatchResult {
            if amount.is_zero() { return Ok(()); }
            let config = FeeConfig::<T>::get().unwrap_or(FeeConfiguration {
                fee_collector: T::TreasuryAccount::get(),
                sale_fee_rate: Permill::from_parts(2500),
                resale_fee_rate: Permill::from_parts(2500),
                mint_fee_rate: Permill::from_parts(1000),
            });
            let fee = match fee_type {
                FeeType::Sale => config.sale_fee_rate,
                FeeType::Resale => config.resale_fee_rate,
                FeeType::Mint => config.mint_fee_rate,
            };
            let fee_amount = fee.mul_floor(amount);
            if fee_amount.is_zero() { return Ok(()); }
            T::NativeCurrency::transfer(from, &config.fee_collector, fee_amount, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalanceForFee)?;
            Self::deposit_event(Event::FeeCollected {
                from: from.clone(),
                product_id,
                amount: fee_amount,
                fee_type,
            });
            Ok(())
        }

        fn create_initial_custody(owner: T::AccountId) -> CustodyRecord<T::AccountId, BlockNumberFor<T>, BoundedVec<u8, T::MaxStringLength>> {
            CustodyRecord {
                owner,
                location: Location {
                    latitude: 0,
                    longitude: 0,
                    description: BoundedVec::default(),
                },
                timestamp: frame_system::Pallet::<T>::block_number(),
                action: CustodyAction::Manufactured,
            }
        }

        pub fn is_product_authenticated(product_id: &u128) -> bool {
            Authentications::<T>::contains_key(product_id)
        }

        pub fn get_authentication(product_id: &u128) -> Option<AuthenticationRecord<T::AccountId, BlockNumberFor<T>>> {
            Authentications::<T>::get(product_id)
        }

        pub fn is_product_recalled(product_id: &u128) -> bool {
            if let Some(recall) = RecalledProducts::<T>::get(product_id) {
                !recall.is_resolved
            } else {
                false
            }
        }

        pub fn get_recall_info(product_id: &u128) -> Option<RecallInfo<T::AccountId, BlockNumberFor<T>, BoundedVec<u8, T::MaxStringLength>>> {
            RecalledProducts::<T>::get(product_id)
        }

        pub fn is_warranty_valid(product_id: &u128) -> bool {
            if let Some(product) = Products::<T>::get(product_id) {
                if let Some(warranty) = product.warranty {
                    let expiry = warranty.start_block.saturating_add(warranty.duration);
                    return frame_system::Pallet::<T>::block_number() <= expiry;
                }
            }
            false
        }

        pub fn get_consumer_portfolio(consumer: &T::AccountId) -> BoundedVec<u128, T::MaxPortfolioSize> {
            ConsumerPortfolio::<T>::get(consumer)
        }

        pub fn get_listing(product_id: &u128) -> Option<MarketListing<T::AccountId, T::Balance, BlockNumberFor<T>>> {
            MarketListings::<T>::get(product_id)
        }

        // --- DRM PUBLIC HELPERS ---

        pub fn has_drm_consent(consumer: &T::AccountId, product_id: &u128) -> bool {
            if let Some(consent) = DrmConsents::<T>::get((consumer.clone(), *product_id)) {
                consent.is_active
            } else {
                false
            }
        }

        pub fn is_drm_configured(product_id: &u128) -> bool {
            ProductDRM::<T>::contains_key(product_id)
        }

        pub fn get_drm_status(product_id: &u128) -> Option<DRMStatus<T::AccountId, BlockNumberFor<T>>> {
            ProductDRM::<T>::get(product_id)
        }

        pub fn is_drm_state(product_id: &u128, state: &DRMState) -> bool {
            if let Some(drm) = ProductDRM::<T>::get(product_id) {
                drm.drm_state == *state
            } else {
                false
            }
        }

        // --- INTERNAL DRM OPERATIONS (for cross-pallet calls) ---

        pub fn internal_lock_product_for_non_payment(product_id: u128) -> DispatchResult {
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            ensure!(drm.drm_state != DRMState::Burned, Error::<T>::DrmAlreadyBurned);
            let old_state = drm.drm_state.clone();
            let new_state = match drm.drm_config.enforcement_type {
                DRMEnforcementType::FeatureOnly => DRMState::FeatureLocked,
                _ => DRMState::FullyLocked,
            };
            drm.drm_state = new_state.clone();
            drm.enforcement_history.try_push(EnforcementRecord {
                action: EnforcementAction::MissedPayment,
                from: old_state,
                to: new_state.clone(),
                actor: T::TreasuryAccount::get(),
                block: frame_system::Pallet::<T>::block_number(),
            }).ok();
            ProductDRM::<T>::insert(product_id, drm);
            Self::deposit_event(Event::DRMLocked { product_id, new_state, reason: b"Non-payment".to_vec() });
            Ok(())
        }

        pub fn internal_unlock_product(product_id: u128) -> DispatchResult {
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            ensure!(drm.drm_state != DRMState::Unlocked, Error::<T>::DrmAlreadyUnlocked);
            ensure!(drm.drm_state != DRMState::Burned, Error::<T>::DrmAlreadyBurned);
            let old_state = drm.drm_state.clone();
            drm.drm_state = DRMState::Unlocked;
            drm.enforcement_history.try_push(EnforcementRecord {
                action: EnforcementAction::Unlock,
                from: old_state,
                to: DRMState::Unlocked,
                actor: T::TreasuryAccount::get(),
                block: frame_system::Pallet::<T>::block_number(),
            }).ok();
            ProductDRM::<T>::insert(product_id, drm);
            Self::deposit_event(Event::DRMUnlocked { product_id, new_state: DRMState::Unlocked });
            Ok(())
        }

        pub fn internal_repossess_product(product_id: u128, to: T::AccountId) -> DispatchResult {
            let mut product = Products::<T>::get(product_id).ok_or(Error::<T>::ProductNotFound)?;
            let mut drm = ProductDRM::<T>::get(&product_id).ok_or(Error::<T>::DrmNotConfigured)?;
            ensure!(drm.drm_config.drm_enabled, Error::<T>::DRMNotEnabled);
            let old_owner = product.current_owner.clone();
            let old_state = drm.drm_state.clone();
            let to_clone = to.clone();
            product.current_owner = to_clone;
            drm.drm_state = DRMState::Repossessed;
            drm.enforcement_history.try_push(EnforcementRecord {
                action: EnforcementAction::Repossess,
                from: old_state,
                to: DRMState::Repossessed,
                actor: T::TreasuryAccount::get(),
                block: frame_system::Pallet::<T>::block_number(),
            }).ok();
            Products::<T>::insert(product_id, product);
            ProductDRM::<T>::insert(product_id, drm);
            Self::deposit_event(Event::DRMRepossessed {
                product_id,
                from: old_owner,
                to,
            });
            Ok(())
        }

        pub fn internal_is_drm_enabled(product_id: &u128) -> bool {
            if let Some(drm) = ProductDRM::<T>::get(product_id) {
                drm.drm_config.drm_enabled && drm.drm_state != DRMState::Burned
            } else {
                false
            }
        }

        pub fn internal_is_product_owner(product_id: &u128, who: &T::AccountId) -> bool {
            if let Some(product) = Products::<T>::get(product_id) {
                product.current_owner == *who
            } else {
                false
            }
        }

        /// Returns the current owner of a product, if it exists.
        pub fn internal_get_product_owner(product_id: &u128) -> Option<T::AccountId> {
            Products::<T>::get(product_id).map(|p| p.current_owner)
        }

        /// Returns whether the product has been authenticated by its manufacturer.
        pub fn internal_is_authenticated(product_id: &u128) -> bool {
            Authentications::<T>::contains_key(product_id)
        }

        /// Returns the current status of the product, if it exists.
        pub fn internal_get_product_status(product_id: &u128) -> Option<ProductStatus> {
            Products::<T>::get(product_id).map(|p| p.status)
        }
    }
}
