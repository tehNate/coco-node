use crate::types::*;
use sp_std::prelude::*;

const SOLANA_RPC: &str = "https://api.mainnet-beta.solana.com";

pub fn process_solana_entity(_chain: &Chain, entity: &EntityId) -> Result<Vec<Movement>, &'static str> {
    let sigs = fetch_signatures(entity)?;
    let mut movements = Vec::new();
    for sig in sigs.iter().take(5) {
        if let Ok(tx) = fetch_transaction(sig) {
            movements.push(build_movement(sig, &tx, MovementLevel::Level1));
        }
    }
    Ok(movements)
}

fn fetch_signatures(entity: &EntityId) -> Result<Vec<Vec<u8>>, &'static str> {
    let hex = hex_encode(entity);
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"getSignaturesForAddress\",\"params\":[\"");
    body.extend_from_slice(&hex);
    body.extend_from_slice(b"\",{\"limit\":10}]}");

    let resp = http_post(SOLANA_RPC, &body)?;
    let s = core::str::from_utf8(&resp).map_err(|_| "utf8")?;
    let json: serde_json::Value = serde_json::from_str(s).map_err(|_| "json")?;

    let mut sigs = Vec::new();
    if let Some(arr) = json["result"].as_array() {
        for e in arr {
            if let Some(sig) = e["signature"].as_str() {
                sigs.push(sig.as_bytes().to_vec());
            }
        }
    }
    Ok(sigs)
}

fn fetch_transaction(sig: &[u8]) -> Result<serde_json::Value, &'static str> {
    let s = core::str::from_utf8(sig).map_err(|_| "sig")?;
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"getTransaction\",\"params\":[\"");
    body.extend_from_slice(s.as_bytes());
    body.extend_from_slice(b"\",{\"encoding\":\"jsonParsed\",\"maxSupportedTransactionVersion\":0}]}");

    let resp = http_post(SOLANA_RPC, &body)?;
    let rs = core::str::from_utf8(&resp).map_err(|_| "utf8")?;
    serde_json::from_str(rs).map_err(|_| "json")
}

fn build_movement(sig: &[u8], tx: &serde_json::Value, level: MovementLevel) -> Movement {
    let keys = tx["result"]["transaction"]["message"]["accountKeys"].as_array();
    let from = keys.and_then(|k| k.get(0)).and_then(|k| k["pubkey"].as_str()).unwrap_or("").as_bytes().to_vec();
    let to = keys.and_then(|k| k.get(1)).and_then(|k| k["pubkey"].as_str()).unwrap_or("").as_bytes().to_vec();

    let pre = tx["result"]["meta"]["preTokenBalances"].as_array();
    let post = tx["result"]["meta"]["postTokenBalances"].as_array();
    let mut amount = Vec::new();
    if let (Some(pre), Some(post)) = (pre, post) {
        for (pe, po) in pre.iter().zip(post.iter()) {
            let pa = pe["uiTokenAmount"]["amount"].as_str().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
            let oa = po["uiTokenAmount"]["amount"].as_str().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
            amount = float_to_bytes((oa - pa).abs());
        }
    }

    Movement { level, tx_hash: sig.to_vec(), from_address: from, to_address: to, amount,
        block_timestamp: tx["result"]["blockTime"].as_u64().unwrap_or(0),
        raw_data: serde_json::to_vec(tx).unwrap_or_default() }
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

fn hex_encode(bytes: &[u8]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize]);
        out.push(HEX[(b & 0x0f) as usize]);
    }
    out
}

fn float_to_bytes(f: f64) -> Vec<u8> {
    if f == 0.0 { return vec![b'0']; }
    let int = f as u64;
    let mut buf = [0u8; 32];
    let mut i = 30;
    let mut n = int;
    if n == 0 { buf[i] = b'0'; i = i.wrapping_sub(1); }
    while n > 0 && i < 32 {
        buf[i] = HEX[n as usize % 10];
        n /= 10;
        i = i.wrapping_sub(1);
    }
    buf[(i.wrapping_add(1))..31].to_vec()
}

const HEX: &[u8; 16] = b"0123456789abcdef";
