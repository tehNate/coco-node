#![cfg_attr(not(feature = "std"), no_std)]

#[ink::chain_extension]
pub trait CoCoExtension {
    type ErrorCode = ExtensionError;

    #[ink(function = 1, handle_status = false)]
    fn is_kyc_approved(account: [u8; 32]) -> bool;

    #[ink(function = 2, handle_status = false)]
    fn get_product_owner(product_id: u128) -> Option<[u8; 32]>;

    #[ink(function = 3, handle_status = false)]
    fn is_product_authentic(product_id: u128) -> bool;

    #[ink(function = 4, handle_status = false)]
    fn get_product_status(product_id: u128) -> Option<u8>;

    #[ink(function = 5, handle_status = false)]
    fn is_drm_enabled(product_id: u128) -> bool;
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, scale::Encode, scale::Decode)]
#[cfg_attr(feature = "std", derive(scale_info::TypeInfo))]
pub enum ExtensionError {
    ChainExtensionNotCalled,
}

impl From<scale::Error> for ExtensionError {
    fn from(_: scale::Error) -> Self {
        ExtensionError::ChainExtensionNotCalled
    }
}

#[ink::contract(env = crate::CoCoExtension)]
mod payg {
    use crate::{CoCoExtension, ExtensionError};

    #[derive(Debug, Clone, PartialEq, Eq, scale::Encode, scale::Decode)]
    #[cfg_attr(feature = "std", derive(scale_info::TypeInfo))]
    pub struct PaygPlan {
        pub vendor: AccountId,
        pub product_id: u128,
        pub unit_price: Balance,
        pub purchased_blocks: u32,
        pub total_blocks: u32,
        pub active: bool,
    }

    #[ink(storage)]
    pub struct Payg {
        pub plan: Option<PaygPlan>,
        pub balance: Balance,
    }

    #[derive(Debug, Clone, PartialEq, Eq, scale::Encode, scale::Decode)]
    #[cfg_attr(feature = "std", derive(scale_info::TypeInfo))]
    pub enum PaygError {
        NotVendor,
        NotKycApproved,
        ProductNotFound,
        PlanNotActive,
        InsufficientPayment,
        Overflow,
    }

    pub type Result<T> = core::result::Result<T, PaygError>;

    impl Payg {
        #[ink(constructor)]
        pub fn new(vendor: AccountId, product_id: u128, unit_price: Balance, total_blocks: u32) -> Self {
            Self {
                plan: Some(PaygPlan {
                    vendor,
                    product_id,
                    unit_price,
                    purchased_blocks: 0,
                    total_blocks,
                    active: true,
                }),
                balance: 0,
            }
        }

        #[ink(message, payable)]
        pub fn purchase_time(&mut self) -> Result<()> {
            let plan = self.plan.as_mut().ok_or(PaygError::PlanNotActive)?;
            let transferred = self.env().transferred_value();
            if transferred < plan.unit_price {
                return Err(PaygError::InsufficientPayment);
            }
            let blocks = (transferred / plan.unit_price) as u32;
            plan.purchased_blocks = plan.purchased_blocks.checked_add(blocks).ok_or(PaygError::Overflow)?;
            self.balance = self.balance.checked_add(transferred).ok_or(PaygError::Overflow)?;
            Ok(())
        }

        #[ink(message)]
        pub fn check_access(&self, user: AccountId) -> bool {
            if !self.is_kyc(user) {
                return false;
            }
            match &self.plan {
                Some(plan) if plan.active => {
                    let current = self.env().block_number();
                    let start = plan.purchased_blocks;
                    current < start + plan.total_blocks
                }
                _ => false,
            }
        }

        #[ink(message)]
        pub fn withdraw(&mut self) -> Result<()> {
            let plan = self.plan.as_ref().ok_or(PaygError::PlanNotActive)?;
            if self.env().caller() != plan.vendor {
                return Err(PaygError::NotVendor);
            }
            let amount = self.balance;
            self.balance = 0;
            self.env().transfer(plan.vendor, amount).ok();
            Ok(())
        }

        #[ink(message)]
        pub fn deactivate(&mut self) -> Result<()> {
            let plan = self.plan.as_mut().ok_or(PaygError::PlanNotActive)?;
            if self.env().caller() != plan.vendor {
                return Err(PaygError::NotVendor);
            }
            plan.active = false;
            Ok(())
        }

        fn is_kyc(&self, account: AccountId) -> bool {
            let raw: [u8; 32] = account.into();
            self.env()
                .extension()
                .is_kyc_approved(raw)
                .unwrap_or(false)
        }
    }
}
