use crate::types::*;
use sp_std::prelude::*;

const ETH_RPC: &str = "https://eth.llamarpc.com";

pub fn process_ethereum_entity(_chain: &Chain, entity: &EntityId) -> Result<Vec<Movement>, &'static str> {
    let events = fetch_ethereum_events(entity)?;
    let mut movements = Vec::new();
    for event in events.iter().take(5) {
        let tx = event["transactionHash"].as_str().unwrap_or("").as_bytes().to_vec();
        if tx.is_empty() { continue; }
        let from = hex_decode(event["topics"][1].as_str().unwrap_or(""));
        let to = hex_decode(event["topics"][2].as_str().unwrap_or(""));
        let amount = hex_decode(event["data"].as_str().unwrap_or("0x0"));
        let bn = u64::from_str_radix(
            event["blockNumber"].as_str().unwrap_or("0x0").trim_start_matches("0x"), 16
        ).unwrap_or(0);

        movements.push(Movement {
            level: MovementLevel::Level1, tx_hash: tx, from_address: from, to_address: to,
            amount, block_timestamp: bn, raw_data: serde_json::to_vec(&event).unwrap_or_default(),
        });
    }
    Ok(movements)
}

fn fetch_ethereum_events(entity: &EntityId) -> Result<Vec<serde_json::Value>, &'static str> {
    let hex = hex_encode(entity);
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"eth_getLogs\",\"params\":[{\"fromBlock\":\"0x1\",\"toBlock\":\"latest\",\"topics\":[\"0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef\",null,\"0x");
    body.extend_from_slice(&hex);
    body.extend_from_slice(b"\"]}]}");

    let resp = http_post(ETH_RPC, &body)?;
    let s = core::str::from_utf8(&resp).map_err(|_| "utf8")?;
    let json: serde_json::Value = serde_json::from_str(s).map_err(|_| "json")?;
    Ok(json["result"].as_array().unwrap_or(&vec![]).iter().cloned().collect())
}

fn http_post(url: &str, body: &[u8]) -> Result<Vec<u8>, &'static str> {
    let d = sp_io::offchain::timestamp().add(sp_runtime::offchain::Duration::from_millis(5_000));
    let rid = sp_io::offchain::http_request_start("POST", url, &[]).map_err(|_| "http")?;
    sp_io::offchain::http_request_add_header(rid, "Content-Type", "application/json").map_err(|_| "hdr")?;
    sp_io::offchain::http_request_write_body(rid, body, Some(d)).map_err(|_| "write")?;
    sp_io::offchain::http_response_wait(&[rid], Some(d));
    let mut buf = [0u8; 16384];
    let n = sp_io::offchain::http_response_read_body(rid, &mut buf, Some(d)).map_err(|_| "read")?;
    Ok(buf[..n as usize].to_vec())
}

fn hex_decode(hex_str: &str) -> Vec<u8> {
    let h = hex_str.trim_start_matches("0x");
    (0..h.len()).step_by(2).filter_map(|i| u8::from_str_radix(&h[i..i+2], 16).ok()).collect()
}

fn hex_encode(bytes: &[u8]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for &b in bytes { out.push(HEX[(b >> 4) as usize]); out.push(HEX[(b & 0x0f) as usize]); }
    out
}
