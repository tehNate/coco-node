#![cfg_attr(not(feature = "std"), no_std)]

#[ink::chain_extension]
pub trait CoCoExtension {
    type ErrorCode = ExtensionError;

    #[ink(function = 1, handle_status = false)]
    fn is_kyc_approved(account: [u8; 32]) -> bool;

    #[ink(function = 2, handle_status = false)]
    fn get_product_owner(product_id: u128) -> Option<[u8; 32]>;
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
mod escrow {
    use crate::{CoCoExtension, ExtensionError};
    use ink::storage::Mapping;

    #[derive(Debug, Clone, PartialEq, Eq, scale::Encode, scale::Decode)]
    #[cfg_attr(feature = "std", derive(scale_info::TypeInfo))]
    pub struct EscrowAgreement {
        pub buyer: AccountId,
        pub seller: AccountId,
        pub mediator: AccountId,
        pub product_id: u128,
        pub amount: Balance,
        pub released: bool,
        pub disputed: bool,
        pub created_at: u32,
    }

    #[ink(storage)]
    pub struct Escrow {
        pub next_id: u64,
        pub agreements: Mapping<u64, EscrowAgreement>,
        pub held_balances: Mapping<u64, Balance>,
        pub mediator_stake: Mapping<AccountId, Balance>,
    }

    #[derive(Debug, Clone, PartialEq, Eq, scale::Encode, scale::Decode)]
    #[cfg_attr(feature = "std", derive(scale_info::TypeInfo))]
    pub enum EscrowError {
        NotBuyer,
        NotSeller,
        NotMediator,
        AlreadyReleased,
        NotDisputed,
        NoAgreement,
        Underfunded,
        MediatorNotStaked,
    }

    pub type Result<T> = core::result::Result<T, EscrowError>;

    const MEDIATOR_STAKE: Balance = 10_000_000_000_000;

    impl Escrow {
        #[ink(constructor)]
        pub fn new() -> Self {
            Self {
                next_id: 1,
                agreements: Mapping::default(),
                held_balances: Mapping::default(),
                mediator_stake: Mapping::default(),
            }
        }

        #[ink(message, payable)]
        pub fn create_escrow(
            &mut self,
            seller: AccountId,
            mediator: AccountId,
            product_id: u128,
        ) -> Result<u64> {
            let buyer = self.env().caller();
            let amount = self.env().transferred_value();
            let id = self.next_id;
            self.next_id += 1;

            self.agreements.insert(id, &EscrowAgreement {
                buyer,
                seller,
                mediator,
                product_id,
                amount,
                released: false,
                disputed: false,
                created_at: self.env().block_number(),
            });
            self.held_balances.insert(id, &amount);
            Ok(id)
        }

        #[ink(message)]
        pub fn release(&mut self, id: u64) -> Result<()> {
            let agreement = self.agreements.get(id).ok_or(EscrowError::NoAgreement)?;
            if self.env().caller() != agreement.buyer && self.env().caller() != agreement.mediator {
                return Err(EscrowError::NotBuyer);
            }
            if agreement.released {
                return Err(EscrowError::AlreadyReleased);
            }
            let amount = self.held_balances.take(id).unwrap_or(0);
            self.agreements.insert(id, &EscrowAgreement { released: true, ..agreement });
            self.env().transfer(agreement.seller, amount).ok();
            Ok(())
        }

        #[ink(message)]
        pub fn flag_dispute(&mut self, id: u64) -> Result<()> {
            let mut agreement = self.agreements.get(id).ok_or(EscrowError::NoAgreement)?;
            if self.env().caller() != agreement.buyer {
                return Err(EscrowError::NotBuyer);
            }
            agreement.disputed = true;
            self.agreements.insert(id, &agreement);
            Ok(())
        }

        #[ink(message)]
        pub fn resolve_dispute(&mut self, id: u64, release_to_seller: bool) -> Result<()> {
            let agreement = self.agreements.get(id).ok_or(EscrowError::NoAgreement)?;
            if self.env().caller() != agreement.mediator {
                return Err(EscrowError::NotMediator);
            }
            if !agreement.disputed {
                return Err(EscrowError::NotDisputed);
            }
            let amount = self.held_balances.take(id).unwrap_or(0);
            let recipient = if release_to_seller { agreement.seller } else { agreement.buyer };
            self.agreements.insert(id, &EscrowAgreement { released: true, ..agreement });
            self.env().transfer(recipient, amount).ok();
            Ok(())
        }

        #[ink(message, payable)]
        pub fn register_mediator(&mut self) -> Result<()> {
            let stake = self.env().transferred_value();
            if stake < MEDIATOR_STAKE {
                return Err(EscrowError::Underfunded);
            }
            self.mediator_stake.insert(self.env().caller(), &stake);
            Ok(())
        }

        #[ink(message)]
        pub fn get_agreement(&self, id: u64) -> Option<EscrowAgreement> {
            self.agreements.get(id)
        }
    }
}
