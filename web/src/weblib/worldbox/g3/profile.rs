//! 原本 lib/worldbox/profile.ts の移植。
//! プロフィールは JSON 値（serde_json::Value）として扱い、原本の
//! parseProfile / serializeProfile / インベントリ操作をそのまま再現する。

use serde_json::{json, Map, Value};

use super::items::item_by_id_str;
use super::util::{clamp_int, js_slice, strip_controls};

pub const HUNGER_MAX: f64 = 100.0;
pub const HP_MAX: f64 = 100.0;
pub const GUARD_HP_BONUS: f64 = 20.0;
pub const STARTING_COINS: i64 = 100;
pub const HOTBAR_SLOTS: usize = 5;
pub const STORAGE_SLOTS: usize = 10;
pub const STACK_MAX: i64 = 99;
pub const ENHANCE_MAX_LEVEL: i64 = 3;
pub const ENHANCE_BASE_COST: i64 = 150;

const MAX_SAFE: i64 = 9_007_199_254_740_991;
const ROLE_IDS: [&str; 7] = [
    "free",
    "blade",
    "guard",
    "scout",
    "miner",
    "medic",
    "teleporter",
];

pub const PROFILE_STAT_KEYS: [&str; 15] = [
    "chops",
    "mines",
    "harvests",
    "places",
    "fortifies",
    "crafts",
    "smelts",
    "cooks",
    "weaves",
    "enhances",
    "kills",
    "bossKills",
    "dungeons",
    "trades",
    "fishes",
];

/// 強化素材（道具 tier ごと）。原本 ENHANCE_MATERIALS。
pub fn enhance_material(tier: i64) -> (&'static str, i64) {
    match tier {
        2 => ("stone", 2),
        3 => ("iron_ingot", 1),
        4 => ("mithril", 1),
        _ => ("wood", 2),
    }
}

/// JS 数値の JSON 表現（整数値は整数として出す）。
pub fn js_num(n: f64) -> Value {
    if n.is_finite() && n.fract() == 0.0 && n.abs() <= MAX_SAFE as f64 {
        json!(n as i64)
    } else {
        serde_json::Number::from_f64(n)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

pub fn is_role_id(v: &Value) -> bool {
    v.as_str().is_some_and(|s| ROLE_IDS.contains(&s))
}

/// 役職込みの最大 HP。
pub fn max_hp_for(profile: &Value) -> f64 {
    HP_MAX
        + if profile.get("role").and_then(|v| v.as_str()) == Some("guard") {
            GUARD_HP_BONUS
        } else {
            0.0
        }
}

fn clamp_vital(v: &Value, min: f64, max: f64, fallback: f64) -> f64 {
    match v.as_f64().filter(|n| n.is_finite()) {
        Some(n) => (n.clamp(min, max) * 1000.0).round() / 1000.0,
        None => fallback,
    }
}

fn empty_slots(size: usize) -> Vec<Value> {
    vec![Value::Null; size]
}

/// 原本 DEFAULT_PROFILE。
pub fn default_profile() -> Value {
    json!({
        "role": "free", "rolePicked": false, "mastery": {}, "skillAt": {},
        "tauntUntil": 0, "reviveMark": null, "pendingTeleport": null, "lastDeath": null,
        "tentTier": 0, "enhance": {}, "toolHp": {}, "discoveredRecipes": [],
        "spawnProtectedUntil": 0, "coins": STARTING_COINS, "hunger": 100, "hp": 100,
        "status": [], "vitalAt": 0, "respawn": null, "restPoint": null,
        "lastDamageAt": 0, "deaths": 0, "items": {},
        "hotbar": empty_slots(HOTBAR_SLOTS), "storage": empty_slots(STORAGE_SLOTS),
        "stealActorAt": 0, "stealTargetAt": 0,
    })
}

fn parse_items(raw: Option<&Value>) -> Map<String, Value> {
    let mut items = Map::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (id, count) in obj {
            if item_by_id_str(id).is_none() {
                continue;
            }
            let n = clamp_int(count, 0, 9999, 0);
            if n > 0 {
                items.insert(id.clone(), json!(n));
            }
        }
    }
    items
}

fn parse_slot(raw: &Value) -> Value {
    let Some(obj) = raw.as_object() else {
        return Value::Null;
    };
    let Some(id) = obj.get("id").and_then(|v| v.as_str()) else {
        return Value::Null;
    };
    if item_by_id_str(id).is_none() {
        return Value::Null;
    }
    let n = clamp_int(obj.get("count").unwrap_or(&Value::Null), 1, STACK_MAX, 0);
    if n > 0 {
        json!({ "id": id, "count": n })
    } else {
        Value::Null
    }
}

/// 枠配列を読む。配列でなければ None（＝旧形式で移行が必要）。
fn parse_slots(raw: Option<&Value>, size: usize) -> Option<Vec<Value>> {
    let arr = raw?.as_array()?;
    let mut out = empty_slots(size);
    for (i, slot) in arr.iter().take(size).enumerate() {
        out[i] = parse_slot(slot);
    }
    Some(out)
}

fn slot_total(slots: &[Value], item_id: &str) -> i64 {
    slots
        .iter()
        .filter_map(|s| s.as_object())
        .filter(|o| o.get("id").and_then(|v| v.as_str()) == Some(item_id))
        .map(|o| o.get("count").and_then(|v| v.as_i64()).unwrap_or(0))
        .sum()
}

fn pour_into_slots(totals: &Map<String, Value>, hotbar: &mut [Value], storage: &mut [Value]) {
    let mut all: Vec<Value> = hotbar.iter().chain(storage.iter()).cloned().collect();
    for (id, total) in totals {
        let total = total.as_i64().unwrap_or(0);
        let mut remaining = total - (slot_total(hotbar, id) + slot_total(storage, id));
        for slot in all.iter_mut() {
            if remaining <= 0 {
                break;
            }
            if let Some(obj) = slot.as_object_mut() {
                if obj.get("id").and_then(|v| v.as_str()) == Some(id.as_str()) {
                    let count = obj.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
                    if count < STACK_MAX {
                        let add = (STACK_MAX - count).min(remaining);
                        obj.insert("count".to_string(), json!(count + add));
                        remaining -= add;
                    }
                }
            }
        }
        for slot in all.iter_mut() {
            if remaining <= 0 {
                break;
            }
            if slot.is_null() {
                let put = STACK_MAX.min(remaining);
                *slot = json!({ "id": id, "count": put });
                remaining -= put;
            }
        }
        for (i, slot) in all.iter().enumerate() {
            if i < hotbar.len() {
                hotbar[i] = slot.clone();
            } else {
                storage[i - hotbar.len()] = slot.clone();
            }
        }
    }
}

pub struct InvView {
    pub hotbar: Vec<Value>,
    pub storage: Vec<Value>,
    pub items: Map<String, Value>,
}

/// 原本 invOf: どんな形のプロフィールからでもインベントリを取り出す。
pub fn inv_of(profile: &Value) -> InvView {
    let mut items = parse_items(profile.get("items"));
    let hotbar_parsed = parse_slots(profile.get("hotbar"), HOTBAR_SLOTS);
    let storage_parsed = parse_slots(profile.get("storage"), STORAGE_SLOTS);
    let (mut hotbar, mut storage) = match (hotbar_parsed, storage_parsed) {
        (Some(h), Some(s)) => (h, s),
        _ => {
            let mut h = empty_slots(HOTBAR_SLOTS);
            let mut s = empty_slots(STORAGE_SLOTS);
            pour_into_slots(&items, &mut h, &mut s);
            (h, s)
        }
    };
    // 枠にあるのに集計に無い分は集計を枠に合わせて底上げする
    let ids: Vec<String> = hotbar
        .iter()
        .chain(storage.iter())
        .filter_map(|s| s.get("id").and_then(|v| v.as_str()).map(str::to_string))
        .collect();
    for id in ids {
        let slotted = slot_total(&hotbar, &id) + slot_total(&storage, &id);
        let cur = items.get(&id).and_then(|v| v.as_i64()).unwrap_or(0);
        if cur < slotted {
            items.insert(id, json!(slotted));
        }
    }
    // pour が書き戻した枠を保持する
    let _ = (&mut hotbar, &mut storage);
    InvView {
        hotbar,
        storage,
        items,
    }
}

fn with_inv(profile: &Value, inv: InvView) -> Value {
    let mut out = profile.as_object().cloned().unwrap_or_default();
    out.insert("items".to_string(), Value::Object(inv.items));
    out.insert("hotbar".to_string(), Value::Array(inv.hotbar));
    out.insert("storage".to_string(), Value::Array(inv.storage));
    Value::Object(out)
}

fn parse_status(raw: Option<&Value>) -> Value {
    let mut out = Vec::new();
    if let Some(arr) = raw.and_then(|v| v.as_array()) {
        for e in arr {
            let Some(obj) = e.as_object() else { continue };
            let kind = obj.get("kind").and_then(|v| v.as_str()).unwrap_or("");
            if !["poison", "warm", "alert"].contains(&kind) {
                continue;
            }
            let until = obj.get("until").and_then(|v| v.as_f64());
            match until {
                Some(u) if u.is_finite() && u > 0.0 => {
                    out.push(json!({ "kind": kind, "until": u.floor() as i64 }));
                }
                _ => continue,
            }
        }
    }
    Value::Array(out.into_iter().take(4).collect())
}

fn parse_vital_coord(v: Option<&Value>) -> Option<f64> {
    v.and_then(|v| v.as_f64())
        .filter(|n| n.is_finite())
        .map(|n| n.clamp(-1_000_000.0, 1_000_000.0))
}

fn parse_vital_space(v: Option<&Value>) -> Option<String> {
    let s = v.and_then(|v| v.as_str())?;
    if s.is_empty() {
        return None;
    }
    Some(js_slice(s, 64))
}

fn parse_point(raw: Option<&Value>) -> Value {
    let Some(obj) = raw.and_then(|v| v.as_object()) else {
        return Value::Null;
    };
    let (Some(x), Some(y)) = (
        obj.get("x").and_then(|v| v.as_f64()),
        obj.get("y").and_then(|v| v.as_f64()),
    ) else {
        return Value::Null;
    };
    if !x.is_finite() || !y.is_finite() {
        return Value::Null;
    }
    json!({
        "x": js_num(x.clamp(-1_000_000.0, 1_000_000.0)),
        "y": js_num(y.clamp(-1_000_000.0, 1_000_000.0)),
    })
}

pub fn parse_stats(raw: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if !PROFILE_STAT_KEYS.contains(&k.as_str()) {
                continue;
            }
            if let Some(n) = v.as_f64().filter(|n| n.is_finite() && *n > 0.0) {
                out.insert(k.clone(), json!((n.floor() as i64).min(1_000_000_000)));
            }
        }
    }
    out
}

pub fn parse_title(raw: Option<&Value>) -> String {
    let Some(s) = raw.and_then(|v| v.as_str()) else {
        return String::new();
    };
    js_slice(strip_controls(s).trim(), 12)
}

fn parse_mastery(raw: Option<&Value>) -> Value {
    let mut out = Map::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if !ROLE_IDS.contains(&k.as_str()) {
                continue;
            }
            if let Some(xp) = v
                .get("xp")
                .and_then(|x| x.as_f64())
                .filter(|n| n.is_finite() && *n > 0.0)
            {
                out.insert(k.clone(), json!({ "xp": xp.floor() as i64 }));
            }
        }
    }
    Value::Object(out)
}

fn parse_skill_at(raw: Option<&Value>) -> Value {
    let mut out = Map::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if let Some(n) = v.as_f64().filter(|n| n.is_finite() && *n > 0.0) {
                out.insert(k.clone(), json!(n.floor() as i64));
            }
        }
    }
    Value::Object(out)
}

fn parse_revive_mark(raw: Option<&Value>) -> Value {
    let Some(obj) = raw.and_then(|v| v.as_object()) else {
        return Value::Null;
    };
    let (Some(space), Some(at)) = (
        obj.get("space").and_then(|v| v.as_str()),
        obj.get("at").and_then(|v| v.as_f64()),
    ) else {
        return Value::Null;
    };
    if !at.is_finite() {
        return Value::Null;
    }
    json!({ "space": js_slice(space, 64), "at": at.floor() as i64 })
}

fn parse_pending_teleport(raw: Option<&Value>) -> Value {
    let Some(obj) = raw.and_then(|v| v.as_object()) else {
        return Value::Null;
    };
    let (Some(space), Some(x), Some(y)) = (
        obj.get("space").and_then(|v| v.as_str()),
        obj.get("x").and_then(|v| v.as_f64()),
        obj.get("y").and_then(|v| v.as_f64()),
    ) else {
        return Value::Null;
    };
    if !x.is_finite() || !y.is_finite() {
        return Value::Null;
    }
    json!({ "space": js_slice(space, 64), "x": js_num(x), "y": js_num(y) })
}

fn parse_last_death(raw: Option<&Value>) -> Value {
    let Some(obj) = raw.and_then(|v| v.as_object()) else {
        return Value::Null;
    };
    let Some(at) = obj.get("at").and_then(|v| v.as_f64()) else {
        return Value::Null;
    };
    if !at.is_finite() || at <= 0.0 {
        return Value::Null;
    }
    let mut dropped = Map::new();
    if let Some(dobj) = obj.get("dropped").and_then(|v| v.as_object()) {
        for (id, count) in dobj {
            if item_by_id_str(id).is_none() {
                continue;
            }
            let n = clamp_int(count, 0, 9999, 0);
            if n > 0 {
                dropped.insert(id.clone(), json!(n));
            }
        }
    }
    json!({ "at": at.floor() as i64, "dropped": dropped })
}

pub fn parse_discovered_recipes(raw: Option<&Value>) -> Value {
    let mut out: Vec<Value> = Vec::new();
    if let Some(arr) = raw.and_then(|v| v.as_array()) {
        for v in arr {
            let Some(s) = v.as_str() else { continue };
            if s.is_empty() || out.iter().any(|x| x.as_str() == Some(s)) {
                continue;
            }
            out.push(Value::String(s.to_string()));
            if out.len() >= 500 {
                break;
            }
        }
    }
    Value::Array(out)
}

pub fn parse_enhance(raw: Option<&Value>) -> Value {
    let mut out = Map::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (id, level) in obj {
            let Some(n) = level.as_f64().filter(|n| n.is_finite()) else {
                continue;
            };
            let lv = n.floor() as i64;
            if lv <= 0 {
                continue;
            }
            out.insert(id.clone(), json!(lv.min(ENHANCE_MAX_LEVEL)));
        }
    }
    Value::Object(out)
}

pub fn parse_tool_hp(raw: Option<&Value>) -> Value {
    let mut out = Map::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (id, hp) in obj {
            let Some(def) = item_by_id_str(id) else {
                continue;
            };
            if def.get("tool").is_none() {
                continue;
            }
            let Some(durability) = def.get("durability").and_then(|v| v.as_i64()) else {
                continue;
            };
            let Some(n) = hp.as_f64().filter(|n| n.is_finite()) else {
                continue;
            };
            let v = n.floor() as i64;
            if v <= 0 || v >= durability {
                continue;
            }
            out.insert(id.clone(), json!(v));
        }
    }
    Value::Object(out)
}

/// 原本 parseProfile。壊れたデータは既定値に落とす。
pub fn parse_profile(raw: &Value) -> Value {
    let data: Option<Map<String, Value>> = match raw {
        Value::String(s) => serde_json::from_str::<Value>(s)
            .ok()
            .and_then(|v| v.as_object().cloned()),
        Value::Object(map) => Some(map.clone()),
        _ => None,
    };
    let Some(data) = data else {
        return default_profile();
    };
    let get = |key: &str| data.get(key).unwrap_or(&Value::Null);
    // invOf 用の仮プロフィール（items/hotbar/storage だけが意味を持つ）
    let inv = inv_of(&json!({
        "items": get("items"), "hotbar": get("hotbar"), "storage": get("storage"),
    }));
    let role = if is_role_id(get("role")) {
        get("role").as_str().unwrap_or("free").to_string()
    } else {
        "free".to_string()
    };
    let home_warp_at = clamp_int(get("homeWarpAt"), 0, MAX_SAFE, 0);
    let stats = parse_stats(Some(get("stats")));
    let title = parse_title(Some(get("title")));
    let mut out = Map::new();
    out.insert(
        "coins".into(),
        json!(clamp_int(get("coins"), 0, MAX_SAFE, STARTING_COINS)),
    );
    out.insert(
        "hunger".into(),
        js_num(clamp_vital(get("hunger"), 0.0, HUNGER_MAX, HUNGER_MAX)),
    );
    out.insert(
        "hp".into(),
        js_num(clamp_vital(get("hp"), 0.0, HP_MAX + GUARD_HP_BONUS, HP_MAX)),
    );
    out.insert("status".into(), parse_status(Some(get("status"))));
    out.insert(
        "vitalAt".into(),
        json!(clamp_int(get("vitalAt"), 0, MAX_SAFE, 0)),
    );
    if let Some(x) = parse_vital_coord(Some(get("vitalX"))) {
        out.insert("vitalX".into(), js_num(x));
    }
    if let Some(y) = parse_vital_coord(Some(get("vitalY"))) {
        out.insert("vitalY".into(), js_num(y));
    }
    if let Some(s) = parse_vital_space(Some(get("vitalSpace"))) {
        out.insert("vitalSpace".into(), json!(s));
    }
    out.insert("respawn".into(), parse_point(Some(get("respawn"))));
    out.insert("restPoint".into(), parse_point(Some(get("restPoint"))));
    out.insert(
        "lastDamageAt".into(),
        json!(clamp_int(get("lastDamageAt"), 0, MAX_SAFE, 0)),
    );
    out.insert(
        "deaths".into(),
        json!(clamp_int(get("deaths"), 0, MAX_SAFE, 0)),
    );
    out.insert("items".into(), Value::Object(inv.items));
    out.insert("hotbar".into(), Value::Array(inv.hotbar));
    out.insert("storage".into(), Value::Array(inv.storage));
    out.insert(
        "stealActorAt".into(),
        json!(clamp_int(get("stealActorAt"), 0, MAX_SAFE, 0)),
    );
    out.insert(
        "stealTargetAt".into(),
        json!(clamp_int(get("stealTargetAt"), 0, MAX_SAFE, 0)),
    );
    if let Some(nonce) = get("tokenConvertNonce").as_str() {
        out.insert("tokenConvertNonce".into(), json!(nonce));
    }
    let tcc = clamp_int(get("tokenConvertCount"), 0, 100_000, 0);
    if tcc != 0 {
        out.insert("tokenConvertCount".into(), json!(tcc));
    }
    out.insert("role".into(), json!(role));
    out.insert(
        "rolePicked".into(),
        json!(get("rolePicked").as_bool() == Some(true) || role != "free"),
    );
    out.insert("mastery".into(), parse_mastery(Some(get("mastery"))));
    out.insert("skillAt".into(), parse_skill_at(Some(get("skillAt"))));
    out.insert(
        "tauntUntil".into(),
        json!(clamp_int(get("tauntUntil"), 0, MAX_SAFE, 0)),
    );
    out.insert(
        "reviveMark".into(),
        parse_revive_mark(Some(get("reviveMark"))),
    );
    out.insert(
        "pendingTeleport".into(),
        parse_pending_teleport(Some(get("pendingTeleport"))),
    );
    out.insert("lastDeath".into(), parse_last_death(Some(get("lastDeath"))));
    out.insert(
        "tentTier".into(),
        json!(clamp_int(get("tentTier"), 0, 2, 0)),
    );
    out.insert("enhance".into(), parse_enhance(Some(get("enhance"))));
    out.insert("toolHp".into(), parse_tool_hp(Some(get("toolHp"))));
    out.insert(
        "discoveredRecipes".into(),
        parse_discovered_recipes(Some(get("discoveredRecipes"))),
    );
    out.insert(
        "spawnProtectedUntil".into(),
        json!(clamp_int(get("spawnProtectedUntil"), 0, MAX_SAFE, 0)),
    );
    if home_warp_at > 0 {
        out.insert("homeWarpAt".into(), json!(home_warp_at));
    }
    if !stats.is_empty() {
        out.insert("stats".into(), Value::Object(stats));
    }
    if !title.is_empty() {
        out.insert("title".into(), json!(title));
    }
    Value::Object(out)
}

/// 原本 serializeProfile。
pub fn serialize_profile(profile: &Value) -> String {
    let get = |key: &str| profile.get(key).unwrap_or(&Value::Null);
    let inv = inv_of(profile);
    let stats = parse_stats(Some(get("stats")));
    let title = parse_title(Some(get("title")));
    let mut out = Map::new();
    out.insert(
        "coins".into(),
        json!(clamp_int(get("coins"), 0, MAX_SAFE, 0)),
    );
    out.insert(
        "hunger".into(),
        js_num(clamp_vital(get("hunger"), 0.0, HUNGER_MAX, 0.0)),
    );
    out.insert(
        "hp".into(),
        js_num(clamp_vital(get("hp"), 0.0, HP_MAX + GUARD_HP_BONUS, HP_MAX)),
    );
    out.insert("status".into(), parse_status(Some(get("status"))));
    out.insert(
        "vitalAt".into(),
        json!(clamp_int(get("vitalAt"), 0, MAX_SAFE, 0)),
    );
    // 前回精算位置は3点そろったときだけ書く
    if let (Some(x), Some(y), Some(space)) = (
        get("vitalX").as_f64().filter(|n| n.is_finite()),
        get("vitalY").as_f64().filter(|n| n.is_finite()),
        get("vitalSpace").as_str(),
    ) {
        let _ = (x, y);
        if let (Some(px), Some(py)) = (
            parse_vital_coord(Some(get("vitalX"))),
            parse_vital_coord(Some(get("vitalY"))),
        ) {
            out.insert("vitalX".into(), js_num(px));
            out.insert("vitalY".into(), js_num(py));
            out.insert("vitalSpace".into(), json!(js_slice(space, 64)));
        }
    }
    out.insert("respawn".into(), parse_point(Some(get("respawn"))));
    out.insert("restPoint".into(), parse_point(Some(get("restPoint"))));
    out.insert(
        "lastDamageAt".into(),
        json!(clamp_int(get("lastDamageAt"), 0, MAX_SAFE, 0)),
    );
    out.insert(
        "deaths".into(),
        json!(clamp_int(get("deaths"), 0, MAX_SAFE, 0)),
    );
    out.insert("items".into(), Value::Object(inv.items));
    out.insert("hotbar".into(), Value::Array(inv.hotbar));
    out.insert("storage".into(), Value::Array(inv.storage));
    out.insert(
        "stealActorAt".into(),
        json!(clamp_int(get("stealActorAt"), 0, MAX_SAFE, 0)),
    );
    out.insert(
        "stealTargetAt".into(),
        json!(clamp_int(get("stealTargetAt"), 0, MAX_SAFE, 0)),
    );
    if let Some(nonce) = get("tokenConvertNonce").as_str() {
        out.insert("tokenConvertNonce".into(), json!(nonce));
    }
    let tcc = clamp_int(get("tokenConvertCount"), 0, 100_000, 0);
    if tcc != 0 {
        out.insert("tokenConvertCount".into(), json!(tcc));
    }
    let role = if is_role_id(get("role")) {
        get("role").as_str().unwrap_or("free")
    } else {
        "free"
    };
    out.insert("role".into(), json!(role));
    out.insert(
        "rolePicked".into(),
        json!(get("rolePicked").as_bool() == Some(true) || role != "free"),
    );
    out.insert("mastery".into(), parse_mastery(Some(get("mastery"))));
    out.insert("skillAt".into(), parse_skill_at(Some(get("skillAt"))));
    out.insert(
        "tauntUntil".into(),
        json!(clamp_int(get("tauntUntil"), 0, MAX_SAFE, 0)),
    );
    out.insert(
        "reviveMark".into(),
        parse_revive_mark(Some(get("reviveMark"))),
    );
    out.insert(
        "pendingTeleport".into(),
        parse_pending_teleport(Some(get("pendingTeleport"))),
    );
    out.insert("lastDeath".into(), parse_last_death(Some(get("lastDeath"))));
    out.insert(
        "tentTier".into(),
        json!(clamp_int(get("tentTier"), 0, 2, 0)),
    );
    out.insert("enhance".into(), parse_enhance(Some(get("enhance"))));
    out.insert("toolHp".into(), parse_tool_hp(Some(get("toolHp"))));
    out.insert(
        "discoveredRecipes".into(),
        parse_discovered_recipes(Some(get("discoveredRecipes"))),
    );
    out.insert(
        "spawnProtectedUntil".into(),
        json!(clamp_int(get("spawnProtectedUntil"), 0, MAX_SAFE, 0)),
    );
    if let Some(hw) = get("homeWarpAt").as_f64().filter(|n| *n > 0.0) {
        let _ = hw;
        out.insert(
            "homeWarpAt".into(),
            json!(clamp_int(get("homeWarpAt"), 0, MAX_SAFE, 0)),
        );
    }
    if !stats.is_empty() {
        out.insert("stats".into(), Value::Object(stats));
    }
    if !title.is_empty() {
        out.insert("title".into(), json!(title));
    }
    Value::Object(out).to_string()
}

/// 総所持数（ホットバー＋ストレージ＋あふれ分）。
pub fn count_item(profile: &Value, item_id: &str) -> i64 {
    let inv = inv_of(profile);
    let slotted = slot_total(&inv.hotbar, item_id) + slot_total(&inv.storage, item_id);
    let total = inv.items.get(item_id).and_then(|v| v.as_i64()).unwrap_or(0);
    total.max(slotted)
}

fn set_slot_count(slot: &mut Value, count: i64) {
    if let Some(obj) = slot.as_object_mut() {
        obj.insert("count".to_string(), json!(count));
    }
}

/// アイテムを加える（負数は減らす）。
pub fn add_item(profile: &Value, item_id: &str, count: i64) -> Value {
    if count < 0 {
        if let Some(removed) = remove_item(profile, item_id, -count) {
            return removed;
        }
        let inv = inv_of(profile);
        let total = count_item(profile, item_id);
        let clear = |slots: &[Value]| -> Vec<Value> {
            slots
                .iter()
                .map(|s| {
                    if s.get("id").and_then(|v| v.as_str()) == Some(item_id) {
                        Value::Null
                    } else {
                        s.clone()
                    }
                })
                .collect()
        };
        let mut items = inv.items.clone();
        if total + count > 0 {
            items.insert(item_id.to_string(), json!(total + count));
        } else {
            items.remove(item_id);
        }
        return with_inv(
            profile,
            InvView {
                hotbar: clear(&inv.hotbar),
                storage: clear(&inv.storage),
                items,
            },
        );
    }
    if count == 0 || item_by_id_str(item_id).is_none() {
        return profile.clone();
    }
    let inv = inv_of(profile);
    let mut hotbar = inv.hotbar.clone();
    let mut storage = inv.storage.clone();
    let mut remaining = count;
    for slots in [&mut hotbar, &mut storage] {
        for slot in slots.iter_mut() {
            if remaining <= 0 {
                break;
            }
            let matches = slot.get("id").and_then(|v| v.as_str()) == Some(item_id);
            if matches {
                let cur = slot.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
                if cur < STACK_MAX {
                    let add = (STACK_MAX - cur).min(remaining);
                    set_slot_count(slot, cur + add);
                    remaining -= add;
                }
            }
        }
    }
    for slots in [&mut hotbar, &mut storage] {
        for slot in slots.iter_mut() {
            if remaining <= 0 {
                break;
            }
            if slot.is_null() {
                let put = STACK_MAX.min(remaining);
                *slot = json!({ "id": item_id, "count": put });
                remaining -= put;
            }
        }
    }
    let mut items = inv.items.clone();
    items.insert(
        item_id.to_string(),
        json!(count_item(profile, item_id) + count),
    );
    with_inv(
        profile,
        InvView {
            hotbar,
            storage,
            items,
        },
    )
}

/// アイテムを減らす。足りなければ None。
pub fn remove_item(profile: &Value, item_id: &str, count: i64) -> Option<Value> {
    if count <= 0 {
        return Some(profile.clone());
    }
    if count_item(profile, item_id) < count {
        return None;
    }
    let inv = inv_of(profile);
    let mut hotbar = inv.hotbar.clone();
    let mut storage = inv.storage.clone();
    let mut remaining = count;
    for slots in [&mut hotbar, &mut storage] {
        for slot in slots.iter_mut() {
            if remaining <= 0 {
                break;
            }
            let matches = slot.get("id").and_then(|v| v.as_str()) == Some(item_id);
            if matches {
                let cur = slot.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
                let take = cur.min(remaining);
                let next = cur - take;
                remaining -= take;
                if next <= 0 {
                    *slot = Value::Null;
                } else {
                    set_slot_count(slot, next);
                }
            }
        }
    }
    let mut items = inv.items.clone();
    let next_total = count_item(profile, item_id) - count;
    if next_total > 0 {
        items.insert(item_id.to_string(), json!(next_total));
    } else {
        items.remove(item_id);
    }
    Some(with_inv(
        profile,
        InvView {
            hotbar,
            storage,
            items,
        },
    ))
}

/// ホットバーとストレージの枠入れ替え。添字が不正なら None。
pub fn swap_slots(profile: &Value, hotbar_index: &Value, storage_index: &Value) -> Option<Value> {
    let hi = hotbar_index.as_f64()?;
    let si = storage_index.as_f64()?;
    if !hi.is_finite() || !si.is_finite() {
        return None;
    }
    let hi = hi.floor() as i64;
    let si = si.floor() as i64;
    if hi < 0 || hi >= HOTBAR_SLOTS as i64 || si < 0 || si >= STORAGE_SLOTS as i64 {
        return None;
    }
    let inv = inv_of(profile);
    let mut hotbar = inv.hotbar.clone();
    let mut storage = inv.storage.clone();
    hotbar.swap(hi as usize, hi as usize); // 自己代入回避の下準備（実際は下で交換）
    let tmp = hotbar[hi as usize].clone();
    hotbar[hi as usize] = storage[si as usize].clone();
    storage[si as usize] = tmp;
    Some(with_inv(
        profile,
        InvView {
            hotbar,
            storage,
            items: inv.items,
        },
    ))
}

fn parse_slot_ref(raw: &Value) -> Option<(bool, usize)> {
    let obj = raw.as_object()?;
    let zone = obj.get("zone").and_then(|v| v.as_str())?;
    if zone != "hotbar" && zone != "storage" {
        return None;
    }
    let index = obj.get("index").and_then(|v| v.as_f64())?;
    if !index.is_finite() {
        return None;
    }
    let index = index.floor() as i64;
    let max = if zone == "hotbar" {
        HOTBAR_SLOTS
    } else {
        STORAGE_SLOTS
    } as i64;
    if index < 0 || index >= max {
        return None;
    }
    Some((zone == "hotbar", index as usize))
}

/// 任意スロット間の移動・合算・入れ替え。住所が不正なら None。
pub fn move_slot(profile: &Value, from_raw: &Value, to_raw: &Value) -> Option<Value> {
    let from = parse_slot_ref(from_raw)?;
    let to = parse_slot_ref(to_raw)?;
    if from == to {
        return Some(profile.clone());
    }
    let inv = inv_of(profile);
    let mut hotbar = inv.hotbar.clone();
    let mut storage = inv.storage.clone();
    let get_slot = |hotbar: &[Value], storage: &[Value], r: (bool, usize)| -> Value {
        if r.0 {
            hotbar[r.1].clone()
        } else {
            storage[r.1].clone()
        }
    };
    let src = get_slot(&hotbar, &storage, from);
    if src.is_null() {
        return Some(profile.clone());
    }
    let dst = get_slot(&hotbar, &storage, to);
    let set_slot =
        |hotbar: &mut Vec<Value>, storage: &mut Vec<Value>, r: (bool, usize), v: Value| {
            if r.0 {
                hotbar[r.1] = v;
            } else {
                storage[r.1] = v;
            }
        };
    if dst.is_null() {
        set_slot(&mut hotbar, &mut storage, to, src);
        set_slot(&mut hotbar, &mut storage, from, Value::Null);
    } else if dst.get("id") == src.get("id") {
        let dst_count = dst.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
        let src_count = src.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
        let moved = (STACK_MAX - dst_count).min(src_count);
        if moved <= 0 {
            return Some(profile.clone());
        }
        let id = src.get("id").cloned().unwrap_or(Value::Null);
        set_slot(
            &mut hotbar,
            &mut storage,
            to,
            json!({ "id": id, "count": dst_count + moved }),
        );
        let rest = src_count - moved;
        if rest > 0 {
            set_slot(
                &mut hotbar,
                &mut storage,
                from,
                json!({ "id": id, "count": rest }),
            );
        } else {
            set_slot(&mut hotbar, &mut storage, from, Value::Null);
        }
    } else {
        set_slot(&mut hotbar, &mut storage, to, src);
        set_slot(&mut hotbar, &mut storage, from, dst);
    }
    Some(with_inv(
        profile,
        InvView {
            hotbar,
            storage,
            items: inv.items,
        },
    ))
}

/// 行動統計のカウンタ加算。
pub fn bump_profile_stat(profile: &Value, key: &str, by: i64) -> Value {
    if !PROFILE_STAT_KEYS.contains(&key) || by <= 0 {
        return profile.clone();
    }
    let mut out = profile.as_object().cloned().unwrap_or_default();
    let mut stats = parse_stats(profile.get("stats"));
    let prev = stats.get(key).and_then(|v| v.as_i64()).unwrap_or(0);
    stats.insert(key.to_string(), json!((prev + by).min(1_000_000_000)));
    out.insert("stats".to_string(), Value::Object(stats));
    Value::Object(out)
}
