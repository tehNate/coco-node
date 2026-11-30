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

use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use frame_support::{
    dispatch::DispatchResult,
    ensure,
    pallet_prelude::*,
    traits::{tokens::Preservation, tokens::fungible::Mutate, Get},
};
use scale_info::TypeInfo;
use codec::Codec;
use sp_runtime::{
    traits::{AtLeast32BitUnsigned, MaybeSerializeDeserialize, Member, Saturating, Zero},
    Permill,
};
use sp_std::vec::Vec;

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_system::pallet_prelude::*;

    // =========================================================================
    // INTERFACES
    // =========================================================================

    pub trait DrmInterface<AccountId> {
        fn lock_product_for_non_payment(product_id: u128) -> DispatchResult;
        fn unlock_product(product_id: u128) -> DispatchResult;
        fn repossess_product(product_id: u128, to: AccountId) -> DispatchResult;
        fn is_drm_enabled(product_id: &u128) -> bool;
        fn is_product_owner(product_id: &u128, who: &AccountId) -> bool;
    }

    // =========================================================================
    // PAY-AS-YOU-GO (TODO-MF-001)
    // =========================================================================

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct PaygPlan<AccountId, Balance, BlockNumber> {
        pub product_id: u128,
        pub owner: AccountId,
        pub payment_amount: Balance,
        pub access_period_blocks: BlockNumber,
        pub current_access_until: BlockNumber,
        pub total_paid: Balance,
        pub is_active: bool,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct PaygPayment<BlockNumber, Balance> {
        pub paid_at: BlockNumber,
        pub amount: Balance,
        pub extended_until: BlockNumber,
    }

    // =========================================================================
    // LEASE-TO-OWN (TODO-MF-002)
    // =========================================================================

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct LeaseToOwn<AccountId, Balance, BlockNumber> {
        pub product_id: u128,
        pub lessee: AccountId,
        pub manufacturer: AccountId,
        pub total_price: Balance,
        pub installment_amount: Balance,
        pub num_installments: u32,
        pub installments_paid: u32,
        pub total_paid: Balance,
        pub start_block: BlockNumber,
        pub is_active: bool,
    }

    // =========================================================================
    // SUBSCRIPTIONS (TODO-MF-003)
    // =========================================================================

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum SubscriptionTier {
        Basic,
        Premium,
        Enterprise,
    }

    impl Default for SubscriptionTier {
        fn default() -> Self { Self::Basic }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct Subscription<AccountId, Balance, BlockNumber> {
        pub product_id: u128,
        pub subscriber: AccountId,
        pub manufacturer: AccountId,
        pub tier: SubscriptionTier,
        pub price_per_period: Balance,
        pub period_blocks: BlockNumber,
        pub current_period_end: BlockNumber,
        pub auto_renew: bool,
        pub is_active: bool,
    }

    // =========================================================================
    // MICRO-LOANS (TODO-MF-004)
    // =========================================================================

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct MicroLoan<AccountId, Balance, BlockNumber> {
        pub product_id: u128,
        pub borrower: AccountId,
        pub lender: AccountId,
        pub principal: Balance,
        pub interest_rate: Permill,
        pub total_owed: Balance,
        pub total_repaid: Balance,
        pub start_block: BlockNumber,
        pub due_block: BlockNumber,
        pub is_defaulted: bool,
        pub is_repaid: bool,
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
        type MaxPaymentHistory: Get<u32>;

        #[pallet::constant]
        type MaxSubscriptionProducts: Get<u32>;

        #[pallet::constant]
        type MaxLoanProducts: Get<u32>;

        #[pallet::constant]
        type MaxLeaseProducts: Get<u32>;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    // =========================================================================
    // PAYG STORAGE
    // =========================================================================

    #[pallet::storage]
    pub type PaygPlans<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u128,
        PaygPlan<T::AccountId, T::Balance, BlockNumberFor<T>>,
    >;

    #[pallet::storage]
    pub type PaygPaymentHistory<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u128,
        BoundedVec<PaygPayment<BlockNumberFor<T>, T::Balance>, T::MaxPaymentHistory>,
        ValueQuery,
    >;

    // =========================================================================
    // LEASE-TO-OWN STORAGE
    // =========================================================================

    #[pallet::storage]
    pub type LeasePlans<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u128,
        LeaseToOwn<T::AccountId, T::Balance, BlockNumberFor<T>>,
    >;

    #[pallet::storage]
    pub type LeaseCount<T: Config> = StorageValue<_, u32, ValueQuery>;

    // =========================================================================
    // SUBSCRIPTION STORAGE
    // =========================================================================

    #[pallet::storage]
    pub type Subscriptions<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u128,
        Subscription<T::AccountId, T::Balance, BlockNumberFor<T>>,
    >;

    #[pallet::storage]
    pub type ProductSubscriptions<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        BoundedVec<u128, T::MaxSubscriptionProducts>,
        ValueQuery,
    >;

    // =========================================================================
    // MICRO-LOAN STORAGE
    // =========================================================================

    #[pallet::storage]
    pub type MicroLoans<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u128,
        MicroLoan<T::AccountId, T::Balance, BlockNumberFor<T>>,
    >;

    #[pallet::storage]
    pub type LoanCount<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    pub type BorrowerLoans<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        BoundedVec<u128, T::MaxLoanProducts>,
        ValueQuery,
    >;

    // =========================================================================
    // GENESIS
    // =========================================================================

    
    // =========================================================================
    // EVENTS
    // =========================================================================

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        // PAYG
        PaygPlanCreated { product_id: u128, owner: T::AccountId, payment_amount: T::Balance },
        PaygPaymentMade { product_id: u128, amount: T::Balance, extended_until: BlockNumberFor<T> },
        PaygPlanExpired { product_id: u128 },
        PaygPlanClosed { product_id: u128 },

        // Lease
        LeaseStarted { product_id: u128, lessee: T::AccountId, total_price: T::Balance },
        LeaseInstallmentPaid { product_id: u128, installment: u32, total_paid: T::Balance },
        LeaseCompleted { product_id: u128, lessee: T::AccountId },
        LeaseDefaulted { product_id: u128 },

        // Subscription
        SubscriptionStarted { product_id: u128, subscriber: T::AccountId, tier: SubscriptionTier },
        SubscriptionRenewed { product_id: u128, period_end: BlockNumberFor<T> },
        SubscriptionCancelled { product_id: u128 },
        SubscriptionExpired { product_id: u128 },

        // Micro-Loan
        LoanCreated { product_id: u128, borrower: T::AccountId, lender: T::AccountId, principal: T::Balance },
        LoanRepaid { product_id: u128, amount: T::Balance },
        LoanDefaulted { product_id: u128 },

        // Fee Optimizer
        BatchSettled { count: u32, total_fees: T::Balance },
    }

    // =========================================================================
    // ERRORS
    // =========================================================================

    #[pallet::error]
    pub enum Error<T> {
        // PAYG
        PaygPlanNotFound,
        PaygPlanAlreadyExists,
        PaygPlanNotActive,
        PaygAccessNotExpired,
        PaygPaymentTooLow,
        PaygProductNotDrmEnabled,
        PaygNotPlanOwner,

        // Lease
        LeaseNotFound,
        LeaseAlreadyExists,
        LeaseNotActive,
        LeaseFullyPaid,
        LeaseInstallmentMismatch,
        LeaseNotLessee,
        LeaseFullOwnershipReached,

        // Subscription
        SubscriptionNotFound,
        SubscriptionAlreadyExists,
        SubscriptionNotActive,
        SubscriptionNotSubscriber,
        SubscriptionPriceMismatch,

        // Micro-Loan
        LoanNotFound,
        LoanAlreadyExists,
        LoanNotActive,
        LoanRepaidAlready,
        LoanOverdue,
        LoanNotBorrower,
        LoanNotLender,
        LoanInsufficientPayment,

        // General
        DrmNotEnabled,
        ProductNotDrm,
        NotProductOwner,
        InsufficientBalance,
        WrongProductStatus,
        AlreadyExists,
        NotFound,
    }

    // =========================================================================
    // EXTRINSICS
    // =========================================================================

    #[pallet::call]
    impl<T: Config> Pallet<T> {

        // --------------------------------------------------------------------
        // PAYG: Create a pay-as-you-go plan (TODO-MF-001)
        // --------------------------------------------------------------------

        #[pallet::call_index(0)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn create_payg_plan(
            origin: OriginFor<T>,
            product_id: u128,
            payment_amount: T::Balance,
            access_period_blocks: BlockNumberFor<T>,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            ensure!(!PaygPlans::<T>::contains_key(&product_id), Error::<T>::PaygPlanAlreadyExists);
            ensure!(T::DrmProvider::is_drm_enabled(&product_id), Error::<T>::ProductNotDrm);
            ensure!(T::DrmProvider::is_product_owner(&product_id, &sender), Error::<T>::NotProductOwner);
            ensure!(payment_amount > Zero::zero(), Error::<T>::PaygPaymentTooLow);
            PaygPlans::<T>::insert(&product_id, PaygPlan {
                product_id,
                owner: sender.clone(),
                payment_amount,
                access_period_blocks,
                current_access_until: frame_system::Pallet::<T>::block_number(),
                total_paid: Zero::zero(),
                is_active: true,
            });
            Self::deposit_event(Event::PaygPlanCreated { product_id, owner: sender, payment_amount });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn payg_make_payment(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut plan = PaygPlans::<T>::get(&product_id).ok_or(Error::<T>::PaygPlanNotFound)?;
            ensure!(plan.is_active, Error::<T>::PaygPlanNotActive);
            T::NativeCurrency::transfer(&sender, &plan.owner, plan.payment_amount, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            plan.total_paid = plan.total_paid.saturating_add(plan.payment_amount);
            plan.current_access_until = frame_system::Pallet::<T>::block_number().saturating_add(plan.access_period_blocks);
            let extended_until = plan.current_access_until;
            let amount = plan.payment_amount;
            PaygPlans::<T>::insert(&product_id, plan);
            let mut history = PaygPaymentHistory::<T>::get(&product_id);
            history.try_push(PaygPayment {
                paid_at: frame_system::Pallet::<T>::block_number(),
                amount,
                extended_until,
            }).ok();
            PaygPaymentHistory::<T>::insert(&product_id, history);
            Self::deposit_event(Event::PaygPaymentMade { product_id, amount, extended_until });
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn payg_expire_and_lock(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let plan = PaygPlans::<T>::get(&product_id).ok_or(Error::<T>::PaygPlanNotFound)?;
            ensure!(plan.owner == sender, Error::<T>::PaygNotPlanOwner);
            ensure!(frame_system::Pallet::<T>::block_number() > plan.current_access_until, Error::<T>::PaygAccessNotExpired);
            T::DrmProvider::lock_product_for_non_payment(product_id)?;
            Self::deposit_event(Event::PaygPlanExpired { product_id });
            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn payg_close_plan(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut plan = PaygPlans::<T>::get(&product_id).ok_or(Error::<T>::PaygPlanNotFound)?;
            ensure!(plan.owner == sender, Error::<T>::PaygNotPlanOwner);
            plan.is_active = false;
            PaygPlans::<T>::insert(&product_id, plan);
            Self::deposit_event(Event::PaygPlanClosed { product_id });
            Ok(())
        }

        // --------------------------------------------------------------------
        // LEASE-TO-OWN: Create a lease plan (TODO-MF-002)
        // --------------------------------------------------------------------

        #[pallet::call_index(4)]
        #[pallet::weight(Weight::from_parts(70_000_000, 0))]
        pub fn start_lease(
            origin: OriginFor<T>,
            product_id: u128,
            manufacturer: T::AccountId,
            total_price: T::Balance,
            num_installments: u32,
        ) -> DispatchResult {
            let lessee = ensure_signed(origin)?;
            ensure!(!LeasePlans::<T>::contains_key(&product_id), Error::<T>::LeaseAlreadyExists);
            ensure!(T::DrmProvider::is_drm_enabled(&product_id), Error::<T>::ProductNotDrm);
            ensure!(total_price > Zero::zero(), Error::<T>::LeaseNotFound);
            ensure!(num_installments > 0, Error::<T>::LeaseInstallmentMismatch);
            let installment_amount = total_price / num_installments.into();
            let count = LeaseCount::<T>::get();
            LeaseCount::<T>::set(count.saturating_add(1));
            let lessee_clone = lessee.clone();
            let price_clone = total_price;
            LeasePlans::<T>::insert(&product_id, LeaseToOwn {
                product_id,
                lessee,
                manufacturer,
                total_price,
                installment_amount,
                num_installments,
                installments_paid: 0,
                total_paid: Zero::zero(),
                start_block: frame_system::Pallet::<T>::block_number(),
                is_active: true,
            });
            Self::deposit_event(Event::LeaseStarted { product_id, lessee: lessee_clone, total_price: price_clone });
            Ok(())
        }

        #[pallet::call_index(5)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn pay_lease_installment(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut lease = LeasePlans::<T>::get(&product_id).ok_or(Error::<T>::LeaseNotFound)?;
            ensure!(lease.is_active, Error::<T>::LeaseNotActive);
            ensure!(lease.lessee == sender, Error::<T>::LeaseNotLessee);
            ensure!(lease.installments_paid < lease.num_installments, Error::<T>::LeaseFullyPaid);
            T::NativeCurrency::transfer(&sender, &lease.manufacturer, lease.installment_amount, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            let total_paid_clone = lease.total_paid.saturating_add(lease.installment_amount);
            lease.total_paid = total_paid_clone;
            let installments_paid_clone = lease.installments_paid.saturating_add(1);
            lease.installments_paid = installments_paid_clone;
            let tp = lease.total_paid;
            if installments_paid_clone >= lease.num_installments {
                lease.is_active = false;
                T::DrmProvider::unlock_product(product_id)?;
                LeasePlans::<T>::insert(&product_id, lease);
                Self::deposit_event(Event::LeaseCompleted { product_id, lessee: sender });
            } else {
                LeasePlans::<T>::insert(&product_id, lease);
                Self::deposit_event(Event::LeaseInstallmentPaid {
                    product_id,
                    installment: installments_paid_clone,
                    total_paid: tp,
                });
            }
            Ok(())
        }

        #[pallet::call_index(6)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn default_lease(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let lease = LeasePlans::<T>::get(&product_id).ok_or(Error::<T>::LeaseNotFound)?;
            ensure!(lease.is_active, Error::<T>::LeaseNotActive);
            ensure!(lease.manufacturer == sender, Error::<T>::LeaseNotLessee);
            T::DrmProvider::repossess_product(product_id, sender)?;
            LeasePlans::<T>::remove(&product_id);
            Self::deposit_event(Event::LeaseDefaulted { product_id });
            Ok(())
        }

        // --------------------------------------------------------------------
        // SUBSCRIPTIONS (TODO-MF-003)
        // --------------------------------------------------------------------

        #[pallet::call_index(7)]
        #[pallet::weight(Weight::from_parts(70_000_000, 0))]
        pub fn start_subscription(
            origin: OriginFor<T>,
            product_id: u128,
            manufacturer: T::AccountId,
            tier: SubscriptionTier,
            price_per_period: T::Balance,
            period_blocks: BlockNumberFor<T>,
        ) -> DispatchResult {
            let subscriber = ensure_signed(origin)?;
            let tier_clone = tier.clone();
            ensure!(!Subscriptions::<T>::contains_key(&product_id), Error::<T>::SubscriptionAlreadyExists);
            ensure!(T::DrmProvider::is_drm_enabled(&product_id), Error::<T>::ProductNotDrm);
            ensure!(price_per_period > Zero::zero(), Error::<T>::SubscriptionPriceMismatch);
            let current_block = frame_system::Pallet::<T>::block_number();
            Subscriptions::<T>::insert(&product_id, Subscription {
                product_id,
                subscriber: subscriber.clone(),
                manufacturer,
                tier,
                price_per_period,
                period_blocks,
                current_period_end: current_block.saturating_add(period_blocks),
                auto_renew: false,
                is_active: true,
            });
            Self::deposit_event(Event::SubscriptionStarted { product_id, subscriber, tier: tier_clone });
            Ok(())
        }

        #[pallet::call_index(8)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn renew_subscription(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut sub = Subscriptions::<T>::get(&product_id).ok_or(Error::<T>::SubscriptionNotFound)?;
            ensure!(sub.subscriber == sender, Error::<T>::SubscriptionNotSubscriber);
            ensure!(sub.is_active || frame_system::Pallet::<T>::block_number() > sub.current_period_end, Error::<T>::SubscriptionNotActive);
            T::NativeCurrency::transfer(&sender, &sub.manufacturer, sub.price_per_period, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            let period_end = frame_system::Pallet::<T>::block_number().saturating_add(sub.period_blocks);
            sub.current_period_end = period_end;
            sub.is_active = true;
            Subscriptions::<T>::insert(&product_id, sub);
            Self::deposit_event(Event::SubscriptionRenewed { product_id, period_end });
            Ok(())
        }

        #[pallet::call_index(9)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn cancel_subscription(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut sub = Subscriptions::<T>::get(&product_id).ok_or(Error::<T>::SubscriptionNotFound)?;
            ensure!(sub.subscriber == sender, Error::<T>::SubscriptionNotSubscriber);
            sub.is_active = false;
            Subscriptions::<T>::insert(&product_id, sub);
            Self::deposit_event(Event::SubscriptionCancelled { product_id });
            Ok(())
        }

        // --------------------------------------------------------------------
        // MICRO-LOANS (TODO-MF-004)
        // --------------------------------------------------------------------

        #[pallet::call_index(10)]
        #[pallet::weight(Weight::from_parts(80_000_000, 0))]
        pub fn create_loan(
            origin: OriginFor<T>,
            product_id: u128,
            borrower: T::AccountId,
            principal: T::Balance,
            interest_rate: Permill,
            duration_blocks: BlockNumberFor<T>,
        ) -> DispatchResult {
            let lender = ensure_signed(origin)?;
            ensure!(!MicroLoans::<T>::contains_key(&product_id), Error::<T>::LoanAlreadyExists);
            ensure!(T::DrmProvider::is_drm_enabled(&product_id), Error::<T>::ProductNotDrm);
            ensure!(principal > Zero::zero(), Error::<T>::LoanNotFound);
            let borrower_clone = borrower.clone();
            let lender_clone = lender.clone();
            let principal_clone = principal;
            T::NativeCurrency::transfer(&lender, &borrower, principal, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            let total_owed = principal_clone.saturating_add(interest_rate.mul_floor(principal_clone));
            let due_block = frame_system::Pallet::<T>::block_number().saturating_add(duration_blocks);
            let count = LoanCount::<T>::get();
            LoanCount::<T>::set(count.saturating_add(1));
            MicroLoans::<T>::insert(&product_id, MicroLoan {
                product_id,
                borrower,
                lender,
                principal: principal_clone,
                interest_rate,
                total_owed,
                total_repaid: Zero::zero(),
                start_block: frame_system::Pallet::<T>::block_number(),
                due_block,
                is_defaulted: false,
                is_repaid: false,
            });
            Self::deposit_event(Event::LoanCreated { product_id, borrower: borrower_clone, lender: lender_clone, principal: principal_clone });
            Ok(())
        }

        #[pallet::call_index(11)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn repay_loan(
            origin: OriginFor<T>,
            product_id: u128,
            amount: T::Balance,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut loan = MicroLoans::<T>::get(&product_id).ok_or(Error::<T>::LoanNotFound)?;
            ensure!(!loan.is_repaid, Error::<T>::LoanRepaidAlready);
            ensure!(loan.borrower == sender, Error::<T>::LoanNotBorrower);
            ensure!(amount > Zero::zero(), Error::<T>::LoanInsufficientPayment);
            T::NativeCurrency::transfer(&sender, &loan.lender, amount, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            loan.total_repaid = loan.total_repaid.saturating_add(amount);
            if loan.total_repaid >= loan.total_owed {
                loan.is_repaid = true;
                T::DrmProvider::unlock_product(product_id)?;
            }
            MicroLoans::<T>::insert(&product_id, loan);
            Self::deposit_event(Event::LoanRepaid { product_id, amount });
            Ok(())
        }

        #[pallet::call_index(12)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn default_loan(
            origin: OriginFor<T>,
            product_id: u128,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            let mut loan = MicroLoans::<T>::get(&product_id).ok_or(Error::<T>::LoanNotFound)?;
            ensure!(loan.lender == sender, Error::<T>::LoanNotLender);
            let current_block = frame_system::Pallet::<T>::block_number();
            ensure!(current_block > loan.due_block, Error::<T>::LoanOverdue);
            ensure!(!loan.is_repaid, Error::<T>::LoanRepaidAlready);
            loan.is_defaulted = true;
            T::DrmProvider::lock_product_for_non_payment(product_id)?;
            MicroLoans::<T>::insert(&product_id, loan);
            Self::deposit_event(Event::LoanDefaulted { product_id });
            Ok(())
        }

        // --------------------------------------------------------------------
        // FEE OPTIMIZER: Batch settle microtransactions (TODO-MF-005)
        // --------------------------------------------------------------------

        #[pallet::call_index(13)]
        #[pallet::weight(Weight::from_parts(100_000_000, 0))]
        pub fn batch_settle(
            origin: OriginFor<T>,
            product_ids: Vec<u128>,
            amounts: Vec<T::Balance>,
            to: T::AccountId,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            ensure!(product_ids.len() == amounts.len(), Error::<T>::NotFound);
            let mut total: T::Balance = Zero::zero();
            for i in 0..product_ids.len() {
                let amt = amounts[i];
                total = total.saturating_add(amt);
            }
            T::NativeCurrency::transfer(&sender, &to, total, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            Self::deposit_event(Event::BatchSettled {
                count: product_ids.len() as u32,
                total_fees: total,
            });
            Ok(())
        }
    }

    // =========================================================================
    // PUBLIC HELPERS
    // =========================================================================

    impl<T: Config> Pallet<T> {
        pub fn get_payg_plan(product_id: &u128) -> Option<PaygPlan<T::AccountId, T::Balance, BlockNumberFor<T>>> {
            PaygPlans::<T>::get(product_id)
        }

        pub fn get_lease_plan(product_id: &u128) -> Option<LeaseToOwn<T::AccountId, T::Balance, BlockNumberFor<T>>> {
            LeasePlans::<T>::get(product_id)
        }

        pub fn get_subscription(product_id: &u128) -> Option<Subscription<T::AccountId, T::Balance, BlockNumberFor<T>>> {
            Subscriptions::<T>::get(product_id)
        }

        pub fn get_loan(product_id: &u128) -> Option<MicroLoan<T::AccountId, T::Balance, BlockNumberFor<T>>> {
            MicroLoans::<T>::get(product_id)
        }

        pub fn get_borrower_loans(borrower: &T::AccountId) -> Vec<u128> {
            BorrowerLoans::<T>::get(borrower).to_vec()
        }
    }
}
