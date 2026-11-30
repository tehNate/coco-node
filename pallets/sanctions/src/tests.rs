use crate::mock::*;
use crate::pallet::*;
use frame_support::{assert_noop, assert_ok};

fn account(who: u64) -> SanctionTarget<Test> {
    SanctionTarget::Account(who)
}
fn asset(id: u32) -> SanctionTarget<Test> {
    SanctionTarget::Asset(id)
}
fn issuer(who: u64) -> SanctionTarget<Test> {
    SanctionTarget::Issuer(who)
}
fn jurisdiction(hash: [u8; 32]) -> SanctionTarget<Test> {
    SanctionTarget::Jurisdiction(hash)
}

#[test]
fn account_sanction_blocks_every_asset() {
    new_test_ext().execute_with(|| {
        assert_ok!(Sanctions::sanction(
            RuntimeOrigin::root(),
            account(alice()),
            [1u8; 32]
        ));
        assert!(Sanctions::is_account_sanctioned(&alice()));
        assert!(Sanctions::is_sanctioned(1, &alice()));
        assert!(Sanctions::is_sanctioned(99, &alice()));
        assert!(!Sanctions::is_sanctioned(1, &bob()));

        assert_ok!(Sanctions::unsanction(
            RuntimeOrigin::root(),
            account(alice())
        ));
        assert!(!Sanctions::is_sanctioned(1, &alice()));
    });
}

#[test]
fn asset_sanction_freezes_and_blocks() {
    new_test_ext().execute_with(|| {
        assert_ok!(Sanctions::sanction(
            RuntimeOrigin::root(),
            asset(7),
            [1u8; 32]
        ));
        assert!(is_frozen_asset(7));
        assert!(Sanctions::is_asset_sanctioned(7));
        assert!(Sanctions::is_sanctioned(7, &bob()));
        assert!(!Sanctions::is_sanctioned(8, &bob()));

        assert_ok!(Sanctions::unsanction(RuntimeOrigin::root(), asset(7)));
        assert!(!is_frozen_asset(7));
        assert!(!Sanctions::is_asset_sanctioned(7));
    });
}

#[test]
fn issuer_sanction_propagates_to_assets() {
    new_test_ext().execute_with(|| {
        set_issuer(7, alice());
        assert_ok!(Sanctions::sanction(
            RuntimeOrigin::root(),
            issuer(alice()),
            [1u8; 32]
        ));
        assert!(Sanctions::is_issuer_sanctioned(&alice()));
        assert!(Sanctions::is_asset_sanctioned(7));
        assert!(Sanctions::is_sanctioned(7, &bob()));
        assert!(!Sanctions::is_asset_sanctioned(8));
    });
}

#[test]
fn jurisdiction_sanction_propagates_to_accounts_and_assets() {
    new_test_ext().execute_with(|| {
        let hash = [9u8; 32];
        assert_ok!(Sanctions::set_account_jurisdiction(
            RuntimeOrigin::root(),
            alice(),
            hash
        ));
        assert_ok!(Sanctions::set_asset_jurisdiction(
            RuntimeOrigin::root(),
            7,
            hash
        ));
        assert_ok!(Sanctions::sanction(
            RuntimeOrigin::root(),
            jurisdiction(hash),
            [1u8; 32]
        ));
        assert!(Sanctions::is_account_sanctioned(&alice()));
        assert!(Sanctions::is_asset_sanctioned(7));
        assert!(Sanctions::is_sanctioned(7, &alice()));
        assert!(!Sanctions::is_account_sanctioned(&bob()));
    });
}

#[test]
fn account_asset_pair_freezes_one_account_one_asset() {
    new_test_ext().execute_with(|| {
        assert_ok!(Sanctions::sanction(
            RuntimeOrigin::root(),
            SanctionTarget::AccountAsset(alice(), 7),
            [1u8; 32]
        ));
        assert!(is_frozen_account(7, alice()));
        assert!(Sanctions::is_sanctioned(7, &alice()));
        assert!(!Sanctions::is_sanctioned(8, &alice()));
        assert!(!Sanctions::is_sanctioned(7, &bob()));
    });
}

#[test]
fn committee_two_of_three_executes() {
    new_test_ext().execute_with(|| {
        assert_ok!(Sanctions::set_committee(
            RuntimeOrigin::root(),
            vec![alice(), bob(), charlie()],
            2
        ));
        assert_ok!(Sanctions::propose(
            RuntimeOrigin::signed(alice()),
            CommitteeAction::Sanction(account(bob()), [1u8; 32])
        ));
        assert!(!Sanctions::is_account_sanctioned(&bob()));
        assert_ok!(Sanctions::approve(RuntimeOrigin::signed(bob()), 0));
        assert!(Sanctions::is_account_sanctioned(&bob()));
        let proposal = CommitteeProposals::<Test>::get(0).unwrap();
        assert!(proposal.executed);
    });
}

#[test]
fn committee_rejects_non_members_and_early_execute() {
    new_test_ext().execute_with(|| {
        assert_ok!(Sanctions::set_committee(
            RuntimeOrigin::root(),
            vec![alice(), bob(), charlie()],
            2
        ));
        assert_noop!(
            Sanctions::propose(
                RuntimeOrigin::signed(dave()),
                CommitteeAction::Sanction(account(dave()), [1u8; 32])
            ),
            Error::<Test>::NotCommitteeMember
        );
        assert_ok!(Sanctions::propose(
            RuntimeOrigin::signed(alice()),
            CommitteeAction::Sanction(account(bob()), [1u8; 32])
        ));
        assert_noop!(
            Sanctions::execute(RuntimeOrigin::signed(charlie()), 0),
            Error::<Test>::ThresholdNotMet
        );
    });
}

#[test]
fn root_can_seize_native_and_assets() {
    new_test_ext().execute_with(|| {
        assert_ok!(Sanctions::sanction(
            RuntimeOrigin::root(),
            account(alice()),
            [1u8; 32]
        ));
        assert_ok!(Sanctions::sanction(
            RuntimeOrigin::root(),
            asset(7),
            [1u8; 32]
        ));
        assert_ok!(Sanctions::set_confiscation_account(
            RuntimeOrigin::root(),
            bob()
        ));
        assert_ok!(Sanctions::seize_native(
            RuntimeOrigin::root(),
            alice(),
            100,
            [2u8; 32]
        ));
        assert_eq!(seized_native(), vec![(alice(), bob(), 100)]);
        assert_ok!(Sanctions::seize_asset(
            RuntimeOrigin::root(),
            7,
            alice(),
            50,
            [3u8; 32]
        ));
        assert_eq!(seized_assets(), vec![(7, alice(), bob(), 50)]);
    });
}

#[test]
fn zero_reason_and_non_root_are_rejected() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Sanctions::sanction(RuntimeOrigin::root(), asset(7), [0u8; 32]),
            Error::<Test>::ZeroReason
        );
        assert_noop!(
            Sanctions::sanction(RuntimeOrigin::signed(alice()), asset(7), [1u8; 32]),
            sp_runtime::DispatchError::BadOrigin
        );
        assert_noop!(
            Sanctions::set_committee(RuntimeOrigin::signed(alice()), vec![alice()], 1),
            sp_runtime::DispatchError::BadOrigin
        );
    });
}
