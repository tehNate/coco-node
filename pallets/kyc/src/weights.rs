use frame_support::weights::Weight;

pub trait WeightInfo {
    fn add_kyc_provider() -> Weight;
    fn remove_kyc_provider() -> Weight;
    fn deactivate_provider() -> Weight;
    fn activate_provider() -> Weight;
    fn approve_address() -> Weight;
    fn revoke_approval() -> Weight;
}

impl WeightInfo for () {
    fn add_kyc_provider() -> Weight { Weight::from_parts(50_000_000, 0) }
    fn remove_kyc_provider() -> Weight { Weight::from_parts(40_000_000, 0) }
    fn deactivate_provider() -> Weight { Weight::from_parts(25_000_000, 0) }
    fn activate_provider() -> Weight { Weight::from_parts(25_000_000, 0) }
    fn approve_address() -> Weight { Weight::from_parts(60_000_000, 0) }
    fn revoke_approval() -> Weight { Weight::from_parts(50_000_000, 0) }
}
