use crate::pallet::*;
use crate::mock::*;
use frame_support::{assert_noop, assert_ok};

// ============================================================================
// PAYG TESTS (TODO-MF-001)
// ============================================================================

#[test]
fn test_create_payg_plan_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_payg_plan(
            RuntimeOrigin::signed(alice()),
            0,
            100_000,
            14400, // ~1 day in blocks
        ));
        assert!(PaygPlans::<Test>::contains_key(&0));
    });
}

#[test]
fn test_create_payg_plan_duplicate() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_payg_plan(
            RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
        ));
        assert_noop!(
            MicroFinance::create_payg_plan(
                RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
            ),
            Error::<Test>::PaygPlanAlreadyExists
        );
    });
}

#[test]
fn test_payg_make_payment() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_payg_plan(
            RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
        ));
        assert_ok!(MicroFinance::payg_make_payment(
            RuntimeOrigin::signed(bob()), 0,
        ));
        // Check payment history
        let history = PaygPaymentHistory::<Test>::get(&0);
        assert_eq!(history.len(), 1);
    });
}

#[test]
fn test_payg_expire_and_lock() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_payg_plan(
            RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
        ));
        // Advance past expiry
        System::set_block_number(20000);
        assert_ok!(MicroFinance::payg_expire_and_lock(
            RuntimeOrigin::signed(alice()), 0,
        ));
    });
}

// ============================================================================
// LEASE-TO-OWN TESTS (TODO-MF-002)
// ============================================================================

#[test]
fn test_start_lease_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::start_lease(
            RuntimeOrigin::signed(alice()),
            0,
            bob(),      // manufacturer (receives payments)
            1_000_000,  // total price
            10,         // 10 installments
        ));
        assert!(LeasePlans::<Test>::contains_key(&0));
        let lease = LeasePlans::<Test>::get(&0).unwrap();
        assert_eq!(lease.installment_amount, 100_000);
        assert_eq!(lease.num_installments, 10);
    });
}

#[test]
fn test_pay_lease_installment() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::start_lease(
            RuntimeOrigin::signed(alice()), 0, bob(), 1_000_000, 10,
        ));
        let lease = LeasePlans::<Test>::get(&0).unwrap();
        assert_eq!(lease.installments_paid, 0);
        assert_ok!(MicroFinance::pay_lease_installment(RuntimeOrigin::signed(alice()), 0));
        let lease = LeasePlans::<Test>::get(&0).unwrap();
        assert_eq!(lease.installments_paid, 1);
        assert_eq!(lease.total_paid, 100_000);
    });
}

#[test]
fn test_lease_completes_after_all_installments() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::start_lease(
            RuntimeOrigin::signed(alice()), 0, bob(), 1_000_000, 5,
        ));
        for _ in 0..5 {
            assert_ok!(MicroFinance::pay_lease_installment(
                RuntimeOrigin::signed(alice()), 0,
            ));
        }
        // Lease should be completed and removed
        let lease = LeasePlans::<Test>::get(&0).unwrap();
        assert!(!lease.is_active);
    });
}

// ============================================================================
// SUBSCRIPTION TESTS (TODO-MF-003)
// ============================================================================

#[test]
fn test_start_subscription_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::start_subscription(
            RuntimeOrigin::signed(alice()),
            0,
            bob(),  // manufacturer
            SubscriptionTier::Premium,
            500_000,
            43200, // 30 days in blocks
        ));
        assert!(Subscriptions::<Test>::contains_key(&0));
    });
}

#[test]
fn test_cancel_subscription() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::start_subscription(
            RuntimeOrigin::signed(alice()), 0, bob(), SubscriptionTier::Basic, 100_000, 14400,
        ));
        assert_ok!(MicroFinance::cancel_subscription(
            RuntimeOrigin::signed(alice()), 0,
        ));
        let sub = Subscriptions::<Test>::get(&0).unwrap();
        assert!(!sub.is_active);
    });
}

// ============================================================================
// MICRO-LOAN TESTS (TODO-MF-004)
// ============================================================================

#[test]
fn test_create_loan_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_loan(
            RuntimeOrigin::signed(bob()),  // lender
            0,
            alice(),                       // borrower
            1_000_000,                     // principal
            sp_runtime::Permill::from_percent(10),  // 10% interest
            43200,                         // 30 days
        ));
        assert!(MicroLoans::<Test>::contains_key(&0));
    });
}

#[test]
fn test_repay_loan() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_loan(
            RuntimeOrigin::signed(bob()), 0, alice(),
            1_000_000, sp_runtime::Permill::from_percent(10), 43200,
        ));
        // Repay the full amount
        assert_ok!(MicroFinance::repay_loan(
            RuntimeOrigin::signed(alice()), 0, 1_100_000,
        ));
        let loan = MicroLoans::<Test>::get(&0).unwrap();
        assert!(loan.is_repaid);
    });
}

// ============================================================================
// FEE OPTIMIZER TESTS (TODO-MF-005)
// ============================================================================

#[test]
fn test_batch_settle_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::batch_settle(
            RuntimeOrigin::signed(alice()),
            vec![0, 1, 2],
            vec![100_000, 200_000, 300_000],
            bob(),
        ));
    });
}

#[test]
fn test_batch_settle_mismatched_lengths() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            MicroFinance::batch_settle(
                RuntimeOrigin::signed(alice()),
                vec![0, 1],
                vec![100_000],
                bob(),
            ),
            Error::<Test>::NotFound
        );
    });
}

#[test]
fn test_batch_settle_empty_vector() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::batch_settle(
            RuntimeOrigin::signed(alice()),
            vec![],
            vec![],
            bob(),
        ));
    });
}

#[test]
fn test_loan_zero_interest() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_loan(
            RuntimeOrigin::signed(bob()),
            0,
            alice(),
            1_000_000,
            sp_runtime::Permill::from_parts(0),
            43200,
        ));
        let loan = MicroLoans::<Test>::get(&0).unwrap();
        assert_eq!(loan.total_owed, 1_000_000);
    });
}

#[test]
fn test_subscription_renewal_boundary() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::start_subscription(
            RuntimeOrigin::signed(alice()), 0, bob(), SubscriptionTier::Basic, 100_000, 10,
        ));
        System::set_block_number(11);
        assert_ok!(MicroFinance::renew_subscription(
            RuntimeOrigin::signed(alice()), 0,
        ));
        let sub = Subscriptions::<Test>::get(&0).unwrap();
        assert!(sub.is_active);
    });
}

#[test]
fn test_payg_overpayment() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_payg_plan(
            RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
        ));
        assert_ok!(MicroFinance::payg_make_payment(
            RuntimeOrigin::signed(bob()), 0,
        ));
        let plan = PaygPlans::<Test>::get(&0).unwrap();
        assert_eq!(plan.total_paid, 100_000);
        assert_ok!(MicroFinance::payg_make_payment(
            RuntimeOrigin::signed(bob()), 0,
        ));
        let plan = PaygPlans::<Test>::get(&0).unwrap();
        assert_eq!(plan.total_paid, 200_000);
    });
}

#[test]
fn test_double_plan_same_product() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_payg_plan(
            RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
        ));
        assert_noop!(
            MicroFinance::create_payg_plan(
                RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
            ),
            Error::<Test>::PaygPlanAlreadyExists
        );
    });
}

#[test]
fn test_payg_close_plan_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_payg_plan(
            RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
        ));
        assert_ok!(MicroFinance::payg_close_plan(
            RuntimeOrigin::signed(alice()), 0,
        ));
        let plan = PaygPlans::<Test>::get(&0).unwrap();
        assert!(!plan.is_active);
    });
}

#[test]
fn test_payg_close_plan_not_owner_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_payg_plan(
            RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
        ));
        assert_noop!(
            MicroFinance::payg_close_plan(RuntimeOrigin::signed(bob()), 0),
            Error::<Test>::PaygNotPlanOwner,
        );
    });
}

#[test]
fn test_default_lease_not_manufacturer_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::start_lease(
            RuntimeOrigin::signed(alice()), 0, bob(), 1_000_000, 10,
        ));
        assert_noop!(
            MicroFinance::default_lease(RuntimeOrigin::signed(charlie()), 0),
            Error::<Test>::LeaseNotLessee,
        );
    });
}

#[test]
fn test_payg_payment_inactive_plan_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_payg_plan(
            RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
        ));
        assert_ok!(MicroFinance::payg_close_plan(RuntimeOrigin::signed(alice()), 0));
        assert_noop!(
            MicroFinance::payg_make_payment(RuntimeOrigin::signed(bob()), 0),
            Error::<Test>::PaygPlanNotActive,
        );
    });
}

#[test]
fn test_payg_expire_not_expired_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_payg_plan(
            RuntimeOrigin::signed(alice()), 0, 100_000, 14400,
        ));
        assert_noop!(
            MicroFinance::payg_expire_and_lock(RuntimeOrigin::signed(alice()), 0),
            Error::<Test>::PaygAccessNotExpired,
        );
    });
}

#[test]
fn test_subscription_renew_inactive_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::start_subscription(
            RuntimeOrigin::signed(alice()), 0, bob(), SubscriptionTier::Basic, 100_000, 14400,
        ));
        assert_ok!(MicroFinance::cancel_subscription(RuntimeOrigin::signed(alice()), 0));
        assert_noop!(
            MicroFinance::renew_subscription(RuntimeOrigin::signed(alice()), 0),
            Error::<Test>::SubscriptionNotActive,
        );
    });
}

#[test]
fn test_lease_installment_not_lessee_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::start_lease(
            RuntimeOrigin::signed(alice()), 0, bob(), 1_000_000, 10,
        ));
        assert_noop!(
            MicroFinance::pay_lease_installment(RuntimeOrigin::signed(charlie()), 0),
            Error::<Test>::LeaseNotLessee,
        );
    });
}

#[test]
fn test_loan_default_not_lender_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_loan(
            RuntimeOrigin::signed(bob()), 0, alice(),
            1_000_000, sp_runtime::Permill::from_percent(10), 43200,
        ));
        assert_noop!(
            MicroFinance::default_loan(RuntimeOrigin::signed(alice()), 0),
            Error::<Test>::LoanNotLender,
        );
    });
}

#[test]
fn test_loan_repay_not_borrower_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_loan(
            RuntimeOrigin::signed(bob()), 0, alice(),
            1_000_000, sp_runtime::Permill::from_percent(10), 43200,
        ));
        assert_noop!(
            MicroFinance::repay_loan(RuntimeOrigin::signed(charlie()), 0, 1_000),
            Error::<Test>::LoanNotBorrower,
        );
    });
}

#[test]
fn test_loan_already_repaid_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::create_loan(
            RuntimeOrigin::signed(bob()), 0, alice(),
            1_000_000, sp_runtime::Permill::from_percent(10), 43200,
        ));
        assert_ok!(MicroFinance::repay_loan(RuntimeOrigin::signed(alice()), 0, 1_100_000));
        assert_noop!(
            MicroFinance::repay_loan(RuntimeOrigin::signed(alice()), 0, 1_000),
            Error::<Test>::LoanRepaidAlready,
        );
    });
}

#[test]
fn test_batch_settle_large_batch() {
    new_test_ext().execute_with(|| {
        let ids: Vec<u128> = (0..50).collect();
        let amounts: Vec<u128> = (0..50).map(|i| i as u128 * 1000).collect();
        assert_ok!(MicroFinance::batch_settle(
            RuntimeOrigin::signed(alice()),
            ids, amounts, bob(),
        ));
    });
}

#[test]
fn test_lease_completion_extra_payment() {
    new_test_ext().execute_with(|| {
        assert_ok!(MicroFinance::start_lease(
            RuntimeOrigin::signed(alice()), 0, bob(), 1_000_000, 3,
        ));
        for _ in 0..3 {
            assert_ok!(MicroFinance::pay_lease_installment(
                RuntimeOrigin::signed(alice()), 0,
            ));
        }
        assert_noop!(
            MicroFinance::pay_lease_installment(RuntimeOrigin::signed(alice()), 0),
            Error::<Test>::LeaseNotActive
        );
    });
}
