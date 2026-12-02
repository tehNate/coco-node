use sc_service::ChainType;
use coco_substrate_runtime::{WASM_BINARY, RuntimeGenesisConfig};

pub type ChainSpec = sc_service::GenericChainSpec;

pub fn development_chain_spec() -> Result<ChainSpec, String> {
    let wasm = WASM_BINARY.ok_or_else(|| "WASM binary not available. Build the WASM runtime first.".to_string())?;
    Ok(ChainSpec::builder(wasm, None)
        .with_name("CoCo Development")
        .with_id("coco-dev")
        .with_chain_type(ChainType::Development)
        .with_genesis_config(development_genesis())
        .build())
}

pub fn local_chain_spec() -> Result<ChainSpec, String> {
    let wasm = WASM_BINARY.ok_or_else(|| "WASM binary not available.".to_string())?;
    Ok(ChainSpec::builder(wasm, None)
        .with_name("CoCo Local Testnet")
        .with_id("coco-local")
        .with_chain_type(ChainType::Local)
        .with_genesis_config(local_genesis())
        .build())
}

fn development_genesis() -> serde_json::Value {
    let config = RuntimeGenesisConfig {
        balances: coco_substrate_runtime::BalancesConfig {
            balances: vec![
                sp_keyring::Sr25519Keyring::Alice.to_account_id(),
                sp_keyring::Sr25519Keyring::Bob.to_account_id(),
                sp_keyring::Sr25519Keyring::Charlie.to_account_id(),
                sp_keyring::Sr25519Keyring::Dave.to_account_id(),
                sp_keyring::Sr25519Keyring::Eve.to_account_id(),
                sp_keyring::Sr25519Keyring::Ferdie.to_account_id(),
            ]
            .iter()
            .cloned()
            .map(|k| (k, 1u128 << 60))
            .collect(),
            ..Default::default()
        },
        aura: coco_substrate_runtime::AuraConfig {
            authorities: vec![sp_keyring::Sr25519Keyring::Alice.public().into()],
        },
        grandpa: coco_substrate_runtime::GrandpaConfig {
            authorities: vec![(sp_keyring::Ed25519Keyring::Alice.public().into(), 1)],
            ..Default::default()
        },
        sudo: coco_substrate_runtime::SudoConfig {
            key: Some(sp_keyring::Sr25519Keyring::Alice.to_account_id()),
        },
        ..Default::default()
    };
    serde_json::to_value(config).expect("GenesisConfig serialization should work; qed")
}

fn local_genesis() -> serde_json::Value {
    let config = RuntimeGenesisConfig {
        balances: coco_substrate_runtime::BalancesConfig {
            balances: sp_keyring::Sr25519Keyring::iter()
                .filter(|v| v != &sp_keyring::Sr25519Keyring::One && v != &sp_keyring::Sr25519Keyring::Two)
                .map(|v| (v.to_account_id(), 1u128 << 60))
                .collect(),
            ..Default::default()
        },
        aura: coco_substrate_runtime::AuraConfig {
            authorities: vec![
                sp_keyring::Sr25519Keyring::Alice.public().into(),
                sp_keyring::Sr25519Keyring::Bob.public().into(),
            ],
        },
        grandpa: coco_substrate_runtime::GrandpaConfig {
            authorities: vec![
                (sp_keyring::Ed25519Keyring::Alice.public().into(), 1),
                (sp_keyring::Ed25519Keyring::Bob.public().into(), 1),
            ],
            ..Default::default()
        },
        sudo: coco_substrate_runtime::SudoConfig {
            key: Some(sp_keyring::Sr25519Keyring::Alice.to_account_id()),
        },
        ..Default::default()
    };
    serde_json::to_value(config).expect("GenesisConfig serialization should work; qed")
}

/// HISTORICAL mainnet genesis builder — do NOT use for deployment.
///
/// The live chain uses the pinned JSON spec in
/// `coco-validator/chain-spec/mainnet-spec.json`; its genesis hash is
/// `0xb5fa1bef946096bd2cf814d3a284702583b248f4db8d8d1e13dc027239dd0e2f`.
/// This function is retained for tests/history. The Substrate development
/// keyring entries below are NOT live authority/sudo keys; production
/// authorities were rotated on chain. Changing them would change the genesis
/// and is not a valid mainnet operation.
pub fn mainnet_chain_spec() -> Result<ChainSpec, String> {
    let wasm = WASM_BINARY.ok_or_else(|| "WASM binary not available. Build the WASM runtime first.".to_string())?;
    Ok(ChainSpec::builder(wasm, None)
        .with_name("CoCo Mainnet")
        .with_id("coco-mainnet")
        .with_chain_type(ChainType::Live)
        .with_genesis_config(mainnet_genesis())
        .build())
}

/// Testnet chain spec — reduced supply, 3 validators with dev keys
pub fn testnet_chain_spec() -> Result<ChainSpec, String> {
    let wasm = WASM_BINARY.ok_or_else(|| "WASM binary not available.".to_string())?;
    Ok(ChainSpec::builder(wasm, None)
        .with_name("CoCo Testnet")
        .with_id("coco-testnet")
        .with_chain_type(ChainType::Live)
        .with_genesis_config(testnet_genesis())
        .build())
}

/// 1 COCO = 10^12 smallest units
const ONE_COCO: u128 = 1_000_000_000_000u128;

fn mainnet_genesis() -> serde_json::Value {
    use sp_keyring::Sr25519Keyring as K;
    use sp_keyring::Ed25519Keyring as EK;

    let config = RuntimeGenesisConfig {
        balances: coco_substrate_runtime::BalancesConfig {
            balances: vec![
                // Validator/operations accounts (minimal for staking)
                (K::Alice.to_account_id(), 1_000 * ONE_COCO),
                (K::Bob.to_account_id(), 1_000 * ONE_COCO),
                (K::Charlie.to_account_id(), 1_000 * ONE_COCO),
                // ICO Pool — 10,000,000 COCO
                (K::Dave.to_account_id(), 10_000_000 * ONE_COCO),
                // Treasury Reserve — 7,500,000 COCO
                (K::Eve.to_account_id(), 7_500_000 * ONE_COCO),
                // Team (2yr vesting) — 5,000,000 COCO
                (K::Ferdie.to_account_id(), 5_000_000 * ONE_COCO),
            ]
            .iter()
            .cloned()
            .collect(),
            ..Default::default()
        },
        aura: coco_substrate_runtime::AuraConfig {
            authorities: vec![
                // Historical test-shaped genesis entries. Live authorities
                // were rotated on chain; do not treat these as production keys.
                (K::Alice.public().into()),
                (K::Bob.public().into()),
                (K::Charlie.public().into()),
            ],
        },
        grandpa: coco_substrate_runtime::GrandpaConfig {
            authorities: vec![
                // Historical test-shaped genesis entries; see note above.
                (EK::Alice.public().into(), 1),
                (EK::Bob.public().into(), 1),
                (EK::Charlie.public().into(), 1),
            ],
            ..Default::default()
        },
        sudo: coco_substrate_runtime::SudoConfig {
            // Historical genesis value; live sudo is a production key.
            key: Some(K::Alice.to_account_id()),
        },
        ..Default::default()
    };
    serde_json::to_value(config).expect("GenesisConfig serialization should work; qed")
}

fn testnet_genesis() -> serde_json::Value {
    use sp_keyring::Sr25519Keyring as K;
    use sp_keyring::Ed25519Keyring as EK;

    let config = RuntimeGenesisConfig {
        balances: coco_substrate_runtime::BalancesConfig {
            balances: K::iter()
                .filter(|v| v != &K::One && v != &K::Two)
                .map(|v| (v.to_account_id(), 1_000_000 * ONE_COCO))
                .collect(),
            ..Default::default()
        },
        aura: coco_substrate_runtime::AuraConfig {
            authorities: vec![
                K::Alice.public().into(),
                K::Bob.public().into(),
                K::Charlie.public().into(),
            ],
        },
        grandpa: coco_substrate_runtime::GrandpaConfig {
            authorities: vec![
                (EK::Alice.public().into(), 1),
                (EK::Bob.public().into(), 1),
                (EK::Charlie.public().into(), 1),
            ],
            ..Default::default()
        },
        sudo: coco_substrate_runtime::SudoConfig {
            key: Some(K::Alice.to_account_id()),
        },
        ..Default::default()
    };
    serde_json::to_value(config).expect("GenesisConfig serialization should work; qed")
}
