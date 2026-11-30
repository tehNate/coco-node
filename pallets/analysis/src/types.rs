use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use scale_info::TypeInfo;
use sp_std::vec::Vec;

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo, MaxEncodedLen)]
pub enum Chain {
    Solana,
    Tron,
    Link,
    Ethereum,
}

impl Chain {
    pub fn as_str(&self) -> &'static str {
        match self {
            Chain::Solana => "solana",
            Chain::Tron => "tron",
            Chain::Link => "link",
            Chain::Ethereum => "ethereum",
        }
    }
}

pub type EntityId = Vec<u8>;
pub type TxHash = Vec<u8>;

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo, MaxEncodedLen)]
pub enum MovementLevel {
    Level1,
    Level2,
    Level3,
}

impl Default for MovementLevel {
    fn default() -> Self {
        MovementLevel::Level1
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub struct Movement {
    pub level: MovementLevel,
    pub tx_hash: TxHash,
    pub from_address: Vec<u8>,
    pub to_address: Vec<u8>,
    pub amount: Vec<u8>,
    pub block_timestamp: u64,
    pub raw_data: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub struct CollisionRecord {
    pub id: u64,
    pub chain: Chain,
    pub tx_hash: TxHash,
    pub involved_subtokens: Vec<u32>,
    pub block_timestamp: u64,
}

#[derive(Clone, PartialEq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub enum DataValue {
    Float(i64, u8),
    Int(i64),
    Text(Vec<u8>),
    TimeStamp(u64),
    Bool(bool),
    Null,
}

impl DataValue {
    pub fn type_name(&self) -> &'static str {
        match self {
            DataValue::Float(_, _) => "Float",
            DataValue::Int(_) => "Int",
            DataValue::Text(_) => "Text",
            DataValue::TimeStamp(_) => "TimeStamp",
            DataValue::Bool(_) => "Bool",
            DataValue::Null => "Null",
        }
    }
}

impl Eq for DataValue {}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo, MaxEncodedLen)]
pub enum DataType {
    Float(u8),
    Int,
    Text,
    TimeStamp,
    Bool,
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub struct ColumnDef {
    pub name: Vec<u8>,
    pub data_type: DataType,
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub enum DataMode {
    ReadOnly,
    AppendOnly,
    Derived(Vec<u8>),
}

impl Default for DataMode {
    fn default() -> Self { DataMode::ReadOnly }
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo, MaxEncodedLen)]
pub enum Category {
    Unknown,
    InterestRates,
    Inflation,
    GDP,
    Employment,
    Housing,
    Trade,
    Equities,
    FX,
    Commodities,
    Crypto,
    DeFi,
    FiscalDebt,
    MoneySupply,
    YieldCurve,
    Volatility,
    Derivatives,
    Other,
}

impl Default for Category {
    fn default() -> Self { Category::Unknown }
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo, MaxEncodedLen)]
pub enum Frequency {
    Unknown,
    Daily,
    Weekly,
    Monthly,
    Quarterly,
    Annual,
    RealTime,
}

impl Default for Frequency {
    fn default() -> Self { Frequency::Unknown }
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo, MaxEncodedLen)]
pub enum Geography {
    Global,
    US,
    EU,
    Eurozone,
    UK,
    Japan,
    China,
    India,
    Canada,
    Australia,
    Korea,
    Singapore,
    Other,
}

impl Default for Geography {
    fn default() -> Self { Geography::Global }
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub enum DataSource {
    FredSeries(Vec<u8>),
    WorldBank(Vec<u8>),
    Bls(Vec<u8>),
    ChainMetric(Chain, Vec<u8>),
    CustomUrl(Vec<u8>),
    ExternalRef(Vec<u8>, Vec<u8>),
    Manual,
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub struct DataCoinRef {
    pub coin_id: u32,
    pub alias: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub enum StepType {
    DataFetch(Vec<u8>),
    NativeFunction(NativeFn),
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo, MaxEncodedLen)]
pub enum NativeFn {
    LinearModel,
    TTest,
    Correlation,
    ChiSq,
    Benford,
    Glm,
    Arima,
    Pca,
    Summary,
    Predict,
    SharpeRatio,
    VaRHistorical,
    VaRParametric,
    MaxDrawdown,
    Beta,
    SortinoRatio,
    CalmarRatio,
    Garch,
    Johansen,
    VarModel,
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub enum StepInput {
    DataCoinColumn(u32, u16),
    PriorStep(u16),
    Constant(DataValue),
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo, MaxEncodedLen)]
pub enum OutputType {
    Coefficients,
    TTestResult,
    CorrelationResult,
    ChiSqResult,
    BenfordResult,
    GlmResult,
    ArimaResult,
    PcaResult,
    SummaryText,
    PredictedValues,
    DataMatrix,
    GenericBytes,
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub struct ComputeStep {
    pub step_id: u16,
    pub step_type: StepType,
    pub inputs: Vec<StepInput>,
    pub output_type: OutputType,
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo, MaxEncodedLen)]
pub enum AnalysisState {
    Pending,
    Solving,
    Solved,
    Verified,
    Failed,
}

impl Default for AnalysisState {
    fn default() -> Self { AnalysisState::Pending }
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub struct StepResult {
    pub result_bytes: Vec<u8>,
    pub submitted_by: Vec<u8>,
    pub submitted_at: u64,
}

#[derive(Clone, PartialEq, Eq, Debug, Encode, Decode, DecodeWithMemTracking, TypeInfo)]
pub struct ChainEntity {
    pub chain: Chain,
    pub entity: EntityId,
}
