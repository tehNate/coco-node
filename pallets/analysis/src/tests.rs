use crate::mock::*;
use crate::types::*;
use crate::pallet::*;
use frame_support::{assert_ok, assert_err, assert_noop, traits::fungible::Mutate};
use sp_std::vec::Vec;
use sp_std::vec;

fn fund(account: u64, amount: u128) {
    let _ = Balances::set_balance(&account, amount);
}

fn sample_schema() -> Vec<ColumnDef> {
    vec![
        ColumnDef { name: b"x".to_vec(), data_type: DataType::Float(0) },
        ColumnDef { name: b"y".to_vec(), data_type: DataType::Float(0) },
    ]
}

fn sample_row(x: i64, y: i64) -> Vec<DataValue> {
    vec![DataValue::Float(x, 0), DataValue::Float(y, 0)]
}

#[test]
fn register_worker_works() {
    new_test_ext().execute_with(|| {
        assert_ok!(CoCoXAnalysis::register_worker(RuntimeOrigin::signed(1)));
        let workers = CoCoXAnalysis::workers();
        assert_eq!(workers.len(), 1);
        assert_eq!(workers[0], 1);
    });
}

#[test]
fn create_subtoken_works() {
    new_test_ext().execute_with(|| {
        assert_ok!(CoCoXAnalysis::register_worker(RuntimeOrigin::signed(2)));
        let _ = Balances::set_balance(&1, 10_000_000_000_000);

        assert_ok!(CoCoXAnalysis::create_subtoken(
            RuntimeOrigin::signed(1),
            Chain::Solana,
            b"addr123".to_vec(),
            MovementLevel::Level1,
            500u64,
        ));

        let info = CoCoXAnalysis::subtokens(0).unwrap();
        assert_eq!(info.owner, 1);
        assert_eq!(info.chain, Chain::Solana);
        assert!(info.active);
    });
}

#[test]
fn submit_movement_unsigned_works() {
    new_test_ext().execute_with(|| {
        assert_ok!(CoCoXAnalysis::register_worker(RuntimeOrigin::signed(2)));
        let _ = Balances::set_balance(&1, 10_000_000_000_000);

        assert_ok!(CoCoXAnalysis::create_subtoken(
            RuntimeOrigin::signed(1),
            Chain::Solana,
            b"addr789".to_vec(),
            MovementLevel::Level1,
            500u64,
        ));

        let m = Movement {
            level: MovementLevel::Level1,
            tx_hash: b"tx_abc".to_vec(),
            from_address: b"from".to_vec(),
            to_address: b"to".to_vec(),
            amount: b"100".to_vec(),
            block_timestamp: 1000,
            raw_data: Vec::new(),
        };

        assert_ok!(CoCoXAnalysis::submit_movement(
            RuntimeOrigin::none(),
            0,
            m,
        ));

        let count = CoCoXAnalysis::movement_count(0);
        assert_eq!(count, 1);
    });
}

#[test]
fn collision_detection_works() {
    new_test_ext().execute_with(|| {
        assert_ok!(CoCoXAnalysis::register_worker(RuntimeOrigin::signed(2)));
        let _ = Balances::set_balance(&1, 100_000_000_000_000);

        assert_ok!(CoCoXAnalysis::create_subtoken(
            RuntimeOrigin::signed(1), Chain::Solana, b"a".to_vec(), MovementLevel::Level1, 500u64,
        ));
        assert_ok!(CoCoXAnalysis::create_subtoken(
            RuntimeOrigin::signed(1), Chain::Solana, b"b".to_vec(), MovementLevel::Level1, 500u64,
        ));

        let m = Movement {
            level: MovementLevel::Level1,
            tx_hash: b"shared_tx".to_vec(),
            from_address: b"a".to_vec(),
            to_address: b"b".to_vec(),
            amount: b"5000".to_vec(),
            block_timestamp: 2000,
            raw_data: Vec::new(),
        };

        assert_ok!(CoCoXAnalysis::submit_movement(RuntimeOrigin::none(), 0, m.clone()));
        assert_ok!(CoCoXAnalysis::submit_movement(RuntimeOrigin::none(), 1, m));

        let next = CoCoXAnalysis::next_collision_id();
        assert_eq!(next, 1);
    });
}

#[test]
fn mint_data_coin_works() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            sample_schema(),
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, vec![sample_row(1, 20), sample_row(2, 30)],
        ));

        let info = DataCoins::<Test>::get(0).unwrap();
        assert_eq!(info.creator, 1);
        assert_eq!(info.rows, 2);
        assert_eq!(info.mode, DataMode::ReadOnly);
        assert!(info.active);

        let chunk = Columns::<Test>::get((0, 0, 0)).unwrap();
        assert_eq!(chunk[0], DataValue::Float(1, 0));
        assert_eq!(chunk[1], DataValue::Float(2, 0));
    });
}

#[test]
fn mint_data_coin_schema_validation() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let bad_row = vec![DataValue::Int(5)];
        assert_err!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            sample_schema(),
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global,
            vec![bad_row],
        ), Error::<Test>::SchemaMismatch);
    });
}

#[test]
fn append_rows_works() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            sample_schema(),
            DataMode::AppendOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, vec![sample_row(1, 10)],
        ));

        assert_ok!(CoCoXAnalysis::append_rows(
            RuntimeOrigin::signed(1),
            0,
            vec![sample_row(2, 20), sample_row(3, 30)],
        ));

        let info = DataCoins::<Test>::get(0).unwrap();
        assert_eq!(info.rows, 3);

        let chunk = Columns::<Test>::get((0, 0, 0)).unwrap();
        assert_eq!(chunk.len(), 3);
        assert_eq!(chunk[2], DataValue::Float(3, 0));
    });
}

#[test]
fn append_rows_only_creator() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);
        fund(2, 100_000_000_000_000);

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            sample_schema(),
            DataMode::AppendOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, vec![sample_row(1, 10)],
        ));

        assert_noop!(
            CoCoXAnalysis::append_rows(RuntimeOrigin::signed(2), 0, vec![sample_row(2, 20)]),
            Error::<Test>::NotDataCoinCreator
        );
    });
}

#[test]
fn append_rows_read_only_rejected() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            sample_schema(),
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, vec![sample_row(1, 10)],
        ));

        assert_noop!(
            CoCoXAnalysis::append_rows(RuntimeOrigin::signed(1), 0, vec![sample_row(2, 20)]),
            Error::<Test>::NotAppendOnly
        );
    });
}

#[test]
fn update_cell_works() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            sample_schema(),
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, vec![sample_row(1, 10), sample_row(2, 20)],
        ));

        assert_ok!(CoCoXAnalysis::update_cell(
            RuntimeOrigin::signed(1),
            0, 1, 0,
            DataValue::Float(99, 0),
        ));

        let chunk = Columns::<Test>::get((0, 1, 0)).unwrap();
        assert_eq!(chunk[0], DataValue::Float(99, 0));
    });
}

#[test]
fn update_cell_row_bounds() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            sample_schema(),
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, vec![sample_row(1, 10)],
        ));

        assert_noop!(
            CoCoXAnalysis::update_cell(RuntimeOrigin::signed(1), 0, 0, 5, DataValue::Float(0, 0)),
            Error::<Test>::DataCoinNotFound
        );
    });
}

#[test]
fn deactivate_data_coin_works() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            sample_schema(),
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, vec![sample_row(1, 10)],
        ));

        assert_ok!(CoCoXAnalysis::deactivate_data_coin(RuntimeOrigin::signed(1), 0));

        let info = DataCoins::<Test>::get(0).unwrap();
        assert!(!info.active);
    });
}

#[test]
fn mint_analysis_coin_works() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            sample_schema(),
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, vec![sample_row(1, 10), sample_row(2, 20)],
        ));

        let steps = vec![
            ComputeStep {
                step_id: 0,
                step_type: StepType::DataFetch(b"* FROM coin[0]".to_vec()),
                inputs: vec![],
                output_type: OutputType::DataMatrix,
            },
            ComputeStep {
                step_id: 1,
                step_type: StepType::NativeFunction(NativeFn::LinearModel),
                inputs: vec![StepInput::PriorStep(0)],
                output_type: OutputType::Coefficients,
            },
        ];

        assert_ok!(CoCoXAnalysis::mint_analysis_coin(
            RuntimeOrigin::signed(1),
            b"lm(y ~ x)".to_vec(),
            vec![],
            vec![],
            steps,
            500u64,
        ));

        let info = AnalysisCoins::<Test>::get(0).unwrap();
        assert_eq!(info.creator, 1);
        assert_eq!(info.state, AnalysisState::Pending);
        assert_eq!(info.steps.len(), 2);
        assert!(info.active);
    });
}

#[test]
fn mint_analysis_coin_dag_validation() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let cyclic = vec![
            ComputeStep {
                step_id: 0,
                step_type: StepType::DataFetch(b"* FROM coin[0]".to_vec()),
                inputs: vec![StepInput::PriorStep(1)],
                output_type: OutputType::DataMatrix,
            },
            ComputeStep {
                step_id: 1,
                step_type: StepType::NativeFunction(NativeFn::TTest),
                inputs: vec![StepInput::PriorStep(0)],
                output_type: OutputType::TTestResult,
            },
        ];

        assert_noop!(
            CoCoXAnalysis::mint_analysis_coin(
                RuntimeOrigin::signed(1),
                b"bad".to_vec(),
                vec![],
                vec![],
                cyclic,
                500u64,
            ),
            Error::<Test>::StepDependenciesNotMet
        );
    });
}

#[test]
fn mint_analysis_coin_self_dep() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let self_dep = vec![
            ComputeStep {
                step_id: 0,
                step_type: StepType::DataFetch(b"* FROM coin[0]".to_vec()),
                inputs: vec![StepInput::PriorStep(0)],
                output_type: OutputType::DataMatrix,
            },
        ];

        assert_noop!(
            CoCoXAnalysis::mint_analysis_coin(
                RuntimeOrigin::signed(1),
                b"self".to_vec(),
                vec![],
                vec![],
                self_dep,
                500u64,
            ),
            Error::<Test>::StepDependenciesNotMet
        );
    });
}

#[test]
fn submit_step_works() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let steps = vec![
            ComputeStep {
                step_id: 0,
                step_type: StepType::DataFetch(b"* FROM coin[0]".to_vec()),
                inputs: vec![],
                output_type: OutputType::DataMatrix,
            },
        ];

        assert_ok!(CoCoXAnalysis::mint_analysis_coin(
            RuntimeOrigin::signed(1),
            b"test".to_vec(),
            vec![],
            vec![],
            steps,
            500u64,
        ));

        assert_ok!(CoCoXAnalysis::submit_step(
            RuntimeOrigin::signed(1),
            0, 0,
            b"result123".to_vec(),
        ));

        let info = AnalysisCoins::<Test>::get(0).unwrap();
        assert_eq!(info.state, AnalysisState::Solved);

        let result = StepResults::<Test>::get(0, 0).unwrap();
        assert_eq!(result.result_bytes, b"result123".to_vec());
    });
}

#[test]
fn submit_step_dep_not_met() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let steps = vec![
            ComputeStep {
                step_id: 0,
                step_type: StepType::DataFetch(b"* FROM coin[0]".to_vec()),
                inputs: vec![],
                output_type: OutputType::DataMatrix,
            },
            ComputeStep {
                step_id: 1,
                step_type: StepType::NativeFunction(NativeFn::TTest),
                inputs: vec![StepInput::PriorStep(0)],
                output_type: OutputType::TTestResult,
            },
        ];

        assert_ok!(CoCoXAnalysis::mint_analysis_coin(
            RuntimeOrigin::signed(1),
            b"test".to_vec(),
            vec![],
            vec![],
            steps,
            500u64,
        ));

        assert_noop!(
            CoCoXAnalysis::submit_step(RuntimeOrigin::signed(1), 0, 1, b"bad".to_vec()),
            Error::<Test>::StepDependenciesNotMet
        );
    });
}

#[test]
fn submit_step_duplicate() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let steps = vec![
            ComputeStep {
                step_id: 0,
                step_type: StepType::DataFetch(b"* FROM coin[0]".to_vec()),
                inputs: vec![],
                output_type: OutputType::DataMatrix,
            },
        ];

        assert_ok!(CoCoXAnalysis::mint_analysis_coin(
            RuntimeOrigin::signed(1),
            b"test".to_vec(),
            vec![],
            vec![],
            steps,
            500u64,
        ));

        assert_ok!(CoCoXAnalysis::submit_step(RuntimeOrigin::signed(1), 0, 0, b"r1".to_vec()));

        assert_noop!(
            CoCoXAnalysis::submit_step(RuntimeOrigin::signed(1), 0, 0, b"r2".to_vec()),
            Error::<Test>::StepAlreadySolved
        );
    });
}

#[test]
fn data_coin_chunking_large_append() {
    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let single_col = vec![
            ColumnDef { name: b"val".to_vec(), data_type: DataType::Int },
        ];

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            single_col,
            DataMode::AppendOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, vec![],
        ));

        let large_rows: Vec<Vec<DataValue>> = (0..2048u32).map(|i| {
            vec![DataValue::Int(i as i64)]
        }).collect();

        assert_ok!(CoCoXAnalysis::append_rows(
            RuntimeOrigin::signed(1),
            0,
            large_rows,
        ));

        let info = DataCoins::<Test>::get(0).unwrap();
        assert_eq!(info.rows, 2048);

        let c0 = Columns::<Test>::get((0, 0, 0)).unwrap();
        assert_eq!(c0.len(), 1024);
        let c1 = Columns::<Test>::get((0, 0, 1)).unwrap();
        assert_eq!(c1.len(), 1024);

        let cc = ColumnChunkCount::<Test>::get(0, 0);
        assert_eq!(cc, 2);

        assert_eq!(c1[0], DataValue::Int(1024));
        assert_eq!(c1[1023], DataValue::Int(2047));
    });
}

#[test]
fn lm_produces_expected_coefficients() {
    use crate::native_r;

    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let schema = vec![
            ColumnDef { name: b"x1".to_vec(), data_type: DataType::Float(0) },
            ColumnDef { name: b"y".to_vec(), data_type: DataType::Float(0) },
        ];

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            schema,
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global,
            vec![
                vec![DataValue::Float(1, 0), DataValue::Float(3, 0)],
                vec![DataValue::Float(2, 0), DataValue::Float(5, 0)],
                vec![DataValue::Float(3, 0), DataValue::Float(7, 0)],
                vec![DataValue::Float(4, 0), DataValue::Float(9, 0)],
                vec![DataValue::Float(5, 0), DataValue::Float(11, 0)],
            ],
        ));

        let step = ComputeStep {
            step_id: 0,
            step_type: StepType::NativeFunction(NativeFn::LinearModel),
            inputs: vec![
                StepInput::DataCoinColumn(0, 1),
                StepInput::DataCoinColumn(0, 0),
            ],
            output_type: OutputType::Coefficients,
        };

        let result = native_r::execute_native::<Test>(&NativeFn::LinearModel, 0, &step).unwrap();
        assert!(!result.is_empty());

        let k = u32::from_le_bytes(result[0..4].try_into().unwrap());
        let n = u32::from_le_bytes(result[4..8].try_into().unwrap());
        let r2_bytes = &result[8..16];
        let r2 = f64::from_le_bytes(r2_bytes.try_into().unwrap());

        assert_eq!(k, 2);
        assert_eq!(n, 5);
        assert!(r2 > 0.99);

        let coef0 = f64::from_le_bytes(result[16..24].try_into().unwrap());
        let coef1 = f64::from_le_bytes(result[24..32].try_into().unwrap());

        assert!((coef0 - 1.0).abs() < 0.01, "intercept should be ~1.0, got {}", coef0);
        assert!((coef1 - 2.0).abs() < 0.01, "slope should be ~2.0, got {}", coef1);
    });
}

#[test]
fn t_test_works() {
    use crate::native_r;

    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let schema = vec![
            ColumnDef { name: b"val".to_vec(), data_type: DataType::Float(0) },
        ];

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            schema,
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, (0..20).map(|i| vec![DataValue::Float(i + 10, 0)]).collect(),
        ));

        let step = ComputeStep {
            step_id: 0,
            step_type: StepType::NativeFunction(NativeFn::TTest),
            inputs: vec![StepInput::DataCoinColumn(0, 0)],
            output_type: OutputType::TTestResult,
        };

        let result = native_r::execute_native::<Test>(&NativeFn::TTest, 0, &step).unwrap();
        let _mean = f64::from_le_bytes(result[0..8].try_into().unwrap());
        let t = f64::from_le_bytes(result[8..16].try_into().unwrap());
        let p = f64::from_le_bytes(result[24..32].try_into().unwrap());

        assert!(t > 0.0);
        assert!(p < 0.001);
    });
}

#[test]
fn benford_works() {
    use crate::native_r;

    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let schema = vec![
            ColumnDef { name: b"val".to_vec(), data_type: DataType::Float(0) },
        ];

        let benford_data: Vec<i64> = vec![
            100, 200, 300, 400, 500, 600, 700, 800, 900,
            1000, 1000, 2000, 2000, 3000, 3000, 4000, 4000,
            5000, 5000, 6000, 6000, 7000, 7000, 8000, 8000,
            9000, 9000,
        ];
        let rows: Vec<Vec<DataValue>> = benford_data.iter()
            .map(|&v| vec![DataValue::Float(v, 0)]).collect();

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            schema,
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global,
            rows,
        ));

        let step = ComputeStep {
            step_id: 0,
            step_type: StepType::NativeFunction(NativeFn::Benford),
            inputs: vec![StepInput::DataCoinColumn(0, 0)],
            output_type: OutputType::BenfordResult,
        };

        let result = native_r::execute_native::<Test>(&NativeFn::Benford, 0, &step).unwrap();
        let chi_sq = f64::from_le_bytes(result[0..8].try_into().unwrap());
        let p = f64::from_le_bytes(result[8..16].try_into().unwrap());

        assert!(chi_sq > 0.0);
        assert!(p > 0.05, "benford data should fit well, got p={}", p);
    });
}

#[test]
fn correlation_works() {
    use crate::native_r;

    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let schema = vec![
            ColumnDef { name: b"a".to_vec(), data_type: DataType::Float(0) },
            ColumnDef { name: b"b".to_vec(), data_type: DataType::Float(0) },
        ];

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            schema,
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global,
            vec![
                vec![DataValue::Float(1, 0), DataValue::Float(2, 0)],
                vec![DataValue::Float(2, 0), DataValue::Float(4, 0)],
                vec![DataValue::Float(3, 0), DataValue::Float(6, 0)],
                vec![DataValue::Float(4, 0), DataValue::Float(8, 0)],
                vec![DataValue::Float(5, 0), DataValue::Float(10, 0)],
            ],
        ));

        let step = ComputeStep {
            step_id: 0,
            step_type: StepType::NativeFunction(NativeFn::Correlation),
            inputs: vec![
                StepInput::DataCoinColumn(0, 0),
                StepInput::DataCoinColumn(0, 1),
            ],
            output_type: OutputType::CorrelationResult,
        };

        let result = native_r::execute_native::<Test>(&NativeFn::Correlation, 0, &step).unwrap();
        let r = f64::from_le_bytes(result[0..8].try_into().unwrap());
        assert!((r - 1.0).abs() < 0.001, "expect r~1.0, got {}", r);
    });
}

#[test]
fn sql_select_all_works() {
    use crate::sql;

    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            sample_schema(),
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global, vec![sample_row(1, 10), sample_row(2, 20)],
        ));

        let result = sql::execute_query::<Test>(b"SELECT * FROM coin[0]").unwrap();
        assert!(!result.is_empty());
        let row_count = u32::from_le_bytes(result[0..4].try_into().unwrap());
        assert_eq!(row_count, 2);
    });
}

#[test]
fn sql_select_columns_works() {
    use crate::sql;

    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let schema = vec![
            ColumnDef { name: b"id".to_vec(), data_type: DataType::Int },
            ColumnDef { name: b"val".to_vec(), data_type: DataType::Float(0) },
        ];

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            schema,
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global,
            vec![
                vec![DataValue::Int(1), DataValue::Float(100, 0)],
                vec![DataValue::Int(2), DataValue::Float(200, 0)],
            ],
        ));

        let result = sql::execute_query::<Test>(b"SELECT val FROM coin[0]").unwrap();
        let row_count = u32::from_le_bytes(result[0..4].try_into().unwrap());
        let col_count = u32::from_le_bytes(result[4..8].try_into().unwrap());
        assert_eq!(row_count, 2);
        assert_eq!(col_count, 1);
    });
}

#[test]
fn chi_sq_works() {
    use crate::native_r;

    new_test_ext().execute_with(|| {
        fund(1, 100_000_000_000_000);

        let schema = vec![
            ColumnDef { name: b"obs".to_vec(), data_type: DataType::Float(0) },
            ColumnDef { name: b"exp".to_vec(), data_type: DataType::Float(0) },
        ];

        assert_ok!(CoCoXAnalysis::mint_data_coin(
            RuntimeOrigin::signed(1),
            schema,
            DataMode::ReadOnly,
            None, vec![], Category::Unknown, Frequency::Unknown, Geography::Global,
            vec![
                vec![DataValue::Float(50, 0), DataValue::Float(50, 0)],
                vec![DataValue::Float(50, 0), DataValue::Float(50, 0)],
            ],
        ));

        let step = ComputeStep {
            step_id: 0,
            step_type: StepType::NativeFunction(NativeFn::ChiSq),
            inputs: vec![
                StepInput::DataCoinColumn(0, 0),
                StepInput::DataCoinColumn(0, 1),
            ],
            output_type: OutputType::ChiSqResult,
        };

        let result = native_r::execute_native::<Test>(&NativeFn::ChiSq, 0, &step).unwrap();
        let chi = f64::from_le_bytes(result[0..8].try_into().unwrap());
        let p = f64::from_le_bytes(result[16..24].try_into().unwrap());
        assert!(chi < 0.01, "expect χ²~0, got {}", chi);
        assert!(p > 0.9, "expect p~1, got {}", p);
    });
}
