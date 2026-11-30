use crate::pallet::*;
use crate::mock::*;
use frame_support::{assert_noop, assert_ok};

#[test]
fn test_create_agreement_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()),
            bob(),                    // tenant
            0,                        // property_id
            100_000,                  // monthly rent
            500_000,                  // security deposit
            43200,                    // notice period (~30 days)
            7200,                     // grace period (~5 days)
            sp_runtime::Permill::from_percent(5), // 5% late fee
        ));
        assert!(RentalAgreements::<Test>::contains_key(&1));
        let agreement = RentalAgreements::<Test>::get(&1).unwrap();
        assert_eq!(agreement.landlord, alice());
        assert_eq!(agreement.tenant, bob());
        assert_eq!(agreement.status, RentalStatus::Pending);
    });
}

#[test]
fn test_accept_agreement_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        let alice_balance_before = Balances::free_balance(alice());
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        let agreement = RentalAgreements::<Test>::get(&1).unwrap();
        assert_eq!(agreement.status, RentalStatus::Active);
        assert!(agreement.deposit_held);
        // Landlord received first month + deposit
        assert_eq!(Balances::free_balance(alice()), alice_balance_before + 600_000);
    });
}

#[test]
fn test_pay_rent_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        let alice_before = Balances::free_balance(alice());
        assert_ok!(Rental::pay_rent(RuntimeOrigin::signed(bob()), 1));
        let agreement = RentalAgreements::<Test>::get(&1).unwrap();
        assert_eq!(agreement.status, RentalStatus::Active);
        assert_eq!(Balances::free_balance(alice()), alice_before + 100_000);
    });
}

#[test]
fn test_late_payment_triggers_lock() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 4, // 4 block grace period
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        // Advance past grace period
        System::set_block_number(10);
        assert_ok!(Rental::trigger_late(RuntimeOrigin::signed(charlie()), 1));
        let agreement = RentalAgreements::<Test>::get(&1).unwrap();
        assert_eq!(agreement.status, RentalStatus::Late);
    });
}

#[test]
fn test_eviction_notice() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 4,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        System::set_block_number(10);
        assert_ok!(Rental::trigger_late(RuntimeOrigin::signed(charlie()), 1));
        assert_ok!(Rental::serve_notice(RuntimeOrigin::signed(alice()), 1));
        let agreement = RentalAgreements::<Test>::get(&1).unwrap();
        assert_eq!(agreement.status, RentalStatus::EvictionProcess);
    });
}

#[test]
fn test_vacate_terminates() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        // Tenant vacates
        assert_ok!(Rental::vacate(RuntimeOrigin::signed(bob()), 1));
        let agreement = RentalAgreements::<Test>::get(&1).unwrap();
        assert_eq!(agreement.status, RentalStatus::Terminated);
    });
}

#[test]
fn test_release_deposit() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        assert_ok!(Rental::vacate(RuntimeOrigin::signed(bob()), 1));
        let bob_before = Balances::free_balance(bob());
        // Landlord releases deposit (full amount, no damage)
        assert_ok!(Rental::release_deposit(RuntimeOrigin::signed(alice()), 1, 500_000));
        let agreement = RentalAgreements::<Test>::get(&1).unwrap();
        assert_eq!(agreement.status, RentalStatus::Completed);
        assert!(!agreement.deposit_held);
        assert_eq!(Balances::free_balance(bob()), bob_before + 500_000);
    });
}

#[test]
fn test_full_lifecycle() {
    new_test_ext().execute_with(|| {
        // Create → Accept → Pay rent → Late → Pay with late fee → Vacate → Release
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 10,
            sp_runtime::Permill::from_percent(10), // 10% late fee
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));

        // Pay first month (on time)
        assert_ok!(Rental::pay_rent(RuntimeOrigin::signed(bob()), 1));

        // Go past grace period
        System::set_block_number(20);
        assert_ok!(Rental::trigger_late(RuntimeOrigin::signed(charlie()), 1));

        // Pay late (rent + 10% late fee = 110_000)
        let bal_before = Balances::free_balance(alice());
        assert_ok!(Rental::pay_rent(RuntimeOrigin::signed(bob()), 1));
        assert_eq!(Balances::free_balance(alice()), bal_before + 110_000);

        // Status should be back to Active
        let agreement = RentalAgreements::<Test>::get(&1).unwrap();
        assert_eq!(agreement.status, RentalStatus::Active);

        // Vacate and release deposit
        assert_ok!(Rental::vacate(RuntimeOrigin::signed(bob()), 1));
        assert_ok!(Rental::release_deposit(RuntimeOrigin::signed(alice()), 1, 500_000));
        let agreement = RentalAgreements::<Test>::get(&1).unwrap();
        assert_eq!(agreement.status, RentalStatus::Completed);
    });
}

#[test]
fn test_not_owner_cannot_create() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Rental::create_agreement(
                RuntimeOrigin::signed(bob()), charlie(), 0, 100_000, 500_000, 43200, 7200,
                sp_runtime::Permill::from_percent(5),
            ),
            Error::<Test>::NotOwnerOfProperty
        );
    });
}

#[test]
fn test_wrong_tenant_cannot_accept() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_noop!(
            Rental::accept_agreement(RuntimeOrigin::signed(charlie()), 1),
            Error::<Test>::NotTenant
        );
    });
}

#[test]
fn test_lifecycle_state_transitions() {
    new_test_ext().execute_with(|| {
        // Pending → Active → Late → EvictionProcess → Terminated → Completed
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 4,
            sp_runtime::Permill::from_percent(5),
        ));
        let a = || RentalAgreements::<Test>::get(&1).unwrap().status;

        assert_eq!(a(), RentalStatus::Pending);

        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        assert_eq!(a(), RentalStatus::Active);

        System::set_block_number(10);
        assert_ok!(Rental::trigger_late(RuntimeOrigin::signed(charlie()), 1));
        assert_eq!(a(), RentalStatus::Late);

        assert_ok!(Rental::serve_notice(RuntimeOrigin::signed(alice()), 1));
        assert_eq!(a(), RentalStatus::EvictionProcess);

        assert_ok!(Rental::vacate(RuntimeOrigin::signed(bob()), 1));
        assert_eq!(a(), RentalStatus::Terminated);

        assert_ok!(Rental::release_deposit(RuntimeOrigin::signed(alice()), 1, 500_000));
        assert_eq!(a(), RentalStatus::Completed);
    });
}

#[test]
fn test_double_accept_agreement() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        assert_noop!(
            Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1),
            Error::<Test>::NotPending
        );
    });
}

#[test]
fn test_non_party_vacate() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        assert_noop!(
            Rental::vacate(RuntimeOrigin::signed(charlie()), 1),
            Error::<Test>::CannotVacateNotActive
        );
    });
}

#[test]
fn test_deposit_dispute_deduction() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        assert_ok!(Rental::vacate(RuntimeOrigin::signed(bob()), 1));
        let bob_before = Balances::free_balance(bob());
        assert_ok!(Rental::release_deposit(RuntimeOrigin::signed(alice()), 1, 400_000));
        assert_eq!(Balances::free_balance(bob()), bob_before + 400_000);
    });
}

#[test]
fn test_late_fee_after_eviction() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 4,
            sp_runtime::Permill::from_percent(10),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        System::set_block_number(10);
        assert_ok!(Rental::trigger_late(RuntimeOrigin::signed(charlie()), 1));
        assert_ok!(Rental::serve_notice(RuntimeOrigin::signed(alice()), 1));
        assert_noop!(
            Rental::pay_rent(RuntimeOrigin::signed(bob()), 1),
            Error::<Test>::CannotPayDuringEviction
        );
    });
}

#[test]
fn test_trigger_late_not_active_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 4,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_noop!(
            Rental::trigger_late(RuntimeOrigin::signed(charlie()), 1),
            Error::<Test>::NotActive,
        );
    });
}

#[test]
fn test_serve_notice_not_late_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        assert_noop!(
            Rental::serve_notice(RuntimeOrigin::signed(alice()), 1),
            Error::<Test>::NotLate,
        );
    });
}

#[test]
fn test_serve_notice_not_landlord_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 4,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        System::set_block_number(10);
        assert_ok!(Rental::trigger_late(RuntimeOrigin::signed(charlie()), 1));
        assert_noop!(
            Rental::serve_notice(RuntimeOrigin::signed(bob()), 1),
            Error::<Test>::NotLandlord,
        );
    });
}

#[test]
fn test_vacate_terminated_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        assert_ok!(Rental::vacate(RuntimeOrigin::signed(bob()), 1));
        assert_noop!(
            Rental::vacate(RuntimeOrigin::signed(bob()), 1),
            Error::<Test>::CannotVacateNotActive,
        );
    });
}

#[test]
fn test_release_deposit_not_terminated_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        assert_noop!(
            Rental::release_deposit(RuntimeOrigin::signed(alice()), 1, 500_000),
            Error::<Test>::CannotReleaseDepositNotTerminated,
        );
    });
}

#[test]
fn test_trigger_late_already_late_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 4,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        System::set_block_number(10);
        assert_ok!(Rental::trigger_late(RuntimeOrigin::signed(charlie()), 1));
        assert_noop!(
            Rental::trigger_late(RuntimeOrigin::signed(charlie()), 1),
            Error::<Test>::NotActive,
        );
    });
}

#[test]
fn test_tenant_release_deposit_full() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rental::create_agreement(
            RuntimeOrigin::signed(alice()), bob(), 0, 100_000, 500_000, 43200, 7200,
            sp_runtime::Permill::from_percent(5),
        ));
        assert_ok!(Rental::accept_agreement(RuntimeOrigin::signed(bob()), 1));
        assert_ok!(Rental::vacate(RuntimeOrigin::signed(bob()), 1));
        let bob_before = Balances::free_balance(bob());
        assert_ok!(Rental::release_deposit(RuntimeOrigin::signed(alice()), 1, 500_000));
        assert_eq!(Balances::free_balance(bob()), bob_before + 500_000);
    });
}

#[test]
fn test_zero_rent_agreement() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Rental::create_agreement(
                RuntimeOrigin::signed(alice()), bob(), 0, 0, 500_000, 43200, 7200,
                sp_runtime::Permill::from_percent(5),
            ),
            Error::<Test>::RentTooLow
        );
    });
}
