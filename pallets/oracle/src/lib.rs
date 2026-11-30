#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(feature = "std")]
extern crate std;

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

use frame_support::pallet_prelude::*;
use sp_std::vec::Vec;
use sp_runtime::FixedU128;
use codec::DecodeWithMemTracking;

pub const MAX_PAIRS: u32 = 100;
pub const RATE_EXPIRY_BLOCKS: u32 = 600;

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_system::pallet_prelude::*;

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;
        type AuthorityOrigin: EnsureOrigin<Self::RuntimeOrigin>;
        type MaxPairs: Get<u32>;
        type RateExpiryBlocks: Get<u32>;
        type WeightInfo: WeightInfo;
    }

    #[pallet::pallet]
    #[pallet::without_storage_info]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    #[pallet::getter(fn rates)]
    pub type Rates<T: Config> = StorageMap<_, Blake2_128Concat, (u32, u32), RateInfo, OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn oracles)]
    pub type Oracles<T: Config> = StorageValue<_, Vec<T::AccountId>, ValueQuery>;

    #[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo, MaxEncodedLen)]
    pub struct RateInfo {
        pub rate: FixedU128,
        pub updated_at: u32,
        pub decimals: u8,
    }

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        RateUpdated { currency_in: u32, currency_out: u32, rate: FixedU128, updated_at: u32 },
        OracleAdded { oracle: T::AccountId },
        OracleRemoved { oracle: T::AccountId },
    }

    #[pallet::error]
    pub enum Error<T> {
        RateExpired,
        RateNotFound,
        MaxPairsReached,
        SameCurrency,
        InvalidRate,
        OracleAlreadyExists,
        OracleNotFound,
        NotAuthorized,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        #[pallet::call_index(0)]
        #[pallet::weight(10_000)]
        pub fn set_rate(
            origin: OriginFor<T>,
            currency_in: u32,
            currency_out: u32,
            rate: FixedU128,
            decimals: u8,
        ) -> DispatchResult {
            T::AuthorityOrigin::ensure_origin(origin)?;
            ensure!(currency_in != currency_out, Error::<T>::SameCurrency);
            ensure!(rate != FixedU128::from(0), Error::<T>::InvalidRate);
            let now: u32 = frame_system::Pallet::<T>::block_number().try_into().unwrap_or(0);

            let info = RateInfo { rate, updated_at: now, decimals };
            Rates::<T>::insert((currency_in, currency_out), info);
            Self::deposit_event(Event::RateUpdated { currency_in, currency_out, rate, updated_at: now });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(10_000)]
        pub fn add_oracle(origin: OriginFor<T>, oracle: T::AccountId) -> DispatchResult {
            T::AuthorityOrigin::ensure_origin(origin)?;
            let mut oracles = Oracles::<T>::get();
            ensure!(!oracles.contains(&oracle), Error::<T>::OracleAlreadyExists);
            oracles.push(oracle.clone());
            Oracles::<T>::put(oracles);
            Self::deposit_event(Event::OracleAdded { oracle });
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(10_000)]
        pub fn remove_oracle(origin: OriginFor<T>, oracle: T::AccountId) -> DispatchResult {
            T::AuthorityOrigin::ensure_origin(origin)?;
            let mut oracles = Oracles::<T>::get();
            let pos = oracles.iter().position(|o| *o == oracle).ok_or(Error::<T>::OracleNotFound)?;
            oracles.remove(pos);
            Oracles::<T>::put(oracles);
            Self::deposit_event(Event::OracleRemoved { oracle });
            Ok(())
        }
    }

    impl<T: Config> Pallet<T> {
        pub fn get_rate(currency_in: u32, currency_out: u32) -> Option<RateInfo> {
            let info = Rates::<T>::get((currency_in, currency_out))?;
            let now: u32 = frame_system::Pallet::<T>::block_number().try_into().unwrap_or(0);
            let expiry = T::RateExpiryBlocks::get();
            if now > info.updated_at + expiry { return None; }
            Some(info)
        }

        pub fn convert_amount(amount: u128, from_currency: u32, to_currency: u32) -> Option<u128> {
            if from_currency == to_currency { return Some(amount); }
            let info = Self::get_rate(from_currency, to_currency)?;
            let rate_u128: u128 = info.rate.into_inner().into();
            Some(amount.checked_mul(rate_u128)?.checked_div(1_000_000_000_000_000_000u128)?)
        }
    }
}

pub trait WeightInfo {
    fn set_rate() -> Weight;
    fn add_oracle() -> Weight;
    fn remove_oracle() -> Weight;
}

impl WeightInfo for () {
    fn set_rate() -> Weight { Weight::from_parts(10_000, 0) }
    fn add_oracle() -> Weight { Weight::from_parts(10_000, 0) }
    fn remove_oracle() -> Weight { Weight::from_parts(10_000, 0) }
}

