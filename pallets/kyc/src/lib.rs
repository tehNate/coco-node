#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(feature = "std")]
extern crate std;

// # KYC Pallet for CoCo Substrate Chain
// 
// A pallet for managing Know Your Customer (KYC) verification.
// Only KYC-approved addresses can receive yield distributions and participate in
// regulated financial products (CoCo-K staking).

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

#[cfg(feature = "runtime-benchmarks")]
mod benchmarking;

pub mod weights;

use frame_support::{
    dispatch::DispatchResult,
    ensure,
    pallet_prelude::*,
};
use frame_system::pallet_prelude::*;
use scale_info::TypeInfo;
use sp_runtime::traits::{AtLeast32BitUnsigned, Saturating, Zero, SaturatedConversion};
use sp_runtime::traits::Member;
use sp_std::vec::Vec;
use codec::DecodeWithMemTracking;

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_support::pallet_prelude::*;
    use frame_system::pallet_prelude::*;

    /// KYC Provider information
    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Default, Debug, TypeInfo, MaxEncodedLen)]
    pub struct KycProviderInfo<AccountId> {
        /// Provider account
        pub account: AccountId,
        /// Whether the provider is active
        pub is_active: bool,
    }

    /// KYC approval information
    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Default, Debug, TypeInfo, MaxEncodedLen)]
    pub struct KycApproval<AccountId, BlockNumber> {
        pub approved_at: BlockNumber,
        pub approved_by: AccountId,
        /// Whether the approval is still valid
        pub is_active: bool,
        /// Expiry block (optional, None = no expiry)
        pub expires_at: Option<BlockNumber>,
    }

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;
        
        /// Authority that can add/remove KYC providers
        type ProviderAuthority: EnsureOrigin<Self::RuntimeOrigin>;
        
        /// Maximum number of KYC providers
        type MaxProviders: Get<u32>;
        
        /// Maximum number of approved addresses
        type MaxApprovedAddresses: Get<u32>;
        
        /// Weight information for extrinsics
        type WeightInfo: WeightInfo;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    /// Next provider ID
    #[pallet::storage]
    pub type ProviderCount<T: Config> = StorageValue<_, u32, ValueQuery>;

    /// KYC providers registry
    #[pallet::storage]
    pub type KycProviders<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        KycProviderInfo<T::AccountId>,
    >;

    /// KYC approved addresses
    #[pallet::storage]
    pub type KycApprovals<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        KycApproval<T::AccountId, BlockNumberFor<T>>,
    >;

    /// List of all approved addresses (for iteration in rewards)
    #[pallet::storage]
    pub type ApprovedAddresses<T: Config> = StorageValue<
        _,
        BoundedVec<T::AccountId, T::MaxApprovedAddresses>,
        ValueQuery,
    >;

    #[pallet::genesis_config]
    #[derive(frame_support::DefaultNoBound)]
    pub struct GenesisConfig<T: Config> {
        pub initial_providers: Vec<T::AccountId>,
    }

    #[pallet::genesis_build]
    impl<T: Config> BuildGenesisConfig for GenesisConfig<T> {
        fn build(&self) {
            for provider in &self.initial_providers {
                KycProviders::<T>::insert(
                    provider,
                    KycProviderInfo {
                        account: provider.clone(),
                        is_active: true,
                    },
                );
            }
            ProviderCount::<T>::set(self.initial_providers.len() as u32);
        }
    }

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        /// A new KYC provider was added
        ProviderAdded { provider: T::AccountId },
        /// A KYC provider was removed
        ProviderRemoved { provider: T::AccountId },
        /// A KYC provider was activated
        ProviderActivated { provider: T::AccountId },
        /// A KYC provider was deactivated
        ProviderDeactivated { provider: T::AccountId },
        /// An address was KYC approved
        AddressApproved {
            address: T::AccountId,
            approved_by: T::AccountId,
            expires_at: Option<BlockNumberFor<T>>,
        },
        /// KYC approval was revoked
        ApprovalRevoked {
            address: T::AccountId,
            revoked_by: T::AccountId,
        },
        /// KYC approval was renewed/extended
        ApprovalRenewed {
            address: T::AccountId,
            renewed_by: T::AccountId,
            new_expires_at: Option<BlockNumberFor<T>>,
        },
    }

    #[pallet::error]
    pub enum Error<T> {
        /// Account is already a KYC provider
        AlreadyProvider,
        /// Account is not a KYC provider
        NotProvider,
        /// Not authorized to perform this action
        NotAuthorized,
        /// Address is already KYC approved
        AlreadyApproved,
        /// Address is not KYC approved
        NotApproved,
        /// Too many KYC providers
        TooManyProviders,
        /// Too many approved addresses
        TooManyApprovedAddresses,
        /// Invalid expiry block
        InvalidExpiry,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        /// Add a new KYC provider
        #[pallet::call_index(0)]
        #[pallet::weight(T::WeightInfo::add_kyc_provider())]
        pub fn add_kyc_provider(
            origin: OriginFor<T>,
            provider: T::AccountId,
        ) -> DispatchResult {
            T::ProviderAuthority::ensure_origin(origin)?;
            
            ensure!(!KycProviders::<T>::contains_key(&provider), Error::<T>::AlreadyProvider);
            
            let count = ProviderCount::<T>::get();
            ensure!(count < T::MaxProviders::get(), Error::<T>::TooManyProviders);
            
            KycProviders::<T>::insert(
                &provider,
                KycProviderInfo {
                    account: provider.clone(),
                    is_active: true,
                },
            );
            
            ProviderCount::<T>::set(count.saturating_add(1));
            
            Self::deposit_event(Event::ProviderAdded { provider });
            
            Ok(())
        }

        /// Remove a KYC provider
        #[pallet::call_index(1)]
        #[pallet::weight(T::WeightInfo::remove_kyc_provider())]
        pub fn remove_kyc_provider(
            origin: OriginFor<T>,
            provider: T::AccountId,
        ) -> DispatchResult {
            T::ProviderAuthority::ensure_origin(origin)?;
            
            ensure!(KycProviders::<T>::contains_key(&provider), Error::<T>::NotProvider);
            
            KycProviders::<T>::remove(&provider);
            ProviderCount::<T>::mutate(|c| *c = c.saturating_sub(1));
            
            Self::deposit_event(Event::ProviderRemoved { provider });
            
            Ok(())
        }

        /// Deactivate a KYC provider (temporary suspension)
        #[pallet::call_index(2)]
        #[pallet::weight(T::WeightInfo::deactivate_provider())]
        pub fn deactivate_provider(
            origin: OriginFor<T>,
            provider: T::AccountId,
        ) -> DispatchResult {
            T::ProviderAuthority::ensure_origin(origin)?;
            
            let mut provider_info = KycProviders::<T>::get(&provider)
                .ok_or(Error::<T>::NotProvider)?;
            
            provider_info.is_active = false;
            KycProviders::<T>::insert(&provider, provider_info);
            
            Self::deposit_event(Event::ProviderDeactivated { provider });
            
            Ok(())
        }

        /// Activate a KYC provider
        #[pallet::call_index(3)]
        #[pallet::weight(T::WeightInfo::activate_provider())]
        pub fn activate_provider(
            origin: OriginFor<T>,
            provider: T::AccountId,
        ) -> DispatchResult {
            T::ProviderAuthority::ensure_origin(origin)?;
            
            let mut provider_info = KycProviders::<T>::get(&provider)
                .ok_or(Error::<T>::NotProvider)?;
            
            provider_info.is_active = true;
            KycProviders::<T>::insert(&provider, provider_info);
            
            Self::deposit_event(Event::ProviderActivated { provider });
            
            Ok(())
        }

        /// Approve an address for KYC
        #[pallet::call_index(4)]
        #[pallet::weight(T::WeightInfo::approve_address())]
        pub fn approve_address(
            origin: OriginFor<T>,
            address: T::AccountId,
            expires_at: Option<BlockNumberFor<T>>,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            
            let provider_info = KycProviders::<T>::get(&sender)
                .ok_or(Error::<T>::NotProvider)?;
            
            ensure!(provider_info.is_active, Error::<T>::NotAuthorized);
            
            // Validate expiry if provided
            if let Some(expiry) = expires_at {
                ensure!(expiry > frame_system::Pallet::<T>::block_number(), Error::<T>::InvalidExpiry);
            }
            
            // Check if already approved
            if KycApprovals::<T>::contains_key(&address) {
                // Renew existing approval
                Self::deposit_event(Event::ApprovalRenewed {
                    address: address.clone(),
                    renewed_by: sender.clone(),
                    new_expires_at: expires_at,
                });
            } else {
                // New approval - add to list
                ApprovedAddresses::<T>::mutate(|list| {
                    list.try_push(address.clone()).map_err(|_| Error::<T>::TooManyApprovedAddresses)?;
                    Ok::<(), Error<T>>(())
                })?;
                
                Self::deposit_event(Event::AddressApproved {
                    address: address.clone(),
                    approved_by: sender.clone(),
                    expires_at,
                });
            }
            
            // Store/update approval
            KycApprovals::<T>::insert(
                &address,
                KycApproval {
                    approved_at: frame_system::Pallet::<T>::block_number(),
                    approved_by: sender,
                    is_active: true,
                    expires_at,
                },
            );
            
            Ok(())
        }

        /// Revoke KYC approval for an address
        #[pallet::call_index(5)]
        #[pallet::weight(T::WeightInfo::revoke_approval())]
        pub fn revoke_approval(
            origin: OriginFor<T>,
            address: T::AccountId,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            
            let provider_info = KycProviders::<T>::get(&sender)
                .ok_or(Error::<T>::NotProvider)?;
            
            ensure!(provider_info.is_active, Error::<T>::NotAuthorized);
            
            ensure!(KycApprovals::<T>::contains_key(&address), Error::<T>::NotApproved);
            
            KycApprovals::<T>::remove(&address);
            
            // Remove from approved list
            ApprovedAddresses::<T>::mutate(|list| {
                list.retain(|addr| addr != &address);
            });
            
            Self::deposit_event(Event::ApprovalRevoked {
                address,
                revoked_by: sender,
            });
            
            Ok(())
        }
    }
}

/// Public functions for other pallets to query KYC status
impl<T: Config> Pallet<T> {
    /// Check if an address is KYC approved and active
    pub fn is_kyc_approved(address: &T::AccountId) -> bool {
        if let Some(approval) = KycApprovals::<T>::get(address) {
            if !approval.is_active {
                return false;
            }
            
            // Check expiry
            if let Some(expiry) = approval.expires_at {
                if frame_system::Pallet::<T>::block_number() >= expiry {
                    return false;
                }
            }
            
            true
        } else {
            false
        }
    }

    /// Get KYC approval info for an address
    pub fn get_kyc_approval(address: &T::AccountId) -> Option<KycApproval<T::AccountId, BlockNumberFor<T>>> {
        KycApprovals::<T>::get(address)
    }

    /// Check if an account is a KYC provider
    pub fn is_kyc_provider(account: &T::AccountId) -> bool {
        KycProviders::<T>::contains_key(account)
    }

    /// Get all approved addresses (for rewards distribution)
    pub fn get_all_approved_addresses() -> BoundedVec<T::AccountId, T::MaxApprovedAddresses> {
        let approved = ApprovedAddresses::<T>::get();
        let mut result = BoundedVec::default();
        for addr in approved.iter() {
            if Self::is_kyc_approved(addr) {
                result.try_push(addr.clone()).ok();
            }
        }
        result
    }
}

// WeightInfo trait for benchmarking
pub trait WeightInfo {
    fn add_kyc_provider() -> Weight;
    fn remove_kyc_provider() -> Weight;
    fn deactivate_provider() -> Weight;
    fn activate_provider() -> Weight;
    fn approve_address() -> Weight;
    fn revoke_approval() -> Weight;
}

// Implement default weights (to be replaced with benchmarks)
impl WeightInfo for () {
    fn add_kyc_provider() -> Weight { Weight::from_parts(50_000_000, 0) }
    fn remove_kyc_provider() -> Weight { Weight::from_parts(40_000_000, 0) }
    fn deactivate_provider() -> Weight { Weight::from_parts(25_000_000, 0) }
    fn activate_provider() -> Weight { Weight::from_parts(25_000_000, 0) }
    fn approve_address() -> Weight { Weight::from_parts(60_000_000, 0) }
    fn revoke_approval() -> Weight { Weight::from_parts(50_000_000, 0) }
}
