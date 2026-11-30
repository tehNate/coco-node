#![cfg_attr(not(feature = "std"), no_std)]

//! Generic sanction registry for CoCo.
//!
//! Any chain object can carry the flag: account, asset, issuer, jurisdiction
//! hash, org, contract, election, DataCoin, product, source chain/token.
//! Asset sanctions propagate through the issuer and jurisdiction. The
//! authority is root plus an optional 2-of-3 compliance committee. Sanctions
//! are reversible with no timelock. Root/committee can seize a sanctioned
//! balance to the configured confiscation account.

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use frame_support::dispatch::DispatchResult;
use scale_info::TypeInfo;

/// Runtime adapter for `pallet-assets` and native balances.
pub trait SanctionableAssets<AccountId> {
    fn freeze_asset(asset_id: u32) -> DispatchResult;
    fn thaw_asset(asset_id: u32) -> DispatchResult;
    fn freeze_account(asset_id: u32, who: &AccountId) -> DispatchResult;
    fn thaw_account(asset_id: u32, who: &AccountId) -> DispatchResult;
    fn seize_native(from: &AccountId, to: &AccountId, amount: u128) -> DispatchResult;
    fn seize_asset(asset_id: u32, from: &AccountId, to: &AccountId, amount: u128) -> DispatchResult;
}

impl<AccountId> SanctionableAssets<AccountId> for () {
    fn freeze_asset(_asset_id: u32) -> DispatchResult { Ok(()) }
    fn thaw_asset(_asset_id: u32) -> DispatchResult { Ok(()) }
    fn freeze_account(_asset_id: u32, _who: &AccountId) -> DispatchResult { Ok(()) }
    fn thaw_account(_asset_id: u32, _who: &AccountId) -> DispatchResult { Ok(()) }
    fn seize_native(_from: &AccountId, _to: &AccountId, _amount: u128) -> DispatchResult { Ok(()) }
    fn seize_asset(_asset_id: u32, _from: &AccountId, _to: &AccountId, _amount: u128) -> DispatchResult { Ok(()) }
}

/// Runtime resolver for asset issuer lookups.
pub trait SanctionResolver<AccountId> {
    fn asset_issuer(asset_id: u32) -> Option<AccountId>;
}

impl<AccountId> SanctionResolver<AccountId> for () {
    fn asset_issuer(_asset_id: u32) -> Option<AccountId> { None }
}

/// A sanction record. Only a hash of the legal/policy reason is on-chain.
#[derive(
    Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen,
)]
pub struct SanctionRecord<BlockNumber> {
    pub reason_hash: [u8; 32],
    pub sanctioned_at: BlockNumber,
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_support::{
        ensure,
        pallet_prelude::*,
        traits::EnsureOrigin,
        weights::Weight,
        CloneNoBound, DebugNoBound, EqNoBound, PartialEqNoBound,
    };
    use frame_system::pallet_prelude::*;
    use sp_std::vec::Vec;

    /// Everything that can carry a sanction flag.
    #[derive(
        Encode, Decode, DecodeWithMemTracking, CloneNoBound, PartialEqNoBound, EqNoBound,
        DebugNoBound, TypeInfo, MaxEncodedLen,
    )]
    #[scale_info(skip_type_params(T))]
    pub enum SanctionTarget<T: Config> {
        Account(T::AccountId),
        Asset(u32),
        AccountAsset(T::AccountId, u32),
        Issuer(T::AccountId),
        Jurisdiction([u8; 32]),
        Org(u64),
        Contract(u64),
        Election(u64),
        DataCoin(u64),
        Product(u64),
        SourceChain(u8),
        SourceToken(BoundedVec<u8, T::MaxStringLength>),
        Other([u8; 32]),
    }

    /// Committee actions. No timelock; executed when the threshold is reached.
    #[derive(
        Encode, Decode, DecodeWithMemTracking, CloneNoBound, PartialEqNoBound, EqNoBound,
        DebugNoBound, TypeInfo, MaxEncodedLen,
    )]
    #[scale_info(skip_type_params(T))]
    pub enum CommitteeAction<T: Config> {
        Sanction(SanctionTarget<T>, [u8; 32]),
        Unsanction(SanctionTarget<T>),
        SeizeNative { from: T::AccountId, amount: u128, reason_hash: [u8; 32] },
        SeizeAsset { asset_id: u32, from: T::AccountId, amount: u128, reason_hash: [u8; 32] },
    }

    #[derive(
        Encode, Decode, DecodeWithMemTracking, CloneNoBound, PartialEqNoBound, EqNoBound,
        DebugNoBound, TypeInfo, MaxEncodedLen,
    )]
    #[scale_info(skip_type_params(T))]
    pub struct CommitteeProposal<T: Config> {
        pub action: CommitteeAction<T>,
        pub proposer: T::AccountId,
        pub approvals: BoundedVec<T::AccountId, T::MaxCommittee>,
        pub executed: bool,
    }

    #[pallet::config]
    pub trait Config: frame_system::Config<RuntimeEvent: From<Event<Self>>> {
        /// Root in phase 1. The committee acts through proposals.
        type SanctionOrigin: EnsureOrigin<Self::RuntimeOrigin>;

        /// Freeze/thaw/seize adapter.
        type Assets: SanctionableAssets<Self::AccountId>;

        /// Asset issuer lookup for issuer/jurisdiction propagation.
        type Resolver: SanctionResolver<Self::AccountId>;

        #[pallet::constant]
        type MaxStringLength: Get<u32>;

        #[pallet::constant]
        type MaxCommittee: Get<u32>;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    pub type SanctionedTargets<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        SanctionTarget<T>,
        SanctionRecord<BlockNumberFor<T>>,
        OptionQuery,
    >;

    #[pallet::storage]
    pub type AccountJurisdiction<T: Config> =
        StorageMap<_, Blake2_128Concat, T::AccountId, [u8; 32], OptionQuery>;

    #[pallet::storage]
    pub type AssetJurisdiction<T: Config> =
        StorageMap<_, Blake2_128Concat, u32, [u8; 32], OptionQuery>;

    #[pallet::storage]
    pub type IssuerJurisdiction<T: Config> =
        StorageMap<_, Blake2_128Concat, T::AccountId, [u8; 32], OptionQuery>;

    #[pallet::storage]
    pub type Committee<T: Config> =
        StorageValue<_, BoundedVec<T::AccountId, T::MaxCommittee>, ValueQuery>;

    #[pallet::storage]
    pub type CommitteeThreshold<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    pub type CommitteeProposals<T: Config> =
        StorageMap<_, Blake2_128Concat, u64, CommitteeProposal<T>, OptionQuery>;

    #[pallet::storage]
    pub type NextProposalId<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    pub type ConfiscationAccount<T: Config> = StorageValue<_, T::AccountId, OptionQuery>;

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        TargetSanctioned { target: SanctionTarget<T>, reason_hash: [u8; 32] },
        TargetUnsanctioned { target: SanctionTarget<T> },
        AccountJurisdictionSet { account: T::AccountId, jurisdiction: [u8; 32] },
        AssetJurisdictionSet { asset_id: u32, jurisdiction: [u8; 32] },
        IssuerJurisdictionSet { issuer: T::AccountId, jurisdiction: [u8; 32] },
        CommitteeSet { members: Vec<T::AccountId>, threshold: u32 },
        CommitteeProposed { proposal_id: u64, proposer: T::AccountId },
        CommitteeApproved { proposal_id: u64, approver: T::AccountId },
        CommitteeExecuted { proposal_id: u64 },
        ConfiscationAccountSet { account: T::AccountId },
        Seized { asset_id: Option<u32>, from: T::AccountId, to: T::AccountId, amount: u128, reason_hash: [u8; 32] },
    }

    #[pallet::error]
    pub enum Error<T> {
        AlreadySanctioned,
        NotSanctioned,
        ZeroReason,
        NotCommitteeMember,
        CommitteeNotSet,
        AlreadyApproved,
        ProposalNotFound,
        ProposalExecuted,
        ThresholdNotMet,
        InvalidThreshold,
        TooManyMembers,
        ConfiscationAccountNotSet,
        TargetNotSanctioned,
        DuplicateMember,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        /// Sanction any target (root).
        #[pallet::call_index(0)]
        #[pallet::weight(Weight::from_parts(20_000, 0))]
        pub fn sanction(
            origin: OriginFor<T>,
            target: SanctionTarget<T>,
            reason_hash: [u8; 32],
        ) -> DispatchResult {
            T::SanctionOrigin::ensure_origin(origin)?;
            Self::apply_sanction(target, reason_hash)
        }

        /// Lift a sanction immediately (root).
        #[pallet::call_index(1)]
        #[pallet::weight(Weight::from_parts(20_000, 0))]
        pub fn unsanction(origin: OriginFor<T>, target: SanctionTarget<T>) -> DispatchResult {
            T::SanctionOrigin::ensure_origin(origin)?;
            Self::apply_unsanction(target)
        }

        #[pallet::call_index(2)]
        #[pallet::weight(Weight::from_parts(10_000, 0))]
        pub fn set_account_jurisdiction(
            origin: OriginFor<T>,
            account: T::AccountId,
            jurisdiction: [u8; 32],
        ) -> DispatchResult {
            T::SanctionOrigin::ensure_origin(origin)?;
            ensure!(jurisdiction != [0u8; 32], Error::<T>::ZeroReason);
            AccountJurisdiction::<T>::insert(&account, jurisdiction);
            Self::deposit_event(Event::AccountJurisdictionSet { account, jurisdiction });
            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(Weight::from_parts(10_000, 0))]
        pub fn set_asset_jurisdiction(
            origin: OriginFor<T>,
            asset_id: u32,
            jurisdiction: [u8; 32],
        ) -> DispatchResult {
            T::SanctionOrigin::ensure_origin(origin)?;
            ensure!(jurisdiction != [0u8; 32], Error::<T>::ZeroReason);
            AssetJurisdiction::<T>::insert(asset_id, jurisdiction);
            Self::deposit_event(Event::AssetJurisdictionSet { asset_id, jurisdiction });
            Ok(())
        }

        #[pallet::call_index(4)]
        #[pallet::weight(Weight::from_parts(10_000, 0))]
        pub fn set_issuer_jurisdiction(
            origin: OriginFor<T>,
            issuer: T::AccountId,
            jurisdiction: [u8; 32],
        ) -> DispatchResult {
            T::SanctionOrigin::ensure_origin(origin)?;
            ensure!(jurisdiction != [0u8; 32], Error::<T>::ZeroReason);
            IssuerJurisdiction::<T>::insert(&issuer, jurisdiction);
            Self::deposit_event(Event::IssuerJurisdictionSet { issuer, jurisdiction });
            Ok(())
        }

        /// Bootstrap/replace the 2-of-3 compliance committee (root).
        #[pallet::call_index(5)]
        #[pallet::weight(Weight::from_parts(10_000, 0))]
        pub fn set_committee(
            origin: OriginFor<T>,
            members: Vec<T::AccountId>,
            threshold: u32,
        ) -> DispatchResult {
            T::SanctionOrigin::ensure_origin(origin)?;
            ensure!(
                members.len() <= T::MaxCommittee::get() as usize,
                Error::<T>::TooManyMembers
            );
            ensure!(
                threshold > 0 && threshold as usize <= members.len(),
                Error::<T>::InvalidThreshold
            );
            let bounded: BoundedVec<T::AccountId, T::MaxCommittee> =
                members.clone().try_into().map_err(|_| Error::<T>::TooManyMembers)?;
            for (i, member) in bounded.iter().enumerate() {
                ensure!(
                    !bounded.iter().skip(i + 1).any(|m| m == member),
                    Error::<T>::DuplicateMember
                );
            }
            Committee::<T>::put(bounded);
            CommitteeThreshold::<T>::put(threshold);
            Self::deposit_event(Event::CommitteeSet { members, threshold });
            Ok(())
        }

        /// Propose a committee action. The proposer counts as one approval.
        #[pallet::call_index(6)]
        #[pallet::weight(Weight::from_parts(30_000, 0))]
        pub fn propose(origin: OriginFor<T>, action: CommitteeAction<T>) -> DispatchResult {
            let who = ensure_signed(origin)?;
            Self::ensure_committee_member(&who)?;
            let proposal_id = NextProposalId::<T>::get();
            let approvals = BoundedVec::try_from(sp_std::vec![who.clone()])
                .map_err(|_| Error::<T>::TooManyMembers)?;
            CommitteeProposals::<T>::insert(
                proposal_id,
                CommitteeProposal {
                    action,
                    proposer: who.clone(),
                    approvals,
                    executed: false,
                },
            );
            NextProposalId::<T>::put(proposal_id.saturating_add(1));
            Self::deposit_event(Event::CommitteeProposed { proposal_id, proposer: who });
            Ok(())
        }

        /// Approve a committee proposal; executes when the threshold is met.
        #[pallet::call_index(7)]
        #[pallet::weight(Weight::from_parts(30_000, 0))]
        pub fn approve(origin: OriginFor<T>, proposal_id: u64) -> DispatchResult {
            let who = ensure_signed(origin)?;
            Self::ensure_committee_member(&who)?;
            let mut proposal =
                CommitteeProposals::<T>::get(proposal_id).ok_or(Error::<T>::ProposalNotFound)?;
            ensure!(!proposal.executed, Error::<T>::ProposalExecuted);
            ensure!(
                !proposal.approvals.contains(&who),
                Error::<T>::AlreadyApproved
            );
            proposal
                .approvals
                .try_push(who.clone())
                .map_err(|_| Error::<T>::TooManyMembers)?;
            Self::deposit_event(Event::CommitteeApproved {
                proposal_id,
                approver: who,
            });
            let threshold = CommitteeThreshold::<T>::get();
            let ready = proposal.approvals.len() as u32 >= threshold;
            CommitteeProposals::<T>::insert(proposal_id, proposal);
            if ready {
                Self::execute_proposal(proposal_id)?;
            }
            Ok(())
        }

        /// Execute a proposal once the threshold is met.
        #[pallet::call_index(8)]
        #[pallet::weight(Weight::from_parts(40_000, 0))]
        pub fn execute(origin: OriginFor<T>, proposal_id: u64) -> DispatchResult {
            let who = ensure_signed(origin)?;
            Self::ensure_committee_member(&who)?;
            Self::execute_proposal(proposal_id)
        }

        /// Seize native COCO from a sanctioned account to the confiscation account.
        #[pallet::call_index(9)]
        #[pallet::weight(Weight::from_parts(30_000, 0))]
        pub fn seize_native(
            origin: OriginFor<T>,
            from: T::AccountId,
            amount: u128,
            reason_hash: [u8; 32],
        ) -> DispatchResult {
            T::SanctionOrigin::ensure_origin(origin)?;
            Self::do_seize_native(from, amount, reason_hash)
        }

        /// Seize a sanctioned asset from an account to the confiscation account.
        #[pallet::call_index(10)]
        #[pallet::weight(Weight::from_parts(30_000, 0))]
        pub fn seize_asset(
            origin: OriginFor<T>,
            asset_id: u32,
            from: T::AccountId,
            amount: u128,
            reason_hash: [u8; 32],
        ) -> DispatchResult {
            T::SanctionOrigin::ensure_origin(origin)?;
            Self::do_seize_asset(asset_id, from, amount, reason_hash)
        }

        #[pallet::call_index(11)]
        #[pallet::weight(Weight::from_parts(10_000, 0))]
        pub fn set_confiscation_account(
            origin: OriginFor<T>,
            account: T::AccountId,
        ) -> DispatchResult {
            T::SanctionOrigin::ensure_origin(origin)?;
            ConfiscationAccount::<T>::put(&account);
            Self::deposit_event(Event::ConfiscationAccountSet { account });
            Ok(())
        }
    }

    impl<T: Config> Pallet<T> {
        fn ensure_committee_member(who: &T::AccountId) -> DispatchResult {
            ensure!(
                Committee::<T>::get().contains(who),
                Error::<T>::NotCommitteeMember
            );
            Ok(())
        }

        fn apply_sanction(target: SanctionTarget<T>, reason_hash: [u8; 32]) -> DispatchResult {
            ensure!(reason_hash != [0u8; 32], Error::<T>::ZeroReason);
            ensure!(
                !SanctionedTargets::<T>::contains_key(&target),
                Error::<T>::AlreadySanctioned
            );
            match &target {
                SanctionTarget::Asset(asset_id) => {
                    T::Assets::freeze_asset(*asset_id)?;
                }
                SanctionTarget::AccountAsset(who, asset_id) => {
                    T::Assets::freeze_account(*asset_id, who)?;
                }
                _ => {}
            }
            SanctionedTargets::<T>::insert(
                &target,
                SanctionRecord {
                    reason_hash,
                    sanctioned_at: frame_system::Pallet::<T>::block_number(),
                },
            );
            Self::deposit_event(Event::TargetSanctioned { target, reason_hash });
            Ok(())
        }

        fn apply_unsanction(target: SanctionTarget<T>) -> DispatchResult {
            ensure!(
                SanctionedTargets::<T>::contains_key(&target),
                Error::<T>::NotSanctioned
            );
            match &target {
                SanctionTarget::Asset(asset_id) => {
                    T::Assets::thaw_asset(*asset_id)?;
                }
                SanctionTarget::AccountAsset(who, asset_id) => {
                    T::Assets::thaw_account(*asset_id, who)?;
                }
                _ => {}
            }
            SanctionedTargets::<T>::remove(&target);
            Self::deposit_event(Event::TargetUnsanctioned { target });
            Ok(())
        }

        fn execute_proposal(proposal_id: u64) -> DispatchResult {
            let mut proposal =
                CommitteeProposals::<T>::get(proposal_id).ok_or(Error::<T>::ProposalNotFound)?;
            ensure!(!proposal.executed, Error::<T>::ProposalExecuted);
            ensure!(
                proposal.approvals.len() as u32 >= CommitteeThreshold::<T>::get(),
                Error::<T>::ThresholdNotMet
            );
            match proposal.action.clone() {
                CommitteeAction::Sanction(target, reason_hash) => {
                    Self::apply_sanction(target, reason_hash)?;
                }
                CommitteeAction::Unsanction(target) => {
                    Self::apply_unsanction(target)?;
                }
                CommitteeAction::SeizeNative { from, amount, reason_hash } => {
                    Self::do_seize_native(from, amount, reason_hash)?;
                }
                CommitteeAction::SeizeAsset { asset_id, from, amount, reason_hash } => {
                    Self::do_seize_asset(asset_id, from, amount, reason_hash)?;
                }
            }
            proposal.executed = true;
            CommitteeProposals::<T>::insert(proposal_id, proposal);
            Self::deposit_event(Event::CommitteeExecuted { proposal_id });
            Ok(())
        }

        fn do_seize_native(
            from: T::AccountId,
            amount: u128,
            reason_hash: [u8; 32],
        ) -> DispatchResult {
            ensure!(reason_hash != [0u8; 32], Error::<T>::ZeroReason);
            ensure!(
                Self::is_account_sanctioned(&from),
                Error::<T>::TargetNotSanctioned
            );
            let to = ConfiscationAccount::<T>::get()
                .ok_or(Error::<T>::ConfiscationAccountNotSet)?;
            T::Assets::seize_native(&from, &to, amount)?;
            Self::deposit_event(Event::Seized {
                asset_id: None,
                from,
                to,
                amount,
                reason_hash,
            });
            Ok(())
        }

        fn do_seize_asset(
            asset_id: u32,
            from: T::AccountId,
            amount: u128,
            reason_hash: [u8; 32],
        ) -> DispatchResult {
            ensure!(reason_hash != [0u8; 32], Error::<T>::ZeroReason);
            ensure!(
                Self::is_asset_sanctioned(asset_id) || Self::is_account_sanctioned(&from),
                Error::<T>::TargetNotSanctioned
            );
            let to = ConfiscationAccount::<T>::get()
                .ok_or(Error::<T>::ConfiscationAccountNotSet)?;
            T::Assets::seize_asset(asset_id, &from, &to, amount)?;
            Self::deposit_event(Event::Seized {
                asset_id: Some(asset_id),
                from,
                to,
                amount,
                reason_hash,
            });
            Ok(())
        }

        pub fn is_jurisdiction_sanctioned(jurisdiction: [u8; 32]) -> bool {
            SanctionedTargets::<T>::contains_key(SanctionTarget::Jurisdiction(jurisdiction))
        }

        pub fn is_account_sanctioned(who: &T::AccountId) -> bool {
            SanctionedTargets::<T>::contains_key(SanctionTarget::Account(who.clone()))
                || AccountJurisdiction::<T>::get(who)
                    .map(Self::is_jurisdiction_sanctioned)
                    .unwrap_or(false)
        }

        pub fn is_issuer_sanctioned(issuer: &T::AccountId) -> bool {
            SanctionedTargets::<T>::contains_key(SanctionTarget::Issuer(issuer.clone()))
                || IssuerJurisdiction::<T>::get(issuer)
                    .map(Self::is_jurisdiction_sanctioned)
                    .unwrap_or(false)
        }

        pub fn is_asset_sanctioned(asset_id: u32) -> bool {
            if SanctionedTargets::<T>::contains_key(SanctionTarget::Asset(asset_id)) {
                return true;
            }
            if AssetJurisdiction::<T>::get(asset_id)
                .map(Self::is_jurisdiction_sanctioned)
                .unwrap_or(false)
            {
                return true;
            }
            T::Resolver::asset_issuer(asset_id)
                .map(|issuer| Self::is_issuer_sanctioned(&issuer))
                .unwrap_or(false)
        }

        /// The single check every value path uses.
        pub fn is_sanctioned(asset_id: u32, who: &T::AccountId) -> bool {
            Self::is_asset_sanctioned(asset_id)
                || Self::is_account_sanctioned(who)
                || SanctionedTargets::<T>::contains_key(SanctionTarget::AccountAsset(
                    who.clone(),
                    asset_id,
                ))
        }

        pub fn is_target_sanctioned(target: &SanctionTarget<T>) -> bool {
            match target {
                SanctionTarget::Account(who) => Self::is_account_sanctioned(who),
                SanctionTarget::Asset(asset_id) => Self::is_asset_sanctioned(*asset_id),
                SanctionTarget::AccountAsset(who, asset_id) => Self::is_sanctioned(*asset_id, who),
                SanctionTarget::Issuer(issuer) => Self::is_issuer_sanctioned(issuer),
                SanctionTarget::Jurisdiction(hash) => Self::is_jurisdiction_sanctioned(*hash),
                _ => SanctionedTargets::<T>::contains_key(target),
            }
        }
    }
}
