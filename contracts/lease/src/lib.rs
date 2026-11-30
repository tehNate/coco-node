#![cfg_attr(not(feature = "std"), no_std)]

#[ink::chain_extension]
pub trait CoCoExtension {
    type ErrorCode = ExtensionError;

    #[ink(function = 1, handle_status = false)]
    fn is_kyc_approved(account: [u8; 32]) -> bool;

    #[ink(function = 2, handle_status = false)]
    fn get_product_owner(product_id: u128) -> Option<[u8; 32]>;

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
mod lease {
    use crate::{CoCoExtension, ExtensionError};

    #[derive(Debug, Clone, PartialEq, Eq, scale::Encode, scale::Decode)]
    #[cfg_attr(feature = "std", derive(scale_info::TypeInfo))]
    pub struct LeaseAgreement {
        pub lessor: AccountId,
        pub lessee: AccountId,
        pub product_id: u128,
        pub total_installments: u32,
        pub paid_installments: u32,
        pub installment_amount: Balance,
        pub total_price: Balance,
        pub active: bool,
        pub ownership_transferred: bool,
    }

    #[ink(storage)]
    pub struct Lease {
        pub agreement: Option<LeaseAgreement>,
        pub lessor_balance: Balance,
    }

    #[derive(Debug, Clone, PartialEq, Eq, scale::Encode, scale::Decode)]
    #[cfg_attr(feature = "std", derive(scale_info::TypeInfo))]
    pub enum LeaseError {
        NotLessor,
        NotLessee,
        AgreementNotActive,
        FullyPaid,
        Overpayment,
        NotKycApproved,
        ProductNotOwnedByLessor,
    }

    pub type Result<T> = core::result::Result<T, LeaseError>;

    impl Lease {
        #[ink(constructor)]
        pub fn new(
            lessor: AccountId,
            lessee: AccountId,
            product_id: u128,
            total_installments: u32,
            installment_amount: Balance,
            total_price: Balance,
        ) -> Result<Self> {
            if !Self::check_kyc(lessor) || !Self::check_kyc(lessee) {
                return Err(LeaseError::NotKycApproved);
            }
            Ok(Self {
                agreement: Some(LeaseAgreement {
                    lessor,
                    lessee,
                    product_id,
                    total_installments,
                    paid_installments: 0,
                    installment_amount,
                    total_price,
                    active: true,
                    ownership_transferred: false,
                }),
                lessor_balance: 0,
            })
        }

        #[ink(message, payable)]
        pub fn pay_installment(&mut self) -> Result<()> {
            let agreement = self.agreement.as_mut().ok_or(LeaseError::AgreementNotActive)?;
            if self.env().caller() != agreement.lessee {
                return Err(LeaseError::NotLessee);
            }
            let transferred = self.env().transferred_value();
            if transferred != agreement.installment_amount {
                return Err(LeaseError::Overpayment);
            }
            agreement.paid_installments += 1;
            self.lessor_balance += transferred;

            if agreement.paid_installments >= agreement.total_installments {
                agreement.active = false;
                agreement.ownership_transferred = true;
            }
            Ok(())
        }

        #[ink(message)]
        pub fn withdraw(&mut self) -> Result<()> {
            let agreement = self.agreement.as_ref().ok_or(LeaseError::AgreementNotActive)?;
            if self.env().caller() != agreement.lessor {
                return Err(LeaseError::NotLessor);
            }
            let amount = self.lessor_balance;
            self.lessor_balance = 0;
            self.env().transfer(agreement.lessor, amount).ok();
            Ok(())
        }

        #[ink(message)]
        pub fn status(&self) -> (u32, u32, bool) {
            match &self.agreement {
                Some(a) => (a.paid_installments, a.total_installments, a.active),
                None => (0, 0, false),
            }
        }

        fn check_kyc(account: AccountId) -> bool {
            let raw: [u8; 32] = account.into();
            ink::env::extension::<CoCoExtension>()
                .is_kyc_approved(raw)
                .unwrap_or(false)
        }
    }
}
