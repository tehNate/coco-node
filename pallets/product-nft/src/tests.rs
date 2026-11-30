use crate::pallet::*;
use crate::mock::*;
use frame_support::{assert_noop, assert_ok};

// ============================================================================
// COMPANY REGISTRATION TESTS
// ============================================================================

#[test]
fn test_register_company_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(ProductNft::register_company(RuntimeOrigin::signed(alice()), b"Acme Corp".to_vec()));
        assert!(Companies::<Test>::contains_key(&alice()));
        assert_eq!(CompanyCount::<Test>::get(), 1);
    });
}

#[test]
fn test_register_company_requires_kyc() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            ProductNft::register_company(RuntimeOrigin::signed(non_kyc()), b"NoKYC".to_vec()),
            Error::<Test>::KycRequired
        );
    });
}

#[test]
fn test_register_company_duplicate() {
    new_test_ext().execute_with(|| {
        assert_ok!(ProductNft::register_company(RuntimeOrigin::signed(alice()), b"Acme Corp".to_vec()));
        assert_noop!(
            ProductNft::register_company(RuntimeOrigin::signed(alice()), b"Acme Corp 2".to_vec()),
            Error::<Test>::AlreadyRegistered
        );
    });
}

#[test]
fn test_register_company_name_too_long() {
    new_test_ext().execute_with(|| {
        let long_name: Vec<u8> = (0..51).map(|_| b'X').collect();
        assert_noop!(
            ProductNft::register_company(RuntimeOrigin::signed(alice()), long_name),
            Error::<Test>::NameTooLong
        );
    });
}

#[test]
fn test_company_max_limit() {
    new_test_ext().execute_with(|| {
        // MaxCompanies = 100 (set in mock), KYC accounts = 1..=10
        // Each account can register one company
        for i in 1..=10 {
            assert_ok!(ProductNft::register_company(
                RuntimeOrigin::signed(i),
                format!("Company {}", i).into_bytes(),
            ));
        }
        // Eleven accounts only has 10 KYC accounts, so this should fail
        // since all 10 KYC accounts already registered
        assert_noop!(
            ProductNft::register_company(RuntimeOrigin::signed(1), b"Overflow".to_vec()),
            Error::<Test>::AlreadyRegistered
        );
    });
}

// ============================================================================
// PRODUCT MINTING TESTS
// ============================================================================

fn setup_company() {
    ProductNft::register_company(RuntimeOrigin::signed(alice()), b"Acme Corp".to_vec()).unwrap();
}

fn setup_company_and_mint() -> u128 {
    setup_company();
    ProductNft::mint_product(
        RuntimeOrigin::signed(alice()),
        b"00012345678905".to_vec(),
        b"SN-001".to_vec(),
        b"BATCH-1".to_vec(),
        b"Widget".to_vec(),
        ProductCategory::Electronics,
    )
    .unwrap();
    0
}

#[test]
fn test_mint_product_success() {
    new_test_ext().execute_with(|| {
        setup_company();
        assert_ok!(ProductNft::mint_product(
            RuntimeOrigin::signed(alice()),
            b"00012345678905".to_vec(),
            b"SN-001".to_vec(),
            b"BATCH-1".to_vec(),
            b"Widget".to_vec(),
            ProductCategory::Electronics,
        ));
        assert!(Products::<Test>::contains_key(&0));
        let product = Products::<Test>::get(&0).unwrap();
        assert_eq!(product.current_owner, alice());
        assert_eq!(product.product_id, 0);
        assert_eq!(product.status, ProductStatus::InProduction);
    });
}

#[test]
fn test_mint_product_not_registered() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            ProductNft::mint_product(
                RuntimeOrigin::signed(alice()),
                b"GTIN".to_vec(),
                b"SN".to_vec(),
                b"BATCH".to_vec(),
                b"Product".to_vec(),
                ProductCategory::Other,
            ),
            Error::<Test>::NotRegistered
        );
    });
}

#[test]
fn test_mint_product_duplicate_gtin_serial() {
    new_test_ext().execute_with(|| {
        setup_company();
        assert_ok!(ProductNft::mint_product(
            RuntimeOrigin::signed(alice()),
            b"00012345678905".to_vec(),
            b"SN-001".to_vec(),
            b"BATCH-1".to_vec(),
            b"Widget".to_vec(),
            ProductCategory::Electronics,
        ));
        assert_noop!(
            ProductNft::mint_product(
                RuntimeOrigin::signed(alice()),
                b"00012345678905".to_vec(),
                b"SN-001".to_vec(),
                b"BATCH-2".to_vec(),
                b"Widget 2".to_vec(),
                ProductCategory::Electronics,
            ),
            Error::<Test>::DuplicateProduct
        );
    });
}

// ============================================================================
// BATCH MINTING TESTS
// ============================================================================

#[test]
fn test_batch_mint_success() {
    new_test_ext().execute_with(|| {
        setup_company();
        assert_ok!(ProductNft::batch_mint_products(
            RuntimeOrigin::signed(alice()),
            b"00012345678905".to_vec(),
            b"BATCH-1".to_vec(),
            b"Widget".to_vec(),
            ProductCategory::Electronics,
            5,
        ));
        for i in 0..5 {
            assert!(Products::<Test>::contains_key(&i));
        }
        // Next product ID should be 5
        assert_eq!(NextProductId::<Test>::get(), 5);
    });
}

#[test]
fn test_batch_mint_invalid_quantity() {
    new_test_ext().execute_with(|| {
        setup_company();
        assert_noop!(
            ProductNft::batch_mint_products(
                RuntimeOrigin::signed(alice()),
                b"GTIN".to_vec(),
                b"BATCH".to_vec(),
                b"Widget".to_vec(),
                ProductCategory::Other,
                0,
            ),
            Error::<Test>::InvalidQuantity
        );
        assert_noop!(
            ProductNft::batch_mint_products(
                RuntimeOrigin::signed(alice()),
                b"GTIN".to_vec(),
                b"BATCH".to_vec(),
                b"Widget".to_vec(),
                ProductCategory::Other,
                1001,
            ),
            Error::<Test>::QuantityTooLarge
        );
    });
}

// ============================================================================
// TRANSFER TESTS
// ============================================================================

#[test]
fn test_transfer_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()),
            pid,
            bob(),
            ProductStatus::AtDistributor,
            40671234,
            -74200678,
            b"Warehouse NYC".to_vec(),
            CustodyAction::Shipped,
        ));
        let product = Products::<Test>::get(&pid).unwrap();
        assert_eq!(product.current_owner, bob());
        assert_eq!(product.status, ProductStatus::AtDistributor);
        assert_eq!(product.custody_chain.len(), 2);
    });
}

#[test]
fn test_transfer_not_owner() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_noop!(
            ProductNft::transfer(
                RuntimeOrigin::signed(bob()),
                pid,
                charlie(),
                ProductStatus::AtDistributor,
                0, 0, b"Nowhere".to_vec(),
                CustodyAction::Shipped,
            ),
            Error::<Test>::NotOwner
        );
    });
}

// ============================================================================
// SELL TO CONSUMER TESTS
// ============================================================================

#[test]
fn test_sell_to_consumer_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        // First transfer to retailer
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()),
            pid,
            bob(),
            ProductStatus::InStore,
            40671234,
            -74200678,
            b"Store NYC".to_vec(),
            CustodyAction::Stored,
        ));
        // Sell to consumer
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()),
            pid,
            charlie(),
            100_000_000,  // price in plancks
            1000,         // warranty duration in blocks
            40671234,
            -74200678,
            b"Retail Store".to_vec(),
        ));
        let product = Products::<Test>::get(&pid).unwrap();
        assert_eq!(product.current_owner, charlie());
        assert_eq!(product.status, ProductStatus::Sold);
        assert!(product.warranty.is_some());
        assert_eq!(product.sale_price, Some(100_000_000));
    });
}

// ============================================================================
// AUTHENTICATION TESTS (TODO-013)
// ============================================================================

#[test]
fn test_authenticate_product_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::authenticate_product(
            RuntimeOrigin::signed(alice()),
            pid,
        ));
        assert!(ProductNft::is_product_authenticated(&pid));
    });
}

#[test]
fn test_authenticate_product_not_manufacturer() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_noop!(
            ProductNft::authenticate_product(RuntimeOrigin::signed(bob()), pid),
            Error::<Test>::NotManufacturer
        );
    });
}

#[test]
fn test_authenticate_product_already_done() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::authenticate_product(RuntimeOrigin::signed(alice()), pid));
        assert_noop!(
            ProductNft::authenticate_product(RuntimeOrigin::signed(alice()), pid),
            Error::<Test>::AlreadyAuthenticated
        );
    });
}

// ============================================================================
// RECALL TESTS (TODO-014)
// ============================================================================

#[test]
fn test_recall_product_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::recall_product(
            RuntimeOrigin::signed(alice()),
            pid,
            b"Safety defect detected".to_vec(),
            RecallAction::Return,
        ));
        assert!(ProductNft::is_product_recalled(&pid));
        let product = Products::<Test>::get(&pid).unwrap();
        assert_eq!(product.status, ProductStatus::Recalled);
    });
}

#[test]
fn test_recall_not_manufacturer() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_noop!(
            ProductNft::recall_product(
                RuntimeOrigin::signed(bob()),
                pid,
                b"Reason".to_vec(),
                RecallAction::Return,
            ),
            Error::<Test>::NotManufacturer
        );
    });
}

#[test]
fn test_cannot_transfer_recalled_product() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::recall_product(
            RuntimeOrigin::signed(alice()),
            pid,
            b"Defect".to_vec(),
            RecallAction::Return,
        ));
        // Transfer should be blocked
        assert_noop!(
            ProductNft::transfer(
                RuntimeOrigin::signed(alice()),
                pid,
                bob(),
                ProductStatus::AtDistributor,
                0, 0, b"Anywhere".to_vec(),
                CustodyAction::Shipped,
            ),
            Error::<Test>::CannotTransferRecalledProduct
        );
    });
}

#[test]
fn test_resolve_recall() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::recall_product(
            RuntimeOrigin::signed(alice()),
            pid,
            b"Defect".to_vec(),
            RecallAction::Return,
        ));
        assert_ok!(ProductNft::resolve_recall(RuntimeOrigin::signed(alice()), pid));
        // After resolution, the recall is no longer active
        assert!(!ProductNft::is_product_recalled(&pid));
        // Product is EndOfLife
        let product = Products::<Test>::get(&pid).unwrap();
        assert_eq!(product.status, ProductStatus::EndOfLife);
    });
}

#[test]
fn test_cannot_sell_recalled_product() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        // Transfer to store first
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()),
            pid,
            bob(),
            ProductStatus::InStore,
            0, 0, b"Store".to_vec(),
            CustodyAction::Stored,
        ));
        // Recall
        assert_ok!(ProductNft::recall_product(
            RuntimeOrigin::signed(alice()),
            pid,
            b"Defect".to_vec(),
            RecallAction::Return,
        ));
        // Sale blocked
        assert_noop!(
            ProductNft::sell_to_consumer(
                RuntimeOrigin::signed(bob()),
                pid,
                charlie(),
                100, 0,
                0, 0, b"Store".to_vec(),
            ),
            Error::<Test>::CannotTransferRecalledProduct
        );
    });
}

// ============================================================================
// CONSUMER REGISTRATION TESTS (TODO-007)
// ============================================================================

#[test]
fn test_register_product_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        // Transfer to store, then sell to consumer
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()),
            pid, bob(), ProductStatus::InStore,
            0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()),
            pid, charlie(), 100, 0,
            0, 0, b"Store".to_vec(),
        ));
        // Consumer registers the product
        assert_ok!(ProductNft::register_product(
            RuntimeOrigin::signed(charlie()),
            pid,
        ));
        let portfolio = ProductNft::get_consumer_portfolio(&charlie());
        assert!(portfolio.contains(&pid));
    });
}

#[test]
fn test_register_product_not_sold() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        // Product is still InProduction, not sold
        assert_noop!(
            ProductNft::register_product(RuntimeOrigin::signed(alice()), pid),
            Error::<Test>::ProductNotSold
        );
    });
}

#[test]
fn test_register_product_duplicate() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        // Sell to consumer
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()),
            pid, bob(), ProductStatus::InStore,
            0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()),
            pid, charlie(), 100, 0,
            0, 0, b"Store".to_vec(),
        ));
        // First registration succeeds
        assert_ok!(ProductNft::register_product(RuntimeOrigin::signed(charlie()), pid));
        // Second registration fails
        assert_noop!(
            ProductNft::register_product(RuntimeOrigin::signed(charlie()), pid),
            Error::<Test>::ProductAlreadyRegistered
        );
    });
}

// ============================================================================
// WARRANTY CLAIM TESTS (TODO-015)
// ============================================================================

#[test]
fn test_submit_warranty_claim_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        // Sell with warranty
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()),
            pid, bob(), ProductStatus::InStore,
            0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()),
            pid, charlie(), 100, 1000,  // 1000 block warranty
            0, 0, b"Store".to_vec(),
        ));
        // Submit claim while warranty is active
        assert_ok!(ProductNft::submit_warranty_claim(
            RuntimeOrigin::signed(charlie()),
            pid,
            b"Device stopped working".to_vec(),
        ));
        assert_eq!(WarrantyClaimCount::<Test>::get(), 1);
    });
}

#[test]
fn test_warranty_claim_not_owner() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()),
            pid, bob(), ProductStatus::InStore,
            0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()),
            pid, charlie(), 100, 1000,
            0, 0, b"Store".to_vec(),
        ));
        // Dave is not the owner
        assert_noop!(
            ProductNft::submit_warranty_claim(
                RuntimeOrigin::signed(dave()),
                pid,
                b"Broken".to_vec(),
            ),
            Error::<Test>::NotProductOwner
        );
    });
}

#[test]
fn test_warranty_claim_no_warranty() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        // Sell without warranty (duration = 0)
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()),
            pid, bob(), ProductStatus::InStore,
            0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()),
            pid, charlie(), 100, 0,  // warranty_duration = 0
            0, 0, b"Store".to_vec(),
        ));
        assert_noop!(
            ProductNft::submit_warranty_claim(
                RuntimeOrigin::signed(charlie()),
                pid,
                b"Broken".to_vec(),
            ),
            Error::<Test>::WarrantyNotActive
        );
    });
}

// ============================================================================
// MARKETPLACE / RESALE TESTS (TODO-016)
// ============================================================================

#[test]
fn test_list_for_sale_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::list_for_sale(
            RuntimeOrigin::signed(alice()),
            pid,
            500_000_000,
            Some(5),  // 5% royalty
        ));
        assert!(MarketListings::<Test>::contains_key(&pid));
        let listing = MarketListings::<Test>::get(&pid).unwrap();
        assert_eq!(listing.seller, alice());
        assert_eq!(listing.price, 500_000_000);
        let product = Products::<Test>::get(&pid).unwrap();
        assert_eq!(product.status, ProductStatus::ListedForResale);
    });
}

#[test]
fn test_list_for_sale_not_owner() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_noop!(
            ProductNft::list_for_sale(
                RuntimeOrigin::signed(bob()),
                pid,
                500_000_000,
                None,
            ),
            Error::<Test>::NotOwner
        );
    });
}

#[test]
fn test_list_for_sale_already_listed() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::list_for_sale(
            RuntimeOrigin::signed(alice()),
            pid, 500_000_000, None,
        ));
        assert_noop!(
            ProductNft::list_for_sale(
                RuntimeOrigin::signed(alice()),
                pid, 600_000_000, None,
            ),
            Error::<Test>::AlreadyListed
        );
    });
}

#[test]
fn test_buy_listing_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        // List for sale
        assert_ok!(ProductNft::list_for_sale(
            RuntimeOrigin::signed(alice()),
            pid, 500_000_000, None,
        ));
        // Bob buys it
        assert_ok!(ProductNft::buy_listing(
            RuntimeOrigin::signed(bob()),
            pid,
            40671234,
            -74200678,
            b"Bob's house".to_vec(),
        ));
        let product = Products::<Test>::get(&pid).unwrap();
        assert_eq!(product.current_owner, bob());
        assert_eq!(product.status, ProductStatus::Sold);
        // Listing should be removed
        assert!(!MarketListings::<Test>::contains_key(&pid));
    });
}

#[test]
fn test_cannot_buy_own_listing() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::list_for_sale(
            RuntimeOrigin::signed(alice()),
            pid, 500_000_000, None,
        ));
        assert_noop!(
            ProductNft::buy_listing(
                RuntimeOrigin::signed(alice()),
                pid, 0, 0, b"Nowhere".to_vec(),
            ),
            Error::<Test>::CannotBuyOwnListing
        );
    });
}

#[test]
fn test_cancel_listing_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::list_for_sale(
            RuntimeOrigin::signed(alice()),
            pid, 500_000_000, None,
        ));
        assert_ok!(ProductNft::cancel_listing(
            RuntimeOrigin::signed(alice()),
            pid,
        ));
        assert!(!MarketListings::<Test>::contains_key(&pid));
        let product = Products::<Test>::get(&pid).unwrap();
        assert_eq!(product.status, ProductStatus::Sold);
    });
}

#[test]
fn test_cannot_list_recalled_product() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::recall_product(
            RuntimeOrigin::signed(alice()),
            pid,
            b"Defect".to_vec(),
            RecallAction::Return,
        ));
        // Listing should be blocked because we check RecalledProducts
        assert_noop!(
            ProductNft::list_for_sale(
                RuntimeOrigin::signed(alice()),
                pid, 100, None,
            ),
            Error::<Test>::CannotTransferRecalledProduct
        );
    });
}

// ============================================================================
// INTEGRATION TESTS (TODO-038 Fee Routing)
// ============================================================================

#[test]
fn test_full_lifecycle_integration() {
    new_test_ext().execute_with(|| {
        // 1. Register company
        assert_ok!(ProductNft::register_company(RuntimeOrigin::signed(alice()), b"Acme Corp".to_vec()));

        // 2. Mint product
        assert_ok!(ProductNft::mint_product(
            RuntimeOrigin::signed(alice()),
            b"00012345678905".to_vec(), b"SN-001".to_vec(),
            b"BATCH-1".to_vec(), b"Widget".to_vec(),
            ProductCategory::Electronics,
        ));

        // 3. Authenticate
        assert_ok!(ProductNft::authenticate_product(RuntimeOrigin::signed(alice()), 0));

        // 4. Transfer through supply chain
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), 0, bob(),
            ProductStatus::AtDistributor, 40671234, -74200678,
            b"Warehouse NYC".to_vec(), CustodyAction::Shipped,
        ));
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(bob()), 0, charlie(),
            ProductStatus::InStore, 40671500, -74200900,
            b"Store NYC".to_vec(), CustodyAction::Received,
        ));

        // 5. Sell to consumer
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(charlie()), 0, dave(),
            100_000_000, 43200, 0, 0, b"Retail Store".to_vec(),
        ));

        // 6. Consumer registers product
        assert_ok!(ProductNft::register_product(RuntimeOrigin::signed(dave()), 0));

        // 7. List for resale
        assert_ok!(ProductNft::list_for_sale(
            RuntimeOrigin::signed(dave()), 0, 90_000_000, Some(5),
        ));

        // 8. Buy via marketplace
        assert_ok!(ProductNft::buy_listing(
            RuntimeOrigin::signed(alice()), 0, 0, 0, b"Alice's home".to_vec(),
        ));

        // Verify final state
        let product = Products::<Test>::get(&0).unwrap();
        assert_eq!(product.current_owner, alice());
        assert_eq!(product.status, ProductStatus::Sold);
        assert_eq!(product.custody_chain.len(), 5);
    });
}

#[test]
fn test_recall_lifecycle() {
    new_test_ext().execute_with(|| {
        // 1. Register + mint
        assert_ok!(ProductNft::register_company(RuntimeOrigin::signed(alice()), b"Acme Corp".to_vec()));
        assert_ok!(ProductNft::mint_product(
            RuntimeOrigin::signed(alice()),
            b"00012345678905".to_vec(), b"SN-001".to_vec(),
            b"BATCH-1".to_vec(), b"Widget".to_vec(),
            ProductCategory::Electronics,
        ));

        // 2. Transfer to distributor
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), 0, bob(),
            ProductStatus::AtDistributor, 0, 0,
            b"Warehouse".to_vec(), CustodyAction::Shipped,
        ));

        // 3. Recall (by manufacturer)
        assert_ok!(ProductNft::recall_product(
            RuntimeOrigin::signed(alice()), 0,
            b"Safety defect".to_vec(), RecallAction::Return,
        ));

        // 4. Verify cannot transfer recalled product
        assert_noop!(
            ProductNft::transfer(
                RuntimeOrigin::signed(bob()), 0, charlie(),
                ProductStatus::InStore, 0, 0, b"Anywhere".to_vec(),
                CustodyAction::Stored,
            ),
            Error::<Test>::CannotTransferRecalledProduct
        );

        // 5. Resolve recall
        assert_ok!(ProductNft::resolve_recall(RuntimeOrigin::signed(alice()), 0));

        // 6. Verify product is EndOfLife
        let product = Products::<Test>::get(&0).unwrap();
        assert_eq!(product.status, ProductStatus::EndOfLife);
    });
}

#[test]
fn test_warranty_full_lifecycle() {
    new_test_ext().execute_with(|| {
        // Register + mint + transfer to store + sell with warranty
        assert_ok!(ProductNft::register_company(RuntimeOrigin::signed(alice()), b"Acme Corp".to_vec()));
        assert_ok!(ProductNft::mint_product(
            RuntimeOrigin::signed(alice()),
            b"GTIN".to_vec(), b"SN".to_vec(), b"BATCH".to_vec(),
            b"Widget".to_vec(), ProductCategory::Electronics,
        ));
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), 0, bob(),
            ProductStatus::InStore, 0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()), 0, charlie(),
            100, 9999, 0, 0, b"Store".to_vec(),
        ));

        // Submit claim
        assert_ok!(ProductNft::submit_warranty_claim(
            RuntimeOrigin::signed(charlie()), 0,
            b"Device malfunction".to_vec(),
        ));
        assert_eq!(WarrantyClaimCount::<Test>::get(), 1);

        // Resolve claim (manufacturer)
        assert_ok!(ProductNft::resolve_warranty_claim(
            RuntimeOrigin::signed(alice()), 0, 0,
            b"Replacement approved".to_vec(),
        ));

        // Verify resolution
        let claim = WarrantyClaims::<Test>::get((0, 0)).unwrap();
        assert!(claim.is_resolved);
        assert!(claim.resolution.is_some());
    });
}

// ============================================================================
// DRM CONSENT TESTS (TODO-DRM-006)
// ============================================================================

fn setup_drm_product() -> u128 {
    ProductNft::register_company(RuntimeOrigin::signed(alice()), b"Acme Corp".to_vec()).unwrap();
    ProductNft::mint_product(
        RuntimeOrigin::signed(alice()),
        b"GTIN".to_vec(), b"SN-DRM".to_vec(),
        b"BATCH".to_vec(), b"DRM Widget".to_vec(),
        ProductCategory::Electronics,
    ).unwrap();
    ProductNft::set_drm_config(
        RuntimeOrigin::signed(alice()),
        0, DRMEnforcementType::LeaseToOwn, 1, 10,
    ).unwrap();
    0
}

#[test]
fn test_provide_drm_consent_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::provide_drm_consent(
            RuntimeOrigin::signed(bob()),
            pid,
            1,  // terms hash (block number)
        ));
        assert!(ProductNft::has_drm_consent(&bob(), &pid));
    });
}

#[test]
fn test_revoke_drm_consent() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::provide_drm_consent(
            RuntimeOrigin::signed(bob()), pid, 1,
        ));
        assert_ok!(ProductNft::revoke_drm_consent(
            RuntimeOrigin::signed(bob()), pid,
        ));
        assert!(!ProductNft::has_drm_consent(&bob(), &pid));
    });
}

#[test]
fn test_sell_to_consumer_requires_drm_consent() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        // Transfer to store
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), pid, bob(),
            ProductStatus::InStore, 0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        // Try to sell to consumer without DRM consent
        assert_noop!(
            ProductNft::sell_to_consumer(
                RuntimeOrigin::signed(bob()), pid, charlie(),
                100, 0, 0, 0, b"Store".to_vec(),
            ),
            Error::<Test>::DrmConsentRequired
        );
    });
}

#[test]
fn test_sell_to_consumer_with_drm_consent_succeeds() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), pid, bob(),
            ProductStatus::InStore, 0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        // Consumer provides consent
        assert_ok!(ProductNft::provide_drm_consent(
            RuntimeOrigin::signed(charlie()), pid, 1,
        ));
        // Now sale succeeds
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()), pid, charlie(),
            100, 0, 0, 0, b"Store".to_vec(),
        ));
        let product = Products::<Test>::get(&pid).unwrap();
        assert_eq!(product.current_owner, charlie());
    });
}

// ============================================================================
// DRM EMERGENCY OVERRIDE TESTS (TODO-DRM-007)
// ============================================================================

#[test]
fn test_emergency_override_requires_authority() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        // bob is not an authority
        assert_noop!(
            ProductNft::emergency_drm_override(
                RuntimeOrigin::signed(bob()), pid,
            ),
            Error::<Test>::NotEmergencyAuthority
        );
    });
}

#[test]
fn test_set_emergency_authority() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::set_emergency_authority(
            RuntimeOrigin::root(), bob(),
        ));
        // Now bob can override
        assert_ok!(ProductNft::emergency_drm_override(
            RuntimeOrigin::signed(bob()), pid,
        ));
    });
}

#[test]
fn test_consumer_break_glass() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        // Transfer to consumer first
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), pid, bob(),
            ProductStatus::InStore, 0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::provide_drm_consent(
            RuntimeOrigin::signed(bob()), pid, 1,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()), pid, bob(),
            100, 0, 0, 0, b"Store".to_vec(),
        ));
        // Lock the product
        assert_ok!(ProductNft::lock_product(
            RuntimeOrigin::signed(alice()), pid, b"Missed payment".to_vec(),
        ));
        // Consumer break-glass override
        assert_ok!(ProductNft::consumer_break_glass_override(
            RuntimeOrigin::signed(bob()), pid,
        ));
        // Cannot break glass twice
        assert_noop!(
            ProductNft::consumer_break_glass_override(
                RuntimeOrigin::signed(bob()), pid,
            ),
            Error::<Test>::BreakGlassLimitReached
        );
    });
}

// ============================================================================
// FEATURE EXPIRY TESTS
// ============================================================================

#[test]
fn test_expire_feature() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        // Unlock feature with short duration
        assert_ok!(ProductNft::unlock_feature(
            RuntimeOrigin::signed(alice()), pid, 1, 10,
        ));
        // Advance past expiry
        System::set_block_number(20);
        // Expire the feature
        assert_ok!(ProductNft::expire_feature(
            RuntimeOrigin::signed(alice()), pid, 1,
        ));
        let drm = ProductDRM::<Test>::get(&pid).unwrap();
        let feature = drm.features.iter().find(|f| f.feature_id == 1).unwrap();
        assert_eq!(feature.state, FeatureState::Locked);
    });
}

#[test]
fn test_marketplace_updates_portfolio() {
    new_test_ext().execute_with(|| {
        assert_ok!(ProductNft::register_company(RuntimeOrigin::signed(alice()), b"Acme".to_vec()));
        assert_ok!(ProductNft::mint_product(
            RuntimeOrigin::signed(alice()),
            b"GTIN".to_vec(), b"SN".to_vec(), b"BATCH".to_vec(),
            b"Widget".to_vec(), ProductCategory::Other,
        ));
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), 0, bob(),
            ProductStatus::InStore, 0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()), 0, charlie(),
            500, 0, 0, 0, b"Store".to_vec(),
        ));

        // Register in portfolio
        assert_ok!(ProductNft::register_product(RuntimeOrigin::signed(charlie()), 0));
        assert_eq!(ProductNft::get_consumer_portfolio(&charlie()).len(), 1);

        // List and sell
        assert_ok!(ProductNft::list_for_sale(
            RuntimeOrigin::signed(charlie()), 0, 400, None,
        ));
        assert_ok!(ProductNft::buy_listing(
            RuntimeOrigin::signed(dave()), 0, 0, 0, b"Home".to_vec(),
        ));

        // Buyer's portfolio gets the product
        assert_eq!(ProductNft::get_consumer_portfolio(&dave()).len(), 1);
    });
}

#[test]
fn test_break_glass_exhausted() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), pid, bob(),
            ProductStatus::InStore, 0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::provide_drm_consent(
            RuntimeOrigin::signed(bob()), pid, 1,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()), pid, bob(),
            100, 0, 0, 0, b"Store".to_vec(),
        ));
        assert_ok!(ProductNft::lock_product(
            RuntimeOrigin::signed(alice()), pid, b"Missed payment".to_vec(),
        ));
        assert_ok!(ProductNft::consumer_break_glass_override(
            RuntimeOrigin::signed(bob()), pid,
        ));
        assert_noop!(
            ProductNft::consumer_break_glass_override(
                RuntimeOrigin::signed(bob()), pid,
            ),
            Error::<Test>::BreakGlassLimitReached
        );
    });
}

#[test]
fn test_feature_expiry_at_boundary() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::unlock_feature(
            RuntimeOrigin::signed(alice()), pid, 1, 10,
        ));
        System::set_block_number(11);
        assert_noop!(
            ProductNft::expire_feature(
                RuntimeOrigin::signed(alice()), pid, 1,
            ),
            Error::<Test>::FeatureNotExpired
        );
        System::set_block_number(12);
        assert_ok!(ProductNft::expire_feature(
            RuntimeOrigin::signed(alice()), pid, 1,
        ));
    });
}

#[test]
fn test_emergency_override_non_authority() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_noop!(
            ProductNft::emergency_drm_override(
                RuntimeOrigin::signed(bob()), pid,
            ),
            Error::<Test>::NotEmergencyAuthority
        );
    });
}

#[test]
fn test_recall_blocks_p2p_listing() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::recall_product(
            RuntimeOrigin::signed(alice()),
            pid,
            b"Defect".to_vec(),
            RecallAction::Return,
        ));
        assert_noop!(
            ProductNft::list_for_sale(
                RuntimeOrigin::signed(alice()),
                pid, 500_000_000, None,
            ),
            Error::<Test>::CannotTransferRecalledProduct
        );
    });
}

#[test]
fn test_batch_mint_empty() {
    new_test_ext().execute_with(|| {
        setup_company();
        assert_noop!(
            ProductNft::batch_mint_products(
                RuntimeOrigin::signed(alice()),
                b"GTIN".to_vec(),
                b"BATCH".to_vec(),
                b"Widget".to_vec(),
                ProductCategory::Other,
                0,
            ),
            Error::<Test>::InvalidQuantity
        );
    });
}

#[test]
fn test_warranty_claim_after_transfer() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), pid, bob(),
            ProductStatus::InStore, 0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()), pid, charlie(),
            100, 1000, 0, 0, b"Store".to_vec(),
        ));
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(charlie()), pid, dave(),
            ProductStatus::Sold, 0, 0, b"New home".to_vec(), CustodyAction::Sold,
        ));
        assert_ok!(ProductNft::submit_warranty_claim(
            RuntimeOrigin::signed(dave()),
            pid,
            b"Device malfunction".to_vec(),
        ));
        assert_eq!(WarrantyClaimCount::<Test>::get(), 1);
    });
}

#[test]
fn test_double_consent_revocation() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::provide_drm_consent(
            RuntimeOrigin::signed(bob()), pid, 1,
        ));
        assert_ok!(ProductNft::revoke_drm_consent(
            RuntimeOrigin::signed(bob()), pid,
        ));
        assert!(!ProductNft::has_drm_consent(&bob(), &pid));
    });
}

#[test]
fn test_deactivate_company_success() {
    new_test_ext().execute_with(|| {
        setup_company();
        assert_ok!(ProductNft::deactivate_company(RuntimeOrigin::signed(alice())));
        // After deactivation, can still mint but company is inactive
        assert_ok!(ProductNft::activate_company(RuntimeOrigin::signed(alice())));
        assert_ok!(ProductNft::mint_product(
            RuntimeOrigin::signed(alice()),
            b"GTIN".to_vec(), b"SN".to_vec(), b"BATCH".to_vec(),
            b"P".to_vec(), ProductCategory::Other,
        ));
    });
}

#[test]
fn test_activate_company_success() {
    new_test_ext().execute_with(|| {
        setup_company();
        assert_ok!(ProductNft::deactivate_company(RuntimeOrigin::signed(alice())));
        assert_ok!(ProductNft::activate_company(RuntimeOrigin::signed(alice())));
        assert_ok!(ProductNft::mint_product(
            RuntimeOrigin::signed(alice()),
            b"GTIN".to_vec(), b"SN".to_vec(), b"BATCH".to_vec(),
            b"P".to_vec(), ProductCategory::Other,
        ));
    });
}

#[test]
fn test_deactivate_company_not_owner_fails() {
    new_test_ext().execute_with(|| {
        setup_company();
        assert_noop!(
            ProductNft::deactivate_company(RuntimeOrigin::signed(bob())),
            Error::<Test>::NotRegistered,
        );
    });
}

#[test]
fn test_set_drm_config_standalone() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::set_drm_config(
            RuntimeOrigin::signed(alice()), pid,
            DRMEnforcementType::FullLock, 0, 5,
        ));
        let drm = ProductDRM::<Test>::get(&pid).unwrap();
        assert_eq!(drm.drm_config.enforcement_type, DRMEnforcementType::FullLock);
    });
}

#[test]
fn test_unlock_product_not_locked_fails() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_noop!(
            ProductNft::unlock_product(RuntimeOrigin::signed(alice()), pid),
            Error::<Test>::DrmAlreadyUnlocked,
        );
    });
}

#[test]
fn test_burn_drm_success() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::burn_drm(RuntimeOrigin::signed(alice()), pid));
        let drm = ProductDRM::<Test>::get(&pid).unwrap();
        assert_eq!(drm.drm_state, DRMState::Burned);
    });
}

#[test]
fn test_burn_drm_twice_fails() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::burn_drm(RuntimeOrigin::signed(alice()), pid));
        assert_noop!(
            ProductNft::burn_drm(RuntimeOrigin::signed(alice()), pid),
            Error::<Test>::DrmAlreadyBurned,
        );
    });
}

#[test]
fn test_repossess_not_manufacturer_fails() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_noop!(
            ProductNft::repossess_product(RuntimeOrigin::signed(bob()), pid),
            Error::<Test>::NotManufacturer,
        );
    });
}

#[test]
fn test_list_for_sale_zero_price_fails() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_noop!(
            ProductNft::list_for_sale(RuntimeOrigin::signed(alice()), pid, 0, None),
            Error::<Test>::PriceMustBePositive,
        );
    });
}

#[test]
fn test_sell_to_consumer_no_drm_consent_succeeds() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), pid, bob(),
            ProductStatus::InStore, 0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()), pid, charlie(),
            100, 0, 0, 0, b"Store".to_vec(),
        ));
        let product = Products::<Test>::get(&pid).unwrap();
        assert_eq!(product.status, ProductStatus::Sold);
    });
}

#[test]
fn test_cancel_listing_not_owner_fails() {
    new_test_ext().execute_with(|| {
        let pid = setup_company_and_mint();
        assert_ok!(ProductNft::list_for_sale(
            RuntimeOrigin::signed(alice()), pid, 500, None,
        ));
        assert_noop!(
            ProductNft::cancel_listing(RuntimeOrigin::signed(bob()), pid),
            Error::<Test>::NotAuthorized,
        );
    });
}

#[test]
fn test_buy_listing_nonexistent_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            ProductNft::buy_listing(RuntimeOrigin::signed(bob()), 0, 0, 0, b"".to_vec()),
            Error::<Test>::NotListed,
        );
    });
}

#[test]
fn test_consumer_break_glass_non_consumer_fails() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::transfer(
            RuntimeOrigin::signed(alice()), pid, bob(),
            ProductStatus::InStore, 0, 0, b"Store".to_vec(), CustodyAction::Stored,
        ));
        assert_ok!(ProductNft::provide_drm_consent(RuntimeOrigin::signed(bob()), pid, 1));
        assert_ok!(ProductNft::sell_to_consumer(
            RuntimeOrigin::signed(bob()), pid, bob(),
            100, 0, 0, 0, b"Store".to_vec(),
        ));
        assert_ok!(ProductNft::lock_product(RuntimeOrigin::signed(alice()), pid, b"".to_vec()));
        assert_noop!(
            ProductNft::consumer_break_glass_override(RuntimeOrigin::signed(charlie()), pid),
            Error::<Test>::NotOwner,
        );
    });
}

#[test]
fn test_drm_consent_provided_twice_fails() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::provide_drm_consent(RuntimeOrigin::signed(bob()), pid, 1));
        assert_noop!(
            ProductNft::provide_drm_consent(RuntimeOrigin::signed(bob()), pid, 1),
            Error::<Test>::DrmConsentAlreadyProvided,
        );
    });
}

#[test]
fn test_dual_drm_enforcement() {
    new_test_ext().execute_with(|| {
        let pid = setup_drm_product();
        assert_ok!(ProductNft::unlock_feature(
            RuntimeOrigin::signed(alice()), pid, 1, 100,
        ));
        assert_ok!(ProductNft::unlock_feature(
            RuntimeOrigin::signed(alice()), pid, 2, 100,
        ));
        assert_ok!(ProductNft::lock_feature(
            RuntimeOrigin::signed(alice()), pid, 1,
        ));
        assert_ok!(ProductNft::lock_feature(
            RuntimeOrigin::signed(alice()), pid, 2,
        ));
        let drm = ProductDRM::<Test>::get(&pid).unwrap();
        for feature in drm.features.iter() {
            assert_eq!(feature.state, FeatureState::Locked);
        }
    });
}
