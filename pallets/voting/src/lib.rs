#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(feature = "std")]
extern crate std;

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use frame_support::{
    dispatch::DispatchResult,
    ensure,
    pallet_prelude::*,
    traits::{
        Get,
        tokens::{
            fungible::Mutate as FungibleMutate,
            Fortitude, Precision, Preservation,
        },
    },
    PalletId,
};
use frame_system::pallet_prelude::*;
use scale_info::TypeInfo;
use sp_runtime::traits::{AccountIdConversion, AtLeast32BitUnsigned, Zero};
use sp_std::vec::Vec;

const MAX_PROOF_LEN: u32 = 64;

pub const MAX_NAME_LEN: u32 = 100;
pub const MAX_OPTION_LEN: u32 = 200;
pub const MAX_OPTIONS: u32 = 20;
pub const MAX_MINT_PER_BATCH: u32 = 100;
pub const MAX_SECTOR_LEN: u32 = 100;
pub const MAX_JURISDICTION_LEN: u32 = 100;
pub const MAX_ADDRESS_LEN: u32 = 200;
pub const MAX_URI_LEN: u32 = 256;

type NameVec = BoundedVec<u8, ConstU32<100>>;
type SectorVec = BoundedVec<u8, ConstU32<100>>;
type JurisdictionVec = BoundedVec<u8, ConstU32<100>>;
type AddressVec = BoundedVec<u8, ConstU32<200>>;
type UriVec = BoundedVec<u8, ConstU32<256>>;
type OptionVec = BoundedVec<u8, ConstU32<200>>;
type ElectionOptions = BoundedVec<OptionVec, ConstU32<20>>;
#[allow(dead_code)]
type RecipientsVec<T> = BoundedVec<(T, u128), ConstU32<100>>;
type WeightTallyVec = BoundedVec<u128, ConstU32<20>>;
type MerkleProof = BoundedVec<[u8; 32], ConstU32<32>>;

pub trait AssetManager<AccountId> {
    type Balance: AtLeast32BitUnsigned + Copy + Default + codec::Codec + MaxEncodedLen;
    fn transfer(asset_id: u32, from: &AccountId, to: &AccountId, amount: Self::Balance) -> DispatchResult;
    fn mint_into(asset_id: u32, to: &AccountId, amount: Self::Balance) -> DispatchResult;
    fn burn_from(asset_id: u32, from: &AccountId, amount: Self::Balance) -> DispatchResult;
    fn balance(asset_id: u32, who: &AccountId) -> Self::Balance;
    fn total_supply(asset_id: u32) -> Self::Balance;
    fn exists(asset_id: u32) -> bool;
    fn create(asset_id: u32, creator: &AccountId, min_balance: Self::Balance) -> DispatchResult;
}

pub trait KycCheck<AccountId> {
    fn is_kyc_approved(who: &AccountId) -> bool;
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum VoteType {
    Democratic,
    Shareholder,
    Open,
    Referendum,
    StrikeAuthorization,
    CollectiveAgreement,
    LeadershipElection,
    DuesChange,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum ElectionStatus {
    Active,
    Closed,
    Finalized,
    Cancelled,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum DuesPeriod {
    Weekly,
    Biweekly,
    Monthly,
    Quarterly,
    Yearly,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum UnionStatus {
    Active,
    Suspended,
    Dissolved,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum MemberRole {
    Member,
    WorkplaceDelegate,
    Leader,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum CountryCode {
    US, GB, CA, FR, DE, ES, IT, SE, NO, JP, CL, MX, ZA, AU, AR, BR, UY,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CountryTemplate {
    pub country: CountryCode,
    pub name: &'static str,
    pub min_workers: u32,
    pub needs_state_registration: bool,
    pub allows_single_workplace: bool,
    pub legal_code: &'static str,
    pub union_density_pct: u8,
    pub protection_rating: u8,
    pub recognition_process: &'static str,
}

pub fn country_template(code: CountryCode) -> CountryTemplate {
    match code {
        CountryCode::US => CountryTemplate {
            country: CountryCode::US, name: "United States", min_workers: 0,
            needs_state_registration: false, allows_single_workplace: true,
            legal_code: "NLRA Section 7", union_density_pct: 10, protection_rating: 7,
            recognition_process: "NLRB secret ballot election or voluntary card-check",
        },
        CountryCode::GB => CountryTemplate {
            country: CountryCode::GB, name: "United Kingdom", min_workers: 7,
            needs_state_registration: true, allows_single_workplace: true,
            legal_code: "TULRCA 1992 / Trade Union Act 2016", union_density_pct: 22, protection_rating: 7,
            recognition_process: "CAC statutory recognition (10% membership triggers ballot, 50%+1 wins, 40% turnout required)",
        },
        CountryCode::CA => CountryTemplate {
            country: CountryCode::CA, name: "Canada", min_workers: 2,
            needs_state_registration: true, allows_single_workplace: true,
            legal_code: "Canada Labour Code / Provincial Acts", union_density_pct: 29, protection_rating: 8,
            recognition_process: "Labour Board certification (card-check in some provinces, secret ballot in others)",
        },
        CountryCode::FR => CountryTemplate {
            country: CountryCode::FR, name: "France", min_workers: 2,
            needs_state_registration: true, allows_single_workplace: true,
            legal_code: "Code du Travail L2131-1", union_density_pct: 11, protection_rating: 8,
            recognition_process: "Deposit statutes with authorities; union representative if 10%+ in CSE elections",
        },
        CountryCode::DE => CountryTemplate {
            country: CountryCode::DE, name: "Germany", min_workers: 3,
            needs_state_registration: false, allows_single_workplace: false,
            legal_code: "Grundgesetz Art. 9(3) / BetrVG", union_density_pct: 16, protection_rating: 9,
            recognition_process: "Works council (Betriebsrat) formed by 3+ workers in 5+ employee workplaces; union Tariffahigkeit determined by labor court",
        },
        CountryCode::ES => CountryTemplate {
            country: CountryCode::ES, name: "Spain", min_workers: 2,
            needs_state_registration: true, allows_single_workplace: true,
            legal_code: "LOLS 11/1985", union_density_pct: 14, protection_rating: 8,
            recognition_process: "Deposit statutes with Oficina Pública; union section exists in any enterprise",
        },
        CountryCode::IT => CountryTemplate {
            country: CountryCode::IT, name: "Italy", min_workers: 2,
            needs_state_registration: false, allows_single_workplace: true,
            legal_code: "Costituzione Art. 39 / Statuto dei Lavoratori 300/1970", union_density_pct: 35, protection_rating: 8,
            recognition_process: "No formal registration; RSA formed by agreement or under Art. 19; most representative unions bargain",
        },
        CountryCode::SE => CountryTemplate {
            country: CountryCode::SE, name: "Sweden", min_workers: 2,
            needs_state_registration: false, allows_single_workplace: true,
            legal_code: "Regeringsformen 2:14 / MBL", union_density_pct: 70, protection_rating: 10,
            recognition_process: "Employer must bargain with union that has members; no state certification",
        },
        CountryCode::NO => CountryTemplate {
            country: CountryCode::NO, name: "Norway", min_workers: 2,
            needs_state_registration: false, allows_single_workplace: true,
            legal_code: "Grunnloven §101 / Hovedavtalen", union_density_pct: 50, protection_rating: 9,
            recognition_process: "Employer negotiates with union having members; Labor Court determines disputes",
        },
        CountryCode::JP => CountryTemplate {
            country: CountryCode::JP, name: "Japan", min_workers: 2,
            needs_state_registration: false, allows_single_workplace: true,
            legal_code: "Trade Union Act Art. 2 / Constitution Art. 28", union_density_pct: 17, protection_rating: 7,
            recognition_process: "Enterprise union predominant; LRC qualification; employer must bargain in good faith",
        },
        CountryCode::CL => CountryTemplate {
            country: CountryCode::CL, name: "Chile", min_workers: 8,
            needs_state_registration: true, allows_single_workplace: true,
            legal_code: "Labor Code Art. 227 / Ley 20.940", union_density_pct: 15, protection_rating: 7,
            recognition_process: "Register with Dirección del Trabajo; majority union in workplace negotiates collective agreement",
        },
        CountryCode::MX => CountryTemplate {
            country: CountryCode::MX, name: "Mexico", min_workers: 20,
            needs_state_registration: true, allows_single_workplace: true,
            legal_code: "LFT Art. 364 / 2019 Reform", union_density_pct: 12, protection_rating: 6,
            recognition_process: "Register with CFCRL; secret-ballot legitimacy consultation required for collective agreements",
        },
        CountryCode::ZA => CountryTemplate {
            country: CountryCode::ZA, name: "South Africa", min_workers: 50,
            needs_state_registration: true, allows_single_workplace: true,
            legal_code: "LRA 66/1995 §4-16", union_density_pct: 25, protection_rating: 8,
            recognition_process: "Sufficiently representative union (30-50%) requests recognition; CCMA/Labour Court if employer refuses",
        },
        CountryCode::AU => CountryTemplate {
            country: CountryCode::AU, name: "Australia", min_workers: 50,
            needs_state_registration: true, allows_single_workplace: true,
            legal_code: "Fair Work Act 2009", union_density_pct: 14, protection_rating: 7,
            recognition_process: "FWC registration (50+ members); majority support determination if employer refuses bargaining",
        },
        CountryCode::AR => CountryTemplate {
            country: CountryCode::AR, name: "Argentina", min_workers: 20,
            needs_state_registration: true, allows_single_workplace: false,
            legal_code: "Ley 23.551 / Constitución Art. 14 bis", union_density_pct: 25, protection_rating: 7,
            recognition_process: "Personería gremial from Ministry of Labor; industry-level monopoly; internal commissions under existing unions",
        },
        CountryCode::BR => CountryTemplate {
            country: CountryCode::BR, name: "Brazil", min_workers: 7,
            needs_state_registration: true, allows_single_workplace: false,
            legal_code: "CLT / Constituição Art. 8", union_density_pct: 11, protection_rating: 6,
            recognition_process: "Unicidade sindical (one union per category/territory); register with Ministry of Labor",
        },
        CountryCode::UY => CountryTemplate {
            country: CountryCode::UY, name: "Uruguay", min_workers: 2,
            needs_state_registration: true, allows_single_workplace: true,
            legal_code: "Constitución Art. 57 / Ley 18.566", union_density_pct: 40, protection_rating: 8,
            recognition_process: "Register statutes with Ministry of Labor; Wage Councils (tripartite sector-level bargaining)",
        },
    }
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct Election<AccountId, BlockNumber>
where
    AccountId: MaxEncodedLen,
{
    pub id: u64,
    pub asset_id: u32,
    pub name: NameVec,
    pub vote_type: VoteType,
    pub options: ElectionOptions,
    pub start_block: BlockNumber,
    pub end_block: BlockNumber,
    pub creator: AccountId,
    pub status: ElectionStatus,
    pub total_votes: u64,
    pub token_price: u128,
    pub group_asset_id: Option<u32>,
    pub union_id: Option<u64>,
    pub quorum_pct: Option<u8>,
    pub approval_pct: Option<u8>,
    pub auto_populated: bool,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct UnionInfo<AccountId, Balance, BlockNumber>
where
    AccountId: MaxEncodedLen,
{
    pub id: u64,
    pub name: NameVec,
    pub sector: SectorVec,
    pub jurisdiction: JurisdictionVec,
    pub dues_percentage: u8,
    pub dues_fixed: Balance,
    pub dues_period: DuesPeriod,
    pub treasury_balance: Balance,
    pub president: AccountId,
    pub secretary_general: AccountId,
    pub treasurer: AccountId,
    pub member_count: u64,
    pub created_at: BlockNumber,
    pub status: UnionStatus,
    pub deposit_refunded: bool,
    pub workplace_name: Option<NameVec>,
    pub workplace_address: Option<AddressVec>,
    pub employer_name: Option<NameVec>,
    pub country: Option<CountryCode>,
    pub asset_id: Option<u32>,
    pub charter_hash: [u8; 32],
    pub charter_uri: Option<UriVec>,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct AttestationInfo<AccountId, BlockNumber>
where
    AccountId: MaxEncodedLen,
{
    pub oracle: AccountId,
    pub attested_at: BlockNumber,
    pub expires_at: Option<BlockNumber>,
    pub ssn_hash: [u8; 32],
    pub name_hash: [u8; 32],
    pub dob_hash: [u8; 32],
    pub identity_wallet: AccountId,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct MemberInfo<BlockNumber, Balance> {
    pub joined_at: BlockNumber,
    pub is_active: bool,
    pub last_dues_paid: BlockNumber,
    pub total_dues_paid: Balance,
    pub has_uvt: bool,
    pub role: MemberRole,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum WeightMode {
    OnePersonOneVote,
    TokenWeighted,
    SnapshotWeighted,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum ApprovalBase {
    Voted,
    Outstanding,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum DelegationMode {
    None,
    Proxy,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub enum ResultMode {
    Plurality,
    Majority,
    Supermajority,
    Threshold,
    Unanimous,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct ElectionRules<BlockNumber>
where
    BlockNumber: MaxEncodedLen,
{
    pub weight_mode: WeightMode,
    pub approval_base: ApprovalBase,
    pub delegation_mode: DelegationMode,
    pub result_mode: ResultMode,
    pub snapshot_root: [u8; 32],
    pub snapshot_manifest_hash: [u8; 32],
    pub snapshot_block: BlockNumber,
    pub total_eligible_weight: u128,
    pub voted_weight: u128,
    pub ballot_count: u64,
    pub quorum_bps: u16,
    pub approval_bps: u16,
    pub allow_abstain: bool,
    pub abstain_index: u32,
    pub require_kyc: bool,
    pub rules_locked: bool,
    pub result_hash: [u8; 32],
    pub passed: bool,
    pub quorum_met: bool,
    pub approval_met: bool,
}

#[derive(Encode, Decode, DecodeWithMemTracking, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
pub struct DelegationInfo<AccountId>
where
    AccountId: MaxEncodedLen,
{
    pub proxy: AccountId,
    pub weight: u128,
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;

    #[pallet::config]
    pub trait Config: frame_system::Config<RuntimeEvent: From<Event<Self>>> {
        type WeightInfo: WeightInfo;
        type AssetManager: AssetManager<Self::AccountId, Balance = u128>;
        type NativeCurrency: FungibleMutate<Self::AccountId, Balance = u128>;
        type TreasuryAccount: Get<Self::AccountId>;
        type AdminOrigin: EnsureOrigin<Self::RuntimeOrigin>;
        type VoteSessionPrice: Get<u128>;
        type MaxOptions: Get<u32>;
        type MaxNameLen: Get<u32>;
        type MaxOptionLen: Get<u32>;
        #[pallet::constant]
        type UnionDeposit: Get<u128>;
        #[pallet::constant]
        type MinUnionMembers: Get<u32>;
        #[pallet::constant]
        type PalletId: Get<PalletId>;
        type KycChecker: KycCheck<Self::AccountId>;
    }

    #[pallet::pallet]
    pub struct Pallet<T>(_);

    // ── Storage: Elections ─────────────────────────────────────────

    #[pallet::storage]
    #[pallet::getter(fn election_count)]
    pub type ElectionCount<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn elections)]
    pub type Elections<T: Config> = StorageMap<
        _, Blake2_128Concat,
        u64, Election<T::AccountId, BlockNumberFor<T>>, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn ballots)]
    pub type Ballots<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, T::AccountId, u32, OptionQuery,
    >;

    // ── Storage: Per-option vote tally (on-chain results) ──

    #[pallet::storage]
    #[pallet::getter(fn vote_tally)]
    pub type VoteTally<T: Config> = StorageMap<
        _, Blake2_128Concat, u64, BoundedVec<u64, ConstU32<20>>, ValueQuery,
    >;

    // ── Storage: Weighted voting overlay ──────────────────────────

    #[pallet::storage]
    #[pallet::getter(fn election_rules)]
    pub type ElectionRulesStore<T: Config> = StorageMap<
        _, Blake2_128Concat, u64, ElectionRules<BlockNumberFor<T>>, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn weight_tally)]
    pub type WeightTally<T: Config> = StorageMap<
        _, Blake2_128Concat, u64, WeightTallyVec, ValueQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn ballot_weights)]
    pub type BallotWeights<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, T::AccountId, u128, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn delegations)]
    pub type Delegations<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, T::AccountId,
        DelegationInfo<T::AccountId>, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn delegated_weight)]
    pub type DelegatedWeight<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, T::AccountId, u128, ValueQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn delegation_cast)]
    pub type DelegationCast<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, T::AccountId, bool, ValueQuery,
    >;

    // ── Storage: Group Candidates (for auto-populate elections) ──

    #[pallet::storage]
    #[pallet::getter(fn group_candidates)]
    pub type GroupCandidates<T: Config> = StorageMap<
        _, Blake2_128Concat,
        u32, BoundedVec<(T::AccountId, NameVec), ConstU32<20>>, ValueQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn candidacy_by_account)]
    pub type CandidacyByAccount<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u32, Blake2_128Concat, T::AccountId, (), OptionQuery,
    >;

    // ── Storage: Unions ────────────────────────────────────────────

    #[pallet::storage]
    #[pallet::getter(fn union_count)]
    pub type UnionCount<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn unions)]
    pub type Unions<T: Config> = StorageMap<
        _, Blake2_128Concat,
        u64, UnionInfo<T::AccountId, u128, BlockNumberFor<T>>, OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn union_by_asset)]
    pub type UnionByAsset<T: Config> = StorageMap<_, Blake2_128Concat, u32, u64, OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn union_members)]
    pub type UnionMembers<T: Config> = StorageDoubleMap<
        _, Blake2_128Concat, u64, Blake2_128Concat, T::AccountId,
        MemberInfo<BlockNumberFor<T>, u128>, OptionQuery,
    >;

    // ── Storage: Identity Merkle System ──────────────────────────

    #[pallet::storage]
    #[pallet::getter(fn identity_merkle_root)]
    pub type IdentityMerkleRoot<T: Config> = StorageValue<_, [u8; 32], OptionQuery>;

    #[pallet::storage]
    #[pallet::getter(fn claimed_identity)]
    pub type ClaimedIdentity<T: Config> = StorageMap<
        _, Blake2_128Concat,
        T::AccountId, (T::AccountId, BlockNumberFor<T>), OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn claimed_by_account)]
    pub type ClaimedByAccount<T: Config> = StorageMap<
        _, Blake2_128Concat,
        T::AccountId, T::AccountId, OptionQuery,
    >;

    // ── Storage: Identity Oracle System ─────────────────────────

    #[pallet::storage]
    #[pallet::getter(fn identity_oracles)]
    pub type IdentityOracles<T: Config> = StorageMap<
        _, Blake2_128Concat,
        T::AccountId, (), OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn identity_attestations)]
    pub type IdentityAttestations<T: Config> = StorageMap<
        _, Blake2_128Concat,
        [u8; 32], AttestationInfo<T::AccountId, BlockNumberFor<T>>, OptionQuery,
    >;

    // ── Events ─────────────────────────────────────────────────────

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        ElectionCreated { election_id: u64, creator: T::AccountId, asset_id: u32, vote_type: VoteType },
        VoteTokensMinted { election_id: u64, recipient_count: u64 },
        VoteTokensPurchased { election_id: u64, buyer: T::AccountId, amount: u128, total_cost: u128 },
        VoteCast { election_id: u64, voter: T::AccountId, option_index: u32 },
        ElectionClosed { election_id: u64 },
        ElectionFinalized { election_id: u64, total_votes: u64 },
        ElectionCancelled { election_id: u64 },
        ElectionRulesSet { election_id: u64, weight_mode: WeightMode, quorum_bps: u16, approval_bps: u16 },
        EligibleWeightSet { election_id: u64, total_weight: u128 },
        SnapshotSet { election_id: u64, root: [u8; 32], total_weight: u128, block: BlockNumberFor<T> },
        VoteCastWeighted { election_id: u64, voter: T::AccountId, option_index: u32, weight: u128 },
        VoteDelegated { election_id: u64, delegator: T::AccountId, proxy: T::AccountId, weight: u128 },
        DelegationRevoked { election_id: u64, delegator: T::AccountId },
        ElectionFinalizedWeighted {
            election_id: u64,
            passed: bool,
            quorum_met: bool,
            approval_met: bool,
            voted_weight: u128,
            result_hash: [u8; 32],
        },
        UnionRegistered { union_id: u64, creator: T::AccountId, name: NameVec },
        UnionMemberJoined { union_id: u64, member: T::AccountId },
        UnionMemberLeft { union_id: u64, member: T::AccountId },
        DuesPaid { union_id: u64, member: T::AccountId, amount: u128 },
        DelegateAppointed { union_id: u64, delegate: T::AccountId },
        UnionLeadershipSet { union_id: u64, president: T::AccountId, secretary: T::AccountId, treasurer: T::AccountId },
        UnionDissolved { union_id: u64 },
        UnionDepositRefunded { union_id: u64, recipient: T::AccountId, amount: u128 },
        FastUnionCreated { union_id: u64, creator: T::AccountId, workplace_name: NameVec, employer_name: NameVec, country: CountryCode },
        RecognitionThresholdMet { union_id: u64, member_count: u64, threshold_pct: u8 },
        CandidateRegistered { asset_id: u32, who: T::AccountId },
        CandidateWithdrawn { asset_id: u32, who: T::AccountId },
        IdentityRootSet { root: [u8; 32], count: u64 },
        IdentityClaimed { identity: T::AccountId, claimed_by: T::AccountId },
        IdentityReleased { identity: T::AccountId, released_by: T::AccountId },
        IdentityOracleAdded { oracle: T::AccountId },
        IdentityOracleRemoved { oracle: T::AccountId },
        IdentityAttested { hash: [u8; 32], oracle: T::AccountId, identity_wallet: T::AccountId },
        AttestationRevoked { hash: [u8; 32] },
    }

    // ── Errors ─────────────────────────────────────────────────────

    #[pallet::error]
    pub enum Error<T> {
        ElectionNotFound, ElectionNotActive, ElectionAlreadyClosed, ElectionNotClosed,
        NotElectionCreator, InvalidOptionIndex, InsufficientVoteTokens, AlreadyVoted,
        ZeroPrice, PriceNotSet, NoVoteTokens, InsufficientBalance, ArithmeticOverflow,
        UnionNotFound, UnionAlreadyExists, UnionNotActive, UnionSuspended, UnionDissolved,
        AlreadyUnionMember, NotUnionMember, UnionMemberLimitReached, TooFewOptions,
        QuorumNotMet, ApprovalThresholdNotMet, NotUnionLeader, NotUnionPresident,
        LeadershipNotSet, DuesPeriodNotElapsed, InvalidPercentage, DepositNotRefundable,
        KycRequired, KycNotApproved, CountryNotSupported,
        EmployerNameTooLong, WorkplaceAddressTooLong,
        CandidateAlreadyRegistered, NotGroupMember, NoCandidatesForGroup, TooFewCandidates,
        IdentityRootNotSet, InvalidMerkleProof, IdentityAlreadyClaimed, NoClaimedIdentity, IdentityNotClaimed,
        NotIdentityOracle, AlreadyAttested, AttestationNotFound, AttestationExpired,
        RulesNotSet, RulesLocked, SnapshotNotSet, InvalidProof, InvalidWeight,
        InvalidQuorum, InvalidApproval, DelegationNotAllowed, AlreadyDelegated,
        DelegationAlreadyCast, CannotDelegateToSelf, UnsupportedWeightMode,
        NoVotingWeight, InvalidSnapshotBlock, InvalidManifest, DelegationNotFound,
    }

    // ── Extrinsics: Elections ──────────────────────────────────────

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        #[pallet::call_index(0)]
        #[pallet::weight(T::WeightInfo::create_election())]
        pub fn create_election(
            origin: OriginFor<T>,
            asset_id: u32, name: NameVec,
            vote_type: VoteType, options: ElectionOptions,
            start_block: BlockNumberFor<T>, end_block: BlockNumberFor<T>,
            token_price: u128,
            group_asset_id: Option<u32>, quorum_pct: Option<u8>, approval_pct: Option<u8>,
            auto_populate: bool,
        ) -> DispatchResult {
            let creator = ensure_signed(origin)?;
            ensure!(end_block > start_block, Error::<T>::ElectionNotActive);

            // Determine actual options + populate union_id for backward compat
            let (actual_options, actual_union_id, did_auto_populate) = if auto_populate {
                let gid = group_asset_id.ok_or(Error::<T>::TooFewCandidates)?;
                let candidates = GroupCandidates::<T>::get(gid);
                ensure!(candidates.len() >= 2, Error::<T>::TooFewCandidates);
                let mut popts = ElectionOptions::default();
                for (_, cname) in candidates.iter() {
                    let opt = OptionVec::try_from(cname.to_vec()).unwrap_or_default();
                    if popts.try_push(opt).is_err() { break; }
                }
                ensure!(popts.len() >= 2, Error::<T>::TooFewCandidates);
                let uid = UnionByAsset::<T>::get(gid)
                    .or_else(|| if gid >= 2000 { Some((gid - 2000) as u64) } else { None });
                (popts, uid, true)
            } else {
                ensure!(options.len() >= 2, Error::<T>::TooFewOptions);
                // Backward compat: if union_id was passed via options[0] encoding, detect
                // Otherwise derive from group_asset_id
                let uid = group_asset_id.and_then(|gid| UnionByAsset::<T>::get(gid)
                    .or_else(|| if gid >= 2000 { Some((gid - 2000) as u64) } else { None }));
                (options, uid, false)
            };

            if let Some(uid) = actual_union_id {
                let union = Unions::<T>::get(uid).ok_or(Error::<T>::UnionNotFound)?;
                ensure!(union.status == UnionStatus::Active, Error::<T>::UnionNotActive);
            }

            let session_price = T::VoteSessionPrice::get();
            T::NativeCurrency::burn_from(&creator, session_price, Preservation::Expendable, Precision::Exact, Fortitude::Polite)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            T::NativeCurrency::mint_into(&T::TreasuryAccount::get(), session_price)
                .map_err(|_| Error::<T>::ArithmeticOverflow)?;

            T::AssetManager::create(asset_id, &creator, 1u128)?;

            let election_id = ElectionCount::<T>::get();
            let election = Election {
                id: election_id, asset_id, name: name.clone(),
                vote_type: vote_type.clone(), options: actual_options,
                start_block, end_block, creator: creator.clone(),
                status: ElectionStatus::Active, total_votes: 0, token_price,
                group_asset_id, union_id: actual_union_id, quorum_pct, approval_pct,
                auto_populated: did_auto_populate,
            };
            Elections::<T>::insert(election_id, election);
            ElectionCount::<T>::put(election_id.checked_add(1).unwrap_or(election_id));
            Self::deposit_event(Event::ElectionCreated { election_id, creator, asset_id, vote_type });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(T::WeightInfo::mint_vote_tokens())]
        pub fn mint_vote_tokens(
            origin: OriginFor<T>, election_id: u64,
            recipients: BoundedVec<(T::AccountId, u128), ConstU32<100>>,
        ) -> DispatchResult {
            T::AdminOrigin::ensure_origin(origin)?;
            let election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionNotActive);
            let count = recipients.len() as u64;
            for (recipient, amount) in &recipients {
                T::AssetManager::mint_into(election.asset_id, recipient, *amount)?;
            }
            Self::deposit_event(Event::VoteTokensMinted { election_id, recipient_count: count });
            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(T::WeightInfo::buy_vote_tokens())]
        pub fn buy_vote_tokens(
            origin: OriginFor<T>, election_id: u64, amount: u128,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionNotActive);
            ensure!(election.token_price > 0, Error::<T>::ZeroPrice);
            let total_cost = amount.checked_mul(election.token_price).ok_or(Error::<T>::ArithmeticOverflow)?;
            T::NativeCurrency::burn_from(&who, total_cost, Preservation::Expendable, Precision::Exact, Fortitude::Polite)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            T::NativeCurrency::mint_into(&T::TreasuryAccount::get(), total_cost)
                .map_err(|_| Error::<T>::ArithmeticOverflow)?;
            T::AssetManager::mint_into(election.asset_id, &who, amount)?;
            Self::deposit_event(Event::VoteTokensPurchased { election_id, buyer: who, amount, total_cost });
            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(T::WeightInfo::cast_vote())]
        pub fn cast_vote(
            origin: OriginFor<T>, election_id: u64, option_index: u32,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionNotActive);
            let current_block = frame_system::Pallet::<T>::block_number();
            ensure!(current_block >= election.start_block && current_block <= election.end_block, Error::<T>::ElectionNotActive);
            ensure!(option_index < election.options.len() as u32, Error::<T>::InvalidOptionIndex);
            ensure!(!Ballots::<T>::contains_key(election_id, &who), Error::<T>::AlreadyVoted);
            if let Some(gid) = election.group_asset_id {
                let group_balance = T::AssetManager::balance(gid, &who);
                ensure!(group_balance >= 1u128, Error::<T>::NotGroupMember);
            }
            let balance = T::AssetManager::balance(election.asset_id, &who);
            ensure!(balance >= 1u128, Error::<T>::InsufficientVoteTokens);
            T::AssetManager::burn_from(election.asset_id, &who, 1u128)?;
            Ballots::<T>::insert(election_id, &who, option_index);
            // Increment per-option tally
            let mut tally = VoteTally::<T>::get(election_id);
            while tally.len() <= option_index as usize {
                if tally.try_push(0u64).is_err() { break; }
            }
            if (option_index as usize) < tally.len() {
                tally[option_index as usize] = tally[option_index as usize].saturating_add(1);
            }
            VoteTally::<T>::insert(election_id, tally);
            let mut updated = election.clone();
            updated.total_votes = updated.total_votes.checked_add(1).unwrap_or(updated.total_votes);
            Elections::<T>::insert(election_id, updated);
            Self::deposit_event(Event::VoteCast { election_id, voter: who, option_index });
            Ok(())
        }

        #[pallet::call_index(4)]
        #[pallet::weight(T::WeightInfo::close_election())]
        pub fn close_election(origin: OriginFor<T>, election_id: u64) -> DispatchResult {
            let _who = ensure_signed(origin)?;
            let mut election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionAlreadyClosed);
            let current_block = frame_system::Pallet::<T>::block_number();
            ensure!(current_block >= election.end_block, Error::<T>::ElectionNotActive);
            // Legacy quorum checks only apply when no weighted rules are set.
            // Weighted rules defer quorum/approval to finalize so a failed
            // quorum is recorded as a result instead of trapping the election.
            if ElectionRulesStore::<T>::get(election_id).is_none() {
                if let Some(gid) = election.group_asset_id {
                    if let Some(qpct) = election.quorum_pct {
                        let total_group = if let Some(uid) = UnionByAsset::<T>::get(gid) {
                            Unions::<T>::get(uid).map(|u| u.member_count as u64).unwrap_or(0)
                        } else if gid >= 2000 {
                            let uid = (gid - 2000) as u64;
                            Unions::<T>::get(uid).map(|u| u.member_count as u64).unwrap_or(0)
                        } else {
                            T::AssetManager::total_supply(gid).min(u128::MAX as u128) as u64
                        };
                        let required = total_group
                            .checked_mul(qpct as u64).unwrap_or(0)
                            .checked_div(100).unwrap_or(0);
                        ensure!(election.total_votes >= required, Error::<T>::QuorumNotMet);
                    }
                }
                // Also check union-specific quorum for backward compat
                if election.union_id.is_some() && election.group_asset_id.is_none() {
                    if let Some(qpct) = election.quorum_pct {
                        let uid = election.union_id.unwrap();
                        let union = Unions::<T>::get(uid).ok_or(Error::<T>::UnionNotFound)?;
                        let required = (union.member_count as u64)
                            .checked_mul(qpct as u64).unwrap_or(0)
                            .checked_div(100).unwrap_or(0);
                        ensure!(election.total_votes >= required, Error::<T>::QuorumNotMet);
                    }
                }
            }
            election.status = ElectionStatus::Closed;
            Elections::<T>::insert(election_id, election);
            Self::deposit_event(Event::ElectionClosed { election_id });
            Ok(())
        }

        #[pallet::call_index(5)]
        #[pallet::weight(T::WeightInfo::finalize_election())]
        pub fn finalize_election(origin: OriginFor<T>, election_id: u64) -> DispatchResult {
            T::AdminOrigin::ensure_origin(origin)?;
            let mut election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.status == ElectionStatus::Closed, Error::<T>::ElectionNotClosed);

            if let Some(mut rules) = ElectionRulesStore::<T>::get(election_id) {
                let tally = WeightTally::<T>::get(election_id);
                let abstain_weight = if rules.allow_abstain && (rules.abstain_index as usize) < tally.len() {
                    tally[rules.abstain_index as usize]
                } else {
                    0
                };
                let winning_weight = tally.iter().enumerate()
                    .filter(|(i, _)| !(rules.allow_abstain && *i == rules.abstain_index as usize))
                    .map(|(_, w)| *w)
                    .max()
                    .unwrap_or(0);
                let approval_voted = rules.voted_weight.saturating_sub(abstain_weight);
                let approval_base = match rules.approval_base {
                    ApprovalBase::Voted => approval_voted,
                    ApprovalBase::Outstanding => rules.total_eligible_weight,
                };
                rules.quorum_met = rules.total_eligible_weight > 0
                    && (rules.voted_weight as u128).saturating_mul(10_000)
                        >= rules.total_eligible_weight.saturating_mul(rules.quorum_bps as u128);
                rules.approval_met = match rules.result_mode {
                    ResultMode::Unanimous => {
                        winning_weight > 0
                            && winning_weight == rules.total_eligible_weight
                            && rules.voted_weight == rules.total_eligible_weight
                            && abstain_weight == 0
                    }
                    ResultMode::Plurality => {
                        winning_weight > 0 && (rules.approval_bps == 0
                            || winning_weight.saturating_mul(10_000)
                                >= approval_base.saturating_mul(rules.approval_bps as u128))
                    }
                    ResultMode::Majority | ResultMode::Supermajority | ResultMode::Threshold => {
                        approval_base > 0
                            && winning_weight.saturating_mul(10_000)
                                >= approval_base.saturating_mul(rules.approval_bps as u128)
                    }
                };
                rules.passed = rules.quorum_met && rules.approval_met;
                rules.result_hash = Self::weighted_result_hash(election_id, &tally, &rules);
                ElectionRulesStore::<T>::insert(election_id, rules.clone());
                election.status = ElectionStatus::Finalized;
                let total_votes = election.total_votes;
                Elections::<T>::insert(election_id, election);
                Self::deposit_event(Event::ElectionFinalized { election_id, total_votes });
                Self::deposit_event(Event::ElectionFinalizedWeighted {
                    election_id,
                    passed: rules.passed,
                    quorum_met: rules.quorum_met,
                    approval_met: rules.approval_met,
                    voted_weight: rules.voted_weight,
                    result_hash: rules.result_hash,
                });
                return Ok(());
            }

            // Legacy path: approval threshold and vote-token cleanup.
            // Approval threshold: winning option must have >= approval_pct of total votes
            if let Some(apct) = election.approval_pct {
                if election.vote_type == VoteType::StrikeAuthorization || election.vote_type == VoteType::CollectiveAgreement {
                    let tally = VoteTally::<T>::get(election_id);
                    let max_votes = tally.iter().copied().max().unwrap_or(0);
                    let threshold = election.total_votes.checked_mul(apct as u64).unwrap_or(0).checked_div(100).unwrap_or(0);
                    ensure!(max_votes >= threshold, Error::<T>::ApprovalThresholdNotMet);
                }
            }
            let total_supply = T::AssetManager::total_supply(election.asset_id);
            if total_supply > 0u128 {
                T::AssetManager::burn_from(election.asset_id, &election.creator, total_supply)?;
            }
            election.status = ElectionStatus::Finalized;
            let total_votes = election.total_votes;
            Elections::<T>::insert(election_id, election);
            Self::deposit_event(Event::ElectionFinalized { election_id, total_votes });
            Ok(())
        }

        #[pallet::call_index(6)]
        #[pallet::weight(T::WeightInfo::cancel_election())]
        pub fn cancel_election(origin: OriginFor<T>, election_id: u64) -> DispatchResult {
            T::AdminOrigin::ensure_origin(origin)?;
            let mut election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionAlreadyClosed);
            let total_supply = T::AssetManager::total_supply(election.asset_id);
            if total_supply > 0u128 {
                T::AssetManager::burn_from(election.asset_id, &election.creator, total_supply)?;
            }
            election.status = ElectionStatus::Cancelled;
            Elections::<T>::insert(election_id, election);
            Self::deposit_event(Event::ElectionCancelled { election_id });
            Ok(())
        }

        // ── Extrinsics: Unions ─────────────────────────────────────

        #[pallet::call_index(7)]
        #[pallet::weight(T::WeightInfo::create_election())]
        pub fn register_union(
            origin: OriginFor<T>,
            name: NameVec, sector: SectorVec, jurisdiction: JurisdictionVec,
            dues_percentage: u8, dues_fixed: u128, dues_period: DuesPeriod,
        ) -> DispatchResult {
            let creator = ensure_signed(origin)?;
            ensure!(dues_percentage <= 100, Error::<T>::InvalidPercentage);
            let deposit = T::UnionDeposit::get();
            T::NativeCurrency::burn_from(&creator, deposit, Preservation::Expendable, Precision::Exact, Fortitude::Polite)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            let union_id = UnionCount::<T>::get();
            let current_block = frame_system::Pallet::<T>::block_number();

            let asset_id = Self::next_free_asset(2000);
            T::AssetManager::create(asset_id, &creator, 1u128)?;
            UnionByAsset::<T>::insert(asset_id, union_id);

            let union = UnionInfo {
                id: union_id, name: name.clone(), sector, jurisdiction,
                dues_percentage, dues_fixed, dues_period,
                treasury_balance: 0, president: creator.clone(),
                secretary_general: creator.clone(), treasurer: creator.clone(),
                member_count: 0, created_at: current_block,
                status: UnionStatus::Active, deposit_refunded: false,
                workplace_name: None, workplace_address: None, employer_name: None, country: None,
                asset_id: Some(asset_id),
                charter_hash: [0u8; 32],
                charter_uri: None,
            };
            Unions::<T>::insert(union_id, union);
            UnionCount::<T>::put(union_id.checked_add(1).unwrap_or(union_id));
            Self::deposit_event(Event::UnionRegistered { union_id, creator, name });
            Ok(())
        }

        #[pallet::call_index(8)]
        #[pallet::weight(T::WeightInfo::create_election())]
        pub fn join_union(origin: OriginFor<T>, union_id: u64) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut union = Unions::<T>::get(union_id).ok_or(Error::<T>::UnionNotFound)?;
            ensure!(union.status == UnionStatus::Active, Error::<T>::UnionNotActive);
            ensure!(!UnionMembers::<T>::contains_key(union_id, &who), Error::<T>::AlreadyUnionMember);
            let current_block = frame_system::Pallet::<T>::block_number();
            let member = MemberInfo {
                joined_at: current_block, is_active: true,
                last_dues_paid: current_block, total_dues_paid: 0,
                has_uvt: false, role: MemberRole::Member,
            };
            UnionMembers::<T>::insert(union_id, &who, member);
            union.member_count = union.member_count.checked_add(1).unwrap_or(union.member_count);

            // Mint 1 union coin
            if let Some(aid) = union.asset_id {
                T::AssetManager::mint_into(aid, &who, 1)?;
            }

            if !union.deposit_refunded && union.member_count >= T::MinUnionMembers::get() as u64 {
                let deposit = T::UnionDeposit::get();
                T::NativeCurrency::mint_into(&union.president, deposit)
                    .map_err(|_| Error::<T>::ArithmeticOverflow)?;
                union.deposit_refunded = true;
                Self::deposit_event(Event::UnionDepositRefunded { union_id, recipient: union.president.clone(), amount: deposit });
            }
            Unions::<T>::insert(union_id, union);
            Self::deposit_event(Event::UnionMemberJoined { union_id, member: who });
            Ok(())
        }

        #[pallet::call_index(9)]
        #[pallet::weight(T::WeightInfo::cancel_election())]
        pub fn leave_union(origin: OriginFor<T>, union_id: u64) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut union = Unions::<T>::get(union_id).ok_or(Error::<T>::UnionNotFound)?;
            let _member = UnionMembers::<T>::get(union_id, &who).ok_or(Error::<T>::NotUnionMember)?;
            UnionMembers::<T>::remove(union_id, &who);
            union.member_count = union.member_count.saturating_sub(1);

            // Burn 1 union coin
            if let Some(aid) = union.asset_id {
                T::AssetManager::burn_from(aid, &who, 1)?;
            }

            Unions::<T>::insert(union_id, union);
            Self::deposit_event(Event::UnionMemberLeft { union_id, member: who });
            Ok(())
        }

        #[pallet::call_index(10)]
        #[pallet::weight(T::WeightInfo::buy_vote_tokens())]
        pub fn pay_dues(origin: OriginFor<T>, union_id: u64) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut union = Unions::<T>::get(union_id).ok_or(Error::<T>::UnionNotFound)?;
            ensure!(union.status == UnionStatus::Active, Error::<T>::UnionNotActive);
            let mut member = UnionMembers::<T>::get(union_id, &who).ok_or(Error::<T>::NotUnionMember)?;
            ensure!(member.is_active, Error::<T>::NotUnionMember);
            let amount = if union.dues_fixed > 0 {
                union.dues_fixed
            } else {
                let base_income: u128 = 1_000_000_000_000_000_000u128;
                base_income.checked_mul(union.dues_percentage as u128).unwrap_or(0).checked_div(100).unwrap_or(0)
            };
            T::NativeCurrency::transfer(&who, &Self::union_account_id(union_id), amount, Preservation::Expendable)
                .map_err(|_| Error::<T>::InsufficientBalance)?;
            let current_block = frame_system::Pallet::<T>::block_number();
            member.last_dues_paid = current_block;
            member.total_dues_paid = member.total_dues_paid.saturating_add(amount);
            UnionMembers::<T>::insert(union_id, &who, member);
            union.treasury_balance = union.treasury_balance.saturating_add(amount);
            Unions::<T>::insert(union_id, union);
            Self::deposit_event(Event::DuesPaid { union_id, member: who, amount });
            Ok(())
        }

        #[pallet::call_index(11)]
        #[pallet::weight(T::WeightInfo::cancel_election())]
        pub fn appoint_delegate(origin: OriginFor<T>, union_id: u64, delegate: T::AccountId) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let union = Unions::<T>::get(union_id).ok_or(Error::<T>::UnionNotFound)?;
            ensure!(who == union.president, Error::<T>::NotUnionPresident);
            let mut member = UnionMembers::<T>::get(union_id, &delegate).ok_or(Error::<T>::NotUnionMember)?;
            member.role = MemberRole::WorkplaceDelegate;
            UnionMembers::<T>::insert(union_id, &delegate, member);
            Self::deposit_event(Event::DelegateAppointed { union_id, delegate });
            Ok(())
        }

        #[pallet::call_index(12)]
        #[pallet::weight(T::WeightInfo::finalize_election())]
        pub fn set_union_leadership(
            origin: OriginFor<T>, union_id: u64,
            president: T::AccountId, secretary_general: T::AccountId, treasurer: T::AccountId,
        ) -> DispatchResult {
            T::AdminOrigin::ensure_origin(origin)?;
            let mut union = Unions::<T>::get(union_id).ok_or(Error::<T>::UnionNotFound)?;
            ensure!(UnionMembers::<T>::contains_key(union_id, &president), Error::<T>::NotUnionMember);
            ensure!(UnionMembers::<T>::contains_key(union_id, &secretary_general), Error::<T>::NotUnionMember);
            ensure!(UnionMembers::<T>::contains_key(union_id, &treasurer), Error::<T>::NotUnionMember);
            union.president = president.clone();
            union.secretary_general = secretary_general.clone();
            union.treasurer = treasurer.clone();
            for (addr, role) in [(&president, MemberRole::Leader), (&secretary_general, MemberRole::Leader), (&treasurer, MemberRole::Leader)] {
                if let Some(mut m) = UnionMembers::<T>::get(union_id, addr) { m.role = role; UnionMembers::<T>::insert(union_id, addr, m); }
            }
            Unions::<T>::insert(union_id, union);
            Self::deposit_event(Event::UnionLeadershipSet { union_id, president, secretary: secretary_general, treasurer });
            Ok(())
        }

        #[pallet::call_index(13)]
        #[pallet::weight(T::WeightInfo::cancel_election())]
        pub fn dissolve_union(origin: OriginFor<T>, union_id: u64) -> DispatchResult {
            T::AdminOrigin::ensure_origin(origin)?;
            let mut union = Unions::<T>::get(union_id).ok_or(Error::<T>::UnionNotFound)?;
            union.status = UnionStatus::Dissolved;
            Unions::<T>::insert(union_id, union);
            Self::deposit_event(Event::UnionDissolved { union_id });
            Ok(())
        }

        #[pallet::call_index(15)]
        #[pallet::weight(T::WeightInfo::cancel_election())]
        pub fn set_union_charter(
            origin: OriginFor<T>,
            union_id: u64,
            charter_hash: [u8; 32],
            charter_uri: UriVec,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let mut union = Unions::<T>::get(union_id).ok_or(Error::<T>::UnionNotFound)?;
            ensure!(who == union.president, Error::<T>::NotUnionPresident);
            union.charter_hash = charter_hash;
            union.charter_uri = Some(charter_uri);
            Unions::<T>::insert(union_id, union);
            Ok(())
        }

        // ── Candidate Self-Nomination (for auto-populate elections) ──

        #[pallet::call_index(16)]
        #[pallet::weight(T::WeightInfo::mint_vote_tokens())]
        pub fn register_candidate(
            origin: OriginFor<T>,
            group_asset_id: u32,
            name: NameVec,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let balance = T::AssetManager::balance(group_asset_id, &who);
            ensure!(balance >= 1u128, Error::<T>::NotGroupMember);
            ensure!(!CandidacyByAccount::<T>::contains_key(group_asset_id, &who), Error::<T>::CandidateAlreadyRegistered);
            ensure!(!name.is_empty(), Error::<T>::TooFewOptions);
            CandidacyByAccount::<T>::insert(group_asset_id, &who, ());
            GroupCandidates::<T>::try_mutate(group_asset_id, |list| {
                list.try_push((who.clone(), name.clone()))
                    .map_err(|_| Error::<T>::UnionMemberLimitReached)
            })?;
            Self::deposit_event(Event::CandidateRegistered { asset_id: group_asset_id, who });
            Ok(())
        }

        #[pallet::call_index(17)]
        #[pallet::weight(T::WeightInfo::cancel_election())]
        pub fn withdraw_candidacy(
            origin: OriginFor<T>,
            group_asset_id: u32,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(CandidacyByAccount::<T>::contains_key(group_asset_id, &who), Error::<T>::NotUnionMember);
            CandidacyByAccount::<T>::remove(group_asset_id, &who);
            GroupCandidates::<T>::mutate(group_asset_id, |list| {
                list.retain(|(addr, _)| addr != &who);
            });
            Self::deposit_event(Event::CandidateWithdrawn { asset_id: group_asset_id, who });
            Ok(())
        }

        // ── Fast Union ────────────────────────────────────────────

        #[pallet::call_index(14)]
        #[pallet::weight(T::WeightInfo::create_election())]
        pub fn create_fast_union_usa(
            origin: OriginFor<T>,
            workplace_name: NameVec,
            employer_name: NameVec,
            workplace_address: AddressVec,
            industry: SectorVec,
            dues_percentage: u8,
        ) -> DispatchResult {
            let creator = ensure_signed(origin)?;
            ensure!(T::KycChecker::is_kyc_approved(&creator), Error::<T>::KycRequired);
            ensure!(dues_percentage <= 100, Error::<T>::InvalidPercentage);

            let deposit = T::UnionDeposit::get();
            T::NativeCurrency::burn_from(&creator, deposit, Preservation::Expendable, Precision::Exact, Fortitude::Polite)
                .map_err(|_| Error::<T>::InsufficientBalance)?;

            let union_id = UnionCount::<T>::get();
            let current_block = frame_system::Pallet::<T>::block_number();
            let _tmpl = country_template(CountryCode::US);

            let union_asset = Self::next_free_asset(2000);
            T::AssetManager::create(union_asset, &creator, 1u128)?;
            UnionByAsset::<T>::insert(union_asset, union_id);

            let union_name = {
                let mut n = workplace_name.to_vec();
                n.extend_from_slice(b" Workers United");
                NameVec::try_from(n).unwrap_or_else(|_| NameVec::try_from(Vec::from(&b"Workers United"[..])).unwrap())
            };

            let union = UnionInfo {
                id: union_id, name: union_name.clone(),
                sector: industry, jurisdiction: SectorVec::try_from(b"United States (Federal)".to_vec()).unwrap(),
                dues_percentage, dues_fixed: 0, dues_period: DuesPeriod::Monthly,
                treasury_balance: 0,
                president: creator.clone(), secretary_general: creator.clone(), treasurer: creator.clone(),
                member_count: 0, created_at: current_block,
                status: UnionStatus::Active, deposit_refunded: false,
                workplace_name: Some(workplace_name.clone()),
                workplace_address: Some(workplace_address.clone()),
                employer_name: Some(employer_name.clone()),
                country: Some(CountryCode::US),
                asset_id: Some(union_asset),
                charter_hash: [0u8; 32],
                charter_uri: None,
            };

            Unions::<T>::insert(union_id, union);
            UnionCount::<T>::put(union_id.checked_add(1).unwrap_or(union_id));

            // Create charter approval election with a distinct vote asset.
            let asset_id = Self::next_free_asset(1000);
            T::AssetManager::create(asset_id, &creator, 1u128)?;

            let mut options = ElectionOptions::default();
            options.try_push(OptionVec::try_from(b"Approve Union Charter".to_vec()).unwrap()).unwrap();
            options.try_push(OptionVec::try_from(b"Reject Charter".to_vec()).unwrap()).unwrap();

            let election_id = ElectionCount::<T>::get();
            let election = Election {
                id: election_id, asset_id, name: NameVec::try_from(b"Union Charter Approval".to_vec()).unwrap(),
                vote_type: VoteType::CollectiveAgreement, options,
                start_block: current_block, end_block: BlockNumberFor::<T>::from(100_000u32),
                creator: creator.clone(), status: ElectionStatus::Active,
                total_votes: 0, token_price: 0,
                group_asset_id: Some(union_asset), union_id: Some(union_id), quorum_pct: Some(50), approval_pct: Some(50),
                auto_populated: false,
            };
            Elections::<T>::insert(election_id, election);
            ElectionCount::<T>::put(election_id.checked_add(1).unwrap_or(election_id));

            // Mint 1 charter vote token to creator
            let _ = T::AssetManager::mint_into(asset_id, &creator, 1);

            Self::deposit_event(Event::ElectionCreated {
                election_id, creator: creator.clone(), asset_id, vote_type: VoteType::CollectiveAgreement,
            });
            Self::deposit_event(Event::FastUnionCreated {
                union_id, creator, workplace_name,
                employer_name, country: CountryCode::US,
            });
            Ok(())
        }

        // ── Identity Merkle System ──────────────────────────────

        #[pallet::call_index(21)]
        #[pallet::weight(T::WeightInfo::finalize_election())]
        pub fn set_identity_root(
            origin: OriginFor<T>,
            root: [u8; 32],
            count: u64,
        ) -> DispatchResult {
            T::AdminOrigin::ensure_origin(origin)?;
            IdentityMerkleRoot::<T>::put(root);
            Self::deposit_event(Event::IdentityRootSet { root, count });
            Ok(())
        }

        #[pallet::call_index(22)]
        #[pallet::weight(T::WeightInfo::cast_vote())]
        pub fn claim_identity(
            origin: OriginFor<T>,
            proof: BoundedVec<[u8; 32], ConstU32<MAX_PROOF_LEN>>,
            ssn_hash: [u8; 32],
            name_hash: [u8; 32],
            dob_hash: [u8; 32],
            identity_wallet: T::AccountId,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(T::KycChecker::is_kyc_approved(&who), Error::<T>::KycNotApproved);
            ensure!(!ClaimedIdentity::<T>::contains_key(&identity_wallet), Error::<T>::IdentityAlreadyClaimed);
            ensure!(ClaimedByAccount::<T>::contains_key(&who) == false, Error::<T>::IdentityAlreadyClaimed);

            let root = IdentityMerkleRoot::<T>::get().ok_or(Error::<T>::IdentityRootNotSet)?;

            // Compute leaf: hash(ssn_hash, name_hash, dob_hash, identity_wallet)
            let leaf = Self::identity_leaf(&ssn_hash, &name_hash, &dob_hash, &identity_wallet);

            // Verify Merkle proof
            ensure!(Self::verify_merkle(&root, &leaf, &proof), Error::<T>::InvalidMerkleProof);

            let block = frame_system::Pallet::<T>::block_number();
            ClaimedIdentity::<T>::insert(&identity_wallet, (who.clone(), block));
            ClaimedByAccount::<T>::insert(&who, &identity_wallet);

            Self::deposit_event(Event::IdentityClaimed { identity: identity_wallet, claimed_by: who });
            Ok(())
        }

        #[pallet::call_index(23)]
        #[pallet::weight(T::WeightInfo::cancel_election())]
        pub fn release_identity(
            origin: OriginFor<T>,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let identity_wallet = ClaimedByAccount::<T>::get(&who).ok_or(Error::<T>::NoClaimedIdentity)?;
            ClaimedIdentity::<T>::remove(&identity_wallet);
            ClaimedByAccount::<T>::remove(&who);
            Self::deposit_event(Event::IdentityReleased { identity: identity_wallet, released_by: who });
            Ok(())
        }

        // ── Identity Oracle System ──────────────────────────────

        #[pallet::call_index(24)]
        #[pallet::weight(T::WeightInfo::cancel_election())]
        pub fn add_identity_oracle(
            origin: OriginFor<T>,
            oracle: T::AccountId,
        ) -> DispatchResult {
            T::AdminOrigin::ensure_origin(origin)?;
            IdentityOracles::<T>::insert(&oracle, ());
            Self::deposit_event(Event::IdentityOracleAdded { oracle });
            Ok(())
        }

        #[pallet::call_index(25)]
        #[pallet::weight(T::WeightInfo::cancel_election())]
        pub fn remove_identity_oracle(
            origin: OriginFor<T>,
            oracle: T::AccountId,
        ) -> DispatchResult {
            T::AdminOrigin::ensure_origin(origin)?;
            IdentityOracles::<T>::remove(&oracle);
            Self::deposit_event(Event::IdentityOracleRemoved { oracle });
            Ok(())
        }

        #[pallet::call_index(26)]
        #[pallet::weight(T::WeightInfo::mint_vote_tokens())]
        pub fn attest_identity(
            origin: OriginFor<T>,
            ssn_hash: [u8; 32],
            name_hash: [u8; 32],
            dob_hash: [u8; 32],
            identity_wallet: T::AccountId,
            expires_at: Option<BlockNumberFor<T>>,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(IdentityOracles::<T>::contains_key(&who), Error::<T>::NotIdentityOracle);
            let hash = sp_io::hashing::blake2_256(
                &[ssn_hash, name_hash, dob_hash].encode()
            );
            ensure!(!IdentityAttestations::<T>::contains_key(&hash), Error::<T>::AlreadyAttested);
            if let Some(expiry) = expires_at {
                let current = frame_system::Pallet::<T>::block_number();
                ensure!(expiry > current, Error::<T>::AttestationExpired);
            }
            let block = frame_system::Pallet::<T>::block_number();
            let attestation = AttestationInfo {
                oracle: who.clone(),
                attested_at: block,
                expires_at,
                ssn_hash,
                name_hash,
                dob_hash,
                identity_wallet: identity_wallet.clone(),
            };
            IdentityAttestations::<T>::insert(&hash, attestation);
            Self::deposit_event(Event::IdentityAttested {
                hash, oracle: who, identity_wallet,
            });
            Ok(())
        }

        #[pallet::call_index(27)]
        #[pallet::weight(T::WeightInfo::cancel_election())]
        pub fn revoke_attestation(
            origin: OriginFor<T>,
            hash: [u8; 32],
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let attestation = IdentityAttestations::<T>::get(&hash).ok_or(Error::<T>::AttestationNotFound)?;
            ensure!(attestation.oracle == who, Error::<T>::NotIdentityOracle);
            IdentityAttestations::<T>::remove(&hash);
            Self::deposit_event(Event::AttestationRevoked { hash });
            Ok(())
        }

        #[pallet::call_index(28)]
        #[pallet::weight(T::WeightInfo::cast_vote())]
        pub fn claim_attested_identity(
            origin: OriginFor<T>,
            ssn_hash: [u8; 32],
            name_hash: [u8; 32],
            dob_hash: [u8; 32],
            identity_wallet: T::AccountId,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(T::KycChecker::is_kyc_approved(&who), Error::<T>::KycNotApproved);
            ensure!(!ClaimedByAccount::<T>::contains_key(&who), Error::<T>::IdentityAlreadyClaimed);

            let hash = sp_io::hashing::blake2_256(
                &[ssn_hash, name_hash, dob_hash].encode()
            );
            let attestation = IdentityAttestations::<T>::get(&hash).ok_or(Error::<T>::AttestationNotFound)?;
            ensure!(!ClaimedIdentity::<T>::contains_key(&attestation.identity_wallet), Error::<T>::IdentityAlreadyClaimed);
            if let Some(expiry) = attestation.expires_at {
                let current = frame_system::Pallet::<T>::block_number();
                ensure!(current <= expiry, Error::<T>::AttestationExpired);
            }

            let block = frame_system::Pallet::<T>::block_number();
            ClaimedIdentity::<T>::insert(&attestation.identity_wallet, (who.clone(), block));
            ClaimedByAccount::<T>::insert(&who, &attestation.identity_wallet);
            Self::deposit_event(Event::IdentityClaimed {
                identity: attestation.identity_wallet,
                claimed_by: who,
            });
            Ok(())
        }

        // ── Weighted voting overlay ─────────────────────────────────

        #[pallet::call_index(29)]
        #[pallet::weight(T::WeightInfo::set_election_rules())]
        pub fn set_election_rules(
            origin: OriginFor<T>,
            election_id: u64,
            weight_mode: WeightMode,
            approval_base: ApprovalBase,
            delegation_mode: DelegationMode,
            result_mode: ResultMode,
            quorum_bps: u16,
            approval_bps: u16,
            allow_abstain: bool,
            abstain_index: u32,
            require_kyc: bool,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.creator == who, Error::<T>::NotElectionCreator);
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionNotActive);
            let now = frame_system::Pallet::<T>::block_number();
            ensure!(now < election.start_block, Error::<T>::RulesLocked);
            if let Some(existing) = ElectionRulesStore::<T>::get(election_id) {
                ensure!(!existing.rules_locked, Error::<T>::RulesLocked);
            }
            ensure!(quorum_bps <= 10_000, Error::<T>::InvalidQuorum);
            ensure!(approval_bps <= 10_000, Error::<T>::InvalidApproval);
            if allow_abstain {
                ensure!((abstain_index as usize) < election.options.len(), Error::<T>::InvalidOptionIndex);
            }
            let rules = ElectionRules {
                weight_mode: weight_mode.clone(),
                approval_base,
                delegation_mode,
                result_mode,
                snapshot_root: [0u8; 32],
                snapshot_manifest_hash: [0u8; 32],
                snapshot_block: Zero::zero(),
                total_eligible_weight: 0,
                voted_weight: 0,
                ballot_count: 0,
                quorum_bps,
                approval_bps,
                allow_abstain,
                abstain_index,
                require_kyc,
                rules_locked: false,
                result_hash: [0u8; 32],
                passed: false,
                quorum_met: false,
                approval_met: false,
            };
            ElectionRulesStore::<T>::insert(election_id, rules);
            Self::deposit_event(Event::ElectionRulesSet {
                election_id, weight_mode, quorum_bps, approval_bps,
            });
            Ok(())
        }

        #[pallet::call_index(30)]
        #[pallet::weight(T::WeightInfo::set_snapshot())]
        pub fn set_snapshot(
            origin: OriginFor<T>,
            election_id: u64,
            root: [u8; 32],
            total_weight: u128,
            snapshot_block: BlockNumberFor<T>,
            manifest_hash: [u8; 32],
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.creator == who, Error::<T>::NotElectionCreator);
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionNotActive);
            let now = frame_system::Pallet::<T>::block_number();
            ensure!(now < election.start_block, Error::<T>::RulesLocked);
            ensure!(snapshot_block < election.start_block, Error::<T>::InvalidSnapshotBlock);
            ensure!(snapshot_block <= now, Error::<T>::InvalidSnapshotBlock);
            ensure!(root != [0u8; 32], Error::<T>::InvalidProof);
            ensure!(total_weight > 0, Error::<T>::InvalidWeight);
            let mut rules = ElectionRulesStore::<T>::get(election_id).ok_or(Error::<T>::RulesNotSet)?;
            ensure!(!rules.rules_locked, Error::<T>::RulesLocked);
            ensure!(rules.weight_mode == WeightMode::SnapshotWeighted, Error::<T>::UnsupportedWeightMode);
            rules.snapshot_root = root;
            rules.snapshot_block = snapshot_block;
            rules.total_eligible_weight = total_weight;
            rules.snapshot_manifest_hash = manifest_hash;
            ElectionRulesStore::<T>::insert(election_id, rules);
            Self::deposit_event(Event::SnapshotSet {
                election_id, root, total_weight, block: snapshot_block,
            });
            Ok(())
        }

        #[pallet::call_index(35)]
        #[pallet::weight(T::WeightInfo::set_eligible_weight())]
        pub fn set_eligible_weight(
            origin: OriginFor<T>,
            election_id: u64,
            total_weight: u128,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.creator == who, Error::<T>::NotElectionCreator);
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionNotActive);
            let now = frame_system::Pallet::<T>::block_number();
            ensure!(now < election.start_block, Error::<T>::RulesLocked);
            ensure!(total_weight > 0, Error::<T>::InvalidWeight);
            let mut rules = ElectionRulesStore::<T>::get(election_id).ok_or(Error::<T>::RulesNotSet)?;
            ensure!(!rules.rules_locked, Error::<T>::RulesLocked);
            ensure!(rules.weight_mode != WeightMode::SnapshotWeighted, Error::<T>::UnsupportedWeightMode);
            rules.total_eligible_weight = total_weight;
            ElectionRulesStore::<T>::insert(election_id, rules);
            Self::deposit_event(Event::EligibleWeightSet { election_id, total_weight });
            Ok(())
        }

        #[pallet::call_index(31)]
        #[pallet::weight(T::WeightInfo::cast_vote_with_proof())]
        pub fn cast_vote_with_proof(
            origin: OriginFor<T>,
            election_id: u64,
            option_index: u32,
            weight: u128,
            class_id: u16,
            proof: MerkleProof,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionNotActive);
            let now = frame_system::Pallet::<T>::block_number();
            ensure!(now >= election.start_block && now <= election.end_block, Error::<T>::ElectionNotActive);
            ensure!(option_index < election.options.len() as u32, Error::<T>::InvalidOptionIndex);
            ensure!(!Ballots::<T>::contains_key(election_id, &who), Error::<T>::AlreadyVoted);
            let mut rules = ElectionRulesStore::<T>::get(election_id).ok_or(Error::<T>::RulesNotSet)?;
            if rules.require_kyc {
                ensure!(T::KycChecker::is_kyc_approved(&who), Error::<T>::KycNotApproved);
            }
            if let Some(delegation) = Delegations::<T>::get(election_id, &who) {
                if DelegationCast::<T>::get(election_id, &delegation.proxy) {
                    return Err(Error::<T>::AlreadyVoted.into());
                }
                return Err(Error::<T>::AlreadyDelegated.into());
            }
            let effective_weight = match rules.weight_mode {
                WeightMode::OnePersonOneVote => 1u128,
                WeightMode::TokenWeighted => {
                    let balance = T::AssetManager::balance(election.asset_id, &who);
                    ensure!(balance > 0, Error::<T>::NoVotingWeight);
                    T::AssetManager::burn_from(election.asset_id, &who, balance)?;
                    balance
                }
                WeightMode::SnapshotWeighted => {
                    ensure!(rules.snapshot_root != [0u8; 32], Error::<T>::SnapshotNotSet);
                    ensure!(weight > 0, Error::<T>::NoVotingWeight);
                    let leaf = Self::voting_leaf(election_id, &who, weight, class_id);
                    ensure!(Self::verify_merkle(&rules.snapshot_root, &leaf, proof.as_slice()), Error::<T>::InvalidProof);
                    weight
                }
            };
            ensure!(effective_weight > 0, Error::<T>::NoVotingWeight);
            Self::record_weighted_ballot(election_id, &who, option_index, effective_weight, &mut rules)?;
            Ok(())
        }

        #[pallet::call_index(32)]
        #[pallet::weight(T::WeightInfo::delegate_with_proof())]
        pub fn delegate_with_proof(
            origin: OriginFor<T>,
            election_id: u64,
            proxy: T::AccountId,
            weight: u128,
            class_id: u16,
            proof: MerkleProof,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            ensure!(proxy != who, Error::<T>::CannotDelegateToSelf);
            let election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionNotActive);
            let now = frame_system::Pallet::<T>::block_number();
            ensure!(now < election.end_block, Error::<T>::ElectionNotActive);
            ensure!(!Ballots::<T>::contains_key(election_id, &who), Error::<T>::AlreadyVoted);
            ensure!(!Delegations::<T>::contains_key(election_id, &who), Error::<T>::AlreadyDelegated);
            ensure!(!Delegations::<T>::contains_key(election_id, &proxy), Error::<T>::AlreadyDelegated);
            ensure!(!DelegationCast::<T>::get(election_id, &proxy), Error::<T>::DelegationAlreadyCast);
            let mut rules = ElectionRulesStore::<T>::get(election_id).ok_or(Error::<T>::RulesNotSet)?;
            ensure!(rules.delegation_mode != DelegationMode::None, Error::<T>::DelegationNotAllowed);
            if rules.require_kyc {
                ensure!(T::KycChecker::is_kyc_approved(&who), Error::<T>::KycNotApproved);
            }
            let effective_weight = match rules.weight_mode {
                WeightMode::OnePersonOneVote => 1u128,
                WeightMode::SnapshotWeighted => {
                    ensure!(rules.snapshot_root != [0u8; 32], Error::<T>::SnapshotNotSet);
                    ensure!(weight > 0, Error::<T>::NoVotingWeight);
                    let leaf = Self::voting_leaf(election_id, &who, weight, class_id);
                    ensure!(Self::verify_merkle(&rules.snapshot_root, &leaf, proof.as_slice()), Error::<T>::InvalidProof);
                    weight
                }
                WeightMode::TokenWeighted => return Err(Error::<T>::UnsupportedWeightMode.into()),
            };
            let total = DelegatedWeight::<T>::get(election_id, &proxy)
                .checked_add(effective_weight)
                .ok_or(Error::<T>::ArithmeticOverflow)?;
            DelegatedWeight::<T>::insert(election_id, &proxy, total);
            Delegations::<T>::insert(election_id, &who, DelegationInfo { proxy: proxy.clone(), weight: effective_weight });
            rules.rules_locked = true;
            ElectionRulesStore::<T>::insert(election_id, rules);
            Self::deposit_event(Event::VoteDelegated {
                election_id, delegator: who, proxy, weight: effective_weight,
            });
            Ok(())
        }

        #[pallet::call_index(33)]
        #[pallet::weight(T::WeightInfo::revoke_delegation())]
        pub fn revoke_delegation(origin: OriginFor<T>, election_id: u64) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionNotActive);
            let delegation = Delegations::<T>::get(election_id, &who).ok_or(Error::<T>::DelegationNotFound)?;
            ensure!(!DelegationCast::<T>::get(election_id, &delegation.proxy), Error::<T>::DelegationAlreadyCast);
            let remaining = DelegatedWeight::<T>::get(election_id, &delegation.proxy)
                .checked_sub(delegation.weight)
                .ok_or(Error::<T>::ArithmeticOverflow)?;
            DelegatedWeight::<T>::insert(election_id, &delegation.proxy, remaining);
            Delegations::<T>::remove(election_id, &who);
            Self::deposit_event(Event::DelegationRevoked { election_id, delegator: who });
            Ok(())
        }

        #[pallet::call_index(34)]
        #[pallet::weight(T::WeightInfo::cast_delegated_vote())]
        pub fn cast_delegated_vote(
            origin: OriginFor<T>,
            election_id: u64,
            option_index: u32,
            own_weight: u128,
            class_id: u16,
            own_proof: MerkleProof,
        ) -> DispatchResult {
            let who = ensure_signed(origin)?;
            let election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            ensure!(election.status == ElectionStatus::Active, Error::<T>::ElectionNotActive);
            let now = frame_system::Pallet::<T>::block_number();
            ensure!(now >= election.start_block && now <= election.end_block, Error::<T>::ElectionNotActive);
            ensure!(option_index < election.options.len() as u32, Error::<T>::InvalidOptionIndex);
            ensure!(!Ballots::<T>::contains_key(election_id, &who), Error::<T>::AlreadyVoted);
            ensure!(!Delegations::<T>::contains_key(election_id, &who), Error::<T>::AlreadyDelegated);
            let mut rules = ElectionRulesStore::<T>::get(election_id).ok_or(Error::<T>::RulesNotSet)?;
            ensure!(rules.delegation_mode != DelegationMode::None, Error::<T>::DelegationNotAllowed);
            let delegated = DelegatedWeight::<T>::get(election_id, &who);
            let own = match rules.weight_mode {
                WeightMode::OnePersonOneVote => 1u128,
                WeightMode::SnapshotWeighted => {
                    if own_weight == 0 {
                        0u128
                    } else {
                        ensure!(rules.snapshot_root != [0u8; 32], Error::<T>::SnapshotNotSet);
                        let leaf = Self::voting_leaf(election_id, &who, own_weight, class_id);
                        ensure!(Self::verify_merkle(&rules.snapshot_root, &leaf, own_proof.as_slice()), Error::<T>::InvalidProof);
                        own_weight
                    }
                }
                WeightMode::TokenWeighted => return Err(Error::<T>::UnsupportedWeightMode.into()),
            };
            let total = own.checked_add(delegated).ok_or(Error::<T>::ArithmeticOverflow)?;
            ensure!(total > 0, Error::<T>::NoVotingWeight);
            Self::record_weighted_ballot(election_id, &who, option_index, total, &mut rules)?;
            DelegationCast::<T>::insert(election_id, &who, true);
            Ok(())
        }
    }

    impl<T: Config> Pallet<T> {
        pub fn next_free_asset(start: u32) -> u32 {
            let mut id = start;
            while T::AssetManager::exists(id) {
                id = id.saturating_add(1);
            }
            id
        }

        /// Used by the Contract Vault to gate execution on a passed proposal.
        pub fn proposal_passed(election_id: u64) -> bool {
            if let Some(rules) = ElectionRulesStore::<T>::get(election_id) {
                rules.passed
            } else {
                Elections::<T>::get(election_id)
                    .map(|e| e.status == ElectionStatus::Finalized)
                    .unwrap_or(false)
            }
        }

        pub fn voting_leaf(
            election_id: u64,
            account: &T::AccountId,
            weight: u128,
            class_id: u16,
        ) -> [u8; 32] {
            let mut data = b"coco.vote.v1".to_vec();
            data.extend_from_slice(&election_id.to_le_bytes());
            data.extend_from_slice(&account.encode());
            data.extend_from_slice(&weight.to_le_bytes());
            data.extend_from_slice(&class_id.to_le_bytes());
            sp_io::hashing::blake2_256(&data)
        }

        fn record_weighted_ballot(
            election_id: u64,
            who: &T::AccountId,
            option_index: u32,
            weight: u128,
            rules: &mut ElectionRules<BlockNumberFor<T>>,
        ) -> DispatchResult {
            let mut tally = WeightTally::<T>::get(election_id);
            while tally.len() <= option_index as usize {
                if tally.try_push(0u128).is_err() { break; }
            }
            if (option_index as usize) < tally.len() {
                tally[option_index as usize] = tally[option_index as usize]
                    .checked_add(weight).ok_or(Error::<T>::ArithmeticOverflow)?;
            }
            WeightTally::<T>::insert(election_id, tally);
            Ballots::<T>::insert(election_id, who, option_index);
            BallotWeights::<T>::insert(election_id, who, weight);
            rules.voted_weight = rules.voted_weight.checked_add(weight).ok_or(Error::<T>::ArithmeticOverflow)?;
            rules.ballot_count = rules.ballot_count.checked_add(1).ok_or(Error::<T>::ArithmeticOverflow)?;
            rules.rules_locked = true;
            ElectionRulesStore::<T>::insert(election_id, rules.clone());
            let mut election = Elections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
            election.total_votes = election.total_votes.checked_add(1).unwrap_or(election.total_votes);
            Elections::<T>::insert(election_id, election);
            Self::deposit_event(Event::VoteCastWeighted {
                election_id, voter: who.clone(), option_index, weight,
            });
            Ok(())
        }

        fn weighted_result_hash(
            election_id: u64,
            tally: &WeightTallyVec,
            rules: &ElectionRules<BlockNumberFor<T>>,
        ) -> [u8; 32] {
            sp_io::hashing::blake2_256(&(
                election_id,
                tally,
                rules.voted_weight,
                rules.ballot_count,
                rules.total_eligible_weight,
                rules.snapshot_root,
                rules.passed,
                rules.quorum_met,
                rules.approval_met,
                rules.abstain_index,
            ).encode())
        }
        pub fn identity_leaf(
            ssn_hash: &[u8; 32],
            name_hash: &[u8; 32],
            dob_hash: &[u8; 32],
            wallet: &T::AccountId,
        ) -> [u8; 32] {
            let mut data = ssn_hash.to_vec();
            data.extend_from_slice(name_hash);
            data.extend_from_slice(dob_hash);
            data.extend_from_slice(&wallet.encode());
            sp_io::hashing::blake2_256(&data)
        }

        pub fn verify_merkle(
            root: &[u8; 32],
            leaf: &[u8; 32],
            proof: &[[u8; 32]],
        ) -> bool {
            let mut computed = *leaf;
            for sibling in proof {
                let mut data = Vec::with_capacity(64);
                if computed < *sibling {
                    data.extend_from_slice(&computed);
                    data.extend_from_slice(sibling);
                } else {
                    data.extend_from_slice(sibling);
                    data.extend_from_slice(&computed);
                }
                computed = sp_io::hashing::blake2_256(&data);
            }
            computed == *root
        }
        pub fn union_account_id(union_id: u64) -> T::AccountId {
            let mut buf = [0u8; 16];
            buf[..8].copy_from_slice(&union_id.to_le_bytes());
            T::PalletId::get().into_account_truncating()
        }
    }
}

pub trait WeightInfo {
    fn create_election() -> Weight;
    fn mint_vote_tokens() -> Weight;
    fn buy_vote_tokens() -> Weight;
    fn cast_vote() -> Weight;
    fn close_election() -> Weight;
    fn finalize_election() -> Weight;
    fn cancel_election() -> Weight;
    fn set_election_rules() -> Weight;
    fn set_snapshot() -> Weight;
    fn set_eligible_weight() -> Weight;
    fn cast_vote_with_proof() -> Weight;
    fn delegate_with_proof() -> Weight;
    fn revoke_delegation() -> Weight;
    fn cast_delegated_vote() -> Weight;
}

impl WeightInfo for () {
    fn create_election() -> Weight { Weight::from_parts(50_000_000, 0) }
    fn mint_vote_tokens() -> Weight { Weight::from_parts(30_000_000, 0) }
    fn buy_vote_tokens() -> Weight { Weight::from_parts(30_000_000, 0) }
    fn cast_vote() -> Weight { Weight::from_parts(30_000_000, 0) }
    fn close_election() -> Weight { Weight::from_parts(20_000_000, 0) }
    fn finalize_election() -> Weight { Weight::from_parts(50_000_000, 0) }
    fn cancel_election() -> Weight { Weight::from_parts(20_000_000, 0) }
    fn set_election_rules() -> Weight { Weight::from_parts(20_000_000, 0) }
    fn set_snapshot() -> Weight { Weight::from_parts(20_000_000, 0) }
    fn set_eligible_weight() -> Weight { Weight::from_parts(20_000_000, 0) }
    fn cast_vote_with_proof() -> Weight { Weight::from_parts(60_000_000, 0) }
    fn delegate_with_proof() -> Weight { Weight::from_parts(50_000_000, 0) }
    fn revoke_delegation() -> Weight { Weight::from_parts(20_000_000, 0) }
    fn cast_delegated_vote() -> Weight { Weight::from_parts(60_000_000, 0) }
}
