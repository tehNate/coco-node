#![cfg(feature = "runtime-benchmarks")]

use crate::*;
use frame_benchmarking::v2::*;
use frame_system::RawOrigin;

#[benchmarks]
mod benchmarks {
    use super::*;

    #[benchmark]
    fn create_agreement() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        let tenant = whitelisted_caller();
        #[extrinsic_call]
        _(RawOrigin::Signed(caller.clone()), tenant, 0u128, 100_000u128.into(), 500_000u128.into(), 43200u32.into(), 7200u32.into(), Permill::from_percent(5));
        Ok(())
    }

    #[benchmark]
    fn accept_agreement() -> Result<(), BenchmarkError> {
        let landlord = whitelisted_caller();
        let tenant = whitelisted_caller();
        let id = 1u64;
        RentalAgreements::<T>::insert(id, RentalAgreement {
            id, landlord: landlord.clone(), tenant: tenant.clone(),
            property_id: 0, monthly_rent: 100_000u128.into(), security_deposit: 500_000u128.into(),
            deposit_held: false, start_block: 1u32.into(), end_block: None,
            notice_period_blocks: 43200u32.into(), grace_period_blocks: 7200u32.into(),
            late_fee_rate: Permill::from_percent(5),
            last_paid_block: 1u32.into(), total_paid: 0u128.into(),
            status: RentalStatus::Pending,
        });
        RentalCount::<T>::set(2);
        #[extrinsic_call]
        _(RawOrigin::Signed(tenant), id);
        Ok(())
    }

    #[benchmark]
    fn pay_rent() -> Result<(), BenchmarkError> {
        let landlord = whitelisted_caller();
        let tenant = whitelisted_caller();
        let id = 1u64;
        RentalAgreements::<T>::insert(id, RentalAgreement {
            id, landlord, tenant: tenant.clone(),
            property_id: 0, monthly_rent: 100_000u128.into(), security_deposit: 500_000u128.into(),
            deposit_held: true, start_block: 1u32.into(), end_block: None,
            notice_period_blocks: 43200u32.into(), grace_period_blocks: 7200u32.into(),
            late_fee_rate: Permill::from_percent(5),
            last_paid_block: 1u32.into(), total_paid: 100_000u128.into(),
            status: RentalStatus::Active,
        });
        RentalCount::<T>::set(2);
        #[extrinsic_call]
        _(RawOrigin::Signed(tenant), id);
        Ok(())
    }

    #[benchmark]
    fn trigger_late() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        let id = 1u64;
        RentalAgreements::<T>::insert(id, RentalAgreement {
            id, landlord: caller.clone(), tenant: caller.clone(),
            property_id: 0, monthly_rent: 100_000u128.into(), security_deposit: 500_000u128.into(),
            deposit_held: true, start_block: 1u32.into(), end_block: None,
            notice_period_blocks: 43200u32.into(), grace_period_blocks: 1u32.into(),
            late_fee_rate: Permill::from_percent(5),
            last_paid_block: 1u32.into(), total_paid: 100_000u128.into(),
            status: RentalStatus::Active,
        });
        frame_system::Pallet::<T>::set_block_number(10u32.into());
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), id);
        Ok(())
    }

    #[benchmark]
    fn vacate() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        let id = 1u64;
        RentalAgreements::<T>::insert(id, RentalAgreement {
            id, landlord: caller.clone(), tenant: caller.clone(),
            property_id: 0, monthly_rent: 100_000u128.into(), security_deposit: 500_000u128.into(),
            deposit_held: true, start_block: 1u32.into(), end_block: None,
            notice_period_blocks: 43200u32.into(), grace_period_blocks: 7200u32.into(),
            late_fee_rate: Permill::from_percent(5),
            last_paid_block: 1u32.into(), total_paid: 100_000u128.into(),
            status: RentalStatus::Active,
        });
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), id);
        Ok(())
    }

    impl_benchmark_test_suite!(Pallet, crate::mock::new_test_ext(), crate::mock::Test);
}
