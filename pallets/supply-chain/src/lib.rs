#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(feature = "std")]
extern crate std;

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
#[cfg(test)]
mod tests;

#[cfg(feature = "runtime-benchmarks")]
mod benchmarking;

use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use frame_support::{dispatch::DispatchResult, ensure, pallet_prelude::*};
use scale_info::TypeInfo;
use sp_std::vec::Vec;

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum OrderStatus {
    Pending,
    Shipped,
    Delivered,
    Cancelled,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum IntentStatus {
    Pending,
    Completed,
    Failed,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo)]
pub struct PurchaseOrder<AccountId, Balance, BlockNumber> {
    pub buyer: AccountId,
    pub supplier: AccountId,
    pub product_ids: Vec<u128>,
    pub total_amount: Balance,
    pub asset_id: u32,
    pub status: OrderStatus,
    pub delivery_by: BlockNumber,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct PaymentIntent<AccountId, Balance>
where
    AccountId: MaxEncodedLen,
    Balance: MaxEncodedLen,
{
    pub from: AccountId,
    pub to: AccountId,
    pub amount: Balance,
    pub asset_id: u32,
    pub status: IntentStatus,
    pub linked_order_id: u64,
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_system::pallet_prelude::*;
    use pallet_swap::AssetManager;
    use sp_runtime::traits::CheckedAdd;

    pub type BalanceOf<T> = <<T as Config>::AssetManager as AssetManager<<T as frame_system::Config>::AccountId>>::Balance;

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;
        type AssetManager: AssetManager<Self::AccountId, Balance = u128>;
        type WeightInfo: WeightInfo;
    }

    #[pallet::pallet]
    #[pallet::without_storage_info]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    #[pallet::getter(fn purchase_orders)]
    pub type PurchaseOrders<T: Config> = StorageMap<_, Blake2_128Concat, u64, PurchaseOrder<T::AccountId, u128, BlockNumberFor<T>>, OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn order_count)]
    pub type OrderCount<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn payment_intents)]
    pub type PaymentIntents<T: Config> = StorageMap<_, Blake2_128Concat, u64, PaymentIntent<T::AccountId, u128>, OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn intent_count)]
    pub type IntentCount<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        OrderCreated { order_id: u64, buyer: T::AccountId, supplier: T::AccountId, total_amount: u128 },
        OrderShipped { order_id: u64 },
        OrderDelivered { order_id: u64, amount_paid: u128 },
        OrderCancelled { order_id: u64 },
        PaymentIntentCreated { intent_id: u64, from: T::AccountId, to: T::AccountId, amount: u128, asset_id: u32, linked_order_id: u64 },
        PaymentCompleted { intent_id: u64 },
        PaymentFailed { intent_id: u64 },
    }

    #[pallet::error]
    pub enum Error<T> {
        OrderNotFound,
        OrderNotPending,
        OrderNotShipped,
        OrderAlreadyDelivered,
        OrderAlreadyCancelled,
        NotAuthorized,
        DeliveryNotDue,
        PaymentIntentNotFound,
        IntentNotPending,
        Overflow,
        Underflow,
        InsufficientBalance,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        #[pallet::call_index(0)]
        #[pallet::weight(10_000)]
        pub fn create_order(
            origin: OriginFor<T>,
            buyer: T::AccountId,
            supplier: T::AccountId,
            product_ids: Vec<u128>,
            total_amount: u128,
            asset_id: u32,
            delivery_by_blocks: BlockNumberFor<T>,
        ) -> DispatchResult {
            ensure_signed(origin)?;
            let order_id = OrderCount::<T>::get();
            let delivery_by = frame_system::Pallet::<T>::block_number()
                .checked_add(&delivery_by_blocks)
                .ok_or(Error::<T>::Overflow)?;
            let order = PurchaseOrder {
                buyer: buyer.clone(),
                supplier: supplier.clone(),
                product_ids,
                total_amount,
                asset_id,
                status: OrderStatus::Pending,
                delivery_by,
            };
            PurchaseOrders::<T>::insert(order_id, order);
            OrderCount::<T>::put(order_id + 1);
            Self::deposit_event(Event::OrderCreated { order_id, buyer, supplier, total_amount });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(10_000)]
        pub fn mark_shipped(
            origin: OriginFor<T>,
            order_id: u64,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut order = PurchaseOrders::<T>::get(order_id).ok_or(Error::<T>::OrderNotFound)?;
            ensure!(who == order.supplier, Error::<T>::NotAuthorized);
            ensure!(matches!(order.status, OrderStatus::Pending), Error::<T>::OrderNotPending);
            ensure!(
                frame_system::Pallet::<T>::block_number() >= order.delivery_by,
                Error::<T>::DeliveryNotDue
            );
            order.status = OrderStatus::Shipped;
            PurchaseOrders::<T>::insert(order_id, order);
            Self::deposit_event(Event::OrderShipped { order_id });
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(10_000)]
        pub fn mark_delivered(
            origin: OriginFor<T>,
            order_id: u64,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut order = PurchaseOrders::<T>::get(order_id).ok_or(Error::<T>::OrderNotFound)?;
            ensure!(who == order.buyer || who == order.supplier, Error::<T>::NotAuthorized);
            ensure!(matches!(order.status, OrderStatus::Shipped), Error::<T>::OrderNotShipped);
            let amount_paid = order.total_amount;
            T::AssetManager::transfer(order.asset_id, &order.buyer, &order.supplier, amount_paid)?;
            order.status = OrderStatus::Delivered;
            PurchaseOrders::<T>::insert(order_id, order);
            Self::deposit_event(Event::OrderDelivered { order_id, amount_paid });
            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(10_000)]
        pub fn cancel_order(
            origin: OriginFor<T>,
            order_id: u64,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut order = PurchaseOrders::<T>::get(order_id).ok_or(Error::<T>::OrderNotFound)?;
            ensure!(who == order.buyer, Error::<T>::NotAuthorized);
            ensure!(matches!(order.status, OrderStatus::Pending), Error::<T>::OrderNotPending);
            order.status = OrderStatus::Cancelled;
            PurchaseOrders::<T>::insert(order_id, order);
            Self::deposit_event(Event::OrderCancelled { order_id });
            Ok(())
        }

        #[pallet::call_index(4)]
        #[pallet::weight(10_000)]
        pub fn create_payment_intent(
            origin: OriginFor<T>,
            from: T::AccountId,
            to: T::AccountId,
            amount: u128,
            asset_id: u32,
            linked_order_id: u64,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(who == from, Error::<T>::NotAuthorized);
            let intent_id = IntentCount::<T>::get();
            let intent = PaymentIntent {
                from: from.clone(),
                to: to.clone(),
                amount,
                asset_id,
                status: IntentStatus::Pending,
                linked_order_id,
            };
            PaymentIntents::<T>::insert(intent_id, intent);
            IntentCount::<T>::put(intent_id + 1);
            Self::deposit_event(Event::PaymentIntentCreated { intent_id, from, to, amount, asset_id, linked_order_id });
            Ok(())
        }

        #[pallet::call_index(5)]
        #[pallet::weight(10_000)]
        pub fn complete_payment(
            origin: OriginFor<T>,
            intent_id: u64,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut intent = PaymentIntents::<T>::get(intent_id).ok_or(Error::<T>::PaymentIntentNotFound)?;
            ensure!(who == intent.from, Error::<T>::NotAuthorized);
            ensure!(matches!(intent.status, IntentStatus::Pending), Error::<T>::IntentNotPending);
            T::AssetManager::transfer(intent.asset_id, &intent.from, &intent.to, intent.amount)?;
            intent.status = IntentStatus::Completed;
            PaymentIntents::<T>::insert(intent_id, intent);
            Self::deposit_event(Event::PaymentCompleted { intent_id });
            Ok(())
        }

        #[pallet::call_index(6)]
        #[pallet::weight(10_000)]
        pub fn fail_payment(
            origin: OriginFor<T>,
            intent_id: u64,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut intent = PaymentIntents::<T>::get(intent_id).ok_or(Error::<T>::PaymentIntentNotFound)?;
            ensure!(who == intent.from, Error::<T>::NotAuthorized);
            ensure!(matches!(intent.status, IntentStatus::Pending), Error::<T>::IntentNotPending);
            intent.status = IntentStatus::Failed;
            PaymentIntents::<T>::insert(intent_id, intent);
            Self::deposit_event(Event::PaymentFailed { intent_id });
            Ok(())
        }
    }
}

pub trait WeightInfo {
    fn create_order() -> Weight;
    fn mark_shipped() -> Weight;
    fn mark_delivered() -> Weight;
    fn cancel_order() -> Weight;
    fn create_payment_intent() -> Weight;
    fn complete_payment() -> Weight;
    fn fail_payment() -> Weight;
}

impl WeightInfo for () {
    fn create_order() -> Weight { Weight::from_parts(10_000, 0) }
    fn mark_shipped() -> Weight { Weight::from_parts(10_000, 0) }
    fn mark_delivered() -> Weight { Weight::from_parts(10_000, 0) }
    fn cancel_order() -> Weight { Weight::from_parts(10_000, 0) }
    fn create_payment_intent() -> Weight { Weight::from_parts(10_000, 0) }
    fn complete_payment() -> Weight { Weight::from_parts(10_000, 0) }
    fn fail_payment() -> Weight { Weight::from_parts(10_000, 0) }
}
