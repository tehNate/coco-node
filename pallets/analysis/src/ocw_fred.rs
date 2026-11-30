use crate::pallet::*;
use sp_std::vec::Vec;

pub fn fetch_fred_series<T: Config>(
    _series_id: &[u8],
    _api_key: &[u8],
) -> Result<Vec<(u64, f64)>, &'static str> {
    Ok(Vec::new())
}
