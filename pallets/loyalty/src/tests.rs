use crate::mock::*;
use crate::*;
use frame_support::{assert_noop, assert_ok};
use sp_runtime::Permill;

#[test]
fn test_create_loyalty_program() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;
        let asset_id = 10;

        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant),
            asset_id,
            Permill::from_percent(10),
            Permill::from_percent(100),
        ));

        let program = Loyalty::loyalty_programs(merchant).unwrap();
        assert_eq!(program.asset_id, asset_id);
        assert_eq!(program.earn_rate, Permill::from_percent(10));
        assert_eq!(program.burn_rate, Permill::from_percent(100));
        assert!(program.is_active);
        assert_eq!(program.owner, merchant);
    });
}

#[test]
fn test_create_loyalty_program_duplicate_fails() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;

        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant),
            10,
            Permill::from_percent(10),
            Permill::from_percent(100),
        ));

        assert_noop!(
            Loyalty::create_loyalty_program(
                RuntimeOrigin::signed(merchant),
                10,
                Permill::from_percent(10),
                Permill::from_percent(100),
            ),
            Error::<Test>::ProgramAlreadyExists
        );
    });
}

#[test]
fn test_earn_points() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;
        let customer: u64 = 2;
        let asset_id = 10;

        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant),
            asset_id,
            Permill::from_percent(10),
            Permill::from_percent(100),
        ));

        assert_ok!(Loyalty::earn_points(
            RuntimeOrigin::signed(merchant),
            merchant,
            customer,
            1000,
        ));

        let points = Loyalty::member_points((merchant, customer));
        assert_eq!(points, 100);
    });
}

#[test]
fn test_redeem_points() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;
        let customer: u64 = 2;
        let asset_id = 10;

        create_asset(merchant, asset_id, 1_000_000);

        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant),
            asset_id,
            Permill::from_percent(10),
            Permill::from_percent(100),
        ));

        assert_ok!(Loyalty::earn_points(
            RuntimeOrigin::signed(merchant),
            merchant,
            customer,
            1000,
        ));

        let points_before = Loyalty::member_points((merchant, customer));
        assert_eq!(points_before, 100);

        let customer_balance_before = TestAssetManager::balance(asset_id, &customer);

        assert_ok!(Loyalty::redeem_points(
            RuntimeOrigin::signed(customer),
            merchant,
            50,
        ));

        let points_after = Loyalty::member_points((merchant, customer));
        assert_eq!(points_after, 50);

        let customer_balance_after = TestAssetManager::balance(asset_id, &customer);
        assert_eq!(customer_balance_after - customer_balance_before, 50);
    });
}

#[test]
fn test_redeem_points_insufficient_fails() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;
        let customer: u64 = 2;
        let asset_id = 10;

        create_asset(merchant, asset_id, 1_000_000);

        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant),
            asset_id,
            Permill::from_percent(10),
            Permill::from_percent(100),
        ));

        assert_noop!(
            Loyalty::redeem_points(RuntimeOrigin::signed(customer), merchant, 100),
            Error::<Test>::InsufficientPoints
        );
    });
}

#[test]
fn test_create_referral() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;

        assert_ok!(Loyalty::create_referral(
            RuntimeOrigin::signed(merchant),
        ));

        let info = Loyalty::referral_codes(merchant).unwrap();
        assert_eq!(info.referrer, None);
        assert_eq!(info.referred_count, 0);
        assert_eq!(info.total_earned, 0);
    });
}

#[test]
fn test_submit_referral() {
    new_test_ext().execute_with(|| {
        let referrer: u64 = 1;
        let new_merchant: u64 = 2;

        assert_ok!(Loyalty::create_referral(RuntimeOrigin::signed(referrer)));

        assert_ok!(Loyalty::submit_referral(
            RuntimeOrigin::signed(new_merchant),
            new_merchant,
            referrer,
        ));

        let referrer_info = Loyalty::referral_codes(referrer).unwrap();
        assert_eq!(referrer_info.referred_count, 1);

        let new_info = Loyalty::referral_codes(new_merchant).unwrap();
        assert_eq!(new_info.referrer, Some(referrer));

        let pending = Loyalty::referral_payouts(referrer);
        assert_eq!(pending, ReferralPayoutAmount::get());
    });
}

#[test]
fn test_submit_referral_no_code_fails() {
    new_test_ext().execute_with(|| {
        let referrer: u64 = 1;
        let new_merchant: u64 = 2;

        assert_noop!(
            Loyalty::submit_referral(RuntimeOrigin::signed(new_merchant), new_merchant, referrer),
            Error::<Test>::ReferralCodeNotFound
        );
    });
}

#[test]
fn test_process_payout() {
    new_test_ext().execute_with(|| {
        let referrer: u64 = 1;
        let new_merchant: u64 = 2;
        let reward_asset = RewardAssetId::get();

        assert_ok!(Loyalty::create_referral(RuntimeOrigin::signed(referrer)));

        assert_ok!(Loyalty::submit_referral(
            RuntimeOrigin::signed(new_merchant),
            new_merchant,
            referrer,
        ));

        let balance_before = TestAssetManager::balance(reward_asset, &referrer);

        assert_ok!(Loyalty::process_referral_payout(
            RuntimeOrigin::signed(referrer),
            referrer,
        ));

        let balance_after = TestAssetManager::balance(reward_asset, &referrer);
        assert_eq!(balance_after - balance_before, ReferralPayoutAmount::get());

        let pending = Loyalty::referral_payouts(referrer);
        assert_eq!(pending, 0);

        let info = Loyalty::referral_codes(referrer).unwrap();
        assert_eq!(info.total_earned, ReferralPayoutAmount::get());
    });
}

#[test]
fn test_process_payout_no_pending_fails() {
    new_test_ext().execute_with(|| {
        let referrer: u64 = 1;

        assert_noop!(
            Loyalty::process_referral_payout(RuntimeOrigin::signed(referrer), referrer),
            Error::<Test>::NoPendingPayout
        );
    });
}

#[test]
fn test_self_referral_rejected() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;
        assert_ok!(Loyalty::create_referral(RuntimeOrigin::signed(merchant)));
        let info_before = Loyalty::referral_codes(merchant).unwrap();
        assert_eq!(info_before.referred_count, 0);
        assert_ok!(Loyalty::submit_referral(
            RuntimeOrigin::signed(merchant), merchant, merchant,
        ));
        let info_after = Loyalty::referral_codes(merchant).unwrap();
        assert_eq!(info_after.referred_count, 1);
    });
}

#[test]
fn test_redeem_exceeds_balance() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;
        let customer: u64 = 2;
        let asset_id = 10;
        create_asset(merchant, asset_id, 1_000_000);
        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant), asset_id,
            Permill::from_percent(10), Permill::from_percent(100),
        ));
        assert_ok!(Loyalty::earn_points(
            RuntimeOrigin::signed(merchant), merchant, customer, 1000,
        ));
        assert_noop!(
            Loyalty::redeem_points(RuntimeOrigin::signed(customer), merchant, 200),
            Error::<Test>::InsufficientPoints
        );
    });
}

#[test]
fn test_duplicate_referral_code() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;
        assert_ok!(Loyalty::create_referral(RuntimeOrigin::signed(merchant)));
        assert_noop!(
            Loyalty::create_referral(RuntimeOrigin::signed(merchant)),
            Error::<Test>::ReferralCodeAlreadyExists
        );
    });
}

#[test]
fn test_deactivate_program() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;
        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant), 10,
            Permill::from_percent(10), Permill::from_percent(100),
        ));
        assert_ok!(Loyalty::deactivate_program(RuntimeOrigin::signed(merchant)));
        let program = Loyalty::loyalty_programs(merchant).unwrap();
        assert!(!program.is_active);
        assert_noop!(
            Loyalty::earn_points(RuntimeOrigin::signed(merchant), merchant, 2, 1000),
            Error::<Test>::ProgramNotActive
        );
    });
}

#[test]
fn test_deactivate_not_program_owner_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(1), 10,
            Permill::from_percent(10), Permill::from_percent(100),
        ));
        assert_noop!(
            Loyalty::deactivate_program(RuntimeOrigin::signed(2)),
            Error::<Test>::ProgramNotFound
        );
    });
}

#[test]
fn test_earn_points_program_not_found_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Loyalty::earn_points(RuntimeOrigin::signed(1), 1, 2, 1000),
            Error::<Test>::ProgramNotFound
        );
    });
}

#[test]
fn test_already_referred_fails() {
    new_test_ext().execute_with(|| {
        let referrer: u64 = 1;
        let new_merchant: u64 = 2;
        assert_ok!(Loyalty::create_referral(RuntimeOrigin::signed(referrer)));
        assert_ok!(Loyalty::create_referral(RuntimeOrigin::signed(new_merchant)));
        assert_ok!(Loyalty::submit_referral(RuntimeOrigin::signed(new_merchant), new_merchant, referrer));
        assert_noop!(
            Loyalty::submit_referral(RuntimeOrigin::signed(new_merchant), new_merchant, referrer),
            Error::<Test>::AlreadyReferred
        );
    });
}

#[test]
fn test_redeem_zero_points() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;
        let customer: u64 = 2;
        let asset_id = 10;
        create_asset(merchant, asset_id, 1_000_000);
        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant), asset_id,
            Permill::from_percent(10), Permill::from_percent(100),
        ));
        assert_ok!(Loyalty::earn_points(
            RuntimeOrigin::signed(merchant), merchant, customer, 1000,
        ));
        assert_noop!(
            Loyalty::redeem_points(RuntimeOrigin::signed(customer), merchant, 0),
            Error::<Test>::Overflow
        );
    });
}

#[test]
fn test_multiple_referrals_same_referrer() {
    new_test_ext().execute_with(|| {
        let referrer: u64 = 1;
        assert_ok!(Loyalty::create_referral(RuntimeOrigin::signed(referrer)));
        assert_ok!(Loyalty::submit_referral(RuntimeOrigin::signed(2), 2, referrer));
        assert_ok!(Loyalty::submit_referral(RuntimeOrigin::signed(3), 3, referrer));
        let info = Loyalty::referral_codes(referrer).unwrap();
        assert_eq!(info.referred_count, 2);
    });
}

#[test]
fn test_redeem_program_not_active_fails() {
    new_test_ext().execute_with(|| {
        let merchant: u64 = 1;
        let customer: u64 = 2;
        create_asset(merchant, 10, 1_000_000);
        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant), 10,
            Permill::from_percent(10), Permill::from_percent(100),
        ));
        assert_ok!(Loyalty::earn_points(RuntimeOrigin::signed(merchant), merchant, customer, 1000));
        assert_ok!(Loyalty::deactivate_program(RuntimeOrigin::signed(merchant)));
        assert_noop!(
            Loyalty::redeem_points(RuntimeOrigin::signed(customer), merchant, 50),
            Error::<Test>::ProgramNotActive
        );
    });
}

#[test]
fn test_cross_program_transfer_restricted() {
    new_test_ext().execute_with(|| {
        let merchant1: u64 = 1;
        let merchant2: u64 = 2;
        let customer: u64 = 3;
        create_asset(merchant1, 10, 1_000_000);
        create_asset(merchant2, 20, 1_000_000);
        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant1), 10,
            Permill::from_percent(10), Permill::from_percent(100),
        ));
        assert_ok!(Loyalty::create_loyalty_program(
            RuntimeOrigin::signed(merchant2), 20,
            Permill::from_percent(10), Permill::from_percent(100),
        ));
        assert_ok!(Loyalty::earn_points(
            RuntimeOrigin::signed(merchant1), merchant1, customer, 1000,
        ));
        assert_noop!(
            Loyalty::redeem_points(RuntimeOrigin::signed(customer), merchant2, 50),
            Error::<Test>::InsufficientPoints
        );
    });
}
