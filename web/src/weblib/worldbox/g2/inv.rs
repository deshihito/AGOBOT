//! 原本 web/lib/worldbox/profile.ts のうち g2 の lib・ルートが必要とする範囲
//! （parse/serialize、インベントリ操作、道具耐久、統計・熟練・バイタル補助）。
//! プロフィールは serde_json::Value（オブジェクト）で表し、parse_profile の
//! 戻り値がそのまま保存・応答の形になる（原本の parse→serialize と等価）。

use serde_json::{json, Map, Value};

use super::items::{item_by_id, ItemDef, ITEMS};

pub const HUNGER_MAX: f64 = 100.0;
pub const HP_MAX: f64 = 100.0;
pub const GUARD_HP_BONUS: f64 = 20.0;
pub const STARTING_COINS: i64 = 100;
pub const HOTBAR_SLOTS: usize = 5;
pub const STORAGE_SLOTS: usize = 10;
pub const STACK_MAX: i64 = 99;
pub const ENHANCE_MAX_LEVEL: i64 = 3;
pub const POISON_DURATION_MS: i64 = 30000;

const ROLE_IDS: [&str; 7] = [
    "free",
    "blade",
    "guard",
    "scout",
    "miner",
    "medic",
    "teleporter",
];

const PROFILE_STAT_KEYS: [&str; 15] = [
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

fn clamp_int(v: Option<&Value>, min: i64, max: i64, fallback: i64) -> i64 {
    match v.and_then(|v| v.as_f64()) {
        Some(n) if n.is_finite() => (n.floor() as i64).clamp(min, max),
        _ => fallback,
    }
}

fn clamp_vital(v: Option<&Value>, min: f64, max: f64, fallback: f64) -> f64 {
    match v.and_then(|v| v.as_f64()) {
        Some(n) if n.is_finite() => (n.clamp(min, max) * 1000.0).round() / 1000.0,
        _ => fallback,
    }
}

fn num(v: f64) -> Value {
    if v == v.trunc() && v.abs() < 9_007_199_254_740_992.0 {
        json!(v as i64)
    } else {
        json!(v)
    }
}

fn obj(v: &Value) -> &Map<String, Value> {
    v.as_object().unwrap()
}

fn obj_mut(v: &mut Value) -> &mut Map<String, Value> {
    v.as_object_mut().unwrap()
}

fn get<'a>(p: &'a Value, key: &str) -> Option<&'a Value> {
    p.as_object().and_then(|m| m.get(key))
}

// ---------------------------------------------------------------- インベントリ
pub type Slot = Option<(String, i64)>;

fn slot_to_value(s: &Slot) -> Value {
    match s {
        Some((id, count)) => json!({ "id": id, "count": count }),
        None => Value::Null,
    }
}

fn parse_items(raw: Option<&Value>) -> Map<String, Value> {
    let mut items = Map::new();
    if let Some(m) = raw.and_then(|v| v.as_object()) {
        for (id, count) in m {
            if item_by_id(id).is_none() {
                continue;
            }
            let n = clamp_int(Some(count), 0, 9999, 0);
            if n > 0 {
                items.insert(id.clone(), json!(n));
            }
        }
    }
    items
}

fn parse_slot(raw: &Value) -> Slot {
    let m = raw.as_object()?;
    let id = m.get("id").and_then(|v| v.as_str())?;
    item_by_id(id)?;
    let n = clamp_int(m.get("count"), 1, STACK_MAX, 0);
    if n > 0 {
        Some((id.to_string(), n))
    } else {
        None
    }
}

fn parse_slots(raw: Option<&Value>, size: usize) -> Option<Vec<Slot>> {
    let arr = raw.and_then(|v| v.as_array())?;
    let mut out: Vec<Slot> = vec![None; size];
    for (i, s) in arr.iter().take(size).enumerate() {
        out[i] = parse_slot(s);
    }
    Some(out)
}

fn slot_total(slots: &[Slot], item_id: &str) -> i64 {
    slots
        .iter()
        .filter_map(|s| s.as_ref())
        .filter(|(id, _)| id == item_id)
        .map(|(_, n)| *n)
        .sum()
}

fn pour_into_slots(totals: &Map<String, Value>, hotbar: &mut [Slot], storage: &mut [Slot]) {
    // 原本は hotbar/storage を1本の配列として扱い書き戻す。ここでは結合して処理する。
    let mut all: Vec<Slot> = hotbar.iter().chain(storage.iter()).cloned().collect();
    for (id, total_v) in totals {
        let total = total_v.as_i64().unwrap_or(0);
        let mut remaining = total - (slot_total(hotbar, id) + slot_total(storage, id));
        for slot in all.iter_mut() {
            if remaining <= 0 {
                break;
            }
            if let Some((sid, count)) = slot {
                if sid == id && *count < STACK_MAX {
                    let add = (STACK_MAX - *count).min(remaining);
                    *count += add;
                    remaining -= add;
                }
            }
        }
        for slot in all.iter_mut() {
            if remaining <= 0 {
                break;
            }
            if slot.is_none() {
                let put = STACK_MAX.min(remaining);
                *slot = Some((id.clone(), put));
                remaining -= put;
            }
        }
    }
    // 注ぎ直し: all は pour 先として再構築する（原本の書き戻しと等価にするため、
    // totals の各 id について all を使った結果を hotbar/storage へ戻す）。
    // 注: 原本は id ごとに all を作り直さないため、ここでも all を継続利用する。
    for (i, s) in all.iter().enumerate() {
        if i < hotbar.len() {
            hotbar[i] = s.clone();
        } else {
            storage[i - hotbar.len()] = s.clone();
        }
    }
}

/// 原本 invOf: どんな形からでも (hotbar, storage, items) を取り出す。
pub fn inv_of(profile: &Value) -> (Vec<Slot>, Vec<Slot>, Map<String, Value>) {
    let mut items = parse_items(get(profile, "items"));
    let hotbar_parsed = parse_slots(get(profile, "hotbar"), HOTBAR_SLOTS);
    let storage_parsed = parse_slots(get(profile, "storage"), STORAGE_SLOTS);
    let (hotbar, storage) = match (hotbar_parsed, storage_parsed) {
        (Some(h), Some(s)) => (h, s),
        _ => {
            let mut h: Vec<Slot> = vec![None; HOTBAR_SLOTS];
            let mut s: Vec<Slot> = vec![None; STORAGE_SLOTS];
            pour_into_slots(&items, &mut h, &mut s);
            (h, s)
        }
    };
    for slot in hotbar.iter().chain(storage.iter()).flatten() {
        let slotted = slot_total(&hotbar, &slot.0) + slot_total(&storage, &slot.0);
        let cur = items.get(&slot.0).and_then(|v| v.as_i64()).unwrap_or(0);
        if cur < slotted {
            items.insert(slot.0.clone(), json!(slotted));
        }
    }
    (hotbar, storage, items)
}

fn with_inv(
    profile: &Value,
    hotbar: &[Slot],
    storage: &[Slot],
    items: Map<String, Value>,
) -> Value {
    let mut out = obj(profile).clone();
    out.insert(
        "hotbar".into(),
        Value::Array(hotbar.iter().map(slot_to_value).collect()),
    );
    out.insert(
        "storage".into(),
        Value::Array(storage.iter().map(slot_to_value).collect()),
    );
    out.insert("items".into(), Value::Object(items));
    Value::Object(out)
}

/// 原本 countItem。
pub fn count_item(profile: &Value, item_id: &str) -> i64 {
    let (hotbar, storage, items) = inv_of(profile);
    let slotted = slot_total(&hotbar, item_id) + slot_total(&storage, item_id);
    items
        .get(item_id)
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        .max(slotted)
}

/// 原本 addItem（負数は removeItem に委譲し、足りない分はあるだけ減らす）。
pub fn add_item(profile: &Value, item_id: &str, count: i64) -> Value {
    if count < 0 {
        if let Some(removed) = remove_item(profile, item_id, -count) {
            return removed;
        }
        let (hotbar, storage, mut items) = inv_of(profile);
        let total = count_item(profile, item_id);
        let hotbar: Vec<Slot> = hotbar
            .into_iter()
            .map(|s| match &s {
                Some((id, _)) if id == item_id => None,
                _ => s,
            })
            .collect();
        let storage: Vec<Slot> = storage
            .into_iter()
            .map(|s| match &s {
                Some((id, _)) if id == item_id => None,
                _ => s,
            })
            .collect();
        if total + count > 0 {
            items.insert(item_id.to_string(), json!(total + count));
        } else {
            items.remove(item_id);
        }
        return with_inv(profile, &hotbar, &storage, items);
    }
    if count == 0 || item_by_id(item_id).is_none() {
        return profile.clone();
    }
    let (mut hotbar, mut storage, mut items) = inv_of(profile);
    let mut remaining = count;
    for slots in [&mut hotbar, &mut storage] {
        for slot in slots.iter_mut() {
            if remaining <= 0 {
                break;
            }
            if let Some((sid, c)) = slot {
                if sid == item_id && *c < STACK_MAX {
                    let add = (STACK_MAX - *c).min(remaining);
                    *c += add;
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
            if slot.is_none() {
                let put = STACK_MAX.min(remaining);
                *slot = Some((item_id.to_string(), put));
                remaining -= put;
            }
        }
    }
    items.insert(
        item_id.to_string(),
        json!(count_item(profile, item_id) + count),
    );
    with_inv(profile, &hotbar, &storage, items)
}

/// 原本 removeItem（足りなければ None）。
pub fn remove_item(profile: &Value, item_id: &str, count: i64) -> Option<Value> {
    if count <= 0 {
        return Some(profile.clone());
    }
    if count_item(profile, item_id) < count {
        return None;
    }
    let (mut hotbar, mut storage, mut items) = inv_of(profile);
    let mut remaining = count;
    for slots in [&mut hotbar, &mut storage] {
        for slot in slots.iter_mut() {
            if remaining <= 0 {
                break;
            }
            let take = match slot {
                Some((sid, c)) if sid == item_id => (*c).min(remaining),
                _ => 0,
            };
            if take > 0 {
                if let Some((_, c)) = slot {
                    *c -= take;
                    remaining -= take;
                    if *c <= 0 {
                        *slot = None;
                    }
                }
            }
        }
    }
    let next = count_item(profile, item_id) - count;
    if next > 0 {
        items.insert(item_id.to_string(), json!(next));
    } else {
        items.remove(item_id);
    }
    Some(with_inv(profile, &hotbar, &storage, items))
}

// ---------------------------------------------------------------- 道具
/// 原本 bestToolItem。
pub fn best_tool_item<'a>(profile: &Value, kind: &str) -> Option<&'a ItemDef> {
    let mut best: Option<&ItemDef> = None;
    let mut best_eff = -1i64;
    for def in ITEMS {
        if def.tool != Some(kind) || count_item(profile, def.id) <= 0 {
            continue;
        }
        let eff = def.tier.unwrap_or(0)
            + get(profile, "enhance")
                .and_then(|e| e.get(def.id))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
        let better = match best {
            None => eff > best_eff,
            Some(b) => {
                eff > best_eff
                    || (eff == best_eff
                        && (def.tier.unwrap_or(0) > b.tier.unwrap_or(0)
                            || (def.tier.unwrap_or(0) == b.tier.unwrap_or(0)
                                && def.durability.unwrap_or(0) > b.durability.unwrap_or(0))))
            }
        };
        if better {
            best = Some(def);
            best_eff = eff;
        }
    }
    best
}

/// 原本 toolHpOf。
pub fn tool_hp_of(profile: &Value, item_id: &str) -> i64 {
    let Some(def) = item_by_id(item_id) else {
        return 0;
    };
    if def.tool.is_none() || def.durability.is_none() {
        return 0;
    }
    if count_item(profile, item_id) <= 0 {
        return 0;
    }
    get(profile, "toolHp")
        .and_then(|t| t.get(item_id))
        .and_then(|v| v.as_i64())
        .unwrap_or(def.durability.unwrap())
}

/// 原本 wearTool の戻り値。
pub struct WearResult {
    pub profile: Value,
    pub broke_item_id: Option<String>,
}

/// 原本 wearTool（amount = 1）。
pub fn wear_tool(profile: &Value, kind: &str) -> WearResult {
    let Some(def) = best_tool_item(profile, kind) else {
        return WearResult {
            profile: profile.clone(),
            broke_item_id: None,
        };
    };
    let Some(durability) = def.durability else {
        return WearResult {
            profile: profile.clone(),
            broke_item_id: None,
        };
    };
    let _ = durability;
    let left = tool_hp_of(profile, def.id) - 1;
    if left > 0 {
        let mut out = profile.clone();
        let mut tool_hp = get(&out, "toolHp")
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        tool_hp.insert(def.id.to_string(), json!(left));
        obj_mut(&mut out).insert("toolHp".into(), Value::Object(tool_hp));
        return WearResult {
            profile: out,
            broke_item_id: None,
        };
    }
    let Some(removed) = remove_item(profile, def.id, 1) else {
        return WearResult {
            profile: profile.clone(),
            broke_item_id: None,
        };
    };
    let mut out = removed;
    let mut tool_hp = get(&out, "toolHp")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    tool_hp.remove(def.id);
    obj_mut(&mut out).insert("toolHp".into(), Value::Object(tool_hp));
    WearResult {
        profile: out,
        broke_item_id: Some(def.id.to_string()),
    }
}

// ---------------------------------------------------------------- parse / serialize
fn parse_status(raw: Option<&Value>) -> Value {
    let mut out = Vec::new();
    if let Some(arr) = raw.and_then(|v| v.as_array()) {
        for v in arr {
            let Some(m) = v.as_object() else { continue };
            let kind = m.get("kind").and_then(|k| k.as_str()).unwrap_or("");
            if kind != "poison" && kind != "warm" && kind != "alert" {
                continue;
            }
            let until = m.get("until").and_then(|u| u.as_f64());
            match until {
                Some(u) if u.is_finite() && u > 0.0 => {
                    out.push(json!({ "kind": kind, "until": u.floor() as i64 }));
                }
                _ => continue,
            }
            if out.len() >= 4 {
                break;
            }
        }
    }
    Value::Array(out)
}

fn parse_point(raw: Option<&Value>) -> Value {
    let Some(m) = raw.and_then(|v| v.as_object()) else {
        return Value::Null;
    };
    let (Some(x), Some(y)) = (
        m.get("x").and_then(|v| v.as_f64()),
        m.get("y").and_then(|v| v.as_f64()),
    ) else {
        return Value::Null;
    };
    if !x.is_finite() || !y.is_finite() {
        return Value::Null;
    }
    json!({
        "x": num(x.clamp(-1_000_000.0, 1_000_000.0)),
        "y": num(y.clamp(-1_000_000.0, 1_000_000.0)),
    })
}

fn parse_mastery(raw: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(m) = raw.and_then(|v| v.as_object()) {
        for (k, v) in m {
            if !ROLE_IDS.contains(&k.as_str()) {
                continue;
            }
            let xp = v.get("xp").and_then(|x| x.as_f64());
            if let Some(xp) = xp {
                if xp.is_finite() && xp > 0.0 {
                    out.insert(k.clone(), json!({ "xp": xp.floor() as i64 }));
                }
            }
        }
    }
    out
}

fn parse_skill_at(raw: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(m) = raw.and_then(|v| v.as_object()) {
        for (k, v) in m {
            if let Some(n) = v.as_f64() {
                if n.is_finite() && n > 0.0 {
                    out.insert(k.clone(), json!(n.floor() as i64));
                }
            }
        }
    }
    out
}

fn parse_revive_mark(raw: Option<&Value>) -> Value {
    let Some(m) = raw.and_then(|v| v.as_object()) else {
        return Value::Null;
    };
    let (Some(space), Some(at)) = (
        m.get("space").and_then(|v| v.as_str()),
        m.get("at").and_then(|v| v.as_f64()),
    ) else {
        return Value::Null;
    };
    if !at.is_finite() {
        return Value::Null;
    }
    json!({ "space": space.chars().take(64).collect::<String>(), "at": at.floor() as i64 })
}

fn parse_pending_teleport(raw: Option<&Value>) -> Value {
    let Some(m) = raw.and_then(|v| v.as_object()) else {
        return Value::Null;
    };
    let (Some(space), Some(x), Some(y)) = (
        m.get("space").and_then(|v| v.as_str()),
        m.get("x").and_then(|v| v.as_f64()),
        m.get("y").and_then(|v| v.as_f64()),
    ) else {
        return Value::Null;
    };
    if !x.is_finite() || !y.is_finite() {
        return Value::Null;
    }
    json!({ "space": space.chars().take(64).collect::<String>(), "x": num(x), "y": num(y) })
}

fn parse_last_death(raw: Option<&Value>) -> Value {
    let Some(m) = raw.and_then(|v| v.as_object()) else {
        return Value::Null;
    };
    let Some(at) = m.get("at").and_then(|v| v.as_f64()) else {
        return Value::Null;
    };
    if !at.is_finite() || at <= 0.0 {
        return Value::Null;
    }
    let mut dropped = Map::new();
    if let Some(d) = m.get("dropped").and_then(|v| v.as_object()) {
        for (id, count) in d {
            if item_by_id(id).is_none() {
                continue;
            }
            let n = clamp_int(Some(count), 0, 9999, 0);
            if n > 0 {
                dropped.insert(id.clone(), json!(n));
            }
        }
    }
    json!({ "at": at.floor() as i64, "dropped": Value::Object(dropped) })
}

/// 原本 parseStats。
pub fn parse_stats(raw: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(m) = raw.and_then(|v| v.as_object()) {
        for (k, v) in m {
            if !PROFILE_STAT_KEYS.contains(&k.as_str()) {
                continue;
            }
            if let Some(n) = v.as_f64() {
                if n.is_finite() && n > 0.0 {
                    out.insert(k.clone(), json!((n.floor() as i64).min(1_000_000_000)));
                }
            }
        }
    }
    out
}

/// 原本 parseTitle。
pub fn parse_title(raw: Option<&Value>) -> String {
    let Some(s) = raw.and_then(|v| v.as_str()) else {
        return String::new();
    };
    s.chars()
        .map(|c| {
            if (c as u32) < 0x20 || c as u32 == 0x7f {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(12)
        .collect()
}

fn parse_discovered_recipes(raw: Option<&Value>) -> Value {
    let mut out: Vec<Value> = Vec::new();
    if let Some(arr) = raw.and_then(|v| v.as_array()) {
        for v in arr {
            let Some(s) = v.as_str() else { continue };
            if s.is_empty() || out.iter().any(|o| o.as_str() == Some(s)) {
                continue;
            }
            out.push(json!(s));
            if out.len() >= 500 {
                break;
            }
        }
    }
    Value::Array(out)
}

fn parse_enhance(raw: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(m) = raw.and_then(|v| v.as_object()) {
        for (id, level) in m {
            let Some(lv) = level.as_f64() else { continue };
            if !lv.is_finite() {
                continue;
            }
            let lv = lv.floor() as i64;
            if lv <= 0 {
                continue;
            }
            out.insert(id.clone(), json!(lv.min(ENHANCE_MAX_LEVEL)));
        }
    }
    out
}

fn parse_tool_hp(raw: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(m) = raw.and_then(|v| v.as_object()) {
        for (id, hp) in m {
            let Some(def) = item_by_id(id) else { continue };
            if def.tool.is_none() || def.durability.is_none() {
                continue;
            }
            let Some(v) = hp.as_f64() else { continue };
            if !v.is_finite() {
                continue;
            }
            let v = v.floor() as i64;
            if v <= 0 || v >= def.durability.unwrap() {
                continue;
            }
            out.insert(id.clone(), json!(v));
        }
    }
    out
}

fn fresh_default() -> Value {
    let mut m = Map::new();
    m.insert("role".into(), json!("free"));
    m.insert("rolePicked".into(), json!(false));
    m.insert("mastery".into(), json!({}));
    m.insert("skillAt".into(), json!({}));
    m.insert("tauntUntil".into(), json!(0));
    m.insert("reviveMark".into(), Value::Null);
    m.insert("pendingTeleport".into(), Value::Null);
    m.insert("lastDeath".into(), Value::Null);
    m.insert("tentTier".into(), json!(0));
    m.insert("enhance".into(), json!({}));
    m.insert("toolHp".into(), json!({}));
    m.insert("discoveredRecipes".into(), json!([]));
    m.insert("spawnProtectedUntil".into(), json!(0));
    m.insert("coins".into(), json!(STARTING_COINS));
    m.insert("hunger".into(), json!(HUNGER_MAX as i64));
    m.insert("hp".into(), json!(HP_MAX as i64));
    m.insert("status".into(), json!([]));
    m.insert("vitalAt".into(), json!(0));
    m.insert("respawn".into(), Value::Null);
    m.insert("restPoint".into(), Value::Null);
    m.insert("lastDamageAt".into(), json!(0));
    m.insert("deaths".into(), json!(0));
    m.insert("items".into(), json!({}));
    m.insert(
        "hotbar".into(),
        Value::Array(vec![Value::Null; HOTBAR_SLOTS]),
    );
    m.insert(
        "storage".into(),
        Value::Array(vec![Value::Null; STORAGE_SLOTS]),
    );
    m.insert("stealActorAt".into(), json!(0));
    m.insert("stealTargetAt".into(), json!(0));
    Value::Object(m)
}

/// 原本 parseProfile（raw は bot_kv の値: 文字列 or オブジェクト or None）。
pub fn parse_profile(raw: Option<&Value>) -> Value {
    let data: Option<Map<String, Value>> = match raw {
        Some(Value::String(s)) => serde_json::from_str::<Value>(s)
            .ok()
            .and_then(|v| v.as_object().cloned()),
        Some(Value::Object(m)) => Some(m.clone()),
        _ => None,
    };
    let Some(data) = data else {
        return fresh_default();
    };
    // invOf は items/hotbar/storage だけを見る仮プロフィールで計算する
    let mut probe = Map::new();
    if let Some(v) = data.get("items") {
        probe.insert("items".into(), v.clone());
    }
    if let Some(v) = data.get("hotbar") {
        probe.insert("hotbar".into(), v.clone());
    }
    if let Some(v) = data.get("storage") {
        probe.insert("storage".into(), v.clone());
    }
    let (hotbar, storage, items) = inv_of(&Value::Object(probe));
    let role = data
        .get("role")
        .and_then(|v| v.as_str())
        .filter(|r| ROLE_IDS.contains(r))
        .unwrap_or("free");
    let home_warp_at = clamp_int(data.get("homeWarpAt"), 0, i64::MAX, 0);
    let stats = parse_stats(data.get("stats"));
    let title = parse_title(data.get("title"));
    let mut out = Map::new();
    out.insert(
        "coins".into(),
        json!(clamp_int(data.get("coins"), 0, i64::MAX, STARTING_COINS)),
    );
    out.insert(
        "hunger".into(),
        num(clamp_vital(data.get("hunger"), 0.0, HUNGER_MAX, HUNGER_MAX)),
    );
    out.insert(
        "hp".into(),
        num(clamp_vital(data.get("hp"), 0.0, HP_MAX + 20.0, HP_MAX)),
    );
    out.insert("status".into(), parse_status(data.get("status")));
    out.insert(
        "vitalAt".into(),
        json!(clamp_int(data.get("vitalAt"), 0, i64::MAX, 0)),
    );
    let vital = (
        data.get("vitalX").and_then(|v| v.as_f64()),
        data.get("vitalY").and_then(|v| v.as_f64()),
        data.get("vitalSpace").and_then(|v| v.as_str()),
    );
    if let (Some(x), Some(y), Some(space)) = vital {
        if x.is_finite() && y.is_finite() && !space.is_empty() {
            out.insert("vitalX".into(), num(x.clamp(-1_000_000.0, 1_000_000.0)));
            out.insert("vitalY".into(), num(y.clamp(-1_000_000.0, 1_000_000.0)));
            out.insert(
                "vitalSpace".into(),
                json!(space.chars().take(64).collect::<String>()),
            );
        }
    }
    out.insert("respawn".into(), parse_point(data.get("respawn")));
    out.insert("restPoint".into(), parse_point(data.get("restPoint")));
    out.insert(
        "lastDamageAt".into(),
        json!(clamp_int(data.get("lastDamageAt"), 0, i64::MAX, 0)),
    );
    out.insert(
        "deaths".into(),
        json!(clamp_int(data.get("deaths"), 0, i64::MAX, 0)),
    );
    out.insert("items".into(), Value::Object(items));
    out.insert(
        "hotbar".into(),
        Value::Array(hotbar.iter().map(slot_to_value).collect()),
    );
    out.insert(
        "storage".into(),
        Value::Array(storage.iter().map(slot_to_value).collect()),
    );
    out.insert(
        "stealActorAt".into(),
        json!(clamp_int(data.get("stealActorAt"), 0, i64::MAX, 0)),
    );
    out.insert(
        "stealTargetAt".into(),
        json!(clamp_int(data.get("stealTargetAt"), 0, i64::MAX, 0)),
    );
    if let Some(nonce) = data.get("tokenConvertNonce").and_then(|v| v.as_str()) {
        out.insert("tokenConvertNonce".into(), json!(nonce));
    }
    let tcc = clamp_int(data.get("tokenConvertCount"), 0, 100_000, 0);
    if tcc != 0 {
        out.insert("tokenConvertCount".into(), json!(tcc));
    }
    out.insert("role".into(), json!(role));
    out.insert(
        "rolePicked".into(),
        json!(data.get("rolePicked") == Some(&json!(true)) || role != "free"),
    );
    out.insert(
        "mastery".into(),
        Value::Object(parse_mastery(data.get("mastery"))),
    );
    out.insert(
        "skillAt".into(),
        Value::Object(parse_skill_at(data.get("skillAt"))),
    );
    out.insert(
        "tauntUntil".into(),
        json!(clamp_int(data.get("tauntUntil"), 0, i64::MAX, 0)),
    );
    out.insert(
        "reviveMark".into(),
        parse_revive_mark(data.get("reviveMark")),
    );
    out.insert(
        "pendingTeleport".into(),
        parse_pending_teleport(data.get("pendingTeleport")),
    );
    out.insert("lastDeath".into(), parse_last_death(data.get("lastDeath")));
    out.insert(
        "tentTier".into(),
        json!(clamp_int(data.get("tentTier"), 0, 2, 0)),
    );
    out.insert(
        "enhance".into(),
        Value::Object(parse_enhance(data.get("enhance"))),
    );
    out.insert(
        "toolHp".into(),
        Value::Object(parse_tool_hp(data.get("toolHp"))),
    );
    out.insert(
        "discoveredRecipes".into(),
        parse_discovered_recipes(data.get("discoveredRecipes")),
    );
    out.insert(
        "spawnProtectedUntil".into(),
        json!(clamp_int(data.get("spawnProtectedUntil"), 0, i64::MAX, 0)),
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

/// 原本 serializeProfile。parse_profile 済みの値は正規形なのでそのまま文字列化する。
pub fn serialize_profile(profile: &Value) -> String {
    profile.to_string()
}

// ---------------------------------------------------------------- 補助
/// 原本 maxHpFor。
pub fn max_hp_for(profile: &Value) -> f64 {
    HP_MAX
        + if profile_role(profile) == "guard" {
            GUARD_HP_BONUS
        } else {
            0.0
        }
}

pub fn profile_role(profile: &Value) -> &str {
    get(profile, "role")
        .and_then(|v| v.as_str())
        .unwrap_or("free")
}

pub fn profile_f64(profile: &Value, key: &str) -> f64 {
    get(profile, key).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

pub fn profile_i64(profile: &Value, key: &str) -> i64 {
    get(profile, key).and_then(|v| v.as_i64()).unwrap_or(0)
}

/// 原本 bumpProfileStat。
pub fn bump_profile_stat(profile: &Value, key: &str, by: i64) -> Value {
    if !PROFILE_STAT_KEYS.contains(&key) || by <= 0 {
        return profile.clone();
    }
    let mut out = profile.clone();
    let mut stats = get(&out, "stats")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let next = (stats.get(key).and_then(|v| v.as_i64()).unwrap_or(0) + by).min(1_000_000_000);
    stats.insert(key.to_string(), json!(next));
    obj_mut(&mut out).insert("stats".into(), Value::Object(stats));
    out
}

/// 原本 roles.ts の addMasteryXp。
pub fn add_mastery_xp(profile: &Value, role: &str, amount: i64) -> Value {
    if role == "free" || amount <= 0 {
        return profile.clone();
    }
    let mut out = profile.clone();
    let mut mastery = get(&out, "mastery")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let xp = mastery
        .get(role)
        .and_then(|v| v.get("xp"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        + amount;
    mastery.insert(role.to_string(), json!({ "xp": xp }));
    obj_mut(&mut out).insert("mastery".into(), Value::Object(mastery));
    out
}

/// 原本 roles.ts の masteryRankOf。
pub fn mastery_rank_of(profile: &Value, role: &str) -> i64 {
    let xp = get(profile, "mastery")
        .and_then(|m| m.get(role))
        .and_then(|v| v.get("xp"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let mut rank = 1i64;
    for (i, t) in [0i64, 30, 80, 160, 300].iter().enumerate() {
        if xp >= *t {
            rank = i as i64 + 1;
        }
    }
    rank.min(5)
}

/// 原本 vitals.ts の applyRest。
pub fn apply_rest(profile: &Value, point: Option<(f64, f64)>, now: i64) -> Value {
    let mut out = profile.clone();
    let m = obj_mut(&mut out);
    m.insert("hp".into(), num(max_hp_for(profile)));
    m.insert("status".into(), json!([]));
    m.insert("vitalAt".into(), json!(now));
    if let Some((x, y)) = point {
        m.insert("restPoint".into(), json!({ "x": num(x), "y": num(y) }));
    }
    out
}

/// 原本 vitals.ts の applyPoison。
pub fn apply_poison(profile: &Value, now: i64) -> Value {
    let mut out = profile.clone();
    let mut status: Vec<Value> = get(&out, "status")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.get("kind").and_then(|k| k.as_str()) != Some("poison"))
        .collect();
    status.push(json!({ "kind": "poison", "until": now + POISON_DURATION_MS }));
    obj_mut(&mut out).insert("status".into(), Value::Array(status));
    out
}

/// プロフィールの hp を差し替える（原本の `{ ...next, hp }` 相当）。
pub fn with_hp(profile: &Value, hp: f64) -> Value {
    let mut out = profile.clone();
    obj_mut(&mut out).insert("hp".into(), num(hp));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_remove_item() {
        let p = parse_profile(None);
        let p = add_item(&p, "wood", 3);
        assert_eq!(count_item(&p, "wood"), 3);
        let p = remove_item(&p, "wood", 2).unwrap();
        assert_eq!(count_item(&p, "wood"), 1);
        assert!(remove_item(&p, "wood", 5).is_none());
    }

    #[test]
    fn parse_profile_defaults() {
        let p = parse_profile(None);
        assert_eq!(profile_role(&p), "free");
        assert_eq!(profile_f64(&p, "hp"), 100.0);
    }
}
