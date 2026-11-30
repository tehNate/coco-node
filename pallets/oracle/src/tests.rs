use crate::mock::*;
use crate::*;
use frame_support::{assert_noop, assert_ok};
use sp_runtime::FixedU128;

fn set_usd_eur_rate() {
    assert_ok!(Oracle::set_rate(RuntimeOrigin::root(), 1, 2, FixedU128::from_float(1.08), 8));
}

#[test]
fn test_set_rate() {
    new_test_ext().execute_with(|| {
        set_usd_eur_rate();
        let info = Oracle::get_rate(1, 2).unwrap();
        assert_eq!(info.rate, FixedU128::from_float(1.08));
        assert_eq!(info.decimals, 8);
    });
}

#[test]
fn test_set_rate_same_currency_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Oracle::set_rate(RuntimeOrigin::root(), 1, 1, FixedU128::from_float(1.0), 8),
            Error::<Test>::SameCurrency
        );
    });
}

#[test]
fn test_set_rate_zero_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Oracle::set_rate(RuntimeOrigin::root(), 1, 2, FixedU128::from(0), 8),
            Error::<Test>::InvalidRate
        );
    });
}

#[test]
fn test_set_rate_non_root_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Oracle::set_rate(RuntimeOrigin::signed(1), 1, 2, FixedU128::from_float(1.08), 8),
            sp_runtime::DispatchError::BadOrigin
        );
    });
}

#[test]
fn test_add_remove_oracle() {
    new_test_ext().execute_with(|| {
        assert_ok!(Oracle::add_oracle(RuntimeOrigin::root(), 42));
        let oracles = Oracle::oracles();
        assert!(oracles.contains(&42));
        assert_ok!(Oracle::remove_oracle(RuntimeOrigin::root(), 42));
        let oracles = Oracle::oracles();
        assert!(!oracles.contains(&42));
    });
}

#[test]
fn test_convert_amount() {
    new_test_ext().execute_with(|| {
        set_usd_eur_rate();
        let result = Oracle::convert_amount(100_000_000, 1, 2).unwrap();
        assert!(result > 100_000_000);
    });
}

#[test]
fn test_convert_same_currency() {
    new_test_ext().execute_with(|| {
        let result = Oracle::convert_amount(100_000, 1, 1).unwrap();
        assert_eq!(result, 100_000);
    });
}

#[test]
fn test_set_rate_inverted_pair() {
    new_test_ext().execute_with(|| {
        assert_ok!(Oracle::set_rate(RuntimeOrigin::root(), 2, 1, FixedU128::from_float(0.9259), 8));
        let info = Oracle::get_rate(2, 1).unwrap();
        assert_eq!(info.rate, FixedU128::from_float(0.9259));
    });
}

#[test]
fn test_set_rate_zero_decimals() {
    new_test_ext().execute_with(|| {
        assert_ok!(Oracle::set_rate(RuntimeOrigin::root(), 1, 2, FixedU128::from_float(1.0), 0));
        let info = Oracle::get_rate(1, 2).unwrap();
        assert_eq!(info.decimals, 0);
    });
}

#[test]
fn test_convert_zero_amount() {
    new_test_ext().execute_with(|| {
        set_usd_eur_rate();
        let result = Oracle::convert_amount(0, 1, 2).unwrap();
        assert_eq!(result, 0);
    });
}

#[test]
fn test_stale_rate_query_error() {
    new_test_ext().execute_with(|| {
        set_usd_eur_rate();
        System::set_block_number(1000);
        let result = Oracle::get_rate(1, 2);
        assert!(result.is_none());
    });
}

#[test]
fn test_add_oracle_duplicate_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Oracle::add_oracle(RuntimeOrigin::root(), 42));
        assert_noop!(Oracle::add_oracle(RuntimeOrigin::root(), 42), Error::<Test>::OracleAlreadyExists);
    });
}

#[test]
fn test_remove_oracle_not_found_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(Oracle::remove_oracle(RuntimeOrigin::root(), 99), Error::<Test>::OracleNotFound);
    });
}

#[test]
fn test_set_rate_update_existing() {
    new_test_ext().execute_with(|| {
        set_usd_eur_rate();
        assert_ok!(Oracle::set_rate(RuntimeOrigin::root(), 1, 2, FixedU128::from_float(1.10), 8));
        let info = Oracle::get_rate(1, 2).unwrap();
        assert_eq!(info.rate, FixedU128::from_float(1.10));
    });
}

#[test]
fn test_convert_amount_no_rate_fails() {
    new_test_ext().execute_with(|| {
        let result = Oracle::convert_amount(100, 1, 99);
        assert!(result.is_none());
    });
}

#[test]
fn test_convert_amount_different_decimals() {
    new_test_ext().execute_with(|| {
        assert_ok!(Oracle::set_rate(RuntimeOrigin::root(), 1, 2, FixedU128::from_float(1.0), 4));
        let result = Oracle::convert_amount(1_000_000, 1, 2).unwrap();
        assert_eq!(result, 1_000_000);
    });
}

#[test]
fn test_multiple_oracles_add_remove() {
    new_test_ext().execute_with(|| {
        assert_ok!(Oracle::add_oracle(RuntimeOrigin::root(), 1));
        assert_ok!(Oracle::add_oracle(RuntimeOrigin::root(), 2));
        assert_ok!(Oracle::add_oracle(RuntimeOrigin::root(), 3));
        assert_eq!(Oracle::oracles().len(), 3);
        assert_ok!(Oracle::remove_oracle(RuntimeOrigin::root(), 2));
        assert_eq!(Oracle::oracles().len(), 2);
        assert!(Oracle::oracles().contains(&1));
        assert!(!Oracle::oracles().contains(&2));
        assert!(Oracle::oracles().contains(&3));
    });
}

#[test]
fn test_stale_rate_at_exact_expiry() {
    new_test_ext().execute_with(|| {
        set_usd_eur_rate();
        let expiry: u32 = <Test as Config>::RateExpiryBlocks::get();
        System::set_block_number(1 + expiry as u64);
        let result = Oracle::get_rate(1, 2);
        assert!(result.is_some());
        System::set_block_number(2 + expiry as u64);
        let result = Oracle::get_rate(1, 2);
        assert!(result.is_none());
    });
}
