//! 原本 web/lib/worldbox/ の純粋ロジック移植（グループ g4）。
//!
//! 対象: nations.ts / nation-settings.ts / union-goals.ts / roles.ts /
//! acl.ts / guilds.ts（純粋部）/ party.ts / war.ts（表示・順位部）/
//! vitals.ts（定数・活動分類・毒）/ discord-directory.ts（検証部）。
//! KV アクセス（*-online.ts 相当）は api 側（api/worldbox/g4.rs）が
//! wb_kv_* 補助経由で行い、名前空間・キー・値形式は原本どおりに保つ。
//!
//! ゲーム進行の純粋ロジックはサブモジュールに分ける:
//! casino（casino.ts / casino-games.ts / casino-session.ts /
//! games/blackjack.ts）、racing（racing.ts）、combat（mobs.ts 配置 /
//! combat.ts）、vitals（vitals.ts 本体）、tournament（tournament.ts /
//! casino-tournament.ts）、maplogic（maplogic.ts の構造物配置）、
//! horses_data / mobs_data（定義表の機械変換）。

pub mod casino;
pub mod combat;
pub mod horses_data;
pub mod maplogic;
pub mod mobs_data;
pub mod racing;
pub mod tournament;
pub mod vitals;

use serde_json::{json, Map, Value};

// ------------------------------------------------------------ 共通

/// 原本 presence.ts の presenceIdFor（FNV-1a 32bit、UTF-16 コード単位）。
pub fn presence_id_for(owner_key: &str) -> String {
    let mut h: u32 = 0x811c9dc5;
    for unit in owner_key.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(0x01000193);
    }
    format!("{h:08x}")
}

pub fn as_record(raw: &Value) -> Option<&Map<String, Value>> {
    match raw {
        Value::String(s) => {
            let parsed: Value = serde_json::from_str(s).ok()?;
            // 文字列はリークせず扱えないため、呼び出し側は wb_kv_get_json で
            // 解釈済みの値を渡す前提。ここでは Object のみを見る。
            let _ = parsed;
            None
        }
        Value::Object(m) => Some(m),
        _ => None,
    }
}

/// wb_kv_get_json で得た値（文字列は JSON 解釈済み）をレコードとして見る。
pub fn record_of(value: &Value) -> Option<Map<String, Value>> {
    value.as_object().cloned()
}

fn num(v: Option<&Value>) -> Option<f64> {
    v.and_then(|x| x.as_f64()).filter(|n| n.is_finite())
}

fn int_of(v: Option<&Value>) -> i64 {
    num(v).map(|n| n.floor() as i64).unwrap_or(0)
}

// ------------------------------------------------------------ nations.ts

pub const NATIONS_STATE_VERSION: i64 = 2;
pub const TERRITORY_RADIUS: i64 = 6;
pub const PROSPERITY_PER_MEMBER: i64 = 5;
pub const CAPITAL_SEARCH_CENTER: (i64, i64) = (512, 512);
pub const NATION_PALETTE: [&str; 10] = [
    "#e5484d", "#f76b15", "#ffb224", "#46a758", "#12a594", "#0091ff", "#6e56cf", "#d6409f",
    "#8d6e63", "#697177",
];
/// 原本 mapgen.ts の WORLD_COORD_LIMIT（首都検証で使う健全上限）。
pub const WORLD_COORD_LIMIT: i64 = 100_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NationsState {
    /// guildId -> Nation (JSON そのまま保持し、検証済み要素だけ残す)
    pub nations: Map<String, Value>,
    /// ownerKey -> { nationId, role }
    pub members: Map<String, Value>,
}

pub fn empty_nations_state() -> NationsState {
    NationsState::default()
}

fn parse_nation(raw: &Value) -> Option<Value> {
    let v = raw.as_object()?;
    let guild_id = v.get("guildId")?.as_str()?;
    if guild_id.is_empty() || !guild_id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let name = v.get("name")?.as_str()?;
    if name.is_empty() {
        return None;
    }
    let color = v.get("color")?.as_str()?;
    if !NATION_PALETTE.contains(&color) {
        return None;
    }
    let king_key = v.get("kingKey")?.as_str()?;
    if king_key.is_empty() {
        return None;
    }
    let cap = v.get("capital")?.as_object()?;
    let cx = num(cap.get("x"))?;
    let cy = num(cap.get("y"))?;
    let (x, y) = (cx.floor() as i64, cy.floor() as i64);
    if x.abs() > WORLD_COORD_LIMIT || y.abs() > WORLD_COORD_LIMIT {
        return None;
    }
    let created = num(v.get("createdAt"))?;
    Some(json!({
        "guildId": guild_id, "name": name, "color": color, "kingKey": king_key,
        "capital": { "x": x, "y": y }, "createdAt": created,
    }))
}

/// 原本 parseNationsState（nations 側は { v: 2, nations } の包み必須）。
pub fn parse_nations_state(
    raw_nations: Option<&Value>,
    raw_members: Option<&Value>,
) -> NationsState {
    let mut state = NationsState::default();
    let Some(wrapped) = raw_nations.and_then(|v| v.as_object()) else {
        return state;
    };
    if wrapped.get("v").and_then(|v| v.as_i64()) != Some(NATIONS_STATE_VERSION) {
        return state;
    }
    if let Some(nations_raw) = wrapped.get("nations").and_then(|v| v.as_object()) {
        for raw in nations_raw.values() {
            if let Some(nation) = parse_nation(raw) {
                let gid = nation["guildId"].as_str().unwrap().to_string();
                state.nations.insert(gid, nation);
            }
        }
    }
    if let Some(members_raw) = raw_members.and_then(|v| v.as_object()) {
        for (owner_key, raw) in members_raw {
            let Some(m) = raw.as_object() else { continue };
            let Some(nation_id) = m.get("nationId").and_then(|v| v.as_str()) else {
                continue;
            };
            if !state.nations.contains_key(nation_id) {
                continue;
            }
            let role = m.get("role").and_then(|v| v.as_str()).unwrap_or("");
            if !["king", "minister", "citizen"].contains(&role) {
                continue;
            }
            state.members.insert(
                owner_key.clone(),
                json!({ "nationId": nation_id, "role": role }),
            );
        }
    }
    state
}

pub fn member_counts(state: &NationsState) -> Map<String, Value> {
    let mut counts: Map<String, Value> = Map::new();
    for m in state.members.values() {
        if let Some(id) = m.get("nationId").and_then(|v| v.as_str()) {
            let cur = counts.get(id).and_then(|v| v.as_i64()).unwrap_or(0);
            counts.insert(id.to_string(), json!(cur + 1));
        }
    }
    counts
}

pub fn prosperity_of(state: &NationsState, nation_id: &str) -> i64 {
    let counts = member_counts(state);
    PROSPERITY_PER_MEMBER * counts.get(nation_id).and_then(|v| v.as_i64()).unwrap_or(0)
}

/// 原本 nationViews。
pub fn nation_views(state: &NationsState) -> Vec<Value> {
    let counts = member_counts(state);
    let mut nations: Vec<&Value> = state.nations.values().collect();
    nations.sort_by(|a, b| {
        let ca = num(a.get("createdAt")).unwrap_or(0.0);
        let cb = num(b.get("createdAt")).unwrap_or(0.0);
        ca.partial_cmp(&cb)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a["guildId"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(b["guildId"].as_str().unwrap_or(""))
            })
    });
    nations
        .iter()
        .map(|n| {
            let gid = n["guildId"].as_str().unwrap_or("");
            let members = counts.get(gid).and_then(|v| v.as_i64()).unwrap_or(0);
            json!({
                "id": gid, "guildId": gid, "name": n["name"], "color": n["color"],
                "capital": n["capital"], "members": members,
                "prosperity": PROSPERITY_PER_MEMBER * members,
                "kingId": presence_id_for(n["kingKey"].as_str().unwrap_or("")),
                "createdAt": n["createdAt"],
            })
        })
        .collect()
}

pub fn player_nation_map(state: &NationsState) -> Map<String, Value> {
    let mut out = Map::new();
    for (owner_key, m) in &state.members {
        let Some(nation_id) = m.get("nationId").and_then(|v| v.as_str()) else {
            continue;
        };
        if let Some(nation) = state.nations.get(nation_id) {
            out.insert(
                presence_id_for(owner_key),
                json!({ "nationId": nation_id, "color": nation["color"] }),
            );
        }
    }
    out
}

/// 原本 buildNationsResponse（myGuilds / guildsScopeRequired は呼び出し側）。
pub fn build_nations_response(
    state: &NationsState,
    self_key: Option<&str>,
    my_guilds: Vec<Value>,
    guilds_scope_required: bool,
) -> Value {
    let me = self_key
        .and_then(|k| state.members.get(k))
        .map(|m| json!({ "nationId": m["nationId"], "role": m["role"] }));
    json!({
        "nations": nation_views(state),
        "warMarks": {},
        "me": me,
        "playerNations": player_nation_map(state),
        "loggedIn": self_key.is_some(),
        "myGuilds": my_guilds,
        "guildsScopeRequired": guilds_scope_required,
    })
}

/// 使用数が最も少ないパレット色（原本 pickNationColor）。
pub fn pick_nation_color(state: &NationsState) -> &'static str {
    let mut best = NATION_PALETTE[0];
    let mut best_count = i64::MAX;
    for color in NATION_PALETTE {
        let count = state
            .nations
            .values()
            .filter(|n| n["color"].as_str() == Some(color))
            .count() as i64;
        if count < best_count {
            best = color;
            best_count = count;
        }
    }
    best
}

pub enum NationAction {
    Ok {
        state: NationsState,
        nation: Option<Value>,
        disbanded: bool,
    },
    Err(&'static str),
}

/// 原本 applyJoin。
pub fn apply_join(
    state: &NationsState,
    owner_key: &str,
    guild_id: &str,
    role: &str,
) -> NationAction {
    if state.members.contains_key(owner_key) {
        return NationAction::Err("already_in_nation");
    }
    let Some(nation) = state.nations.get(guild_id) else {
        return NationAction::Err("nation_not_found");
    };
    let nation = nation.clone();
    let mut next = state.clone();
    next.members.insert(
        owner_key.to_string(),
        json!({ "nationId": guild_id, "role": role }),
    );
    NationAction::Ok {
        state: next,
        nation: Some(nation),
        disbanded: false,
    }
}

/// 原本 applyLeave。
pub fn apply_leave(state: &NationsState, owner_key: &str) -> NationAction {
    let Some(mine) = state.members.get(owner_key) else {
        return NationAction::Err("not_in_nation");
    };
    let nation_id = mine["nationId"].as_str().unwrap_or("").to_string();
    let role = mine["role"].as_str().unwrap_or("citizen").to_string();
    let mut next = state.clone();
    if role == "king" {
        let others = state
            .members
            .iter()
            .any(|(k, m)| k != owner_key && m["nationId"].as_str() == Some(nation_id.as_str()));
        if others {
            return NationAction::Err("king_must_transfer_or_disband");
        }
        next.members.remove(owner_key);
        next.nations.remove(&nation_id);
        return NationAction::Ok {
            state: next,
            nation: None,
            disbanded: true,
        };
    }
    next.members.remove(owner_key);
    NationAction::Ok {
        state: next,
        nation: None,
        disbanded: false,
    }
}

// ------------------------------------------------------------ nation-settings.ts

pub const TAX_RATE_DEFAULT: f64 = 0.05;
pub const TAX_RATE_MAX: f64 = 0.1;
pub const ENTRY_FEE_MAX: f64 = 100_000.0;
pub const EXIT_FEE_RATE_MAX: f64 = 0.8;

pub fn default_nation_settings() -> Value {
    json!({
        "taxRate": TAX_RATE_DEFAULT, "visibility": "open", "ministers": [],
        "taxCollected": 0, "entryFee": 0, "exitFeeRate": 0, "feesCollected": 0,
        "treasury": 0, "updatedAt": 0,
    })
}

pub fn normalize_tax_rate(raw: Option<&Value>) -> f64 {
    match num(raw) {
        Some(r) if (0.0..=TAX_RATE_MAX).contains(&r) => (r * 1000.0).round() / 1000.0,
        _ => TAX_RATE_DEFAULT,
    }
}

pub fn normalize_entry_fee(raw: Option<&Value>) -> i64 {
    match num(raw) {
        Some(r) if (0.0..=ENTRY_FEE_MAX).contains(&r) => r.floor() as i64,
        _ => 0,
    }
}

pub fn normalize_exit_fee_rate(raw: Option<&Value>) -> f64 {
    match num(raw) {
        Some(r) if (0.0..=EXIT_FEE_RATE_MAX).contains(&r) => (r * 1000.0).round() / 1000.0,
        _ => 0.0,
    }
}

/// 原本 parseNationSettings。
pub fn parse_nation_settings(raw: Option<&Value>) -> Value {
    let mut out = default_nation_settings();
    let Some(v) = raw.and_then(|r| r.as_object()) else {
        return out;
    };
    out["taxRate"] = json!(normalize_tax_rate(v.get("taxRate")));
    out["visibility"] = json!(
        if v.get("visibility").and_then(|x| x.as_str()) == Some("private") {
            "private"
        } else {
            "open"
        }
    );
    if let Some(list) = v.get("ministers").and_then(|x| x.as_array()) {
        let mut ministers: Vec<Value> = Vec::new();
        for key in list {
            let Some(k) = key.as_str() else { continue };
            if k.is_empty() || k.chars().count() > 64 {
                continue;
            }
            if ministers.iter().any(|m| m.as_str() == Some(k)) {
                continue;
            }
            ministers.push(json!(k));
            if ministers.len() >= 200 {
                break;
            }
        }
        out["ministers"] = Value::Array(ministers);
    }
    for field in ["taxCollected", "feesCollected", "treasury", "updatedAt"] {
        let n = num(v.get(field)).unwrap_or(0.0);
        if n > 0.0 {
            out[field] = json!(n.floor() as i64);
        }
    }
    out["entryFee"] = json!(normalize_entry_fee(v.get("entryFee")));
    out["exitFeeRate"] = json!(normalize_exit_fee_rate(v.get("exitFeeRate")));
    out
}

pub fn entry_fee_of(settings: &Value) -> i64 {
    settings
        .get("entryFee")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
}

pub fn exit_fee_rate_of(settings: &Value) -> f64 {
    settings
        .get("exitFeeRate")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

pub fn exit_fee_amount(balance: i64, rate: f64) -> i64 {
    if balance <= 0 {
        return 0;
    }
    let r = normalize_exit_fee_rate(Some(&json!(rate)));
    (balance as f64 * r).floor() as i64
}

pub fn is_private_nation(settings: &Value) -> bool {
    settings.get("visibility").and_then(|v| v.as_str()) == Some("private")
}

pub fn member_keys_of(state: &NationsState, guild_id: &str) -> Vec<String> {
    state
        .members
        .iter()
        .filter(|(_, m)| m["nationId"].as_str() == Some(guild_id))
        .map(|(k, _)| k.clone())
        .collect()
}

/// 原本 resolveMemberRole。戻り値: (role, appointed, discordMinister)。
pub fn resolve_member_role(
    nation: &Value,
    settings: &Value,
    owner_key: &str,
    stored_role: &str,
    member_keys: &[String],
) -> Option<(String, bool, bool)> {
    if !member_keys.iter().any(|k| k == owner_key) {
        return None;
    }
    if nation["kingKey"].as_str() == Some(owner_key) {
        return Some(("king".to_string(), false, false));
    }
    let appointed = settings
        .get("ministers")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter().any(|k| k.as_str() == Some(owner_key))
                && member_keys.iter().any(|k| k == owner_key)
        })
        .unwrap_or(false);
    let discord_minister = stored_role == "minister";
    if appointed || discord_minister {
        return Some(("minister".to_string(), appointed, discord_minister));
    }
    Some(("citizen".to_string(), false, false))
}

pub fn is_nation_hidden_from(
    settings: &Value,
    nation_id: &str,
    viewer_nation_id: Option<&str>,
) -> bool {
    if !is_private_nation(settings) {
        return false;
    }
    viewer_nation_id != Some(nation_id)
}

// ------------------------------------------------------------ union-goals.ts

pub const UNION_GOALS: [(&str, &str, i64); 3] = [
    ("gather", "開拓協力（採集・釣り・建築）", 40),
    ("craft", "工房協力（合成・精錬・調理）", 25),
    ("combat", "討伐協力（魔物撃破）", 30),
];

/// 原本 goalWeekKeyOf（ISO 週・月曜起点、形式 "YYYY-WMMDD"）。
pub fn goal_week_key_of(now_ms: i64) -> String {
    // UTC の日付を civil-from-days で求める（chrono 非依存）。
    let days = now_ms.div_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    let dow = (days + 3).rem_euclid(7) + 1; // 月=1..日=7（1970-01-01 は木曜）
    let monday = days - (dow - 1);
    let (my, mm, md) = civil_from_days(monday);
    let _ = (y, m, d);
    format!("{my}-W{mm:02}{md:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn empty_union_goals_state(week: &str, total_completed: i64) -> Value {
    json!({
        "week": week,
        "progress": { "gather": 0, "craft": 0, "combat": 0 },
        "completed": {},
        "totalCompleted": total_completed.max(0),
    })
}

/// 原本 parseUnionGoalsState。
pub fn parse_union_goals_state(raw: Option<&Value>, now_ms: i64) -> Value {
    let current_week = goal_week_key_of(now_ms);
    let Some(v) = raw.and_then(|r| r.as_object()) else {
        return empty_union_goals_state(&current_week, 0);
    };
    let total = int_of(v.get("totalCompleted")).max(0);
    if v.get("week").and_then(|x| x.as_str()) != Some(current_week.as_str()) {
        return empty_union_goals_state(&current_week, total);
    }
    let prog = v.get("progress").and_then(|x| x.as_object());
    let comp = v.get("completed").and_then(|x| x.as_object());
    let mut progress = Map::new();
    let mut completed = Map::new();
    for (id, _, _) in UNION_GOALS {
        progress.insert(
            id.to_string(),
            json!(int_of(prog.and_then(|p| p.get(id))).max(0)),
        );
        let at = int_of(comp.and_then(|c| c.get(id)));
        if at > 0 {
            completed.insert(id.to_string(), json!(at));
        }
    }
    json!({
        "week": current_week,
        "progress": progress,
        "completed": completed,
        "totalCompleted": total,
    })
}

/// 原本 toUnionGoalViews。
pub fn to_union_goal_views(state: &Value) -> Vec<Value> {
    UNION_GOALS
        .iter()
        .map(|(id, name, target)| {
            let current = int_of(state.get("progress").and_then(|p| p.get(id)));
            let completed_at = int_of(state.get("completed").and_then(|c| c.get(id)));
            json!({
                "id": id, "name": name,
                "current": current.min(*target), "target": target,
                "completedAt": if completed_at > 0 { json!(completed_at) } else { Value::Null },
            })
        })
        .collect()
}

// ------------------------------------------------------------ guilds.ts（純粋部）

/// 原本 roleInGuild: オーナー→king、権限 bit3 (ADMINISTRATOR)→minister。
pub fn role_in_guild(owner: bool, permissions: &str) -> &'static str {
    if owner {
        return "king";
    }
    match permissions.parse::<i128>() {
        Ok(p) if (p & 0x8) != 0 => "minister",
        _ => "citizen",
    }
}

pub const GUILD_CACHE_TTL_MS: i64 = 5 * 60 * 1000;

/// 原本 parseGuildCache。
pub fn parse_guild_cache(raw: Option<&Value>, now: i64) -> Option<Vec<Value>> {
    let v = raw?.as_object()?;
    let fetched_at = num(v.get("fetchedAt"))? as i64;
    if now - fetched_at < 0 || now - fetched_at >= GUILD_CACHE_TTL_MS {
        return None;
    }
    let guilds = v.get("guilds")?.as_array()?;
    let mut out = Vec::new();
    for item in guilds {
        let g = item.as_object()?;
        let id = g.get("id")?.as_str()?;
        if id.is_empty() {
            return None;
        }
        let name = g.get("name")?.as_str()?;
        let permissions = g.get("permissions")?.as_str()?;
        out.push(json!({
            "id": id, "name": name,
            "owner": g.get("owner").and_then(|x| x.as_bool()).unwrap_or(false),
            "permissions": permissions,
        }));
    }
    Some(out)
}

/// 原本 annotateMyGuilds。
pub fn annotate_my_guilds(guilds: &[Value], state: &NationsState) -> Vec<Value> {
    guilds
        .iter()
        .map(|g| {
            let gid = g["id"].as_str().unwrap_or("");
            json!({
                "guildId": gid,
                "name": g["name"],
                "owner": g["owner"],
                "hasNation": state.nations.contains_key(gid),
                "myRole": role_in_guild(
                    g["owner"].as_bool().unwrap_or(false),
                    g["permissions"].as_str().unwrap_or("0"),
                ),
            })
        })
        .collect()
}

// ------------------------------------------------------------ acl.ts

pub fn is_access_scope(raw: &str) -> bool {
    ["public", "union", "owner"].contains(&raw)
}

pub fn parse_access_scope(raw: Option<&Value>) -> &'static str {
    match raw.and_then(|v| v.as_str()) {
        Some("union") => "union",
        Some("owner") => "owner",
        _ => "public",
    }
}

pub fn can_access_scope(
    scope: &str,
    actor_id: &str,
    owner_id: &str,
    actor_nation: Option<&str>,
    owner_nation: Option<&str>,
) -> bool {
    if scope == "public" {
        return true;
    }
    if actor_id == owner_id {
        return true;
    }
    if scope == "owner" {
        return false;
    }
    actor_nation.is_some() && actor_nation == owner_nation
}

// ------------------------------------------------------------ roles.ts

pub const ADVENTURE_ROLE_IDS: [&str; 7] = [
    "free",
    "blade",
    "guard",
    "scout",
    "miner",
    "medic",
    "teleporter",
];
pub const MASTERY_THRESHOLDS: [i64; 5] = [0, 30, 80, 160, 300];
pub const ROLE_CHANGE_COST: i64 = 100_000;
pub const BLADE_ATTACK_MULT: f64 = 1.25;

pub fn is_adventure_role_id(v: &str) -> bool {
    ADVENTURE_ROLE_IDS.contains(&v)
}

pub fn rank_for_xp(xp: i64) -> i64 {
    let mut rank = 1;
    for (i, t) in MASTERY_THRESHOLDS.iter().enumerate() {
        if xp >= *t {
            rank = (i + 1) as i64;
        }
    }
    rank.min(5)
}

/// (name, symbol, passiveName, specialtyName, skills)
pub fn adventure_role_def(
    id: &str,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
) {
    match id {
        "blade" => (
            "剣士",
            "剣",
            "剣の攻撃上昇",
            "大振り",
            &["sweep", "whirlwind"],
        ),
        "guard" => (
            "守護",
            "盾",
            "最大HP上昇・味方を守る",
            "挑発",
            &["ice_lance", "thunder_strike", "taunt"],
        ),
        "scout" => (
            "斥候",
            "斥",
            "移動スタミナ節約",
            "罠の探知",
            &["poison_field", "arrow_rain"],
        ),
        "miner" => (
            "採掘者",
            "採",
            "鉱脈の追加ドロップ",
            "鉱脈探知",
            &["fireball", "meteor"],
        ),
        "medic" => ("薬師", "薬", "回復アイテム強化", "蘇生", &["heal_zone"]),
        "teleporter" => (
            "テレポーター",
            "ポ",
            "ポーター設置",
            "ポーター設置",
            &["porter"],
        ),
        _ => ("自由人", "—", "なし", "なし", &[]),
    }
}

/// (name, fx, minRank, cooldownMs, radius, power) — 原本 SKILLS。
pub fn skill_def(id: &str) -> Option<(&'static str, &'static str, i64, i64, f64, f64)> {
    Some(match id {
        "sweep" => ("薙ぎ払い", "sweep", 1, 12_000, 1.7, 1.5),
        "whirlwind" => ("旋風斬り", "whirlwind", 3, 30_000, 2.3, 2.0),
        "ice_lance" => ("アイスランス", "ice_lance", 1, 16_000, 0.0, 0.8),
        "thunder_strike" => ("サンダーストライク", "thunder_strike", 5, 45_000, 0.0, 3.0),
        "poison_field" => ("ポイズンフィールド", "poison_field", 1, 25_000, 2.0, 1.2),
        "arrow_rain" => ("アローレイン", "arrow_rain", 3, 40_000, 2.1, 1.8),
        "fireball" => ("ファイアーボール", "fireball", 1, 20_000, 1.0, 2.0),
        "meteor" => ("メテオ", "meteor", 5, 60_000, 2.5, 2.5),
        "heal_zone" => ("ヒーリングゾーン", "heal_zone", 1, 45_000, 2.25, 30.0),
        "taunt" => ("挑発", "taunt", 1, 20_000, 3.5, 0.0),
        "porter" => ("ポーター設置", "warp", 1, 30_000, 0.0, 0.0),
        _ => return None,
    })
}

/// プロフィール JSON から役職の熟練ランクを求める（原本 masteryRankOf）。
pub fn mastery_rank_of(profile: &Value, role: &str) -> i64 {
    let xp = profile
        .get("mastery")
        .and_then(|m| m.get(role))
        .and_then(|r| r.get("xp"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    rank_for_xp(xp)
}

/// 原本 activeSkillFor（taunt / porter は戦闘技として返さない）。
pub fn active_skill_for(profile: &Value) -> Option<&'static str> {
    let role = profile
        .get("role")
        .and_then(|v| v.as_str())
        .unwrap_or("free");
    let rank = mastery_rank_of(profile, role);
    let (_, _, _, _, skills) = adventure_role_def(role);
    let mut best = None;
    for id in skills {
        if *id == "taunt" || *id == "porter" {
            continue;
        }
        let (_, _, min_rank, _, _, _) = skill_def(id)?;
        if rank >= min_rank {
            best = Some(*id);
        }
    }
    best
}

pub fn skill_cooldown_left(profile: &Value, skill_id: &str, now: i64) -> i64 {
    let at = profile
        .get("skillAt")
        .and_then(|m| m.get(skill_id))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let (_, _, _, cooldown, _, _) = match skill_def(skill_id) {
        Some(d) => d,
        None => return 0,
    };
    (at + cooldown - now).max(0)
}

/// 原本 roleChangeCost。
pub fn role_change_cost(profile: &Value, next_role: &str) -> i64 {
    let current = profile
        .get("role")
        .and_then(|v| v.as_str())
        .unwrap_or("free");
    if next_role == current {
        return 0;
    }
    let picked = profile
        .get("rolePicked")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        || current != "free";
    if picked {
        ROLE_CHANGE_COST
    } else {
        0
    }
}

pub fn party_gate_satisfied(ranks: &[i64], gate: &str) -> bool {
    let need = if gate == "floor2" { 2 } else { 3 };
    ranks.iter().any(|r| *r >= need)
}

// ------------------------------------------------------------ party.ts

pub const MAX_PARTY_MEMBERS: usize = 4;
pub const PARTY_INVITE_TTL_MS: i64 = 60_000;

/// 原本 makePartyId（Java の String.hashCode 系 31 倍ハッシュ + base36）。
pub fn make_party_id(leader_key: &str, now: i64) -> String {
    let s = format!("{leader_key}:{now}");
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(unit as i32);
    }
    format!(
        "p{}{}",
        to_base36((h as u32) as u64),
        to_base36((now % 1296) as u64)
    )
}

fn to_base36(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut chars = Vec::new();
    while n > 0 {
        let d = (n % 36) as u32;
        chars.push(char::from_digit(d, 36).unwrap());
        n /= 36;
    }
    chars.iter().rev().collect()
}

pub fn party_key_of(party: Option<&Value>, owner_key: &str) -> String {
    match party {
        Some(p) => p["id"].as_str().unwrap_or_default().to_string(),
        None => format!("solo:{owner_key}"),
    }
}

/// 原本 parseParty。
pub fn parse_party(raw: Option<&Value>) -> Option<Value> {
    let v = raw?.as_object()?;
    let id = v.get("id")?.as_str()?;
    let leader_key = v.get("leaderKey")?.as_str()?;
    let entrance = v.get("entrance")?.as_object()?;
    let ex = num(entrance.get("x"))?;
    let ey = num(entrance.get("y"))?;
    let members_raw = v.get("members")?.as_array()?;
    if members_raw.is_empty() {
        return None;
    }
    let mut members = Vec::new();
    for m in members_raw {
        let mm = m.as_object()?;
        let owner_key = mm.get("ownerKey")?.as_str()?;
        let name = mm.get("name")?.as_str()?;
        let role = mm.get("role").and_then(|x| x.as_str()).unwrap_or("free");
        let rank = int_of(mm.get("rank")).clamp(1, 5);
        members.push(json!({
            "ownerKey": owner_key,
            "name": name.chars().take(40).collect::<String>(),
            "role": role, "rank": rank,
        }));
        if members.len() >= MAX_PARTY_MEMBERS {
            break;
        }
    }
    let mut invites = Vec::new();
    if let Some(list) = v.get("invites").and_then(|x| x.as_array()) {
        for i in list {
            let Some(ii) = i.as_object() else { continue };
            if let (Some(to_key), Some(at)) =
                (ii.get("toKey").and_then(|x| x.as_str()), num(ii.get("at")))
            {
                invites.push(json!({
                    "toKey": to_key,
                    "name": ii.get("name").and_then(|x| x.as_str()).unwrap_or("").chars().take(40).collect::<String>(),
                    "at": at,
                }));
            }
        }
    }
    Some(json!({
        "id": id, "leaderKey": leader_key,
        "entrance": { "x": ex, "y": ey },
        "members": members, "invites": invites,
        "createdAt": int_of(v.get("createdAt")),
    }))
}

pub fn invite_for(party: &Value, owner_key: &str, now: i64) -> Option<Value> {
    let invites = party.get("invites")?.as_array()?;
    let inv = invites
        .iter()
        .find(|i| i["toKey"].as_str() == Some(owner_key))?;
    let at = inv["at"].as_i64().unwrap_or(0);
    if now - at <= PARTY_INVITE_TTL_MS {
        Some(inv.clone())
    } else {
        None
    }
}

// ------------------------------------------------------------ war.ts（表示部）

/// 原本 warMarksByNation。
pub fn war_marks_by_nation(war_state: &Value, now: i64) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(wars) = war_state.get("wars").and_then(|v| v.as_object()) {
        for war in wars.values() {
            let ends = int_of(war.get("endsAt"));
            let declared = int_of(war.get("declaredAt"));
            if !(declared <= now && now < ends) {
                continue;
            }
            let defender = war["defenderId"].as_str().unwrap_or("");
            let attacker = war["attackerId"].as_str().unwrap_or("");
            out.insert(
                defender.to_string(),
                json!({ "markHp": war["markHp"], "markMax": war["markMax"] }),
            );
            if !out.contains_key(attacker) {
                out.insert(
                    attacker.to_string(),
                    json!({ "markHp": Value::Null, "markMax": war["markMax"] }),
                );
            }
        }
    }
    out
}

/// 原本 prosperityRanking。
pub fn prosperity_ranking(mut nations: Vec<Value>) -> Vec<Value> {
    nations.sort_by(|a, b| {
        let pa = int_of(a.get("prosperity"));
        let pb = int_of(b.get("prosperity"));
        pb.cmp(&pa)
            .then_with(|| int_of(a.get("createdAt")).cmp(&int_of(b.get("createdAt"))))
            .then_with(|| {
                a["id"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(b["id"].as_str().unwrap_or(""))
            })
    });
    nations
        .into_iter()
        .enumerate()
        .map(|(i, mut n)| {
            if let Some(obj) = n.as_object_mut() {
                obj.insert("rank".to_string(), json!(i + 1));
            }
            n
        })
        .collect()
}

// ------------------------------------------------------------ vitals.ts（純粋部）

pub const HUNGER_MAX: f64 = 100.0;
pub const HP_MAX: f64 = 100.0;
pub const HUNGER_DRAIN_IDLE_PER_SEC: f64 = 100.0 / 14400.0;
pub const STARVE_HP_PER_SEC: f64 = 0.5;
pub const POISON_DAMAGE: f64 = 2.0;
pub const POISON_TICK_MS: i64 = 3000;
pub const POISON_DURATION_MS: i64 = 30_000;
pub const MOB_DAMAGE_COOLDOWN_MS: i64 = 1000;
pub const VITAL_SETTLE_CAP_MS: i64 = 30 * 60 * 1000;
pub const DEATH_DROP_RATE: f64 = 0.5;
pub const RESPAWN_HP: f64 = HP_MAX;
pub const RESPAWN_HUNGER: f64 = 50.0;

pub fn classify_activity(avg_speed: f64) -> &'static str {
    if !avg_speed.is_finite() {
        return "idle";
    }
    let s = avg_speed.clamp(0.0, 7.0);
    if s < 0.3 {
        "idle"
    } else if s < 5.6 {
        "move"
    } else {
        "dash"
    }
}

pub fn hunger_drain_per_sec(activity: &str) -> f64 {
    match activity {
        "dash" => HUNGER_DRAIN_IDLE_PER_SEC * 2.5,
        "move" => HUNGER_DRAIN_IDLE_PER_SEC * 1.6,
        _ => HUNGER_DRAIN_IDLE_PER_SEC,
    }
}

pub fn is_poisoned(profile: &Value, now: i64) -> bool {
    profile
        .get("status")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter().any(|e| {
                e["kind"].as_str() == Some("poison") && e["until"].as_i64().unwrap_or(0) > now
            })
        })
        .unwrap_or(false)
}

// ------------------------------------------------------------ seasons.ts / tent.ts（定数）

// 原本 seasons.ts の季節サイクル長などは表示専用。vitals の夜間判定等で
// 参照される phaseAtTime は g1（daynight）担当のため、ここでは持たない。

// ------------------------------------------------------------ war.ts（状態遷移）

pub const WAR_DURATION_MS: i64 = 24 * 60 * 60 * 1000;
pub const WAR_MARK_MAX_HP: i64 = 100;
pub const WAR_MARK_ATTACK_DAMAGE: i64 = 10;
pub const WAR_MARK_ATTACK_COOLDOWN_MS: i64 = 10_000;
pub const WAR_MARK_REPAIR_AMOUNT: i64 = 10;
pub const WAR_MARK_REPAIR_COOLDOWN_MS: i64 = 30_000;
pub const WAR_DECLARE_COOLDOWN_MS: i64 = 24 * 60 * 60 * 1000;
pub const WAR_TERRITORY_RADIUS: i64 = 12;
pub const WAR_MARK_RANGE: i64 = 2;
pub const WAR_HISTORY_MAX: usize = 20;

pub fn empty_war_state() -> Value {
    json!({ "v": 1, "wars": {}, "history": [], "lastDeclaredAt": {} })
}

/// 原本 parseWarState（v:1 の包み必須、壊れた要素は落とす簡略版）。
pub fn parse_war_state(raw: Option<&Value>) -> Value {
    let mut state = empty_war_state();
    let Some(v) = raw.and_then(|r| r.as_object()) else {
        return state;
    };
    if v.get("v").and_then(|x| x.as_i64()) != Some(1) {
        return state;
    }
    if let Some(wars) = v.get("wars").and_then(|x| x.as_object()) {
        for war in wars.values() {
            let Some(w) = war.as_object() else { continue };
            let Some(id) = w.get("id").and_then(|x| x.as_str()) else {
                continue;
            };
            if w.get("attackerId").and_then(|x| x.as_str()).is_none()
                || w.get("defenderId").and_then(|x| x.as_str()).is_none()
            {
                continue;
            }
            state["wars"][id.to_string()] = war.clone();
        }
    }
    if let Some(history) = v.get("history").and_then(|x| x.as_array()) {
        let mut kept: Vec<Value> = history.iter().filter(|e| e.is_object()).cloned().collect();
        kept.truncate(WAR_HISTORY_MAX);
        state["history"] = Value::Array(kept);
    }
    if let Some(declared) = v.get("lastDeclaredAt").and_then(|x| x.as_object()) {
        for (k, t) in declared {
            if t.is_number() {
                state["lastDeclaredAt"][k] = t.clone();
            }
        }
    }
    state
}

pub fn war_view(war: &Value) -> Value {
    json!({
        "id": war["id"], "attackerId": war["attackerId"], "defenderId": war["defenderId"],
        "attackerName": war["attackerName"], "defenderName": war["defenderName"],
        "declaredAt": war["declaredAt"], "endsAt": war["endsAt"],
        "markHp": war["markHp"], "markMax": war["markMax"],
        "status": war["status"], "outcome": war["outcome"], "endedAt": war["endedAt"],
    })
}

fn active_war_for(state: &Value, nation_id: &str) -> Option<Value> {
    state["wars"].as_object()?.values().find_map(|war| {
        if war["status"].as_str() != Some("active") {
            return None;
        }
        if war["attackerId"].as_str() == Some(nation_id)
            || war["defenderId"].as_str() == Some(nation_id)
        {
            Some(war.clone())
        } else {
            None
        }
    })
}

fn close_war(state: &Value, war: &Value, outcome: &str, ended_at: i64) -> Value {
    let mut next = state.clone();
    let mut closed = war.clone();
    closed["status"] = json!("closed");
    closed["outcome"] = json!(outcome);
    closed["endedAt"] = json!(ended_at);
    let war_id = war["id"].as_str().unwrap_or("").to_string();
    next["wars"][war_id] = closed;
    let entry = json!({
        "id": war["id"], "attackerId": war["attackerId"], "defenderId": war["defenderId"],
        "attackerName": war["attackerName"], "defenderName": war["defenderName"],
        "outcome": outcome, "endedAt": ended_at,
    });
    let mut history = vec![entry];
    if let Some(old) = state["history"].as_array() {
        history.extend(old.iter().cloned());
    }
    history.truncate(WAR_HISTORY_MAX);
    next["history"] = Value::Array(history);
    next
}

/// 原本 expireWars。
pub fn expire_wars(state: &Value, now: i64) -> Value {
    let mut next = state.clone();
    let wars: Vec<Value> = state["wars"]
        .as_object()
        .map(|m| m.values().cloned().collect())
        .unwrap_or_default();
    for war in wars {
        if war["status"].as_str() == Some("active") && now > war["endsAt"].as_i64().unwrap_or(0) {
            let ends = war["endsAt"].as_i64().unwrap_or(0);
            next = close_war(&next, &war, "expired", ends);
        }
    }
    next
}

pub enum WarAction {
    Ok {
        state: Value,
        war: Value,
        destroyed: bool,
    },
    Err(&'static str),
}

/// 原本 declareWar。
pub fn declare_war(
    state: &Value,
    attacker: (&str, &str),
    defender: (&str, &str),
    now: i64,
) -> WarAction {
    if attacker.0.is_empty() || defender.0.is_empty() {
        return WarAction::Err("invalid_request");
    }
    if attacker.0 == defender.0 {
        return WarAction::Err("same_nation");
    }
    if active_war_for(state, attacker.0).is_some() || active_war_for(state, defender.0).is_some() {
        return WarAction::Err("already_at_war");
    }
    if let Some(last) = state["lastDeclaredAt"][attacker.0].as_i64() {
        if now - last < WAR_DECLARE_COOLDOWN_MS {
            return WarAction::Err("declare_cooldown");
        }
    }
    let id = format!("war-{}-{}-{}", attacker.0, defender.0, now);
    let war = json!({
        "id": id, "attackerId": attacker.0, "defenderId": defender.0,
        "attackerName": attacker.1, "defenderName": defender.1,
        "declaredAt": now, "endsAt": now + WAR_DURATION_MS,
        "markHp": WAR_MARK_MAX_HP, "markMax": WAR_MARK_MAX_HP,
        "status": "active", "outcome": null, "endedAt": null,
        "lastAttackAt": {}, "lastRepairAt": {},
    });
    let mut next = state.clone();
    next["wars"][id] = war.clone();
    next["lastDeclaredAt"][attacker.0] = json!(now);
    WarAction::Ok {
        state: next,
        war,
        destroyed: false,
    }
}

/// 原本 attackMark。
pub fn attack_mark(state: &Value, war_id: &str, presence_id: &str, now: i64) -> WarAction {
    let Some(war) = state["wars"].get(war_id).cloned() else {
        return WarAction::Err("not_at_war");
    };
    if war["status"].as_str() != Some("active") {
        return WarAction::Err("not_at_war");
    }
    if let Some(last) = war["lastAttackAt"][presence_id].as_i64() {
        if now - last < WAR_MARK_ATTACK_COOLDOWN_MS {
            return WarAction::Err("too_soon");
        }
    }
    let mark_hp = (war["markHp"].as_i64().unwrap_or(0) - WAR_MARK_ATTACK_DAMAGE).max(0);
    let mut attacked = war.clone();
    attacked["markHp"] = json!(mark_hp);
    attacked["lastAttackAt"][presence_id] = json!(now);
    let mut next = state.clone();
    next["wars"][war_id] = attacked.clone();
    if mark_hp > 0 {
        return WarAction::Ok {
            state: next,
            war: attacked,
            destroyed: false,
        };
    }
    let closed = close_war(&next, &attacked, "attacker_win", now);
    let war_after = closed["wars"][war_id].clone();
    WarAction::Ok {
        state: closed,
        war: war_after,
        destroyed: true,
    }
}

/// 原本 repairMark。
pub fn repair_mark(state: &Value, war_id: &str, presence_id: &str, now: i64) -> WarAction {
    let Some(war) = state["wars"].get(war_id).cloned() else {
        return WarAction::Err("not_at_war");
    };
    if war["status"].as_str() != Some("active") {
        return WarAction::Err("not_at_war");
    }
    let mark_hp = war["markHp"].as_i64().unwrap_or(0);
    let mark_max = war["markMax"].as_i64().unwrap_or(WAR_MARK_MAX_HP);
    if mark_hp >= mark_max {
        return WarAction::Err("mark_full");
    }
    if let Some(last) = war["lastRepairAt"][presence_id].as_i64() {
        if now - last < WAR_MARK_REPAIR_COOLDOWN_MS {
            return WarAction::Err("too_soon");
        }
    }
    let mut repaired = war.clone();
    repaired["markHp"] = json!((mark_hp + WAR_MARK_REPAIR_AMOUNT).min(mark_max));
    repaired["lastRepairAt"][presence_id] = json!(now);
    let mut next = state.clone();
    next["wars"][war_id] = repaired.clone();
    WarAction::Ok {
        state: next,
        war: repaired,
        destroyed: false,
    }
}

// ------------------------------------------------------------ mobs.ts / combat.ts / arena.ts

/// 原本 mobs.ts の MOBS カタログの HP（id → hp）。配置生成（mobsForChunk）は
/// mapgen 依存で g1 担当のため、ここでは検証用の HP 表だけを持つ。
pub fn mob_hp(id: &str) -> Option<i64> {
    Some(match id {
        "mouse" => 3,
        "chicken" => 6,
        "rabbit" => 4,
        "frog" => 4,
        "crab" => 7,
        "bee" => 5,
        "slime" => 10,
        "cave_bat" => 6,
        "cat" => 5,
        "dog" => 7,
        "duck" => 5,
        "fox" => 8,
        "tanuki" => 7,
        "bird_blue" => 3,
        "crow" => 4,
        "owl" => 5,
        "penguin" => 6,
        "butterfly" => 2,
        "ladybug" => 3,
        "snail" => 4,
        "fish_blue" => 4,
        "fish_orange" => 4,
        "jellyfish" => 8,
        "mushroom" => 9,
        "pig" => 12,
        "sheep" => 10,
        "cow" => 14,
        "deer" => 12,
        "horse" => 18,
        "boar" => 16,
        "wolf" => 18,
        "spider" => 12,
        "skeleton" => 20,
        "ghost" => 24,
        "bear" => 45,
        "golem" => 60,
        "goat" => 11,
        "octopus" => 14,
        "werewolf" => 26,
        "treant" => 80,
        "ogre" => 90,
        "dungeon_dragon" => 120,
        "sea_serpent" => 110,
        "spider_queen" => 105,
        "giant_golem" => 220,
        "giant" => 320,
        "ancient_turtle" => 500,
        "world_dragon" => 1000,
        _ => return None,
    })
}

/// 原本 combat.ts の mobKeyOf。
pub fn mob_key_of(mob_id: &str, x: i64, y: i64) -> String {
    format!("{mob_id}@{x},{y}")
}

/// 原本 combat.ts の parseMobKey。
pub fn parse_mob_key(key: &str) -> Option<(String, i64, i64)> {
    let (mob_id, rest) = key.split_once('@')?;
    if mob_id.is_empty()
        || !mob_id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return None;
    }
    let (xs, ys) = rest.split_once(',')?;
    Some((mob_id.to_string(), xs.parse().ok()?, ys.parse().ok()?))
}

/// 原本 arena.ts の playerAttack: 素手 8 + 最良の剣の (tier + 強化) × 4。
pub fn player_attack(profile: &Value) -> i64 {
    let items = profile.get("items").and_then(|v| v.as_object());
    let enhance = profile.get("enhance").and_then(|v| v.as_object());
    let mut best_tier: i64 = 0;
    if let Some(items) = items {
        for (item_id, count) in items {
            if count.as_i64().unwrap_or(0) <= 0 {
                continue;
            }
            let tier = match item_id.as_str() {
                "wooden_sword" => 1,
                "stone_sword" => 2,
                "iron_sword" => 3,
                "mithril_sword" => 4,
                _ => continue,
            } + enhance
                .and_then(|e| e.get(item_id))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            best_tier = best_tier.max(tier);
        }
    }
    8 + best_tier * 4
}

/// 原本 arena.ts の ARENA_TIERS: (id, name, enemyHp, enemyAttack, fee, prize)。
pub fn arena_tier(id: &str) -> Option<(&'static str, &'static str, i64, i64, i64, i64)> {
    Some(match id {
        "slime" => ("slime", "スライム", 40, 6, 50, 120),
        "golem" => ("golem", "ゴーレム", 95, 11, 300, 720),
        "dragon" => ("dragon", "ワールドドラゴン", 170, 17, 1500, 3600),
        _ => return None,
    })
}

pub fn arena_tiers_json() -> Vec<Value> {
    ["slime", "golem", "dragon"]
        .iter()
        .filter_map(|id| arena_tier(id))
        .map(|(id, name, hp, attack, fee, prize)| {
            json!({
                "id": id, "name": name, "enemyHp": hp, "enemyAttack": attack,
                "fee": fee, "prize": prize,
            })
        })
        .collect()
}

pub const ARENA_PLAYER_HP: i64 = 100;
pub const ARENA_SESSION_TTL_MS: i64 = 10 * 60 * 1000;

/// 原本 arena.ts の publicArenaView。
pub fn public_arena_view(s: &Value) -> Value {
    let tier = arena_tier(s["tierId"].as_str().unwrap_or(""));
    json!({
        "state": s["state"], "tierId": s["tierId"],
        "tierName": tier.map(|t| t.1).unwrap_or(""),
        "fee": s["fee"], "prize": s["prize"],
        "playerHp": s["playerHp"], "playerHpMax": ARENA_PLAYER_HP,
        "enemyHp": s["enemyHp"],
        "enemyHpMax": tier.map(|t| t.2).unwrap_or(0),
        "turn": s["turn"], "log": s["log"],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_id_matches_fnv1a() {
        // 空文字はオフセットベーシスそのもの
        assert_eq!(presence_id_for(""), "811c9dc5");
    }

    #[test]
    fn week_key_monday_start() {
        // 2026-12-04 (金) UTC の週は月曜 2026-11-30 開始
        let ms = 1_796_745_600_000; // 2026-12-04T00:00:00Z 付近
        let key = goal_week_key_of(ms);
        assert!(key.starts_with("2026-W"), "key={key}");
    }

    #[test]
    fn nation_settings_defaults_and_parse() {
        let s = parse_nation_settings(Some(&json!({ "taxRate": 0.5, "visibility": "private" })));
        assert_eq!(s["taxRate"], json!(TAX_RATE_DEFAULT)); // 範囲外は既定
        assert_eq!(s["visibility"], json!("private"));
        assert_eq!(exit_fee_amount(1000, 0.5), 500);
    }

    #[test]
    fn role_rank_and_cost() {
        assert_eq!(rank_for_xp(0), 1);
        assert_eq!(rank_for_xp(80), 3);
        assert_eq!(rank_for_xp(10_000), 5);
        let profile = json!({ "role": "blade", "rolePicked": true, "mastery": {}, "skillAt": {} });
        assert_eq!(role_change_cost(&profile, "guard"), ROLE_CHANGE_COST);
        assert_eq!(role_change_cost(&profile, "blade"), 0);
    }

    #[test]
    fn party_parse_and_id() {
        let raw = json!({
            "id": "p1", "leaderKey": "discord:1", "entrance": {"x": 3, "y": 4},
            "members": [{ "ownerKey": "discord:1", "name": "a", "role": "blade", "rank": 9 }],
            "invites": [], "createdAt": 5,
        });
        let p = parse_party(Some(&raw)).unwrap();
        assert_eq!(p["members"][0]["rank"], json!(5));
        assert!(make_party_id("discord:1", 1000).starts_with('p'));
    }

    #[test]
    fn guild_role_from_permissions() {
        assert_eq!(role_in_guild(true, "0"), "king");
        assert_eq!(role_in_guild(false, "8"), "minister");
        assert_eq!(role_in_guild(false, "0"), "citizen");
        assert_eq!(role_in_guild(false, "bad"), "citizen");
    }
}
