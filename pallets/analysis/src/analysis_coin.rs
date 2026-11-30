use frame_support::pallet_prelude::*;
use frame_support::traits::ReservableCurrency;
use frame_system::pallet_prelude::*;
use sp_std::vec::Vec;
use sp_io::offchain;

use crate::pallet::*;
use crate::DATA_COIN_LOCK;
use crate::ChainEntity;
use crate::DataCoinRef;
use crate::ComputeStep;
use crate::StepInput;
use crate::StepType;
use crate::StepResult;
use crate::AnalysisState;

impl<T: Config> Pallet<T> {
    pub fn do_mint_analysis_coin(
        who: T::AccountId,
        r_script: Vec<u8>,
        input_data_coins: Vec<DataCoinRef>,
        input_chain_entities: Vec<ChainEntity>,
        steps: Vec<ComputeStep>,
        duration_blocks: BlockNumberFor<T>,
    ) -> DispatchResult {
        ensure!(
            r_script.len() <= T::MaxScriptLen::get() as usize,
            Error::<T>::MaxScriptLenReached
        );
        ensure!(
            input_data_coins.len() <= T::MaxInputs::get() as usize,
            Error::<T>::MaxInputsReached
        );
        ensure!(
            steps.len() <= T::MaxSteps::get() as usize,
            Error::<T>::MaxMovementsReached
        );
        ensure!(!steps.is_empty(), Error::<T>::InvalidStepType);

        for dc_ref in &input_data_coins {
            DataCoins::<T>::get(dc_ref.coin_id)
                .ok_or(Error::<T>::DataCoinNotFound)?;
        }

        validate_step_dag::<T>(&steps)?;

        T::Currency::reserve(&who, DATA_COIN_LOCK)
            .map_err(|_| Error::<T>::InsufficientFunds)?;

        let coin_id = NextAnalysisCoinId::<T>::get();
        let next_id = coin_id.checked_add(1).ok_or(Error::<T>::MaxEntitiesReached)?;
        NextAnalysisCoinId::<T>::put(next_id);

        let current_block = frame_system::Pallet::<T>::block_number();
        let expires = current_block + duration_blocks;

        let info = AnalysisCoinInfoOf {
            creator: who.clone(),
            r_script,
            input_data_coins,
            input_chain_entities,
            steps,
            state: AnalysisState::Pending,
            created_at: current_block,
            expires_at: expires,
            active: true,
        };
        let step_count = info.steps.len() as u16;
        AnalysisCoins::<T>::insert(coin_id, info);

        Self::deposit_event(Event::AnalysisCoinCreated {
            coin_id,
            creator: who,
            steps: step_count,
        });

        Ok(())
    }

    pub fn do_submit_step(
        coin_id: u32,
        step_id: u16,
        result: Vec<u8>,
    ) -> DispatchResult {
        let mut info = AnalysisCoins::<T>::get(coin_id)
            .ok_or(Error::<T>::AnalysisCoinNotFound)?;
        ensure!(info.active, Error::<T>::AnalysisCoinExpired);

        let current_block = frame_system::Pallet::<T>::block_number();
        ensure!(current_block <= info.expires_at, Error::<T>::AnalysisCoinExpired);

        ensure!(
            !StepResults::<T>::contains_key(coin_id, step_id),
            Error::<T>::StepAlreadySolved
        );

        ensure!(
            info.state == AnalysisState::Pending || info.state == AnalysisState::Solving,
            Error::<T>::AnalysisCoinNotPending
        );

        let step = info.steps.iter().find(|s| s.step_id == step_id)
            .ok_or(Error::<T>::StepNotFound)?;

        for input in &step.inputs {
            if let StepInput::PriorStep(dep_step_id) = input {
                ensure!(
                    StepResults::<T>::contains_key(coin_id, *dep_step_id),
                    Error::<T>::StepDependenciesNotMet
                );
            }
        }

        let result_record = StepResult {
            result_bytes: result.clone(),
            submitted_by: Vec::new(),
            submitted_at: TryInto::<u64>::try_into(current_block).unwrap_or(0),
        };
        StepResults::<T>::insert(coin_id, step_id, result_record);

        let new_state = if info.steps.iter().all(|s| {
            StepResults::<T>::contains_key(coin_id, s.step_id)
        }) {
            AnalysisState::Solved
        } else if info.state == AnalysisState::Pending {
            AnalysisState::Solving
        } else {
            info.state.clone()
        };

        info.state = new_state.clone();
        AnalysisCoins::<T>::insert(coin_id, info);

        Self::deposit_event(Event::StepSubmitted {
            coin_id,
            step_id,
            submitted_by: result,
        });

        if new_state == AnalysisState::Solved {
            Self::deposit_event(Event::AnalysisCoinSolved { coin_id });
        }

        Ok(())
    }

    pub fn dispatch_pending_steps(coin_id: u32) -> Result<(), &'static str> {
        let info = AnalysisCoins::<T>::get(coin_id)
            .ok_or(Error::<T>::AnalysisCoinNotFound)?;

        for step in &info.steps {
            if StepResults::<T>::contains_key(coin_id, step.step_id) {
                continue;
            }

            let deps_met = step.inputs.iter().all(|input| match input {
                StepInput::PriorStep(dep_id) => {
                    StepResults::<T>::contains_key(coin_id, *dep_id)
                }
                StepInput::DataCoinColumn(dc_id, _) => {
                    DataCoins::<T>::get(*dc_id).is_some()
                }
                StepInput::Constant(_) => true,
            });

            if !deps_met {
                continue;
            }

            let result = match &step.step_type {
                StepType::DataFetch(query) => {
                    crate::sql::execute_query::<T>(query)?
                }
                StepType::NativeFunction(function) => {
                    crate::native_r::execute_native::<T>(function, coin_id, step)?
                }
            };

            let call = Call::<T>::submit_step {
                coin_id,
                step_id: step.step_id,
                result,
            };
            let _ = offchain::submit_transaction(call.encode());
        }

        Ok(())
    }
}

fn validate_step_dag<T: Config>(steps: &[ComputeStep]) -> DispatchResult {
    let num_steps = steps.len() as u16;
    for step in steps {
        ensure!(step.step_id < num_steps, Error::<T>::InvalidStepType);
        for input in &step.inputs {
            if let StepInput::PriorStep(dep) = input {
                ensure!(*dep < step.step_id, Error::<T>::StepDependenciesNotMet);
            }
        }
    }

    let mut seen = Vec::new();
    for step in steps {
        ensure!(!seen.contains(&step.step_id), Error::<T>::DuplicateStepSubmission);
        seen.push(step.step_id);
    }

    Ok(())
}
