//! Runtime enforcement for the sanction registry.
//!
//! Two layers:
//! * `SanctionsCallFilter` blocks asset/account-targeted `balances` and
//!   `assets` calls (destination, asset, lifecycle).
//! * `SanctionsCheck` is a signed extension that blocks a sanctioned signer
//!   from submitting any extrinsic (the call filter cannot see the origin).

use crate::{AccountId, Runtime, RuntimeCall};
use codec::{Decode, DecodeWithMemTracking, Encode};
use frame_support::{dispatch::DispatchInfo, traits::Contains};
use scale_info::TypeInfo;
use sp_runtime::{
    traits::{SignedExtension, StaticLookup},
    transaction_validity::{
        InvalidTransaction, TransactionValidity, TransactionValidityError, ValidTransaction,
    },
    MultiAddress,
};
use sp_std::marker::PhantomData;

type LookupSource = MultiAddress<AccountId, ()>;

fn lookup(who: &LookupSource) -> Option<AccountId> {
    <Runtime as frame_system::Config>::Lookup::lookup(who.clone()).ok()
}

fn account_sanctioned(who: &LookupSource) -> bool {
    lookup(who)
        .map(|account| pallet_sanctions::Pallet::<Runtime>::is_account_sanctioned(&account))
        .unwrap_or(false)
}

fn pair_sanctioned(asset_id: u32, who: &LookupSource) -> bool {
    lookup(who)
        .map(|account| pallet_sanctions::Pallet::<Runtime>::is_sanctioned(asset_id, &account))
        .unwrap_or(false)
}

fn asset_sanctioned(asset_id: u32) -> bool {
    pallet_sanctions::Pallet::<Runtime>::is_asset_sanctioned(asset_id)
}

pub struct SanctionsCallFilter;

impl Contains<RuntimeCall> for SanctionsCallFilter {
    fn contains(call: &RuntimeCall) -> bool {
        match call {
            RuntimeCall::Balances(call) => balances_allowed(call),
            RuntimeCall::Assets(call) => assets_allowed(call),
            _ => true,
        }
    }
}

fn balances_allowed(call: &pallet_balances::Call<Runtime>) -> bool {
    match call {
        pallet_balances::Call::transfer_allow_death { dest, .. } => !account_sanctioned(dest),
        pallet_balances::Call::transfer_keep_alive { dest, .. } => !account_sanctioned(dest),
        pallet_balances::Call::transfer_all { dest, .. } => !account_sanctioned(dest),
        pallet_balances::Call::force_transfer { source, dest, .. } => {
            !account_sanctioned(source) && !account_sanctioned(dest)
        }
        pallet_balances::Call::force_unreserve { who, .. } => !account_sanctioned(who),
        pallet_balances::Call::force_set_balance { who, .. } => !account_sanctioned(who),
        _ => true,
    }
}

fn assets_allowed(call: &pallet_assets::Call<Runtime>) -> bool {
    match call {
        pallet_assets::Call::transfer { id, target, .. } => {
            !pair_sanctioned(id.0, target)
        }
        pallet_assets::Call::transfer_keep_alive { id, target, .. } => {
            !pair_sanctioned(id.0, target)
        }
        pallet_assets::Call::transfer_all { id, dest, .. } => {
            !pair_sanctioned(id.0, dest)
        }
        pallet_assets::Call::force_transfer { id, source, dest, .. } => {
            !pair_sanctioned(id.0, source) && !pair_sanctioned(id.0, dest)
        }
        pallet_assets::Call::mint { id, beneficiary, .. } => {
            !pair_sanctioned(id.0, beneficiary)
        }
        pallet_assets::Call::burn { id, who, .. } => !pair_sanctioned(id.0, who),
        pallet_assets::Call::approve_transfer { id, delegate, .. } => {
            !pair_sanctioned(id.0, delegate)
        }
        pallet_assets::Call::cancel_approval { id, delegate, .. } => {
            !pair_sanctioned(id.0, delegate)
        }
        pallet_assets::Call::force_cancel_approval { id, owner, delegate, .. } => {
            !pair_sanctioned(id.0, owner) && !pair_sanctioned(id.0, delegate)
        }
        pallet_assets::Call::transfer_approved { id, owner, destination, .. } => {
            !pair_sanctioned(id.0, owner) && !pair_sanctioned(id.0, destination)
        }
        pallet_assets::Call::freeze { id, who } | pallet_assets::Call::thaw { id, who } => {
            !pair_sanctioned(id.0, who)
        }
        pallet_assets::Call::freeze_asset { id }
        | pallet_assets::Call::thaw_asset { id }
        | pallet_assets::Call::start_destroy { id }
        | pallet_assets::Call::finish_destroy { id }
        | pallet_assets::Call::clear_metadata { id }
        | pallet_assets::Call::force_clear_metadata { id }
        | pallet_assets::Call::touch { id } => !asset_sanctioned(id.0),
        pallet_assets::Call::destroy_accounts { id, .. }
        | pallet_assets::Call::destroy_approvals { id, .. }
        | pallet_assets::Call::set_team { id, .. }
        | pallet_assets::Call::set_metadata { id, .. }
        | pallet_assets::Call::force_set_metadata { id, .. }
        | pallet_assets::Call::force_asset_status { id, .. }
        | pallet_assets::Call::refund { id, .. }
        | pallet_assets::Call::set_min_balance { id, .. }
        | pallet_assets::Call::set_reserves { id, .. } => !asset_sanctioned(id.0),
        pallet_assets::Call::touch_other { id, who }
        | pallet_assets::Call::refund_other { id, who }
        | pallet_assets::Call::block { id, who } => !pair_sanctioned(id.0, who),
        pallet_assets::Call::transfer_ownership { id, owner } => {
            !asset_sanctioned(id.0) && !account_sanctioned(owner)
        }
        pallet_assets::Call::create { id, admin, .. } => {
            !asset_sanctioned(id.0) && !account_sanctioned(admin)
        }
        pallet_assets::Call::force_create { id, owner, .. } => {
            !asset_sanctioned(id.0) && !account_sanctioned(owner)
        }
        _ => true,
    }
}

/// Blocks a sanctioned signer from submitting any signed extrinsic.
#[derive(Clone, Default, Eq, PartialEq, Encode, Decode, DecodeWithMemTracking, TypeInfo, Debug)]
pub struct SanctionsCheck<T>(PhantomData<T>);

impl SignedExtension for SanctionsCheck<Runtime> {
    type AccountId = AccountId;
    type Call = RuntimeCall;
    type AdditionalSigned = ();
    type Pre = ();
    const IDENTIFIER: &'static str = "SanctionsCheck";

    fn additional_signed(&self) -> Result<Self::AdditionalSigned, TransactionValidityError> {
        Ok(())
    }

    fn validate(
        &self,
        who: &Self::AccountId,
        _call: &Self::Call,
        _info: &DispatchInfo,
        _len: usize,
    ) -> TransactionValidity {
        if pallet_sanctions::Pallet::<Runtime>::is_account_sanctioned(who) {
            return Err(TransactionValidityError::Invalid(InvalidTransaction::Custom(1)));
        }
        Ok(ValidTransaction::default())
    }

    fn pre_dispatch(
        self,
        who: &Self::AccountId,
        _call: &Self::Call,
        _info: &DispatchInfo,
        _len: usize,
    ) -> Result<(), TransactionValidityError> {
        if pallet_sanctions::Pallet::<Runtime>::is_account_sanctioned(who) {
            Err(TransactionValidityError::Invalid(InvalidTransaction::Custom(1)))
        } else {
            Ok(())
        }
    }
}
