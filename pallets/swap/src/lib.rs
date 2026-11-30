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
    traits::{Get},
    PalletId,
};
use scale_info::TypeInfo;
use sp_runtime::{
    traits::{AccountIdConversion, AtLeast32BitUnsigned},
    Permill,
};
/// Trait for asset operations used by the swap pallet.
/// Implemented by the Runtime to wrap pallet-assets calls.
pub trait AssetManager<AccountId> {
    type Balance: AtLeast32BitUnsigned + Copy + Default + codec::Codec + MaxEncodedLen + Into<u128> + From<u128>;
    fn transfer(asset_id: u32, from: &AccountId, to: &AccountId, amount: Self::Balance) -> DispatchResult;
    fn mint_into(asset_id: u32, to: &AccountId, amount: Self::Balance) -> DispatchResult;
    fn burn_from(asset_id: u32, from: &AccountId, amount: Self::Balance) -> DispatchResult;
    fn balance(asset_id: u32, who: &AccountId) -> Self::Balance;
    fn total_supply(asset_id: u32) -> Self::Balance;
    fn create(asset_id: u32, creator: &AccountId, min_balance: Self::Balance) -> DispatchResult;
}

/// Prevents bridged (wrapped) assets from being used in AMM pools.
pub trait BridgeAssetGuard {
    fn is_bridged(asset_id: u32) -> bool;
}

impl BridgeAssetGuard for () {
    fn is_bridged(_asset_id: u32) -> bool {
        false
    }
}

/// Prevents sanctioned assets/accounts from using the AMM.
pub trait SanctionsChecker<AccountId> {
    fn is_sanctioned(asset_id: u32, who: &AccountId) -> bool;
}

impl<AccountId> SanctionsChecker<AccountId> for () {
    fn is_sanctioned(_asset_id: u32, _who: &AccountId) -> bool {
        false
    }
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_system::pallet_prelude::*;

    pub type BalanceOf<T> = <<T as Config>::AssetManager as AssetManager<<T as frame_system::Config>::AccountId>>::Balance;

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct PoolInfo {
        pub asset_0: u32,
        pub asset_1: u32,
        pub reserve_0: u128,
        pub reserve_1: u128,
        pub lp_token_id: u32,
        pub swap_fee: Permill,
        pub is_active: bool,
        pub total_liquidity: u128,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub struct LiquidityPosition {
        pub lp_balance: u128,
        pub pool_id: u32,
    }

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;
        type AssetManager: AssetManager<Self::AccountId, Balance = u128>;
        type PalletId: Get<PalletId>;
        type MaxPools: Get<u32>;
        type NativeAssetId: Get<u32>;
        type HubAssetId: Get<u32>;
        type BridgeGuard: BridgeAssetGuard;
        type Sanctions: SanctionsChecker<Self::AccountId>;
        type WeightInfo: WeightInfo;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    #[pallet::getter(fn pools)]
    pub type Pools<T: Config> = StorageMap<_, Blake2_128Concat, u32, PoolInfo, OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn pool_count)]
    pub type PoolCount<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn next_pool_id)]
    pub type NextPoolId<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn liquidity_positions)]
    pub type LiquidityPositions<T: Config> =
        StorageMap<_, Blake2_128Concat, (T::AccountId, u32), LiquidityPosition, OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn user_pool_shares)]
    pub type UserPoolShares<T: Config> =
        StorageMap<_, Blake2_128Concat, (T::AccountId, u32), u128, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn asset_pool)]
    pub type AssetPool<T: Config> = StorageMap<_, Blake2_128Concat, u32, u32, OptionQuery>;

    /// Protocol fee taken on top of the pool LP fee, paid in the input asset.
    #[pallet::storage]
    #[pallet::getter(fn protocol_fee)]
    pub type ProtocolFee<T: Config> = StorageValue<_, Permill, ValueQuery>;

    /// Recipient of the protocol fee (the CoCo Taxes wallet).
    #[pallet::storage]
    #[pallet::getter(fn protocol_fee_account)]
    pub type ProtocolFeeAccount<T: Config> = StorageValue<_, T::AccountId, OptionQuery>;

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        PoolCreated { pool_id: u32, asset_0: u32, asset_1: u32, lp_token_id: u32 },
        LiquidityAdded { who: T::AccountId, pool_id: u32, amount_0: u128, amount_1: u128, lp_tokens_minted: u128 },
        LiquidityRemoved { who: T::AccountId, pool_id: u32, amount_0: u128, amount_1: u128, lp_tokens_burned: u128 },
        Swapped { who: T::AccountId, pool_id: u32, asset_in: u32, asset_out: u32, amount_in: u128, amount_out: u128, fee: u128 },
        PoolDeactivated { pool_id: u32 },
        ProtocolFeeChanged { fee_percent: u32, fee_account: Option<T::AccountId> },
        TaxCollected { who: T::AccountId, pool_id: u32, asset_id: u32, amount: u128, account: T::AccountId },
    }

    #[pallet::error]
    pub enum Error<T> {
        PoolNotFound,
        PoolAlreadyExists,
        MaxPoolsReached,
        InsufficientLiquidity,
        InsufficientOutputAmount,
        InvalidAmount,
        SameAsset,
        Overflow,
        Underflow,
        PoolNotActive,
        NameTooLong,
        InvalidSwapFee,
        AssetNotInPool,
        NoLiquidityPosition,
        AssetNotCreated,
        BridgedAssetNotAllowed,
        Sanctioned,
        InvalidFee,
        FeeAccountNotSet,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        #[pallet::call_index(0)]
        #[pallet::weight(10_000)]
        pub fn create_pool(
            origin: OriginFor<T>,
            asset_0: u32,
            asset_1: u32,
            swap_fee: Permill,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(asset_0 != asset_1, Error::<T>::SameAsset);
            ensure!(
                !T::BridgeGuard::is_bridged(asset_0) && !T::BridgeGuard::is_bridged(asset_1),
                Error::<T>::BridgedAssetNotAllowed
            );
            ensure!(
                !T::Sanctions::is_sanctioned(asset_0, &who)
                    && !T::Sanctions::is_sanctioned(asset_1, &who),
                Error::<T>::Sanctioned
            );
            ensure!(swap_fee <= Permill::from_percent(1), Error::<T>::InvalidSwapFee);
            ensure!(!AssetPool::<T>::contains_key(asset_0) || !AssetPool::<T>::contains_key(asset_1), Error::<T>::PoolAlreadyExists);

            let pool_count = PoolCount::<T>::get();
            ensure!(pool_count < T::MaxPools::get(), Error::<T>::MaxPoolsReached);

            let pool_id = NextPoolId::<T>::get();
            let lp_token_id = Self::generate_lp_token_id(pool_id);

            T::AssetManager::create(lp_token_id, &Self::account_id(), 1u128)?;

            let pool = PoolInfo {
                asset_0, asset_1,
                reserve_0: 0, reserve_1: 0,
                lp_token_id,
                swap_fee,
                is_active: true,
                total_liquidity: 0,
            };

            Pools::<T>::insert(pool_id, pool);
            AssetPool::<T>::insert(asset_0, pool_id);
            AssetPool::<T>::insert(asset_1, pool_id);
            NextPoolId::<T>::put(pool_id + 1);
            PoolCount::<T>::put(pool_count + 1);

            Self::deposit_event(Event::PoolCreated { pool_id, asset_0, asset_1, lp_token_id });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(10_000)]
        pub fn add_liquidity(
            origin: OriginFor<T>,
            pool_id: u32,
            amount_0_desired: u128,
            amount_1_desired: u128,
            amount_0_min: u128,
            amount_1_min: u128,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut pool = Pools::<T>::get(pool_id).ok_or(Error::<T>::PoolNotFound)?;
            ensure!(
                !T::BridgeGuard::is_bridged(pool.asset_0) && !T::BridgeGuard::is_bridged(pool.asset_1),
                Error::<T>::BridgedAssetNotAllowed
            );
            ensure!(
                !T::Sanctions::is_sanctioned(pool.asset_0, &who)
                    && !T::Sanctions::is_sanctioned(pool.asset_1, &who),
                Error::<T>::Sanctioned
            );
            ensure!(pool.is_active, Error::<T>::PoolNotActive);
            ensure!(amount_0_desired > 0 && amount_1_desired > 0, Error::<T>::InvalidAmount);

            let (actual_0, actual_1) = if pool.reserve_0 == 0 && pool.reserve_1 == 0 {
                (amount_0_desired, amount_1_desired)
            } else {
                let opt_ratio = amount_1_desired
                    .checked_mul(pool.reserve_0)
                    .and_then(|r| r.checked_div(pool.reserve_1))
                    .ok_or(Error::<T>::Overflow)?;
                if opt_ratio <= amount_0_desired {
                    ensure!(opt_ratio >= amount_0_min, Error::<T>::InsufficientOutputAmount);
                    (opt_ratio, amount_1_desired)
                } else {
                    let opt_ratio_2 = amount_0_desired
                        .checked_mul(pool.reserve_1)
                        .and_then(|r| r.checked_div(pool.reserve_0))
                        .ok_or(Error::<T>::Overflow)?;
                    ensure!(opt_ratio_2 >= amount_1_min, Error::<T>::InsufficientOutputAmount);
                    (amount_0_desired, opt_ratio_2)
                }
            };

            T::AssetManager::transfer(pool.asset_0, &who, &Self::account_id(), actual_0)?;
            T::AssetManager::transfer(pool.asset_1, &who, &Self::account_id(), actual_1)?;

            let total_supply = T::AssetManager::total_supply(pool.lp_token_id);
            let lp_tokens = if total_supply == 0 {
                let sqrt_product = Self::sqrt(actual_0.checked_mul(actual_1).ok_or(Error::<T>::Overflow)?);
                let min_liquidity = 1000u128;
                let lp = sqrt_product.checked_sub(min_liquidity).ok_or(Error::<T>::Underflow)?;
                T::AssetManager::mint_into(pool.lp_token_id, &Self::account_id(), min_liquidity)?;
                lp
            } else {
                actual_0
                    .checked_mul(total_supply)
                    .and_then(|r| r.checked_div(pool.reserve_0))
                    .ok_or(Error::<T>::Overflow)?
            };

            T::AssetManager::mint_into(pool.lp_token_id, &who, lp_tokens)?;

            pool.reserve_0 = pool.reserve_0.checked_add(actual_0).ok_or(Error::<T>::Overflow)?;
            pool.reserve_1 = pool.reserve_1.checked_add(actual_1).ok_or(Error::<T>::Overflow)?;
            pool.total_liquidity = pool.total_liquidity.checked_add(lp_tokens).ok_or(Error::<T>::Overflow)?;
            Pools::<T>::insert(pool_id, pool);

            let mut position = LiquidityPositions::<T>::get((who.clone(), pool_id)).unwrap_or(LiquidityPosition {
                lp_balance: 0, pool_id,
            });
            position.lp_balance = position.lp_balance.checked_add(lp_tokens).ok_or(Error::<T>::Overflow)?;
            LiquidityPositions::<T>::insert((who.clone(), pool_id), position);

            let shares = UserPoolShares::<T>::get((who.clone(), pool_id));
            UserPoolShares::<T>::insert((who.clone(), pool_id), shares.checked_add(lp_tokens).ok_or(Error::<T>::Overflow)?);

            Self::deposit_event(Event::LiquidityAdded { who, pool_id, amount_0: actual_0, amount_1: actual_1, lp_tokens_minted: lp_tokens });
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(10_000)]
        pub fn remove_liquidity(
            origin: OriginFor<T>,
            pool_id: u32,
            lp_tokens: u128,
            amount_0_min: u128,
            amount_1_min: u128,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let pool = Pools::<T>::get(pool_id).ok_or(Error::<T>::PoolNotFound)?;
            ensure!(
                !T::Sanctions::is_sanctioned(pool.asset_0, &who)
                    && !T::Sanctions::is_sanctioned(pool.asset_1, &who),
                Error::<T>::Sanctioned
            );
            ensure!(pool.is_active, Error::<T>::PoolNotActive);
            ensure!(lp_tokens > 0, Error::<T>::InvalidAmount);

            let total_supply = T::AssetManager::total_supply(pool.lp_token_id);

            let amount_0 = lp_tokens
                .checked_mul(pool.reserve_0)
                .and_then(|r| r.checked_div(total_supply))
                .ok_or(Error::<T>::Overflow)?;
            let amount_1 = lp_tokens
                .checked_mul(pool.reserve_1)
                .and_then(|r| r.checked_div(total_supply))
                .ok_or(Error::<T>::Overflow)?;

            ensure!(amount_0 >= amount_0_min, Error::<T>::InsufficientOutputAmount);
            ensure!(amount_1 >= amount_1_min, Error::<T>::InsufficientOutputAmount);

            T::AssetManager::burn_from(pool.lp_token_id, &who, lp_tokens)?;
            T::AssetManager::transfer(pool.asset_0, &Self::account_id(), &who, amount_0)?;
            T::AssetManager::transfer(pool.asset_1, &Self::account_id(), &who, amount_1)?;

            let mut p = pool.clone();
            p.reserve_0 = p.reserve_0.checked_sub(amount_0).ok_or(Error::<T>::Underflow)?;
            p.reserve_1 = p.reserve_1.checked_sub(amount_1).ok_or(Error::<T>::Underflow)?;
            p.total_liquidity = p.total_liquidity.checked_sub(lp_tokens).ok_or(Error::<T>::Underflow)?;
            Pools::<T>::insert(pool_id, p);

            let shares = UserPoolShares::<T>::get((who.clone(), pool_id));
            UserPoolShares::<T>::insert((who.clone(), pool_id), shares.checked_sub(lp_tokens).ok_or(Error::<T>::Underflow)?);

            let mut position = LiquidityPositions::<T>::get((who.clone(), pool_id)).ok_or(Error::<T>::NoLiquidityPosition)?;
            position.lp_balance = position.lp_balance.checked_sub(lp_tokens).ok_or(Error::<T>::Underflow)?;
            LiquidityPositions::<T>::insert((who.clone(), pool_id), position);

            Self::deposit_event(Event::LiquidityRemoved { who, pool_id, amount_0, amount_1, lp_tokens_burned: lp_tokens });
            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(10_000)]
        pub fn swap_exact_input(
            origin: OriginFor<T>,
            pool_id: u32,
            asset_in: u32,
            amount_in: u128,
            min_amount_out: u128,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let pool = Pools::<T>::get(pool_id).ok_or(Error::<T>::PoolNotFound)?;
            ensure!(
                !T::BridgeGuard::is_bridged(pool.asset_0) && !T::BridgeGuard::is_bridged(pool.asset_1),
                Error::<T>::BridgedAssetNotAllowed
            );
            ensure!(
                !T::Sanctions::is_sanctioned(pool.asset_0, &who)
                    && !T::Sanctions::is_sanctioned(pool.asset_1, &who),
                Error::<T>::Sanctioned
            );
            ensure!(pool.is_active, Error::<T>::PoolNotActive);
            ensure!(amount_in > 0, Error::<T>::InvalidAmount);

            let (reserve_in, reserve_out) = if asset_in == pool.asset_0 {
                (pool.reserve_0, pool.reserve_1)
            } else if asset_in == pool.asset_1 {
                (pool.reserve_1, pool.reserve_0)
            } else {
                return Err(Error::<T>::AssetNotInPool.into());
            };

            ensure!(reserve_in > 0 && reserve_out > 0, Error::<T>::InsufficientLiquidity);

            let fee_rate = pool.swap_fee;
            let amount_in_after_fee = amount_in
                .checked_mul(Self::fee_to_multiplier(fee_rate))
                .ok_or(Error::<T>::Overflow)?
                .checked_div(1_000_000u128)
                .ok_or(Error::<T>::Underflow)?;

            let numerator = amount_in_after_fee
                .checked_mul(reserve_out)
                .ok_or(Error::<T>::Overflow)?;
            let denominator = reserve_in
                .checked_add(amount_in_after_fee)
                .ok_or(Error::<T>::Overflow)?;
            let amount_out = numerator
                .checked_div(denominator)
                .ok_or(Error::<T>::Underflow)?;

            ensure!(amount_out >= min_amount_out, Error::<T>::InsufficientOutputAmount);

            let asset_out = if asset_in == pool.asset_0 { pool.asset_1 } else { pool.asset_0 };

            // Protocol fee is charged on top of the pool input, so the LP math
            // and pool reserves are unchanged. The user pays amount_in + fee.
            Self::charge_protocol_fee(pool_id, asset_in, &who, amount_in)?;
            T::AssetManager::transfer(asset_in, &who, &Self::account_id(), amount_in)?;
            T::AssetManager::transfer(asset_out, &Self::account_id(), &who, amount_out)?;

            let mut p = pool.clone();
            if asset_in == pool.asset_0 {
                p.reserve_0 = p.reserve_0.checked_add(amount_in).ok_or(Error::<T>::Overflow)?;
                p.reserve_1 = p.reserve_1.checked_sub(amount_out).ok_or(Error::<T>::Underflow)?;
            } else {
                p.reserve_1 = p.reserve_1.checked_add(amount_in).ok_or(Error::<T>::Overflow)?;
                p.reserve_0 = p.reserve_0.checked_sub(amount_out).ok_or(Error::<T>::Underflow)?;
            }
            Pools::<T>::insert(pool_id, p);

            let fee_amount = amount_in.checked_sub(amount_in_after_fee).ok_or(Error::<T>::Underflow)?;
            Self::deposit_event(Event::Swapped { who, pool_id, asset_in, asset_out, amount_in, amount_out, fee: fee_amount });
            Ok(())
        }

        #[pallet::call_index(4)]
        #[pallet::weight(10_000)]
        pub fn swap_exact_output(
            origin: OriginFor<T>,
            pool_id: u32,
            asset_out: u32,
            amount_out: u128,
            max_amount_in: u128,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let pool = Pools::<T>::get(pool_id).ok_or(Error::<T>::PoolNotFound)?;
            ensure!(
                !T::BridgeGuard::is_bridged(pool.asset_0) && !T::BridgeGuard::is_bridged(pool.asset_1),
                Error::<T>::BridgedAssetNotAllowed
            );
            ensure!(
                !T::Sanctions::is_sanctioned(pool.asset_0, &who)
                    && !T::Sanctions::is_sanctioned(pool.asset_1, &who),
                Error::<T>::Sanctioned
            );
            ensure!(pool.is_active, Error::<T>::PoolNotActive);
            ensure!(amount_out > 0, Error::<T>::InvalidAmount);

            let (reserve_in, reserve_out) = if asset_out == pool.asset_0 {
                (pool.reserve_1, pool.reserve_0)
            } else if asset_out == pool.asset_1 {
                (pool.reserve_0, pool.reserve_1)
            } else {
                return Err(Error::<T>::AssetNotInPool.into());
            };

            ensure!(reserve_in > 0 && reserve_out > 0, Error::<T>::InsufficientLiquidity);

            let numerator = reserve_in
                .checked_mul(amount_out)
                .ok_or(Error::<T>::Overflow)?;
            let denominator = reserve_out
                .checked_sub(amount_out)
                .ok_or(Error::<T>::Underflow)?;
            let amount_in_before_fee = numerator
                .checked_div(denominator)
                .ok_or(Error::<T>::Underflow)?;

            let amount_in = amount_in_before_fee
                .checked_mul(1_000_000u128)
                .ok_or(Error::<T>::Overflow)?
                .checked_div(Self::fee_to_multiplier(pool.swap_fee))
                .ok_or(Error::<T>::Underflow)?;

            let protocol_fee = ProtocolFee::<T>::get().mul_floor(amount_in);
            let total_in = amount_in
                .checked_add(protocol_fee)
                .ok_or(Error::<T>::Overflow)?;
            ensure!(total_in <= max_amount_in, Error::<T>::InsufficientOutputAmount);

            let asset_in = if asset_out == pool.asset_0 { pool.asset_1 } else { pool.asset_0 };

            Self::charge_protocol_fee(pool_id, asset_in, &who, amount_in)?;
            T::AssetManager::transfer(asset_in, &who, &Self::account_id(), amount_in)?;
            T::AssetManager::transfer(asset_out, &Self::account_id(), &who, amount_out)?;

            let mut p = pool.clone();
            if asset_in == pool.asset_0 {
                p.reserve_0 = p.reserve_0.checked_add(amount_in).ok_or(Error::<T>::Overflow)?;
                p.reserve_1 = p.reserve_1.checked_sub(amount_out).ok_or(Error::<T>::Underflow)?;
            } else {
                p.reserve_1 = p.reserve_1.checked_add(amount_in).ok_or(Error::<T>::Overflow)?;
                p.reserve_0 = p.reserve_0.checked_sub(amount_out).ok_or(Error::<T>::Underflow)?;
            }
            Pools::<T>::insert(pool_id, p);

            let fee_amount = amount_in.checked_sub(amount_in_before_fee).ok_or(Error::<T>::Underflow)?;
            Self::deposit_event(Event::Swapped { who, pool_id, asset_in, asset_out, amount_in: amount_in, amount_out, fee: fee_amount });
            Ok(())
        }

        #[pallet::call_index(5)]
        #[pallet::weight(10_000)]
        pub fn deactivate_pool(origin: OriginFor<T>, pool_id: u32) -> DispatchResult {
            ensure_root(origin)?;
            let mut pool = Pools::<T>::get(pool_id).ok_or(Error::<T>::PoolNotFound)?;
            pool.is_active = false;
            Pools::<T>::insert(pool_id, pool);
            Self::deposit_event(Event::PoolDeactivated { pool_id });
            Ok(())
        }

        /// Set the protocol fee taken on top of the pool LP fee (root only).
        /// Capped at 5%; a non-zero fee requires an account (Taxes).
        #[pallet::call_index(6)]
        #[pallet::weight(10_000)]
        pub fn set_protocol_fee(
            origin: OriginFor<T>,
            fee_percent: Permill,
            fee_account: Option<T::AccountId>,
        ) -> DispatchResult {
            ensure_root(origin)?;
            ensure!(
                fee_percent <= Permill::from_percent(5),
                Error::<T>::InvalidFee
            );
            if !fee_percent.is_zero() {
                ensure!(fee_account.is_some(), Error::<T>::FeeAccountNotSet);
            }
            ProtocolFee::<T>::put(fee_percent);
            match fee_account.clone() {
                Some(account) => ProtocolFeeAccount::<T>::put(account),
                None => ProtocolFeeAccount::<T>::kill(),
            }
            Self::deposit_event(Event::ProtocolFeeChanged {
                fee_percent: fee_percent.deconstruct(),
                fee_account,
            });
            Ok(())
        }
    }

    impl<T: Config> Pallet<T> {
        pub fn account_id() -> T::AccountId {
            T::PalletId::get().into_account_truncating()
        }

        pub fn generate_lp_token_id(pool_id: u32) -> u32 {
            T::NativeAssetId::get() + 1000 + pool_id
        }

        fn sqrt(value: u128) -> u128 {
            if value == 0 { return 0; }
            let mut x = value;
            let mut y = (x + 1) / 2;
            while y < x {
                x = y;
                y = (y + value / y) / 2;
            }
            x
        }

        fn fee_to_multiplier(fee: Permill) -> u128 {
            1_000_000u128 - u128::from(fee.deconstruct())
        }

        /// Transfer the protocol fee on top of the pool input to the configured
        /// fee account (Taxes). Returns the fee charged. A zero fee is a no-op.
        fn charge_protocol_fee(
            pool_id: u32,
            asset_id: u32,
            who: &T::AccountId,
            amount: u128,
        ) -> Result<u128, DispatchError> {
            let fee = ProtocolFee::<T>::get().mul_floor(amount);
            if fee == 0 {
                return Ok(0);
            }
            let account = ProtocolFeeAccount::<T>::get().ok_or(Error::<T>::FeeAccountNotSet)?;
            T::AssetManager::transfer(asset_id, who, &account, fee)?;
            Self::deposit_event(Event::TaxCollected {
                who: who.clone(),
                pool_id,
                asset_id,
                amount: fee,
                account,
            });
            Ok(fee)
        }
    }
}

pub trait WeightInfo {
    fn create_pool() -> Weight;
    fn add_liquidity() -> Weight;
    fn remove_liquidity() -> Weight;
    fn swap_exact_input() -> Weight;
    fn swap_exact_output() -> Weight;
    fn deactivate_pool() -> Weight;
}

impl WeightInfo for () {
    fn create_pool() -> Weight { Weight::from_parts(10_000, 0) }
    fn add_liquidity() -> Weight { Weight::from_parts(10_000, 0) }
    fn remove_liquidity() -> Weight { Weight::from_parts(10_000, 0) }
    fn swap_exact_input() -> Weight { Weight::from_parts(10_000, 0) }
    fn swap_exact_output() -> Weight { Weight::from_parts(10_000, 0) }
    fn deactivate_pool() -> Weight { Weight::from_parts(10_000, 0) }
}
