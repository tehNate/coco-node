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

pub const MAX_REQUIRED_ROLES: u32 = 8;

pub type RolesVec = BoundedVec<OrgRole, ConstU32<MAX_REQUIRED_ROLES>>;

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum OrgKind {
    Company,
    Coop,
    HOA,
    Union,
    DAO,
    FamilyOffice,
    Other,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum OrgRole {
    Owner,
    Admin,
    Board,
    CEO,
    CFO,
    Secretary,
    Shareholder,
    Member,
    Counsel,
    Witness,
    Auditor,
    Other,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct OrgPolicy {
    pub threshold: u8,
    pub required_roles: RolesVec,
    pub allow_parallel: bool,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct Organization<AccountId, BlockNumber>
where
    AccountId: MaxEncodedLen,
    BlockNumber: MaxEncodedLen,
{
    pub id: u64,
    pub admin: AccountId,
    pub kind: OrgKind,
    pub name_hash: [u8; 32],
    pub jurisdiction_hash: [u8; 32],
    pub policy: OrgPolicy,
    pub created_at: BlockNumber,
    pub active: bool,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct OrgMember<AccountId>
where
    AccountId: MaxEncodedLen,
{
    pub account: AccountId,
    pub role: OrgRole,
    pub authority_hash: [u8; 32],
    pub active: bool,
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;

    #[pallet::config]
    pub trait Config: frame_system::Config<RuntimeEvent: From<Event<Self>>> {}

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    #[pallet::getter(fn org_count)]
    pub type OrgCount<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn organizations)]
    pub type Organizations<T: Config> = StorageMap<
        _, Blake2_128Concat, u64, Organization<T::AccountId, BlockNumberFor<T>>, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn members)]
    pub type Members<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, T::AccountId,
        OrgMember<T::AccountId>, OptionQuery,
    >;

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        OrgCreated { org_id: u64, admin: T::AccountId, kind: OrgKind },
        MemberAdded { org_id: u64, member: T::AccountId, role: OrgRole },
        MemberRemoved { org_id: u64, member: T::AccountId },
        PolicySet { org_id: u64, threshold: u8 },
        AdminChanged { org_id: u64, admin: T::AccountId },
    }

    #[pallet::error]
    pub enum Error<T> {
        OrgNotFound,
        NotOrgAdmin,
        AlreadyMember,
        MemberNotFound,
        CannotRemoveAdmin,
        InvalidThreshold,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        #[pallet::call_index(0)]
        #[pallet::weight(Weight::from_parts(40_000_000, 0))]
        pub fn create_org(
            origin: OriginFor<T>,
            kind: OrgKind,
            name_hash: [u8; 32],
            jurisdiction_hash: [u8; 32],
            policy: OrgPolicy,
        ) -> DispatchResult {
            let admin = ensure_signed(origin)?;
            ensure!(policy.threshold > 0, Error::<T>::InvalidThreshold);
            let id = OrgCount::<T>::get();
            let now = frame_system::Pallet::<T>::block_number();
            let org = Organization {
                id, admin: admin.clone(), kind: kind.clone(), name_hash, jurisdiction_hash,
                policy: policy.clone(), created_at: now, active: true,
            };
            Organizations::<T>::insert(id, org);
            Members::<T>::insert(id, &admin, OrgMember {
                account: admin.clone(), role: OrgRole::Owner, authority_hash: [0u8; 32], active: true,
            });
            OrgCount::<T>::put(id.saturating_add(1));
            Self::deposit_event(Event::OrgCreated { org_id: id, admin, kind });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(Weight::from_parts(25_000_000, 0))]
        pub fn add_member(
            origin: OriginFor<T>,
            org_id: u64,
            account: T::AccountId,
            role: OrgRole,
            authority_hash: [u8; 32],
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let org = Organizations::<T>::get(org_id).ok_or(Error::<T>::OrgNotFound)?;
            ensure!(org.admin == who, Error::<T>::NotOrgAdmin);
            ensure!(!Members::<T>::contains_key(org_id, &account), Error::<T>::AlreadyMember);
            Members::<T>::insert(org_id, &account, OrgMember {
                account: account.clone(), role: role.clone(), authority_hash, active: true,
            });
            Self::deposit_event(Event::MemberAdded { org_id, member: account, role });
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn remove_member(origin: OriginFor<T>, org_id: u64, account: T::AccountId) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let org = Organizations::<T>::get(org_id).ok_or(Error::<T>::OrgNotFound)?;
            ensure!(org.admin == who, Error::<T>::NotOrgAdmin);
            ensure!(org.admin != account, Error::<T>::CannotRemoveAdmin);
            ensure!(Members::<T>::contains_key(org_id, &account), Error::<T>::MemberNotFound);
            Members::<T>::remove(org_id, &account);
            Self::deposit_event(Event::MemberRemoved { org_id, member: account });
            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn set_policy(origin: OriginFor<T>, org_id: u64, policy: OrgPolicy) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut org = Organizations::<T>::get(org_id).ok_or(Error::<T>::OrgNotFound)?;
            ensure!(org.admin == who, Error::<T>::NotOrgAdmin);
            ensure!(policy.threshold > 0, Error::<T>::InvalidThreshold);
            org.policy = policy;
            let threshold = org.policy.threshold;
            Organizations::<T>::insert(org_id, org);
            Self::deposit_event(Event::PolicySet { org_id, threshold });
            Ok(())
        }

        #[pallet::call_index(4)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn set_admin(origin: OriginFor<T>, org_id: u64, new_admin: T::AccountId) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut org = Organizations::<T>::get(org_id).ok_or(Error::<T>::OrgNotFound)?;
            ensure!(org.admin == who, Error::<T>::NotOrgAdmin);
            org.admin = new_admin.clone();
            Organizations::<T>::insert(org_id, org);
            if !Members::<T>::contains_key(org_id, &new_admin) {
                Members::<T>::insert(org_id, &new_admin, OrgMember {
                    account: new_admin.clone(), role: OrgRole::Owner, authority_hash: [0u8; 32], active: true,
                });
            }
            Self::deposit_event(Event::AdminChanged { org_id, admin: new_admin });
            Ok(())
        }
    }
}
