#![cfg_attr(not(feature = "std"), no_std)]

//! Governed Aura/GRANDPA authority rotation.
//!
//! The chain has no session pallet, so there is no extrinsic that can change
//! the consensus authority set. This pallet exposes one:
//!
//! * bootstrap a 3-approver policy (root only, once)
//! * propose, approve, and execute a rotation after a timelock
//! * policy changes go through the same proposal path after bootstrap
//! * root can force a rotation in an emergency while `EmergencyMode::RootOnly`
//!
//! Execution order is GRANDPA first (schedule_change), then Aura
//! (change_authorities), so a pending GRANDPA change aborts before Aura moves.

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use frame_support::{
    traits::{Get, StorageVersion},
    BoundedVec, CloneNoBound, DebugNoBound, EqNoBound, PartialEqNoBound,
};
use frame_system::pallet_prelude::BlockNumberFor;
use scale_info::TypeInfo;
use sp_consensus_grandpa::AuthorityId as GrandpaId;
use sp_runtime::traits::Saturating;
use sp_std::vec::Vec;

const STORAGE_VERSION: StorageVersion = StorageVersion::new(1);

/// How the root break-glass path behaves.
#[derive(
    Encode,
    Decode,
    DecodeWithMemTracking,
    CloneNoBound,
    PartialEqNoBound,
    EqNoBound,
    DebugNoBound,
    TypeInfo,
    MaxEncodedLen,
)]
#[scale_info(skip_type_params(T))]
pub enum EmergencyMode {
    /// Root may immediately force a rotation.
    RootOnly,
    /// Root force is disabled; use the normal 2-of-3 + timelock path.
    Disabled,
}

impl Default for EmergencyMode {
    fn default() -> Self {
        Self::RootOnly
    }
}

/// A governance action. Approvals bind to this exact value plus the manifest.
#[derive(
    Encode,
    Decode,
    DecodeWithMemTracking,
    CloneNoBound,
    PartialEqNoBound,
    EqNoBound,
    DebugNoBound,
    TypeInfo,
    MaxEncodedLen,
)]
#[scale_info(skip_type_params(T))]
pub enum Action<T: Config> {
    Rotate {
        aura: BoundedVec<
            <T as pallet_aura::Config>::AuthorityId,
            <T as pallet_aura::Config>::MaxAuthorities,
        >,
        grandpa: BoundedVec<
            (GrandpaId, u64),
            <T as pallet_grandpa::Config>::MaxAuthorities,
        >,
    },
    SetPolicy {
        approvers: BoundedVec<T::AccountId, T::MaxApprovers>,
        threshold: u32,
        delay: BlockNumberFor<T>,
        emergency: EmergencyMode,
    },
}

/// A pending governance proposal.
#[derive(
    Encode,
    Decode,
    DecodeWithMemTracking,
    CloneNoBound,
    PartialEqNoBound,
    EqNoBound,
    DebugNoBound,
    TypeInfo,
    MaxEncodedLen,
)]
#[scale_info(skip_type_params(T))]
pub struct Proposal<T: Config> {
    pub action: Action<T>,
    pub manifest_hash: [u8; 32],
    pub proposed_by: T::AccountId,
    pub proposed_at: BlockNumberFor<T>,
    pub execute_after: BlockNumberFor<T>,
    pub required_threshold: u32,
    pub policy_version: u32,
    pub approvals: BoundedVec<T::AccountId, T::MaxApprovers>,
    pub closed: bool,
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_support::{
        dispatch::DispatchResult,
        ensure,
        pallet_prelude::*,
        weights::Weight,
    };
    use frame_system::pallet_prelude::*;
    use sp_runtime::DispatchError;

    #[pallet::config]
    pub trait Config:
        frame_system::Config<RuntimeEvent: From<Event<Self>>>
        + pallet_aura::Config
        + pallet_grandpa::Config
    {
        /// Maximum number of approver accounts.
        #[pallet::constant]
        type MaxApprovers: Get<u32>;

        /// Maximum number of live proposals.
        #[pallet::constant]
        type MaxProposals: Get<u32>;

        /// Minimum timelock.
        #[pallet::constant]
        type MinDelay: Get<BlockNumberFor<Self>>;

        /// Maximum timelock.
        #[pallet::constant]
        type MaxDelay: Get<BlockNumberFor<Self>>;

        /// Age after which a closed proposal can be purged.
        #[pallet::constant]
        type MaxProposalAge: Get<BlockNumberFor<Self>>;

        /// Blocks between scheduling and enacting a GRANDPA change.
        #[pallet::constant]
        type GrandpaChangeDelay: Get<BlockNumberFor<Self>>;
    }

    #[pallet::pallet]
    #[pallet::storage_version(STORAGE_VERSION)]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    pub type Proposals<T: Config> =
        StorageMap<_, Blake2_128Concat, u64, Proposal<T>>;

    #[pallet::storage]
    pub type NextProposalId<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    pub type ProposalCount<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    pub type Approvers<T: Config> =
        StorageValue<_, BoundedVec<T::AccountId, T::MaxApprovers>, ValueQuery>;

    #[pallet::storage]
    pub type Threshold<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    pub type Delay<T: Config> = StorageValue<_, BlockNumberFor<T>, ValueQuery>;

    #[pallet::storage]
    pub type Emergency<T: Config> = StorageValue<_, EmergencyMode, ValueQuery>;

    /// Governance epoch. Increments on every executed action and on `force`,
    /// invalidating any other open proposal.
    #[pallet::storage]
    pub type PolicyVersion<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        ProposalCreated {
            id: u64,
            action_hash: [u8; 32],
            manifest_hash: [u8; 32],
            execute_after: BlockNumberFor<T>,
        },
        ProposalApproved {
            id: u64,
            approver: T::AccountId,
            approvals: u32,
        },
        ProposalExecuted {
            id: u64,
            action_hash: [u8; 32],
        },
        ProposalCancelled {
            id: u64,
            by: Option<T::AccountId>,
        },
        PolicyUpdated {
            approvers_hash: [u8; 32],
            threshold: u32,
            delay: BlockNumberFor<T>,
            emergency: EmergencyMode,
            policy_version: u32,
        },
        Forced {
            action_hash: [u8; 32],
            reason_hash: [u8; 32],
        },
        AuraAuthoritiesChanged {
            authorities_hash: [u8; 32],
        },
        GrandpaChangeScheduled {
            authorities_hash: [u8; 32],
        },
    }

    #[pallet::error]
    pub enum Error<T> {
        NotApprover,
        AlreadyApproved,
        ProposalNotFound,
        ProposalClosed,
        ProposalNotClosed,
        TooEarly,
        NotEnoughApprovals,
        StalePolicy,
        PolicyAlreadySet,
        InvalidThreshold,
        InvalidDelay,
        InvalidManifest,
        InvalidReason,
        TooManyApprovers,
        DuplicateApprover,
        TooManyProposals,
        EmptyAuthorities,
        DuplicateAuthority,
        ZeroWeight,
        TooManyAuthorities,
        EmergencyDisabled,
        NotRotation,
        ProposalTooYoung,
        Overflow,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        /// Bootstrap the approver policy. Root only, and only once: after the
        /// first call all policy changes must go through a proposal.
        #[pallet::call_index(0)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn set_policy(
            origin: OriginFor<T>,
            approvers: Vec<T::AccountId>,
            threshold: u32,
            delay: BlockNumberFor<T>,
            emergency: EmergencyMode,
        ) -> DispatchResult {
            ensure_root(origin)?;
            ensure!(
                Approvers::<T>::get().is_empty(),
                Error::<T>::PolicyAlreadySet
            );

            let bounded = Self::validate_policy(approvers, threshold, delay, &emergency)?;

            Approvers::<T>::put(bounded.clone());
            Threshold::<T>::put(threshold);
            Delay::<T>::put(delay);
            Emergency::<T>::put(emergency.clone());
            PolicyVersion::<T>::mutate(|v| *v = v.saturating_add(1));

            Self::deposit_event(Event::PolicyUpdated {
                approvers_hash: Self::hash_encoded(&bounded),
                threshold,
                delay,
                emergency,
                policy_version: PolicyVersion::<T>::get(),
            });
            Ok(())
        }

        /// Create a proposal. Only current approvers may propose.
        #[pallet::call_index(1)]
        #[pallet::weight(Weight::from_parts(80_000_000, 0))]
        pub fn propose(
            origin: OriginFor<T>,
            action: Action<T>,
            manifest_hash: [u8; 32],
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(Self::is_approver(&who), Error::<T>::NotApprover);
            ensure!(manifest_hash != [0u8; 32], Error::<T>::InvalidManifest);
            ensure!(
                ProposalCount::<T>::get() < T::MaxProposals::get(),
                Error::<T>::TooManyProposals
            );
            Self::validate_action(&action)?;

            let id = NextProposalId::<T>::get();
            let now = frame_system::Pallet::<T>::block_number();
            let execute_after = now.saturating_add(Delay::<T>::get());

            Proposals::<T>::insert(
                id,
                Proposal {
                    action: action.clone(),
                    manifest_hash,
                    proposed_by: who,
                    proposed_at: now,
                    execute_after,
                    required_threshold: Threshold::<T>::get(),
                    policy_version: PolicyVersion::<T>::get(),
                    approvals: BoundedVec::default(),
                    closed: false,
                },
            );
            NextProposalId::<T>::put(id.saturating_add(1));
            ProposalCount::<T>::mutate(|c| *c = c.saturating_add(1));

            Self::deposit_event(Event::ProposalCreated {
                id,
                action_hash: Self::hash_encoded(&action),
                manifest_hash,
                execute_after,
            });
            Ok(())
        }

        /// Approve an open proposal. One approval per account.
        #[pallet::call_index(2)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn approve(origin: OriginFor<T>, id: u64) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(Self::is_approver(&who), Error::<T>::NotApprover);

            let mut proposal =
                Proposals::<T>::get(id).ok_or(Error::<T>::ProposalNotFound)?;
            ensure!(!proposal.closed, Error::<T>::ProposalClosed);
            ensure!(
                proposal.policy_version == PolicyVersion::<T>::get(),
                Error::<T>::StalePolicy
            );
            ensure!(
                !proposal.approvals.contains(&who),
                Error::<T>::AlreadyApproved
            );

            proposal
                .approvals
                .try_push(who.clone())
                .map_err(|_| Error::<T>::TooManyApprovers)?;
            let approvals = proposal.approvals.len() as u32;
            Proposals::<T>::insert(id, proposal);

            Self::deposit_event(Event::ProposalApproved {
                id,
                approver: who,
                approvals,
            });
            Ok(())
        }

        /// Execute a proposal after its timelock and threshold. Permissionless:
        /// once approved, anyone can enact it and it cannot be censored.
        #[pallet::call_index(3)]
        #[pallet::weight(Weight::from_parts(120_000_000, 0))]
        pub fn execute(origin: OriginFor<T>, id: u64) -> DispatchResult {
            let _who = ensure_signed(origin)?;

            let mut proposal =
                Proposals::<T>::get(id).ok_or(Error::<T>::ProposalNotFound)?;
            ensure!(!proposal.closed, Error::<T>::ProposalClosed);
            ensure!(
                proposal.policy_version == PolicyVersion::<T>::get(),
                Error::<T>::StalePolicy
            );
            ensure!(
                frame_system::Pallet::<T>::block_number() >= proposal.execute_after,
                Error::<T>::TooEarly
            );
            ensure!(
                proposal.approvals.len() as u32 >= proposal.required_threshold,
                Error::<T>::NotEnoughApprovals
            );

            Self::apply_action(&proposal.action)?;

            proposal.closed = true;
            let action_hash = Self::hash_encoded(&proposal.action);
            Proposals::<T>::insert(id, proposal.clone());
            PolicyVersion::<T>::mutate(|v| *v = v.saturating_add(1));

            if let Action::SetPolicy {
                approvers,
                threshold,
                delay,
                emergency,
            } = &proposal.action
            {
                Self::deposit_event(Event::PolicyUpdated {
                    approvers_hash: Self::hash_encoded(approvers),
                    threshold: *threshold,
                    delay: *delay,
                    emergency: emergency.clone(),
                    policy_version: PolicyVersion::<T>::get(),
                });
            }

            Self::deposit_event(Event::ProposalExecuted { id, action_hash });
            Ok(())
        }

        /// Cancel an open proposal. Any current approver or root.
        #[pallet::call_index(4)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn cancel(origin: OriginFor<T>, id: u64) -> DispatchResult {
            let maybe_who = ensure_signed(origin.clone()).ok();
            if let Some(who) = &maybe_who {
                ensure!(Self::is_approver(who), Error::<T>::NotApprover);
            } else {
                ensure_root(origin)?;
            }

            let mut proposal =
                Proposals::<T>::get(id).ok_or(Error::<T>::ProposalNotFound)?;
            ensure!(!proposal.closed, Error::<T>::ProposalClosed);
            proposal.closed = true;
            Proposals::<T>::insert(id, proposal);

            Self::deposit_event(Event::ProposalCancelled { id, by: maybe_who });
            Ok(())
        }

        /// Root break-glass: immediately apply a rotation. Requires
        /// `EmergencyMode::RootOnly`, a non-zero reason, and a `Rotate` action.
        #[pallet::call_index(5)]
        #[pallet::weight(Weight::from_parts(120_000_000, 0))]
        pub fn force(
            origin: OriginFor<T>,
            action: Action<T>,
            reason_hash: [u8; 32],
        ) -> DispatchResult {
            ensure_root(origin)?;
            ensure!(
                matches!(Emergency::<T>::get(), EmergencyMode::RootOnly),
                Error::<T>::EmergencyDisabled
            );
            ensure!(
                matches!(&action, Action::Rotate { .. }),
                Error::<T>::NotRotation
            );
            ensure!(reason_hash != [0u8; 32], Error::<T>::InvalidReason);
            Self::validate_action(&action)?;

            Self::apply_action(&action)?;
            PolicyVersion::<T>::mutate(|v| *v = v.saturating_add(1));

            Self::deposit_event(Event::Forced {
                action_hash: Self::hash_encoded(&action),
                reason_hash,
            });
            Ok(())
        }

        /// Remove a closed proposal after `MaxProposalAge`.
        #[pallet::call_index(6)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn purge_closed(origin: OriginFor<T>, id: u64) -> DispatchResult {
            let _who = ensure_signed(origin)?;
            let proposal =
                Proposals::<T>::get(id).ok_or(Error::<T>::ProposalNotFound)?;
            ensure!(proposal.closed, Error::<T>::ProposalNotClosed);
            let now = frame_system::Pallet::<T>::block_number();
            ensure!(
                now.saturating_sub(proposal.proposed_at) >= T::MaxProposalAge::get(),
                Error::<T>::ProposalTooYoung
            );

            Proposals::<T>::remove(id);
            ProposalCount::<T>::mutate(|c| *c = c.saturating_sub(1));
            Ok(())
        }
    }

    impl<T: Config> Pallet<T> {
        fn is_approver(who: &T::AccountId) -> bool {
            Approvers::<T>::get().contains(who)
        }

        fn validate_policy(
            approvers: Vec<T::AccountId>,
            threshold: u32,
            delay: BlockNumberFor<T>,
            _emergency: &EmergencyMode,
        ) -> Result<BoundedVec<T::AccountId, T::MaxApprovers>, DispatchError> {
            ensure!(!approvers.is_empty(), Error::<T>::InvalidThreshold);
            ensure!(
                threshold > 0 && threshold <= approvers.len() as u32,
                Error::<T>::InvalidThreshold
            );
            ensure!(
                delay >= T::MinDelay::get() && delay <= T::MaxDelay::get(),
                Error::<T>::InvalidDelay
            );
            for i in 0..approvers.len() {
                for j in (i + 1)..approvers.len() {
                    ensure!(
                        approvers[i] != approvers[j],
                        Error::<T>::DuplicateApprover
                    );
                }
            }
            BoundedVec::try_from(approvers)
                .map_err(|_| Error::<T>::TooManyApprovers.into())
        }

        fn validate_action(action: &Action<T>) -> DispatchResult {
            match action {
                Action::Rotate { aura, grandpa } => {
                    ensure!(!aura.is_empty(), Error::<T>::EmptyAuthorities);
                    ensure!(!grandpa.is_empty(), Error::<T>::EmptyAuthorities);
                    for i in 0..aura.len() {
                        for j in (i + 1)..aura.len() {
                            ensure!(aura[i] != aura[j], Error::<T>::DuplicateAuthority);
                        }
                    }
                    for i in 0..grandpa.len() {
                        for j in (i + 1)..grandpa.len() {
                            ensure!(
                                grandpa[i].0 != grandpa[j].0,
                                Error::<T>::DuplicateAuthority
                            );
                        }
                    }
                    for (_, weight) in grandpa.iter() {
                        ensure!(*weight > 0, Error::<T>::ZeroWeight);
                    }
                }
                Action::SetPolicy {
                    approvers,
                    threshold,
                    delay,
                    emergency,
                } => {
                    let _ = Self::validate_policy(
                        approvers.to_vec(),
                        *threshold,
                        *delay,
                        emergency,
                    )?;
                }
            }
            Ok(())
        }

        fn apply_action(action: &Action<T>) -> DispatchResult {
            match action {
                Action::Rotate { aura, grandpa } => {
                    // GRANDPA first: a pending change aborts before Aura moves.
                    pallet_grandpa::Pallet::<T>::schedule_change(
                        grandpa.to_vec(),
                        T::GrandpaChangeDelay::get(),
                        None,
                    )?;
                    pallet_aura::Pallet::<T>::change_authorities(aura.clone());

                    Self::deposit_event(Event::AuraAuthoritiesChanged {
                        authorities_hash: Self::hash_encoded(aura),
                    });
                    Self::deposit_event(Event::GrandpaChangeScheduled {
                        authorities_hash: Self::hash_encoded(grandpa),
                    });
                }
                Action::SetPolicy {
                    approvers,
                    threshold,
                    delay,
                    emergency,
                } => {
                    Approvers::<T>::put(approvers.clone());
                    Threshold::<T>::put(*threshold);
                    Delay::<T>::put(*delay);
                    Emergency::<T>::put(emergency.clone());
                }
            }
            Ok(())
        }

        fn hash_encoded<E: Encode>(value: &E) -> [u8; 32] {
            sp_io::hashing::blake2_256(&value.encode())
        }
    }
}
