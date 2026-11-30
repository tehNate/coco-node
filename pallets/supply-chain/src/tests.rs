use crate::mock::*;
use crate::*;
use frame_support::{assert_noop, assert_ok};
use pallet_swap::AssetManager;

#[test]
fn test_create_order() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer),
            buyer,
            supplier,
            vec![1001, 1002],
            5000,
            0,
            10,
        ));
        let order = SupplyChain::purchase_orders(0).unwrap();
        assert_eq!(order.buyer, 1);
        assert_eq!(order.supplier, 2);
        assert_eq!(order.product_ids, vec![1001, 1002]);
        assert_eq!(order.total_amount, 5000);
        assert_eq!(order.status, OrderStatus::Pending);
        assert_eq!(SupplyChain::order_count(), 1);
    });
}

#[test]
fn test_mark_shipped() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer),
            buyer,
            supplier,
            vec![1001],
            5000,
            0,
            10,
        ));
        System::set_block_number(11);
        assert_ok!(SupplyChain::mark_shipped(
            RuntimeOrigin::signed(supplier),
            0,
        ));
        let order = SupplyChain::purchase_orders(0).unwrap();
        assert_eq!(order.status, OrderStatus::Shipped);
    });
}

#[test]
fn test_mark_delivered_auto_pays() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        create_asset(buyer, 0, 10000);
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer),
            buyer,
            supplier,
            vec![1001],
            5000,
            0,
            10,
        ));
        System::set_block_number(11);
        assert_ok!(SupplyChain::mark_shipped(
            RuntimeOrigin::signed(supplier),
            0,
        ));
        assert_ok!(SupplyChain::mark_delivered(
            RuntimeOrigin::signed(supplier),
            0,
        ));
        let order = SupplyChain::purchase_orders(0).unwrap();
        assert_eq!(order.status, OrderStatus::Delivered);
        assert_eq!(TestAssetManager::balance(0, &buyer), 5000);
        assert_eq!(TestAssetManager::balance(0, &supplier), 5000);
    });
}

#[test]
fn test_cancel_order() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer),
            buyer,
            supplier,
            vec![1001],
            5000,
            0,
            10,
        ));
        assert_ok!(SupplyChain::cancel_order(
            RuntimeOrigin::signed(buyer),
            0,
        ));
        let order = SupplyChain::purchase_orders(0).unwrap();
        assert_eq!(order.status, OrderStatus::Cancelled);
    });
}

#[test]
fn test_cancel_order_not_authorized() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer),
            buyer,
            supplier,
            vec![1001],
            5000,
            0,
            10,
        ));
        assert_noop!(
            SupplyChain::cancel_order(RuntimeOrigin::signed(supplier), 0),
            Error::<Test>::NotAuthorized
        );
    });
}

#[test]
fn test_create_and_complete_payment_intent() {
    new_test_ext().execute_with(|| {
        let from: u64 = 1;
        let to: u64 = 2;
        create_asset(from, 0, 10000);
        assert_ok!(SupplyChain::create_payment_intent(
            RuntimeOrigin::signed(from),
            from,
            to,
            3000,
            0,
            0,
        ));
        let intent = SupplyChain::payment_intents(0).unwrap();
        assert_eq!(intent.from, 1);
        assert_eq!(intent.to, 2);
        assert_eq!(intent.amount, 3000);
        assert_eq!(intent.status, IntentStatus::Pending);
        assert_ok!(SupplyChain::complete_payment(
            RuntimeOrigin::signed(from),
            0,
        ));
        let intent = SupplyChain::payment_intents(0).unwrap();
        assert_eq!(intent.status, IntentStatus::Completed);
        assert_eq!(TestAssetManager::balance(0, &from), 7000);
        assert_eq!(TestAssetManager::balance(0, &to), 3000);
    });
}

#[test]
fn test_deliver_cancelled_order() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer),
            buyer, supplier,
            vec![1001], 5000, 0, 10,
        ));
        assert_ok!(SupplyChain::cancel_order(
            RuntimeOrigin::signed(buyer), 0,
        ));
        assert_noop!(
            SupplyChain::mark_delivered(RuntimeOrigin::signed(supplier), 0),
            Error::<Test>::OrderNotShipped
        );
    });
}

#[test]
fn test_auto_pay_insufficient_balance() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        create_asset(buyer, 0, 100);
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer),
            buyer, supplier,
            vec![1001], 5000, 0, 10,
        ));
        System::set_block_number(11);
        assert_ok!(SupplyChain::mark_shipped(
            RuntimeOrigin::signed(supplier), 0,
        ));
        assert_noop!(
            SupplyChain::mark_delivered(RuntimeOrigin::signed(supplier), 0),
            sp_runtime::DispatchError::Other("insufficient balance")
        );
    });
}

#[test]
fn test_duplicate_delivery() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        create_asset(buyer, 0, 10000);
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer),
            buyer, supplier,
            vec![1001], 5000, 0, 10,
        ));
        System::set_block_number(11);
        assert_ok!(SupplyChain::mark_shipped(
            RuntimeOrigin::signed(supplier), 0,
        ));
        assert_ok!(SupplyChain::mark_delivered(
            RuntimeOrigin::signed(supplier), 0,
        ));
        assert_noop!(
            SupplyChain::mark_delivered(RuntimeOrigin::signed(supplier), 0),
            Error::<Test>::OrderNotShipped
        );
    });
}

#[test]
fn test_fail_payment_success() {
    new_test_ext().execute_with(|| {
        let from: u64 = 1;
        let to: u64 = 2;
        create_asset(from, 0, 10000);
        assert_ok!(SupplyChain::create_payment_intent(
            RuntimeOrigin::signed(from), from, to, 1000, 0, 0,
        ));
        assert_ok!(SupplyChain::fail_payment(RuntimeOrigin::signed(from), 0));
        let intent = SupplyChain::payment_intents(0).unwrap();
        assert_eq!(intent.status, IntentStatus::Failed);
    });
}

#[test]
fn test_mark_shipped_not_pending_fails() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer), buyer, supplier, vec![1001], 5000, 0, 10,
        ));
        assert_ok!(SupplyChain::cancel_order(RuntimeOrigin::signed(buyer), 0));
        assert_noop!(
            SupplyChain::mark_shipped(RuntimeOrigin::signed(supplier), 0),
            Error::<Test>::OrderNotPending
        );
    });
}

#[test]
fn test_mark_shipped_before_delivery_by_fails() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer), buyer, supplier, vec![1001], 5000, 0, 20,
        ));
        assert_noop!(
            SupplyChain::mark_shipped(RuntimeOrigin::signed(supplier), 0),
            Error::<Test>::DeliveryNotDue
        );
    });
}

#[test]
fn test_cancel_order_already_cancelled_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(1), 1, 2, vec![1001], 5000, 0, 10,
        ));
        assert_ok!(SupplyChain::cancel_order(RuntimeOrigin::signed(1), 0));
        assert_noop!(
            SupplyChain::cancel_order(RuntimeOrigin::signed(1), 0),
            Error::<Test>::OrderNotPending
        );
    });
}

#[test]
fn test_mark_delivered_not_shipped_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(1), 1, 2, vec![1001], 5000, 0, 10,
        ));
        assert_noop!(
            SupplyChain::mark_delivered(RuntimeOrigin::signed(2), 0),
            Error::<Test>::OrderNotShipped
        );
    });
}

#[test]
fn test_create_payment_intent_not_authorized_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            SupplyChain::create_payment_intent(RuntimeOrigin::signed(2), 1, 2, 1000, 0, 0),
            Error::<Test>::NotAuthorized
        );
    });
}

#[test]
fn test_complete_payment_intent_not_pending_fails() {
    new_test_ext().execute_with(|| {
        let from: u64 = 1;
        let to: u64 = 2;
        create_asset(from, 0, 10000);
        assert_ok!(SupplyChain::create_payment_intent(
            RuntimeOrigin::signed(from), from, to, 1000, 0, 0,
        ));
        assert_ok!(SupplyChain::complete_payment(RuntimeOrigin::signed(from), 0));
        assert_noop!(
            SupplyChain::complete_payment(RuntimeOrigin::signed(from), 0),
            Error::<Test>::IntentNotPending
        );
    });
}

#[test]
fn test_non_party_delivery() {
    new_test_ext().execute_with(|| {
        let buyer: u64 = 1;
        let supplier: u64 = 2;
        let third_party: u64 = 3;
        create_asset(buyer, 0, 10000);
        assert_ok!(SupplyChain::create_order(
            RuntimeOrigin::signed(buyer),
            buyer, supplier,
            vec![1001], 5000, 0, 10,
        ));
        System::set_block_number(11);
        assert_ok!(SupplyChain::mark_shipped(
            RuntimeOrigin::signed(supplier), 0,
        ));
        assert_noop!(
            SupplyChain::mark_delivered(RuntimeOrigin::signed(third_party), 0),
            Error::<Test>::NotAuthorized
        );
    });
}
