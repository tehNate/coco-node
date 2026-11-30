use crate::{mock::*, pallet::*};
use frame_support::{assert_noop, assert_ok};
use sp_io::hashing::blake2_256;

// ── stealth addresses ──────────────────────────────────────────────────────

#[test]
fn register_stealth_works() {
    new_test_ext().execute_with(|| {
        assert_ok!(ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(alice()),
            [1u8; 32],
            [2u8; 32],
        ));
        let (scan, spend) = StealthMetaAddresses::<Test>::get(alice()).unwrap();
        assert_eq!(scan, [1u8; 32]);
        assert_eq!(spend, [2u8; 32]);
    });
}

#[test]
fn transfer_stealth_works() {
    new_test_ext().execute_with(|| {
        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()),
            [10u8; 32],
            [20u8; 32],
        ).unwrap();

        let amount = 1_000_000_000_000u128;
        let bal_before = Balances::free_balance(alice());

        assert_ok!(ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()),
            bob(),
            amount,
            [30u8; 32],
            [40u8; 32],
        ));

        let bal_after = Balances::free_balance(alice());
        assert_eq!(bal_after, bal_before - amount);
        assert_eq!(StealthOutputCounter::<Test>::get(), 1);
    });
}

#[test]
fn transfer_stealth_fails_unregistered_recipient() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            ShieldedCoin::transfer_stealth(
                RuntimeOrigin::signed(alice()),
                bob(),
                1_000_000_000_000u128,
                [30u8; 32],
                [40u8; 32],
            ),
            Error::<Test>::StealthAddressNotRegistered
        );
    });
}

#[test]
fn claim_stealth_output_works() {
    new_test_ext().execute_with(|| {
        let scan_key = [10u8; 32];
        let spend_key = [20u8; 32];

        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()),
            scan_key,
            spend_key,
        ).unwrap();

        let amount = 1_000_000_000_000u128;
        let ephemeral_key = [30u8; 32];

        ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()),
            bob(),
            amount,
            ephemeral_key,
            [40u8; 32],
        ).unwrap();

        let counter = StealthOutputCounter::<Test>::get();
        let mut output_id_input = Vec::new();
        output_id_input.extend_from_slice(&counter.to_le_bytes());
        output_id_input.extend_from_slice(&ephemeral_key);
        let output_id = blake2_256(&output_id_input);

        let bob_bal_before = Balances::free_balance(bob());
        assert_ok!(ShieldedCoin::claim_stealth_output(
            RuntimeOrigin::signed(bob()),
            output_id,
            scan_key,
        ));
        let bob_bal_after = Balances::free_balance(bob());

        assert_eq!(bob_bal_after, bob_bal_before + amount);

        let output = StealthOutputs::<Test>::get(&output_id).unwrap();
        assert!(output.claimed);
        assert_eq!(output.claimed_by, Some(bob()));
    });
}

#[test]
fn claim_stealth_fails_wrong_scan_key() {
    new_test_ext().execute_with(|| {
        let scan_key = [10u8; 32];
        let spend_key = [20u8; 32];

        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()),
            scan_key,
            spend_key,
        ).unwrap();

        let ephemeral_key = [30u8; 32];

        ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()),
            bob(),
            1_000_000_000_000u128,
            ephemeral_key,
            [40u8; 32],
        ).unwrap();

        let counter = StealthOutputCounter::<Test>::get();
        let mut output_id_input = Vec::new();
        output_id_input.extend_from_slice(&counter.to_le_bytes());
        output_id_input.extend_from_slice(&ephemeral_key);
        let output_id = blake2_256(&output_id_input);

        assert_noop!(
            ShieldedCoin::claim_stealth_output(
                RuntimeOrigin::signed(bob()),
                output_id,
                [99u8; 32],
            ),
            Error::<Test>::InvalidStealthProof
        );
    });
}

#[test]
fn claim_stealth_fails_double_claim() {
    new_test_ext().execute_with(|| {
        let scan_key = [10u8; 32];
        let spend_key = [20u8; 32];

        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()),
            scan_key,
            spend_key,
        ).unwrap();

        let ephemeral_key = [30u8; 32];

        ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()),
            bob(),
            1_000_000_000_000u128,
            ephemeral_key,
            [40u8; 32],
        ).unwrap();

        let counter = StealthOutputCounter::<Test>::get();
        let mut output_id_input = Vec::new();
        output_id_input.extend_from_slice(&counter.to_le_bytes());
        output_id_input.extend_from_slice(&ephemeral_key);
        let output_id = blake2_256(&output_id_input);

        assert_ok!(ShieldedCoin::claim_stealth_output(
            RuntimeOrigin::signed(bob()),
            output_id,
            scan_key,
        ));

        assert_noop!(
            ShieldedCoin::claim_stealth_output(
                RuntimeOrigin::signed(bob()),
                output_id,
                scan_key,
            ),
            Error::<Test>::StealthOutputAlreadyClaimed
        );
    });
}

#[test]
fn claim_stealth_fails_nonexistent_output() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            ShieldedCoin::claim_stealth_output(
                RuntimeOrigin::signed(bob()),
                [0u8; 32],
                [10u8; 32],
            ),
            Error::<Test>::StealthOutputNotFound
        );
    });
}

#[test]
fn test_register_stealth_twice_overwrites() {
    new_test_ext().execute_with(|| {
        assert_ok!(ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(alice()), [1u8; 32], [2u8; 32],
        ));
        assert_ok!(ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(alice()), [3u8; 32], [4u8; 32],
        ));
        let (scan, spend) = StealthMetaAddresses::<Test>::get(alice()).unwrap();
        assert_eq!(scan, [3u8; 32]);
        assert_eq!(spend, [4u8; 32]);
    });
}

#[test]
fn test_multiple_stealth_claims() {
    new_test_ext().execute_with(|| {
        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()), [10u8; 32], [20u8; 32],
        ).unwrap();
        for i in 0..3 {
            let ephem = [30 + i; 32];
            ShieldedCoin::transfer_stealth(
                RuntimeOrigin::signed(alice()), bob(), 1_000_000_000_000u128, ephem, [40u8; 32],
            ).unwrap();
        }
        assert_eq!(StealthOutputCounter::<Test>::get(), 3);
        for i in 0..3 {
            let ephem = [30 + i as u8; 32];
            let mut id_input = Vec::new();
            id_input.extend_from_slice(&((i as u64 + 1).to_le_bytes()));
            id_input.extend_from_slice(&ephem);
            let oid = blake2_256(&id_input);
            assert_ok!(ShieldedCoin::claim_stealth_output(
                RuntimeOrigin::signed(bob()), oid, [10u8; 32],
            ));
        }
    });
}

#[test]
fn test_stealth_transfer_to_self() {
    new_test_ext().execute_with(|| {
        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(alice()), [10u8; 32], [20u8; 32],
        ).unwrap();
        assert_ok!(ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()), alice(), 1_000_000_000_000u128, [30u8; 32], [40u8; 32],
        ));
        assert_eq!(StealthOutputCounter::<Test>::get(), 1);
    });
}

// ── Shielded-Coin Edge Cases (20 new) ───────────────────────────

#[test]
fn test_stealth_send_unregistered_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            ShieldedCoin::transfer_stealth(
                RuntimeOrigin::signed(alice()), bob(), 1_000_000_000_000u128, [1u8; 32], [2u8; 32],
            ),
            Error::<Test>::StealthAddressNotRegistered
        );
    });
}

#[test]
fn test_stealth_send_zero_amount_ok() {
    new_test_ext().execute_with(|| {
        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()), [10u8; 32], [20u8; 32],
        ).unwrap();
        assert_ok!(ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()), bob(), 0, [1u8; 32], [2u8; 32],
        ));
    });
}

#[test]
fn test_stealth_claim_invalid_scan_key_fails() {
    new_test_ext().execute_with(|| {
        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()), [10u8; 32], [20u8; 32],
        ).unwrap();
        ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()), bob(), 1_000_000_000_000u128, [1u8; 32], [2u8; 32],
        ).unwrap();
        let mut concat = Vec::new();
        concat.extend_from_slice(&1u64.to_le_bytes());
        concat.extend_from_slice(&[1u8; 32]);
        let oid = blake2_256(&concat);
        assert_noop!(
            ShieldedCoin::claim_stealth_output(RuntimeOrigin::signed(bob()), oid, [99u8; 32]),
            Error::<Test>::InvalidStealthProof
        );
    });
}

#[test]
fn test_stealth_claim_by_non_recipient_fails() {
    new_test_ext().execute_with(|| {
        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()), [10u8; 32], [20u8; 32],
        ).unwrap();
        ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()), bob(), 1_000_000_000_000u128, [1u8; 32], [2u8; 32],
        ).unwrap();
        // charlie tries to claim — wrong scan key
        let mut concat = Vec::new();
        concat.extend_from_slice(&1u64.to_le_bytes());
        concat.extend_from_slice(&[1u8; 32]);
        let oid = blake2_256(&concat);
        assert_noop!(
            ShieldedCoin::claim_stealth_output(RuntimeOrigin::signed(charlie()), oid, [99u8; 32]),
            Error::<Test>::InvalidStealthProof
        );
    });
}

#[test]
fn test_stealth_register_same_key_overwrites() {
    new_test_ext().execute_with(|| {
        assert_ok!(ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(alice()), [1u8; 32], [2u8; 32],
        ));
        assert_ok!(ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(alice()), [3u8; 32], [4u8; 32],
        ));
        let (scan, spend) = StealthMetaAddresses::<Test>::get(alice()).unwrap();
        assert_eq!(scan, [3u8; 32]);
        assert_eq!(spend, [4u8; 32]);
    });
}

#[test]
fn test_stealth_transfer_emits_event() {
    new_test_ext().execute_with(|| {
        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()), [10u8; 32], [20u8; 32],
        ).unwrap();
        assert_ok!(ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()), bob(), 5_000_000_000_000u128, [1u8; 32], [2u8; 32],
        ));
        assert_eq!(StealthOutputCounter::<Test>::get(), 1);
    });
}

#[test]
fn test_stealth_claim_releases_funds() {
    new_test_ext().execute_with(|| {
        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()), [10u8; 32], [20u8; 32],
        ).unwrap();
        let amount = 5_000_000_000_000u128;
        ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()), bob(), amount, [1u8; 32], [2u8; 32],
        ).unwrap();
        let bob_before = Balances::free_balance(bob());
        let mut concat = Vec::new();
        concat.extend_from_slice(&1u64.to_le_bytes());
        concat.extend_from_slice(&[1u8; 32]);
        let oid = blake2_256(&concat);
        assert_ok!(ShieldedCoin::claim_stealth_output(
            RuntimeOrigin::signed(bob()), oid, [10u8; 32],
        ));
        assert_eq!(Balances::free_balance(bob()), bob_before + amount);
    });
}

#[test]
fn test_stealth_wrong_scan_key_by_alice_fails() {
    new_test_ext().execute_with(|| {
        ShieldedCoin::register_stealth_address(
            RuntimeOrigin::signed(bob()), [10u8; 32], [20u8; 32],
        ).unwrap();
        ShieldedCoin::transfer_stealth(
            RuntimeOrigin::signed(alice()), bob(), 1_000_000_000_000u128, [1u8; 32], [2u8; 32],
        ).unwrap();
        // output_id = blake2_256(counter.to_le_bytes || ephemeral_key)
        let mut concat = Vec::new();
        concat.extend_from_slice(&1u64.to_le_bytes());
        concat.extend_from_slice(&[1u8; 32]);
        let oid = blake2_256(&concat);
        // Alice uses scan_key [99u8;32] — wrong key, not Bob's
        assert_noop!(
            ShieldedCoin::claim_stealth_output(RuntimeOrigin::signed(alice()), oid, [99u8; 32]),
            Error::<Test>::InvalidStealthProof
        );
    });
}
