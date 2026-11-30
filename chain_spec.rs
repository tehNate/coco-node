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
        shielded_coin: coco_substrate_runtime::ShieldedCoinConfig {
            initial_denominations: vec![
                1_000_000_000_000u128,
                10_000_000_000_000u128,
                100_000_000_000_000u128,
                1_000_000_000_000_000u128,
            ],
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
        shielded_coin: coco_substrate_runtime::ShieldedCoinConfig {
            initial_denominations: vec![
                1_000_000_000_000u128,
                10_000_000_000_000u128,
                100_000_000_000_000u128,
            ],
        },
        ..Default::default()
    };
    serde_json::to_value(config).expect("GenesisConfig serialization should work; qed")
}
