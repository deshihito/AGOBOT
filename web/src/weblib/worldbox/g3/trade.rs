//! 原本 lib/worldbox/trade.ts の移植（P2P 直接取引の純粋ロジック）。
//! セッションは JSON 値として扱う。

use serde_json::{json, Map, Value};

use super::items::item_by_id_str;
use super::profile::{add_item, remove_item, STACK_MAX};
use super::util::{js_slice, rand_f64};

pub const WORLDBOX_TRADE_NAMESPACE: &str = "worldbox_trade";
pub const TRADE_TTL_MS: i64 = 5 * 60 * 1000;
pub const TRADE_RANGE: f64 = 7.0;
pub const TRADE_MAX_DISTINCT_ITEMS: usize = 10;
pub const TRADE_MAX_COINS: i64 = 1_000_000;

/// TRADE_ID_RE = /^[A-Za-z0-9-]{8,48}$/
pub fn trade_id_valid(id: &str) -> bool {
    (8..=48).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn base36(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    while n > 0 {
        out.push(digits[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// 原本 makeTradeId。
pub fn make_trade_id(now: i64, rand_suffix: Option<&str>) -> String {
    let suffix = match rand_suffix {
        Some(s) if (4..=16).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric()) => {
            s.to_string()
        }
        _ => {
            let v = (rand_f64() * 0xffff_ffffu64 as f64).floor() as u64;
            let mut s = base36(v);
            while s.len() < 4 {
                s.insert(0, '0');
            }
            s
        }
    };
    format!("tr-{}-{}", base36(now.max(0) as u64), suffix)
}

pub fn empty_offer() -> Value {
    json!({ "items": {}, "coins": 0 })
}

/// 提示内容を正規化する。不正なら None。
pub fn normalize_trade_offer(raw: &Value) -> Option<Value> {
    let v = raw.as_object()?;
    let coins_raw = v.get("coins").cloned().unwrap_or(json!(0));
    let coins = coins_raw.as_f64()?;
    if coins.fract() != 0.0 || coins < 0.0 || coins > TRADE_MAX_COINS as f64 {
        return None;
    }
    let mut items = Map::new();
    if let Some(items_raw) = v.get("items") {
        let obj = items_raw.as_object()?;
        for (id, count) in obj {
            item_by_id_str(id)?;
            let c = count.as_f64()?;
            if c.fract() != 0.0 || c < 0.0 || c > STACK_MAX as f64 {
                return None;
            }
            if c > 0.0 {
                if items.len() >= TRADE_MAX_DISTINCT_ITEMS {
                    return None;
                }
                items.insert(id.clone(), json!(c as i64));
            }
        }
    }
    Some(json!({ "items": items, "coins": coins as i64 }))
}

fn party(owner_key: &str, id: &str, name: &str) -> Value {
    json!({
        "ownerKey": owner_key, "id": id, "name": name,
        "offer": empty_offer(), "ready": false, "confirmed": false,
    })
}

pub fn create_trade_session(
    id: &str,
    space: &str,
    a: (&str, &str, &str),
    b: (&str, &str, &str),
    now: i64,
) -> Value {
    json!({
        "id": id, "status": "pending", "space": space,
        "a": party(a.0, a.1, a.2), "b": party(b.0, b.1, b.2),
        "createdAt": now, "updatedAt": now,
    })
}

pub fn is_trade_expired(session: &Value, now: i64) -> bool {
    let status = session.get("status").and_then(|v| v.as_str()).unwrap_or("");
    if status != "pending" && status != "open" {
        return false;
    }
    let updated = session
        .get("updatedAt")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    now - updated > TRADE_TTL_MS
}

pub fn side_of_trade(session: &Value, owner_key: &str) -> Option<&'static str> {
    if session
        .get("a")
        .and_then(|p| p.get("ownerKey"))
        .and_then(|v| v.as_str())
        == Some(owner_key)
    {
        return Some("a");
    }
    if session
        .get("b")
        .and_then(|p| p.get("ownerKey"))
        .and_then(|v| v.as_str())
        == Some(owner_key)
    {
        return Some("b");
    }
    None
}

fn with_party(session: &Value, side: &str, party: Value) -> Value {
    let mut out = session.clone();
    if let Some(obj) = out.as_object_mut() {
        obj.insert(side.to_string(), party);
    }
    out
}

fn set_updated(session: &Value, now: i64) -> Value {
    let mut out = session.clone();
    if let Some(obj) = out.as_object_mut() {
        obj.insert("updatedAt".to_string(), json!(now));
    }
    out
}

/// 提示を更新する（両者の ready/confirmed を解除）。
pub fn set_trade_offer(
    session: &Value,
    actor_key: &str,
    offer: &Value,
    now: i64,
) -> Result<Value, &'static str> {
    if session.get("status").and_then(|v| v.as_str()) != Some("open") {
        return Err("not_open");
    }
    let side = side_of_trade(session, actor_key).ok_or("not_participant")?;
    let mut next = session.clone();
    for s in ["a", "b"] {
        let mut p = session.get(s).cloned().unwrap_or(Value::Null);
        if let Some(obj) = p.as_object_mut() {
            if s == side {
                obj.insert("offer".to_string(), offer.clone());
            }
            obj.insert("ready".to_string(), json!(false));
            obj.insert("confirmed".to_string(), json!(false));
        }
        next = with_party(&next, s, p);
    }
    Ok(set_updated(&next, now))
}

/// 準備状態を切り替える。
pub fn set_trade_ready(
    session: &Value,
    actor_key: &str,
    ready: bool,
    now: i64,
) -> Result<Value, &'static str> {
    if session.get("status").and_then(|v| v.as_str()) != Some("open") {
        return Err("not_open");
    }
    let side = side_of_trade(session, actor_key).ok_or("not_participant")?;
    let mut next = session.clone();
    for s in ["a", "b"] {
        let mut p = session.get(s).cloned().unwrap_or(Value::Null);
        if let Some(obj) = p.as_object_mut() {
            if s == side {
                obj.insert("ready".to_string(), json!(ready));
            }
            if !ready {
                obj.insert("confirmed".to_string(), json!(false));
            }
        }
        next = with_party(&next, s, p);
    }
    Ok(set_updated(&next, now))
}

/// 最終確認を踏む。
pub fn confirm_trade(session: &Value, actor_key: &str, now: i64) -> Result<Value, &'static str> {
    if session.get("status").and_then(|v| v.as_str()) != Some("open") {
        return Err("not_open");
    }
    let side = side_of_trade(session, actor_key).ok_or("not_participant")?;
    let ready_a = session
        .get("a")
        .and_then(|p| p.get("ready"))
        .and_then(|v| v.as_bool())
        == Some(true);
    let ready_b = session
        .get("b")
        .and_then(|p| p.get("ready"))
        .and_then(|v| v.as_bool())
        == Some(true);
    if !ready_a || !ready_b {
        return Err("not_ready");
    }
    let mut p = session.get(side).cloned().unwrap_or(Value::Null);
    if let Some(obj) = p.as_object_mut() {
        obj.insert("confirmed".to_string(), json!(true));
    }
    Ok(set_updated(&with_party(session, side, p), now))
}

/// 双方のコイン提示の差額。戻り値: (from 側 "a"/"b", amount)。
pub fn net_coin_transfer(session: &Value) -> Option<(&'static str, i64)> {
    let ca = session
        .get("a")
        .and_then(|p| p.get("offer"))
        .and_then(|o| o.get("coins"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let cb = session
        .get("b")
        .and_then(|p| p.get("offer"))
        .and_then(|o| o.get("coins"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let diff = ca - cb;
    if diff > 0 {
        Some(("a", diff))
    } else if diff < 0 {
        Some(("b", -diff))
    } else {
        None
    }
}

/// 両者のインベントリから提示アイテムを検証して交換する。
pub fn swap_trade_items(
    a_profile: &Value,
    b_profile: &Value,
    a_items: &Map<String, Value>,
    b_items: &Map<String, Value>,
) -> Result<(Value, Value), &'static str> {
    let mut next_a = a_profile.clone();
    for (id, count) in a_items {
        let count = count.as_i64().unwrap_or(0);
        if item_by_id_str(id).is_none() || count <= 0 {
            continue;
        }
        next_a = remove_item(&next_a, id, count).ok_or("a")?;
    }
    let mut next_b = b_profile.clone();
    for (id, count) in b_items {
        let count = count.as_i64().unwrap_or(0);
        if item_by_id_str(id).is_none() || count <= 0 {
            continue;
        }
        next_b = remove_item(&next_b, id, count).ok_or("b")?;
    }
    for (id, count) in b_items {
        let count = count.as_i64().unwrap_or(0);
        if count > 0 {
            next_a = add_item(&next_a, id, count);
        }
    }
    for (id, count) in a_items {
        let count = count.as_i64().unwrap_or(0);
        if count > 0 {
            next_b = add_item(&next_b, id, count);
        }
    }
    Ok((next_a, next_b))
}

fn party_summary(party: &Value) -> Value {
    json!({
        "id": party.get("id").cloned().unwrap_or(Value::Null),
        "name": party.get("name").cloned().unwrap_or(Value::Null),
        "offer": party.get("offer").cloned().unwrap_or_else(empty_offer),
        "ready": party.get("ready").cloned().unwrap_or(json!(false)),
        "confirmed": party.get("confirmed").cloned().unwrap_or(json!(false)),
    })
}

/// クライアント向けビュー（相手の ownerKey は含めない）。
pub fn to_trade_client_view(session: &Value, owner_key: &str) -> Option<Value> {
    let side = side_of_trade(session, owner_key)?;
    let (self_party, partner) = if side == "a" {
        (session.get("a")?, session.get("b")?)
    } else {
        (session.get("b")?, session.get("a")?)
    };
    Some(json!({
        "id": session.get("id").cloned().unwrap_or(Value::Null),
        "status": session.get("status").cloned().unwrap_or(Value::Null),
        "space": session.get("space").cloned().unwrap_or(Value::Null),
        "selfSide": side,
        "self": party_summary(self_party),
        "partner": party_summary(partner),
        "createdAt": session.get("createdAt").cloned().unwrap_or(Value::Null),
        "updatedAt": session.get("updatedAt").cloned().unwrap_or(Value::Null),
    }))
}

fn parse_trade_party(raw: &Value) -> Option<Value> {
    let v = raw.as_object()?;
    let owner_key = v.get("ownerKey").and_then(|x| x.as_str())?;
    if owner_key.is_empty() {
        return None;
    }
    let id = v.get("id").and_then(|x| x.as_str())?;
    if id.is_empty() {
        return None;
    }
    let name = v
        .get("name")
        .and_then(|x| x.as_str())
        .map(|s| js_slice(s, 40))
        .unwrap_or_default();
    let offer = match v.get("offer") {
        Some(o) => normalize_trade_offer(o)?,
        None => empty_offer(),
    };
    Some(json!({
        "ownerKey": js_slice(owner_key, 64),
        "id": js_slice(id, 32),
        "name": name,
        "offer": offer,
        "ready": v.get("ready").and_then(|x| x.as_bool()) == Some(true),
        "confirmed": v.get("confirmed").and_then(|x| x.as_bool()) == Some(true),
    }))
}

/// 保存値を取引セッションへ戻す。
pub fn parse_trade_session(raw: &Value) -> Option<Value> {
    let value: Value = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let o = value.as_object()?;
    let id = o.get("id").and_then(|x| x.as_str())?;
    if !trade_id_valid(id) {
        return None;
    }
    let status = o.get("status").and_then(|x| x.as_str())?;
    if !["pending", "open", "completed", "cancelled"].contains(&status) {
        return None;
    }
    let space = o.get("space").and_then(|x| x.as_str())?;
    if space.is_empty() {
        return None;
    }
    let a = parse_trade_party(o.get("a")?)?;
    let b = parse_trade_party(o.get("b")?)?;
    if a.get("ownerKey") == b.get("ownerKey") {
        return None;
    }
    let created = o.get("createdAt").and_then(|x| x.as_f64())?;
    let updated = o.get("updatedAt").and_then(|x| x.as_f64())?;
    if !created.is_finite() || !updated.is_finite() {
        return None;
    }
    Some(json!({
        "id": id, "status": status, "space": js_slice(space, 64),
        "a": a, "b": b,
        "createdAt": created.floor() as i64, "updatedAt": updated.floor() as i64,
    }))
}

pub fn serialize_trade_session(session: &Value) -> String {
    session.to_string()
}
