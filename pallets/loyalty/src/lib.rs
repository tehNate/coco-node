#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(feature = "std")]
extern crate std;

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
#[cfg(test)]
mod tests;

use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use frame_support::{
    dispatch::DispatchResult,
    ensure,
    pallet_prelude::*,
    traits::Get,
};
use scale_info::TypeInfo;
use sp_runtime::{
    traits::{AtLeast32BitUnsigned, Zero},
    Permill,
};

pub trait AssetManager<AccountId> {
    type Balance: AtLeast32BitUnsigned + Copy + Default + codec::Codec + MaxEncodedLen;
    fn transfer(asset_id: u32, from: &AccountId, to: &AccountId, amount: Self::Balance) -> DispatchResult;
    fn mint_into(asset_id: u32, to: &AccountId, amount: Self::Balance) -> DispatchResult;
    fn burn_from(asset_id: u32, from: &AccountId, amount: Self::Balance) -> DispatchResult;
    fn balance(asset_id: u32, who: &AccountId) -> Self::Balance;
    fn total_supply(asset_id: u32) -> Self::Balance;
    fn create(asset_id: u32, creator: &AccountId, min_balance: Self::Balance) -> DispatchResult;
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_system::pallet_prelude::*;

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct LoyaltyProgram<AccountId>
    where
        AccountId: MaxEncodedLen,
    {
        pub asset_id: u32,
        pub earn_rate: Permill,
        pub burn_rate: Permill,
        pub is_active: bool,
        pub owner: AccountId,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct ReferralInfo<AccountId>
    where
        AccountId: MaxEncodedLen,
    {
        pub referrer: Option<AccountId>,
        pub referred_count: u128,
        pub total_earned: u128,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct ProgramConfig {
        pub min_purchase: u128,
    }

    impl Default for ProgramConfig {
        fn default() -> Self {
            Self { min_purchase: 0 }
        }
    }

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;
        type AssetManager: AssetManager<Self::AccountId, Balance = u128>;
        type RewardAssetId: Get<u32>;
        type ReferralPayoutAmount: Get<u128>;
        type WeightInfo: WeightInfo;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    #[pallet::getter(fn loyalty_programs)]
    pub type LoyaltyPrograms<T: Config> =
        StorageMap<_, Blake2_128Concat, T::AccountId, LoyaltyProgram<T::AccountId>, OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn member_points)]
    pub type MemberPoints<T: Config> =
        StorageMap<_, Blake2_128Concat, (T::AccountId, T::AccountId), u128, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn referral_codes)]
    pub type ReferralCodes<T: Config> =
        StorageMap<_, Blake2_128Concat, T::AccountId, ReferralInfo<T::AccountId>, OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn referral_payouts)]
    pub type ReferralPayouts<T: Config> =
        StorageMap<_, Blake2_128Concat, T::AccountId, u128, ValueQuery>;

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        LoyaltyProgramCreated {
            who: T::AccountId,
            asset_id: u32,
            earn_rate: Permill,
            burn_rate: Permill,
        },
        LoyaltyProgramDeactivated {
            who: T::AccountId,
        },
        PointsEarned {
            merchant: T::AccountId,
            customer: T::AccountId,
            points: u128,
        },
        PointsRedeemed {
            merchant: T::AccountId,
            customer: T::AccountId,
            points_burned: u128,
            token_amount: u128,
        },
        ReferralCodeCreated {
            who: T::AccountId,
        },
        ReferralSubmitted {
            new_merchant: T::AccountId,
            referrer: T::AccountId,
        },
        ReferralPayoutProcessed {
            referrer: T::AccountId,
            amount: u128,
        },
    }

    #[pallet::error]
    pub enum Error<T> {
        ProgramNotFound,
        ProgramAlreadyExists,
        ProgramNotActive,
        InsufficientPoints,
        ReferralCodeAlreadyExists,
        ReferralCodeNotFound,
        AlreadyReferred,
        NoPendingPayout,
        Overflow,
        NotProgramOwner,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        #[pallet::call_index(0)]
        #[pallet::weight(10_000)]
        pub fn create_loyalty_program(
            origin: OriginFor<T>,
            asset_id: u32,
            earn_rate: Permill,
            burn_rate: Permill,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(!LoyaltyPrograms::<T>::contains_key(&who), Error::<T>::ProgramAlreadyExists);

            let program = LoyaltyProgram {
                asset_id,
                earn_rate,
                burn_rate,
                is_active: true,
                owner: who.clone(),
            };

            LoyaltyPrograms::<T>::insert(&who, program);

            Self::deposit_event(Event::LoyaltyProgramCreated {
                who,
                asset_id,
                earn_rate,
                burn_rate,
            });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(10_000)]
        pub fn deactivate_program(
            origin: OriginFor<T>,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut program = LoyaltyPrograms::<T>::get(&who).ok_or(Error::<T>::ProgramNotFound)?;
            ensure!(program.owner == who, Error::<T>::NotProgramOwner);
            program.is_active = false;
            LoyaltyPrograms::<T>::insert(&who, program);

            Self::deposit_event(Event::LoyaltyProgramDeactivated { who });
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(10_000)]
        pub fn earn_points(
            origin: OriginFor<T>,
            merchant: T::AccountId,
            customer: T::AccountId,
            purchase_amount: u128,
        ) -> DispatchResult {
            let _who = ensure_signed(origin)?;
            let program = LoyaltyPrograms::<T>::get(&merchant).ok_or(Error::<T>::ProgramNotFound)?;
            ensure!(program.is_active, Error::<T>::ProgramNotActive);

            let points = program.earn_rate * purchase_amount;
            MemberPoints::<T>::mutate((merchant.clone(), customer.clone()), |p| *p += points);

            Self::deposit_event(Event::PointsEarned {
                merchant,
                customer,
                points,
            });
            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(10_000)]
        pub fn redeem_points(
            origin: OriginFor<T>,
            merchant: T::AccountId,
            amount: u128,
        ) -> DispatchResult {
            let customer = ensure_signed(origin)?;
            let program = LoyaltyPrograms::<T>::get(&merchant).ok_or(Error::<T>::ProgramNotFound)?;
            ensure!(program.is_active, Error::<T>::ProgramNotActive);

            let points = MemberPoints::<T>::get((merchant.clone(), customer.clone()));
            ensure!(points >= amount, Error::<T>::InsufficientPoints);

            let token_amount = program.burn_rate * amount;
            ensure!(!token_amount.is_zero(), Error::<T>::Overflow);

            T::AssetManager::transfer(program.asset_id, &program.owner, &customer, token_amount)?;

            let remaining = points.checked_sub(amount).ok_or(Error::<T>::Overflow)?;
            if remaining.is_zero() {
                MemberPoints::<T>::remove((merchant.clone(), customer.clone()));
            } else {
                MemberPoints::<T>::insert((merchant.clone(), customer.clone()), remaining);
            }

            Self::deposit_event(Event::PointsRedeemed {
                merchant,
                customer,
                points_burned: amount,
                token_amount,
            });
            Ok(())
        }

        #[pallet::call_index(4)]
        #[pallet::weight(10_000)]
        pub fn create_referral(
            origin: OriginFor<T>,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(!ReferralCodes::<T>::contains_key(&who), Error::<T>::ReferralCodeAlreadyExists);

            let info = ReferralInfo {
                referrer: None,
                referred_count: 0,
                total_earned: 0,
            };
            ReferralCodes::<T>::insert(&who, info);

            Self::deposit_event(Event::ReferralCodeCreated { who });
            Ok(())
        }

        #[pallet::call_index(5)]
        #[pallet::weight(10_000)]
        pub fn submit_referral(
            origin: OriginFor<T>,
            new_merchant: T::AccountId,
            referrer: T::AccountId,
        ) -> DispatchResult {
            let _who = ensure_signed(origin)?;
            ensure!(ReferralCodes::<T>::contains_key(&referrer), Error::<T>::ReferralCodeNotFound);

            if let Some(info) = ReferralCodes::<T>::get(&new_merchant) {
                ensure!(info.referrer.is_none(), Error::<T>::AlreadyReferred);
            }

            let new_info = ReferralInfo {
                referrer: Some(referrer.clone()),
                referred_count: 0,
                total_earned: 0,
            };
            ReferralCodes::<T>::insert(&new_merchant, new_info);

            ReferralCodes::<T>::mutate(&referrer, |maybe_info| {
                if let Some(info) = maybe_info {
                    info.referred_count = info.referred_count.checked_add(1).unwrap_or(info.referred_count);
                }
            });

            ReferralPayouts::<T>::mutate(&referrer, |p| {
                *p += T::ReferralPayoutAmount::get();
            });

            Self::deposit_event(Event::ReferralSubmitted {
                new_merchant,
                referrer,
            });
            Ok(())
        }

        #[pallet::call_index(6)]
        #[pallet::weight(10_000)]
        pub fn process_referral_payout(
            origin: OriginFor<T>,
            referrer: T::AccountId,
        ) -> DispatchResult {
            let _who = ensure_signed(origin)?;
            let pending = ReferralPayouts::<T>::get(&referrer);
            ensure!(!pending.is_zero(), Error::<T>::NoPendingPayout);

            T::AssetManager::mint_into(T::RewardAssetId::get(), &referrer, pending)?;

            ReferralPayouts::<T>::remove(&referrer);

            ReferralCodes::<T>::mutate(&referrer, |maybe_info| {
                if let Some(info) = maybe_info {
                    info.total_earned = info.total_earned
                        .checked_add(pending)
                        .unwrap_or(info.total_earned);
                }
            });

            Self::deposit_event(Event::ReferralPayoutProcessed {
                referrer,
                amount: pending,
            });
            Ok(())
        }
    }
}

pub trait WeightInfo {
    fn create_loyalty_program() -> Weight;
    fn deactivate_program() -> Weight;
    fn earn_points() -> Weight;
    fn redeem_points() -> Weight;
    fn create_referral() -> Weight;
    fn submit_referral() -> Weight;
    fn process_referral_payout() -> Weight;
}

impl WeightInfo for () {
    fn create_loyalty_program() -> Weight { Weight::from_parts(10_000, 0) }
    fn deactivate_program() -> Weight { Weight::from_parts(10_000, 0) }
    fn earn_points() -> Weight { Weight::from_parts(10_000, 0) }
    fn redeem_points() -> Weight { Weight::from_parts(10_000, 0) }
    fn create_referral() -> Weight { Weight::from_parts(10_000, 0) }
    fn submit_referral() -> Weight { Weight::from_parts(10_000, 0) }
    fn process_referral_payout() -> Weight { Weight::from_parts(10_000, 0) }
}
