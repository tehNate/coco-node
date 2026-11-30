#![cfg(feature = "runtime-benchmarks")]

use crate::*;
use frame_benchmarking::v2::*;
use frame_system::RawOrigin;

#[benchmarks]
mod benchmarks {
    use super::*;

    #[benchmark]
    fn register_asset() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        #[extrinsic_call]
        _(RawOrigin::Root, SourceChain::Solana, b"EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v".to_vec(), b"USD Coin".to_vec(), b"USDC".to_vec(), 6u8);
        Ok(())
    }

    #[benchmark]
    fn deposit() -> Result<(), BenchmarkError> {
        let relayer = whitelisted_caller();
        BridgeAssets::<T>::insert(0u32, BridgeAssetInfo {
            source_chain: SourceChain::Solana,
            source_token_address: BoundedVec::try_from(b"addr".to_vec()).unwrap(),
            name: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            symbol: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            decimals: 6,
            is_active: true,
            total_bridged: 0,
        });
        Relayers::<T>::append(relayer.clone());
        #[extrinsic_call]
        _(RawOrigin::Signed(relayer), 0u32, 1_000_000u128.into(), caller.clone(), b"solanatxhash123".to_vec(), SourceChain::Solana);
        Ok(())
    }

    #[benchmark]
    fn withdraw() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        BridgeAssets::<T>::insert(0u32, BridgeAssetInfo {
            source_chain: SourceChain::Solana,
            source_token_address: BoundedVec::try_from(b"addr".to_vec()).unwrap(),
            name: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            symbol: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            decimals: 6,
            is_active: true,
            total_bridged: 1_000_000_000,
        });
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), 0u32, 100_000u128.into(), b"solana_dest".to_vec(), SourceChain::Solana);
        Ok(())
    }

    #[benchmark]
    fn complete_withdrawal() -> Result<(), BenchmarkError> {
        let relayer = whitelisted_caller();
        Relayers::<T>::append(relayer.clone());
        let caller = whitelisted_caller();
        PendingWithdrawals::<T>::insert(0u64, WithdrawalInfo {
            sender: caller,
            asset_id: 0,
            amount: 100_000,
            destination_address: BoundedVec::try_from(b"dest".to_vec()).unwrap(),
            destination_chain: SourceChain::Solana,
            status: TransferStatus::Pending,
            withdrawn_at: 1u32.into(),
        });
        WithdrawalNonce::<T>::set(1);
        #[extrinsic_call]
        _(RawOrigin::Signed(relayer), 0u64);
        Ok(())
    }

    impl_benchmark_test_suite!(Pallet, crate::mock::new_test_ext(), crate::mock::Test);
}
