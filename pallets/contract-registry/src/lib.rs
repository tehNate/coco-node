#![cfg_attr(not(feature = "std"), no_std)]

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use frame_support::{dispatch::DispatchResult, ensure, pallet_prelude::*};
use frame_system::pallet_prelude::*;
use scale_info::TypeInfo;
use sp_runtime::traits::SaturatedConversion;
use sp_std::vec::Vec;

pub const MAX_PARTIES: u32 = 32;
pub const MAX_SIGNATORIES: u32 = 32;
pub const MAX_REQUIRED_ROLES: u32 = 8;
pub const MAX_URI_LEN: u32 = 256;

pub type PartyVec<AccountId> = BoundedVec<Party<AccountId>, ConstU32<MAX_PARTIES>>;
pub type SignatoryVec<AccountId> = BoundedVec<Signatory<AccountId>, ConstU32<MAX_SIGNATORIES>>;
pub type RolesVec = BoundedVec<SignatoryRole, ConstU32<MAX_REQUIRED_ROLES>>;
pub type UriVec = BoundedVec<u8, ConstU32<MAX_URI_LEN>>;

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum ContractStatus {
    Active,
    Executed,
    Terminated,
    Disputed,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum ContractTemplate {
    ShareholderAgreement,
    Bylaws,
    BoardResolution,
    WrittenConsent,
    Proxy,
    MergerAgreement,
    DividendResolution,
    Budget,
    Covenant,
    MembershipAgreement,
    CollectiveAgreement,
    StrikeAuthorization,
    DaoCharter,
    TrustDeed,
    Custom,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum PartyRole {
    Company,
    Shareholder,
    Member,
    Director,
    Officer,
    Employee,
    Union,
    Witness,
    Notary,
    Auditor,
    Other,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum SignatoryRole {
    CEO,
    CFO,
    Secretary,
    Director,
    Shareholder,
    Member,
    Counsel,
    Witness,
    Notary,
    Auditor,
    Other,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct Party<AccountId>
where
    AccountId: MaxEncodedLen,
{
    pub account: AccountId,
    pub role: PartyRole,
    pub legal_name_hash: [u8; 32],
    pub kyc_required: bool,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct Signatory<AccountId>
where
    AccountId: MaxEncodedLen,
{
    pub account: AccountId,
    pub role: SignatoryRole,
    pub weight: u8,
    pub required: bool,
    pub order: u8,
    pub revoked: bool,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct SignaturePolicy<BlockNumber>
where
    BlockNumber: MaxEncodedLen,
{
    pub threshold: u8,
    pub required_roles: RolesVec,
    pub allow_parallel: bool,
    pub deadline: Option<BlockNumber>,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct Contract<AccountId, BlockNumber>
where
    AccountId: MaxEncodedLen,
    BlockNumber: MaxEncodedLen,
{
    pub id: u64,
    pub creator: AccountId,
    pub org_hash: [u8; 32],
    pub template: ContractTemplate,
    pub current_version: u32,
    pub status: ContractStatus,
    pub policy: SignaturePolicy<BlockNumber>,
    pub created_at: BlockNumber,
    pub executed_at: Option<BlockNumber>,
    pub execution_hash: [u8; 32],
    pub termination_hash: [u8; 32],
    pub related_proposal_id: Option<u64>,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct ContractVersion {
    pub contract_id: u64,
    pub version: u32,
    pub doc_hash: [u8; 32],
    pub doc_uri: UriVec,
    pub created_at: u32,
    pub executed_at: Option<u32>,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct Signature<AccountId, BlockNumber>
where
    AccountId: MaxEncodedLen,
    BlockNumber: MaxEncodedLen,
{
    pub signer: AccountId,
    pub role: SignatoryRole,
    pub doc_hash: [u8; 32],
    pub signed_at: BlockNumber,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct OrgLink {
    pub org_id: Option<u64>,
    pub org_kind: pallet_org::OrgKind,
    pub org_ref: Option<u64>,
    pub requires_proposal: bool,
    pub proposal_id: Option<u64>,
}

pub trait ProposalCheck {
    fn passed(proposal_id: u64) -> bool;
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct MinuteBook<AccountId, BlockNumber>
where
    AccountId: MaxEncodedLen,
    BlockNumber: MaxEncodedLen,
{
    pub org_hash: [u8; 32],
    pub period: u32,
    pub hash: [u8; 32],
    pub creator: AccountId,
    pub created_at: BlockNumber,
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;

    #[pallet::config]
    pub trait Config: frame_system::Config<RuntimeEvent: From<Event<Self>>> {
        type ProposalCheck: ProposalCheck;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    #[pallet::getter(fn contract_count)]
    pub type ContractCount<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn contracts)]
    pub type Contracts<T: Config> = StorageMap<
        _, Blake2_128Concat, u64,
        Contract<T::AccountId, BlockNumberFor<T>>, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn contract_versions)]
    pub type ContractVersions<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, u32,
        ContractVersion, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn contract_parties)]
    pub type Parties<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, T::AccountId,
        Party<T::AccountId>, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn contract_signatories)]
    pub type Signatories<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, T::AccountId,
        Signatory<T::AccountId>, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn contract_signatures)]
    pub type Signatures<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, (u32, T::AccountId),
        Signature<T::AccountId, BlockNumberFor<T>>, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn contract_org)]
    pub type ContractOrg<T: Config> = StorageMap<
        _, Blake2_128Concat, u64, OrgLink, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn minute_books)]
    pub type MinuteBooks<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, [u8; 32], Blake2_128Concat, u32,
        MinuteBook<T::AccountId, BlockNumberFor<T>>, OptionQuery,
    >;

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        ContractCreated { contract_id: u64, creator: T::AccountId, org_hash: [u8; 32], template: ContractTemplate },
        ContractVersionAdded { contract_id: u64, version: u32, doc_hash: [u8; 32] },
        SignatoryAdded { contract_id: u64, signer: T::AccountId, role: SignatoryRole },
        SignatoryRemoved { contract_id: u64, signer: T::AccountId },
        ContractSigned { contract_id: u64, version: u32, signer: T::AccountId, role: SignatoryRole, doc_hash: [u8; 32] },
        ContractExecuted { contract_id: u64, version: u32, execution_hash: [u8; 32] },
        ContractTerminated { contract_id: u64, termination_hash: [u8; 32] },
        ContractDisputed { contract_id: u64, reason_hash: [u8; 32] },
        ContractOrgLinked { contract_id: u64, org_id: Option<u64>, org_kind: pallet_org::OrgKind, proposal_id: Option<u64> },
        MinuteBookSealed { org_hash: [u8; 32], period: u32, hash: [u8; 32] },
    }

    #[pallet::error]
    pub enum Error<T> {
        ContractNotFound,
        NotContractCreator,
        InvalidStatus,
        InvalidVersion,
        DocHashMismatch,
        NotSignatory,
        AlreadySigned,
        SignaturePolicyNotMet,
        DeadlinePassed,
        InvalidThreshold,
        EmptyContract,
        DuplicateParty,
        DuplicateSignatory,
        DuplicateOrder,
        UriTooLong,
        RequiredSignatoryMissing,
        MinuteBookExists,
        InvalidPeriod,
        NoSignatures,
        ProposalNotPassed,
        InvalidProposalLink,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        #[pallet::call_index(0)]
        #[pallet::weight(Weight::from_parts(80_000_000, 0))]
        pub fn create_contract(
            origin: OriginFor<T>,
            org_hash: [u8; 32],
            doc_hash: [u8; 32],
            doc_uri: UriVec,
            template: ContractTemplate,
            policy: SignaturePolicy<BlockNumberFor<T>>,
            parties: PartyVec<T::AccountId>,
            signatories: SignatoryVec<T::AccountId>,
            related_proposal_id: Option<u64>,
        ) -> DispatchResult {
            let creator = ensure_signed(origin)?;
            ensure!(doc_hash != [0u8; 32], Error::<T>::EmptyContract);
            ensure!(!parties.is_empty() && !signatories.is_empty(), Error::<T>::EmptyContract);
            ensure!(policy.threshold > 0 && (policy.threshold as usize) <= signatories.len(), Error::<T>::InvalidThreshold);
            ensure!(doc_uri.len() <= MAX_URI_LEN as usize, Error::<T>::UriTooLong);

            for i in 0..parties.len() {
                for j in (i + 1)..parties.len() {
                    ensure!(parties[i].account != parties[j].account, Error::<T>::DuplicateParty);
                }
            }
            for i in 0..signatories.len() {
                for j in (i + 1)..signatories.len() {
                    ensure!(signatories[i].account != signatories[j].account, Error::<T>::DuplicateSignatory);
                    ensure!(signatories[i].order != signatories[j].order, Error::<T>::DuplicateOrder);
                }
            }

            let id = ContractCount::<T>::get();
            let now = frame_system::Pallet::<T>::block_number();
            let contract = Contract {
                id,
                creator: creator.clone(),
                org_hash,
                template: template.clone(),
                current_version: 1,
                status: ContractStatus::Active,
                policy: policy.clone(),
                created_at: now,
                executed_at: None,
                execution_hash: [0u8; 32],
                termination_hash: [0u8; 32],
                related_proposal_id,
            };
            Contracts::<T>::insert(id, contract);
            ContractVersions::<T>::insert(id, 1u32, ContractVersion {
                contract_id: id,
                version: 1,
                doc_hash,
                doc_uri,
                created_at: now.saturated_into::<u32>(),
                executed_at: None,
            });
            for p in parties {
                Parties::<T>::insert(id, p.account.clone(), p);
            }
            for s in signatories {
                Signatories::<T>::insert(id, s.account.clone(), s);
            }
            ContractCount::<T>::put(id.saturating_add(1));
            Self::deposit_event(Event::ContractCreated { contract_id: id, creator, org_hash, template });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn add_version(
            origin: OriginFor<T>,
            contract_id: u64,
            doc_hash: [u8; 32],
            doc_uri: UriVec,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut contract = Contracts::<T>::get(contract_id).ok_or(Error::<T>::ContractNotFound)?;
            ensure!(contract.creator == who, Error::<T>::NotContractCreator);
            ensure!(contract.status != ContractStatus::Terminated && contract.status != ContractStatus::Disputed, Error::<T>::InvalidStatus);
            ensure!(doc_hash != [0u8; 32], Error::<T>::EmptyContract);
            ensure!(doc_uri.len() <= MAX_URI_LEN as usize, Error::<T>::UriTooLong);
            let new_version = contract.current_version.checked_add(1).ok_or(Error::<T>::InvalidVersion)?;
            let now = frame_system::Pallet::<T>::block_number();
            ContractVersions::<T>::insert(contract_id, new_version, ContractVersion {
                contract_id,
                version: new_version,
                doc_hash,
                doc_uri,
                created_at: now.saturated_into::<u32>(),
                executed_at: None,
            });
            contract.current_version = new_version;
            contract.status = ContractStatus::Active;
            contract.executed_at = None;
            contract.execution_hash = [0u8; 32];
            Contracts::<T>::insert(contract_id, contract);
            Self::deposit_event(Event::ContractVersionAdded { contract_id, version: new_version, doc_hash });
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn add_signatory(
            origin: OriginFor<T>,
            contract_id: u64,
            signer: T::AccountId,
            role: SignatoryRole,
            required: bool,
            order: u8,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let contract = Contracts::<T>::get(contract_id).ok_or(Error::<T>::ContractNotFound)?;
            ensure!(contract.creator == who, Error::<T>::NotContractCreator);
            ensure!(contract.status == ContractStatus::Active, Error::<T>::InvalidStatus);
            ensure!(!Signatories::<T>::contains_key(contract_id, &signer), Error::<T>::DuplicateSignatory);
            for (_, s) in Signatories::<T>::iter_prefix(contract_id) {
                ensure!(s.order != order, Error::<T>::DuplicateOrder);
            }
            let count = Signatories::<T>::iter_prefix(contract_id).count() as u8;
            ensure!(count < MAX_SIGNATORIES as u8, Error::<T>::InvalidThreshold);
            Signatories::<T>::insert(contract_id, &signer, Signatory {
                account: signer.clone(), role: role.clone(), weight: 1, required, order, revoked: false,
            });
            Self::deposit_event(Event::SignatoryAdded { contract_id, signer, role });
            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn remove_signatory(origin: OriginFor<T>, contract_id: u64, signer: T::AccountId) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let contract = Contracts::<T>::get(contract_id).ok_or(Error::<T>::ContractNotFound)?;
            ensure!(contract.creator == who, Error::<T>::NotContractCreator);
            ensure!(contract.status == ContractStatus::Active, Error::<T>::InvalidStatus);
            ensure!(Signatories::<T>::contains_key(contract_id, &signer), Error::<T>::NotSignatory);
            Signatories::<T>::remove(contract_id, &signer);
            let remaining = Signatories::<T>::iter_prefix(contract_id).count() as u8;
            ensure!((contract.policy.threshold as usize) <= remaining as usize, Error::<T>::InvalidThreshold);
            Self::deposit_event(Event::SignatoryRemoved { contract_id, signer });
            Ok(())
        }

        #[pallet::call_index(4)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn sign(
            origin: OriginFor<T>,
            contract_id: u64,
            version: u32,
            doc_hash: [u8; 32],
            role: SignatoryRole,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let contract = Contracts::<T>::get(contract_id).ok_or(Error::<T>::ContractNotFound)?;
            ensure!(contract.status == ContractStatus::Active, Error::<T>::InvalidStatus);
            ensure!(version == contract.current_version, Error::<T>::InvalidVersion);
            let cv = ContractVersions::<T>::get(contract_id, version).ok_or(Error::<T>::InvalidVersion)?;
            ensure!(cv.doc_hash == doc_hash, Error::<T>::DocHashMismatch);
            let signatory = Signatories::<T>::get(contract_id, &who).ok_or(Error::<T>::NotSignatory)?;
            ensure!(!signatory.revoked, Error::<T>::NotSignatory);
            ensure!(signatory.role == role, Error::<T>::NotSignatory);
            ensure!(!Signatures::<T>::contains_key(contract_id, (version, &who)), Error::<T>::AlreadySigned);
            if let Some(deadline) = contract.policy.deadline {
                ensure!(frame_system::Pallet::<T>::block_number() <= deadline, Error::<T>::DeadlinePassed);
            }
            if !contract.policy.allow_parallel {
                for (_, s) in Signatories::<T>::iter_prefix(contract_id) {
                    if s.required && s.order < signatory.order {
                        ensure!(Signatures::<T>::contains_key(contract_id, (version, &s.account)), Error::<T>::SignaturePolicyNotMet);
                    }
                }
            }
            let now = frame_system::Pallet::<T>::block_number();
            Signatures::<T>::insert(contract_id, (version, &who), Signature {
                signer: who.clone(), role: role.clone(), doc_hash, signed_at: now,
            });
            Self::deposit_event(Event::ContractSigned { contract_id, version, signer: who, role, doc_hash });
            Ok(())
        }

        #[pallet::call_index(5)]
        #[pallet::weight(Weight::from_parts(60_000_000, 0))]
        pub fn execute(origin: OriginFor<T>, contract_id: u64) -> DispatchResult {
            let _who = ensure_signed(origin)?;
            let mut contract = Contracts::<T>::get(contract_id).ok_or(Error::<T>::ContractNotFound)?;
            ensure!(contract.status == ContractStatus::Active, Error::<T>::InvalidStatus);
            let version = contract.current_version;
            let cv = ContractVersions::<T>::get(contract_id, version).ok_or(Error::<T>::InvalidVersion)?;

            let mut signers: Vec<T::AccountId> = Vec::new();
            let mut roles: Vec<SignatoryRole> = Vec::new();
            for ((v, signer), sig) in Signatures::<T>::iter_prefix(contract_id) {
                if v == version {
                    signers.push(signer);
                    roles.push(sig.role);
                }
            }
            ensure!(!signers.is_empty(), Error::<T>::NoSignatures);
            ensure!(signers.len() as u8 >= contract.policy.threshold, Error::<T>::SignaturePolicyNotMet);

            for (_, s) in Signatories::<T>::iter_prefix(contract_id) {
                if s.required {
                    ensure!(
                        Signatures::<T>::contains_key(contract_id, (version, &s.account)),
                        Error::<T>::RequiredSignatoryMissing
                    );
                }
            }
            for required in contract.policy.required_roles.iter() {
                ensure!(roles.iter().any(|r| r == required), Error::<T>::SignaturePolicyNotMet);
            }
            if let Some(link) = ContractOrg::<T>::get(contract_id) {
                if link.requires_proposal {
                    let pid = link.proposal_id.ok_or(Error::<T>::InvalidProposalLink)?;
                    ensure!(T::ProposalCheck::passed(pid), Error::<T>::ProposalNotPassed);
                }
            }

            let now = frame_system::Pallet::<T>::block_number();
            let execution_hash = sp_io::hashing::blake2_256(
                &(contract_id, version, cv.doc_hash, signers, roles).encode(),
            );
            contract.status = ContractStatus::Executed;
            contract.executed_at = Some(now);
            contract.execution_hash = execution_hash;
            Contracts::<T>::insert(contract_id, contract);
            let mut updated_cv = cv;
            updated_cv.executed_at = Some(now.saturated_into::<u32>());
            ContractVersions::<T>::insert(contract_id, version, updated_cv);
            Self::deposit_event(Event::ContractExecuted { contract_id, version, execution_hash });
            Ok(())
        }

        #[pallet::call_index(6)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn terminate(origin: OriginFor<T>, contract_id: u64, reason_hash: [u8; 32]) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut contract = Contracts::<T>::get(contract_id).ok_or(Error::<T>::ContractNotFound)?;
            ensure!(contract.creator == who, Error::<T>::NotContractCreator);
            ensure!(contract.status != ContractStatus::Terminated, Error::<T>::InvalidStatus);
            contract.status = ContractStatus::Terminated;
            contract.termination_hash = reason_hash;
            Contracts::<T>::insert(contract_id, contract);
            Self::deposit_event(Event::ContractTerminated { contract_id, termination_hash: reason_hash });
            Ok(())
        }

        #[pallet::call_index(7)]
        #[pallet::weight(Weight::from_parts(25_000_000, 0))]
        pub fn dispute(origin: OriginFor<T>, contract_id: u64, reason_hash: [u8; 32]) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut contract = Contracts::<T>::get(contract_id).ok_or(Error::<T>::ContractNotFound)?;
            ensure!(
                contract.creator == who || Signatories::<T>::contains_key(contract_id, &who),
                Error::<T>::NotSignatory
            );
            ensure!(contract.status == ContractStatus::Active || contract.status == ContractStatus::Executed, Error::<T>::InvalidStatus);
            contract.status = ContractStatus::Disputed;
            Contracts::<T>::insert(contract_id, contract);
            Self::deposit_event(Event::ContractDisputed { contract_id, reason_hash });
            Ok(())
        }

        #[pallet::call_index(9)]
        #[pallet::weight(Weight::from_parts(25_000_000, 0))]
        pub fn link_org(
            origin: OriginFor<T>,
            contract_id: u64,
            org_id: Option<u64>,
            org_kind: pallet_org::OrgKind,
            org_ref: Option<u64>,
            requires_proposal: bool,
            proposal_id: Option<u64>,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let contract = Contracts::<T>::get(contract_id).ok_or(Error::<T>::ContractNotFound)?;
            ensure!(contract.creator == who, Error::<T>::NotContractCreator);
            ensure!(contract.status == ContractStatus::Active, Error::<T>::InvalidStatus);
            if requires_proposal {
                ensure!(proposal_id.is_some(), Error::<T>::InvalidProposalLink);
            }
            ContractOrg::<T>::insert(contract_id, OrgLink {
                org_id, org_kind: org_kind.clone(), org_ref, requires_proposal, proposal_id,
            });
            Self::deposit_event(Event::ContractOrgLinked {
                contract_id, org_id, org_kind, proposal_id,
            });
            Ok(())
        }

        #[pallet::call_index(8)]
        #[pallet::weight(Weight::from_parts(25_000_000, 0))]
        pub fn seal_minute_book(
            origin: OriginFor<T>,
            org_hash: [u8; 32],
            period: u32,
            hash: [u8; 32],
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(hash != [0u8; 32], Error::<T>::EmptyContract);
            ensure!(period > 0, Error::<T>::InvalidPeriod);
            ensure!(!MinuteBooks::<T>::contains_key(org_hash, period), Error::<T>::MinuteBookExists);
            let now = frame_system::Pallet::<T>::block_number();
            MinuteBooks::<T>::insert(org_hash, period, MinuteBook {
                org_hash, period, hash, creator: who, created_at: now,
            });
            Self::deposit_event(Event::MinuteBookSealed { org_hash, period, hash });
            Ok(())
        }
    }
}
