#![cfg(feature = "runtime-benchmarks")]

use crate::*;
use frame_benchmarking::v2::*;
use frame_system::RawOrigin;

#[benchmarks]
mod benchmarks {
    use super::*;

    #[benchmark]
    fn create_payg_plan() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), 0u128, 100_000u128.into(), 14400u32.into());
        Ok(())
    }

    #[benchmark]
    fn payg_make_payment() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        let plan_owner = whitelisted_caller();
        PaygPlans::<T>::insert(&0u128, PaygPlan {
            product_id: 0,
            owner: caller.clone().into(),
            payment_amount: 100_000u128.into(),
            access_period_blocks: 14400u32.into(),
            current_access_until: 1u32.into(),
            total_paid: 0u128.into(),
            is_active: true,
        });
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), 0u128);
        Ok(())
    }

    #[benchmark]
    fn start_lease() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), 0u128, 1_000_000u128.into(), 10u32);
        Ok(())
    }

    #[benchmark]
    fn start_subscription() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), 0u128, SubscriptionTier::Basic, 100_000u128.into(), 14400u32.into());
        Ok(())
    }

    #[benchmark]
    fn create_loan() -> Result<(), BenchmarkError> {
        let lender = whitelisted_caller();
        let borrower = whitelisted_caller();
        #[extrinsic_call]
        _(RawOrigin::Signed(lender), 0u128, borrower, 1_000_000u128.into(), Permill::from_percent(10), 43200u32.into());
        Ok(())
    }

    #[benchmark]
    fn batch_settle() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), vec![0u128, 1u128, 2u128], vec![100_000u128.into(), 200_000u128.into(), 300_000u128.into()], caller.clone().into());
        Ok(())
    }

    impl_benchmark_test_suite!(Pallet, crate::mock::new_test_ext(), crate::mock::Test);
}
