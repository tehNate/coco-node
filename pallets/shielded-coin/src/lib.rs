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
    traits::{
        Get,
        tokens::fungible::Mutate,
        tokens::Preservation,
    },
    PalletId,
};
use frame_system::pallet_prelude::*;
use scale_info::TypeInfo;
use sp_io::hashing::blake2_256;
use sp_runtime::{
    traits::{AccountIdConversion, AtLeast32BitUnsigned, MaybeSerializeDeserialize},
    Saturating,
};
use sp_std::vec::Vec;

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
#[scale_info(skip_type_params(T))]
pub struct StealthOutput<T: Config> {
    pub amount: T::Balance,
    pub recipient_view_tag: u8,
    pub ephemeral_key: [u8; 32],
    pub encrypted_recipient: [u8; 32],
    pub claimed: bool,
    pub claimed_by: Option<T::AccountId>,
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type Balance: Parameter
            + Member
            + AtLeast32BitUnsigned
            + codec::Codec
            + Default
            + Copy
            + MaxEncodedLen
            + TypeInfo
            + From<u128>
            + MaybeSerializeDeserialize;

        type NativeCurrency: Mutate<Self::AccountId, Balance = Self::Balance>;

        #[pallet::constant]
        type PalletId: Get<PalletId>;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    // =========================================================================
    // STORAGE
    // =========================================================================

    #[pallet::storage]
    #[pallet::getter(fn stealth_meta_addresses)]
    pub type StealthMetaAddresses<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        ([u8; 32], [u8; 32]),
        OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn stealth_outputs)]
    pub type StealthOutputs<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        [u8; 32],
        StealthOutput<T>,
        OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn stealth_output_counter)]
    pub type StealthOutputCounter<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    pub type PalletBalance<T: Config> = StorageValue<_, T::Balance, ValueQuery>;

    // =========================================================================
    // EVENTS
    // =========================================================================

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        StealthAddressRegistered {
            account: T::AccountId,
        },
        StealthTransferSent {
            output_id: [u8; 32],
            amount: T::Balance,
        },
        StealthOutputClaimed {
            output_id: [u8; 32],
            claimer: T::AccountId,
            amount: T::Balance,
        },
    }

    // =========================================================================
    // ERRORS
    // =========================================================================

    #[pallet::error]
    pub enum Error<T> {
        StealthAddressNotRegistered,
        StealthOutputNotFound,
        StealthOutputAlreadyClaimed,
        InvalidStealthProof,
        InvalidRecipient,
        AmountOverflow,
        BalanceUnderflow,
        DepositOverflow,
    }

    // =========================================================================
    // EXTRINSICS
    // =========================================================================

    #[pallet::call]
    impl<T: Config> Pallet<T> {

        #[pallet::call_index(0)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn register_stealth_address(
            origin: OriginFor<T>,
            scan_key: [u8; 32],
            spend_key: [u8; 32],
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            StealthMetaAddresses::<T>::insert(&who, (scan_key, spend_key));
            Self::deposit_event(Event::StealthAddressRegistered { account: who });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(Weight::from_parts(100_000_000, 0))]
        pub fn transfer_stealth(
            origin: OriginFor<T>,
            recipient: T::AccountId,
            amount: T::Balance,
            ephemeral_key: [u8; 32],
            encrypted_recipient: [u8; 32],
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;

            ensure!(
                StealthMetaAddresses::<T>::contains_key(&recipient),
                Error::<T>::StealthAddressNotRegistered
            );

            T::NativeCurrency::transfer(
                &sender,
                &Self::account_id(),
                amount,
                Preservation::Expendable,
            )?;

            let (recipient_scan, _recipient_spend) =
                StealthMetaAddresses::<T>::get(&recipient)
                    .ok_or(Error::<T>::StealthAddressNotRegistered)?;

            let mut view_tag_input = [0u8; 64];
            view_tag_input[0..32].copy_from_slice(&recipient_scan);
            view_tag_input[32..64].copy_from_slice(&ephemeral_key);
            let view_tag_hash = blake2_256(&view_tag_input);
            let view_tag = view_tag_hash[0];

            let counter = StealthOutputCounter::<T>::get();
            let next = counter.checked_add(1).ok_or(Error::<T>::DepositOverflow)?;
            StealthOutputCounter::<T>::set(next);

            let mut output_id_input = Vec::new();
            output_id_input.extend_from_slice(&next.to_le_bytes());
            output_id_input.extend_from_slice(&ephemeral_key);
            let output_id = blake2_256(&output_id_input);

            StealthOutputs::<T>::insert(&output_id, StealthOutput::<T> {
                amount,
                recipient_view_tag: view_tag,
                ephemeral_key,
                encrypted_recipient,
                claimed: false,
                claimed_by: None,
            });

            let mut pallet_balance = PalletBalance::<T>::get();
            pallet_balance = pallet_balance.saturating_add(amount);
            PalletBalance::<T>::set(pallet_balance);

            Self::deposit_event(Event::StealthTransferSent {
                output_id,
                amount,
            });
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn claim_stealth_output(
            origin: OriginFor<T>,
            output_id: [u8; 32],
            scan_key: [u8; 32],
        ) -> DispatchResult {
            let claimer = ensure_signed(origin)?;

            let mut output = StealthOutputs::<T>::get(&output_id)
                .ok_or(Error::<T>::StealthOutputNotFound)?;

            ensure!(!output.claimed, Error::<T>::StealthOutputAlreadyClaimed);

            let mut view_tag_input = [0u8; 64];
            view_tag_input[0..32].copy_from_slice(&scan_key);
            view_tag_input[32..64].copy_from_slice(&output.ephemeral_key);
            let view_tag_hash = blake2_256(&view_tag_input);
            ensure!(
                view_tag_hash[0] == output.recipient_view_tag,
                Error::<T>::InvalidStealthProof
            );

            let amount = output.amount;
            T::NativeCurrency::transfer(
                &Self::account_id(),
                &claimer,
                amount,
                Preservation::Expendable,
            )?;

            output.claimed = true;
            output.claimed_by = Some(claimer.clone());
            StealthOutputs::<T>::insert(&output_id, output);

            let mut pallet_balance = PalletBalance::<T>::get();
            pallet_balance = pallet_balance.saturating_sub(amount);
            PalletBalance::<T>::set(pallet_balance);

            Self::deposit_event(Event::StealthOutputClaimed {
                output_id,
                claimer,
                amount,
            });
            Ok(())
        }
    }

    // =========================================================================
    // IMPLEMENTATION
    // =========================================================================

    impl<T: Config> Pallet<T> {

        pub fn account_id() -> T::AccountId {
            T::PalletId::get().into_account_truncating()
        }

        pub fn internal_get_stealth_output(output_id: &[u8; 32]) -> Option<StealthOutput<T>> {
            StealthOutputs::<T>::get(output_id)
        }
    }

    // =========================================================================
    // GENESIS
    // =========================================================================

    #[pallet::genesis_config]
    #[derive(frame_support::DefaultNoBound)]
    pub struct GenesisConfig<T: Config> {
        #[serde(skip)]
        pub _phantom: sp_std::marker::PhantomData<T>,
    }

    #[pallet::genesis_build]
    impl<T: Config> BuildGenesisConfig for GenesisConfig<T> {
        fn build(&self) {
        }
    }
}
