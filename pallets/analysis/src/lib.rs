#![cfg_attr(not(feature = "std"), no_std)]
#[cfg(feature = "std")]
extern crate std;
extern crate alloc;

pub use pallet::*;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

mod types;
pub mod data_coin;
pub mod analysis_coin;
pub mod sql;
pub mod native_r;
pub mod ocw_solana;
pub mod ocw_tron;
pub mod ocw_ethereum;
pub mod ocw_fred;

pub use types::*;

use frame_support::pallet_prelude::*;
use sp_std::vec::Vec;

pub const MAX_ENTITIES_PER_WORKER: u32 = 1000;
pub const MAX_MOVEMENTS_PER_SUBTOKEN: u32 = 10000;

const LOCK_AMOUNT: u128 = 1_000_000_000_000;
const DATA_COIN_LOCK: u128 = 1_000_000_000_000;

pub trait AssetsProvider<AccountId, AssetId, Balance> {
    fn create(asset: AssetId, admin: &AccountId, min_balance: Balance) -> DispatchResult;
    fn mint_into(asset: AssetId, dest: &AccountId, amount: Balance) -> DispatchResult;
    fn burn_from(asset: AssetId, src: &AccountId, amount: Balance) -> DispatchResult;
    fn transfer(asset: AssetId, from: &AccountId, to: &AccountId, amount: Balance) -> DispatchResult;
}

#[frame_support::pallet]
pub mod pallet {
    use super::*;
    use frame_support::traits::ReservableCurrency;
    use frame_system::pallet_prelude::*;
    use sp_runtime::transaction_validity::{
        TransactionValidity, ValidTransaction, InvalidTransaction, TransactionSource,
    };
    use sp_core::H256;

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;
        type Currency: ReservableCurrency<Self::AccountId, Balance = u128>;
        type Assets: AssetsProvider<Self::AccountId, u32, u128>;
        type MaxEntitiesPerWorker: Get<u32>;
        type MaxMovementsPerSubtoken: Get<u32>;
        type SubTokenLifetime: Get<u32>;
        type MaxColumns: Get<u32>;
        type MaxChunks: Get<u32>;
        type MaxInputs: Get<u32>;
        type MaxSteps: Get<u32>;
        type MaxScriptLen: Get<u32>;
        type MaxNameLen: Get<u32>;
        type StepDispatchInterval: Get<u32>;
        type WeightInfo: WeightInfo;
    }

    #[pallet::pallet]
    #[pallet::without_storage_info]
    pub struct Pallet<T>(_);

    #[pallet::storage]
    #[pallet::getter(fn tracking_registry)]
    pub type TrackingRegistry<T: Config> = StorageDoubleMap<
        _,
        Blake2_128Concat,
        Chain,
        Blake2_128Concat,
        EntityId,
        (T::AccountId, T::AccountId),
        OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn subtokens)]
    pub type SubTokens<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u32,
        SubTokenInfoOf<T>,
        OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn movements)]
    pub type Movements<T: Config> = StorageDoubleMap<
        _,
        Blake2_128Concat,
        u32,
        Blake2_128Concat,
        u64,
        Movement,
        OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn tx_index)]
    pub type TxIndex<T: Config> = StorageDoubleMap<
        _,
        Blake2_128Concat,
        Chain,
        Blake2_128Concat,
        TxHash,
        Vec<u32>,
        ValueQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn collisions)]
    pub type Collisions<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u64,
        CollisionRecord,
        OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn next_subtoken_id)]
    pub type NextSubTokenId<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn next_collision_id)]
    pub type NextCollisionId<T: Config> = StorageValue<_, u64, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn movement_count)]
    pub type MovementCount<T: Config> = StorageMap<_, Blake2_128Concat, u32, u64, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn workers)]
    pub type Workers<T: Config> = StorageValue<_, Vec<T::AccountId>, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn worker_assignment)]
    pub type WorkerAssignment<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        Vec<(Chain, Vec<u8>)>,
        ValueQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn data_coins)]
    pub type DataCoins<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u32,
        DataCoinInfo<T>,
        OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn columns)]
    pub type Columns<T: Config> = StorageNMap<
        _,
        (
            NMapKey<Blake2_128Concat, u32>,
            NMapKey<Blake2_128Concat, u16>,
            NMapKey<Blake2_128Concat, u32>,
        ),
        Vec<DataValue>,
        OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn column_chunk_count)]
    pub type ColumnChunkCount<T: Config> = StorageDoubleMap<
        _,
        Blake2_128Concat,
        u32,
        Blake2_128Concat,
        u16,
        u32,
        ValueQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn analysis_coins)]
    pub type AnalysisCoins<T: Config> = StorageMap<
        _,
        Blake2_128Concat,
        u32,
        AnalysisCoinInfoOf<T>,
        OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn step_results)]
    pub type StepResults<T: Config> = StorageDoubleMap<
        _,
        Blake2_128Concat,
        u32,
        Blake2_128Concat,
        u16,
        StepResult,
        OptionQuery,
    >;

    #[pallet::storage]
    #[pallet::getter(fn next_data_coin_id)]
    pub type NextDataCoinId<T: Config> = StorageValue<_, u32, ValueQuery>;

    #[pallet::storage]
    #[pallet::getter(fn next_analysis_coin_id)]
    pub type NextAnalysisCoinId<T: Config> = StorageValue<_, u32, ValueQuery>;

    pub type DataCoinInfo<T> = DataCoinInfoOf<T>;

    #[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
    #[scale_info(skip_type_params(T))]
    pub struct SubTokenInfoOf<T: Config> {
        pub owner: T::AccountId,
        pub chain: Chain,
        pub entity: EntityId,
        pub level: MovementLevel,
        pub start_block: BlockNumberFor<T>,
        pub expiry_block: BlockNumberFor<T>,
        pub last_fetched_cursor: u64,
        pub active: bool,
    }

    #[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
    #[scale_info(skip_type_params(T))]
    pub struct DataCoinInfoOf<T: Config> {
        pub creator: T::AccountId,
        pub schema: Vec<ColumnDef>,
        pub mode: DataMode,
        pub source: Option<DataSource>,
        pub tags: Vec<Vec<u8>>,
        pub category: Category,
        pub frequency: Frequency,
        pub geography: Geography,
        pub rows: u32,
        pub created_at: BlockNumberFor<T>,
        pub last_updated: BlockNumberFor<T>,
        pub active: bool,
    }

    #[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
    #[scale_info(skip_type_params(T))]
    pub struct AnalysisCoinInfoOf<T: Config> {
        pub creator: T::AccountId,
        pub r_script: Vec<u8>,
        pub input_data_coins: Vec<DataCoinRef>,
        pub input_chain_entities: Vec<ChainEntity>,
        pub steps: Vec<ComputeStep>,
        pub state: AnalysisState,
        pub created_at: BlockNumberFor<T>,
        pub expires_at: BlockNumberFor<T>,
        pub active: bool,
    }

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        SubTokenCreated {
            asset_id: u32,
            owner: T::AccountId,
            chain: Chain,
            entity: EntityId,
            level: MovementLevel,
        },
        SubTokenRenewed {
            asset_id: u32,
            new_expiry: BlockNumberFor<T>,
        },
        SubTokenTransferred {
            asset_id: u32,
            from: T::AccountId,
            to: T::AccountId,
        },
        MovementLogged {
            asset_id: u32,
            idx: u64,
            chain: Chain,
            level: MovementLevel,
        },
        CollisionDetected {
            collision_id: u64,
            chain: Chain,
            involved_subtokens: Vec<u32>,
        },
        SubTokenExpired {
            asset_id: u32,
        },
        WorkerRegistered {
            worker: T::AccountId,
        },
        DataCoinCreated {
            coin_id: u32,
            creator: T::AccountId,
            columns: u16,
        },
        DataCoinAppended {
            coin_id: u32,
            new_rows: u32,
        },
        AnalysisCoinCreated {
            coin_id: u32,
            creator: T::AccountId,
            steps: u16,
        },
        StepSubmitted {
            coin_id: u32,
            step_id: u16,
            submitted_by: Vec<u8>,
        },
        AnalysisCoinSolved {
            coin_id: u32,
        },
        AnalysisCoinExpired {
            coin_id: u32,
        },
        StepDisputed {
            coin_id: u32,
            step_id: u16,
            hash_a: Vec<u8>,
            hash_b: Vec<u8>,
        },
        DataCoinCellUpdated {
            coin_id: u32,
            col_idx: u16,
            row_idx: u32,
        },
        DataCoinDeactivated {
            coin_id: u32,
        },
    }

    #[pallet::error]
    pub enum Error<T> {
        MaxEntitiesReached,
        MaxMovementsReached,
        SubTokenNotFound,
        SubTokenExpired,
        NotSubTokenOwner,
        NotAuthorizedWorker,
        InvalidMovementData,
        CollisionAlreadyRecorded,
        WorkerAlreadyRegistered,
        WorkerNotFound,
        InvalidChain,
        EntityNotAssignedToWorker,
        MovementLimitReached,
        InsufficientFunds,
        DataCoinNotFound,
        AnalysisCoinNotFound,
        MaxColumnsReached,
        MaxChunksReached,
        MaxInputsReached,
        MaxScriptLenReached,
        SchemaMismatch,
        NotDataCoinCreator,
        StepNotFound,
        StepAlreadySolved,
        StepDependenciesNotMet,
        InvalidStepType,
        AnalysisCoinNotPending,
        AnalysisCoinExpired,
        UnsolvedStepsRemaining,
        NotAppendOnly,
        DuplicateStepSubmission,
        DataCoinNotActive,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        #[pallet::call_index(0)]
        #[pallet::weight(Weight::from_parts(15_000_000, 0))]
        pub fn register_worker(origin: OriginFor<T>) -> DispatchResult {
            let who = frame_system::ensure_signed(origin)?;
            let mut workers = Workers::<T>::get();
            ensure!(!workers.contains(&who), Error::<T>::WorkerAlreadyRegistered);
            workers.push(who.clone());
            Workers::<T>::put(workers);
            WorkerAssignment::<T>::insert(&who, Vec::<(Chain, Vec<u8>)>::new());
            Self::deposit_event(Event::WorkerRegistered { worker: who });
            Ok(())
        }

        #[pallet::call_index(1)]
        #[pallet::weight(Weight::from_parts(50_000_000, 0))]
        pub fn create_subtoken(
            origin: OriginFor<T>,
            chain: Chain,
            entity: EntityId,
            level: MovementLevel,
            duration_blocks: BlockNumberFor<T>,
        ) -> DispatchResult {
            let who = frame_system::ensure_signed(origin)?;

            T::Currency::reserve(&who, LOCK_AMOUNT)
                .map_err(|_| Error::<T>::InsufficientFunds)?;

            let asset_id = NextSubTokenId::<T>::get();
            let next_id = asset_id.checked_add(1)
                .ok_or(Error::<T>::MaxMovementsReached)?;
            NextSubTokenId::<T>::put(next_id);

            T::Assets::create(asset_id, &who, 1u128)?;
            T::Assets::mint_into(asset_id, &who, 1u128)?;

            let current_block = frame_system::Pallet::<T>::block_number();
            let expiry = current_block + duration_blocks;

            let info = SubTokenInfoOf {
                owner: who.clone(),
                chain: chain.clone(),
                entity: entity.clone(),
                level: level.clone(),
                start_block: current_block,
                expiry_block: expiry,
                last_fetched_cursor: 0u64,
                active: true,
            };
            SubTokens::<T>::insert(asset_id, info);
            MovementCount::<T>::insert(asset_id, 0u64);

            Self::assign_entity(chain.clone(), entity.clone());

            Self::deposit_event(Event::SubTokenCreated {
                asset_id,
                owner: who,
                chain,
                entity,
                level,
            });

            Ok(())
        }

        #[pallet::call_index(2)]
        #[pallet::weight(Weight::from_parts(15_000_000, 0))]
        pub fn renew_subtoken(
            origin: OriginFor<T>,
            asset_id: u32,
            extra_blocks: BlockNumberFor<T>,
        ) -> DispatchResult {
            let who = frame_system::ensure_signed(origin)?;

            let mut info = SubTokens::<T>::get(asset_id)
                .ok_or(Error::<T>::SubTokenNotFound)?;
            ensure!(info.owner == who, Error::<T>::NotSubTokenOwner);
            ensure!(info.active, Error::<T>::SubTokenExpired);

            T::Currency::reserve(&who, LOCK_AMOUNT)
                .map_err(|_| Error::<T>::InsufficientFunds)?;

            let current_block = frame_system::Pallet::<T>::block_number();
            let new_expiry = if info.expiry_block > current_block {
                info.expiry_block + extra_blocks
            } else {
                current_block + extra_blocks
            };

            info.expiry_block = new_expiry;
            info.active = true;
            SubTokens::<T>::insert(asset_id, info);

            Self::deposit_event(Event::SubTokenRenewed {
                asset_id,
                new_expiry,
            });

            Ok(())
        }

        #[pallet::call_index(3)]
        #[pallet::weight(Weight::from_parts(15_000_000, 0))]
        pub fn transfer_subtoken(
            origin: OriginFor<T>,
            asset_id: u32,
            to: T::AccountId,
        ) -> DispatchResult {
            let who = frame_system::ensure_signed(origin)?;

            let mut info = SubTokens::<T>::get(asset_id)
                .ok_or(Error::<T>::SubTokenNotFound)?;
            ensure!(info.owner == who, Error::<T>::NotSubTokenOwner);
            ensure!(info.active, Error::<T>::SubTokenExpired);

            T::Assets::transfer(asset_id, &who, &to, 1u128)?;
            info.owner = to.clone();
            SubTokens::<T>::insert(asset_id, info);

            Self::deposit_event(Event::SubTokenTransferred {
                asset_id,
                from: who,
                to,
            });

            Ok(())
        }

        #[pallet::call_index(4)]
        #[pallet::weight(Weight::from_parts(30_000_000, 0))]
        pub fn submit_movement(
            origin: OriginFor<T>,
            asset_id: u32,
            movement: Movement,
        ) -> DispatchResult {
            ensure_none(origin)?;

            let info = SubTokens::<T>::get(asset_id)
                .ok_or(Error::<T>::SubTokenNotFound)?;

            let current_block = frame_system::Pallet::<T>::block_number();
            ensure!(info.active, Error::<T>::SubTokenExpired);
            ensure!(current_block <= info.expiry_block, Error::<T>::SubTokenExpired);

            let count = MovementCount::<T>::get(asset_id);
            ensure!(
                count < T::MaxMovementsPerSubtoken::get().into(),
                Error::<T>::MovementLimitReached
            );

            Movements::<T>::insert(asset_id, count, movement.clone());
            MovementCount::<T>::insert(asset_id, count + 1);

            Self::deposit_event(Event::MovementLogged {
                asset_id,
                idx: count,
                chain: info.chain.clone(),
                level: movement.level.clone(),
            });

            Self::check_collision(info.chain, movement.tx_hash, asset_id);

            Ok(())
        }

        #[pallet::call_index(5)]
        #[pallet::weight(T::WeightInfo::mint_data_coin())]
        pub fn mint_data_coin(
            origin: OriginFor<T>,
            schema: Vec<ColumnDef>,
            mode: DataMode,
            source: Option<DataSource>,
            tags: Vec<Vec<u8>>,
            category: Category,
            frequency: Frequency,
            geography: Geography,
            initial_rows: Vec<Vec<DataValue>>,
        ) -> DispatchResult {
            let who = frame_system::ensure_signed(origin)?;
            Self::do_mint_data_coin(who, schema, mode, source, tags, category, frequency, geography, initial_rows)
        }

        #[pallet::call_index(6)]
        #[pallet::weight(T::WeightInfo::append_rows())]
        pub fn append_rows(
            origin: OriginFor<T>,
            coin_id: u32,
            rows: Vec<Vec<DataValue>>,
        ) -> DispatchResult {
            let who = frame_system::ensure_signed(origin)?;
            Self::do_append_rows(who, coin_id, rows)
        }

        #[pallet::call_index(7)]
        #[pallet::weight(T::WeightInfo::update_cell())]
        pub fn update_cell(
            origin: OriginFor<T>,
            coin_id: u32,
            col_idx: u16,
            row_idx: u32,
            value: DataValue,
        ) -> DispatchResult {
            let who = frame_system::ensure_signed(origin)?;
            Self::do_update_cell(who, coin_id, col_idx, row_idx, value)
        }

        #[pallet::call_index(8)]
        #[pallet::weight(T::WeightInfo::mint_analysis_coin())]
        pub fn mint_analysis_coin(
            origin: OriginFor<T>,
            r_script: Vec<u8>,
            input_data_coins: Vec<DataCoinRef>,
            input_chain_entities: Vec<ChainEntity>,
            steps: Vec<ComputeStep>,
            duration_blocks: BlockNumberFor<T>,
        ) -> DispatchResult {
            let who = frame_system::ensure_signed(origin)?;
            Self::do_mint_analysis_coin(who, r_script, input_data_coins, input_chain_entities, steps, duration_blocks)
        }

        #[pallet::call_index(9)]
        #[pallet::weight(T::WeightInfo::submit_step())]
        pub fn submit_step(
            origin: OriginFor<T>,
            coin_id: u32,
            step_id: u16,
            result: Vec<u8>,
        ) -> DispatchResult {
            frame_system::ensure_signed(origin)?;
            Self::do_submit_step(coin_id, step_id, result)
        }

        #[pallet::call_index(10)]
        #[pallet::weight(Weight::from_parts(20_000_000, 0))]
        pub fn deactivate_data_coin(
            origin: OriginFor<T>,
            coin_id: u32,
        ) -> DispatchResult {
            let who = frame_system::ensure_signed(origin)?;
            Self::do_deactivate_data_coin(who, coin_id)
        }
    }

    #[pallet::hooks]
    impl<T: Config> Hooks<BlockNumberFor<T>> for Pallet<T> {
        fn on_initialize(block_number: BlockNumberFor<T>) -> Weight {
            let mut weight = Weight::from_parts(0, 0);

            if block_number % 600u32.into() == 0u32.into() {
                let current_id = NextSubTokenId::<T>::get();
                for asset_id in 0..current_id {
                    if let Some(info) = SubTokens::<T>::get(asset_id) {
                        if info.active && block_number > info.expiry_block {
                            let _ = Self::expire_subtoken(asset_id);
                            weight = weight.saturating_add(Weight::from_parts(5_000_000, 0));
                        }
                    }
                }

                let current_analysis_id = NextAnalysisCoinId::<T>::get();
                for coin_id in 0..current_analysis_id {
                    if let Some(info) = AnalysisCoins::<T>::get(coin_id) {
                        if info.active && block_number > info.expires_at {
                            let _ = Self::expire_analysis_coin(coin_id);
                            weight = weight.saturating_add(Weight::from_parts(5_000_000, 0));
                        }
                    }
                }

                let current_data_id = NextDataCoinId::<T>::get();
                for coin_id in 0..current_data_id {
                    if let Some(info) = DataCoins::<T>::get(coin_id) {
                        if info.active && matches!(info.mode, DataMode::Derived(_)) {
                            let _ = crate::data_coin::evaluate_derived_coin::<T>(coin_id, 600);
                            weight = weight.saturating_add(Weight::from_parts(20_000_000, 0));
                        }
                    }
                }
            }

            weight
        }

        fn offchain_worker(block_number: BlockNumberFor<T>) {
            if let Err(e) = Self::run_ocws(block_number) {
                log::error!("CoCoX OCW error at block {:?}: {:?}", block_number, e);
            }
        }
    }

    #[pallet::validate_unsigned]
    impl<T: Config> ValidateUnsigned for Pallet<T> {
        type Call = Call<T>;

        fn validate_unsigned(
            _source: TransactionSource,
            call: &Self::Call,
        ) -> TransactionValidity {
            if let Call::submit_movement { asset_id, movement } = call {
                let info = match SubTokens::<T>::get(asset_id) {
                    Some(i) => i,
                    None => return InvalidTransaction::Call.into(),
                };

                if !info.active {
                    return InvalidTransaction::Call.into();
                }

                let current_block = frame_system::Pallet::<T>::block_number();
                if current_block > info.expiry_block {
                    return InvalidTransaction::Stale.into();
                }

                let count = MovementCount::<T>::get(asset_id);
                if count >= T::MaxMovementsPerSubtoken::get().into() {
                    return InvalidTransaction::ExhaustsResources.into();
                }

                let hash: H256 = sp_io::hashing::blake2_256(
                    &(asset_id, count, &movement.tx_hash).encode()
                ).into();

                ValidTransaction::with_tag_prefix("cocox-movement")
                    .priority(1)
                    .and_provides(hash)
                    .longevity(64_u64)
                    .propagate(true)
                    .build()
            } else {
                InvalidTransaction::Call.into()
            }
        }
    }

    impl<T: Config> Pallet<T> {
        fn assign_entity(chain: Chain, entity: EntityId) {
            let workers = Workers::<T>::get();
            if workers.is_empty() {
                return;
            }

            let len = workers.len() as u64;
            let hash_input = (chain.clone(), entity.clone()).encode();
            let hash = sp_io::hashing::blake2_256(&hash_input);
            let hash_u64 = u64::from_le_bytes(hash[0..8].try_into().unwrap_or([0u8; 8]));

            let primary_idx = (hash_u64 % len) as usize;
            let backup_idx = ((hash_u64 + 1) % len) as usize;

            let primary = workers[primary_idx].clone();
            let backup = workers[backup_idx].clone();

            TrackingRegistry::<T>::insert(chain.clone(), entity.clone(), (primary.clone(), backup.clone()));

            WorkerAssignment::<T>::mutate(&primary, |assignments| {
                if !assignments.contains(&(chain.clone(), entity.clone())) {
                    assignments.push((chain.clone(), entity.clone()));
                }
            });
            WorkerAssignment::<T>::mutate(&backup, |assignments| {
                if !assignments.contains(&(chain.clone(), entity.clone())) {
                    assignments.push((chain, entity));
                }
            });
        }

        fn check_collision(chain: Chain, tx_hash: TxHash, asset_id: u32) {
            let mut existing = TxIndex::<T>::get(chain.clone(), tx_hash.clone());

            for &existing_id in &existing {
                if existing_id != asset_id {
                    let collision_id = NextCollisionId::<T>::get();
                    NextCollisionId::<T>::put(collision_id + 1);

                    let mut involved = existing.clone();
                    if !involved.contains(&asset_id) {
                        involved.push(asset_id);
                    }
                    involved.sort();
                    involved.dedup();

                    let record = CollisionRecord {
                        id: collision_id,
                        chain: chain.clone(),
                        tx_hash: tx_hash.clone(),
                        involved_subtokens: involved.clone(),
                        block_timestamp: TryInto::<u64>::try_into(
                            frame_system::Pallet::<T>::block_number()
                        ).unwrap_or(0u64),
                    };

                    Collisions::<T>::insert(collision_id, record);

                    Self::deposit_event(Event::CollisionDetected {
                        collision_id,
                        chain: chain.clone(),
                        involved_subtokens: involved,
                    });

                    break;
                }
            }

            if !existing.contains(&asset_id) {
                existing.push(asset_id);
                TxIndex::<T>::insert(chain, tx_hash, existing);
            }
        }

        fn expire_subtoken(asset_id: u32) -> DispatchResult {
            let info = SubTokens::<T>::get(asset_id)
                .ok_or(Error::<T>::SubTokenNotFound)?;

            if let Err(e) = T::Assets::burn_from(asset_id, &info.owner, 1u128) {
                log::error!("Failed to burn CoCoX subtoken {}: {:?}", asset_id, e);
                return Err(Error::<T>::SubTokenExpired.into());
            }

            SubTokens::<T>::mutate(asset_id, |opt| {
                if let Some(info) = opt {
                    info.active = false;
                }
            });

            Self::deposit_event(Event::SubTokenExpired { asset_id });

            Ok(())
        }

        fn expire_analysis_coin(coin_id: u32) -> DispatchResult {
            let info = AnalysisCoins::<T>::get(coin_id)
                .ok_or(Error::<T>::AnalysisCoinNotFound)?;

            AnalysisCoins::<T>::mutate(coin_id, |opt| {
                if let Some(info) = opt {
                    info.active = false;
                }
            });

            Self::deposit_event(Event::AnalysisCoinExpired { coin_id });

            T::Currency::unreserve(&info.creator, DATA_COIN_LOCK);
            Ok(())
        }

        fn run_ocws(_block_number: BlockNumberFor<T>) -> Result<(), &'static str> {
            let workers = Workers::<T>::get();
            if workers.is_empty() {
                return Ok(());
            }

            for worker in &workers {
                let assignments = WorkerAssignment::<T>::get(worker);
                if assignments.is_empty() {
                    continue;
                }

                for (chain, entity) in &assignments {
                    let movements: Vec<Movement> = match chain {
                        Chain::Solana => ocw_solana::process_solana_entity(chain, entity)?,
                        Chain::Tron => ocw_tron::process_tron_entity(chain, entity)?,
                        Chain::Link | Chain::Ethereum => ocw_ethereum::process_ethereum_entity(chain, entity)?,
                    };

                    for movement in movements {
                        let call = Call::<T>::submit_movement {
                            asset_id: 0,
                            movement,
                        };
                        let _ = sp_io::offchain::submit_transaction(call.encode());
                    }
                }
            }

            Self::dispatch_analysis_steps(_block_number)?;

            Ok(())
        }

        fn dispatch_analysis_steps(_block_number: BlockNumberFor<T>) -> Result<(), &'static str> {
            let interval = T::StepDispatchInterval::get();
            if TryInto::<u64>::try_into(_block_number).unwrap_or(0) % TryInto::<u64>::try_into(interval).unwrap_or(1) != 0 {
                return Ok(());
            }

            let current_id = NextAnalysisCoinId::<T>::get();
            for coin_id in 0..current_id {
                if let Some(info) = AnalysisCoins::<T>::get(coin_id) {
                    if !info.active { continue; }
                    if info.state != AnalysisState::Pending && info.state != AnalysisState::Solving {
                        continue;
                    }
                    if let Err(e) = Self::dispatch_pending_steps(coin_id) {
                        log::error!("CoCoX step dispatch error at coin {}: {:?}", coin_id, e);
                    }
                }
            }
            Ok(())
        }
    }

    pub trait WeightInfo {
        fn register_worker() -> Weight;
        fn create_subtoken() -> Weight;
        fn renew_subtoken() -> Weight;
        fn transfer_subtoken() -> Weight;
        fn submit_movement() -> Weight;
        fn mint_data_coin() -> Weight;
        fn append_rows() -> Weight;
        fn update_cell() -> Weight;
        fn mint_analysis_coin() -> Weight;
        fn submit_step() -> Weight;
    }

    impl WeightInfo for () {
        fn register_worker() -> Weight { Weight::from_parts(15_000_000, 0) }
        fn create_subtoken() -> Weight { Weight::from_parts(50_000_000, 0) }
        fn renew_subtoken() -> Weight { Weight::from_parts(15_000_000, 0) }
        fn transfer_subtoken() -> Weight { Weight::from_parts(15_000_000, 0) }
        fn submit_movement() -> Weight { Weight::from_parts(30_000_000, 0) }
        fn mint_data_coin() -> Weight { Weight::from_parts(100_000_000, 0) }
        fn append_rows() -> Weight { Weight::from_parts(80_000_000, 0) }
        fn update_cell() -> Weight { Weight::from_parts(20_000_000, 0) }
        fn mint_analysis_coin() -> Weight { Weight::from_parts(120_000_000, 0) }
        fn submit_step() -> Weight { Weight::from_parts(60_000_000, 0) }
    }
}
