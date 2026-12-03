#![cfg_attr(not(feature = "std"), no_std)]

//! CoCo bridge — 1:1 wrapped assets only.
//!
//! Spec 111 changes:
//! * deposits mint a per-asset `pallet-assets` token, never native COCO;
//! * withdrawals burn the matching wrapped token;
//! * `relayer_threshold` is enforced with an on-chain propose/approve flow;
//! * every mint/burn/complete path checks the sanctions registry;
//! * `SourceChain::Tron` is supported for USDT-TRC20.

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
    traits::Get,
    CloneNoBound, DebugNoBound, EqNoBound, PartialEqNoBound,
};
use scale_info::TypeInfo;
use sp_runtime::{
    traits::{AtLeast32BitUnsigned, MaybeSerializeDeserialize, Member, Zero},
    Permill,
};
use sp_std::vec::Vec;

/// Mint/burn adapter implemented by the runtime against `pallet-assets`.
pub trait BridgedAssetManager<AccountId, Balance> {
    fn mint_into(asset_id: u32, who: &AccountId, amount: Balance) -> DispatchResult;
    fn burn_from(asset_id: u32, who: &AccountId, amount: Balance) -> DispatchResult;
    fn transfer(asset_id: u32, from: &AccountId, to: &AccountId, amount: Balance) -> DispatchResult;
    fn asset_exists(asset_id: u32) -> bool;
    /// Create a local asset controlled by the bridge pallet. Used for
    /// per-host wrapped assets so a host cannot mint its own backing.
    fn create_asset(asset_id: u32, min_balance: Balance) -> DispatchResult;
}

impl<AccountId, Balance> BridgedAssetManager<AccountId, Balance> for () {
    fn mint_into(_asset_id: u32, _who: &AccountId, _amount: Balance) -> DispatchResult {
        Ok(())
    }
    fn burn_from(_asset_id: u32, _who: &AccountId, _amount: Balance) -> DispatchResult {
        Ok(())
    }
    fn transfer(_asset_id: u32, _from: &AccountId, _to: &AccountId, _amount: Balance) -> DispatchResult {
        Ok(())
    }
    fn asset_exists(_asset_id: u32) -> bool {
        true
    }
    fn create_asset(_asset_id: u32, _min_balance: Balance) -> DispatchResult {
        Ok(())
    }
}

/// Sanctions adapter. The runtime maps this to `pallet-sanctions`.
pub trait SanctionsChecker<AccountId> {
    fn is_sanctioned(asset_id: u32, who: &AccountId) -> bool;
}

impl<AccountId> SanctionsChecker<AccountId> for () {
    fn is_sanctioned(_asset_id: u32, _who: &AccountId) -> bool {
        false
    }
}

/// Trait for auto-staking bridge deposits into rewards.
pub trait AutoStakeHook<AccountId, Balance> {
    fn on_deposit(recipient: &AccountId, amount: Balance);
}

impl<AccountId, Balance> AutoStakeHook<AccountId, Balance> for () {
    fn on_deposit(_recipient: &AccountId, _amount: Balance) {}
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_system::pallet_prelude::*;

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum SourceChain {
        Solana,
        Ethereum,
        Polygon,
        Bsc,
        Other(u8),
        Tron,
    }

    impl Default for SourceChain {
        fn default() -> Self {
            Self::Solana
        }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum TransferStatus {
        Pending,
        Completed,
        Failed,
    }

    impl Default for TransferStatus {
        fn default() -> Self {
            Self::Pending
        }
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, CloneNoBound, PartialEqNoBound, EqNoBound, DebugNoBound, TypeInfo, MaxEncodedLen)]
    #[scale_info(skip_type_params(T))]
    pub struct BridgeAssetInfo<T: Config> {
        pub source_chain: SourceChain,
        pub source_token_address: BoundedVec<u8, T::MaxStringLength>,
        pub local_asset_id: u32,
        pub name: BoundedVec<u8, T::MaxStringLength>,
        pub symbol: BoundedVec<u8, T::MaxStringLength>,
        pub decimals: u8,
        pub is_active: bool,
        pub total_bridged: u128,
    }

    /// A user-owned bridge host. The host's C-Chain contract owns the locked
    /// principal; this record only tracks the CoCo-side ownership and pause
    /// state for the host's wrapped assets.
    #[derive(Encode, Decode, DecodeWithMemTracking, CloneNoBound, PartialEqNoBound, EqNoBound, DebugNoBound, TypeInfo, MaxEncodedLen)]
    #[scale_info(skip_type_params(T))]
    pub struct BridgeHost<T: Config> {
        pub owner: T::AccountId,
        pub name: BoundedVec<u8, T::MaxStringLength>,
        pub paused: bool,
    }

    /// CoCo-side guardrails for a per-host wrapped asset. The Avalanche
    /// contract enforces the same minimum and cap; this prevents a custom
    /// client from burning an amount the relayer cannot release.
    #[derive(Encode, Decode, DecodeWithMemTracking, CloneNoBound, PartialEqNoBound, EqNoBound, DebugNoBound, TypeInfo, MaxEncodedLen)]
    #[scale_info(skip_type_params(T))]
    pub struct HostAssetConfig<T: Config> {
        pub host_id: u32,
        pub min_amount: T::Balance,
        pub per_tx_cap: T::Balance,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, CloneNoBound, PartialEqNoBound, EqNoBound, DebugNoBound, TypeInfo, MaxEncodedLen)]
    #[scale_info(skip_type_params(T))]
    pub struct DepositInfo<T: Config> {
        pub recipient: T::AccountId,
        pub asset_id: u32,
        pub amount: T::Balance,
        pub source_tx_hash: BoundedVec<u8, T::MaxStringLength>,
        pub source_chain: SourceChain,
        pub status: TransferStatus,
        pub deposited_at: BlockNumberFor<T>,
        pub approvals: BoundedVec<T::AccountId, T::MaxApprovals>,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, CloneNoBound, PartialEqNoBound, EqNoBound, DebugNoBound, TypeInfo, MaxEncodedLen)]
    #[scale_info(skip_type_params(T))]
    pub struct WithdrawalInfo<T: Config> {
        pub sender: T::AccountId,
        pub asset_id: u32,
        pub amount: T::Balance,
        pub destination_address: BoundedVec<u8, T::MaxStringLength>,
        pub destination_chain: SourceChain,
        pub status: TransferStatus,
        pub withdrawn_at: BlockNumberFor<T>,
        pub approvals: BoundedVec<T::AccountId, T::MaxApprovals>,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
    pub enum TaxKind {
        Deposit,
        Withdrawal,
    }

    #[derive(Encode, Decode, DecodeWithMemTracking, CloneNoBound, PartialEqNoBound, EqNoBound, DebugNoBound, TypeInfo, MaxEncodedLen)]
    #[scale_info(skip_type_params(T))]
    pub struct BridgeConfig<T: Config> {
        pub relayer_threshold: u32,
        pub fee_percent: Permill,
        /// Account that receives the bridge protocol fee (the CoCo Taxes
        /// wallet). Required when `fee_percent` is non-zero.
        pub fee_account: Option<T::AccountId>,
        pub paused: bool,
    }

    impl<T: Config> Default for BridgeConfig<T> {
        fn default() -> Self {
            Self {
                relayer_threshold: 1,
                fee_percent: Permill::from_parts(0),
                fee_account: None,
                paused: false,
            }
        }
    }

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;

        type Balance: Parameter
            + Member
            + AtLeast32BitUnsigned
            + Codec
            + Default
            + Copy
            + MaybeSerializeDeserialize
            + MaxEncodedLen
            + TypeInfo
            + Into<u128>
            + From<u128>;

        /// Per-asset mint/burn adapter (pallet-assets in the runtime).
        type BridgedAssets: BridgedAssetManager<Self::AccountId, Self::Balance>;

        /// Sanctions adapter.
        type Sanctions: SanctionsChecker<Self::AccountId>;

        #[pallet::constant]
        type MaxStringLength: Get<u32>;

        #[pallet::constant]
        type MaxRelayers: Get<u32>;

        #[pallet::constant]
        type MaxApprovals: Get<u32>;

        #[pallet::constant]
        type MaxPendingDeposits: Get<u32>;

        #[pallet::constant]
        type MaxPendingWithdrawals: Get<u32>;

        /// Optional auto-stake hook for bridge deposits.
        type AutoStake: AutoStakeHook<Self::AccountId, Self::Balance>;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    pub type BridgeAssets<T: Config> =
        StorageMap<_, Blake2_128Concat, u32, BridgeAssetInfo<T>, OptionQuery>;

    #[pallet::storage]
    pub type NextAssetId<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    pub type PendingDeposits<T: Config> =
        StorageMap<_, Blake2_128Concat, u64, DepositInfo<T>, OptionQuery>;

    #[pallet::storage]
    pub type PendingWithdrawals<T: Config> =
        StorageMap<_, Blake2_128Concat, u64, WithdrawalInfo<T>, OptionQuery>;

    #[pallet::storage]
    pub type DepositNonce<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    pub type WithdrawalNonce<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    pub type Relayers<T: Config> =
        StorageValue<_, BoundedVec<T::AccountId, T::MaxRelayers>, ValueQuery>;

    #[pallet::storage]
    pub type BridgeConfigStore<T: Config> = StorageValue<_, BridgeConfig<T>, ValueQuery>;

    #[pallet::storage]
    pub type BridgeHosts<T: Config> =
        StorageMap<_, Blake2_128Concat, u32, BridgeHost<T>, OptionQuery>;

    #[pallet::storage]
    pub type NextHostId<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    pub type HostAssets<T: Config> =
        StorageMap<_, Blake2_128Concat, u32, HostAssetConfig<T>, OptionQuery>;

    #[pallet::storage]
    pub type ProcessedSourceTxs<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        BoundedVec<u8, T::MaxStringLength>,
        bool,
        ValueQuery,
    >;

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        AssetRegistered { asset_id: u32, source_chain: SourceChain, symbol: Vec<u8> },
        AssetDeactivated { asset_id: u32 },
        DepositProposed { deposit_id: u64, asset_id: u32, amount: u128, recipient: T::AccountId },
        DepositApproved { deposit_id: u64, relayer: T::AccountId },
        DepositCompleted { deposit_id: u64, recipient: T::AccountId, asset_id: u32, amount: u128 },
        WithdrawalInitiated { withdrawal_id: u64, sender: T::AccountId, asset_id: u32, amount: u128, destination: Vec<u8>, dest_chain: SourceChain },
        WithdrawalApproved { withdrawal_id: u64, relayer: T::AccountId },
        WithdrawalCompleted { withdrawal_id: u64 },
        RelayerAdded { account: T::AccountId },
        RelayerRemoved { account: T::AccountId },
        RelayerThresholdChanged { threshold: u32 },
        BridgePaused { paused: bool },
        FeeConfigChanged { fee_percent: u32, fee_account: Option<T::AccountId> },
        TaxCollected { asset_id: u32, amount: u128, account: T::AccountId, kind: TaxKind },
        HostCreated { host_id: u32, owner: T::AccountId },
        HostPaused { host_id: u32, paused: bool },
        HostAssetRegistered { host_id: u32, asset_id: u32, source_chain: SourceChain, symbol: Vec<u8> },
        HostAssetConfigured { host_id: u32, asset_id: u32, min_amount: u128, per_tx_cap: u128, active: bool },
    }

    #[pallet::error]
    pub enum Error<T> {
        AssetNotFound,
        AssetAlreadyRegistered,
        AssetNotActive,
        LocalAssetMissing,
        DepositNotFound,
        WithdrawalNotFound,
        DepositAlreadyCompleted,
        WithdrawalAlreadyCompleted,
        NotRelayer,
        BridgePaused,
        InvalidAmount,
        InsufficientBalance,
        SourceTxAlreadyProcessed,
        StringTooLong,
        TooManyRelayers,
        TooManyApprovals,
        RelayerAlreadyExists,
        RelayerNotFound,
        WithdrawalNotPending,
        ThresholdNotMet,
        ThresholdTooHigh,
        AlreadyApproved,
        Sanctioned,
        Overflow,
        NonceOverflow,
        InvalidFee,
        FeeAccountNotSet,
        HostNotFound,
        NotHostOwner,
        HostPaused,
        BelowMinimum,
        NotHostAsset,
        CapExceeded,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        /// Register a new bridged asset (root only). The local `pallet-assets`
        /// asset with the same id must already exist.
        #[pallet::call_index(0)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn register_asset(
            origin: OriginFor<T>,
            source_chain: SourceChain,
            source_token_address: Vec<u8>,
            name: Vec<u8>,
            symbol: Vec<u8>,
            decimals: u8,
        ) -> DispatchResult {
            ensure_root(origin)?;
            let asset_id = NextAssetId::<T>::get();
            ensure!(
                !BridgeAssets::<T>::contains_key(asset_id),
                Error::<T>::AssetAlreadyRegistered
            );
            ensure!(
                T::BridgedAssets::asset_exists(asset_id),
                Error::<T>::LocalAssetMissing
            );
            let b_addr: BoundedVec<u8, T::MaxStringLength> = source_token_address
                .try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;
            let b_name: BoundedVec<u8, T::MaxStringLength> = name
                .try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;
            let b_sym: BoundedVec<u8, T::MaxStringLength> = symbol
                .clone()
                .try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;
            BridgeAssets::<T>::insert(
                asset_id,
                BridgeAssetInfo {
                    source_chain: source_chain.clone(),
                    source_token_address: b_addr,
                    local_asset_id: asset_id,
                    name: b_name,
                    symbol: b_sym,
                    decimals,
                    is_active: true,
                    total_bridged: 0,
                },
            );
            NextAssetId::<T>::set(asset_id.saturating_add(1));
            Self::deposit_event(Event::AssetRegistered {
                asset_id,
                source_chain,
                symbol,
            });
            Ok(())
        }

        /// Deactivate a bridged asset (stop new deposits).
        #[pallet::call_index(1)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn deactivate_asset(origin: OriginFor<T>, asset_id: u32) -> DispatchResult {
            ensure_root(origin)?;
            let mut info = BridgeAssets::<T>::get(&asset_id).ok_or(Error::<T>::AssetNotFound)?;
            info.is_active = false;
            BridgeAssets::<T>::insert(&asset_id, info);
            Self::deposit_event(Event::AssetDeactivated { asset_id });
            Ok(())
        }

        /// Direct deposit for a 1-of-N relayer bridge. For M-of-N use
        /// `propose_deposit` + `approve_deposit`.
        #[pallet::call_index(2)]
        #[pallet::weight(Weight::from_parts(80_000_000, 0))]
        pub fn deposit(
            origin: OriginFor<T>,
            asset_id: u32,
            amount: T::Balance,
            recipient: T::AccountId,
            source_tx_hash: Vec<u8>,
            source_chain: SourceChain,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            Self::ensure_relayer(&sender)?;
            ensure!(!BridgeConfigStore::<T>::get().paused, Error::<T>::BridgePaused);
            ensure!(
                BridgeConfigStore::<T>::get().relayer_threshold <= 1,
                Error::<T>::ThresholdNotMet
            );
            Self::do_deposit(asset_id, amount, recipient, source_tx_hash, source_chain, sender)
        }

        /// Initiate a withdrawal: burn the wrapped asset on CoCo.
        #[pallet::call_index(3)]
        #[pallet::weight(Weight::from_parts(80_000_000, 0))]
        pub fn withdraw(
            origin: OriginFor<T>,
            asset_id: u32,
            amount: T::Balance,
            destination_address: Vec<u8>,
            destination_chain: SourceChain,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            ensure!(!BridgeConfigStore::<T>::get().paused, Error::<T>::BridgePaused);
            let asset = BridgeAssets::<T>::get(&asset_id).ok_or(Error::<T>::AssetNotFound)?;
            ensure!(asset.is_active, Error::<T>::AssetNotActive);
            ensure!(!amount.is_zero(), Error::<T>::InvalidAmount);
            ensure!(
                !T::Sanctions::is_sanctioned(asset_id, &sender),
                Error::<T>::Sanctioned
            );
            let b_dest: BoundedVec<u8, T::MaxStringLength> = destination_address
                .clone()
                .try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;

            let net: u128 = if let Some(config) = HostAssets::<T>::get(asset_id) {
                let host = BridgeHosts::<T>::get(config.host_id)
                    .ok_or(Error::<T>::HostNotFound)?;
                ensure!(!host.paused, Error::<T>::HostPaused);
                ensure!(amount >= config.min_amount, Error::<T>::BelowMinimum);
                ensure!(
                    config.per_tx_cap.is_zero() || amount <= config.per_tx_cap,
                    Error::<T>::CapExceeded
                );
                let bal: u128 = amount.try_into().map_err(|_| Error::<T>::Overflow)?;
                T::BridgedAssets::burn_from(asset_id, &sender, amount)?;
                bal
            } else {
                Self::burn_with_fee(asset_id, &sender, amount)?
            };

            let mut asset_mut = BridgeAssets::<T>::get(&asset_id).ok_or(Error::<T>::AssetNotFound)?;
            asset_mut.total_bridged = asset_mut.total_bridged.saturating_sub(net);
            BridgeAssets::<T>::insert(&asset_id, asset_mut);
            let nonce = WithdrawalNonce::<T>::get();
            let next_nonce = nonce.checked_add(1).ok_or(Error::<T>::NonceOverflow)?;
            PendingWithdrawals::<T>::insert(
                nonce,
                WithdrawalInfo {
                    sender: sender.clone(),
                    asset_id,
                    amount: T::Balance::from(net),
                    destination_address: b_dest,
                    destination_chain: destination_chain.clone(),
                    status: TransferStatus::Pending,
                    withdrawn_at: frame_system::Pallet::<T>::block_number(),
                    approvals: BoundedVec::try_from(Vec::new())
                        .map_err(|_| Error::<T>::TooManyApprovals)?,
                },
            );
            WithdrawalNonce::<T>::set(next_nonce);
            Self::deposit_event(Event::WithdrawalInitiated {
                withdrawal_id: nonce,
                sender,
                asset_id,
                amount: net,
                destination: destination_address,
                dest_chain: destination_chain,
            });
            Ok(())
        }

        /// Complete a withdrawal for a 1-of-N relayer bridge. For M-of-N use
        /// `approve_withdrawal`.
        #[pallet::call_index(4)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn complete_withdrawal(origin: OriginFor<T>, withdrawal_id: u64) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            Self::ensure_relayer(&sender)?;
            ensure!(
                BridgeConfigStore::<T>::get().relayer_threshold <= 1,
                Error::<T>::ThresholdNotMet
            );
            Self::do_complete_withdrawal(withdrawal_id, sender)
        }

        /// Add a relayer (root only).
        #[pallet::call_index(5)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn add_relayer(origin: OriginFor<T>, account: T::AccountId) -> DispatchResult {
            ensure_root(origin)?;
            let mut relayers = Relayers::<T>::get();
            ensure!(!relayers.contains(&account), Error::<T>::RelayerAlreadyExists);
            relayers
                .try_push(account.clone())
                .map_err(|_| Error::<T>::TooManyRelayers)?;
            Relayers::<T>::put(relayers);
            Self::deposit_event(Event::RelayerAdded { account });
            Ok(())
        }

        /// Remove a relayer (root only). The threshold is lowered if needed.
        #[pallet::call_index(6)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn remove_relayer(origin: OriginFor<T>, account: T::AccountId) -> DispatchResult {
            ensure_root(origin)?;
            let mut relayers = Relayers::<T>::get();
            let len_before = relayers.len();
            relayers.retain(|r| *r != account);
            ensure!(relayers.len() < len_before, Error::<T>::RelayerNotFound);
            let len = relayers.len() as u32;
            Relayers::<T>::put(relayers);
            let mut config = BridgeConfigStore::<T>::get();
            if config.relayer_threshold > len {
                config.relayer_threshold = len.max(1);
                BridgeConfigStore::<T>::put(config.clone());
                Self::deposit_event(Event::RelayerThresholdChanged {
                    threshold: config.relayer_threshold,
                });
            }
            Self::deposit_event(Event::RelayerRemoved { account });
            Ok(())
        }

        /// Pause/unpause the bridge (root only).
        #[pallet::call_index(7)]
        #[pallet::weight(Weight::from_parts(10_000_000, 0))]
        pub fn set_paused(origin: OriginFor<T>, paused: bool) -> DispatchResult {
            ensure_root(origin)?;
            let mut config = BridgeConfigStore::<T>::get();
            config.paused = paused;
            BridgeConfigStore::<T>::put(config);
            Self::deposit_event(Event::BridgePaused { paused });
            Ok(())
        }

        /// Propose a deposit. The proposer counts as the first approval.
        #[pallet::call_index(8)]
        #[pallet::weight(Weight::from_parts(80_000_000, 0))]
        pub fn propose_deposit(
            origin: OriginFor<T>,
            asset_id: u32,
            amount: T::Balance,
            recipient: T::AccountId,
            source_tx_hash: Vec<u8>,
            source_chain: SourceChain,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            Self::ensure_relayer(&sender)?;
            ensure!(!BridgeConfigStore::<T>::get().paused, Error::<T>::BridgePaused);
            let asset = BridgeAssets::<T>::get(&asset_id).ok_or(Error::<T>::AssetNotFound)?;
            ensure!(asset.is_active, Error::<T>::AssetNotActive);
            ensure!(!amount.is_zero(), Error::<T>::InvalidAmount);
            ensure!(
                !T::Sanctions::is_sanctioned(asset_id, &recipient),
                Error::<T>::Sanctioned
            );
            let b_hash: BoundedVec<u8, T::MaxStringLength> = source_tx_hash
                .try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;
            ensure!(
                !ProcessedSourceTxs::<T>::contains_key(&b_hash),
                Error::<T>::SourceTxAlreadyProcessed
            );
            ProcessedSourceTxs::<T>::insert(&b_hash, true);
            let bal: u128 = amount.try_into().map_err(|_| Error::<T>::Overflow)?;
            let nonce = DepositNonce::<T>::get();
            let next_nonce = nonce.checked_add(1).ok_or(Error::<T>::NonceOverflow)?;
            let approvals = BoundedVec::try_from(sp_std::vec![sender.clone()])
                .map_err(|_| Error::<T>::TooManyApprovals)?;
            PendingDeposits::<T>::insert(
                nonce,
                DepositInfo {
                    recipient: recipient.clone(),
                    asset_id,
                    amount,
                    source_tx_hash: b_hash,
                    source_chain,
                    status: TransferStatus::Pending,
                    deposited_at: frame_system::Pallet::<T>::block_number(),
                    approvals,
                },
            );
            DepositNonce::<T>::set(next_nonce);
            Self::deposit_event(Event::DepositProposed {
                deposit_id: nonce,
                asset_id,
                amount: bal,
                recipient,
            });
            if BridgeConfigStore::<T>::get().relayer_threshold <= 1 {
                Self::finalize_deposit(nonce)?;
            }
            Ok(())
        }

        /// Approve a proposed deposit. Mints when the threshold is reached.
        #[pallet::call_index(9)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn approve_deposit(origin: OriginFor<T>, deposit_id: u64) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            Self::ensure_relayer(&sender)?;
            let mut deposit =
                PendingDeposits::<T>::get(deposit_id).ok_or(Error::<T>::DepositNotFound)?;
            ensure!(
                deposit.status == TransferStatus::Pending,
                Error::<T>::DepositAlreadyCompleted
            );
            ensure!(!deposit.approvals.contains(&sender), Error::<T>::AlreadyApproved);
            deposit
                .approvals
                .try_push(sender.clone())
                .map_err(|_| Error::<T>::TooManyApprovals)?;
            PendingDeposits::<T>::insert(deposit_id, deposit);
            Self::deposit_event(Event::DepositApproved {
                deposit_id,
                relayer: sender,
            });
            let threshold = BridgeConfigStore::<T>::get().relayer_threshold;
            if PendingDeposits::<T>::get(deposit_id)
                .map(|d| d.approvals.len() as u32 >= threshold)
                .unwrap_or(false)
            {
                Self::finalize_deposit(deposit_id)?;
            }
            Ok(())
        }

        /// Approve a withdrawal completion. Marks complete when the threshold
        /// is reached.
        #[pallet::call_index(10)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn approve_withdrawal(origin: OriginFor<T>, withdrawal_id: u64) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            Self::ensure_relayer(&sender)?;
            Self::do_complete_withdrawal(withdrawal_id, sender)
        }

        /// Set the relayer threshold (root only).
        #[pallet::call_index(11)]
        #[pallet::weight(Weight::from_parts(10_000_000, 0))]
        pub fn set_relayer_threshold(origin: OriginFor<T>, threshold: u32) -> DispatchResult {
            ensure_root(origin)?;
            let relayers = Relayers::<T>::get();
            ensure!(threshold > 0, Error::<T>::ThresholdTooHigh);
            ensure!(
                threshold <= relayers.len() as u32,
                Error::<T>::ThresholdTooHigh
            );
            let mut config = BridgeConfigStore::<T>::get();
            config.relayer_threshold = threshold;
            BridgeConfigStore::<T>::put(config);
            Self::deposit_event(Event::RelayerThresholdChanged { threshold });
            Ok(())
        }

        /// Set the bridge protocol fee and its recipient (root only).
        ///
        /// `fee_percent` is capped at 5% to make a misconfiguration obvious.
        /// A non-zero fee requires a fee account; the CoCo Taxes wallet is the
        /// intended recipient.
        #[pallet::call_index(12)]
        #[pallet::weight(Weight::from_parts(10_000_000, 0))]
        pub fn set_fee_config(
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
            let mut config = BridgeConfigStore::<T>::get();
            config.fee_percent = fee_percent;
            config.fee_account = fee_account.clone();
            BridgeConfigStore::<T>::put(config);
            Self::deposit_event(Event::FeeConfigChanged {
                fee_percent: fee_percent.deconstruct(),
                fee_account,
            });
            Ok(())
        }

        /// Create a user-owned host bridge. The caller becomes the CoCo-side
        /// owner. The host starts paused until its assets and Avalanche
        /// contract are configured.
        #[pallet::call_index(13)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn create_host(origin: OriginFor<T>, name: Vec<u8>) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let b_name: BoundedVec<u8, T::MaxStringLength> =
                name.try_into().map_err(|_| Error::<T>::StringTooLong)?;
            let host_id = NextHostId::<T>::get();
            let next = host_id.checked_add(1).ok_or(Error::<T>::Overflow)?;

            BridgeHosts::<T>::insert(
                host_id,
                BridgeHost {
                    owner: who.clone(),
                    name: b_name,
                    paused: true,
                },
            );
            NextHostId::<T>::set(next);
            Self::deposit_event(Event::HostCreated { host_id, owner: who });
            Self::deposit_event(Event::HostPaused { host_id, paused: true });
            Ok(())
        }

        /// Register a per-host wrapped asset. The local `pallet-assets` asset
        /// is created with the bridge pallet as admin, so the host cannot mint
        /// its own backing. The asset starts inactive.
        #[pallet::call_index(14)]
        #[pallet::weight(Weight::from_parts(100_000_000, 0))]
        pub fn register_host_asset(
            origin: OriginFor<T>,
            host_id: u32,
            source_chain: SourceChain,
            source_token_address: Vec<u8>,
            name: Vec<u8>,
            symbol: Vec<u8>,
            decimals: u8,
            min_amount: T::Balance,
            per_tx_cap: T::Balance,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            Self::ensure_host_owner(host_id, &who)?;
            ensure!(
                per_tx_cap.is_zero() || min_amount <= per_tx_cap,
                Error::<T>::InvalidAmount
            );

            let asset_id = NextAssetId::<T>::get();
            ensure!(
                !BridgeAssets::<T>::contains_key(asset_id),
                Error::<T>::AssetAlreadyRegistered
            );

            let b_addr: BoundedVec<u8, T::MaxStringLength> = source_token_address
                .try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;
            let b_name: BoundedVec<u8, T::MaxStringLength> =
                name.try_into().map_err(|_| Error::<T>::StringTooLong)?;
            let b_sym: BoundedVec<u8, T::MaxStringLength> =
                symbol.clone().try_into().map_err(|_| Error::<T>::StringTooLong)?;

            T::BridgedAssets::create_asset(asset_id, T::Balance::from(1u128))?;

            BridgeAssets::<T>::insert(
                asset_id,
                BridgeAssetInfo {
                    source_chain: source_chain.clone(),
                    source_token_address: b_addr,
                    local_asset_id: asset_id,
                    name: b_name,
                    symbol: b_sym,
                    decimals,
                    is_active: false,
                    total_bridged: 0,
                },
            );
            HostAssets::<T>::insert(
                asset_id,
                HostAssetConfig {
                    host_id,
                    min_amount,
                    per_tx_cap,
                },
            );

            let next = asset_id.checked_add(1).ok_or(Error::<T>::Overflow)?;
            NextAssetId::<T>::set(next);
            Self::deposit_event(Event::HostAssetRegistered {
                host_id,
                asset_id,
                source_chain,
                symbol,
            });
            Ok(())
        }

        /// Configure a host asset's minimum amount, per-transaction cap, and
        /// active state. The Avalanche contract enforces the same values.
        #[pallet::call_index(15)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn configure_host_asset(
            origin: OriginFor<T>,
            host_id: u32,
            asset_id: u32,
            min_amount: T::Balance,
            per_tx_cap: T::Balance,
            active: bool,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            Self::ensure_host_owner(host_id, &who)?;
            ensure!(
                per_tx_cap.is_zero() || min_amount <= per_tx_cap,
                Error::<T>::InvalidAmount
            );

            let mut config = HostAssets::<T>::get(asset_id).ok_or(Error::<T>::AssetNotFound)?;
            ensure!(config.host_id == host_id, Error::<T>::NotHostAsset);
            config.min_amount = min_amount;
            config.per_tx_cap = per_tx_cap;
            HostAssets::<T>::insert(asset_id, config);

            let mut asset = BridgeAssets::<T>::get(asset_id).ok_or(Error::<T>::AssetNotFound)?;
            asset.is_active = active;
            BridgeAssets::<T>::insert(asset_id, asset);

            let min_u128: u128 = min_amount.try_into().map_err(|_| Error::<T>::Overflow)?;
            let cap_u128: u128 = per_tx_cap.try_into().map_err(|_| Error::<T>::Overflow)?;
            Self::deposit_event(Event::HostAssetConfigured {
                host_id,
                asset_id,
                min_amount: min_u128,
                per_tx_cap: cap_u128,
                active,
            });
            Ok(())
        }

        /// Pause or unpause a host. The host owner controls this during normal
        /// operation; `force_pause_host` is the root emergency path.
        #[pallet::call_index(16)]
        #[pallet::weight(Weight::from_parts(10_000_000, 0))]
        pub fn set_host_paused(
            origin: OriginFor<T>,
            host_id: u32,
            paused: bool,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            Self::ensure_host_owner(host_id, &who)?;
            let mut host = BridgeHosts::<T>::get(host_id).ok_or(Error::<T>::HostNotFound)?;
            host.paused = paused;
            BridgeHosts::<T>::insert(host_id, host);
            Self::deposit_event(Event::HostPaused { host_id, paused });
            Ok(())
        }

        /// Root emergency pause for a host.
        #[pallet::call_index(17)]
        #[pallet::weight(Weight::from_parts(10_000_000, 0))]
        pub fn force_pause_host(
            origin: OriginFor<T>,
            host_id: u32,
            paused: bool,
        ) -> DispatchResult {
            ensure_root(origin)?;
            let mut host = BridgeHosts::<T>::get(host_id).ok_or(Error::<T>::HostNotFound)?;
            host.paused = paused;
            BridgeHosts::<T>::insert(host_id, host);
            Self::deposit_event(Event::HostPaused { host_id, paused });
            Ok(())
        }
    }

    impl<T: Config> Pallet<T> {
        fn ensure_relayer(who: &T::AccountId) -> DispatchResult {
            ensure!(Relayers::<T>::get().contains(who), Error::<T>::NotRelayer);
            Ok(())
        }

        fn ensure_host_owner(host_id: u32, who: &T::AccountId) -> DispatchResult {
            let host = BridgeHosts::<T>::get(host_id).ok_or(Error::<T>::HostNotFound)?;
            ensure!(host.owner == *who, Error::<T>::NotHostOwner);
            Ok(())
        }

        /// Split `amount` into (net, fee, fee_account) using the current bridge
        /// fee config. A non-zero fee with no fee account is an error rather
        /// than silently keeping the fee in the bridge.
        fn split_fee(
            amount: T::Balance,
        ) -> Result<(u128, u128, Option<T::AccountId>), DispatchError> {
            let bal: u128 = amount.try_into().map_err(|_| Error::<T>::Overflow)?;
            let config = BridgeConfigStore::<T>::get();
            let fee = config.fee_percent.mul_floor(bal);
            if fee > 0 && config.fee_account.is_none() {
                return Err(Error::<T>::FeeAccountNotSet.into());
            }
            Ok((bal.saturating_sub(fee), fee, config.fee_account))
        }

        fn mint_with_fee(
            asset_id: u32,
            recipient: &T::AccountId,
            amount: T::Balance,
        ) -> Result<u128, DispatchError> {
            let (net, fee, fee_account) = Self::split_fee(amount)?;
            if fee > 0 {
                let account = fee_account.ok_or(Error::<T>::FeeAccountNotSet)?;
                T::BridgedAssets::mint_into(asset_id, recipient, T::Balance::from(net))?;
                T::BridgedAssets::mint_into(asset_id, &account, T::Balance::from(fee))?;
                Self::deposit_event(Event::TaxCollected {
                    asset_id,
                    amount: fee,
                    account,
                    kind: TaxKind::Deposit,
                });
            } else {
                T::BridgedAssets::mint_into(asset_id, recipient, amount)?;
            }
            Ok(net)
        }

        fn burn_with_fee(
            asset_id: u32,
            sender: &T::AccountId,
            amount: T::Balance,
        ) -> Result<u128, DispatchError> {
            let (net, fee, fee_account) = Self::split_fee(amount)?;
            if fee > 0 {
                let account = fee_account.ok_or(Error::<T>::FeeAccountNotSet)?;
                T::BridgedAssets::transfer(
                    asset_id,
                    sender,
                    &account,
                    T::Balance::from(fee),
                )?;
                T::BridgedAssets::burn_from(asset_id, sender, T::Balance::from(net))?;
                Self::deposit_event(Event::TaxCollected {
                    asset_id,
                    amount: fee,
                    account,
                    kind: TaxKind::Withdrawal,
                });
            } else {
                T::BridgedAssets::burn_from(asset_id, sender, amount)?;
            }
            Ok(net)
        }

        fn do_deposit(
            asset_id: u32,
            amount: T::Balance,
            recipient: T::AccountId,
            source_tx_hash: Vec<u8>,
            source_chain: SourceChain,
            sender: T::AccountId,
        ) -> DispatchResult {
            let asset = BridgeAssets::<T>::get(&asset_id).ok_or(Error::<T>::AssetNotFound)?;
            ensure!(asset.is_active, Error::<T>::AssetNotActive);
            ensure!(!amount.is_zero(), Error::<T>::InvalidAmount);
            ensure!(
                !T::Sanctions::is_sanctioned(asset_id, &recipient),
                Error::<T>::Sanctioned
            );
            let b_hash: BoundedVec<u8, T::MaxStringLength> = source_tx_hash
                .try_into()
                .map_err(|_| Error::<T>::StringTooLong)?;
            ensure!(
                !ProcessedSourceTxs::<T>::contains_key(&b_hash),
                Error::<T>::SourceTxAlreadyProcessed
            );
            ProcessedSourceTxs::<T>::insert(&b_hash, true);
            let bal: u128 = amount.try_into().map_err(|_| Error::<T>::Overflow)?;
            let net: u128 = if let Some(config) = HostAssets::<T>::get(asset_id) {
                let host = BridgeHosts::<T>::get(config.host_id)
                    .ok_or(Error::<T>::HostNotFound)?;
                ensure!(!host.paused, Error::<T>::HostPaused);
                T::BridgedAssets::mint_into(asset_id, &recipient, amount)?;
                bal
            } else {
                Self::mint_with_fee(asset_id, &recipient, amount)?
            };
            T::AutoStake::on_deposit(&recipient, T::Balance::from(net));
            let nonce = DepositNonce::<T>::get();
            let next_nonce = nonce.checked_add(1).ok_or(Error::<T>::NonceOverflow)?;
            let approvals = BoundedVec::try_from(sp_std::vec![sender])
                .map_err(|_| Error::<T>::TooManyApprovals)?;
            PendingDeposits::<T>::insert(
                nonce,
                DepositInfo {
                    recipient: recipient.clone(),
                    asset_id,
                    amount,
                    source_tx_hash: b_hash,
                    source_chain,
                    status: TransferStatus::Completed,
                    deposited_at: frame_system::Pallet::<T>::block_number(),
                    approvals,
                },
            );
            DepositNonce::<T>::set(next_nonce);
            let mut asset_mut = BridgeAssets::<T>::get(&asset_id).ok_or(Error::<T>::AssetNotFound)?;
            asset_mut.total_bridged = asset_mut.total_bridged.saturating_add(bal);
            BridgeAssets::<T>::insert(&asset_id, asset_mut);
            Self::deposit_event(Event::DepositCompleted {
                deposit_id: nonce,
                recipient,
                asset_id,
                amount: bal,
            });
            Ok(())
        }

        fn finalize_deposit(deposit_id: u64) -> DispatchResult {
            let mut deposit =
                PendingDeposits::<T>::get(deposit_id).ok_or(Error::<T>::DepositNotFound)?;
            ensure!(
                deposit.status == TransferStatus::Pending,
                Error::<T>::DepositAlreadyCompleted
            );
            let threshold = BridgeConfigStore::<T>::get().relayer_threshold;
            ensure!(
                deposit.approvals.len() as u32 >= threshold,
                Error::<T>::ThresholdNotMet
            );
            ensure!(
                !T::Sanctions::is_sanctioned(deposit.asset_id, &deposit.recipient),
                Error::<T>::Sanctioned
            );
            let net = Self::mint_with_fee(deposit.asset_id, &deposit.recipient, deposit.amount)?;
            T::AutoStake::on_deposit(&deposit.recipient, T::Balance::from(net));
            deposit.status = TransferStatus::Completed;
            let bal: u128 = deposit.amount.try_into().map_err(|_| Error::<T>::Overflow)?;
            PendingDeposits::<T>::insert(deposit_id, deposit.clone());
            let mut asset = BridgeAssets::<T>::get(deposit.asset_id)
                .ok_or(Error::<T>::AssetNotFound)?;
            asset.total_bridged = asset.total_bridged.saturating_add(bal);
            BridgeAssets::<T>::insert(deposit.asset_id, asset);
            Self::deposit_event(Event::DepositCompleted {
                deposit_id,
                recipient: deposit.recipient,
                asset_id: deposit.asset_id,
                amount: bal,
            });
            Ok(())
        }

        fn do_complete_withdrawal(withdrawal_id: u64, sender: T::AccountId) -> DispatchResult {
            let mut withdrawal =
                PendingWithdrawals::<T>::get(withdrawal_id).ok_or(Error::<T>::WithdrawalNotFound)?;
            ensure!(
                withdrawal.status == TransferStatus::Pending,
                Error::<T>::WithdrawalNotPending
            );
            ensure!(
                !T::Sanctions::is_sanctioned(withdrawal.asset_id, &withdrawal.sender),
                Error::<T>::Sanctioned
            );
            ensure!(
                !withdrawal.approvals.contains(&sender),
                Error::<T>::AlreadyApproved
            );
            withdrawal
                .approvals
                .try_push(sender.clone())
                .map_err(|_| Error::<T>::TooManyApprovals)?;
            let threshold = BridgeConfigStore::<T>::get().relayer_threshold;
            if withdrawal.approvals.len() as u32 >= threshold {
                withdrawal.status = TransferStatus::Completed;
                Self::deposit_event(Event::WithdrawalCompleted { withdrawal_id });
            } else {
                Self::deposit_event(Event::WithdrawalApproved {
                    withdrawal_id,
                    relayer: sender,
                });
            }
            PendingWithdrawals::<T>::insert(withdrawal_id, withdrawal);
            Ok(())
        }

        pub fn get_asset_info(asset_id: &u32) -> Option<BridgeAssetInfo<T>> {
            BridgeAssets::<T>::get(asset_id)
        }

        pub fn get_deposit(deposit_id: &u64) -> Option<DepositInfo<T>> {
            PendingDeposits::<T>::get(deposit_id)
        }

        pub fn get_withdrawal(withdrawal_id: &u64) -> Option<WithdrawalInfo<T>> {
            PendingWithdrawals::<T>::get(withdrawal_id)
        }

        pub fn get_all_relayers() -> Vec<T::AccountId> {
            Relayers::<T>::get().to_vec()
        }

        pub fn is_relayer(account: &T::AccountId) -> bool {
            Relayers::<T>::get().contains(account)
        }

        pub fn is_paused() -> bool {
            BridgeConfigStore::<T>::get().paused
        }

        pub fn relayer_threshold() -> u32 {
            BridgeConfigStore::<T>::get().relayer_threshold
        }
    }
}
