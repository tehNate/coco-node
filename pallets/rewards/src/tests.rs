use crate::mock::*;
use crate::*;
use frame_support::{assert_noop, assert_ok};

fn setup_manager() {
    assert_ok!(Rewards::set_treasury_manager(RuntimeOrigin::root(), 1));
}

fn setup_staker(who: u64) {
    assert_ok!(Rewards::stake(RuntimeOrigin::signed(who), 0, 100));
}

#[test]
fn test_distribution_zero_stakers() {
    new_test_ext().execute_with(|| {
        setup_manager();
        assert_noop!(
            Rewards::distribute_rewards(RuntimeOrigin::signed(1), 0, 1000),
            Error::<Test>::NoApprovedStakers
        );
    });
}

#[test]
fn test_treasury_manager_change() {
    new_test_ext().execute_with(|| {
        setup_manager();
        assert_ok!(Rewards::remove_treasury_manager(RuntimeOrigin::root(), 1));
        assert_noop!(
            Rewards::distribute_rewards(RuntimeOrigin::signed(1), 0, 1000),
            Error::<Test>::NotTreasuryManager
        );
    });
}

#[test]
fn test_stake_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rewards::stake(RuntimeOrigin::signed(1), 0, 100));
        let staker = Stakers::<Test>::get(1).unwrap();
        assert_eq!(staker.staked, 100);
    });
}

#[test]
fn test_stake_no_kyc_fails() {
    new_test_ext().execute_with(|| {
        MockKycApproved::set(false);
        assert_noop!(
            Rewards::stake(RuntimeOrigin::signed(1), 0, 100),
            Error::<Test>::NotAuthorized
        );
        MockKycApproved::set(true);
    });
}

#[test]
fn test_unstake_success() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rewards::stake(RuntimeOrigin::signed(1), 0, 100));
        assert_ok!(Rewards::unstake(RuntimeOrigin::signed(1), 0, 50));
        let staker = Stakers::<Test>::get(1).unwrap();
        assert_eq!(staker.staked, 50);
    });
}

#[test]
fn test_unstake_more_than_staked_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rewards::stake(RuntimeOrigin::signed(1), 0, 100));
        assert_noop!(
            Rewards::unstake(RuntimeOrigin::signed(1), 0, 200),
            Error::<Test>::NotStaker
        );
    });
}

#[test]
fn test_stake_not_staker_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Rewards::unstake(RuntimeOrigin::signed(1), 0, 50),
            Error::<Test>::NotStaker
        );
    });
}

#[test]
fn test_distribute_rewards_with_stakers() {
    new_test_ext().execute_with(|| {
        setup_manager();
        assert_ok!(Rewards::stake(RuntimeOrigin::signed(1), 0, 200));
        assert_ok!(Rewards::stake(RuntimeOrigin::signed(2), 0, 800));
        assert_ok!(Rewards::distribute_rewards(RuntimeOrigin::signed(1), 0, 100));
        assert!(PendingRewardsMap::<Test>::get(1, 0).amount > 0);
        assert!(PendingRewardsMap::<Test>::get(2, 0).amount > 0);
    });
}

#[test]
fn test_claim_rewards_success() {
    new_test_ext().execute_with(|| {
        setup_manager();
        assert_ok!(Rewards::stake(RuntimeOrigin::signed(1), 0, 100));
        assert_ok!(Rewards::distribute_rewards(RuntimeOrigin::signed(1), 0, 100));
        assert_ok!(Rewards::claim_rewards(RuntimeOrigin::signed(1), 0));
        let pending = PendingRewardsMap::<Test>::get(1, 0);
        assert_eq!(pending.amount, 0);
    });
}

#[test]
fn test_claim_rewards_none_pending_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Rewards::claim_rewards(RuntimeOrigin::signed(1), 0),
            Error::<Test>::NotStaker
        );
    });
}

#[test]
fn test_deactivate_activate_manager() {
    new_test_ext().execute_with(|| {
        setup_manager();
        assert_ok!(Rewards::deactivate_manager(RuntimeOrigin::root(), 1));
        assert_noop!(
            Rewards::distribute_rewards(RuntimeOrigin::signed(1), 0, 1000),
            Error::<Test>::ManagerNotActive
        );
        assert_ok!(Rewards::activate_manager(RuntimeOrigin::root(), 1));
        assert_noop!(
            Rewards::distribute_rewards(RuntimeOrigin::signed(1), 0, 1000),
            Error::<Test>::NoApprovedStakers
        );
    });
}

#[test]
fn test_set_distribution_schedule() {
    new_test_ext().execute_with(|| {
        assert_ok!(Rewards::set_distribution_schedule(RuntimeOrigin::root(), 0, 50, 10));
        let schedule = DistributionSchedules::<Test>::get(0).unwrap();
        assert_eq!(schedule.interval, 50);
    });
}

#[test]
fn test_too_many_managers_fails() {
    new_test_ext().execute_with(|| {
        for i in 1..=10 {
            assert_ok!(Rewards::set_treasury_manager(RuntimeOrigin::root(), i));
        }
        assert_noop!(
            Rewards::set_treasury_manager(RuntimeOrigin::root(), 11),
            Error::<Test>::TooManyManagers
        );
    });
}
