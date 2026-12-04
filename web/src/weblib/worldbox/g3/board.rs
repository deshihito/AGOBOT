//! 原本 lib/worldbox/board.ts / requests.ts / achievements.ts の移植。

use serde_json::{json, Map, Value};

use super::items::item_by_id;
use super::profile::{add_item, remove_item};
use super::util::{js_slice, strip_controls};

// ---------------------------------------------------------------- board
pub const WORLDBOX_BOARD_NAMESPACE: &str = "worldbox_board";
pub const BOARD_MAX_POSTS: usize = 30;
pub const BOARD_TEXT_MAX: usize = 120;
pub const BOARD_NAME_MAX: usize = 24;

/// 投稿本文を検証・整形する。
pub fn sanitize_board_text(raw: &Value) -> Option<String> {
    let s = raw.as_str()?;
    let cleaned = strip_controls(s);
    let trimmed = cleaned.trim();
    // /\s+/g で空白列を1つへ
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
    if text.is_empty() || text.encode_utf16().count() > BOARD_TEXT_MAX {
        return None;
    }
    Some(text)
}

fn sanitize_board_name(raw: &Value) -> String {
    match raw.as_str() {
        Some(s) => js_slice(strip_controls(s).trim(), BOARD_NAME_MAX),
        None => String::new(),
    }
}

fn parse_board_post(raw: &Value) -> Option<Value> {
    let v = raw.as_object()?;
    let text = sanitize_board_text(v.get("text")?)?;
    let at = v.get("at").and_then(|x| x.as_f64())?;
    if !at.is_finite() || at <= 0.0 {
        return None;
    }
    let name = sanitize_board_name(v.get("name").unwrap_or(&Value::Null));
    if name.is_empty() {
        return None;
    }
    Some(json!({ "name": name, "text": text, "at": super::profile::js_num(at) }))
}

/// 保存値を投稿一覧へ戻す（新しい順・上限件数）。
pub fn parse_board_posts(raw: &Value) -> Vec<Value> {
    let value: Value = match raw {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        other => other.clone(),
    };
    let Some(arr) = value.as_array() else {
        return Vec::new();
    };
    let mut posts: Vec<Value> = arr.iter().filter_map(parse_board_post).collect();
    posts.sort_by(|a, b| {
        let at = a.get("at").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let bt = b.get("at").and_then(|v| v.as_f64()).unwrap_or(0.0);
        bt.partial_cmp(&at).unwrap_or(std::cmp::Ordering::Equal)
    });
    posts.truncate(BOARD_MAX_POSTS);
    posts
}

/// 投稿を先頭に足す。
pub fn append_board_post(posts: &[Value], post: Value) -> Vec<Value> {
    let mut out = vec![post];
    out.extend(posts.iter().cloned());
    out.truncate(BOARD_MAX_POSTS);
    out
}

// ---------------------------------------------------------------- requests
pub const WORLDBOX_REQUESTS_NAMESPACE: &str = "worldbox_requests";
pub const REQUESTS_STATE_VERSION: i64 = 1;
pub const MAX_OPEN_PER_GUILD: usize = 20;
pub const MAX_OPEN_PER_POSTER: usize = 5;

pub fn empty_requests_state() -> Value {
    json!({ "requests": {} })
}

fn request_id_valid(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn is_valid_request(value: &Value) -> bool {
    let Some(r) = value.as_object() else {
        return false;
    };
    let int_in = |v: Option<&Value>, lo: i64, hi: i64| -> bool {
        v.and_then(|x| x.as_f64())
            .is_some_and(|n| n.is_finite() && n.fract() == 0.0 && n >= lo as f64 && n <= hi as f64)
    };
    r.get("id")
        .and_then(|v| v.as_str())
        .is_some_and(request_id_valid)
        && r.get("guildId")
            .and_then(|v| v.as_str())
            .is_some_and(|s| !s.is_empty())
        && r.get("posterKey")
            .and_then(|v| v.as_str())
            .is_some_and(|s| !s.is_empty())
        && r.get("posterName").and_then(|v| v.as_str()).is_some()
        && r.get("itemId").is_some_and(|v| item_by_id(v).is_some())
        && int_in(r.get("count"), 1, 99)
        && int_in(r.get("reward"), 1, 1_000_000)
        && r.get("createdAt")
            .and_then(|v| v.as_f64())
            .is_some_and(|n| n.is_finite())
}

/// 保存済みの値を依頼の状態として解釈する。
pub fn parse_requests_state(raw: &Value) -> Value {
    let value: Value = match raw {
        Value::String(s) => match serde_json::from_str(s) {
            Ok(v) => v,
            Err(_) => return empty_requests_state(),
        },
        other => other.clone(),
    };
    let Some(doc) = value.as_object() else {
        return empty_requests_state();
    };
    if doc.get("v").and_then(|v| v.as_i64()) != Some(REQUESTS_STATE_VERSION) {
        return empty_requests_state();
    }
    let Some(requests_raw) = doc.get("requests").and_then(|v| v.as_object()) else {
        return empty_requests_state();
    };
    let mut requests = Map::new();
    for entry in requests_raw.values() {
        if is_valid_request(entry) {
            let id = entry
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            requests.insert(id, entry.clone());
        }
    }
    json!({ "requests": requests })
}

pub fn serialize_requests_state(state: &Value) -> String {
    json!({
        "v": REQUESTS_STATE_VERSION,
        "requests": state.get("requests").cloned().unwrap_or(json!({})),
    })
    .to_string()
}

pub struct PostRequestInput<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub poster_key: &'a str,
    pub poster_name: &'a str,
    pub item_id: &'a Value,
    pub count: &'a Value,
    pub reward: &'a Value,
    pub now: i64,
}

pub struct RequestOutcome {
    pub state: Value,
    pub request: Value,
    pub coin: super::economy::CoinMovement,
}

/// 依頼を投稿する。
pub fn post_request(
    state: &Value,
    input: &PostRequestInput,
    balance: i64,
) -> Result<RequestOutcome, &'static str> {
    let item = item_by_id(input.item_id).ok_or("unknown_item")?;
    let count = input
        .count
        .as_f64()
        .filter(|n| n.is_finite() && n.fract() == 0.0)
        .map(|n| n as i64)
        .filter(|n| (1..=99).contains(n))
        .ok_or("invalid_count")?;
    let reward = input
        .reward
        .as_f64()
        .filter(|n| n.is_finite() && n.fract() == 0.0)
        .map(|n| n as i64)
        .filter(|n| (1..=1_000_000).contains(n))
        .ok_or("invalid_reward")?;
    if balance < reward {
        return Err("not_enough_coins");
    }
    let requests = state
        .get("requests")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let open: Vec<&Value> = requests
        .values()
        .filter(|r| r.get("guildId").and_then(|v| v.as_str()) == Some(input.guild_id))
        .collect();
    if open.len() >= MAX_OPEN_PER_GUILD {
        return Err("too_many_guild");
    }
    if open
        .iter()
        .filter(|r| r.get("posterKey").and_then(|v| v.as_str()) == Some(input.poster_key))
        .count()
        >= MAX_OPEN_PER_POSTER
    {
        return Err("too_many_poster");
    }
    let item_id = super::items::item_str(item, "id").unwrap_or("").to_string();
    let request = json!({
        "id": input.id, "guildId": input.guild_id, "posterKey": input.poster_key,
        "posterName": input.poster_name, "itemId": item_id, "count": count,
        "reward": reward, "createdAt": input.now,
    });
    let mut next_requests = requests;
    next_requests.insert(input.id.to_string(), request.clone());
    Ok(RequestOutcome {
        state: json!({ "requests": next_requests }),
        request,
        coin: super::economy::CoinMovement {
            kind: "spend",
            amount: reward,
            reason: "guild_request_escrow".to_string(),
        },
    })
}

pub struct FulfillOutcome {
    pub state: Value,
    pub request: Value,
    pub fulfiller_profile: Value,
    pub poster_profile: Value,
    pub coin: super::economy::CoinMovement,
}

/// 納品する。
pub fn fulfill_request(
    state: &Value,
    request_id: &str,
    guild_id: &str,
    fulfiller_key: &str,
    fulfiller_profile: &Value,
    poster_profile: &Value,
) -> Result<FulfillOutcome, &'static str> {
    let requests = state
        .get("requests")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let request = requests.get(request_id).ok_or("not_found")?.clone();
    if request.get("guildId").and_then(|v| v.as_str()) != Some(guild_id) {
        return Err("wrong_guild");
    }
    if request.get("posterKey").and_then(|v| v.as_str()) == Some(fulfiller_key) {
        return Err("self_fulfill");
    }
    let item_id = request
        .get("itemId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let count = request.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
    let removed = remove_item(fulfiller_profile, &item_id, count).ok_or("not_enough_items")?;
    let mut next_requests = requests;
    next_requests.remove(request_id);
    let reward = request.get("reward").and_then(|v| v.as_i64()).unwrap_or(0);
    Ok(FulfillOutcome {
        state: json!({ "requests": next_requests }),
        request: request.clone(),
        fulfiller_profile: removed,
        poster_profile: add_item(poster_profile, &item_id, count),
        coin: super::economy::CoinMovement {
            kind: "earn",
            amount: reward,
            reason: "guild_request_reward".to_string(),
        },
    })
}

/// 依頼を取り消す。
pub fn cancel_request(
    state: &Value,
    request_id: &str,
    poster_key: &str,
) -> Result<RequestOutcome, &'static str> {
    let requests = state
        .get("requests")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let request = requests.get(request_id).ok_or("not_found")?.clone();
    if request.get("posterKey").and_then(|v| v.as_str()) != Some(poster_key) {
        return Err("not_poster");
    }
    let mut next_requests = requests;
    next_requests.remove(request_id);
    let reward = request.get("reward").and_then(|v| v.as_i64()).unwrap_or(0);
    Ok(RequestOutcome {
        state: json!({ "requests": next_requests }),
        request,
        coin: super::economy::CoinMovement {
            kind: "earn",
            amount: reward,
            reason: "guild_request_refund".to_string(),
        },
    })
}

/// そのユニオンの未完了依頼（新しい順）。
pub fn requests_for_guild(state: &Value, guild_id: &str) -> Vec<Value> {
    let mut out: Vec<Value> = state
        .get("requests")
        .and_then(|v| v.as_object())
        .map(|obj| {
            obj.values()
                .filter(|r| r.get("guildId").and_then(|v| v.as_str()) == Some(guild_id))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| {
        let at = a.get("createdAt").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let bt = b.get("createdAt").and_then(|v| v.as_f64()).unwrap_or(0.0);
        bt.partial_cmp(&at).unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

// ---------------------------------------------------------------- achievements
pub const PLAYER_TITLE_MAX: usize = 12;

struct AchDef {
    id: &'static str,
    name: &'static str,
    title: &'static str,
    target: i64,
    announce: bool,
}

/// 原本 ACHIEVEMENTS（profile が必要とする範囲: 称号判定と速報対象）。
const ACHIEVEMENTS: &[AchDef] = &[
    AchDef {
        id: "first_chop",
        name: "森への第一歩",
        title: "木こり",
        target: 1,
        announce: false,
    },
    AchDef {
        id: "master_miner",
        name: "岩盤を砕く者",
        title: "鉱夫",
        target: 50,
        announce: false,
    },
    AchDef {
        id: "harvest_50",
        name: "実りの季節",
        title: "農匠",
        target: 50,
        announce: false,
    },
    AchDef {
        id: "master_builder",
        name: "世界を創る手",
        title: "建築家",
        target: 100,
        announce: false,
    },
    AchDef {
        id: "iron_bastion",
        name: "鉄壁の守り手",
        title: "城塞守",
        target: 10,
        announce: false,
    },
    AchDef {
        id: "angler_20",
        name: "太公望",
        title: "釣り師",
        target: 20,
        announce: false,
    },
    AchDef {
        id: "first_craft",
        name: "職人の目覚め",
        title: "見習い職人",
        target: 1,
        announce: false,
    },
    AchDef {
        id: "chef_25",
        name: "森の料理番",
        title: "料理長",
        target: 25,
        announce: false,
    },
    AchDef {
        id: "smith_30",
        name: "炉端の熟練",
        title: "鍛冶師",
        target: 30,
        announce: false,
    },
    AchDef {
        id: "enchanter",
        name: "限界突破",
        title: "研鑽者",
        target: 1,
        announce: true,
    },
    AchDef {
        id: "recipe_collector",
        name: "知恵の探究者",
        title: "博物学者",
        target: 15,
        announce: true,
    },
    AchDef {
        id: "first_kill",
        name: "初陣の勇気",
        title: "冒険者",
        target: 1,
        announce: false,
    },
    AchDef {
        id: "slayer_50",
        name: "百戦錬磨",
        title: "討伐隊",
        target: 50,
        announce: false,
    },
    AchDef {
        id: "boss_slayer",
        name: "巨獣を屠る者",
        title: "竜殺し",
        target: 1,
        announce: true,
    },
    AchDef {
        id: "boss_legend",
        name: "伝説の英雄",
        title: "英雄",
        target: 5,
        announce: true,
    },
    AchDef {
        id: "dungeon_conqueror",
        name: "深淵踏破",
        title: "迷宮踏破者",
        target: 1,
        announce: true,
    },
    AchDef {
        id: "first_trade",
        name: "商いの縁",
        title: "行商人",
        target: 1,
        announce: false,
    },
    AchDef {
        id: "merchant_10",
        name: "大商人の風格",
        title: "豪商",
        target: 10,
        announce: true,
    },
];

fn stat_of(input: &Value, key: &str) -> i64 {
    input
        .get("stats")
        .and_then(|s| s.get(key))
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
}

/// 実績 ID ごとの現在達成度。
pub fn achievement_progress_value(id: &str, input: &Value) -> i64 {
    match id {
        "first_chop" => stat_of(input, "chops"),
        "master_miner" => stat_of(input, "mines"),
        "harvest_50" => stat_of(input, "harvests"),
        "master_builder" => stat_of(input, "places"),
        "iron_bastion" => stat_of(input, "fortifies"),
        "angler_20" => stat_of(input, "fishes"),
        "first_craft" => {
            stat_of(input, "crafts")
                + stat_of(input, "smelts")
                + stat_of(input, "cooks")
                + stat_of(input, "weaves")
        }
        "chef_25" => stat_of(input, "cooks"),
        "smith_30" => stat_of(input, "smelts") + stat_of(input, "crafts"),
        "enchanter" => stat_of(input, "enhances"),
        "recipe_collector" => input
            .get("discoveredRecipes")
            .and_then(|v| v.as_array())
            .map(|a| a.len() as i64)
            .unwrap_or(0),
        "first_kill" | "slayer_50" => stat_of(input, "kills"),
        "boss_slayer" | "boss_legend" => stat_of(input, "bossKills"),
        "dungeon_conqueror" => stat_of(input, "dungeons"),
        "first_trade" | "merchant_10" => stat_of(input, "trades"),
        _ => 0,
    }
}

fn unlocked_ids(input: &Value) -> Vec<&'static str> {
    ACHIEVEMENTS
        .iter()
        .filter(|def| achievement_progress_value(def.id, input).max(0) >= def.target)
        .map(|def| def.id)
        .collect()
}

/// 装備できる称号か。
pub fn is_title_unlocked(input: &Value, title: &str) -> bool {
    let clean = sanitize_player_title(&json!(title));
    if clean.is_empty() {
        return false;
    }
    ACHIEVEMENTS
        .iter()
        .filter(|def| achievement_progress_value(def.id, input).max(0) >= def.target)
        .any(|def| def.title == clean)
}

/// 原本 sanitizePlayerTitle。
pub fn sanitize_player_title(raw: &Value) -> String {
    match raw.as_str() {
        Some(s) => js_slice(strip_controls(s).trim(), PLAYER_TITLE_MAX),
        None => String::new(),
    }
}

/// before → after で新たに達成された announce=true の実績 (id, name, title)。
pub fn newly_unlocked_announcements(
    before: &Value,
    after: &Value,
) -> Vec<(&'static str, &'static str, &'static str)> {
    let prev = unlocked_ids(before);
    ACHIEVEMENTS
        .iter()
        .filter(|def| {
            def.announce
                && achievement_progress_value(def.id, after).max(0) >= def.target
                && !prev.contains(&def.id)
        })
        .map(|def| (def.id, def.name, def.title))
        .collect()
}
