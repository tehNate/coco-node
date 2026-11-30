use crate::mock::*;
use crate::*;
use frame_support::{assert_noop, assert_ok};
use sp_runtime::Permill;

fn setup_pool_with_liquidity() {
    create_asset(1, 1, 1_000_000);
    create_asset(1, 2, 1_000_000);
    assert_ok!(Swap::create_pool(RuntimeOrigin::signed(1), 1, 2, Permill::from_percent(1)));
    assert_ok!(Swap::add_liquidity(RuntimeOrigin::signed(1), 0, 100_000, 100_000, 1, 1));
}

#[test]
fn test_create_pool() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);

        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice),
            1, 2,
            Permill::from_percent(1),
        ));

        let pool = Swap::pools(0).unwrap();
        assert_eq!(pool.asset_0, 1);
        assert_eq!(pool.asset_1, 2);
        assert_eq!(pool.swap_fee, Permill::from_percent(1));
        assert!(pool.is_active);
        assert_eq!(Swap::pool_count(), 1);
    });
}

#[test]
fn test_create_pool_same_asset_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Swap::create_pool(RuntimeOrigin::signed(1), 1, 1, Permill::from_percent(1)),
            Error::<Test>::SameAsset
        );
    });
}

#[test]
fn test_add_liquidity() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);

        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2, Permill::from_percent(1),
        ));

        assert_ok!(Swap::add_liquidity(
            RuntimeOrigin::signed(alice), 0, 50_000, 50_000, 1, 1,
        ));

        let pool = Swap::pools(0).unwrap();
        assert_eq!(pool.reserve_0, 50_000);
        assert_eq!(pool.reserve_1, 50_000);
    });
}

#[test]
fn test_remove_liquidity() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);

        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2, Permill::from_percent(1),
        ));

        assert_ok!(Swap::add_liquidity(
            RuntimeOrigin::signed(alice), 0, 50_000, 50_000, 1, 1,
        ));

        let position = Swap::liquidity_positions((alice, 0)).unwrap();
        assert!(position.lp_balance > 0);

        assert_ok!(Swap::remove_liquidity(
            RuntimeOrigin::signed(alice), 0, 10_000, 1, 1,
        ));

        let pool = Swap::pools(0).unwrap();
        assert!(pool.reserve_0 < 50_000);
    });
}

#[test]
fn test_swap_exact_input() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        let bob: u64 = 2;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);
        create_asset(bob, 1, 10_000);

        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2, Permill::from_percent(1),
        ));

        assert_ok!(Swap::add_liquidity(
            RuntimeOrigin::signed(alice), 0, 100_000, 100_000, 1, 1,
        ));

        let bob_balance_before = TestAssetManager::balance(2, &bob);
        assert_ok!(Swap::swap_exact_input(
            RuntimeOrigin::signed(bob), 0, 1, 1_000, 1,
        ));
        let bob_balance_after = TestAssetManager::balance(2, &bob);
        assert!(bob_balance_after > bob_balance_before);
    });
}

#[test]
fn test_swap_insufficient_liquidity() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);

        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2, Permill::from_percent(1),
        ));

        assert_noop!(
            Swap::swap_exact_input(RuntimeOrigin::signed(alice), 0, 1, 100, 1),
            Error::<Test>::InsufficientLiquidity
        );
    });
}

#[test]
fn test_swap_wrong_asset() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);
        create_asset(alice, 3, 1_000_000);

        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2, Permill::from_percent(1),
        ));

        assert_noop!(
            Swap::swap_exact_input(RuntimeOrigin::signed(alice), 0, 3, 100, 1),
            Error::<Test>::AssetNotInPool
        );
    });
}

#[test]
fn test_deactivate_pool() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);

        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2, Permill::from_percent(1),
        ));

        assert_ok!(Swap::deactivate_pool(RuntimeOrigin::root(), 0));

        let pool = Swap::pools(0).unwrap();
        assert!(!pool.is_active);

        assert_noop!(
            Swap::add_liquidity(RuntimeOrigin::signed(alice), 0, 100, 100, 1, 1),
            Error::<Test>::PoolNotActive
        );
    });
}

#[test]
fn test_pool_zero_fee() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);
        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2,
            Permill::from_percent(0),
        ));
        let pool = Swap::pools(0).unwrap();
        assert_eq!(pool.swap_fee, Permill::from_percent(0));
    });
}

#[test]
fn test_remove_liquidity_exceeds_owned() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);
        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2, Permill::from_percent(1),
        ));
        assert_ok!(Swap::add_liquidity(
            RuntimeOrigin::signed(alice), 0, 50_000, 50_000, 1, 1,
        ));
        assert_noop!(
            Swap::remove_liquidity(RuntimeOrigin::signed(alice), 0, 1_000_000, 1, 1),
            sp_runtime::DispatchError::Other("insufficient balance")
        );
    });
}

#[test]
fn test_swap_same_asset() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        let bob: u64 = 2;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);
        create_asset(bob, 1, 10_000);
        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2, Permill::from_percent(1),
        ));
        assert_ok!(Swap::add_liquidity(
            RuntimeOrigin::signed(alice), 0, 100_000, 100_000, 1, 1,
        ));
        assert_ok!(Swap::swap_exact_input(
            RuntimeOrigin::signed(bob), 0, 1, 1_000, 1,
        ));
        let bob_balance = TestAssetManager::balance(2, &bob);
        assert!(bob_balance > 0);
    });
}

#[test]
fn test_swap_price_impact() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);
        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2, Permill::from_percent(0),
        ));
        assert_ok!(Swap::add_liquidity(
            RuntimeOrigin::signed(alice), 0, 100_000, 100_000, 1, 1,
        ));
        let bob: u64 = 2;
        create_asset(bob, 1, 100_000);
        assert_ok!(Swap::swap_exact_input(
            RuntimeOrigin::signed(bob), 0, 1, 50_000, 1,
        ));
        let pool = Swap::pools(0).unwrap();
        assert!(pool.reserve_0 > 100_000);
        assert!(pool.reserve_1 < 100_000);
    });
}

#[test]
fn test_swap_exact_output_success() {
    new_test_ext().execute_with(|| {
        let bob: u64 = 2;
        create_asset(bob, 1, 10_000);
        setup_pool_with_liquidity();
        let bob_before = TestAssetManager::balance(2, &bob);
        assert_ok!(Swap::swap_exact_output(
            RuntimeOrigin::signed(bob), 0, 2, 500, 10_000,
        ));
        let bob_after = TestAssetManager::balance(2, &bob);
        assert_eq!(bob_after, bob_before + 500);
    });
}

#[test]
fn test_swap_exact_output_exceeds_max_fails() {
    new_test_ext().execute_with(|| {
        create_asset(2, 1, 10_000);
        setup_pool_with_liquidity();
        assert_noop!(
            Swap::swap_exact_output(RuntimeOrigin::signed(2), 0, 2, 500, 1),
            Error::<Test>::InsufficientOutputAmount,
        );
    });
}

#[test]
fn test_add_liquidity_existing_pool_with_ratio() {
    new_test_ext().execute_with(|| {
        setup_pool_with_liquidity();
        assert_ok!(Swap::add_liquidity(
            RuntimeOrigin::signed(1), 0, 50_000, 50_000, 1, 1,
        ));
        let pool = Swap::pools(0).unwrap();
        assert_eq!(pool.reserve_0, 150_000);
        assert_eq!(pool.reserve_1, 150_000);
    });
}

#[test]
fn test_remove_liquidity_no_position_fails() {
    new_test_ext().execute_with(|| {
        setup_pool_with_liquidity();
        assert_noop!(
            Swap::remove_liquidity(RuntimeOrigin::signed(2), 0, 100, 1, 1),
            sp_runtime::DispatchError::Other("insufficient balance"),
        );
    });
}

#[test]
fn test_create_pool_invalid_fee_fails() {
    new_test_ext().execute_with(|| {
        create_asset(1, 1, 1_000_000);
        create_asset(1, 2, 1_000_000);
        assert_noop!(
            Swap::create_pool(RuntimeOrigin::signed(1), 1, 2, Permill::from_percent(50)),
            Error::<Test>::InvalidSwapFee,
        );
    });
}

#[test]
fn test_swap_exact_input_min_amount_out_fails() {
    new_test_ext().execute_with(|| {
        setup_pool_with_liquidity();
        create_asset(2, 1, 10_000);
        assert_noop!(
            Swap::swap_exact_input(RuntimeOrigin::signed(2), 0, 1, 1_000, 1_000_000),
            Error::<Test>::InsufficientOutputAmount,
        );
    });
}

#[test]
fn test_bridged_asset_pool_rejected() {
    new_test_ext().execute_with(|| {
        create_asset(1, 1, 1_000_000);
        create_asset(1, 2, 1_000_000);
        set_bridged(2, true);
        assert_noop!(
            Swap::create_pool(RuntimeOrigin::signed(1), 1, 2, Permill::from_percent(1)),
            Error::<Test>::BridgedAssetNotAllowed,
        );
    });
}



#[test]
fn swap_protocol_fee_goes_to_taxes() {
    new_test_ext().execute_with(|| {
        let alice: u64 = 1;
        let bob: u64 = 2;
        let taxes: u64 = 3;
        create_asset(alice, 1, 1_000_000);
        create_asset(alice, 2, 1_000_000);
        create_asset(bob, 1, 10_000);
        assert_ok!(Swap::set_protocol_fee(
            RuntimeOrigin::root(),
            Permill::from_percent(1),
            Some(taxes),
        ));
        assert_ok!(Swap::create_pool(
            RuntimeOrigin::signed(alice), 1, 2, Permill::from_percent(1),
        ));
        assert_ok!(Swap::add_liquidity(
            RuntimeOrigin::signed(alice), 0, 100_000, 100_000, 1, 1,
        ));
        let before = balance_of(1, bob);
        assert_ok!(Swap::swap_exact_input(
            RuntimeOrigin::signed(bob), 0, 1, 1_000, 1,
        ));
        assert_eq!(balance_of(1, bob), before - 1_000 - 10);
        assert_eq!(balance_of(1, taxes), 10);
    });
}

#[test]
fn swap_protocol_fee_requires_account() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Swap::set_protocol_fee(
                RuntimeOrigin::root(),
                Permill::from_percent(1),
                None,
            ),
            Error::<Test>::FeeAccountNotSet
        );
    });
}
