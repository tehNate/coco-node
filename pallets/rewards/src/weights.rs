use frame_support::weights::Weight;

pub trait WeightInfo {
    fn set_treasury_manager() -> Weight;
    fn remove_treasury_manager() -> Weight;
    fn deactivate_manager() -> Weight;
    fn activate_manager() -> Weight;
    fn distribute_rewards() -> Weight;
    fn claim_rewards() -> Weight;
    fn stake() -> Weight;
    fn unstake() -> Weight;
    fn set_distribution_schedule() -> Weight;
}

impl WeightInfo for () {
    fn set_treasury_manager() -> Weight { Weight::from_parts(50_000_000, 0) }
    fn remove_treasury_manager() -> Weight { Weight::from_parts(40_000_000, 0) }
    fn deactivate_manager() -> Weight { Weight::from_parts(25_000_000, 0) }
    fn activate_manager() -> Weight { Weight::from_parts(25_000_000, 0) }
    fn distribute_rewards() -> Weight { Weight::from_parts(500_000_000, 0) }
    fn claim_rewards() -> Weight { Weight::from_parts(80_000_000, 0) }
    fn stake() -> Weight { Weight::from_parts(60_000_000, 0) }
    fn unstake() -> Weight { Weight::from_parts(50_000_000, 0) }
    fn set_distribution_schedule() -> Weight { Weight::from_parts(30_000_000, 0) }
}
