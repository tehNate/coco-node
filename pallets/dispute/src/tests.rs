use crate::mock::*;
use crate::*;
use frame_support::{assert_noop, assert_ok};

fn setup_escrow(customer: u64, merchant: u64, amount: u128, lock_blocks: u32) {
    fund_account(customer, 1, 100_000);
    assert_ok!(Dispute::create_escrow(
        RuntimeOrigin::signed(customer), merchant, 1, amount, lock_blocks,
    ));
}

#[test]
fn test_create_escrow() {
    new_test_ext().execute_with(|| {
        let customer: u64 = 1;
        let merchant: u64 = 2;
        fund_account(customer, 1, 100_000);

        assert_ok!(Dispute::create_escrow(
            RuntimeOrigin::signed(customer),
            merchant, 1, 50_000, 10,
        ));

        let escrow = Dispute::escrows(0).unwrap();
        assert_eq!(escrow.customer, 1);
        assert_eq!(escrow.merchant, 2);
        assert_eq!(escrow.amount, 50_000);
        assert_eq!(escrow.status, EscrowStatus::Active);
        assert_eq!(Dispute::escrow_count(), 1);
    });
}

#[test]
fn test_release_escrow_after_lock() {
    new_test_ext().execute_with(|| {
        let customer: u64 = 1;
        let merchant: u64 = 2;
        fund_account(customer, 1, 100_000);

        assert_ok!(Dispute::create_escrow(
            RuntimeOrigin::signed(customer),
            merchant, 1, 50_000, 5,
        ));

        System::set_block_number(10);

        assert_ok!(Dispute::release_escrow(RuntimeOrigin::signed(customer), 0));

        let escrow = Dispute::escrows(0).unwrap();
        assert_eq!(escrow.status, EscrowStatus::ResolvedToMerchant);
    });
}

#[test]
fn test_flag_dispute() {
    new_test_ext().execute_with(|| {
        let customer: u64 = 1;
        let merchant: u64 = 2;
        fund_account(customer, 1, 100_000);

        assert_ok!(Dispute::create_escrow(
            RuntimeOrigin::signed(customer),
            merchant, 1, 50_000, 10,
        ));

        assert_ok!(Dispute::flag_dispute(RuntimeOrigin::signed(customer), 0));
        let escrow = Dispute::escrows(0).unwrap();
        assert_eq!(escrow.status, EscrowStatus::Disputed);
    });
}

#[test]
fn test_register_mediator() {
    new_test_ext().execute_with(|| {
        let mediator: u64 = 3;
        fund_account(mediator, 1, 100_000);

        assert_ok!(Dispute::register_mediator(RuntimeOrigin::signed(mediator)));
        let info = Dispute::mediators(3).unwrap();
        assert_eq!(info.stake, 10_000);
        assert!(info.is_active);
    });
}

#[test]
fn test_resolve_by_mediator() {
    new_test_ext().execute_with(|| {
        let customer: u64 = 1;
        let merchant: u64 = 2;
        let mediator: u64 = 3;
        fund_account(customer, 1, 100_000);
        fund_account(mediator, 1, 100_000);

        assert_ok!(Dispute::register_mediator(RuntimeOrigin::signed(mediator)));

        assert_ok!(Dispute::create_escrow(
            RuntimeOrigin::signed(customer),
            merchant, 1, 50_000, 10,
        ));
        assert_ok!(Dispute::flag_dispute(RuntimeOrigin::signed(customer), 0));

        assert_ok!(Dispute::resolve_by_mediator(
            RuntimeOrigin::signed(mediator),
            0, true,
        ));

        let escrow = Dispute::escrows(0).unwrap();
        assert_eq!(escrow.status, EscrowStatus::ResolvedToCustomer);
    });
}

#[test]
fn test_refund_flow() {
    new_test_ext().execute_with(|| {
        let customer: u64 = 1;
        let merchant: u64 = 2;
        fund_account(customer, 1, 100_000);
        fund_account(merchant, 1, 10_000);

        assert_ok!(Dispute::create_escrow(
            RuntimeOrigin::signed(customer),
            merchant, 1, 50_000, 10,
        ));

        assert_ok!(Dispute::issue_refund_receipt(RuntimeOrigin::signed(merchant), 0));
        assert_ok!(Dispute::claim_refund(RuntimeOrigin::signed(customer), 0));

        let escrow = Dispute::escrows(0).unwrap();
        assert_eq!(escrow.status, EscrowStatus::Refunded);
    });
}

#[test]
fn test_slash_mediator() {
    new_test_ext().execute_with(|| {
        let mediator: u64 = 3;
        fund_account(mediator, 1, 100_000);

        assert_ok!(Dispute::register_mediator(RuntimeOrigin::signed(mediator)));

        assert_ok!(Dispute::slash_mediator(RuntimeOrigin::root(), 3, 5_000));
        let info = Dispute::mediators(3).unwrap();
        assert_eq!(info.stake, 5_000);
    });
}

#[test]
fn test_double_flag_dispute() {
    new_test_ext().execute_with(|| {
        let customer: u64 = 1;
        let merchant: u64 = 2;
        fund_account(customer, 1, 100_000);
        assert_ok!(Dispute::create_escrow(
            RuntimeOrigin::signed(customer), merchant, 1, 50_000, 10,
        ));
        assert_ok!(Dispute::flag_dispute(RuntimeOrigin::signed(customer), 0));
        assert_noop!(
            Dispute::flag_dispute(RuntimeOrigin::signed(customer), 0),
            Error::<Test>::EscrowNotActive
        );
    });
}

#[test]
fn test_non_mediator_resolve() {
    new_test_ext().execute_with(|| {
        let customer: u64 = 1;
        let merchant: u64 = 2;
        let non_mediator: u64 = 3;
        fund_account(customer, 1, 100_000);
        assert_ok!(Dispute::create_escrow(
            RuntimeOrigin::signed(customer), merchant, 1, 50_000, 10,
        ));
        assert_ok!(Dispute::flag_dispute(RuntimeOrigin::signed(customer), 0));
        assert_noop!(
            Dispute::resolve_by_mediator(RuntimeOrigin::signed(non_mediator), 0, true),
            Error::<Test>::NotMediator
        );
    });
}

#[test]
fn test_partial_refund() {
    new_test_ext().execute_with(|| {
        let customer: u64 = 1;
        let merchant: u64 = 2;
        fund_account(customer, 1, 100_000);
        assert_ok!(Dispute::create_escrow(
            RuntimeOrigin::signed(customer), merchant, 1, 50_000, 10,
        ));
        assert_ok!(Dispute::issue_refund_receipt(RuntimeOrigin::signed(merchant), 0));
        assert_ok!(Dispute::claim_refund(RuntimeOrigin::signed(customer), 0));
        let escrow = Dispute::escrows(0).unwrap();
        assert_eq!(escrow.status, EscrowStatus::Refunded);
    });
}

#[test]
fn test_release_escrow_before_unlock_fails() {
    new_test_ext().execute_with(|| {
        setup_escrow(1, 2, 50_000, 10);
        assert_noop!(
            Dispute::release_escrow(RuntimeOrigin::signed(1), 0),
            Error::<Test>::LockPeriodNotExpired,
        );
    });
}

#[test]
fn test_create_escrow_zero_amount_fails() {
    new_test_ext().execute_with(|| {
        fund_account(1, 1, 100_000);
        assert_noop!(
            Dispute::create_escrow(RuntimeOrigin::signed(1), 2, 1, 0, 10),
            Error::<Test>::InvalidAmount,
        );
    });
}

#[test]
fn test_flag_dispute_not_customer_fails() {
    new_test_ext().execute_with(|| {
        setup_escrow(1, 2, 50_000, 10);
        assert_noop!(
            Dispute::flag_dispute(RuntimeOrigin::signed(2), 0),
            Error::<Test>::NotCustomer,
        );
    });
}

#[test]
fn test_register_mediator_duplicate_fails() {
    new_test_ext().execute_with(|| {
        fund_account(3, 1, 100_000);
        assert_ok!(Dispute::register_mediator(RuntimeOrigin::signed(3)));
        assert_noop!(
            Dispute::register_mediator(RuntimeOrigin::signed(3)),
            Error::<Test>::AlreadyMediator,
        );
    });
}

#[test]
fn test_slash_mediator_not_found_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Dispute::slash_mediator(RuntimeOrigin::root(), 99, 1_000),
            Error::<Test>::MediatorNotFound,
        );
    });
}

#[test]
fn test_claim_refund_no_receipt_fails() {
    new_test_ext().execute_with(|| {
        setup_escrow(1, 2, 50_000, 10);
        System::set_block_number(20);
        assert_ok!(Dispute::release_escrow(RuntimeOrigin::signed(1), 0));
        assert_noop!(
            Dispute::claim_refund(RuntimeOrigin::signed(1), 0),
            Error::<Test>::RefundReceiptNotFound,
        );
    });
}

#[test]
fn test_issue_refund_not_merchant_fails() {
    new_test_ext().execute_with(|| {
        setup_escrow(1, 2, 50_000, 10);
        System::set_block_number(20);
        assert_noop!(
            Dispute::issue_refund_receipt(RuntimeOrigin::signed(1), 0),
            Error::<Test>::NotMerchant,
        );
    });
}

#[test]
fn test_resolve_escrow_inactive_fails() {
    new_test_ext().execute_with(|| {
        fund_account(3, 1, 100_000);
        assert_ok!(Dispute::register_mediator(RuntimeOrigin::signed(3)));
        assert_noop!(
            Dispute::resolve_by_mediator(RuntimeOrigin::signed(3), 99, true),
            Error::<Test>::EscrowNotFound,
        );
    });
}

#[test]
fn test_mediator_slash_insufficient_stake() {
    new_test_ext().execute_with(|| {
        let mediator: u64 = 3;
        fund_account(mediator, 1, 100_000);
        assert_ok!(Dispute::register_mediator(RuntimeOrigin::signed(mediator)));
        assert_noop!(
            Dispute::slash_mediator(RuntimeOrigin::root(), 3, 15_000),
            Error::<Test>::InsufficientStake
        );
    });
}
