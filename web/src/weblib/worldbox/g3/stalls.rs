//! 原本 lib/worldbox/stalls.ts の移植（屋台の出品状態）。

use serde_json::{json, Value};

use super::items::item_by_id_str;

pub const WORLDBOX_STALLS_NAMESPACE: &str = "worldbox_stalls";
pub const STALL_PRICE_MAX: i64 = 1_000_000;
pub const STALL_COUNT_MAX: i64 = 99;

fn valid_range(v: &Value, max: i64) -> Option<i64> {
    let n = v.as_f64()?;
    if !n.is_finite() {
        return None;
    }
    let n = n.floor() as i64;
    if (1..=max).contains(&n) {
        Some(n)
    } else {
        None
    }
}

pub fn valid_stall_price(v: &Value) -> Option<i64> {
    valid_range(v, STALL_PRICE_MAX)
}

pub fn valid_stall_count(v: &Value) -> Option<i64> {
    valid_range(v, STALL_COUNT_MAX)
}

/// 保存値を出品へ戻す。壊れていれば None。
pub fn parse_stall(raw: &Value) -> Option<Value> {
    let value: Value = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let v = value.as_object()?;
    let owner_key = v.get("ownerKey").and_then(|x| x.as_str())?;
    if owner_key.is_empty() {
        return None;
    }
    let item_id = v.get("itemId").and_then(|x| x.as_str())?;
    item_by_id_str(item_id)?;
    let price = valid_stall_price(v.get("price")?)?;
    let count = valid_stall_count(v.get("count")?)?;
    Some(json!({
        "ownerKey": owner_key, "itemId": item_id, "price": price, "count": count,
    }))
}

pub fn serialize_stall(state: &Value) -> String {
    state.to_string()
}

/// 1個売れた後の出品（売り切れたら None）。
pub fn stall_after_sale(state: &Value) -> Option<Value> {
    let count = state.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
    if count > 1 {
        let mut next = state.clone();
        if let Some(obj) = next.as_object_mut() {
            obj.insert("count".to_string(), json!(count - 1));
        }
        Some(next)
    } else {
        None
    }
}

/// 屋台アイテムかどうか。
pub fn is_stall_item(item_id: Option<&str>) -> bool {
    item_id == Some("market_stall")
}
