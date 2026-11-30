use super::*;
use frame_benchmarking::v2::*;
use frame_system::RawOrigin;

#[benchmarks]
mod benchmarks {
    use super::*;

    #[benchmark]
    fn create_pool() -> Result<(), BenchmarkError> {
        let caller: T::AccountId = whitelisted_caller();
        #[cfg(test)]
        let pool_name = b"bench-pool".to_vec();
        #[cfg(not(test))]
        let pool_name = b"bench-pool".to_vec();
        <T as Config>::Assets::create(
            <T as Config>::NativeAssetId::get() + 1,
            caller.clone(),
            true,
            1u32.into(),
        )?;
        <T as Config>::Assets::create(
            <T as Config>::NativeAssetId::get() + 2,
            caller.clone(),
            true,
            1u32.into(),
        )?;
        let asset_0 = <T as Config>::NativeAssetId::get() + 1;
        let asset_1 = <T as Config>::NativeAssetId::get() + 2;
        let name = pool_name;
        let fee = Permill::from_percent(25);
        #[extrinsic_call]
        create_pool(RawOrigin::Signed(caller), asset_0, asset_1, name, fee);
        Ok(())
    }

    #[benchmark]
    fn add_liquidity() -> Result<(), BenchmarkError> {
        let caller: T::AccountId = whitelisted_caller();
        #[extrinsic_call]
        add_liquidity(RawOrigin::Signed(caller), 0, 1000u32.into(), 1000u32.into(), 1u32.into(), 1u32.into());
        Ok(())
    }

    #[benchmark]
    fn remove_liquidity() -> Result<(), BenchmarkError> {
        let caller: T::AccountId = whitelisted_caller();
        #[extrinsic_call]
        remove_liquidity(RawOrigin::Signed(caller), 0, 100u32.into(), 1u32.into(), 1u32.into());
        Ok(())
    }

    #[benchmark]
    fn swap_exact_input() -> Result<(), BenchmarkError> {
        let caller: T::AccountId = whitelisted_caller();
        #[extrinsic_call]
        swap_exact_input(RawOrigin::Signed(caller), 0, 0u32, 100u32.into(), 1u32.into());
        Ok(())
    }

    #[benchmark]
    fn swap_exact_output() -> Result<(), BenchmarkError> {
        let caller: T::AccountId = whitelisted_caller();
        #[extrinsic_call]
        swap_exact_output(RawOrigin::Signed(caller), 0, 0u32, 100u32.into(), 1000u32.into());
        Ok(())
    }

    #[benchmark]
    fn deactivate_pool() -> Result<(), BenchmarkError> {
        #[extrinsic_call]
        deactivate_pool(RawOrigin::Root, 0);
        Ok(())
    }

    impl_benchmark_test_suite!(Pallet, crate::mock::new_test_ext(), crate::mock::Test);
}
