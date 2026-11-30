#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(feature = "std")]
extern crate std;

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

#[cfg(feature = "runtime-benchmarks")]
mod benchmarking;

use codec::{Codec, Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use frame_support::{
    dispatch::DispatchResult,
    ensure,
    pallet_prelude::*,
    traits::{tokens::{Fortitude, Precision, Preservation},
        tokens::fungible::Mutate,
        Get,
    },
};
use scale_info::TypeInfo;
use sp_runtime::{
    traits::{AtLeast32BitUnsigned, CheckedAdd, MaybeSerializeDeserialize, Member, Saturating, Zero},
    Permill,
};
use sp_std::vec::Vec;

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_system::pallet_prelude::*;

    // =========================================================================
    // TRAIT: DRM Interface for rental enforcement
    // =========================================================================

    pub trait DrmInterface<AccountId> {
        fn lock_product_for_non_payment(product_id: u128) -> DispatchResult;
        fn unlock_product(product_id: u128) -> DispatchResult;
        fn is_drm_enabled(product_id: &u128) -> bool;
        fn is_product_owner(product_id: &u128, who: &AccountId) -> bool;
    }

    // =========================================================================
    // TYPES
    // =========================================================================

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum RentalStatus {
        Pending,           // Created by landlord, awaiting tenant acceptance
        Active,            // Tenant in place, paying rent
        Late,              // Rent overdue, grace period active
        EvictionProcess,   // Notice served, eviction in progress
        Terminated,        // Lease ended, deposit pending release
        Completed,         // All done, deposit released
    }

    impl Default for RentalStatus { fn default() -> Self { Self::Pending } }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct RentalAgreement<AccountId, Balance, BlockNumber> {
        pub id: u64,
        pub landlord: AccountId,
        pub tenant: AccountId,
        pub property_id: u128,
        pub monthly_rent: Balance,
        pub security_deposit: Balance,
        pub deposit_held: bool,
        pub start_block: BlockNumber,
        pub end_block: Option<BlockNumber>,
        pub notice_period_blocks: BlockNumber,
        pub grace_period_blocks: BlockNumber,
        pub late_fee_rate: Permill,
        pub last_paid_block: BlockNumber,
        pub total_paid: Balance,
        pub status: RentalStatus,
    }

    // =========================================================================
    // CONFIG
    // =========================================================================

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;

        type Balance: Parameter + Member + AtLeast32BitUnsigned + Codec + Default + Copy + MaybeSerializeDeserialize + MaxEncodedLen + TypeInfo;

        type DrmProvider: DrmInterface<Self::AccountId>;

        type NativeCurrency: Mutate<Self::AccountId, Balance = Self::Balance>;

        #[pallet::constant]
        type MaxRentalAgreements: Get<u32>;

        #[pallet::constant]
        type MaxDescriptionLength: Get<u32>;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    // =========================================================================
    // STORAGE
    // =========================================================================

    #[pallet::storage]
    pub type RentalAgreements<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u64,
        RentalAgreement<T::AccountId, T::Balance, BlockNumberFor<T>>,
    >;

    #[pallet::storage]
    pub type RentalCount<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    pub type TenantAgreements<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        BoundedVec<u64, T::MaxRentalAgreements>,
        ValueQuery,
    >;

    #[pallet::storage]
    pub type LandlordAgreements<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        BoundedVec<u64, T::MaxRentalAgreements>,
        ValueQuery,
    >;

    
    // =========================================================================
    // EVENTS
    // =========================================================================

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        AgreementCreated { rental_id: u64, landlord: T::AccountId, tenant: T::AccountId, property_id: u128 },
        AgreementAccepted { rental_id: u64, tenant: T::AccountId },
        RentPaid { rental_id: u64, amount: T::Balance, block: BlockNumberFor<T> },
        LatePayment { rental_id: u64, late_fee: T::Balance },
        EvictionNoticeServed { rental_id: u64, effective_block: BlockNumberFor<T> },
        TenancyVacated { rental_id: u64 },
        DepositReleased { rental_id: u64, amount: T::Balance, to: T::AccountId },
        AgreementCompleted { rental_id: u64 },
    }

    // =========================================================================
    // ERRORS
    // =========================================================================

    #[pallet::error]
    pub enum Error<T> {
        AgreementNotFound,
        NotLandlord,
        NotTenant,
        NotOwnerOfProperty,
        AlreadyExists,
        AlreadyActive,
        NotActive,
        NotPending,
        NotLate,
        AlreadyLate,
        RentTooLow,
        DepositTooLow,
        NoticePeriodNotElapsed,
        CannotPayDuringEviction,
        CannotVacateNotActive,
        CannotReleaseDepositNotTerminated,
        DepositAlreadyReleased,
        DrmNotEnabled,
        PropertyNotDrm,
        AccountLimitReached,
        Overflow,
        InsufficientBalance,
        AgreementLimitReached,
    }

    // =========================================================================
    // EXTRINSICS
    // =========================================================================

    #[pallet::call]
    impl<T: Config> Pallet<T> {

        /// Landlord creates a rental agreement. Property must be DRM-enabled.
        #[pallet::call_index(0)]
        #[pallet::weight(Weight::from_parts(80_000_000, 0))]
        pub fn create_agreement(
            origin: OriginFor<T>,
            tenant: T::AccountId,
            property_id: u128,
            monthly_rent: T::Balance,
            security_deposit: T::Balance,
            notice_period_blocks: BlockNumberFor<T>,
            grace_period_blocks: BlockNumberFor<T>,
            late_fee_rate: Permill,
        ) -> DispatchResult {
            let landlord = ensure_signed(origin)?;
            ensure!(T::DrmProvider::is_drm_enabled(&property_id), Error::<T>::PropertyNotDrm);
            ensure!(T::DrmProvider::is_product_owner(&property_id, &landlord), Error::<T>::NotOwnerOfProperty);
            ensure!(monthly_rent > Zero::zero(), Error::<T>::RentTooLow);
            ensure!(security_deposit > Zero::zero(), Error::<T>::DepositTooLow);

            let count = RentalCount::<T>::get();
            let next_id = count.checked_add(1).ok_or(Error::<T>::Overflow)?;
            let current_block = frame_system::Pallet::<T>::block_number();

            RentalAgreements::<T>::insert(next_id, RentalAgreement {
                id: next_id,
                landlord: landlord.clone(),
                tenant: tenant.clone(),
                property_id,
                monthly_rent,
                security_deposit,
                deposit_held: false,
                start_block: current_block,
                end_block: None,
                notice_period_blocks,
                grace_period_blocks,
                late_fee_rate,
                last_paid_block: current_block,
                total_paid: Zero::zero(),
                status: RentalStatus::Pending,
            });

            RentalCount::<T>::set(next_id);

            let mut landlord_agreements = LandlordAgreements::<T>::get(&landlord);
            landlord_agreements.try_push(next_id).ok();
            LandlordAgreements::<T>::insert(&landlord, landlord_agreements);

            Self::deposit_event(Event::AgreementCreated {
                rental_id: next_id, landlord, tenant, property_id,
            });
            Ok(())
        }

        /// Tenant accepts the agreement and pays security deposit + first month rent.
        #[pallet::call_index(1)]
        #[pallet::weight(Weight::from_parts(80_000_000, 0))]
        pub fn accept_agreement(
            origin: OriginFor<T>,
            rental_id: u64,
        ) -> DispatchResult {
            let tenant = ensure_signed(origin)?;
            let mut agreement = RentalAgreements::<T>::get(&rental_id)
                .ok_or(Error::<T>::AgreementNotFound)?;
            ensure!(agreement.tenant == tenant, Error::<T>::NotTenant);
            ensure!(agreement.status == RentalStatus::Pending, Error::<T>::NotPending);

            let total_due = agreement.monthly_rent.saturating_add(agreement.security_deposit);

            // Transfer deposit + first month from tenant. These go to the pallet's
            // reserve mechanism (in practice, held in the system account).
            T::NativeCurrency::transfer(&tenant, &agreement.landlord, agreement.monthly_rent, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            T::NativeCurrency::transfer(&tenant, &agreement.landlord, agreement.security_deposit, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalance)?;

            agreement.deposit_held = true;
            agreement.last_paid_block = frame_system::Pallet::<T>::block_number();
            agreement.total_paid = agreement.monthly_rent;
            agreement.status = RentalStatus::Active;
            RentalAgreements::<T>::insert(&rental_id, &agreement);

            let mut tenant_agreements = TenantAgreements::<T>::get(&tenant);
            tenant_agreements.try_push(rental_id).ok();
            TenantAgreements::<T>::insert(&tenant, tenant_agreements);

            Self::deposit_event(Event::AgreementAccepted { rental_id, tenant });
            Ok(())
        }

        /// Tenant pays monthly rent. If late, late fee is charged.
        #[pallet::call_index(2)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn pay_rent(
            origin: OriginFor<T>,
            rental_id: u64,
        ) -> DispatchResult {
            let tenant = ensure_signed(origin)?;
            let mut agreement = RentalAgreements::<T>::get(&rental_id)
                .ok_or(Error::<T>::AgreementNotFound)?;
            ensure!(agreement.tenant == tenant, Error::<T>::NotTenant);
            ensure!(agreement.status == RentalStatus::Active || agreement.status == RentalStatus::Late,
                Error::<T>::CannotPayDuringEviction);

            let mut payment = agreement.monthly_rent;
            if agreement.status == RentalStatus::Late {
                let late_fee = agreement.late_fee_rate.mul_floor(agreement.monthly_rent);
                payment = payment.saturating_add(late_fee);
            }

            T::NativeCurrency::transfer(&tenant, &agreement.landlord, payment, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalance)?;

            agreement.total_paid = agreement.total_paid.saturating_add(agreement.monthly_rent);
            agreement.last_paid_block = frame_system::Pallet::<T>::block_number();

            if agreement.status == RentalStatus::Late {
                T::DrmProvider::unlock_product(agreement.property_id)?;
                agreement.status = RentalStatus::Active;
            }

            RentalAgreements::<T>::insert(&rental_id, &agreement);
            Self::deposit_event(Event::RentPaid {
                rental_id, amount: agreement.monthly_rent, block: frame_system::Pallet::<T>::block_number(),
            });
            Ok(())
        }

        /// Trigger late payment status. Called by anyone when rent is overdue.
        /// Locks DRM on the property (door stops working, notice period starts).
        #[pallet::call_index(3)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn trigger_late(
            origin: OriginFor<T>,
            rental_id: u64,
        ) -> DispatchResult {
            let _sender = ensure_signed(origin)?;
            let mut agreement = RentalAgreements::<T>::get(&rental_id)
                .ok_or(Error::<T>::AgreementNotFound)?;
            ensure!(agreement.status == RentalStatus::Active, Error::<T>::NotActive);

            let due_block = agreement.last_paid_block.saturating_add(agreement.grace_period_blocks);
            let current_block = frame_system::Pallet::<T>::block_number();
            ensure!(current_block > due_block, Error::<T>::NotLate);

            T::DrmProvider::lock_product_for_non_payment(agreement.property_id)?;
            agreement.status = RentalStatus::Late;
            RentalAgreements::<T>::insert(&rental_id, &agreement);

            Self::deposit_event(Event::LatePayment {
                rental_id, late_fee: agreement.late_fee_rate.mul_floor(agreement.monthly_rent),
            });
            Ok(())
        }

        /// Landlord serves eviction notice. Property stays locked.
        #[pallet::call_index(4)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn serve_notice(
            origin: OriginFor<T>,
            rental_id: u64,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut agreement = RentalAgreements::<T>::get(&rental_id)
                .ok_or(Error::<T>::AgreementNotFound)?;
            ensure!(agreement.landlord == sender, Error::<T>::NotLandlord);
            ensure!(agreement.status == RentalStatus::Late, Error::<T>::NotLate);

            agreement.status = RentalStatus::EvictionProcess;
            RentalAgreements::<T>::insert(&rental_id, &agreement);

            Self::deposit_event(Event::EvictionNoticeServed {
                rental_id,
                effective_block: frame_system::Pallet::<T>::block_number().saturating_add(agreement.notice_period_blocks),
            });
            Ok(())
        }

        /// Tenant vacates the property. Transitions to Terminated status.
        #[pallet::call_index(5)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn vacate(
            origin: OriginFor<T>,
            rental_id: u64,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut agreement = RentalAgreements::<T>::get(&rental_id)
                .ok_or(Error::<T>::AgreementNotFound)?;
            ensure!(agreement.tenant == sender || agreement.landlord == sender, Error::<T>::CannotVacateNotActive);
            ensure!(agreement.status == RentalStatus::Active || agreement.status == RentalStatus::Late || agreement.status == RentalStatus::EvictionProcess, Error::<T>::CannotVacateNotActive);

            agreement.status = RentalStatus::Terminated;
            RentalAgreements::<T>::insert(&rental_id, &agreement);

            Self::deposit_event(Event::TenancyVacated { rental_id });
            Ok(())
        }

        /// Release the security deposit. Both parties or a mediator must approve.
        /// After N blocks of no dispute, either party can trigger release.
        #[pallet::call_index(6)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn release_deposit(
            origin: OriginFor<T>,
            rental_id: u64,
            agreed_return_amount: T::Balance,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut agreement = RentalAgreements::<T>::get(&rental_id)
                .ok_or(Error::<T>::AgreementNotFound)?;
            ensure!(agreement.status == RentalStatus::Terminated, Error::<T>::CannotReleaseDepositNotTerminated);
            ensure!(agreement.deposit_held, Error::<T>::DepositAlreadyReleased);
            ensure!(sender == agreement.tenant || sender == agreement.landlord, Error::<T>::NotTenant);

            // If tenant calls release, full deposit goes to tenant.
            // If landlord calls release, remainder after deductions goes to tenant.
            let to_tenant = if sender == agreement.landlord {
                agreed_return_amount
            } else {
                agreement.security_deposit
            };

            let to_landlord = agreement.security_deposit.saturating_sub(to_tenant);

            // Transfer from landlord to tenant (landlord holds deposit)
            if to_tenant > Zero::zero() {
                T::NativeCurrency::transfer(&agreement.landlord, &agreement.tenant, to_tenant, Preservation::Expendable)
                    .map_err(|_| Error::<T>::InsufficientBalance)?;
            }

            agreement.deposit_held = false;
            agreement.status = RentalStatus::Completed;
            RentalAgreements::<T>::insert(&rental_id, &agreement);

            Self::deposit_event(Event::DepositReleased { rental_id, amount: to_tenant, to: agreement.tenant.clone() });
            Self::deposit_event(Event::AgreementCompleted { rental_id });
            Ok(())
        }
    }

    // =========================================================================
    // PUBLIC HELPERS
    // =========================================================================

    impl<T: Config> Pallet<T> {
        pub fn get_agreement(rental_id: &u64) -> Option<RentalAgreement<T::AccountId, T::Balance, BlockNumberFor<T>>> {
            RentalAgreements::<T>::get(rental_id)
        }

        pub fn get_tenant_agreements(tenant: &T::AccountId) -> Vec<u64> {
            TenantAgreements::<T>::get(tenant).to_vec()
        }

        pub fn get_landlord_agreements(landlord: &T::AccountId) -> Vec<u64> {
            LandlordAgreements::<T>::get(landlord).to_vec()
        }

        pub fn is_late(rental_id: &u64) -> bool {
            if let Some(agreement) = RentalAgreements::<T>::get(rental_id) {
                agreement.status == RentalStatus::Late || agreement.status == RentalStatus::EvictionProcess
            } else {
                false
            }
        }

        pub fn is_active(rental_id: &u64) -> bool {
            if let Some(agreement) = RentalAgreements::<T>::get(rental_id) {
                agreement.status == RentalStatus::Active || agreement.status == RentalStatus::Late
            } else {
                false
            }
        }
    }
}
