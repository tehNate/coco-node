#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(feature = "std")]
extern crate std;

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use frame_support::{
    dispatch::DispatchResult, ensure,
    pallet_prelude::*,
    traits::Get,
    PalletId,
};
use scale_info::TypeInfo;
use sp_runtime::{
    traits::{AccountIdConversion, AtLeast32BitUnsigned, Zero},
};
use sp_std::vec::Vec;

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_system::pallet_prelude::*;
    use pallet_swap::AssetManager;

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum EscrowStatus {
        Active, Disputed, ResolvedToCustomer, ResolvedToMerchant, Refunded,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct EscrowInfo<AccountId> {
        pub customer: AccountId,
        pub merchant: AccountId,
        pub amount: u128,
        pub asset_id: u32,
        pub unlock_block: u32,
        pub status: EscrowStatus,
        pub mediator: Option<AccountId>,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct RefundReceipt<AccountId> {
        pub escrow_id: u64,
        pub merchant: AccountId,
        pub customer: AccountId,
        pub amount: u128,
        pub issued_at: u32,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct MediatorInfo {
        pub stake: u128,
        pub total_judgments: u32,
        pub fair_judgments: u32,
        pub registered_at: u32,
        pub is_active: bool,
    }

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;
        type AssetManager: AssetManager<Self::AccountId, Balance = u128>;
        type PalletId: Get<PalletId>;
        type MaxEscrows: Get<u32>;
        type MaxMediators: Get<u32>;
        type MediatorStake: Get<u128>;
        type WeightInfo: WeightInfo;
    }

    #[pallet::pallet]
    #[pallet::without_storage_info]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    #[pallet::getter(fn escrows)]
    pub type Escrows<T: Config> = StorageMap<_, Blake2_128Concat, u64, EscrowInfo<T::AccountId>, OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn escrow_count)]
    pub type EscrowCount<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn next_escrow_id)]
    pub type NextEscrowId<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn mediators)]
    pub type Mediators<T: Config> = StorageMap<_, Blake2_128Concat, T::AccountId, MediatorInfo, OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn mediator_count)]
    pub type MediatorCount<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        EscrowCreated { escrow_id: u64, customer: T::AccountId, merchant: T::AccountId, amount: u128, unlock_block: u32 },
        EscrowReleased { escrow_id: u64 },
        EscrowResolved { escrow_id: u64, resolved_to_customer: bool },
        RefundReceiptIssued { escrow_id: u64, merchant: T::AccountId, customer: T::AccountId, amount: u128 },
        RefundClaimed { escrow_id: u64, customer: T::AccountId, amount: u128 },
        MediatorRegistered { mediator: T::AccountId },
        MediatorSlashed { mediator: T::AccountId, amount: u128 },
    }

    #[pallet::error]
    pub enum Error<T> {
        EscrowNotFound, EscrowNotActive, EscrowAlreadyResolved, NotCustomer, NotMerchant,
        NotMediator, LockPeriodNotExpired, MaxEscrowsReached, MaxMediatorsReached,
        InsufficientStake, MediatorAlreadyRegistered, MediatorNotFound, MediatorNotActive,
        InvalidAmount, Overflow, AlreadyMediator, RefundReceiptNotFound, AssetNotFound,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        #[pallet::call_index(0)]
        #[pallet::weight(10_000)]
        pub fn create_escrow(
            origin: OriginFor<T>, merchant: T::AccountId, asset_id: u32, amount: u128, lock_blocks: u32,
        ) -> DispatchResult {
            let customer = ensure_signed(origin)?;
            ensure!(amount > 0, Error::<T>::InvalidAmount);
            let count = EscrowCount::<T>::get();
            ensure!((count as u32) < T::MaxEscrows::get(), Error::<T>::MaxEscrowsReached);
            let escrow_id = NextEscrowId::<T>::get();
            let unlock_block: u32 = frame_system::Pallet::<T>::block_number().try_into().unwrap_or(0) + lock_blocks;
            T::AssetManager::transfer(asset_id, &customer, &Self::account_id(), amount)?;
            Escrows::<T>::insert(escrow_id, EscrowInfo {
                customer: customer.clone(), merchant: merchant.clone(), amount, asset_id, unlock_block,
                status: EscrowStatus::Active, mediator: None,
            });
            NextEscrowId::<T>::put(escrow_id + 1);
            EscrowCount::<T>::put(count + 1);
            Self::deposit_event(Event::EscrowCreated { escrow_id, customer, merchant: merchant, amount, unlock_block });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(10_000)]
        pub fn flag_dispute(origin: OriginFor<T>, escrow_id: u64) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut escrow = Escrows::<T>::get(escrow_id).ok_or(Error::<T>::EscrowNotFound)?;
            ensure!(escrow.status == EscrowStatus::Active, Error::<T>::EscrowNotActive);
            ensure!(who == escrow.customer, Error::<T>::NotCustomer);
            escrow.status = EscrowStatus::Disputed;
            Escrows::<T>::insert(escrow_id, escrow);
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(10_000)]
        pub fn resolve_by_mediator(origin: OriginFor<T>, escrow_id: u64, resolve_to_customer: bool) -> DispatchResult {
            let mediator = ensure_signed(origin)?;
            let mediator_info = Mediators::<T>::get(&mediator).ok_or(Error::<T>::NotMediator)?;
            ensure!(mediator_info.is_active, Error::<T>::MediatorNotActive);
            let mut escrow = Escrows::<T>::get(escrow_id).ok_or(Error::<T>::EscrowNotFound)?;
            ensure!(escrow.status == EscrowStatus::Disputed, Error::<T>::EscrowNotActive);
            let dest = if resolve_to_customer { escrow.customer.clone() } else { escrow.merchant.clone() };
            T::AssetManager::transfer(escrow.asset_id, &Self::account_id(), &dest, escrow.amount)?;
            escrow.status = if resolve_to_customer { EscrowStatus::ResolvedToCustomer } else { EscrowStatus::ResolvedToMerchant };
            Escrows::<T>::insert(escrow_id, escrow);
            let mut info = mediator_info;
            info.total_judgments += 1;
            info.fair_judgments += 1;
            Mediators::<T>::insert(&mediator, info);
            Self::deposit_event(Event::EscrowResolved { escrow_id, resolved_to_customer: resolve_to_customer });
            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(10_000)]
        pub fn release_escrow(origin: OriginFor<T>, escrow_id: u64) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let escrow = Escrows::<T>::get(escrow_id).ok_or(Error::<T>::EscrowNotFound)?;
            ensure!(escrow.status == EscrowStatus::Active, Error::<T>::EscrowNotActive);
            ensure!(who == escrow.customer || who == escrow.merchant, Error::<T>::NotCustomer);
            let now: u32 = frame_system::Pallet::<T>::block_number().try_into().unwrap_or(0);
            ensure!(now >= escrow.unlock_block, Error::<T>::LockPeriodNotExpired);
            let merchant = escrow.merchant.clone();
            T::AssetManager::transfer(escrow.asset_id, &Self::account_id(), &merchant, escrow.amount)?;
            Escrows::<T>::insert(escrow_id, EscrowInfo {
                customer: escrow.customer.clone(), merchant,
                amount: escrow.amount, asset_id: escrow.asset_id,
                unlock_block: escrow.unlock_block, status: EscrowStatus::ResolvedToMerchant,
                mediator: escrow.mediator.clone(),
            });
            Self::deposit_event(Event::EscrowReleased { escrow_id });
            Ok(())
        }

        #[pallet::call_index(4)]
        #[pallet::weight(10_000)]
        pub fn issue_refund_receipt(origin: OriginFor<T>, escrow_id: u64) -> DispatchResult {
            let merchant = ensure_signed(origin)?;
            let escrow = Escrows::<T>::get(escrow_id).ok_or(Error::<T>::EscrowNotFound)?;
            ensure!(merchant == escrow.merchant, Error::<T>::NotMerchant);
            let receipt = RefundReceipt {
                escrow_id, merchant: merchant.clone(), customer: escrow.customer.clone(),
                amount: escrow.amount,                 issued_at: frame_system::Pallet::<T>::block_number().try_into().unwrap_or(0),
            };
            frame_support::storage::unhashed::put(&Self::refund_receipt_key(escrow_id), &receipt);
            Self::deposit_event(Event::RefundReceiptIssued { escrow_id, merchant, customer: escrow.customer, amount: escrow.amount });
            Ok(())
        }

        #[pallet::call_index(5)]
        #[pallet::weight(10_000)]
        pub fn claim_refund(origin: OriginFor<T>, escrow_id: u64) -> DispatchResult {
            let customer = ensure_signed(origin)?;
            let mut escrow = Escrows::<T>::get(escrow_id).ok_or(Error::<T>::EscrowNotFound)?;
            ensure!(customer == escrow.customer, Error::<T>::NotCustomer);
            let receipt: Option<RefundReceipt<T::AccountId>> =
                frame_support::storage::unhashed::get(&Self::refund_receipt_key(escrow_id));
            ensure!(receipt.is_some(), Error::<T>::RefundReceiptNotFound);
            ensure!(escrow.status == EscrowStatus::Active || escrow.status == EscrowStatus::Disputed, Error::<T>::EscrowNotActive);
            T::AssetManager::transfer(escrow.asset_id, &Self::account_id(), &customer, escrow.amount)?;
            let mut updated = escrow.clone();
            updated.status = EscrowStatus::Refunded;
            Escrows::<T>::insert(escrow_id, updated);
            Self::deposit_event(Event::RefundClaimed { escrow_id, customer, amount: escrow.amount });
            Ok(())
        }

        #[pallet::call_index(6)]
        #[pallet::weight(10_000)]
        pub fn register_mediator(origin: OriginFor<T>) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(!Mediators::<T>::contains_key(&who), Error::<T>::AlreadyMediator);
            let count = MediatorCount::<T>::get();
            ensure!(count < T::MaxMediators::get(), Error::<T>::MaxMediatorsReached);
            T::AssetManager::transfer(1, &who, &Self::account_id(), T::MediatorStake::get())?;
            Mediators::<T>::insert(&who, MediatorInfo {
                stake: T::MediatorStake::get(), total_judgments: 0, fair_judgments: 0,
                registered_at: frame_system::Pallet::<T>::block_number().try_into().unwrap_or(0), is_active: true,
            });
            MediatorCount::<T>::put(count + 1);
            Self::deposit_event(Event::MediatorRegistered { mediator: who });
            Ok(())
        }

        #[pallet::call_index(7)]
        #[pallet::weight(10_000)]
        pub fn slash_mediator(origin: OriginFor<T>, mediator: T::AccountId, amount: u128) -> DispatchResult {
            ensure_root(origin)?;
            let mut info = Mediators::<T>::get(&mediator).ok_or(Error::<T>::MediatorNotFound)?;
            ensure!(amount <= info.stake, Error::<T>::InsufficientStake);
            info.stake -= amount;
            if info.stake.is_zero() { info.is_active = false; }
            T::AssetManager::transfer(1, &Self::account_id(), &mediator, amount)?;
            Mediators::<T>::insert(&mediator, info);
            Self::deposit_event(Event::MediatorSlashed { mediator, amount });
            Ok(())
        }
    }

    impl<T: Config> Pallet<T> {
        pub fn account_id() -> T::AccountId {
            T::PalletId::get().into_account_truncating()
        }
        fn refund_receipt_key(escrow_id: u64) -> Vec<u8> {
            let mut key = b"refund_receipt_".to_vec();
            key.extend_from_slice(&escrow_id.to_le_bytes());
            key
        }
    }
}

pub trait WeightInfo {
    fn create_escrow() -> Weight; fn flag_dispute() -> Weight; fn resolve_by_mediator() -> Weight;
    fn release_escrow() -> Weight; fn issue_refund_receipt() -> Weight; fn claim_refund() -> Weight;
    fn register_mediator() -> Weight; fn slash_mediator() -> Weight;
}

impl WeightInfo for () {
    fn create_escrow() -> Weight { Weight::from_parts(10_000, 0) }
    fn flag_dispute() -> Weight { Weight::from_parts(10_000, 0) }
    fn resolve_by_mediator() -> Weight { Weight::from_parts(10_000, 0) }
    fn release_escrow() -> Weight { Weight::from_parts(10_000, 0) }
    fn issue_refund_receipt() -> Weight { Weight::from_parts(10_000, 0) }
    fn claim_refund() -> Weight { Weight::from_parts(10_000, 0) }
    fn register_mediator() -> Weight { Weight::from_parts(10_000, 0) }
    fn slash_mediator() -> Weight { Weight::from_parts(10_000, 0) }
}
