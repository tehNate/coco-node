use crate::{
    mock::*,
    Action, Approvers, Delay, Emergency, EmergencyMode, Error, NextProposalId, PolicyVersion,
    Proposals, Threshold,
};
use frame_support::{assert_noop, assert_ok, traits::ConstU32, BoundedVec};

type AuraSet = BoundedVec<AuraId, ConstU32<32>>;
type GrandpaSet = BoundedVec<(GrandpaId, u64), ConstU32<32>>;
type ApproverSet = BoundedVec<AccountId, ConstU32<16>>;

fn aura_set() -> AuraSet {
    vec![aura(11), aura(12), aura(13)].try_into().unwrap()
}

fn grandpa_set() -> GrandpaSet {
    vec![(grandpa(11), 1), (grandpa(12), 1), (grandpa(13), 1)]
        .try_into()
        .unwrap()
}

fn rotation() -> Action<Test> {
    Action::Rotate {
        aura: aura_set(),
        grandpa: grandpa_set(),
    }
}

fn approvers() -> Vec<AccountId> {
    vec![1, 2, 3]
}

fn bootstrap() {
    assert_ok!(AuthorityRotation::set_policy(
        RuntimeOrigin::root(),
        approvers(),
        2,
        60_u64,
        EmergencyMode::RootOnly,
    ));
}

fn propose_rotation(caller: AccountId) -> u64 {
    assert_ok!(AuthorityRotation::propose(
        RuntimeOrigin::signed(caller),
        rotation(),
        [1u8; 32],
    ));
    NextProposalId::<Test>::get() - 1
}

fn approve(id: u64, who: AccountId) {
    assert_ok!(AuthorityRotation::approve(
        RuntimeOrigin::signed(who),
        id,
    ));
}

fn at_block(n: u64) {
    System::set_block_number(n);
}

#[test]
fn bootstrap_sets_policy() {
    new_test_ext().execute_with(|| {
        bootstrap();
        assert_eq!(Approvers::<Test>::get().len(), 3);
        assert_eq!(Threshold::<Test>::get(), 2);
        assert_eq!(Delay::<Test>::get(), 60);
        assert_eq!(PolicyVersion::<Test>::get(), 1);
    });
}

#[test]
fn second_bootstrap_fails() {
    new_test_ext().execute_with(|| {
        bootstrap();
        assert_noop!(
            AuthorityRotation::set_policy(
                RuntimeOrigin::root(),
                approvers(),
                2,
                60,
                EmergencyMode::RootOnly,
            ),
            Error::<Test>::PolicyAlreadySet
        );
    });
}

#[test]
fn non_approver_cannot_propose() {
    new_test_ext().execute_with(|| {
        bootstrap();
        assert_noop!(
            AuthorityRotation::propose(
                RuntimeOrigin::signed(9),
                rotation(),
                [1u8; 32],
            ),
            Error::<Test>::NotApprover
        );
    });
}

#[test]
fn non_approver_cannot_approve() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let id = propose_rotation(1);
        assert_noop!(
            AuthorityRotation::approve(RuntimeOrigin::signed(9), id),
            Error::<Test>::NotApprover
        );
    });
}

#[test]
fn execute_before_delay_fails() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let id = propose_rotation(1);
        approve(id, 2);
        assert_noop!(
            AuthorityRotation::execute(RuntimeOrigin::signed(9), id),
            Error::<Test>::TooEarly
        );
    });
}

#[test]
fn one_approval_is_not_enough() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let id = propose_rotation(1);
        approve(id, 2);
        at_block(62);
        // Approvals are only the explicit `approve` calls. The proposer does
        // not auto-approve, so this is 1 of 3.
        assert_noop!(
            AuthorityRotation::execute(RuntimeOrigin::signed(9), id),
            Error::<Test>::NotEnoughApprovals
        );
    });
}

#[test]
fn two_of_three_rotates_aura_and_schedules_grandpa() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let id = propose_rotation(1);
        approve(id, 2);
        approve(id, 3);
        at_block(62);
        assert_ok!(AuthorityRotation::execute(RuntimeOrigin::signed(9), id));

        let aura_now = pallet_aura::Authorities::<Test>::get();
        assert_eq!(aura_now.len(), 3);
        assert_eq!(aura_now[0], aura(11));

        assert!(pallet_grandpa::PendingChange::<Test>::get().is_some());
    });
}

#[test]
fn duplicate_approval_fails() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let id = propose_rotation(1);
        approve(id, 2);
        assert_noop!(
            AuthorityRotation::approve(RuntimeOrigin::signed(2), id),
            Error::<Test>::AlreadyApproved
        );
    });
}

#[test]
fn duplicate_authority_is_rejected() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let duplicate: AuraSet = vec![aura(11), aura(11), aura(12)].try_into().unwrap();
        let action = Action::Rotate {
            aura: duplicate,
            grandpa: grandpa_set(),
        };
        assert_noop!(
            AuthorityRotation::propose(
                RuntimeOrigin::signed(1),
                action,
                [1u8; 32],
            ),
            Error::<Test>::DuplicateAuthority
        );
    });
}

#[test]
fn zero_grandpa_weight_is_rejected() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let grandpa_zero: GrandpaSet = vec![(grandpa(11), 0)].try_into().unwrap();
        let action = Action::Rotate {
            aura: aura_set(),
            grandpa: grandpa_zero,
        };
        assert_noop!(
            AuthorityRotation::propose(
                RuntimeOrigin::signed(1),
                action,
                [1u8; 32],
            ),
            Error::<Test>::ZeroWeight
        );
    });
}

#[test]
fn empty_authorities_are_rejected() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let action = Action::Rotate {
            aura: AuraSet::default(),
            grandpa: grandpa_set(),
        };
        assert_noop!(
            AuthorityRotation::propose(
                RuntimeOrigin::signed(1),
                action,
                [1u8; 32],
            ),
            Error::<Test>::EmptyAuthorities
        );
    });
}

#[test]
fn zero_manifest_is_rejected() {
    new_test_ext().execute_with(|| {
        bootstrap();
        assert_noop!(
            AuthorityRotation::propose(
                RuntimeOrigin::signed(1),
                rotation(),
                [0u8; 32],
            ),
            Error::<Test>::InvalidManifest
        );
    });
}

#[test]
fn force_rotates_immediately() {
    new_test_ext().execute_with(|| {
        bootstrap();
        assert_ok!(AuthorityRotation::force(
            RuntimeOrigin::root(),
            rotation(),
            [2u8; 32],
        ));
        assert_eq!(pallet_aura::Authorities::<Test>::get().len(), 3);
        assert!(pallet_grandpa::PendingChange::<Test>::get().is_some());
    });
}

#[test]
fn force_is_disabled_by_policy() {
    new_test_ext().execute_with(|| {
        bootstrap();
        Emergency::<Test>::put(EmergencyMode::Disabled);
        assert_noop!(
            AuthorityRotation::force(
                RuntimeOrigin::root(),
                rotation(),
                [2u8; 32],
            ),
            Error::<Test>::EmergencyDisabled
        );
    });
}

#[test]
fn cancel_prevents_execution() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let id = propose_rotation(1);
        approve(id, 2);
        assert_ok!(AuthorityRotation::cancel(
            RuntimeOrigin::signed(3),
            id,
        ));
        at_block(62);
        assert_noop!(
            AuthorityRotation::execute(RuntimeOrigin::signed(9), id),
            Error::<Test>::ProposalClosed
        );
    });
}

#[test]
fn stale_policy_rejects_execution() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let id = propose_rotation(1);
        approve(id, 2);
        approve(id, 3);
        PolicyVersion::<Test>::put(99);
        at_block(62);
        assert_noop!(
            AuthorityRotation::execute(RuntimeOrigin::signed(9), id),
            Error::<Test>::StalePolicy
        );
    });
}

#[test]
fn set_policy_through_proposal() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let new_approvers: ApproverSet = vec![4, 5, 6].try_into().unwrap();
        let action = Action::SetPolicy {
            approvers: new_approvers,
            threshold: 3,
            delay: 120_u64,
            emergency: EmergencyMode::Disabled,
        };
        assert_ok!(AuthorityRotation::propose(
            RuntimeOrigin::signed(1),
            action,
            [3u8; 32],
        ));
        let id = NextProposalId::<Test>::get() - 1;
        approve(id, 2);
        approve(id, 3);
        at_block(62);
        assert_ok!(AuthorityRotation::execute(RuntimeOrigin::signed(9), id));

        assert_eq!(Approvers::<Test>::get().to_vec(), vec![4, 5, 6]);
        assert_eq!(Threshold::<Test>::get(), 3);
        assert_eq!(Delay::<Test>::get(), 120);
        assert_eq!(Emergency::<Test>::get(), EmergencyMode::Disabled);
        assert_eq!(PolicyVersion::<Test>::get(), 2);
    });
}

#[test]
fn rotation_invalidates_other_open_proposals() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let first = propose_rotation(1);
        let second = propose_rotation(1);
        approve(first, 2);
        approve(first, 3);
        approve(second, 2);
        approve(second, 3);
        at_block(62);

        assert_ok!(AuthorityRotation::execute(
            RuntimeOrigin::signed(9),
            first
        ));
        // The first execution increments the epoch, so the second is stale.
        assert_noop!(
            AuthorityRotation::execute(RuntimeOrigin::signed(9), second),
            Error::<Test>::StalePolicy
        );
    });
}

#[test]
fn closed_proposal_can_be_purged_after_age() {
    new_test_ext().execute_with(|| {
        bootstrap();
        let id = propose_rotation(1);
        assert_ok!(AuthorityRotation::cancel(
            RuntimeOrigin::signed(2),
            id,
        ));
        at_block(432_001_u64);
        assert_ok!(AuthorityRotation::purge_closed(
            RuntimeOrigin::signed(9),
            id,
        ));
        assert!(Proposals::<Test>::get(id).is_none());
    });
}
