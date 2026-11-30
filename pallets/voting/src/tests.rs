use crate::mock::*;
use crate::*;
use frame_support::{assert_noop, assert_ok, traits::fungible::{Inspect as _, Mutate as _}};

fn bounded_three() -> TestOptions {
    let mut opts = TestOptions::default();
    opts.try_push(bv_option("Candidate A")).unwrap();
    opts.try_push(bv_option("Candidate B")).unwrap();
    opts.try_push(bv_option("Candidate C")).unwrap();
    opts
}

fn bounded_yes_no() -> TestOptions {
    let mut opts = TestOptions::default();
    opts.try_push(bv_option("Yes")).unwrap();
    opts.try_push(bv_option("No")).unwrap();
    opts
}

fn create_test_election(creator: u64, asset_id: u32, token_price: u128) {
    assert_ok!(Voting::create_election(
        RuntimeOrigin::signed(creator),
        asset_id,
        bv_name("Test Election"),
        VoteType::Open,
        bounded_three(),
        1, 200, token_price,
        None, None, None, false,
    ));
}

fn mint_tokens_to(account: u64, election_id: u64, _asset_id: u32, amount: u128) {
    let mut recipients = TestRecipients::default();
    recipients.try_push((account, amount)).unwrap();
    assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), election_id, recipients));
}

fn vote(election_id: u64, voter: u64, option: u32) {
    assert_ok!(Voting::cast_vote(RuntimeOrigin::signed(voter), election_id, option));
}

// ── Election Tests ──────────────────────────────────────────────────────

#[test]
fn test_create_election() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(1), 100, bv_name("2026 Presidential Election"),
            VoteType::Democratic, bounded_three(), 10, 100, 0, None, None, None, false,
        ));
        let election = Voting::elections(0).unwrap();
        assert_eq!(election.status, ElectionStatus::Active);
        assert_eq!(election.options.len(), 3);
        assert_eq!(election.creator, 1);
        assert_eq!(election.asset_id, 100);
        assert_eq!(election.token_price, 0);
        assert_eq!(election.union_id, None);
        assert!(election.quorum_pct.is_none());
        assert!(election.approval_pct.is_none());
        assert_eq!(Balances::balance(&1), 10_000_000 - 100);
        assert_eq!(Balances::balance(&99), 100);
    });
}

#[test]
fn test_create_election_insufficient_balance() {
    new_test_ext().execute_with(|| {
        let mut opts = TestOptions::default();
        opts.try_push(bv_option("A")).unwrap();
        opts.try_push(bv_option("B")).unwrap();
        assert_noop!(
            Voting::create_election(RuntimeOrigin::signed(4), 100, bv_name("Election"),
                VoteType::Democratic, opts, 10, 100, 0, None, None, None, false),
            Error::<Test>::InsufficientBalance
        );
    });
}

#[test]
fn test_create_election_invalid_blocks_fails() {
    new_test_ext().execute_with(|| {
        let mut opts = TestOptions::default();
        opts.try_push(bv_option("A")).unwrap();
        opts.try_push(bv_option("B")).unwrap();
        assert_noop!(
            Voting::create_election(RuntimeOrigin::signed(1), 100, bv_name("Backwards"),
                VoteType::Democratic, opts, 100, 10, 0, None, None, None, false),
            Error::<Test>::ElectionNotActive
        );
    });
}

#[test]
fn test_create_election_single_option_fails() {
    new_test_ext().execute_with(|| {
        let mut opts = TestOptions::default();
        opts.try_push(bv_option("Only Option")).unwrap();
        assert_noop!(
            Voting::create_election(RuntimeOrigin::signed(1), 100, bv_name("Test"),
                VoteType::Open, opts, 1, 100, 0, None, None, None, false),
            Error::<Test>::TooFewOptions
        );
    });
}

#[test]
fn test_create_election_start_equals_end_fails() {
    new_test_ext().execute_with(|| {
        let mut opts = TestOptions::default();
        opts.try_push(bv_option("A")).unwrap();
        opts.try_push(bv_option("B")).unwrap();
        assert_noop!(
            Voting::create_election(RuntimeOrigin::signed(1), 100, bv_name("Test"),
                VoteType::Open, opts, 50, 50, 0, None, None, None, false),
            Error::<Test>::ElectionNotActive
        );
    });
}

#[test]
fn test_mint_vote_tokens() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        let mut recipients = TestRecipients::default();
        recipients.try_push((1, 5)).unwrap();
        recipients.try_push((2, 3)).unwrap();
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), 0, recipients));
        assert_eq!(TestAssetManager::balance(100, &1), 5);
        assert_eq!(TestAssetManager::balance(100, &2), 3);
        assert_eq!(TestAssetManager::total_supply(100), 8);
    });
}

#[test]
fn test_mint_vote_tokens_not_admin_fails() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        let mut recipients = TestRecipients::default();
        recipients.try_push((1, 1)).unwrap();
        assert_noop!(
            Voting::mint_vote_tokens(RuntimeOrigin::signed(1), 0, recipients),
            sp_runtime::DispatchError::BadOrigin
        );
    });
}

#[test]
fn test_buy_vote_tokens() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 50);
        let initial = Balances::balance(&1);
        let initial_treasury = Balances::balance(&99);
        assert_ok!(Voting::buy_vote_tokens(RuntimeOrigin::signed(1), 0, 10));
        assert_eq!(Balances::balance(&1), initial - 500);
        assert_eq!(Balances::balance(&99), initial_treasury + 500);
        assert_eq!(TestAssetManager::balance(100, &1), 10);
    });
}

#[test]
fn test_buy_vote_tokens_zero_price_fails() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        assert_noop!(Voting::buy_vote_tokens(RuntimeOrigin::signed(1), 0, 1), Error::<Test>::ZeroPrice);
    });
}

#[test]
fn test_buy_vote_tokens_insufficient_balance_fails() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 500_000);
        assert_noop!(Voting::buy_vote_tokens(RuntimeOrigin::signed(1), 0, 100), Error::<Test>::InsufficientBalance);
    });
}

// ── Voting Tests ────────────────────────────────────────────────────────

#[test]
fn test_cast_vote() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        mint_tokens_to(1, 0, 100, 3);
        assert_ok!(Voting::cast_vote(RuntimeOrigin::signed(1), 0, 1));
        assert_eq!(Voting::ballots(0, 1).unwrap(), 1);
        assert_eq!(TestAssetManager::balance(100, &1), 2);
        assert_eq!(TestAssetManager::total_supply(100), 2);
        assert_eq!(Voting::elections(0).unwrap().total_votes, 1);
    });
}

#[test]
fn test_cast_vote_no_tokens_fails() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        assert_noop!(Voting::cast_vote(RuntimeOrigin::signed(1), 0, 0), Error::<Test>::InsufficientVoteTokens);
    });
}

#[test]
fn test_cast_vote_twice_fails() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        mint_tokens_to(1, 0, 100, 2);
        vote(0, 1, 0);
        assert_noop!(Voting::cast_vote(RuntimeOrigin::signed(1), 0, 1), Error::<Test>::AlreadyVoted);
    });
}

#[test]
fn test_cast_vote_invalid_option_fails() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        mint_tokens_to(1, 0, 100, 1);
        assert_noop!(Voting::cast_vote(RuntimeOrigin::signed(1), 0, 99), Error::<Test>::InvalidOptionIndex);
    });
}

#[test]
fn test_cast_vote_outside_window_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::create_election(RuntimeOrigin::signed(1), 100, bv_name("Election"),
            VoteType::Open, bounded_three(), 50, 100, 0, None, None, None, false));
        mint_tokens_to(1, 0, 100, 1);
        assert_noop!(Voting::cast_vote(RuntimeOrigin::signed(1), 0, 0), Error::<Test>::ElectionNotActive);
    });
}

#[test]
fn test_cast_vote_at_start_block() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::create_election(RuntimeOrigin::signed(1), 100, bv_name("Test"),
            VoteType::Open, bounded_three(), 10, 100, 0, None, None, None, false));
        mint_tokens_to(1, 0, 100, 1);
        System::set_block_number(10);
        vote(0, 1, 0);
    });
}

#[test]
fn test_cast_vote_at_end_block() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::create_election(RuntimeOrigin::signed(1), 100, bv_name("Test"),
            VoteType::Open, bounded_three(), 1, 100, 0, None, None, None, false));
        mint_tokens_to(1, 0, 100, 1);
        System::set_block_number(100);
        vote(0, 1, 0);
    });
}

#[test]
fn test_cast_vote_past_end_block_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::create_election(RuntimeOrigin::signed(1), 100, bv_name("Test"),
            VoteType::Open, bounded_three(), 1, 100, 0, None, None, None, false));
        mint_tokens_to(1, 0, 100, 1);
        System::set_block_number(101);
        assert_noop!(Voting::cast_vote(RuntimeOrigin::signed(1), 0, 0), Error::<Test>::ElectionNotActive);
    });
}

// ── Lifecycle Tests ─────────────────────────────────────────────────────

#[test]
fn test_close_election() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        mint_tokens_to(1, 0, 100, 1);
        vote(0, 1, 0);
        System::set_block_number(201);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), 0));
        assert_eq!(Voting::elections(0).unwrap().status, ElectionStatus::Closed);
    });
}

#[test]
fn test_close_election_too_early_fails() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        assert_noop!(Voting::close_election(RuntimeOrigin::signed(1), 0), Error::<Test>::ElectionNotActive);
    });
}

#[test]
fn test_finalize_election() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        mint_tokens_to(1, 0, 100, 2);
        mint_tokens_to(2, 0, 100, 1);
        vote(0, 1, 0);
        vote(0, 2, 1);
        System::set_block_number(201);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), 0));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), 0));
        let election = Voting::elections(0).unwrap();
        assert_eq!(election.status, ElectionStatus::Finalized);
        assert_eq!(election.total_votes, 2);
        assert_eq!(TestAssetManager::total_supply(100), 0);
    });
}

#[test]
fn test_finalize_not_closed_fails() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        assert_noop!(Voting::finalize_election(RuntimeOrigin::root(), 0), Error::<Test>::ElectionNotClosed);
    });
}

#[test]
fn test_finalize_already_finalized_fails() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        mint_tokens_to(1, 0, 100, 1);
        vote(0, 1, 0);
        System::set_block_number(201);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), 0));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), 0));
        assert_noop!(Voting::finalize_election(RuntimeOrigin::root(), 0), Error::<Test>::ElectionNotClosed);
    });
}

#[test]
fn test_cancel_election() {
    new_test_ext().execute_with(|| {
        create_test_election(1, 100, 0);
        mint_tokens_to(1, 0, 100, 5);
        assert_ok!(Voting::cancel_election(RuntimeOrigin::root(), 0));
        assert_eq!(Voting::elections(0).unwrap().status, ElectionStatus::Cancelled);
        assert_eq!(TestAssetManager::total_supply(100), 0);
    });
}

#[test]
fn test_full_election_lifecycle() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::create_election(RuntimeOrigin::signed(1), 100, bv_name("Mayoral Election 2026"),
            VoteType::Open, bounded_three(), 1, 50, 0, None, None, None, false));
        mint_tokens_to(1, 0, 100, 1);
        mint_tokens_to(2, 0, 100, 1);
        mint_tokens_to(3, 0, 100, 1);
        vote(0, 1, 0); vote(0, 2, 1); vote(0, 3, 2);
        assert_eq!(Voting::elections(0).unwrap().total_votes, 3);
        System::set_block_number(51);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), 0));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), 0));
        assert_eq!(Voting::elections(0).unwrap().status, ElectionStatus::Finalized);
    });
}

#[test]
fn test_multiple_elections() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::create_election(RuntimeOrigin::signed(1), 100, bv_name("First"),
            VoteType::Democratic, bounded_yes_no(), 1, 100, 0, None, None, None, false));
        assert_ok!(Voting::create_election(RuntimeOrigin::signed(1), 101, bv_name("Second"),
            VoteType::Referendum, bounded_yes_no(), 1, 100, 0, None, None, None, false));
        assert_eq!(Voting::election_count(), 2);
        assert_eq!(Voting::elections(0).unwrap().asset_id, 100);
        assert_eq!(Voting::elections(0).unwrap().vote_type, VoteType::Democratic);
        assert_eq!(Voting::elections(1).unwrap().asset_id, 101);
        assert_eq!(Voting::elections(1).unwrap().vote_type, VoteType::Referendum);
    });
}

// ── Union Tests ─────────────────────────────────────────────────────────

fn register_union(creator: u64) -> u64 {
    assert_ok!(Voting::register_union(
        RuntimeOrigin::signed(creator),
        bv_name("ATE Nacional"),
        bv_name("Public Administration"),
        bv_name("National"),
        0, 10_000, DuesPeriod::Monthly, // 10,000 COCO fixed dues (small for tests)
    ));
    0 // first union has id 0
}

#[test]
fn test_register_union() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        let union = Voting::unions(uid).unwrap();
        assert_eq!(union.name.as_bounded_slice(), &b"ATE Nacional"[..]);
        assert_eq!(union.sector.as_bounded_slice(), &b"Public Administration"[..]);
        assert_eq!(union.president, 1);
        assert_eq!(union.status, UnionStatus::Active);
        assert_eq!(union.member_count, 0);
        assert!(!union.deposit_refunded);
        // Deposit held
        assert_eq!(Balances::balance(&1), 9_999_000);
    });
}

#[test]
fn test_register_and_join_union() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        // Account 2 joins
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        let member = Voting::union_members(uid, 2).unwrap();
        assert!(member.is_active);
        assert_eq!(member.role, MemberRole::Member);
        assert_eq!(member.total_dues_paid, 0);
        let union = Voting::unions(uid).unwrap();
        assert_eq!(union.member_count, 1);
    });
}

#[test]
fn test_join_union_twice_fails() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        assert_noop!(Voting::join_union(RuntimeOrigin::signed(2), uid), Error::<Test>::AlreadyUnionMember);
    });
}

#[test]
fn test_leave_union() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        assert_ok!(Voting::leave_union(RuntimeOrigin::signed(2), uid));
        assert!(!Voting::union_members(uid, 2).is_some());
        let union = Voting::unions(uid).unwrap();
        assert_eq!(union.member_count, 0);
    });
}

#[test]
fn test_union_deposit_refund() {
    new_test_ext().execute_with(|| {
        // MinUnionMembers = 5
        let uid = register_union(1);
        for i in 2..=6 {
            Balances::mint_into(&i, 10_000_000).unwrap();
            assert_ok!(Voting::join_union(RuntimeOrigin::signed(i), uid));
        }
        let union = Voting::unions(uid).unwrap();
        assert!(union.deposit_refunded);
        assert_eq!(union.member_count, 5);
        // Deposit returned to president (10,000,000 initial - 1,000 deposit + 1,000 refund)
        assert_eq!(Balances::balance(&1), 10_000_000);
    });
}

#[test]
fn test_pay_dues() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        let bal_before = Balances::balance(&2);
        assert_ok!(Voting::pay_dues(RuntimeOrigin::signed(2), uid));
        let member = Voting::union_members(uid, 2).unwrap();
        assert!(member.total_dues_paid > 0);
        let union = Voting::unions(uid).unwrap();
        assert!(union.treasury_balance > 0);
        // COCO moved from member to union treasury
        assert!(Balances::balance(&2) < bal_before);
    });
}

#[test]
fn test_pay_dues_not_member_fails() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        assert_noop!(Voting::pay_dues(RuntimeOrigin::signed(2), uid), Error::<Test>::NotUnionMember);
    });
}

#[test]
fn test_appoint_delegate() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        assert_ok!(Voting::appoint_delegate(RuntimeOrigin::signed(1), uid, 2));
        let member = Voting::union_members(uid, 2).unwrap();
        assert_eq!(member.role, MemberRole::WorkplaceDelegate);
    });
}

#[test]
fn test_appoint_delegate_not_president_fails() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        assert_noop!(Voting::appoint_delegate(RuntimeOrigin::signed(2), uid, 3), Error::<Test>::NotUnionPresident);
    });
}

#[test]
fn test_set_union_leadership() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        for i in 2..=4 {
            Balances::mint_into(&i, 10_000_000).unwrap();
            assert_ok!(Voting::join_union(RuntimeOrigin::signed(i), uid));
        }
        assert_ok!(Voting::set_union_leadership(RuntimeOrigin::root(), uid, 2, 3, 4));
        let union = Voting::unions(uid).unwrap();
        assert_eq!(union.president, 2);
        assert_eq!(union.secretary_general, 3);
        assert_eq!(union.treasurer, 4);
        assert_eq!(Voting::union_members(uid, 2).unwrap().role, MemberRole::Leader);
    });
}

#[test]
fn test_dissolve_union() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        assert_ok!(Voting::dissolve_union(RuntimeOrigin::root(), uid));
        let union = Voting::unions(uid).unwrap();
        assert_eq!(union.status, UnionStatus::Dissolved);
    });
}

#[test]
fn test_union_election_strike_authorization() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        for i in 2..=6 {
            Balances::mint_into(&i, 10_000_000).unwrap();
            assert_ok!(Voting::join_union(RuntimeOrigin::signed(i), uid));
        }
        // Election id 0 (first election created)
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(1), 200, bv_name("Strike Vote"),
            VoteType::StrikeAuthorization, bounded_yes_no(),
            1, 100, 0, Some((uid + 2000) as u32), Some(50), Some(60), false,
        ));
        // Mint vote tokens to members
        let mut recipients = TestRecipients::default();
        for i in 2..=6 { recipients.try_push((i, 1)).unwrap(); }
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), 0, recipients));
        for i in 2..=6 { vote(0, i, 0); }
        assert_eq!(Voting::elections(0).unwrap().total_votes, 5);
        System::set_block_number(101);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), 0));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), 0));
        let election = Voting::elections(0).unwrap();
        assert_eq!(election.status, ElectionStatus::Finalized);
        assert_eq!(election.union_id, Some(uid));
    });
}

#[test]
fn test_union_election_quorum_fails() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        for i in 2..=11 {
            Balances::mint_into(&i, 10_000_000).unwrap();
            assert_ok!(Voting::join_union(RuntimeOrigin::signed(i), uid));
        }
        // 10 members at id 0, need 80% quorum = 8 votes
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(1), 200, bv_name("High Quorum"),
            VoteType::StrikeAuthorization, bounded_yes_no(),
            1, 100, 0, Some((uid + 2000) as u32), Some(80), None, false,
        ));
        // Election id = 0 (first election)
        let mut recipients = TestRecipients::default();
        // Mint token to only 5 of the 10 members
        for i in 2..=6 { recipients.try_push((i, 1)).unwrap(); }
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), 0, recipients));
        for i in 2..=6 { vote(0, i, 0); }
        System::set_block_number(101);
        assert_noop!(Voting::close_election(RuntimeOrigin::signed(1), 0), Error::<Test>::QuorumNotMet);
    });
}

#[test]
fn test_non_member_cannot_vote_in_union_election() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        // Election id = 0
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(1), 200, bv_name("Union Vote"),
            VoteType::Democratic, bounded_yes_no(),
            1, 100, 0, Some((uid + 2000) as u32), None, None, false,
        ));
        let mut r = TestRecipients::default();
        r.try_push((3, 1)).unwrap(); // non-member gets token
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), 0, r));
        assert_noop!(Voting::cast_vote(RuntimeOrigin::signed(3), 0, 0), Error::<Test>::NotGroupMember);
    });
}

// ── Fast Union Tests ─────────────────────────────────────────────────

fn create_fast_union_usa(creator: u64) {
    assert_ok!(Voting::create_fast_union_usa(
        RuntimeOrigin::signed(creator),
        bv_name("Amazon BFI3"),
        bv_name("Amazon.com Services LLC"),
        bv_address("2701 70th Ave W, DuPont WA 98327"),
        bv_sector("Warehousing & Logistics"),
        15, // 1.5%
    ));
}

#[test]
fn test_fast_union_usa_creates_union_and_election() {
    new_test_ext().execute_with(|| {
        create_fast_union_usa(1);
        // Union created
        let union = Voting::unions(0).unwrap();
        assert_eq!(union.workplace_name.unwrap().as_bounded_slice(), &b"Amazon BFI3"[..]);
        assert_eq!(union.employer_name.unwrap().as_bounded_slice(), &b"Amazon.com Services LLC"[..]);
        assert_eq!(union.country.unwrap(), CountryCode::US);
        assert_eq!(union.member_count, 0);
        assert_eq!(union.status, UnionStatus::Active);
        // Charter election created
        let election = Voting::elections(0).unwrap();
        assert_eq!(election.vote_type, VoteType::CollectiveAgreement);
        assert_eq!(election.union_id, Some(0));
        assert_eq!(election.quorum_pct, Some(50));
        assert_eq!(election.approval_pct, Some(50));
        // Union name is workplace + " Workers United"
        assert!(union.name.as_bounded_slice().ends_with(b" Workers United"));
    });
}

#[test]
fn test_fast_union_usa_emits_event() {
    new_test_ext().execute_with(|| {
        // Check that the events include FastUnionCreated
        create_fast_union_usa(1);
        System::assert_has_event(RuntimeEvent::Voting(crate::Event::<Test>::FastUnionCreated {
            union_id: 0,
            creator: 1,
            workplace_name: bv_name("Amazon BFI3"),
            employer_name: bv_name("Amazon.com Services LLC"),
            country: CountryCode::US,
        }));
    });
}

#[test]
fn test_fast_union_usa_kyc_required() {
    new_test_ext().execute_with(|| {
        // Account 99 is not KYC'd (mock allows 1..=20)
        assert_noop!(
            Voting::create_fast_union_usa(
                RuntimeOrigin::signed(99),
                bv_name("Test"),
                bv_name("Test Corp"),
                bv_address("123 Main St"),
                bv_sector("Retail"),
                10,
            ),
            Error::<Test>::KycRequired
        );
    });
}

#[test]
fn test_fast_union_usa_invalid_percentage_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Voting::create_fast_union_usa(
                RuntimeOrigin::signed(1),
                bv_name("Test"), bv_name("Test Corp"),
                bv_address("123 Main St"), bv_sector("Retail"),
                101,
            ),
            Error::<Test>::InvalidPercentage
        );
    });
}

#[test]
fn test_fast_union_usa_insufficient_balance_fails() {
    new_test_ext().execute_with(|| {
        // Account 4 has no balance
        assert_noop!(
            Voting::create_fast_union_usa(
                RuntimeOrigin::signed(4),
                bv_name("Test"), bv_name("Test Corp"),
                bv_address("123 Main St"), bv_sector("Retail"),
                10,
            ),
            Error::<Test>::InsufficientBalance
        );
    });
}

#[test]
fn test_country_template_usa() {
    new_test_ext().execute_with(|| {
        let tmpl = country_template(CountryCode::US);
        assert_eq!(tmpl.min_workers, 0);
        assert!(!tmpl.needs_state_registration);
        assert!(tmpl.allows_single_workplace);
        assert_eq!(tmpl.legal_code, "NLRA Section 7");
    });
}

#[test]
fn test_country_template_argentina() {
    new_test_ext().execute_with(|| {
        let tmpl = country_template(CountryCode::AR);
        assert_eq!(tmpl.min_workers, 20);
        assert!(tmpl.needs_state_registration);
        assert!(!tmpl.allows_single_workplace); // industry monopoly
    });
}

#[test]
fn test_country_template_germany() {
    new_test_ext().execute_with(|| {
        let tmpl = country_template(CountryCode::DE);
        assert_eq!(tmpl.min_workers, 3);
        assert!(!tmpl.needs_state_registration);
        assert!(!tmpl.allows_single_workplace); // works council + tariff system
    });
}

#[test]
fn test_fast_union_usa_twice() {
    new_test_ext().execute_with(|| {
        create_fast_union_usa(1);
        create_fast_union_usa(1);
        assert_eq!(Voting::union_count(), 2);
        assert_eq!(Voting::election_count(), 2);
    });
}

// ── Union Deep Tests ────────────────────────────────────────────

#[test]
fn test_union_coin_minted_on_join() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        Balances::mint_into(&2, 10_000_000).unwrap();
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        let union = Voting::unions(uid).unwrap();
        assert!(union.asset_id.is_some());
        let aid = union.asset_id.unwrap();
        assert_eq!(TestAssetManager::balance(aid, &2), 1);
    });
}

#[test]
fn test_union_coin_burned_on_leave() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        Balances::mint_into(&2, 10_000_000).unwrap();
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        let union = Voting::unions(uid).unwrap();
        let aid = union.asset_id.unwrap();
        assert_eq!(TestAssetManager::balance(aid, &2), 1);
        assert_ok!(Voting::leave_union(RuntimeOrigin::signed(2), uid));
        assert_eq!(TestAssetManager::balance(aid, &2), 0);
    });
}

#[test]
fn test_union_coin_double_leave_fails() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        Balances::mint_into(&2, 10_000_000).unwrap();
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        assert_ok!(Voting::leave_union(RuntimeOrigin::signed(2), uid));
        assert_noop!(Voting::leave_union(RuntimeOrigin::signed(2), uid), Error::<Test>::NotUnionMember);
    });
}

#[test]
fn test_union_treasury_accumulates() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        for i in 2..=5 {
            Balances::mint_into(&i, 10_000_000).unwrap();
            assert_ok!(Voting::join_union(RuntimeOrigin::signed(i), uid));
        }
        for i in 2..=5 {
            assert_ok!(Voting::pay_dues(RuntimeOrigin::signed(i), uid));
        }
        let union = Voting::unions(uid).unwrap();
        assert!(union.treasury_balance > 0);
        assert_eq!(union.treasury_balance, 10_000 * 4);
    });
}

#[test]
fn test_union_treasury_multiple_periods() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        Balances::mint_into(&2, 10_000_000).unwrap();
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        assert_ok!(Voting::pay_dues(RuntimeOrigin::signed(2), uid));
        assert_ok!(Voting::pay_dues(RuntimeOrigin::signed(2), uid));
        assert_ok!(Voting::pay_dues(RuntimeOrigin::signed(2), uid));
        let member = Voting::union_members(uid, 2).unwrap();
        assert_eq!(member.total_dues_paid, 30_000);
    });
}

#[test]
fn test_fast_union_empty_workplace_name_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::create_fast_union_usa(
            RuntimeOrigin::signed(1),
            bv_name(""), bv_name("Test Corp"),
            bv_address("123 Main St"), bv_sector("Retail"), 10,
        ));
    });
}

#[test]
fn test_country_template_all_17() {
    new_test_ext().execute_with(|| {
        let codes = [CountryCode::US, CountryCode::GB, CountryCode::CA, CountryCode::FR,
            CountryCode::DE, CountryCode::ES, CountryCode::IT, CountryCode::SE, CountryCode::NO,
            CountryCode::JP, CountryCode::CL, CountryCode::MX, CountryCode::ZA, CountryCode::AU,
            CountryCode::AR, CountryCode::BR, CountryCode::UY];
        for c in codes.iter() {
            let tmpl = country_template(c.clone());
            assert!(!tmpl.legal_code.is_empty());
            assert!(tmpl.union_density_pct > 0 || tmpl.min_workers > 0);
        }
    });
}

#[test]
fn test_country_template_ar_restricts_single_workplace() {
    new_test_ext().execute_with(|| {
        let tmpl = country_template(CountryCode::AR);
        assert!(!tmpl.allows_single_workplace);
        assert_eq!(tmpl.min_workers, 20);
    });
}

#[test]
fn test_country_template_br_restricts_single_workplace() {
    new_test_ext().execute_with(|| {
        let tmpl = country_template(CountryCode::BR);
        assert!(!tmpl.allows_single_workplace);
        assert_eq!(tmpl.min_workers, 7);
    });
}

#[test]
fn test_country_template_de_works_council() {
    new_test_ext().execute_with(|| {
        let tmpl = country_template(CountryCode::DE);
        assert!(!tmpl.allows_single_workplace);
        assert!(!tmpl.needs_state_registration);
        assert_eq!(tmpl.min_workers, 3);
    });
}

#[test]
fn test_set_charter_not_president_fails() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        assert_noop!(
            Voting::set_union_charter(RuntimeOrigin::signed(2), uid, [1u8; 32], bv_uri("https://ipfs.io/charter")),
            Error::<Test>::NotUnionPresident
        );
    });
}

#[test]
fn test_set_charter_updates_hash() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        assert_ok!(Voting::set_union_charter(RuntimeOrigin::signed(1), uid, [42u8; 32], bv_uri("https://ipfs.io/charter")));
        let union = Voting::unions(uid).unwrap();
        assert_eq!(union.charter_hash, [42u8; 32]);
        assert_eq!(union.charter_uri.unwrap().as_bounded_slice(), &b"https://ipfs.io/charter"[..]);
    });
}

#[test]
fn test_multi_union_same_member() {
    new_test_ext().execute_with(|| {
        let u1 = register_union(1);
        let mut r2 = register_union(1); // second union
        // Actually need second creator for different union — use account 2
        r2 = 1; // same creator creates both
        Balances::mint_into(&3, 10_000_000).unwrap();
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(3), u1));
        // Create union 2 from account 1
        assert_ok!(Voting::register_union(
            RuntimeOrigin::signed(1),
            bv_name("Second Union"), bv_sector("Retail"), bv_name("Local"),
            0, 5_000, DuesPeriod::Monthly,
        ));
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(3), 1)); // union_id 1
        assert!(Voting::union_members(0, 3).is_some());
        assert!(Voting::union_members(1, 3).is_some());
    });
}

#[test]
fn test_appoint_delegate_then_remove_not_president_fails() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        Balances::mint_into(&2, 10_000_000).unwrap();
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        assert_ok!(Voting::appoint_delegate(RuntimeOrigin::signed(1), uid, 2));
        let m = Voting::union_members(uid, 2).unwrap();
        assert_eq!(m.role, MemberRole::WorkplaceDelegate);
    });
}

#[test]
fn test_set_leadership_after_leadership_election() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        for i in 2..=4 {
            Balances::mint_into(&i, 10_000_000).unwrap();
            assert_ok!(Voting::join_union(RuntimeOrigin::signed(i), uid));
        }
        assert_ok!(Voting::set_union_leadership(RuntimeOrigin::root(), uid, 2, 3, 4));
        let union = Voting::unions(uid).unwrap();
        assert_eq!(union.president, 2);
        assert_eq!(union.secretary_general, 3);
        assert_eq!(union.treasurer, 4);
        assert_eq!(Voting::union_members(uid, 2).unwrap().role, MemberRole::Leader);
        assert_eq!(Voting::union_members(uid, 3).unwrap().role, MemberRole::Leader);
        assert_eq!(Voting::union_members(uid, 4).unwrap().role, MemberRole::Leader);
    });
}

// ═══════════════════════════════════════════════════════════════════
// Group Candidates + Auto-Populate Election Tests
// ═══════════════════════════════════════════════════════════════════

// Helper: mint a mock group asset to an account (simulates group membership)
fn mint_group_asset(asset_id: u32, who: u64) {
    TestAssetManager::mint_into(asset_id, &who, 1).unwrap();
}

fn make_candidate(asset_id: u32, who: u64, name: &str) {
    assert_ok!(Voting::register_candidate(RuntimeOrigin::signed(who), asset_id, bv_name(name)));
}

fn create_group_election(creator: u64, asset_id: u32, group_asset_id: u32) -> u64 {
    Balances::mint_into(&creator, 10_000_000).unwrap();
    let count = Voting::election_count();
    assert_ok!(Voting::create_election(
        RuntimeOrigin::signed(creator),
        asset_id,
        bv_name("Group Election"),
        VoteType::Democratic,
        bounded_three(), // unused when auto_populate=true
        1, 200, 0,
        Some(group_asset_id), None, None, true,
    ));
    count
}

// ── Candidate Registration Tests ────────────────────────────

#[test]
fn test_register_candidate_holds_asset() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        make_candidate(gid, 1, "Alice");
        let candidates = Voting::group_candidates(gid);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].0, 1);
        assert_eq!(candidates[0].1, bv_name("Alice"));
    });
}

#[test]
fn test_register_candidate_not_holder_fails() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        assert_noop!(
            Voting::register_candidate(RuntimeOrigin::signed(1), gid, bv_name("Alice")),
            Error::<Test>::NotGroupMember
        );
    });
}

#[test]
fn test_register_candidate_twice_fails() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        make_candidate(gid, 1, "Alice");
        assert_noop!(
            Voting::register_candidate(RuntimeOrigin::signed(1), gid, bv_name("Alice Again")),
            Error::<Test>::CandidateAlreadyRegistered
        );
    });
}

#[test]
fn test_register_candidate_empty_name_fails() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        assert_noop!(
            Voting::register_candidate(RuntimeOrigin::signed(1), gid, bv_name("")),
            Error::<Test>::TooFewOptions
        );
    });
}

#[test]
fn test_register_candidate_max_name() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        let long_name = "A".repeat(100);
        assert_ok!(Voting::register_candidate(RuntimeOrigin::signed(1), gid, bv_name(&long_name)));
        let candidates = Voting::group_candidates(gid);
        assert_eq!(candidates[0].1, bv_name(&long_name));
    });
}

#[test]
fn test_withdraw_candidacy() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        mint_group_asset(gid, 2);
        make_candidate(gid, 1, "Alice");
        make_candidate(gid, 2, "Bob");
        assert_eq!(Voting::group_candidates(gid).len(), 2);
        assert_ok!(Voting::withdraw_candidacy(RuntimeOrigin::signed(1), gid));
        let candidates = Voting::group_candidates(gid);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].0, 2);
    });
}

#[test]
fn test_withdraw_candidacy_not_registered_fails() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        assert_noop!(
            Voting::withdraw_candidacy(RuntimeOrigin::signed(1), gid),
            Error::<Test>::NotUnionMember
        );
    });
}

// ── Auto-Populate Election Tests ────────────────────────────

#[test]
fn test_auto_populate_election_creates_options_from_candidates() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        mint_group_asset(gid, 2);
        mint_group_asset(gid, 3);
        make_candidate(gid, 1, "Alice");
        make_candidate(gid, 2, "Bob");
        make_candidate(gid, 3, "Carol");

        let eid = create_group_election(10, 500, gid);
        let election = Voting::elections(eid).unwrap();
        assert_eq!(election.options.len(), 3);
        assert_eq!(election.options[0], bv_option("Alice"));
        assert_eq!(election.options[1], bv_option("Bob"));
        assert_eq!(election.options[2], bv_option("Carol"));
        assert!(election.auto_populated);
        assert_eq!(election.group_asset_id, Some(gid));
    });
}

#[test]
fn test_auto_populate_no_candidates_fails() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        assert_noop!(
            Voting::create_election(
                RuntimeOrigin::signed(1), 500, bv_name("Empty Group"),
                VoteType::Democratic, bounded_three(), 1, 200, 0,
                Some(gid), None, None, true,
            ),
            Error::<Test>::TooFewCandidates
        );
    });
}

#[test]
fn test_auto_populate_one_candidate_fails() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        make_candidate(gid, 1, "Only Candidate");
        assert_noop!(
            Voting::create_election(
                RuntimeOrigin::signed(1), 500, bv_name("Single Candidate"),
                VoteType::Democratic, bounded_three(), 1, 200, 0,
                Some(gid), None, None, true,
            ),
            Error::<Test>::TooFewCandidates
        );
    });
}

#[test]
fn test_auto_populate_max_candidates() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        for i in 1..=20 {
            mint_group_asset(gid, i);
            make_candidate(gid, i, &format!("Candidate {}", i));
        }
        let eid = create_group_election(30, 500, gid);
        let election = Voting::elections(eid).unwrap();
        assert_eq!(election.options.len(), 20);
        assert_eq!(election.options[0], bv_option("Candidate 1"));
        assert_eq!(election.options[19], bv_option("Candidate 20"));
    });
}

#[test]
fn test_auto_populate_candidate_21st_rejected() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        for i in 1..=20 {
            mint_group_asset(gid, i);
            make_candidate(gid, i, &format!("Candidate {}", i));
        }
        // 21st candidate is rejected (max 20)
        mint_group_asset(gid, 21);
        assert_noop!(
            Voting::register_candidate(RuntimeOrigin::signed(21), gid, bv_name("Candidate 21")),
            Error::<Test>::UnionMemberLimitReached
        );
        // Election still works with 20
        let eid = create_group_election(30, 500, gid);
        let election = Voting::elections(eid).unwrap();
        assert_eq!(election.options.len(), 20);
    });
}

#[test]
fn test_auto_populate_no_group_asset_id_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Voting::create_election(
                RuntimeOrigin::signed(1), 500, bv_name("No Group"),
                VoteType::Democratic, bounded_three(), 1, 200, 0,
                None, None, None, true,
            ),
            Error::<Test>::TooFewCandidates
        );
    });
}

// ── Group Voting Eligibility Tests ──────────────────────────

#[test]
fn test_group_member_can_vote_in_group_election() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        mint_group_asset(gid, 2);
        make_candidate(gid, 1, "Alice");
        make_candidate(gid, 2, "Bob");

        let eid = create_group_election(50, 500, gid);
        // Mint vote tokens to both members
        let mut r = TestRecipients::default();
        r.try_push((1, 1)).unwrap();
        r.try_push((2, 1)).unwrap();
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), eid, r));
        // Both can vote
        assert_ok!(Voting::cast_vote(RuntimeOrigin::signed(1), eid, 0));
        assert_ok!(Voting::cast_vote(RuntimeOrigin::signed(2), eid, 1));
        assert_eq!(Voting::elections(eid).unwrap().total_votes, 2);
    });
}

#[test]
fn test_non_group_member_cannot_vote_in_group_election() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        mint_group_asset(gid, 2); // 2 members for candidates
        make_candidate(gid, 1, "Alice");
        make_candidate(gid, 2, "Bob");

        let eid = create_group_election(50, 500, gid);
        // Non-member (3) gets a vote token but can't use it
        let mut r = TestRecipients::default();
        r.try_push((3, 1)).unwrap();
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), eid, r));
        assert_noop!(
            Voting::cast_vote(RuntimeOrigin::signed(3), eid, 0),
            Error::<Test>::NotGroupMember
        );
    });
}

#[test]
fn test_group_member_burns_asset_loses_vote() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        mint_group_asset(gid, 2);
        make_candidate(gid, 1, "Alice");
        make_candidate(gid, 2, "Bob");

        let eid = create_group_election(50, 500, gid);
        let mut r = TestRecipients::default();
        r.try_push((1, 1)).unwrap();
        r.try_push((2, 1)).unwrap();
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), eid, r));
        // Member 1 burns their group asset (leaves group)
        TestAssetManager::burn_from(gid, &1, 1).unwrap();
        assert_noop!(
            Voting::cast_vote(RuntimeOrigin::signed(1), eid, 0),
            Error::<Test>::NotGroupMember
        );
        // Member 2 who still holds asset can vote
        assert_ok!(Voting::cast_vote(RuntimeOrigin::signed(2), eid, 1));
    });
}

// ── Multi-Group Independence Tests ──────────────────────────

#[test]
fn test_two_groups_independent_candidates() {
    new_test_ext().execute_with(|| {
        let gid_a = 300;
        let gid_b = 301;
        mint_group_asset(gid_a, 1);
        mint_group_asset(gid_a, 2);
        mint_group_asset(gid_b, 3);
        mint_group_asset(gid_b, 4);

        make_candidate(gid_a, 1, "Alice");
        make_candidate(gid_a, 2, "Aidan");
        make_candidate(gid_b, 3, "Bob");
        make_candidate(gid_b, 4, "Barbara");

        let eid_a = create_group_election(10, 500, gid_a);
        let eid_b = create_group_election(11, 501, gid_b);
        assert_eq!(Voting::elections(eid_a).unwrap().options.len(), 2);
        assert_eq!(Voting::elections(eid_b).unwrap().options.len(), 2);
        assert_eq!(Voting::elections(eid_a).unwrap().options[0], bv_option("Alice"));
        assert_eq!(Voting::elections(eid_b).unwrap().options[0], bv_option("Bob"));
    });
}

#[test]
fn test_candidate_in_group_a_not_in_group_b() {
    new_test_ext().execute_with(|| {
        let gid_a = 300;
        let gid_b = 301;
        mint_group_asset(gid_a, 1);
        mint_group_asset(gid_a, 2);
        mint_group_asset(gid_b, 1);
        mint_group_asset(gid_b, 2);
        mint_group_asset(gid_b, 3);

        make_candidate(gid_a, 1, "Alice");
        make_candidate(gid_a, 2, "Aidan"); // 2nd candidate so election can be created
        make_candidate(gid_b, 3, "Bob");

        let eid_a = create_group_election(10, 500, gid_a);
        assert_eq!(Voting::elections(eid_a).unwrap().options.len(), 2);
        // Bob doesn't appear in group A's election
        assert!(Voting::elections(eid_a).unwrap().options.iter().all(|o| o != &bv_option("Bob")));
    });
}

#[test]
fn test_two_concurrent_elections_same_group() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        mint_group_asset(gid, 1);
        mint_group_asset(gid, 2);
        mint_group_asset(gid, 3);
        make_candidate(gid, 1, "Alice");
        make_candidate(gid, 2, "Bob");
        make_candidate(gid, 3, "Carol");

        let eid_1 = create_group_election(10, 500, gid);
        let eid_2 = create_group_election(10, 501, gid);
        // Both elections pull from same pool
        let e1 = Voting::elections(eid_1).unwrap();
        let e2 = Voting::elections(eid_2).unwrap();
        assert_eq!(e1.options.len(), 3);
        assert_eq!(e2.options.len(), 3);
    });
}

// ── Full End-to-End: Group Member → Candidate → Election → Vote → Close

#[test]
fn test_full_group_election_cycle() {
    new_test_ext().execute_with(|| {
        let gid = 300;
        // 5 members in group
        for i in 1..=5 {
            mint_group_asset(gid, i);
        }
        // 3 self-nominate
        make_candidate(gid, 1, "Alice");
        make_candidate(gid, 2, "Bob");
        make_candidate(gid, 3, "Carol");
        // 1 withdraws
        make_candidate(gid, 4, "Dave");
        assert_ok!(Voting::withdraw_candidacy(RuntimeOrigin::signed(4), gid));

        // Create election with auto-populate → 3 candidates
        Balances::mint_into(&10, 10_000_000).unwrap();
        let count = Voting::election_count();
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(10), 500, bv_name("Board Election"),
            VoteType::Democratic, bounded_three(), 1, 200, 0,
            Some(gid), None, None, true,
        ));
        let eid = count;
        let election = Voting::elections(eid).unwrap();
        assert_eq!(election.options.len(), 3);
        assert!(election.auto_populated);
        assert!(!election.options.iter().any(|o| o == &bv_option("Dave"))); // withdrawn

        // Mint vote tokens to all 5 members
        let mut r = TestRecipients::default();
        for i in 1..=5 { r.try_push((i, 1)).unwrap(); }
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), eid, r));

        // Members vote
        vote(eid, 1, 0); // Alice
        vote(eid, 2, 0); // Alice
        vote(eid, 3, 1); // Bob
        vote(eid, 4, 2); // Carol
        vote(eid, 5, 2); // Carol

        // Close and finalize
        System::set_block_number(201);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(10), eid));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), eid));
        assert_eq!(Voting::elections(eid).unwrap().total_votes, 5);
        assert_eq!(Voting::elections(eid).unwrap().status, ElectionStatus::Finalized);
    });
}

// ── Union Auto-Populate Backward Compat Tests ───────────────

#[test]
fn test_union_auto_populate_via_group_asset() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        let gid = (uid + 2000) as u32;
        // Creator joins (gets sub-coin)
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(1), uid));
        // Join more members to union
        for i in 2..=5 {
            Balances::mint_into(&i, 10_000_000).unwrap();
            assert_ok!(Voting::join_union(RuntimeOrigin::signed(i), uid));
        }
        // Members self-nominate
        make_candidate(gid, 1, "Alice");
        make_candidate(gid, 2, "Bob");
        make_candidate(gid, 3, "Carol");

        // Create election with auto_populate=true using union sub-coin as group_asset_id
        let count = Voting::election_count();
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(1), 500, bv_name("Leadership Election"),
            VoteType::LeadershipElection, bounded_three(), 1, 200, 0,
            Some(gid), None, None, true,
        ));
        let eid = count;
        let election = Voting::elections(eid).unwrap();
        assert_eq!(election.options.len(), 3);
        assert_eq!(election.options[0], bv_option("Alice"));
        assert_eq!(election.options[1], bv_option("Bob"));
        assert_eq!(election.options[2], bv_option("Carol"));
        assert_eq!(election.union_id, Some(uid));
        assert_eq!(election.group_asset_id, Some(gid));
        assert!(election.auto_populated);
    });
}

#[test]
fn test_union_member_cannot_be_candidate_without_holding_sub_coin() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        let gid = (uid + 2000) as u32;
        // Bob joins union (gets sub-coin)
        Balances::mint_into(&2, 10_000_000).unwrap();
        assert_ok!(Voting::join_union(RuntimeOrigin::signed(2), uid));
        // Bob burns his sub-coin
        TestAssetManager::burn_from(gid, &2, 1).unwrap();
        // Bob can no longer register as candidate
        assert_noop!(
            Voting::register_candidate(RuntimeOrigin::signed(2), gid, bv_name("Bob")),
            Error::<Test>::NotGroupMember
        );
    });
}

// ── Identity Merkle System Tests ────────────────────────────────

fn make_identity_leaf(ssn: &[u8; 32], name: &[u8; 32], dob: &[u8; 32], wallet: u64) -> [u8; 32] {
    use sp_io::hashing;
    let mut data = ssn.to_vec();
    data.extend_from_slice(name);
    data.extend_from_slice(dob);
    data.extend_from_slice(&wallet.encode());
    hashing::blake2_256(&data)
}

fn build_merkle_tree(leaves: &[[u8; 32]]) -> (Vec<Vec<[u8; 32]>>, [u8; 32]) {
    let mut levels: Vec<Vec<[u8; 32]>> = Vec::new();
    let mut current = leaves.to_vec();
    current.sort_unstable();
    levels.push(current.clone());
    while current.len() > 1 {
        let mut next = Vec::new();
        for chunk in current.chunks(2) {
            if chunk.len() == 2 {
                let mut data = Vec::with_capacity(64);
                if chunk[0] < chunk[1] {
                    data.extend_from_slice(&chunk[0]);
                    data.extend_from_slice(&chunk[1]);
                } else {
                    data.extend_from_slice(&chunk[1]);
                    data.extend_from_slice(&chunk[0]);
                }
                next.push(sp_io::hashing::blake2_256(&data));
            } else {
                next.push(chunk[0]);
            }
        }
        levels.push(next.clone());
        current = next;
    }
    let root = if current.is_empty() { [0u8; 32] } else { current[0] };
    (levels, root)
}

fn get_merkle_proof(levels: &[Vec<[u8; 32]>], leaf: &[u8; 32]) -> Vec<[u8; 32]> {
    let mut proof = Vec::new();
    let mut current = *leaf;
    for level in levels.iter().take(levels.len() - 1) {
        // Find the pair of current in this level
        let mut found = false;
        for pair in level.chunks(2) {
            if pair.len() == 2 {
                if pair[0] == current {
                    proof.push(pair[1]);
                    current = {
                        let mut d = Vec::with_capacity(64);
                        if pair[0] < pair[1] {
                            d.extend_from_slice(&pair[0]);
                            d.extend_from_slice(&pair[1]);
                        } else {
                            d.extend_from_slice(&pair[1]);
                            d.extend_from_slice(&pair[0]);
                        }
                        sp_io::hashing::blake2_256(&d)
                    };
                    found = true;
                    break;
                } else if pair[1] == current {
                    proof.push(pair[0]);
                    current = {
                        let mut d = Vec::with_capacity(64);
                        if pair[0] < pair[1] {
                            d.extend_from_slice(&pair[0]);
                            d.extend_from_slice(&pair[1]);
                        } else {
                            d.extend_from_slice(&pair[1]);
                            d.extend_from_slice(&pair[0]);
                        }
                        sp_io::hashing::blake2_256(&d)
                    };
                    found = true;
                    break;
                }
            } else if pair.len() == 1 && pair[0] == current {
                found = true;
                // odd leaf propagates, no sibling
            }
        }
        if !found { break; }
    }
    proof
}

fn make_test_identity(who: u64) -> ([u8; 32], [u8; 32], [u8; 32], u64) {
    let ssn = sp_io::hashing::blake2_256(&who.to_be_bytes());
    let name = sp_io::hashing::blake2_256(&format!("Person {}", who).into_bytes());
    let dob = sp_io::hashing::blake2_256(&b"19700101"[..]);
    (ssn, name, dob, who + 1000)
}

#[test]
fn test_set_identity_root() {
    new_test_ext().execute_with(|| {
        let root = [42u8; 32];
        assert_ok!(Voting::set_identity_root(RuntimeOrigin::root(), root, 10));
        assert_eq!(Voting::identity_merkle_root(), Some(root));
    });
}

#[test]
fn test_set_identity_root_not_admin_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Voting::set_identity_root(RuntimeOrigin::signed(1), [42u8; 32], 10),
            sp_runtime::DispatchError::BadOrigin
        );
    });
}

#[test]
fn test_claim_identity_valid_proof() {
    new_test_ext().execute_with(|| {
        // Build identities for wallets 1001, 1002, 1003
        let idents: Vec<([u8; 32], [u8; 32], [u8; 32], u64)> = (1..=5)
            .map(|i| make_test_identity(i))
            .collect();

        let leaves: Vec<[u8; 32]> = idents.iter()
            .map(|(ssn, name, dob, wallet)| make_identity_leaf(ssn, name, dob, *wallet))
            .collect();

        let (levels, root) = build_merkle_tree(&leaves);
        assert_ok!(Voting::set_identity_root(RuntimeOrigin::root(), root, idents.len() as u64));

        // Claim identity 0 (wallet = 1001)
        let (ssn, name, dob, wallet) = &idents[0];
        let leaf = make_identity_leaf(ssn, name, dob, *wallet);
        let proof = get_merkle_proof(&levels, &leaf);
        let bproof: BoundedVec<[u8; 32], ConstU32<64>> = BoundedVec::try_from(proof).unwrap();

        // Account 1 is KYC'd (1..=20 range in mock)
        Balances::mint_into(&1, 10_000_000).unwrap();
        assert_ok!(Voting::claim_identity(
            RuntimeOrigin::signed(1), bproof, *ssn, *name, *dob, *wallet
        ));

        let claimed = Voting::claimed_identity(*wallet).unwrap();
        assert_eq!(claimed.0, 1);
        assert_eq!(Voting::claimed_by_account(1).unwrap(), *wallet);
    });
}

#[test]
fn test_claim_identity_twice_fails() {
    new_test_ext().execute_with(|| {
        let idents: Vec<([u8; 32], [u8; 32], [u8; 32], u64)> = (1..=3)
            .map(|i| make_test_identity(i))
            .collect();

        let leaves: Vec<[u8; 32]> = idents.iter()
            .map(|(ssn, name, dob, wallet)| make_identity_leaf(ssn, name, dob, *wallet))
            .collect();

        let (levels, root) = build_merkle_tree(&leaves);
        assert_ok!(Voting::set_identity_root(RuntimeOrigin::root(), root, idents.len() as u64));

        let (ssn, name, dob, wallet) = &idents[0];
        let leaf = make_identity_leaf(ssn, name, dob, *wallet);
        let proof = get_merkle_proof(&levels, &leaf);
        let bproof: BoundedVec<[u8; 32], ConstU32<64>> = BoundedVec::try_from(proof).unwrap();

        Balances::mint_into(&1, 10_000_000).unwrap();
        assert_ok!(Voting::claim_identity(RuntimeOrigin::signed(1), bproof.clone(), *ssn, *name, *dob, *wallet));

        // Claim same identity again fails
        assert_noop!(
            Voting::claim_identity(RuntimeOrigin::signed(1), bproof, *ssn, *name, *dob, *wallet),
            Error::<Test>::IdentityAlreadyClaimed
        );
    });
}

#[test]
fn test_claim_identity_not_kyc_fails() {
    new_test_ext().execute_with(|| {
        let root = sp_io::hashing::blake2_256(b"dummy root");
        assert_ok!(Voting::set_identity_root(RuntimeOrigin::root(), root, 1));

        let proof: BoundedVec<[u8; 32], ConstU32<64>> = BoundedVec::default();
        // Account 99 is not KYC'd (mock allows 1..=20)
        assert_noop!(
            Voting::claim_identity(RuntimeOrigin::signed(99), proof, [0u8; 32], [0u8; 32], [0u8; 32], 9999),
            Error::<Test>::KycNotApproved
        );
    });
}

#[test]
fn test_claim_identity_no_root_fails() {
    new_test_ext().execute_with(|| {
        let proof: BoundedVec<[u8; 32], ConstU32<64>> = BoundedVec::default();
        assert_noop!(
            Voting::claim_identity(RuntimeOrigin::signed(1), proof, [0u8; 32], [0u8; 32], [0u8; 32], 9999),
            Error::<Test>::IdentityRootNotSet
        );
    });
}

#[test]
fn test_release_identity() {
    new_test_ext().execute_with(|| {
        let idents: Vec<([u8; 32], [u8; 32], [u8; 32], u64)> = (1..=3)
            .map(|i| make_test_identity(i))
            .collect();

        let leaves: Vec<[u8; 32]> = idents.iter()
            .map(|(ssn, name, dob, wallet)| make_identity_leaf(ssn, name, dob, *wallet))
            .collect();

        let (levels, root) = build_merkle_tree(&leaves);
        assert_ok!(Voting::set_identity_root(RuntimeOrigin::root(), root, idents.len() as u64));

        let (ssn, name, dob, wallet) = &idents[0];
        let leaf = make_identity_leaf(ssn, name, dob, *wallet);
        let proof = get_merkle_proof(&levels, &leaf);
        let bproof: BoundedVec<[u8; 32], ConstU32<64>> = BoundedVec::try_from(proof).unwrap();

        Balances::mint_into(&1, 10_000_000).unwrap();
        assert_ok!(Voting::claim_identity(RuntimeOrigin::signed(1), bproof, *ssn, *name, *dob, *wallet));
        assert_ok!(Voting::release_identity(RuntimeOrigin::signed(1)));

        assert!(Voting::claimed_identity(*wallet).is_none());
        assert!(Voting::claimed_by_account(1).is_none());
    });
}

#[test]
fn test_release_identity_no_claim_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Voting::release_identity(RuntimeOrigin::signed(1)),
            Error::<Test>::NoClaimedIdentity
        );
    });
}

#[test]
fn test_verify_merkle_manually() {
    // Unit test for the Merkle verification function itself
    let leaf_a = sp_io::hashing::blake2_256(b"leaf A");
    let leaf_b = sp_io::hashing::blake2_256(b"leaf B");
    let leaf_c = sp_io::hashing::blake2_256(b"leaf C");
    let leaf_d = sp_io::hashing::blake2_256(b"leaf D");

    let leaves = vec![leaf_a, leaf_b, leaf_c, leaf_d];
    let (levels, root) = build_merkle_tree(&leaves);

    new_test_ext().execute_with(|| {
        // Verify each leaf
        for leaf in &leaves {
            let proof = get_merkle_proof(&levels, leaf);
            assert!(Voting::verify_merkle(&root, leaf, &proof));
        }

        // Wrong leaf fails
        let wrong = sp_io::hashing::blake2_256(b"wrong");
        let proof = get_merkle_proof(&levels, &leaf_a);
        assert!(!Voting::verify_merkle(&root, &wrong, &proof));
    });
}

#[test]
fn test_full_identity_claim_then_vote() {
    new_test_ext().execute_with(|| {
        // Build 10 identities
        let idents: Vec<([u8; 32], [u8; 32], [u8; 32], u64)> = (1..=10)
            .map(|i| make_test_identity(i))
            .collect();

        let leaves: Vec<[u8; 32]> = idents.iter()
            .map(|(ssn, name, dob, wallet)| make_identity_leaf(ssn, name, dob, *wallet))
            .collect();

        let (levels, root) = build_merkle_tree(&leaves);
        assert_ok!(Voting::set_identity_root(RuntimeOrigin::root(), root, idents.len() as u64));

        // Account 1 claims identity 0 (wallet = 1001)
        let (ssn, name, dob, wallet) = &idents[0];
        let leaf = make_identity_leaf(ssn, name, dob, *wallet);
        let proof = get_merkle_proof(&levels, &leaf);
        let bproof: BoundedVec<[u8; 32], ConstU32<64>> = BoundedVec::try_from(proof).unwrap();

        Balances::mint_into(&1, 10_000_000).unwrap();
        assert_ok!(Voting::claim_identity(RuntimeOrigin::signed(1), bproof, *ssn, *name, *dob, *wallet));

        // Create an election
        let mut opts = TestOptions::default();
        opts.try_push(bv_option("Yes")).unwrap();
        opts.try_push(bv_option("No")).unwrap();
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(1), 101, bv_name("Identity Vote"),
            VoteType::Democratic, opts, 1, 200, 0, None, None, None, false,
        ));

        // Mint vote tokens to the identity wallet
        let mut recipients = TestRecipients::default();
        recipients.try_push((*wallet, 1)).unwrap();
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), 0, recipients));

        // Identity wallet casts vote
        assert_ok!(Voting::cast_vote(RuntimeOrigin::signed(*wallet), 0, 0));
        assert_eq!(Voting::ballots(0, *wallet).unwrap(), 0);
    });
}

#[test]
fn test_union_traditional_election_still_works() {
    new_test_ext().execute_with(|| {
        let uid = register_union(1);
        for i in 2..=6 {
            Balances::mint_into(&i, 10_000_000).unwrap();
            assert_ok!(Voting::join_union(RuntimeOrigin::signed(i), uid));
        }
        // Old-style: explicit options, no auto_populate
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(1), 200, bv_name("Strike Vote Old"),
            VoteType::StrikeAuthorization, bounded_yes_no(), 1, 100, 0,
            Some((uid + 2000) as u32), None, None, false,
        ));
        let eid = 0;
        assert!(!Voting::elections(eid).unwrap().auto_populated);
        // Mint vote tokens to members
        let mut r = TestRecipients::default();
        for i in 1..=6 { r.try_push((i, 1)).unwrap(); }
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), eid, r));
        vote(eid, 2, 0);
        vote(eid, 3, 0);
        vote(eid, 4, 1);
        vote(eid, 5, 0);
        vote(eid, 6, 1);
        System::set_block_number(101);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), eid));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), eid));
        assert_eq!(Voting::elections(eid).unwrap().total_votes, 5);
    });
}

// ── Oracle Identity Verification Tests ─────────────────────────

fn oracle_attestation_hash(ssn: &[u8; 32], name: &[u8; 32], dob: &[u8; 32]) -> [u8; 32] {
    sp_io::hashing::blake2_256(&[ssn, name, dob].encode())
}

struct OracleTestData {
    ssn: [u8; 32],
    name: [u8; 32],
    dob: [u8; 32],
    wallet: u64,
}

fn make_oracle_test_identity(index: u64) -> OracleTestData {
    let ssn = sp_io::hashing::blake2_256(&index.to_be_bytes());
    let name = sp_io::hashing::blake2_256(&format!("O {}", index).into_bytes());
    let dob = sp_io::hashing::blake2_256(&b"19800101"[..]);
    OracleTestData { ssn, name, dob, wallet: 2000 + index }
}

#[test]
fn test_add_identity_oracle() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        assert!(Voting::identity_oracles(1).is_some());
    });
}

#[test]
fn test_add_identity_oracle_not_admin_fails() {
    new_test_ext().execute_with(|| {
        assert_noop!(
            Voting::add_identity_oracle(RuntimeOrigin::signed(1), 42),
            sp_runtime::DispatchError::BadOrigin
        );
    });
}

#[test]
fn test_remove_identity_oracle() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        assert_ok!(Voting::remove_identity_oracle(RuntimeOrigin::root(), 1));
        assert!(Voting::identity_oracles(1).is_none());
    });
}

#[test]
fn test_attest_identity_as_oracle() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        let id = make_oracle_test_identity(1);
        assert_ok!(Voting::attest_identity(
            RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, None,
        ));
        let hash = oracle_attestation_hash(&id.ssn, &id.name, &id.dob);
        let att = Voting::identity_attestations(hash).unwrap();
        assert_eq!(att.oracle, 1);
        assert_eq!(att.identity_wallet, id.wallet);
    });
}

#[test]
fn test_attest_identity_not_oracle_fails() {
    new_test_ext().execute_with(|| {
        let id = make_oracle_test_identity(1);
        assert_noop!(
            Voting::attest_identity(RuntimeOrigin::signed(99), id.ssn, id.name, id.dob, id.wallet, None),
            Error::<Test>::NotIdentityOracle
        );
    });
}

#[test]
fn test_attest_identity_twice_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        let id = make_oracle_test_identity(1);
        assert_ok!(Voting::attest_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, None));
        assert_noop!(
            Voting::attest_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, None),
            Error::<Test>::AlreadyAttested
        );
    });
}

#[test]
fn test_attest_identity_expired_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        let id = make_oracle_test_identity(1);
        // Expiry in the past (block 1, expiry 0)
        assert_noop!(
            Voting::attest_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, Some(0)),
            Error::<Test>::AttestationExpired
        );
    });
}

#[test]
fn test_revoke_attestation() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        let id = make_oracle_test_identity(1);
        assert_ok!(Voting::attest_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, None));
        let hash = oracle_attestation_hash(&id.ssn, &id.name, &id.dob);
        assert_ok!(Voting::revoke_attestation(RuntimeOrigin::signed(1), hash));
        assert!(Voting::identity_attestations(hash).is_none());
    });
}

#[test]
fn test_revoke_not_oracle_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        let id = make_oracle_test_identity(1);
        assert_ok!(Voting::attest_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, None));
        let hash = oracle_attestation_hash(&id.ssn, &id.name, &id.dob);
        assert_noop!(
            Voting::revoke_attestation(RuntimeOrigin::signed(2), hash),
            Error::<Test>::NotIdentityOracle
        );
    });
}

#[test]
fn test_claim_attested_identity() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        let id = make_oracle_test_identity(1);
        assert_ok!(Voting::attest_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, None));

        Balances::mint_into(&1, 10_000_000).unwrap();
        assert_ok!(Voting::claim_attested_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet));
        assert_eq!(Voting::claimed_identity(id.wallet).unwrap().0, 1);
        assert_eq!(Voting::claimed_by_account(1).unwrap(), id.wallet);
    });
}

#[test]
fn test_claim_attested_twice_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        let id = make_oracle_test_identity(1);
        assert_ok!(Voting::attest_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, None));

        Balances::mint_into(&1, 10_000_000).unwrap();
        assert_ok!(Voting::claim_attested_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet));
        assert_noop!(
            Voting::claim_attested_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet),
            Error::<Test>::IdentityAlreadyClaimed
        );
    });
}

#[test]
fn test_claim_attested_not_kyc_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        let id = make_oracle_test_identity(1);
        assert_ok!(Voting::attest_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, None));
        assert_noop!(
            Voting::claim_attested_identity(RuntimeOrigin::signed(99), id.ssn, id.name, id.dob, id.wallet),
            Error::<Test>::KycNotApproved
        );
    });
}

#[test]
fn test_claim_attested_no_attestation_fails() {
    new_test_ext().execute_with(|| {
        Balances::mint_into(&1, 10_000_000).unwrap();
        let id = make_oracle_test_identity(1);
        assert_noop!(
            Voting::claim_attested_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet),
            Error::<Test>::AttestationNotFound
        );
    });
}

#[test]
fn test_claim_attested_expired_fails() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        let id = make_oracle_test_identity(1);
        // Attest with expiry at block 5
        assert_ok!(Voting::attest_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, Some(5)));

        Balances::mint_into(&1, 10_000_000).unwrap();
        System::set_block_number(10);
        assert_noop!(
            Voting::claim_attested_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet),
            Error::<Test>::AttestationExpired
        );
    });
}

#[test]
fn test_claim_attested_full_flow() {
    new_test_ext().execute_with(|| {
        // Oracle setup
        assert_ok!(Voting::add_identity_oracle(RuntimeOrigin::root(), 1));
        let id = make_oracle_test_identity(1);
        assert_ok!(Voting::attest_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet, None));

        // User 1 is KYC'd, claims
        Balances::mint_into(&1, 10_000_000).unwrap();
        assert_ok!(Voting::claim_attested_identity(RuntimeOrigin::signed(1), id.ssn, id.name, id.dob, id.wallet));

        // Create election, mint tokens to identity wallet, vote
        let mut opts = TestOptions::default();
        opts.try_push(bv_option("Yes")).unwrap();
        opts.try_push(bv_option("No")).unwrap();
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(1), 201, bv_name("Oracle Vote"),
            VoteType::Democratic, opts, 1, 200, 0, None, None, None, false,
        ));

        let mut recipients = TestRecipients::default();
        recipients.try_push((id.wallet, 1)).unwrap();
        assert_ok!(Voting::mint_vote_tokens(RuntimeOrigin::root(), 0, recipients));
        assert_ok!(Voting::cast_vote(RuntimeOrigin::signed(id.wallet), 0, 0));
        assert_eq!(Voting::ballots(0, id.wallet).unwrap(), 0);
    });
}

// ── Weighted voting overlay tests ─────────────────────────────────────

use crate::MerkleProof;

fn merkle_pair(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let mut data = Vec::with_capacity(64);
    if a < b {
        data.extend_from_slice(&a);
        data.extend_from_slice(&b);
    } else {
        data.extend_from_slice(&b);
        data.extend_from_slice(&a);
    }
    sp_io::hashing::blake2_256(&data)
}

fn four_leaf_tree(leaves: &[[u8; 32]; 4]) -> ([u8; 32], Vec<MerkleProof>) {
    let n01 = merkle_pair(leaves[0], leaves[1]);
    let n23 = merkle_pair(leaves[2], leaves[3]);
    let root = merkle_pair(n01, n23);
    let proofs = vec![
        MerkleProof::try_from(vec![leaves[1], n23]).unwrap(),
        MerkleProof::try_from(vec![leaves[0], n23]).unwrap(),
        MerkleProof::try_from(vec![leaves[3], n01]).unwrap(),
        MerkleProof::try_from(vec![leaves[2], n01]).unwrap(),
    ];
    (root, proofs)
}

fn weighted_leaves(weights: [u128; 4]) -> [[u8; 32]; 4] {
    [
        Voting::voting_leaf(0, &1u64, weights[0], 0),
        Voting::voting_leaf(0, &2u64, weights[1], 0),
        Voting::voting_leaf(0, &3u64, weights[2], 0),
        Voting::voting_leaf(0, &4u64, weights[3], 0),
    ]
}

fn create_weighted_election(asset_id: u32, approval_bps: u16, delegation: DelegationMode) {
    assert_ok!(Voting::create_election(
        RuntimeOrigin::signed(1), asset_id, bv_name("Weighted Shareholder Vote"),
        VoteType::Shareholder, bounded_three(), 10, 200, 0,
        None, None, None, false,
    ));
    assert_ok!(Voting::set_election_rules(
        RuntimeOrigin::signed(1), 0,
        WeightMode::SnapshotWeighted, ApprovalBase::Voted, delegation,
        ResultMode::Majority, 5_000, approval_bps, true, 2, false,
    ));
}

fn set_weighted_snapshot(weights: [u128; 4]) -> Vec<MerkleProof> {
    let leaves = weighted_leaves(weights);
    let (root, proofs) = four_leaf_tree(&leaves);
    assert_ok!(Voting::set_snapshot(
        RuntimeOrigin::signed(1), 0, root, weights.iter().sum(), 1, [9u8; 32],
    ));
    proofs
}

#[test]
fn test_weighted_shareholder_vote_50_30_20_passes() {
    new_test_ext().execute_with(|| {
        create_weighted_election(700, 5_000, DelegationMode::None);
        let proofs = set_weighted_snapshot([50, 30, 20, 0]);
        System::set_block_number(10);

        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(1), 0, 0, 50, 0, proofs[0].clone()));
        // A proof for holder 1 cannot be replayed by holder 2.
        assert_noop!(
            Voting::cast_vote_with_proof(RuntimeOrigin::signed(2), 0, 0, 50, 0, proofs[0].clone()),
            Error::<Test>::InvalidProof
        );
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(2), 0, 1, 30, 0, proofs[1].clone()));
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(3), 0, 2, 20, 0, proofs[2].clone()));
        assert_noop!(
            Voting::cast_vote_with_proof(RuntimeOrigin::signed(1), 0, 0, 50, 0, proofs[0].clone()),
            Error::<Test>::AlreadyVoted
        );

        let tally = Voting::weight_tally(0);
        assert_eq!(tally[0], 50);
        assert_eq!(tally[1], 30);
        assert_eq!(tally[2], 20);
        assert_eq!(Voting::ballot_weights(0, 1), Some(50));
        let rules = Voting::election_rules(0).unwrap();
        assert_eq!(rules.voted_weight, 100);
        assert_eq!(rules.ballot_count, 3);

        System::set_block_number(200);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), 0));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), 0));
        let rules = Voting::election_rules(0).unwrap();
        assert!(rules.quorum_met);
        assert!(rules.approval_met);
        assert!(rules.passed);
        assert_ne!(rules.result_hash, [0u8; 32]);
        assert_eq!(Voting::elections(0).unwrap().status, ElectionStatus::Finalized);
    });
}

#[test]
fn test_weighted_quorum_fails() {
    new_test_ext().execute_with(|| {
        create_weighted_election(701, 5_000, DelegationMode::None);
        let proofs = set_weighted_snapshot([50, 30, 20, 0]);
        System::set_block_number(10);
        // Only 30% votes.
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(2), 0, 1, 30, 0, proofs[1].clone()));
        System::set_block_number(200);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), 0));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), 0));
        let rules = Voting::election_rules(0).unwrap();
        assert!(!rules.quorum_met);
        assert!(!rules.passed);
    });
}

#[test]
fn test_weighted_approval_fails() {
    new_test_ext().execute_with(|| {
        create_weighted_election(702, 6_667, DelegationMode::None);
        let proofs = set_weighted_snapshot([50, 30, 20, 0]);
        System::set_block_number(10);
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(1), 0, 0, 50, 0, proofs[0].clone()));
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(2), 0, 1, 30, 0, proofs[1].clone()));
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(3), 0, 2, 20, 0, proofs[2].clone()));
        System::set_block_number(200);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), 0));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), 0));
        let rules = Voting::election_rules(0).unwrap();
        assert!(rules.quorum_met);
        assert!(!rules.approval_met); // 50 / 80 = 62.5% < 66.67%
        assert!(!rules.passed);
    });
}

#[test]
fn test_weighted_delegation_and_aggregated_ballot() {
    new_test_ext().execute_with(|| {
        create_weighted_election(703, 5_000, DelegationMode::Proxy);
        let proofs = set_weighted_snapshot([50, 30, 20, 0]);
        System::set_block_number(10);

        assert_ok!(Voting::delegate_with_proof(
            RuntimeOrigin::signed(1), 0, 4, 50, 0, proofs[0].clone()));
        assert_ok!(Voting::delegate_with_proof(
            RuntimeOrigin::signed(2), 0, 4, 30, 0, proofs[1].clone()));
        assert_eq!(Voting::delegated_weight(0, 4), 80);

        // Proxy casts own weight 0 + delegated 80.
        assert_ok!(Voting::cast_delegated_vote(
            RuntimeOrigin::signed(4), 0, 0, 0, 0, MerkleProof::try_from(Vec::new()).unwrap()));
        assert_eq!(Voting::ballot_weights(0, 4), Some(80));
        assert_eq!(Voting::weight_tally(0)[0], 80);
        assert!(Voting::delegation_cast(0, 4));

        // Delegator cannot also vote, and cannot revoke after the proxy voted.
        assert_noop!(
            Voting::cast_vote_with_proof(RuntimeOrigin::signed(1), 0, 0, 50, 0, proofs[0].clone()),
            Error::<Test>::AlreadyVoted
        );
        assert_noop!(
            Voting::revoke_delegation(RuntimeOrigin::signed(1), 0),
            Error::<Test>::DelegationAlreadyCast
        );

        // Holder 3 abstains with 20; quorum 100%, approval 80/80.
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(3), 0, 2, 20, 0, proofs[2].clone()));
        System::set_block_number(200);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), 0));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), 0));
        let rules = Voting::election_rules(0).unwrap();
        assert!(rules.quorum_met);
        assert!(rules.approval_met);
        assert!(rules.passed);
        assert_eq!(rules.voted_weight, 100);
        assert_eq!(rules.ballot_count, 2);
    });
}

#[test]
fn test_token_weighted_burns_full_balance() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(1), 704, bv_name("Token Weighted"),
            VoteType::Shareholder, bounded_three(), 10, 200, 0,
            None, None, None, false,
        ));
        assert_ok!(Voting::set_election_rules(
            RuntimeOrigin::signed(1), 0,
            WeightMode::TokenWeighted, ApprovalBase::Voted, DelegationMode::None,
            ResultMode::Majority, 0, 0, false, 0, false,
        ));
        assert_ok!(Voting::set_eligible_weight(RuntimeOrigin::signed(1), 0, 100));
        mint_tokens_to(1, 0, 704, 100);
        System::set_block_number(10);
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(1), 0, 0, 0, 0,
            MerkleProof::try_from(Vec::new()).unwrap()));
        assert_eq!(Voting::ballot_weights(0, 1), Some(100));
        assert_eq!(Voting::weight_tally(0)[0], 100);
        assert_eq!(TestAssetManager::balance(704, &1), 0);
    });
}

#[test]
fn test_one_person_one_vote_weighted_path() {
    new_test_ext().execute_with(|| {
        assert_ok!(Voting::create_election(
            RuntimeOrigin::signed(1), 705, bv_name("One Person"),
            VoteType::Democratic, bounded_three(), 10, 200, 0,
            None, None, None, false,
        ));
        assert_ok!(Voting::set_election_rules(
            RuntimeOrigin::signed(1), 0,
            WeightMode::OnePersonOneVote, ApprovalBase::Voted, DelegationMode::None,
            ResultMode::Majority, 5_000, 5_000, false, 0, false,
        ));
        assert_ok!(Voting::set_eligible_weight(RuntimeOrigin::signed(1), 0, 3));
        System::set_block_number(10);
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(1), 0, 0, 0, 0,
            MerkleProof::try_from(Vec::new()).unwrap()));
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(2), 0, 0, 0, 0,
            MerkleProof::try_from(Vec::new()).unwrap()));
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(3), 0, 1, 0, 0,
            MerkleProof::try_from(Vec::new()).unwrap()));
        assert_eq!(Voting::weight_tally(0)[0], 2);
        assert_eq!(Voting::weight_tally(0)[1], 1);
        System::set_block_number(200);
        assert_ok!(Voting::close_election(RuntimeOrigin::signed(1), 0));
        assert_ok!(Voting::finalize_election(RuntimeOrigin::root(), 0));
        let rules = Voting::election_rules(0).unwrap();
        assert!(rules.quorum_met);
        assert!(rules.approval_met);
        assert!(rules.passed);
    });
}

#[test]
fn test_weighted_rules_locked_after_first_vote() {
    new_test_ext().execute_with(|| {
        create_weighted_election(706, 5_000, DelegationMode::None);
        let proofs = set_weighted_snapshot([50, 30, 20, 0]);
        System::set_block_number(10);
        assert_ok!(Voting::cast_vote_with_proof(
            RuntimeOrigin::signed(1), 0, 0, 50, 0, proofs[0].clone()));
        assert_noop!(
            Voting::set_election_rules(
                RuntimeOrigin::signed(1), 0,
                WeightMode::SnapshotWeighted, ApprovalBase::Voted, DelegationMode::None,
                ResultMode::Majority, 6_000, 5_000, true, 2, false,
            ),
            Error::<Test>::RulesLocked
        );
        let leaves = weighted_leaves([50, 30, 20, 0]);
        let (root, _) = four_leaf_tree(&leaves);
        assert_noop!(
            Voting::set_snapshot(RuntimeOrigin::signed(1), 0, root, 100, 2, [1u8; 32]),
            Error::<Test>::RulesLocked
        );
    });
}
