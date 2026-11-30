#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(feature = "std")]
extern crate std;

// # Rewards Pallet for CoCo Substrate Chain
// 
// A pallet for distributing USDC yield to KYC-approved stakers.
// Implements the treasury manager model where designated accounts can distribute
// real-world asset yield (from T-bill interest converted to USDC) to compliant stakers.

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

#[cfg(feature = "runtime-benchmarks")]
mod benchmarking;

pub mod weights;

use codec::DecodeWithMemTracking;
use frame_support::{
    dispatch::DispatchResult,
    ensure,
    pallet_prelude::*,
    traits::tokens::{fungibles, DepositConsequence, WithdrawConsequence},
};
use frame_system::pallet_prelude::*;
use scale_info::TypeInfo;
use sp_runtime::traits::{AtLeast32BitUnsigned, Saturating, Zero, SaturatedConversion};
use sp_std::vec::Vec;

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_support::pallet_prelude::*;
    use frame_system::pallet_prelude::*;

    /// Treasury manager configuration
    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Default, Debug, TypeInfo, MaxEncodedLen)]
    pub struct TreasuryManagerInfo<AccountId, BlockNumber> {
        /// Manager account
        pub account: AccountId,
        /// Whether the manager is active
        pub is_active: bool,
        /// When the manager was appointed
        pub appointed_at: BlockNumber,
    }

    /// Reward distribution schedule
    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Default, Debug, TypeInfo, MaxEncodedLen)]
    pub struct DistributionSchedule<BlockNumber, Balance> {
        /// Distribution interval in blocks
        pub interval: BlockNumber,
        /// Last distribution block
        pub last_distribution: BlockNumber,
        /// Minimum amount per distribution
        pub min_distribution: Balance,
    }

    /// Pending rewards for an account
    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Default, Debug, TypeInfo, MaxEncodedLen)]
    pub struct PendingRewards<Balance> {
        /// Total pending amount
        pub amount: Balance,
        /// Last claim block
        pub last_claim: u32,
    }

    /// Staker information for CoCo-K
    #[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Default, Debug, TypeInfo, MaxEncodedLen)]
    pub struct StakerInfo<Balance, BlockNumber> {
        /// Total staked amount
        pub staked: Balance,
        /// Rewards earned so far
        pub total_rewards: Balance,
        /// When the stake was created
        pub staked_at: BlockNumber,
    }

    /// KYC Provider trait for pallet integration
    pub trait KycProvider<AccountId> {
        fn is_kyc_approved(address: &AccountId) -> bool;
    }

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;
        
        /// Currency type for reward payments
        type RewardCurrency: fungibles::Inspect<Self::AccountId, AssetId = Self::AssetId, Balance = Self::Balance>;
        
        /// Currency type for staking
        type StakingCurrency: fungibles::Inspect<Self::AccountId, AssetId = Self::AssetId, Balance = Self::Balance>;
        
        /// Asset identifier type
        type AssetId: Member + Parameter + Default + Copy + MaxEncodedLen + TypeInfo;
        
        /// Balance type
        type Balance: Member + Parameter + AtLeast32BitUnsigned + Default + Copy + MaxEncodedLen + TypeInfo;
        
        /// Authority that can set treasury managers
        type ManagerAuthority: EnsureOrigin<Self::RuntimeOrigin>;
        
        /// KYC pallet integration
        type KycProvider: KycProvider<Self::AccountId>;
        
        /// Maximum number of treasury managers
        type MaxManagers: Get<u32>;
        
        /// Maximum number of stakers
        type MaxStakers: Get<u32>;
        
        /// Default distribution interval
        type DefaultDistributionInterval: Get<BlockNumberFor<Self>>;
        
        /// Weight information for extrinsics
        type WeightInfo: WeightInfo;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    /// Treasury managers registry
    #[pallet::storage]
    pub type TreasuryManagers<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        TreasuryManagerInfo<T::AccountId, BlockNumberFor<T>>,
    >;

    /// Active treasury manager count
    #[pallet::storage]
    pub type ManagerCount<T: Config> = StorageValue<_, u32, ValueQuery>;

    /// Distribution schedule per reward token
    #[pallet::storage]
    pub type DistributionSchedules<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AssetId,
        DistributionSchedule<BlockNumberFor<T>, T::Balance>,
    >;

    /// Pending rewards by account and asset
    #[pallet::storage]
    pub type PendingRewardsMap<T: Config> = StorageDoubleMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        Blake2_128Concat,
        T::AssetId,
        PendingRewards<T::Balance>,
        ValueQuery,
    >;

    /// Stakers registry for CoCo-K
    #[pallet::storage]
    pub type Stakers<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        StakerInfo<T::Balance, BlockNumberFor<T>>,
    >;

    /// List of all stakers (for iteration)
    #[pallet::storage]
    pub type StakersList<T: Config> = StorageValue<
        _,
        BoundedVec<T::AccountId, T::MaxStakers>,
        ValueQuery,
    >;

    /// Total staked amount per asset
    #[pallet::storage]
    pub type TotalStaked<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AssetId,
        T::Balance,
        ValueQuery,
    >;

    #[pallet::genesis_config]
    #[derive(frame_support::DefaultNoBound)]
    pub struct GenesisConfig<T: Config> {
        pub initial_managers: Vec<T::AccountId>,
    }

    #[pallet::genesis_build]
    impl<T: Config> BuildGenesisConfig for GenesisConfig<T> {
        fn build(&self) {
            for manager in &self.initial_managers {
                TreasuryManagers::<T>::insert(
                    manager,
                    TreasuryManagerInfo {
                        account: manager.clone(),
                        is_active: true,
                        appointed_at: 0u32.into(),
                    },
                );
            }
            ManagerCount::<T>::set(self.initial_managers.len() as u32);
        }
    }

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        /// A new treasury manager was set
        TreasuryManagerSet { manager: T::AccountId },
        /// Treasury manager was removed
        TreasuryManagerRemoved { manager: T::AccountId },
        /// Rewards were distributed
        RewardsDistributed {
            asset_id: T::AssetId,
            total_amount: T::Balance,
            recipient_count: u32,
        },
        /// Individual reward claimed
        RewardClaimed {
            account: T::AccountId,
            asset_id: T::AssetId,
            amount: T::Balance,
        },
        /// User staked tokens
        UserStaked {
            account: T::AccountId,
            asset_id: T::AssetId,
            amount: T::Balance,
        },
        /// User unstaked tokens
        UserUnstaked {
            account: T::AccountId,
            asset_id: T::AssetId,
            amount: T::Balance,
        },
        /// Distribution schedule was updated
        ScheduleUpdated {
            asset_id: T::AssetId,
            interval: BlockNumberFor<T>,
        },
    }

    #[pallet::error]
    pub enum Error<T> {
        /// Not a treasury manager
        NotTreasuryManager,
        /// Treasury manager is not active
        ManagerNotActive,
        /// Not authorized
        NotAuthorized,
        /// Too many treasury managers
        TooManyManagers,
        /// No KYC-approved stakers
        NoApprovedStakers,
        /// Insufficient balance for distribution
        InsufficientBalance,
        /// Distribution interval not met
        IntervalNotMet,
        /// Amount below minimum distribution
        BelowMinimumDistribution,
        /// Not a staker
        NotStaker,
        /// Too many stakers
        TooManyStakers,
        /// Asset not configured for rewards
        AssetNotConfigured,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        /// Set a treasury manager
        #[pallet::call_index(0)]
        #[pallet::weight(T::WeightInfo::set_treasury_manager())]
        pub fn set_treasury_manager(
            origin: OriginFor<T>,
            manager: T::AccountId,
        ) -> DispatchResult {
            T::ManagerAuthority::ensure_origin(origin)?;
            
            let count = ManagerCount::<T>::get();
            ensure!(count < T::MaxManagers::get(), Error::<T>::TooManyManagers);
            
            let is_new = !TreasuryManagers::<T>::contains_key(&manager);
            
            TreasuryManagers::<T>::insert(
                &manager,
                TreasuryManagerInfo {
                    account: manager.clone(),
                    is_active: true,
                    appointed_at: frame_system::Pallet::<T>::block_number(),
                },
            );
            
            if is_new {
                ManagerCount::<T>::set(count.saturating_add(1));
            }
            
            Self::deposit_event(Event::TreasuryManagerSet { manager });
            
            Ok(())
        }

        /// Remove a treasury manager
        #[pallet::call_index(1)]
        #[pallet::weight(T::WeightInfo::remove_treasury_manager())]
        pub fn remove_treasury_manager(
            origin: OriginFor<T>,
            manager: T::AccountId,
        ) -> DispatchResult {
            T::ManagerAuthority::ensure_origin(origin)?;
            
            ensure!(TreasuryManagers::<T>::contains_key(&manager), Error::<T>::NotTreasuryManager);
            
            TreasuryManagers::<T>::remove(&manager);
            ManagerCount::<T>::mutate(|c| *c = c.saturating_sub(1));
            
            Self::deposit_event(Event::TreasuryManagerRemoved { manager });
            
            Ok(())
        }

        /// Deactivate a treasury manager temporarily
        #[pallet::call_index(2)]
        #[pallet::weight(T::WeightInfo::deactivate_manager())]
        pub fn deactivate_manager(
            origin: OriginFor<T>,
            manager: T::AccountId,
        ) -> DispatchResult {
            T::ManagerAuthority::ensure_origin(origin)?;
            
            let mut manager_info = TreasuryManagers::<T>::get(&manager)
                .ok_or(Error::<T>::NotTreasuryManager)?;
            
            manager_info.is_active = false;
            TreasuryManagers::<T>::insert(&manager, manager_info);
            
            Ok(())
        }

        /// Activate a treasury manager
        #[pallet::call_index(3)]
        #[pallet::weight(T::WeightInfo::activate_manager())]
        pub fn activate_manager(
            origin: OriginFor<T>,
            manager: T::AccountId,
        ) -> DispatchResult {
            T::ManagerAuthority::ensure_origin(origin)?;
            
            let mut manager_info = TreasuryManagers::<T>::get(&manager)
                .ok_or(Error::<T>::NotTreasuryManager)?;
            
            manager_info.is_active = true;
            TreasuryManagers::<T>::insert(&manager, manager_info);
            
            Ok(())
        }

        /// Distribute rewards to KYC-approved stakers
        #[pallet::call_index(4)]
        #[pallet::weight(T::WeightInfo::distribute_rewards())]
        pub fn distribute_rewards(
            origin: OriginFor<T>,
            asset_id: T::AssetId,
            amount: T::Balance,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            
            // Verify sender is treasury manager
            let manager_info = TreasuryManagers::<T>::get(&sender)
                .ok_or(Error::<T>::NotTreasuryManager)?;
            ensure!(manager_info.is_active, Error::<T>::ManagerNotActive);
            
            // Check distribution interval
            if let Some(schedule) = DistributionSchedules::<T>::get(&asset_id) {
                let current_block = frame_system::Pallet::<T>::block_number();
                ensure!(
                    current_block >= schedule.last_distribution.saturating_add(schedule.interval),
                    Error::<T>::IntervalNotMet
                );
            }
            
            // Get all KYC-approved stakers
            let approved_stakers: Vec<T::AccountId> = StakersList::<T>::get()
                .into_inner()
                .into_iter()
                .filter(|addr| T::KycProvider::is_kyc_approved(addr))
                .collect();
            
            ensure!(!approved_stakers.is_empty(), Error::<T>::NoApprovedStakers);
            
            // Calculate total staked by KYC-approved stakers
            let mut total_staked = T::Balance::zero();
            let mut staker_amounts: Vec<(T::AccountId, T::Balance)> = Vec::new();
            
            for staker in &approved_stakers {
                if let Some(staker_info) = Stakers::<T>::get(staker) {
                    total_staked = total_staked.saturating_add(staker_info.staked);
                    staker_amounts.push((staker.clone(), staker_info.staked));
                }
            }
            
            ensure!(!total_staked.is_zero(), Error::<T>::NoApprovedStakers);
            
            // Distribute proportionally
            let mut distributed_count = 0u32;
            for (staker, stake) in staker_amounts {
                let one = <T as pallet::Config>::Balance::from(1u16);
                let reward = amount.saturating_mul(stake) / total_staked.max(one);
                if reward.is_zero() {
                    continue;
                }
                
                // Add to pending rewards
                PendingRewardsMap::<T>::mutate(&staker, asset_id, |pending| {
                    pending.amount = pending.amount.saturating_add(reward);
                });
                
                distributed_count = distributed_count.saturating_add(1);
            }
            
            // Update distribution schedule
            DistributionSchedules::<T>::mutate(&asset_id, |schedule| {
                let current_block = frame_system::Pallet::<T>::block_number();
                if let Some(ref mut s) = schedule {
                    s.last_distribution = current_block;
                } else {
                    *schedule = Some(DistributionSchedule {
                        interval: T::DefaultDistributionInterval::get(),
                        last_distribution: current_block,
                        min_distribution: T::Balance::from(1000000u32),
                    });
                }
            });
            
            Self::deposit_event(Event::RewardsDistributed {
                asset_id,
                total_amount: amount,
                recipient_count: distributed_count,
            });
            
            Ok(())
        }

        /// Claim pending rewards
        #[pallet::call_index(5)]
        #[pallet::weight(T::WeightInfo::claim_rewards())]
        pub fn claim_rewards(
            origin: OriginFor<T>,
            asset_id: T::AssetId,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            
            let pending = PendingRewardsMap::<T>::get(&sender, asset_id);
            ensure!(!pending.amount.is_zero(), Error::<T>::NotStaker);
            
            // Note: In a real implementation, you would transfer the actual tokens here
            // For now, we just clear the pending amount
            PendingRewardsMap::<T>::mutate(&sender, asset_id, |p| {
                p.amount = T::Balance::zero();
                p.last_claim = frame_system::Pallet::<T>::block_number().saturated_into();
            });
            
            Self::deposit_event(Event::RewardClaimed {
                account: sender,
                asset_id,
                amount: pending.amount,
            });
            
            Ok(())
        }

        /// Stake tokens (CoCo-K)
        #[pallet::call_index(6)]
        #[pallet::weight(T::WeightInfo::stake())]
        pub fn stake(
            origin: OriginFor<T>,
            asset_id: T::AssetId,
            amount: T::Balance,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            
            // Verify KYC status
            ensure!(T::KycProvider::is_kyc_approved(&sender), Error::<T>::NotAuthorized);
            
            let is_new = !Stakers::<T>::contains_key(&sender);
            
            // Update staker info
            Stakers::<T>::mutate(&sender, |info| {
                let mut i = info.take().unwrap_or_default();
                i.staked = i.staked.saturating_add(amount);
                i.staked_at = frame_system::Pallet::<T>::block_number();
                *info = Some(i);
            });
            
            // Add to stakers list if new
            if is_new {
                StakersList::<T>::mutate(|list| {
                    list.try_push(sender.clone()).map_err(|_| Error::<T>::TooManyStakers)?;
                    Ok::<(), Error<T>>(())
                })?;
            }
            
            // Update total staked
            TotalStaked::<T>::mutate(asset_id, |total| {
                *total = total.saturating_add(amount);
            });
            
            Self::deposit_event(Event::UserStaked {
                account: sender,
                asset_id,
                amount,
            });
            
            Ok(())
        }

        /// Unstake tokens
        #[pallet::call_index(7)]
        #[pallet::weight(T::WeightInfo::unstake())]
        pub fn unstake(
            origin: OriginFor<T>,
            asset_id: T::AssetId,
            amount: T::Balance,
        ) -> DispatchResult {
            let sender = ensure_signed(origin)?;
            
            let mut staker_info = Stakers::<T>::get(&sender)
                .ok_or(Error::<T>::NotStaker)?;
            
            ensure!(staker_info.staked >= amount, Error::<T>::NotStaker);
            
            staker_info.staked = staker_info.staked.saturating_sub(amount);
            
            if staker_info.staked.is_zero() {
                Stakers::<T>::remove(&sender);
                StakersList::<T>::mutate(|list| {
                    list.retain(|addr| addr != &sender);
                });
            } else {
                Stakers::<T>::insert(&sender, staker_info);
            }
            
            TotalStaked::<T>::mutate(asset_id, |total| {
                *total = total.saturating_sub(amount);
            });
            
            Self::deposit_event(Event::UserUnstaked {
                account: sender,
                asset_id,
                amount,
            });
            
            Ok(())
        }

        /// Update distribution schedule
        #[pallet::call_index(8)]
        #[pallet::weight(T::WeightInfo::set_distribution_schedule())]
        pub fn set_distribution_schedule(
            origin: OriginFor<T>,
            asset_id: T::AssetId,
            interval: BlockNumberFor<T>,
            min_distribution: T::Balance,
        ) -> DispatchResult {
            T::ManagerAuthority::ensure_origin(origin)?;
            
            DistributionSchedules::<T>::insert(
                &asset_id,
                DistributionSchedule {
                    interval,
                    last_distribution: frame_system::Pallet::<T>::block_number(),
                    min_distribution,
                },
            );
            
            Self::deposit_event(Event::ScheduleUpdated { asset_id, interval });
            
            Ok(())
        }
    }
}

// WeightInfo trait for benchmarking
pub trait WeightInfo {
    fn set_treasury_manager() -> Weight;
    fn remove_treasury_manager() -> Weight;
    fn deactivate_manager() -> Weight;
    fn activate_manager() -> Weight;
    fn distribute_rewards() -> Weight;
    fn claim_rewards() -> Weight;
    fn stake() -> Weight;
    fn unstake() -> Weight;
    fn set_distribution_schedule() -> Weight;
}

// Implement default weights
impl WeightInfo for () {
    fn set_treasury_manager() -> Weight { Weight::from_parts(50_000_000, 0) }
    fn remove_treasury_manager() -> Weight { Weight::from_parts(40_000_000, 0) }
    fn deactivate_manager() -> Weight { Weight::from_parts(25_000_000, 0) }
    fn activate_manager() -> Weight { Weight::from_parts(25_000_000, 0) }
    fn distribute_rewards() -> Weight { Weight::from_parts(500_000_000, 0) }
    fn claim_rewards() -> Weight { Weight::from_parts(80_000_000, 0) }
    fn stake() -> Weight { Weight::from_parts(60_000_000, 0) }
    fn unstake() -> Weight { Weight::from_parts(50_000_000, 0) }
    fn set_distribution_schedule() -> Weight { Weight::from_parts(30_000_000, 0) }
}
