use crate::mock::*;
use crate::pallet::*;
use frame_support::{assert_noop, assert_ok};
use sp_runtime::Permill;

fn register_usdt() {
    assert_ok!(Bridge::register_asset(
        RuntimeOrigin::root(),
        SourceChain::Tron,
        b"TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t".to_vec(),
        b"Tether USD".to_vec(),
        b"USDT".to_vec(),
        6,
    ));
}

fn add_relayers(who: &[u64]) {
    for account in who {
        assert_ok!(Bridge::add_relayer(RuntimeOrigin::root(), *account));
    }
}

#[test]
fn register_asset_stores_local_id() {
    new_test_ext().execute_with(|| {
        register_usdt();
        let asset = BridgeAssets::<Test>::get(0).unwrap();
        assert_eq!(asset.local_asset_id, 0);
        assert_eq!(asset.decimals, 6);
        assert_eq!(asset.source_chain, SourceChain::Tron);
        assert!(asset.is_active);
    });
}

#[test]
fn register_asset_is_root_only() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Bridge::register_asset(
                RuntimeOrigin::signed(alice()),
                SourceChain::Tron,
                b"addr".to_vec(),
                b"Tether".to_vec(),
                b"USDT".to_vec(),
                6,
            ),
            sp_runtime::DispatchError::BadOrigin
        );
    });
}

#[test]
fn direct_deposit_mints_and_replay_is_rejected() {
    new_test_ext().execute_with(|| {
        add_relayers(&[alice()]);
        register_usdt();
        assert_ok!(Bridge::deposit(
            RuntimeOrigin::signed(alice()),
            0,
            1_000,
            bob(),
            b"tron-tx-1".to_vec(),
            SourceChain::Tron,
        ));
        assert_eq!(balance_of(0, bob()), 1_000);
        assert_eq!(
            Bridge::get_deposit(&0).unwrap().status,
            TransferStatus::Completed
        );
        assert_noop!(
            Bridge::deposit(
                RuntimeOrigin::signed(alice()),
                0,
                1_000,
                bob(),
                b"tron-tx-1".to_vec(),
                SourceChain::Tron,
            ),
            Error::<Test>::SourceTxAlreadyProcessed
        );
    });
}

#[test]
fn m_of_n_deposit_needs_threshold() {
    new_test_ext().execute_with(|| {
        add_relayers(&[alice(), bob(), charlie()]);
        assert_ok!(Bridge::set_relayer_threshold(RuntimeOrigin::root(), 3));
        register_usdt();

        assert_ok!(Bridge::propose_deposit(
            RuntimeOrigin::signed(alice()),
            0,
            1_000,
            bob(),
            b"tron-tx-2".to_vec(),
            SourceChain::Tron,
        ));
        assert_eq!(balance_of(0, bob()), 0);
        assert_eq!(
            Bridge::get_deposit(&0).unwrap().status,
            TransferStatus::Pending
        );

        assert_ok!(Bridge::approve_deposit(
            RuntimeOrigin::signed(bob()),
            0
        ));
        assert_eq!(balance_of(0, bob()), 0);
        assert_noop!(
            Bridge::approve_deposit(RuntimeOrigin::signed(bob()), 0),
            Error::<Test>::AlreadyApproved
        );

        assert_ok!(Bridge::approve_deposit(
            RuntimeOrigin::signed(charlie()),
            0
        ));
        assert_eq!(balance_of(0, bob()), 1_000);
        assert_eq!(
            Bridge::get_deposit(&0).unwrap().status,
            TransferStatus::Completed
        );
    });
}

#[test]
fn withdraw_burns_and_completes() {
    new_test_ext().execute_with(|| {
        add_relayers(&[alice()]);
        register_usdt();
        assert_ok!(Bridge::deposit(
            RuntimeOrigin::signed(alice()),
            0,
            1_000,
            bob(),
            b"tron-tx-3".to_vec(),
            SourceChain::Tron,
        ));
        assert_ok!(Bridge::withdraw(
            RuntimeOrigin::signed(bob()),
            0,
            400,
            b"TronDestination".to_vec(),
            SourceChain::Tron,
        ));
        assert_eq!(balance_of(0, bob()), 600);
        assert_eq!(
            Bridge::get_withdrawal(&0).unwrap().status,
            TransferStatus::Pending
        );
        assert_ok!(Bridge::complete_withdrawal(
            RuntimeOrigin::signed(alice()),
            0
        ));
        assert_eq!(
            Bridge::get_withdrawal(&0).unwrap().status,
            TransferStatus::Completed
        );
    });
}

#[test]
fn m_of_n_withdrawal_needs_threshold() {
    new_test_ext().execute_with(|| {
        add_relayers(&[alice(), bob()]);
        assert_ok!(Bridge::set_relayer_threshold(RuntimeOrigin::root(), 2));
        register_usdt();
        assert_ok!(Bridge::propose_deposit(
            RuntimeOrigin::signed(alice()),
            0,
            1_000,
            bob(),
            b"tron-tx-4".to_vec(),
            SourceChain::Tron,
        ));
        assert_ok!(Bridge::approve_deposit(
            RuntimeOrigin::signed(bob()),
            0
        ));
        assert_ok!(Bridge::withdraw(
            RuntimeOrigin::signed(bob()),
            0,
            400,
            b"TronDestination".to_vec(),
            SourceChain::Tron,
        ));
        assert_ok!(Bridge::approve_withdrawal(
            RuntimeOrigin::signed(alice()),
            0
        ));
        assert_eq!(
            Bridge::get_withdrawal(&0).unwrap().status,
            TransferStatus::Pending
        );
        assert_ok!(Bridge::approve_withdrawal(
            RuntimeOrigin::signed(bob()),
            0
        ));
        assert_eq!(
            Bridge::get_withdrawal(&0).unwrap().status,
            TransferStatus::Completed
        );
    });
}

#[test]
fn sanctions_block_deposit_and_withdraw() {
    new_test_ext().execute_with(|| {
        add_relayers(&[alice()]);
        register_usdt();
        set_sanctioned(0, bob());
        assert_noop!(
            Bridge::deposit(
                RuntimeOrigin::signed(alice()),
                0,
                1_000,
                bob(),
                b"tron-tx-5".to_vec(),
                SourceChain::Tron,
            ),
            Error::<Test>::Sanctioned
        );

        assert_ok!(Bridge::deposit(
            RuntimeOrigin::signed(alice()),
            0,
            1_000,
            alice(),
            b"tron-tx-6".to_vec(),
            SourceChain::Tron,
        ));
        set_sanctioned(0, alice());
        assert_noop!(
            Bridge::withdraw(
                RuntimeOrigin::signed(alice()),
                0,
                100,
                b"TronDestination".to_vec(),
                SourceChain::Tron,
            ),
            Error::<Test>::Sanctioned
        );
    });
}

#[test]
fn threshold_and_pause_validation() {
    new_test_ext().execute_with(|| {
        add_relayers(&[alice()]);
        assert_noop!(
            Bridge::set_relayer_threshold(RuntimeOrigin::root(), 2),
            Error::<Test>::ThresholdTooHigh
        );
        assert_ok!(Bridge::set_relayer_threshold(RuntimeOrigin::root(), 1));
        assert_eq!(Bridge::relayer_threshold(), 1);

        register_usdt();
        assert_ok!(Bridge::set_paused(RuntimeOrigin::root(), true));
        assert_noop!(
            Bridge::deposit(
                RuntimeOrigin::signed(alice()),
                0,
                1_000,
                bob(),
                b"tron-tx-7".to_vec(),
                SourceChain::Tron,
            ),
            Error::<Test>::BridgePaused
        );
    });
}


#[test]
fn bridge_fee_is_sent_to_taxes() {
    new_test_ext().execute_with(|| {
        add_relayers(&[alice()]);
        register_usdt();
        assert_ok!(Bridge::set_fee_config(
            RuntimeOrigin::root(),
            Permill::from_percent(1),
            Some(charlie()),
        ));
        assert_ok!(Bridge::deposit(
            RuntimeOrigin::signed(alice()),
            0,
            1_000,
            bob(),
            b"fee-deposit-1".to_vec(),
            SourceChain::Tron,
        ));
        assert_eq!(balance_of(0, bob()), 990);
        assert_eq!(balance_of(0, charlie()), 10);

        assert_ok!(Bridge::withdraw(
            RuntimeOrigin::signed(bob()),
            0,
            990,
            b"tron-dest".to_vec(),
            SourceChain::Tron,
        ));
        assert_eq!(balance_of(0, bob()), 0);
        assert_eq!(balance_of(0, charlie()), 19);
        let withdrawal = Bridge::get_withdrawal(&0).unwrap();
        assert_eq!(withdrawal.amount, 981);
    });
}

#[test]
fn bridge_fee_requires_account() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Bridge::set_fee_config(
                RuntimeOrigin::root(),
                Permill::from_percent(1),
                None,
            ),
            Error::<Test>::FeeAccountNotSet
        );
    });
}

#[test]
fn host_creation_starts_paused() {
    new_test_ext().execute_with(|| {
        assert_ok!(Bridge::create_host(
            RuntimeOrigin::signed(alice()),
            b"Alice Bridge".to_vec()
        ));
        let host = BridgeHosts::<Test>::get(0).unwrap();
        assert_eq!(host.owner, alice());
        assert!(host.paused);
        assert_eq!(NextHostId::<Test>::get(), 1);
    });
}

#[test]
fn host_asset_registration_and_configuration() {
    new_test_ext().execute_with(|| {
        assert_ok!(Bridge::create_host(
            RuntimeOrigin::signed(alice()),
            b"Alice Bridge".to_vec()
        ));
        assert_ok!(Bridge::register_host_asset(
            RuntimeOrigin::signed(alice()),
            0,
            SourceChain::Other(1),
            b"AVAX".to_vec(),
            b"Avalanche".to_vec(),
            b"AVAX".to_vec(),
            18,
            100,
            1_000,
        ));
        let asset = BridgeAssets::<Test>::get(0).unwrap();
        assert_eq!(asset.local_asset_id, 0);
        assert_eq!(asset.decimals, 18);
        assert!(!asset.is_active);

        let config = HostAssets::<Test>::get(0).unwrap();
        assert_eq!(config.host_id, 0);
        assert_eq!(config.min_amount, 100);
        assert_eq!(config.per_tx_cap, 1_000);

        assert_ok!(Bridge::configure_host_asset(
            RuntimeOrigin::signed(alice()),
            0,
            0,
            100,
            1_000,
            true,
        ));
        assert!(BridgeAssets::<Test>::get(0).unwrap().is_active);
    });
}

#[test]
fn host_asset_withdraw_enforces_min_and_cap() {
    new_test_ext().execute_with(|| {
        add_relayers(&[alice()]);
        assert_ok!(Bridge::create_host(
            RuntimeOrigin::signed(alice()),
            b"Alice Bridge".to_vec()
        ));
        assert_ok!(Bridge::register_host_asset(
            RuntimeOrigin::signed(alice()),
            0,
            SourceChain::Other(1),
            b"AVAX".to_vec(),
            b"Avalanche".to_vec(),
            b"AVAX".to_vec(),
            18,
            100,
            1_000,
        ));
        assert_ok!(Bridge::configure_host_asset(
            RuntimeOrigin::signed(alice()),
            0,
            0,
            100,
            1_000,
            true,
        ));
        assert_ok!(Bridge::set_host_paused(
            RuntimeOrigin::signed(alice()),
            0,
            false
        ));

        assert_ok!(Bridge::deposit(
            RuntimeOrigin::signed(alice()),
            0,
            500,
            bob(),
            b"avax-deposit-1".to_vec(),
            SourceChain::Other(1),
        ));
        assert_eq!(balance_of(0, bob()), 500);

        assert_noop!(
            Bridge::withdraw(
                RuntimeOrigin::signed(bob()),
                0,
                99,
                b"avax-dest".to_vec(),
                SourceChain::Other(1),
            ),
            Error::<Test>::BelowMinimum
        );
        assert_noop!(
            Bridge::withdraw(
                RuntimeOrigin::signed(bob()),
                0,
                1_001,
                b"avax-dest".to_vec(),
                SourceChain::Other(1),
            ),
            Error::<Test>::CapExceeded
        );
        assert_ok!(Bridge::withdraw(
            RuntimeOrigin::signed(bob()),
            0,
            500,
            b"avax-dest".to_vec(),
            SourceChain::Other(1),
        ));
        assert_eq!(balance_of(0, bob()), 0);
        let withdrawal = Bridge::get_withdrawal(&0).unwrap();
        assert_eq!(withdrawal.amount, 500);
    });
}

#[test]
fn host_pause_blocks_deposit_and_withdraw() {
    new_test_ext().execute_with(|| {
        add_relayers(&[alice()]);
        assert_ok!(Bridge::create_host(
            RuntimeOrigin::signed(alice()),
            b"Alice Bridge".to_vec()
        ));
        assert_ok!(Bridge::register_host_asset(
            RuntimeOrigin::signed(alice()),
            0,
            SourceChain::Other(1),
            b"AVAX".to_vec(),
            b"Avalanche".to_vec(),
            b"AVAX".to_vec(),
            18,
            100,
            1_000,
        ));
        assert_ok!(Bridge::configure_host_asset(
            RuntimeOrigin::signed(alice()),
            0,
            0,
            100,
            1_000,
            true,
        ));

        assert_noop!(
            Bridge::deposit(
                RuntimeOrigin::signed(alice()),
                0,
                500,
                bob(),
                b"avax-deposit-2".to_vec(),
                SourceChain::Other(1),
            ),
            Error::<Test>::HostPaused
        );

        assert_ok!(Bridge::set_host_paused(
            RuntimeOrigin::signed(alice()),
            0,
            false
        ));
        assert_ok!(Bridge::deposit(
            RuntimeOrigin::signed(alice()),
            0,
            500,
            bob(),
            b"avax-deposit-3".to_vec(),
            SourceChain::Other(1),
        ));

        assert_ok!(Bridge::set_host_paused(
            RuntimeOrigin::signed(alice()),
            0,
            true
        ));
        assert_noop!(
            Bridge::withdraw(
                RuntimeOrigin::signed(bob()),
                0,
                500,
                b"avax-dest".to_vec(),
                SourceChain::Other(1),
            ),
            Error::<Test>::HostPaused
        );
    });
}
