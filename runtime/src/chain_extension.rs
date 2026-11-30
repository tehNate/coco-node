use codec::{Decode, Encode};
use pallet_contracts::chain_extension::{
    ChainExtension, Environment, Ext, InitState, RetVal, SysConfig, UncheckedFrom,
};
use sp_runtime::DispatchResult;
use sp_std::vec::Vec;

use crate::{AccountId, Kyc, ProductNft};

/// Function IDs exposed to ink! contracts via chain extensions.
const FUNC_IS_KYC_APPROVED: u16 = 1;
const FUNC_GET_PRODUCT_OWNER: u16 = 2;
const FUNC_IS_PRODUCT_AUTHENTIC: u16 = 3;
const FUNC_GET_PRODUCT_STATUS: u16 = 4;
const FUNC_IS_DRM_ENABLED: u16 = 5;

#[derive(Default)]
pub struct CoCoExtension;

fn buf_to_account_id(buf: &[u8]) -> Result<AccountId, sp_runtime::DispatchError> {
    let fixed: [u8; 32] = buf.try_into().map_err(|_| {
        sp_runtime::DispatchError::Other("invalid account id length")
    })?;
    Ok(AccountId::from(fixed))
}

fn buf_to_u128(buf: &[u8]) -> Result<u128, sp_runtime::DispatchError> {
    let fixed: [u8; 16] = buf.try_into().map_err(|_| {
        sp_runtime::DispatchError::Other("invalid u128 length")
    })?;
    Ok(u128::from_le_bytes(fixed))
}

impl ChainExtension<()> for CoCoExtension {
    fn call<E: Ext>(&mut self, env: Environment<E, InitState>) -> Result<RetVal, DispatchResult>
    where
        <E::T as SysConfig>::AccountId: UncheckedFrom<<E::T as SysConfig>::AccountId> + AsRef<[u8]>,
    {
        let func_id = env.func_id();
        let mut env = env.buf_in_buf_out();
        let input = env.read(256)?;

        match func_id {
            FUNC_IS_KYC_APPROVED => {
                let account_id = buf_to_account_id(&input)?;
                let approved = Kyc::is_kyc_approved(&account_id);
                let out = if approved { 1u8 } else { 0u8 };
                env.write(&[out], false, None)?;
                Ok(RetVal::Converging(0))
            }

            FUNC_GET_PRODUCT_OWNER => {
                let product_id = buf_to_u128(&input)?;
                match ProductNft::internal_get_product_owner(&product_id) {
                    Some(owner) => {
                        env.write(owner.as_ref(), false, None)?;
                        Ok(RetVal::Converging(0))
                    }
                    None => {
                        env.write(&[], false, None)?;
                        Err(sp_runtime::DispatchError::Other("product not found"))
                    }
                }
            }

            FUNC_IS_PRODUCT_AUTHENTIC => {
                let product_id = buf_to_u128(&input)?;
                let authentic = ProductNft::internal_is_authenticated(&product_id);
                let out = if authentic { 1u8 } else { 0u8 };
                env.write(&[out], false, None)?;
                Ok(RetVal::Converging(0))
            }

            FUNC_GET_PRODUCT_STATUS => {
                let product_id = buf_to_u128(&input)?;
                match ProductNft::internal_get_product_status(&product_id) {
                    Some(status) => {
                        let encoded = status.encode();
                        env.write(&encoded, false, None)?;
                        Ok(RetVal::Converging(0))
                    }
                    None => {
                        env.write(&[], false, None)?;
                        Err(sp_runtime::DispatchError::Other("product not found"))
                    }
                }
            }

            FUNC_IS_DRM_ENABLED => {
                let product_id = buf_to_u128(&input)?;
                let enabled = ProductNft::internal_is_drm_enabled(&product_id);
                let out = if enabled { 1u8 } else { 0u8 };
                env.write(&[out], false, None)?;
                Ok(RetVal::Converging(0))
            }

            _ => {
                Err(sp_runtime::DispatchError::Other("unknown chain extension function"))
            }
        }
    }

    fn enabled() -> bool {
        true
    }
}
