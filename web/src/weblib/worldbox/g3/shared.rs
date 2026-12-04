//! 他グループ担当 lib のうち本グループのルートが必要とする純粋関数の写し。
//! 原本: presence.ts / save.ts / nations.ts / nation-settings.ts /
//! chat.ts / discord-directory.ts / ground-items.ts / metrics.ts /
//! tiles.ts（parseTileOverride の要部）/ union-goals.ts。
//! 値形式・検証規則は原本どおりに保つ。

use serde_json::{json, Map, Value};

use super::items::item_by_id_str;
use super::profile::js_num;
use super::util::{js_slice, strip_controls};

pub const WORLD_COORD_LIMIT: i64 = 1_000_000;
pub const MAP_SEED: i64 = 20251115;

// ---------------------------------------------------------------- presence
/// 所有者キー → 不透明な短い ID（FNV-1a、UTF-16 コードユニット基準）。
pub fn presence_id_for(owner_key: &str) -> String {
    let mut h: u32 = 0x811c9dc5;
    for unit in owner_key.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(0x01000193);
    }
    format!("{h:08x}")
}

pub const PRESENCE_FRESH_MS: i64 = 10_000;

fn instance_space_kind(space: &str) -> Option<&str> {
    // /^(cave|ruins|dungeon):(-?\d+),(-?\d+):(\d+)$/
    let (kind, rest) = space.split_once(':')?;
    if !["cave", "ruins", "dungeon"].contains(&kind) {
        return None;
    }
    let (xy, layer) = rest.rsplit_once(':')?;
    if layer.is_empty() || !layer.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (xs, ys) = xy.split_once(',')?;
    let parse = |s: &str| -> bool {
        let t = s.strip_prefix('-').unwrap_or(s);
        !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
    };
    if parse(xs) && parse(ys) {
        Some(kind)
    } else {
        None
    }
}

pub fn sanitize_presence_space(raw: &Value) -> String {
    if let Some(s) = raw.as_str() {
        if ["lobby", "lobby2", "lobby3", "tent"].contains(&s) {
            return s.to_string();
        }
        if instance_space_kind(s).is_some() {
            return s.to_string();
        }
    }
    "world".to_string()
}

fn clamp_num(v: f64, min: f64, max: f64) -> f64 {
    v.clamp(min, max)
}

fn sanitize_name(raw: &Value, max: usize) -> String {
    match raw.as_str() {
        Some(s) => js_slice(strip_controls(s).trim(), max),
        None => String::new(),
    }
}

/// presence.ts の sanitizeHeartbeat（境界はフォールバック ±WORLD_COORD_LIMIT）。
pub fn sanitize_heartbeat(v: &Map<String, Value>) -> Option<Value> {
    let x = v
        .get("x")
        .and_then(|n| n.as_f64())
        .filter(|n| n.is_finite())?;
    let y = v
        .get("y")
        .and_then(|n| n.as_f64())
        .filter(|n| n.is_finite())?;
    let vel = |key: &str| -> f64 {
        v.get(key)
            .and_then(|n| n.as_f64())
            .filter(|n| n.is_finite())
            .map(|n| clamp_num(n, -16.0, 16.0))
            .unwrap_or(0.0)
    };
    let title = sanitize_name(v.get("title").unwrap_or(&Value::Null), 12);
    let role_raw = v.get("role").and_then(|r| r.as_str()).unwrap_or("");
    let role = if ["blade", "guard", "scout", "miner", "teleporter", "medic"].contains(&role_raw) {
        role_raw
    } else {
        "free"
    };
    let rank = v
        .get("rank")
        .and_then(|n| n.as_f64())
        .filter(|n| n.is_finite())
        .map(|n| (n.floor() as i64).clamp(1, 5))
        .unwrap_or(1);
    let mut out = Map::new();
    out.insert(
        "name".into(),
        json!(sanitize_name(v.get("name").unwrap_or(&Value::Null), 24)),
    );
    out.insert("x".into(), js_num(clamp_num(x, -1_000_000.0, 1_000_000.0)));
    out.insert("y".into(), js_num(clamp_num(y, -1_000_000.0, 1_000_000.0)));
    out.insert("vx".into(), js_num(vel("vx")));
    out.insert("vy".into(), js_num(vel("vy")));
    out.insert(
        "face".into(),
        json!(if v.get("face").and_then(|n| n.as_f64()) == Some(-1.0) {
            -1
        } else {
            1
        }),
    );
    out.insert(
        "space".into(),
        json!(sanitize_presence_space(
            v.get("space").unwrap_or(&Value::Null)
        )),
    );
    out.insert("role".into(), json!(role));
    out.insert("rank".into(), json!(rank));
    out.insert(
        "party".into(),
        json!(v
            .get("party")
            .and_then(|s| s.as_str())
            .map(|s| js_slice(s, 48))
            .unwrap_or_default()),
    );
    if !title.is_empty() {
        out.insert("title".into(), json!(title));
    }
    if v.get("sit").and_then(|b| b.as_bool()) == Some(true) {
        out.insert("sit".into(), json!(true));
    }
    if let Some(tab) = v.get("tab").and_then(|s| s.as_str()) {
        if !tab.is_empty() {
            out.insert("tab".into(), json!(js_slice(tab, 64)));
        }
    }
    if let Some(tab_at) = v.get("tabAt").and_then(|n| n.as_f64()) {
        if tab_at.is_finite() && tab_at > 0.0 {
            out.insert("tabAt".into(), js_num(tab_at));
        }
    }
    Some(Value::Object(out))
}

/// presence.ts の parsePresenceEntry。
pub fn parse_presence_entry(id: &str, raw: &Value) -> Option<Value> {
    let value: Value = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let v = value.as_object()?;
    let ts = v.get("ts").and_then(|n| n.as_f64())?;
    if !ts.is_finite() {
        return None;
    }
    let mut entry = sanitize_heartbeat(v)?.as_object()?.clone();
    entry.insert("id".into(), json!(id));
    entry.insert("ts".into(), js_num(ts));
    if let Some(tp) = v.get("tpTs").and_then(|n| n.as_f64()) {
        if tp.is_finite() && tp > 0.0 {
            entry.insert("tpTs".into(), js_num(tp));
        }
    }
    Some(Value::Object(entry))
}

/// presence.ts の isFreshPresence。
pub fn is_fresh_presence(entry: &Value, now: i64) -> bool {
    let ts = entry.get("ts").and_then(|v| v.as_i64()).unwrap_or(0);
    ts <= now + 5_000 && now - ts <= PRESENCE_FRESH_MS
}

// ---------------------------------------------------------------- save
/// save.ts の parseSave（v6 のみ）。戻り値: { space, x, y, worldReturn }。
pub fn parse_save(json_text: Option<&str>) -> Option<Value> {
    let text = json_text?;
    let data: Value = serde_json::from_str(text).ok()?;
    if data.get("version").and_then(|v| v.as_i64()) != Some(6) {
        return None;
    }
    let x = data.get("x").and_then(|v| v.as_f64())?;
    let y = data.get("y").and_then(|v| v.as_f64())?;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let space = sanitize_save_space(data.get("space"));
    let (cx, cy) = clamp_to_space(&space, x, y);
    let world_return = parse_world_return(data.get("worldReturn"));
    Some(json!({
        "space": space, "x": js_num(cx), "y": js_num(cy), "worldReturn": world_return,
    }))
}

fn sanitize_save_space(raw: Option<&Value>) -> String {
    if let Some(s) = raw.and_then(|v| v.as_str()) {
        if ["lobby", "lobby2", "lobby3", "tent"].contains(&s) {
            return s.to_string();
        }
        if instance_space_kind(s).is_some() {
            return s.to_string();
        }
    }
    "world".to_string()
}

fn clamp_pos(v: f64, max: f64) -> f64 {
    v.clamp(0.5, max - 0.5)
}

fn clamp_to_space(space: &str, x: f64, y: f64) -> (f64, f64) {
    match space {
        "lobby" => (clamp_pos(x, 224.0), clamp_pos(y, 136.0)),
        "lobby2" => (clamp_pos(x, 40.0), clamp_pos(y, 28.0)),
        "lobby3" => (clamp_pos(x, 32.0), clamp_pos(y, 24.0)),
        "tent" => (clamp_pos(x, 22.0), clamp_pos(y, 17.0)),
        _ => {
            if let Some(kind) = instance_space_kind(space) {
                let max = match kind {
                    "cave" => 64.0,
                    "ruins" => 48.0,
                    _ => 52.0,
                };
                return (clamp_pos(x, max), clamp_pos(y, max));
            }
            (
                x.clamp(-1_000_000.0, 1_000_000.0),
                y.clamp(-1_000_000.0, 1_000_000.0),
            )
        }
    }
}

fn parse_world_return(raw: Option<&Value>) -> Value {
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
    let (cx, cy) = clamp_to_space("world", x, y);
    json!({ "x": js_num(cx), "y": js_num(cy) })
}

// ---------------------------------------------------------------- nations
pub const NATION_PALETTE: [&str; 10] = [
    "#e5484d", "#f76b15", "#ffb224", "#46a758", "#12a594", "#0091ff", "#6e56cf", "#d6409f",
    "#8d6e63", "#697177",
];

fn as_record(raw: &Value) -> Option<Map<String, Value>> {
    match raw {
        Value::String(s) => serde_json::from_str::<Value>(s)
            .ok()
            .and_then(|v| v.as_object().cloned()),
        Value::Object(map) => Some(map.clone()),
        _ => None,
    }
}

fn parse_nation(raw: &Value) -> Option<Value> {
    let v = raw.as_object()?;
    let guild_id = v.get("guildId").and_then(|x| x.as_str())?;
    if guild_id.is_empty() || !guild_id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let name = v.get("name").and_then(|x| x.as_str())?;
    if name.is_empty() {
        return None;
    }
    let color = v.get("color").and_then(|x| x.as_str())?;
    if !NATION_PALETTE.contains(&color) {
        return None;
    }
    let king_key = v.get("kingKey").and_then(|x| x.as_str())?;
    if king_key.is_empty() {
        return None;
    }
    let cap = v.get("capital").and_then(|x| x.as_object())?;
    let cx = cap.get("x").and_then(|x| x.as_f64())?;
    let cy = cap.get("y").and_then(|x| x.as_f64())?;
    if !cx.is_finite() || !cy.is_finite() {
        return None;
    }
    let (cx, cy) = (cx.floor() as i64, cy.floor() as i64);
    if cx.abs() > WORLD_COORD_LIMIT || cy.abs() > WORLD_COORD_LIMIT {
        return None;
    }
    let created_at = v.get("createdAt").and_then(|x| x.as_f64())?;
    if !created_at.is_finite() {
        return None;
    }
    Some(json!({
        "guildId": guild_id, "name": name, "color": color, "kingKey": king_key,
        "capital": { "x": cx, "y": cy }, "createdAt": js_num(created_at),
    }))
}

/// nations.ts の parseNationsState（2値から復元）。
pub fn parse_nations_state(raw_nations: &Value, raw_members: &Value) -> Value {
    let mut nations = Map::new();
    let mut members = Map::new();
    if let Some(wrapped) = as_record(raw_nations) {
        if wrapped.get("v").and_then(|v| v.as_i64()) == Some(2) {
            if let Some(nations_raw) = wrapped.get("nations").and_then(|v| v.as_object()) {
                for raw in nations_raw.values() {
                    if let Some(nation) = parse_nation(raw) {
                        let gid = nation
                            .get("guildId")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        nations.insert(gid, nation);
                    }
                }
            }
        }
    }
    if let Some(members_raw) = as_record(raw_members) {
        for (owner_key, raw) in members_raw {
            let Some(v) = raw.as_object() else { continue };
            let Some(nation_id) = v.get("nationId").and_then(|x| x.as_str()) else {
                continue;
            };
            if !nations.contains_key(nation_id) {
                continue;
            }
            let role = v.get("role").and_then(|x| x.as_str()).unwrap_or("");
            if !["king", "minister", "citizen"].contains(&role) {
                continue;
            }
            members.insert(owner_key, json!({ "nationId": nation_id, "role": role }));
        }
    }
    json!({ "nations": nations, "members": members })
}

// ---------------------------------------------------------------- nation-settings
pub const TAX_RATE_DEFAULT: f64 = 0.05;
pub const TAX_RATE_MAX: f64 = 0.1;
pub const ENTRY_FEE_MAX: i64 = 100_000;
pub const EXIT_FEE_RATE_MAX: f64 = 0.8;

pub fn default_nation_settings() -> Value {
    json!({
        "taxRate": TAX_RATE_DEFAULT, "visibility": "open", "ministers": [],
        "taxCollected": 0, "entryFee": 0, "exitFeeRate": 0, "feesCollected": 0,
        "treasury": 0, "updatedAt": 0,
    })
}

fn normalize_tax_rate(raw: Option<&Value>) -> f64 {
    match raw.and_then(|v| v.as_f64()).filter(|n| n.is_finite()) {
        Some(n) if (0.0..=TAX_RATE_MAX).contains(&n) => (n * 1000.0).round() / 1000.0,
        _ => TAX_RATE_DEFAULT,
    }
}

fn normalize_entry_fee(raw: Option<&Value>) -> i64 {
    match raw.and_then(|v| v.as_f64()).filter(|n| n.is_finite()) {
        Some(n) if (0.0..=ENTRY_FEE_MAX as f64).contains(&n) => n.floor() as i64,
        _ => 0,
    }
}

fn normalize_exit_fee_rate(raw: Option<&Value>) -> f64 {
    match raw.and_then(|v| v.as_f64()).filter(|n| n.is_finite()) {
        Some(n) if (0.0..=EXIT_FEE_RATE_MAX).contains(&n) => (n * 1000.0).round() / 1000.0,
        _ => 0.0,
    }
}

/// nation-settings.ts の parseNationSettings。
pub fn parse_nation_settings(raw: &Value) -> Value {
    let mut out = default_nation_settings();
    let Some(v) = as_record(raw) else {
        return out;
    };
    let obj = out.as_object_mut().unwrap();
    obj.insert(
        "taxRate".into(),
        js_num(normalize_tax_rate(v.get("taxRate"))),
    );
    if v.get("visibility").and_then(|x| x.as_str()) == Some("private") {
        obj.insert("visibility".into(), json!("private"));
    }
    if let Some(list) = v.get("ministers").and_then(|x| x.as_array()) {
        let mut ministers: Vec<Value> = Vec::new();
        for key in list {
            let Some(k) = key.as_str() else { continue };
            if k.is_empty() || k.len() > 64 || ministers.iter().any(|m| m.as_str() == Some(k)) {
                continue;
            }
            ministers.push(json!(k));
            if ministers.len() >= 200 {
                break;
            }
        }
        obj.insert("ministers".into(), Value::Array(ministers));
    }
    for key in ["taxCollected", "feesCollected", "treasury", "updatedAt"] {
        if let Some(n) = v
            .get(key)
            .and_then(|x| x.as_f64())
            .filter(|n| n.is_finite() && *n > 0.0)
        {
            obj.insert(key.into(), json!(n.floor() as i64));
        }
    }
    obj.insert(
        "entryFee".into(),
        json!(normalize_entry_fee(v.get("entryFee"))),
    );
    obj.insert(
        "exitFeeRate".into(),
        js_num(normalize_exit_fee_rate(v.get("exitFeeRate"))),
    );
    out
}

/// 国の税率（未設定なら既定 5%）。
pub fn tax_rate_of(settings: &Value) -> f64 {
    settings
        .get("taxRate")
        .and_then(|v| v.as_f64())
        .unwrap_or(TAX_RATE_DEFAULT)
}

/// その国の現在の国民の所有者キー集合。
pub fn member_keys_of(state: &Value, guild_id: &str) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(members) = state.get("members").and_then(|v| v.as_object()) {
        for (owner_key, m) in members {
            if m.get("nationId").and_then(|v| v.as_str()) == Some(guild_id) {
                keys.push(owner_key.clone());
            }
        }
    }
    keys
}

/// nation-settings.ts の resolveMemberRole。戻り値: 役職文字列（国民でなければ None）。
pub fn resolve_member_role(
    nation: &Value,
    settings: &Value,
    owner_key: &str,
    stored_role: &str,
    member_keys: &[String],
) -> Option<String> {
    if !member_keys.iter().any(|k| k == owner_key) {
        return None;
    }
    if nation.get("kingKey").and_then(|v| v.as_str()) == Some(owner_key) {
        return Some("king".to_string());
    }
    let appointed = settings
        .get("ministers")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter().any(|k| {
                k.as_str() == Some(owner_key)
                    && member_keys.iter().any(|mk| mk == k.as_str().unwrap_or(""))
            })
        })
        .unwrap_or(false);
    let discord_minister = stored_role == "minister";
    if appointed || discord_minister {
        return Some("minister".to_string());
    }
    Some("citizen".to_string())
}

// ---------------------------------------------------------------- chat イベント
pub const CHAT_EVENT_TEXT_MAX: usize = 240;
pub const CHAT_NAME_MAX: usize = 24;

fn channel_id_valid(s: &str) -> bool {
    (17..=20).contains(&s.len()) && s.chars().all(|c| c.is_ascii_digit())
}

/// chat.ts の sanitizeEventText。
pub fn sanitize_event_text(raw: &str) -> Option<String> {
    let cleaned = strip_controls(raw);
    let trimmed = cleaned.trim();
    let mut text = String::new();
    let mut last_space = false;
    for c in trimmed.chars() {
        if c.is_whitespace() {
            if !last_space {
                text.push(' ');
            }
            last_space = true;
        } else {
            text.push(c);
            last_space = false;
        }
    }
    if text.is_empty() {
        return None;
    }
    Some(text.chars().take(CHAT_EVENT_TEXT_MAX).collect())
}

/// chat.ts の sanitizeChatName。
pub fn sanitize_chat_name(raw: &str) -> String {
    js_slice(strip_controls(raw).trim(), CHAT_NAME_MAX)
}

/// chat.ts の parseUnionChatSettings。
pub fn parse_union_chat_settings(raw: &Value) -> Value {
    let fallback = json!({ "mode": "none", "channelId": null, "updatedAt": 0 });
    let Some(v) = raw.as_object() else {
        return fallback;
    };
    let updated_at = v
        .get("updatedAt")
        .and_then(|x| x.as_f64())
        .filter(|n| n.is_finite())
        .unwrap_or(0.0);
    let events = if v.get("events").and_then(|x| x.as_bool()) == Some(false) {
        json!({ "events": false })
    } else {
        json!({})
    };
    let with_events = |mut base: Map<String, Value>| -> Value {
        if let Some(obj) = events.as_object() {
            for (k, val) in obj {
                base.insert(k.clone(), val.clone());
            }
        }
        Value::Object(base)
    };
    let mode = v.get("mode").and_then(|x| x.as_str()).unwrap_or("");
    if mode == "global" || mode == "none" {
        let mut base = Map::new();
        base.insert("mode".into(), json!(mode));
        base.insert("channelId".into(), Value::Null);
        base.insert("updatedAt".into(), js_num(updated_at));
        return with_events(base);
    }
    if mode == "channel" {
        if let Some(cid) = v.get("channelId").and_then(|x| x.as_str()) {
            if channel_id_valid(cid) {
                let mut base = Map::new();
                base.insert("mode".into(), json!("channel"));
                base.insert("channelId".into(), json!(cid));
                base.insert("updatedAt".into(), js_num(updated_at));
                return with_events(base);
            }
        }
        let mut base = fallback.as_object().cloned().unwrap_or_default();
        if let Some(obj) = events.as_object() {
            for (k, val) in obj {
                base.insert(k.clone(), val.clone());
            }
        }
        return Value::Object(base);
    }
    if let Some(cid) = v.get("chatChannelId").and_then(|x| x.as_str()) {
        if channel_id_valid(cid) {
            let mut base = Map::new();
            base.insert("mode".into(), json!("channel"));
            base.insert("channelId".into(), json!(cid));
            base.insert("updatedAt".into(), js_num(updated_at));
            return with_events(base);
        }
    }
    fallback
}

/// discord-directory.ts の parseDiscordDirectory から globalChatChannelId だけを引く。
pub fn discord_directory_global_channel(raw: &Value) -> Option<String> {
    let v = raw.as_object()?;
    v.get("channels").and_then(|c| c.as_array())?;
    let cid = v.get("globalChatChannelId").and_then(|x| x.as_str())?;
    if channel_id_valid(cid) {
        Some(cid.to_string())
    } else {
        None
    }
}

/// discord-directory.ts の resolveLinkedChannelId。
pub fn resolve_linked_channel_id(
    settings: &Value,
    directory_global: Option<&str>,
) -> Option<String> {
    let mode = settings.get("mode").and_then(|v| v.as_str()).unwrap_or("");
    match mode {
        "channel" => settings
            .get("channelId")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        "global" => directory_global.map(str::to_string),
        _ => None,
    }
}

// ---------------------------------------------------------------- ground-items
pub const GROUND_ITEMS_CAP: usize = 200;
pub const GROUND_ITEM_TTL_MS: i64 = 24 * 60 * 60 * 1000;

fn parse_ground_item(raw: &Value) -> Option<Value> {
    let v = raw.as_object()?;
    let id = v.get("id").and_then(|x| x.as_str())?;
    if id.is_empty() || id.len() > 64 {
        return None;
    }
    let item_id = v.get("itemId").and_then(|x| x.as_str())?;
    if item_id.is_empty() {
        return None;
    }
    let count = v.get("count").and_then(|x| x.as_f64())?;
    let x = v.get("x").and_then(|n| n.as_f64())?;
    let y = v.get("y").and_then(|n| n.as_f64())?;
    let at = v.get("at").and_then(|n| n.as_f64())?;
    if !count.is_finite() || !x.is_finite() || !y.is_finite() || !at.is_finite() {
        return None;
    }
    let c = count.floor() as i64;
    if c < 1 {
        return None;
    }
    Some(json!({
        "id": id, "itemId": item_id, "count": c,
        "x": x.floor() as i64, "y": y.floor() as i64, "at": at.floor() as i64,
    }))
}

/// ground-items.ts の parseGroundItems。
pub fn parse_ground_items(raw: &Value) -> Vec<Value> {
    let Some(arr) = raw.get("items").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    arr.iter().filter_map(parse_ground_item).collect()
}

pub fn serialize_ground_items(items: &[Value]) -> String {
    json!({ "items": items }).to_string()
}

/// ground-items.ts の addGroundItem。
pub fn add_ground_item(items: &[Value], item: Value, now: i64) -> Vec<Value> {
    let mut next: Vec<Value> = items
        .iter()
        .filter(|i| {
            let at = i.get("at").and_then(|v| v.as_i64()).unwrap_or(0);
            now - at < GROUND_ITEM_TTL_MS
        })
        .cloned()
        .collect();
    next.push(item);
    if next.len() > GROUND_ITEMS_CAP {
        next.drain(..next.len() - GROUND_ITEMS_CAP);
    }
    next
}

/// 空間キーの検証（ground-items-online の isValidGroundSpace）。
pub fn is_valid_ground_space(space: &str) -> bool {
    !space.is_empty()
        && space.len() <= 64
        && space
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_:,-".contains(c))
}

// ---------------------------------------------------------------- metrics
/// metrics.ts の parseDayMetrics（guildShopVolume の加算に必要な範囲）。
pub fn parse_day_metrics(raw: &Value, date: &str) -> Value {
    let mut out = json!({
        "date": date, "dau": [], "peak": 0, "blocksPlaced": 0, "harvests": 0,
        "chatsNear": 0, "chatsGlobal": 0, "chatsUnion": 0, "guildShopVolume": 0,
        "unionMembers": 0,
    });
    let value: Value = match raw {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        other => other.clone(),
    };
    let Some(v) = value.as_object() else {
        return out;
    };
    let num = |key: &str| -> i64 {
        v.get(key)
            .and_then(|x| x.as_f64())
            .filter(|n| n.is_finite() && *n > 0.0)
            .map(|n| n.floor() as i64)
            .unwrap_or(0)
    };
    if let Some(obj) = out.as_object_mut() {
        if let Some(dau) = v.get("dau").and_then(|x| x.as_array()) {
            let list: Vec<Value> = dau
                .iter()
                .filter(|k| k.is_string())
                .take(2000)
                .cloned()
                .collect();
            obj.insert("dau".into(), Value::Array(list));
        }
        for key in [
            "peak",
            "blocksPlaced",
            "harvests",
            "chatsNear",
            "chatsGlobal",
            "chatsUnion",
            "guildShopVolume",
            "unionMembers",
        ] {
            obj.insert(key.into(), json!(num(key)));
        }
    }
    out
}

// ---------------------------------------------------------------- tiles（要部）
/// tiles.ts の parseTileOverride から block / until / ownerId だけを復元する
/// （屋台の設置者照合に必要な範囲。block の検証規則は原本どおり）。
pub fn parse_tile_override_block(raw: &Value) -> Option<Value> {
    let value: Value = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let v = value.as_object()?;
    let owner_id = v.get("ownerId").and_then(|x| x.as_str())?;
    if owner_id.is_empty() {
        return None;
    }
    let mut out = Map::new();
    out.insert("ownerId".into(), json!(owner_id));
    if let Some(until) = v.get("until").and_then(|x| x.as_f64()) {
        if until.is_finite() {
            out.insert("until".into(), js_num(until));
        }
    }
    if let Some(block_raw) = v.get("block") {
        if let Some(block) = parse_placed_block(block_raw) {
            out.insert("block".into(), block);
        }
    }
    Some(Value::Object(out))
}

fn parse_placed_block(raw: &Value) -> Option<Value> {
    let v = raw.as_object()?;
    let item_id = v.get("itemId").and_then(|x| x.as_str())?;
    let def = item_by_id_str(item_id)?;
    let category = def.get("category").and_then(|x| x.as_str()).unwrap_or("");
    let facility = def.get("facility").and_then(|x| x.as_bool()) == Some(true);
    if category != "block" && !facility {
        return None;
    }
    let owner_id = v.get("ownerId").and_then(|x| x.as_str())?;
    if owner_id.is_empty() {
        return None;
    }
    let mut out = Map::new();
    out.insert("itemId".into(), json!(item_id));
    out.insert("ownerId".into(), json!(owner_id));
    if let Some(hp) = v.get("hp").and_then(|x| x.as_f64()) {
        if hp.is_finite() && hp > 0.0 {
            out.insert("hp".into(), json!(hp.floor() as i64));
        }
    }
    if let Some(fort) = v.get("fort").and_then(|x| x.as_f64()) {
        if fort.is_finite() && fort > 0.0 {
            // FORTIFY_MAX_BONUS は tiles.ts の定数（原本値 100）
            out.insert("fort".into(), json!((fort.floor() as i64).min(100)));
        }
    }
    Some(Value::Object(out))
}

/// tiles.ts の isOverrideActive。
pub fn is_override_active(ov: &Value, now: i64) -> bool {
    match ov.get("until").and_then(|v| v.as_f64()) {
        Some(until) => until > now as f64,
        None => true,
    }
}

/// tiles.ts の PLACED_STATION_KINDS / placedStationKinds。
pub fn placed_station_kinds(item_id: Option<&str>) -> &'static [&'static str] {
    match item_id {
        Some("workbench") => &["craft"],
        Some("smithing_table") => &["craft", "enhance"],
        Some("anvil") => &["enhance"],
        Some("furnace") => &["smelt"],
        Some("campfire") | Some("cooking_pot") => &["cook"],
        Some("loom") => &["weave"],
        _ => &[],
    }
}

// ---------------------------------------------------------------- union-goals
pub const UNION_GOALS: [(&str, &str, i64); 3] = [
    ("gather", "開拓協力（採集・釣り・建築）", 40),
    ("craft", "工房協力（合成・精錬・調理）", 25),
    ("combat", "討伐協力（魔物撃破）", 30),
];

/// union-goals.ts の goalWeekKeyOf（その週の月曜をキーにする）。
pub fn goal_week_key_of(now_ms: i64) -> String {
    let days = now_ms.div_euclid(86_400_000);
    // 1970-01-01 は木曜。getUTCDay: 日=0..土=6 → 月=1..日=7 へ
    let dow = (days + 4).rem_euclid(7); // 0=日
    let day_num = if dow == 0 { 7 } else { dow };
    let monday = days - (day_num - 1);
    let (y, m, d) = crate::weblib::civil_from_days(monday);
    format!("{y}-W{m:02}{d:02}")
}

fn empty_union_goals_state(week: &str, total_completed: i64) -> Value {
    json!({
        "week": week,
        "progress": { "gather": 0, "craft": 0, "combat": 0 },
        "completed": {},
        "totalCompleted": total_completed,
    })
}

/// union-goals.ts の parseUnionGoalsState。
pub fn parse_union_goals_state(raw: &Value, now_ms: i64) -> Value {
    let current_week = goal_week_key_of(now_ms);
    let value: Value = match raw {
        Value::String(s) => match serde_json::from_str(s) {
            Ok(v) => v,
            Err(_) => return empty_union_goals_state(&current_week, 0),
        },
        other => other.clone(),
    };
    let Some(v) = value.as_object() else {
        return empty_union_goals_state(&current_week, 0);
    };
    let total_completed = v
        .get("totalCompleted")
        .and_then(|x| x.as_f64())
        .filter(|n| n.is_finite() && *n > 0.0)
        .map(|n| n.floor() as i64)
        .unwrap_or(0);
    if v.get("week").and_then(|x| x.as_str()) != Some(current_week.as_str()) {
        return empty_union_goals_state(&current_week, total_completed);
    }
    let num = |obj: Option<&Value>, key: &str| -> i64 {
        obj.and_then(|o| o.get(key))
            .and_then(|x| x.as_f64())
            .filter(|n| n.is_finite() && *n > 0.0)
            .map(|n| n.floor() as i64)
            .unwrap_or(0)
    };
    let prog_raw = v.get("progress");
    let comp_raw = v.get("completed");
    let mut completed = Map::new();
    for (id, _, _) in UNION_GOALS {
        let at = num(comp_raw, id);
        if at > 0 {
            completed.insert(id.to_string(), json!(at));
        }
    }
    json!({
        "week": current_week,
        "progress": {
            "gather": num(prog_raw, "gather"),
            "craft": num(prog_raw, "craft"),
            "combat": num(prog_raw, "combat"),
        },
        "completed": completed,
        "totalCompleted": total_completed,
    })
}

/// union-goals.ts の applyUnionGoalProgress。
/// 戻り値: (次状態, 新規達成した目標 (id, name) Option)。
pub fn apply_union_goal_progress(
    state: &Value,
    now_ms: i64,
    kind: &str,
    delta: i64,
) -> (Value, Option<(&'static str, &'static str)>) {
    let amount = delta.max(0);
    let week = goal_week_key_of(now_ms);
    let total_completed = state
        .get("totalCompleted")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let base = if state.get("week").and_then(|v| v.as_str()) == Some(week.as_str()) {
        state.clone()
    } else {
        empty_union_goals_state(&week, total_completed)
    };
    if amount <= 0 {
        return (base, None);
    }
    let Some(def) = UNION_GOALS.iter().find(|(id, _, _)| *id == kind) else {
        return (base, None);
    };
    let cur = base
        .get("progress")
        .and_then(|p| p.get(kind))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let next_val = (def.2 * 20).min(cur + amount);
    let already_done = base
        .get("completed")
        .and_then(|c| c.get(kind))
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        > 0;
    let completed_now = !already_done && next_val >= def.2;
    let mut next = base.clone();
    if let Some(obj) = next.as_object_mut() {
        if let Some(progress) = obj.get_mut("progress").and_then(|p| p.as_object_mut()) {
            progress.insert(kind.to_string(), json!(next_val));
        }
        if completed_now {
            if let Some(completed) = obj.get_mut("completed").and_then(|c| c.as_object_mut()) {
                completed.insert(kind.to_string(), json!(now_ms));
            }
            obj.insert("totalCompleted".to_string(), json!(total_completed + 1));
        }
    }
    (
        next,
        if completed_now {
            Some((def.0, def.1))
        } else {
            None
        },
    )
}
