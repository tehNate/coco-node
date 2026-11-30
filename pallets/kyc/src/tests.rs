use crate::mock::*;
use crate::*;
use frame_support::{assert_noop, assert_ok};

fn setup_provider() {
    assert_ok!(Kyc::add_kyc_provider(RuntimeOrigin::root(), 1));
}

#[test]
fn test_kyc_approval_rejection_flow() {
    new_test_ext().execute_with(|| {
        setup_provider();
        assert!(Kyc::is_kyc_provider(&1));
        assert_ok!(Kyc::approve_address(RuntimeOrigin::signed(1), 2, None));
        assert!(Kyc::is_kyc_approved(&2));
        assert_ok!(Kyc::revoke_approval(RuntimeOrigin::signed(1), 2));
        assert!(!Kyc::is_kyc_approved(&2));
    });
}

#[test]
fn test_kyc_approval_expiry() {
    new_test_ext().execute_with(|| {
        System::set_block_number(100);
        setup_provider();
        assert_ok!(Kyc::approve_address(RuntimeOrigin::signed(1), 2, Some(200)));
        assert!(Kyc::is_kyc_approved(&2));
        System::set_block_number(201);
        assert!(!Kyc::is_kyc_approved(&2));
    });
}

#[test]
fn test_add_provider_duplicate_fails() {
    new_test_ext().execute_with(|| {
        setup_provider();
        assert_noop!(Kyc::add_kyc_provider(RuntimeOrigin::root(), 1), Error::<Test>::AlreadyProvider);
    });
}

#[test]
fn test_remove_provider_success() {
    new_test_ext().execute_with(|| {
        setup_provider();
        assert_ok!(Kyc::remove_kyc_provider(RuntimeOrigin::root(), 1));
        assert!(!Kyc::is_kyc_provider(&1));
    });
}

#[test]
fn test_remove_provider_not_found_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(Kyc::remove_kyc_provider(RuntimeOrigin::root(), 99), Error::<Test>::NotProvider);
    });
}

#[test]
fn test_deactivate_activate_provider_cycle() {
    new_test_ext().execute_with(|| {
        setup_provider();
        assert_ok!(Kyc::deactivate_provider(RuntimeOrigin::root(), 1));
        assert_noop!(Kyc::approve_address(RuntimeOrigin::signed(1), 2, None), Error::<Test>::NotAuthorized);
        assert_ok!(Kyc::activate_provider(RuntimeOrigin::root(), 1));
        assert_ok!(Kyc::approve_address(RuntimeOrigin::signed(1), 2, None));
        assert!(Kyc::is_kyc_approved(&2));
    });
}

#[test]
fn test_approve_twice_renews() {
    new_test_ext().execute_with(|| {
        setup_provider();
        assert_ok!(Kyc::approve_address(RuntimeOrigin::signed(1), 2, None));
        assert_ok!(Kyc::approve_address(RuntimeOrigin::signed(1), 2, None));
        assert!(Kyc::is_kyc_approved(&2));
    });
}

#[test]
fn test_revoke_nonexistent_fails() {
    new_test_ext().execute_with(|| {
        setup_provider();
        assert_noop!(Kyc::revoke_approval(RuntimeOrigin::signed(1), 99), Error::<Test>::NotApproved);
    });
}

#[test]
fn test_approve_address_invalid_expiry_fails() {
    new_test_ext().execute_with(|| {
        System::set_block_number(100);
        setup_provider();
        assert_noop!(Kyc::approve_address(RuntimeOrigin::signed(1), 2, Some(50)), Error::<Test>::InvalidExpiry);
    });
}

#[test]
fn test_approve_not_kyc_provider_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(Kyc::approve_address(RuntimeOrigin::signed(99), 2, None), Error::<Test>::NotProvider);
    });
}

#[test]
fn test_too_many_providers_fails() {
    new_test_ext().execute_with(|| {
        for i in 1..=10 {
            assert_ok!(Kyc::add_kyc_provider(RuntimeOrigin::root(), i));
        }
        assert_noop!(Kyc::add_kyc_provider(RuntimeOrigin::root(), 11), Error::<Test>::TooManyProviders);
    });
}

#[test]
fn test_get_all_approved_addresses() {
    new_test_ext().execute_with(|| {
        setup_provider();
        assert_ok!(Kyc::approve_address(RuntimeOrigin::signed(1), 2, None));
        assert_ok!(Kyc::approve_address(RuntimeOrigin::signed(1), 3, None));
        let approved = ApprovedAddresses::<Test>::get();
        assert_eq!(approved.len(), 2);
    });
}
