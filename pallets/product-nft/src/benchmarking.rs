#![cfg(feature = "runtime-benchmarks")]

use crate::*;
use frame_benchmarking::v2::*;
use frame_system::RawOrigin;

#[benchmarks]
mod benchmarks {
    use super::*;

    #[benchmark]
    fn register_company() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), b"Test Corp".to_vec());
        Ok(())
    }

    #[benchmark]
    fn mint_product() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        Companies::<T>::insert(&caller, CompanyInfo {
            account: caller.clone(),
            name: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            is_active: true,
            registered_at: 1,
        });
        CompanyCount::<T>::set(1);
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), b"00012345678905".to_vec(), b"SN-001".to_vec(), b"BATCH-1".to_vec(), b"Widget".to_vec(), ProductCategory::Electronics);
        Ok(())
    }

    #[benchmark]
    fn transfer() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        let dest = whitelisted_caller();
        Companies::<T>::insert(&caller, CompanyInfo {
            account: caller.clone(),
            name: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            is_active: true,
            registered_at: 1,
        });
        CompanyCount::<T>::set(1);
        Products::<T>::insert(0u128, ProductNFT {
            product_id: 0,
            gtin: BoundedVec::try_from(b"GTIN".to_vec()).unwrap(),
            serial_number: BoundedVec::try_from(b"SN".to_vec()).unwrap(),
            batch_id: BoundedVec::try_from(b"B".to_vec()).unwrap(),
            name: BoundedVec::try_from(b"P".to_vec()).unwrap(),
            category: ProductCategory::Other,
            manufacturer: caller.clone(),
            manufactured_at: 1u32.into(),
            current_owner: caller.clone(),
            status: ProductStatus::InProduction,
            custody_chain: BoundedVec::default(),
            sale_price: None,
            warranty: None,
            drm: None,
        });
        NextProductId::<T>::set(1);
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), 0u128, dest, ProductStatus::InTransit, 0i32, 0i32, b"Loc".to_vec(), CustodyAction::Shipped);
        Ok(())
    }

    #[benchmark]
    fn sell_to_consumer() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        let consumer = whitelisted_caller();
        Companies::<T>::insert(&caller, CompanyInfo {
            account: caller.clone(),
            name: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            is_active: true,
            registered_at: 1,
        });
        CompanyCount::<T>::set(1);
        Products::<T>::insert(0u128, ProductNFT {
            product_id: 0,
            gtin: BoundedVec::try_from(b"GTIN".to_vec()).unwrap(),
            serial_number: BoundedVec::try_from(b"SN".to_vec()).unwrap(),
            batch_id: BoundedVec::try_from(b"B".to_vec()).unwrap(),
            name: BoundedVec::try_from(b"P".to_vec()).unwrap(),
            category: ProductCategory::Other,
            manufacturer: caller.clone(),
            manufactured_at: 1u32.into(),
            current_owner: caller.clone(),
            status: ProductStatus::InProduction,
            custody_chain: BoundedVec::default(),
            sale_price: None,
            warranty: None,
            drm: None,
        });
        NextProductId::<T>::set(1);
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), 0u128, consumer, 100_000u128.into(), 1000u32.into(), 0i32, 0i32, b"Store".to_vec());
        Ok(())
    }

    #[benchmark]
    fn list_for_sale() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        Companies::<T>::insert(&caller, CompanyInfo {
            account: caller.clone(),
            name: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            is_active: true,
            registered_at: 1,
        });
        CompanyCount::<T>::set(1);
        Products::<T>::insert(0u128, ProductNFT {
            product_id: 0,
            gtin: BoundedVec::try_from(b"GTIN".to_vec()).unwrap(),
            serial_number: BoundedVec::try_from(b"SN".to_vec()).unwrap(),
            batch_id: BoundedVec::try_from(b"B".to_vec()).unwrap(),
            name: BoundedVec::try_from(b"P".to_vec()).unwrap(),
            category: ProductCategory::Other,
            manufacturer: caller.clone(),
            manufactured_at: 1u32.into(),
            current_owner: caller.clone(),
            status: ProductStatus::Sold,
            custody_chain: BoundedVec::default(),
            sale_price: None,
            warranty: None,
            drm: None,
        });
        NextProductId::<T>::set(1);
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), 0u128, 500_000_000u128.into(), Some(5u8));
        Ok(())
    }

    #[benchmark]
    fn recall_product() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        Companies::<T>::insert(&caller, CompanyInfo {
            account: caller.clone(),
            name: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            is_active: true,
            registered_at: 1,
        });
        CompanyCount::<T>::set(1);
        Products::<T>::insert(0u128, ProductNFT {
            product_id: 0,
            gtin: BoundedVec::try_from(b"GTIN".to_vec()).unwrap(),
            serial_number: BoundedVec::try_from(b"SN".to_vec()).unwrap(),
            batch_id: BoundedVec::try_from(b"B".to_vec()).unwrap(),
            name: BoundedVec::try_from(b"P".to_vec()).unwrap(),
            category: ProductCategory::Other,
            manufacturer: caller.clone(),
            manufactured_at: 1u32.into(),
            current_owner: caller.clone(),
            status: ProductStatus::InProduction,
            custody_chain: BoundedVec::default(),
            sale_price: None,
            warranty: None,
            drm: None,
        });
        NextProductId::<T>::set(1);
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), 0u128, b"Safety defect".to_vec(), RecallAction::Return);
        Ok(())
    }

    #[benchmark]
    fn set_drm_config() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        Companies::<T>::insert(&caller, CompanyInfo {
            account: caller.clone(),
            name: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            is_active: true,
            registered_at: 1,
        });
        CompanyCount::<T>::set(1);
        Products::<T>::insert(0u128, ProductNFT {
            product_id: 0,
            gtin: BoundedVec::try_from(b"GTIN".to_vec()).unwrap(),
            serial_number: BoundedVec::try_from(b"SN".to_vec()).unwrap(),
            batch_id: BoundedVec::try_from(b"B".to_vec()).unwrap(),
            name: BoundedVec::try_from(b"P".to_vec()).unwrap(),
            category: ProductCategory::Other,
            manufacturer: caller.clone(),
            manufactured_at: 1u32.into(),
            current_owner: caller.clone(),
            status: ProductStatus::InProduction,
            custody_chain: BoundedVec::default(),
            sale_price: None,
            warranty: None,
            drm: None,
        });
        NextProductId::<T>::set(1);
        #[extrinsic_call]
        _(RawOrigin::Signed(caller), 0u128, DRMEnforcementType::LeaseToOwn, 1u32, 10u32);
        Ok(())
    }

    #[benchmark]
    fn provide_drm_consent() -> Result<(), BenchmarkError> {
        let caller = whitelisted_caller();
        let consumer = whitelisted_caller();
        Companies::<T>::insert(&caller, CompanyInfo {
            account: caller.clone(),
            name: BoundedVec::try_from(b"T".to_vec()).unwrap(),
            is_active: true,
            registered_at: 1,
        });
        CompanyCount::<T>::set(1);
        Products::<T>::insert(0u128, ProductNFT {
            product_id: 0,
            gtin: BoundedVec::try_from(b"GTIN".to_vec()).unwrap(),
            serial_number: BoundedVec::try_from(b"SN".to_vec()).unwrap(),
            batch_id: BoundedVec::try_from(b"B".to_vec()).unwrap(),
            name: BoundedVec::try_from(b"P".to_vec()).unwrap(),
            category: ProductCategory::Other,
            manufacturer: caller.clone(),
            manufactured_at: 1u32.into(),
            current_owner: consumer.clone(),
            status: ProductStatus::Sold,
            custody_chain: BoundedVec::default(),
            sale_price: Some(100_000u128.into()),
            warranty: None,
            drm: Some(DRMStatus {
                drm_config: DRMConfig { drm_enabled: true, enforcement_type: DRMEnforcementType::LeaseToOwn, payment_token_id: 1, max_feature_count: 10 },
                drm_state: DRMState::Unlocked,
                features: BoundedVec::default(),
                enforcement_history: BoundedVec::default(),
            }),
        });
        NextProductId::<T>::set(1);
        ProductDRM::<T>::insert(0u128, DRMStatus {
            drm_config: DRMConfig { drm_enabled: true, enforcement_type: DRMEnforcementType::LeaseToOwn, payment_token_id: 1, max_feature_count: 10 },
            drm_state: DRMState::Unlocked,
            features: BoundedVec::default(),
            enforcement_history: BoundedVec::default(),
        });
        #[extrinsic_call]
        _(RawOrigin::Signed(consumer), 0u128, 1u32.into());
        Ok(())
    }

    impl_benchmark_test_suite!(Pallet, crate::mock::new_test_ext(), crate::mock::Test);
}
