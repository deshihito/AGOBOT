//! 原本 lib/worldbox/market.ts の移植（取引所の純粋ロジック）。

use serde_json::{json, Map, Value};

pub const WORLDBOX_MARKET_NAMESPACE: &str = "worldbox_market";
pub const MARKET_SNAPSHOT_KEY: &str = "snapshot";
pub const MARKET_FEE_RATE: f64 = 0.01;

/// トークン量を 0.01 単位へ切り捨てる。
pub fn quantize_tokens(amount: f64) -> f64 {
    (amount * 100.0).floor() / 100.0
}

/// スナップショットの解釈。不正なら None。
pub fn parse_market_snapshot(raw: &Value) -> Option<Value> {
    let data = raw.as_object()?;
    let rate = data.get("rate").and_then(|v| v.as_f64())?;
    if !rate.is_finite() || rate <= 0.0 {
        return None;
    }
    let mut history = Vec::new();
    if let Some(arr) = data.get("history").and_then(|v| v.as_array()) {
        for entry in arr {
            let Some(e) = entry.as_object() else { continue };
            if let Some(r) = e
                .get("rate")
                .and_then(|v| v.as_f64())
                .filter(|n| n.is_finite())
            {
                history.push(json!({
                    "t": e.get("t").and_then(|v| v.as_str()).unwrap_or(""),
                    "rate": super::profile::js_num(r),
                }));
            }
        }
    }
    let mut balances = Map::new();
    if let Some(obj) = data.get("balances").and_then(|v| v.as_object()) {
        for (user_id, amount) in obj {
            if let Some(n) = amount.as_f64().filter(|n| n.is_finite()) {
                balances.insert(user_id.clone(), super::profile::js_num(n));
            }
        }
    }
    Some(json!({
        "rate": super::profile::js_num(rate),
        "history": history,
        "halted": data.get("halted").and_then(|v| v.as_bool()) == Some(true),
        "haltReason": data.get("haltReason").and_then(|v| v.as_str()).unwrap_or(""),
        "tradeCapAga": data.get("tradeCapAga").and_then(|v| v.as_f64()).filter(|n| n.is_finite()).unwrap_or(0.0),
        "balances": balances,
        "updatedAt": data.get("updatedAt").and_then(|v| v.as_str()).unwrap_or(""),
    }))
}

/// スナップショットから本人のトークン保有量を引く。
pub fn market_balance_of(snapshot: &Value, user_id: &str) -> f64 {
    snapshot
        .get("balances")
        .and_then(|b| b.get(user_id))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

/// 市場オプ記録の解釈（market-online の parseMarketOpRecord）。
pub fn parse_market_op_record(raw: &Value) -> Option<Value> {
    let data = raw.as_object()?;
    if data.get("id").and_then(|v| v.as_str()).is_none()
        || data.get("kind").and_then(|v| v.as_str()).is_none()
        || data.get("userId").and_then(|v| v.as_str()).is_none()
    {
        return None;
    }
    let status = data.get("status").and_then(|v| v.as_str())?;
    if !["pending", "processing", "done", "failed"].contains(&status) {
        return None;
    }
    Some(raw.clone())
}
