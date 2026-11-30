use crate::mock::*;
use crate::*;
use frame_support::{assert_noop, assert_ok};
fn h(b: u8) -> [u8; 32] { [b; 32] }
fn policy() -> OrgPolicy {
    let mut roles = RolesVec::default();
    roles.try_push(OrgRole::Owner).unwrap();
    roles.try_push(OrgRole::CEO).unwrap();
    OrgPolicy { threshold: 2, required_roles: roles, allow_parallel: true }
}
fn create_org() {
    assert_ok!(Org::create_org(RuntimeOrigin::signed(1), OrgKind::Company, h(1), h(2), policy()));
}
#[test]
fn create_org_and_members() {
    new_test_ext().execute_with(|| {
        create_org();
        let o = Org::organizations(0).unwrap();
        assert_eq!(o.admin, 1);
        assert_eq!(o.kind, OrgKind::Company);
        assert!(Org::members(0, 1).is_some());
        assert_ok!(Org::add_member(RuntimeOrigin::signed(1), 0, 2, OrgRole::CFO, h(3)));
        assert_eq!(Org::members(0, 2).unwrap().role, OrgRole::CFO);
        assert_noop!(Org::add_member(RuntimeOrigin::signed(1), 0, 2, OrgRole::CEO, h(4)), Error::<Test>::AlreadyMember);
    });
}
#[test]
fn non_admin_cannot_manage_org() {
    new_test_ext().execute_with(|| {
        create_org();
        assert_noop!(Org::add_member(RuntimeOrigin::signed(9), 0, 9, OrgRole::Member, h(3)), Error::<Test>::NotOrgAdmin);
        assert_noop!(Org::set_policy(RuntimeOrigin::signed(9), 0, policy()), Error::<Test>::NotOrgAdmin);
    });
}
#[test]
fn set_policy_and_admin() {
    new_test_ext().execute_with(|| {
        create_org();
        let mut p = policy(); p.threshold = 1;
        assert_ok!(Org::set_policy(RuntimeOrigin::signed(1), 0, p));
        assert_eq!(Org::organizations(0).unwrap().policy.threshold, 1);
        assert_ok!(Org::set_admin(RuntimeOrigin::signed(1), 0, 2));
        assert_eq!(Org::organizations(0).unwrap().admin, 2);
        assert!(Org::members(0, 2).is_some());
        assert_noop!(Org::set_admin(RuntimeOrigin::signed(1), 0, 3), Error::<Test>::NotOrgAdmin);
    });
}
#[test]
fn remove_member_and_protect_admin() {
    new_test_ext().execute_with(|| {
        create_org();
        assert_ok!(Org::add_member(RuntimeOrigin::signed(1), 0, 2, OrgRole::Member, h(3)));
        assert_ok!(Org::remove_member(RuntimeOrigin::signed(1), 0, 2));
        assert!(Org::members(0, 2).is_none());
        assert_noop!(Org::remove_member(RuntimeOrigin::signed(1), 0, 1), Error::<Test>::CannotRemoveAdmin);
    });
}
