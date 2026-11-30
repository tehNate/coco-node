use crate::types::*;
use sp_std::prelude::*;

const TRON_RPC: &str = "https://api.trongrid.io";

pub fn process_tron_entity(_chain: &Chain, entity: &EntityId) -> Result<Vec<Movement>, &'static str> {
    let txns = fetch_tron_transactions(entity)?;
    let mut movements = Vec::new();
    for txn in txns.iter().take(5) {
        movements.push(build_movement(txn, MovementLevel::Level1));
    }
    Ok(movements)
}

fn fetch_tron_transactions(entity: &EntityId) -> Result<Vec<serde_json::Value>, &'static str> {
    let addr = core::str::from_utf8(entity).map_err(|_| "addr")?;
    let mut url: Vec<u8> = Vec::new();
    url.extend_from_slice(TRON_RPC.as_bytes());
    url.extend_from_slice(b"/v1/accounts/");
    url.extend_from_slice(addr.as_bytes());
    url.extend_from_slice(b"/transactions?only_to=false&limit=10");

    let resp = http_get(&url)?;
    let s = core::str::from_utf8(&resp).map_err(|_| "utf8")?;
    let json: serde_json::Value = serde_json::from_str(s).map_err(|_| "json")?;
    Ok(json["data"].as_array().unwrap_or(&vec![]).iter().cloned().collect())
}

fn build_movement(txn: &serde_json::Value, level: MovementLevel) -> Movement {
    let c = &txn["raw_data"]["contract"][0];
    let from = c["parameter"]["value"]["owner_address"].as_str().unwrap_or("").as_bytes().to_vec();
    let to = c["parameter"]["value"]["to_address"].as_str().unwrap_or("").as_bytes().to_vec();
    let amt = c["parameter"]["value"]["amount"].as_u64().unwrap_or(0);
    let tx = txn["txID"].as_str().unwrap_or("").as_bytes().to_vec();
    let ts = txn["block_timestamp"].as_u64().unwrap_or(0);

    Movement { level, tx_hash: tx, from_address: from, to_address: to,
        amount: u64_to_bytes(amt), block_timestamp: ts,
        raw_data: serde_json::to_vec(txn).unwrap_or_default() }
}

fn http_get(url: &[u8]) -> Result<Vec<u8>, &'static str> {
    let s = core::str::from_utf8(url).map_err(|_| "url")?;
    let d = sp_io::offchain::timestamp().add(sp_runtime::offchain::Duration::from_millis(5_000));
    let rid = sp_io::offchain::http_request_start("GET", s, &[]).map_err(|_| "http")?;
    sp_io::offchain::http_response_wait(&[rid], Some(d));
    let mut buf = [0u8; 16384];
    let n = sp_io::offchain::http_response_read_body(rid, &mut buf, Some(d)).map_err(|_| "read")?;
    Ok(buf[..n as usize].to_vec())
}

fn u64_to_bytes(n: u64) -> Vec<u8> {
    if n == 0 { return vec![b'0']; }
    let mut v = n;
    let mut buf = [0u8; 20];
    let mut i = 19;
    while v > 0 {
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
        i = i.wrapping_sub(1);
    }
    buf[(i.wrapping_add(1))..20].to_vec()
}
