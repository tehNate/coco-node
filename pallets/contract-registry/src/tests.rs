use crate::mock::*;
use crate::*;
use frame_support::{assert_noop, assert_ok};

fn hash(byte: u8) -> [u8; 32] { [byte; 32] }
fn uri(s: &str) -> UriVec { UriVec::try_from(s.as_bytes().to_vec()).unwrap() }

fn parties() -> PartyVec<u64> {
    let mut v = PartyVec::<u64>::default();
    v.try_push(Party { account: 1, role: PartyRole::Company, legal_name_hash: hash(1), kyc_required: false }).unwrap();
    v.try_push(Party { account: 2, role: PartyRole::Shareholder, legal_name_hash: hash(2), kyc_required: false }).unwrap();
    v
}

fn signatories() -> SignatoryVec<u64> {
    let mut v = SignatoryVec::<u64>::default();
    v.try_push(Signatory { account: 1, role: SignatoryRole::CEO, weight: 1, required: true, order: 1, revoked: false }).unwrap();
    v.try_push(Signatory { account: 2, role: SignatoryRole::CFO, weight: 1, required: true, order: 2, revoked: false }).unwrap();
    v.try_push(Signatory { account: 3, role: SignatoryRole::Witness, weight: 1, required: false, order: 3, revoked: false }).unwrap();
    v
}

fn policy() -> SignaturePolicy<u64> {
    let mut roles = RolesVec::default();
    roles.try_push(SignatoryRole::CEO).unwrap();
    roles.try_push(SignatoryRole::CFO).unwrap();
    SignaturePolicy { threshold: 2, required_roles: roles, allow_parallel: true, deadline: None }
}

fn create_contract() {
    assert_ok!(ContractRegistry::create_contract(
        RuntimeOrigin::signed(1), hash(9), hash(10), uri("enc://doc/1"), ContractTemplate::BoardResolution,
        policy(), parties(), signatories(), Some(42),
    ));
}

#[test]
fn create_contract_stores_version_parties_and_signatories() {
    new_test_ext().execute_with(|| {
        create_contract();
        let c = ContractRegistry::contracts(0).unwrap();
        assert_eq!(c.current_version, 1);
        assert_eq!(c.status, ContractStatus::Active);
        assert_eq!(c.related_proposal_id, Some(42));
        assert!(ContractRegistry::contract_versions(0, 1).is_some());
        assert_eq!(ContractRegistry::contract_parties(0, 1).unwrap().role, PartyRole::Company);
        assert_eq!(ContractRegistry::contract_signatories(0, 1).unwrap().role, SignatoryRole::CEO);
    });
}

#[test]
fn two_of_three_sign_and_execute() {
    new_test_ext().execute_with(|| {
        create_contract();
        assert_ok!(ContractRegistry::sign(RuntimeOrigin::signed(1), 0, 1, hash(10), SignatoryRole::CEO));
        assert_noop!(
            ContractRegistry::sign(RuntimeOrigin::signed(1), 0, 1, hash(10), SignatoryRole::CEO),
            Error::<Test>::AlreadySigned
        );
        assert_noop!(
            ContractRegistry::sign(RuntimeOrigin::signed(2), 0, 1, hash(11), SignatoryRole::CFO),
            Error::<Test>::DocHashMismatch
        );
        assert_ok!(ContractRegistry::sign(RuntimeOrigin::signed(2), 0, 1, hash(10), SignatoryRole::CFO));
        assert_ok!(ContractRegistry::execute(RuntimeOrigin::signed(3), 0));
        let c = ContractRegistry::contracts(0).unwrap();
        assert_eq!(c.status, ContractStatus::Executed);
        assert_ne!(c.execution_hash, [0u8; 32]);
    });
}

#[test]
fn execute_fails_without_policy() {
    new_test_ext().execute_with(|| {
        create_contract();
        assert_ok!(ContractRegistry::sign(RuntimeOrigin::signed(1), 0, 1, hash(10), SignatoryRole::CEO));
        assert_noop!(ContractRegistry::execute(RuntimeOrigin::signed(1), 0), Error::<Test>::SignaturePolicyNotMet);
    });
}

#[test]
fn non_signatory_cannot_sign() {
    new_test_ext().execute_with(|| {
        create_contract();
        assert_noop!(
            ContractRegistry::sign(RuntimeOrigin::signed(9), 0, 1, hash(10), SignatoryRole::CEO),
            Error::<Test>::NotSignatory
        );
    });
}

#[test]
fn amendment_creates_new_version_and_resets_execution() {
    new_test_ext().execute_with(|| {
        create_contract();
        assert_ok!(ContractRegistry::add_version(RuntimeOrigin::signed(1), 0, hash(12), uri("enc://doc/2")));
        let c = ContractRegistry::contracts(0).unwrap();
        assert_eq!(c.current_version, 2);
        assert_eq!(c.status, ContractStatus::Active);
        assert!(ContractRegistry::contract_versions(0, 2).is_some());
        assert_noop!(
            ContractRegistry::sign(RuntimeOrigin::signed(2), 0, 1, hash(10), SignatoryRole::CFO),
            Error::<Test>::InvalidVersion
        );
    });
}

#[test]
fn terminate_and_minute_book() {
    new_test_ext().execute_with(|| {
        create_contract();
        assert_ok!(ContractRegistry::terminate(RuntimeOrigin::signed(1), 0, hash(13)));
        assert_eq!(ContractRegistry::contracts(0).unwrap().status, ContractStatus::Terminated);
        assert_ok!(ContractRegistry::seal_minute_book(RuntimeOrigin::signed(1), hash(14), 2026, hash(15)));
        assert!(ContractRegistry::minute_books(hash(14), 2026).is_some());
        assert_noop!(
            ContractRegistry::seal_minute_book(RuntimeOrigin::signed(1), hash(14), 2026, hash(16)),
            Error::<Test>::MinuteBookExists
        );
    });
}

#[test]
fn org_link_and_ratification_gate() {
    new_test_ext().execute_with(|| {
        create_contract();
        assert_ok!(ContractRegistry::sign(RuntimeOrigin::signed(1), 0, 1, hash(10), SignatoryRole::CEO));
        assert_ok!(ContractRegistry::sign(RuntimeOrigin::signed(2), 0, 1, hash(10), SignatoryRole::CFO));
        assert_ok!(ContractRegistry::link_org(
            RuntimeOrigin::signed(1), 0, Some(0), pallet_org::OrgKind::Company, None, true, Some(2),
        ));
        assert_noop!(ContractRegistry::execute(RuntimeOrigin::signed(1), 0), Error::<Test>::ProposalNotPassed);
        assert_ok!(ContractRegistry::link_org(
            RuntimeOrigin::signed(1), 0, Some(0), pallet_org::OrgKind::Company, None, true, Some(1),
        ));
        assert_ok!(ContractRegistry::execute(RuntimeOrigin::signed(1), 0));
        assert_eq!(ContractRegistry::contracts(0).unwrap().status, ContractStatus::Executed);
    });
}

#[test]
fn org_link_requires_proposal_id() {
    new_test_ext().execute_with(|| {
        create_contract();
        assert_noop!(
            ContractRegistry::link_org(
                RuntimeOrigin::signed(1), 0, None, pallet_org::OrgKind::Union, Some(7), true, None,
            ),
            Error::<Test>::InvalidProposalLink
        );
    });
}
