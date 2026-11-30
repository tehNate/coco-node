#![cfg(feature = "runtime-benchmarks")]

use crate::*;
use frame_benchmarking::v2::*;
use frame_system::RawOrigin;

#[benchmarks]
mod benchmarks {
    use super::*;

    #[benchmark]
    fn register_stealth_address() -> Result<(), BenchmarkError> {
        let caller: T::AccountId = whitelisted_caller();
        let scan_key = [2u8; 32];
        let spend_key = [3u8; 32];
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), scan_key, spend_key);
        Ok(())
    }

    #[benchmark]
    fn transfer_stealth() -> Result<(), BenchmarkError> {
        let caller: T::AccountId = whitelisted_caller();
        let recipient: T::AccountId = account("recipient", 0, 0);
        let amount = T::Balance::from(1_000_000_000_000u128);
        let ephemeral_key = [4u8; 32];
        let encrypted = [5u8; 32];

        StealthMetaAddresses::<T>::insert(&recipient, ([2u8; 32], [3u8; 32]));

        #[extrinsic_call]
        _(RawOrigin::Signed(caller), recipient, amount, ephemeral_key, encrypted);
        Ok(())
    }

    #[benchmark]
    fn claim_stealth_output() -> Result<(), BenchmarkError> {
        let caller: T::AccountId = whitelisted_caller();
        let scan_key = [2u8; 32];
        let ephemeral_key = [4u8; 32];

        let mut view_tag_input = [0u8; 64];
        view_tag_input[0..32].copy_from_slice(&scan_key);
        view_tag_input[32..64].copy_from_slice(&ephemeral_key);
        let view_tag_hash = sp_io::hashing::blake2_256(&view_tag_input);
        let view_tag = view_tag_hash[0];

        let output_id = sp_io::hashing::blake2_256(&[0u8; 40]);

        StealthOutputs::<T>::insert(&output_id, StealthOutput::<T> {
            amount: T::Balance::from(1_000_000_000_000u128),
            recipient_view_tag: view_tag,
            ephemeral_key,
            encrypted_recipient: [5u8; 32],
            claimed: false,
            claimed_by: None,
        });

        #[extrinsic_call]
        _(RawOrigin::Signed(caller), output_id, scan_key);
        Ok(())
    }

    impl_benchmark_test_suite!(Pallet, crate::mock::new_test_ext(), crate::mock::Test);
}
