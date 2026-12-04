//! ナンジャモンジャ風（名前付け＆早叫び）のルールモジュール。2〜6人・手番制。
//!
//! 原本: deshihito/BOT web/lib/online/games/nanja.ts
//! 生き物カードは色×形×頭文字カナの30種 × 各4枚 = 120枚。初めて出た生き物には
//! めくった人が名前を付け（30秒、時間切れは自動名）、名前のある生き物が再び
//! 出たら全員が名前を叫べ、最初に完全一致した人が場の山を全部もらう。
//! 名前は対局中ビューで伏せ、命名済みかどうかだけを配る（終了時に開示）。
//! 状態: { players, deck, pile, names, namedBy, current, lastFlipper, phase,
//!         namingSeat, namingCreature, namingEndsAt, phaseEndsAt, shoutLocked,
//!         captured, leftSeats, lastEvent, winners }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Nanja;
pub static NANJA: Nanja = Nanja;

pub const NANJA_NAME_TIME_MS: i64 = 30000;
pub const NANJA_FLIP_TIME_MS: i64 = 30000;
pub const NANJA_SHOUT_TIME_MS: i64 = 30000;
pub const NANJA_NAME_MAX: usize = 12;
pub const NANJA_COPIES_PER_CREATURE: i64 = 4;

/// 生き物マスタ: (color, colorName, shape, shapeName, kana, label)。
pub const NANJA_CREATURES: &[(&str, &str, &str, &str, &str, &str)] = &[
    ("#d93a3a", "あか", "circle", "丸", "ア", "あか丸のア"),
    ("#d93a3a", "あか", "triangle", "三角", "イ", "あか三角のイ"),
    ("#d93a3a", "あか", "square", "四角", "ウ", "あか四角のウ"),
    ("#d93a3a", "あか", "star", "星", "エ", "あか星のエ"),
    ("#d93a3a", "あか", "diamond", "菱形", "オ", "あか菱形のオ"),
    ("#2f6fd0", "あお", "circle", "丸", "カ", "あお丸のカ"),
    ("#2f6fd0", "あお", "triangle", "三角", "キ", "あお三角のキ"),
    ("#2f6fd0", "あお", "square", "四角", "ク", "あお四角のク"),
    ("#2f6fd0", "あお", "star", "星", "ケ", "あお星のケ"),
    ("#2f6fd0", "あお", "diamond", "菱形", "コ", "あお菱形のコ"),
    ("#2f9e5f", "みどり", "circle", "丸", "サ", "みどり丸のサ"),
    (
        "#2f9e5f",
        "みどり",
        "triangle",
        "三角",
        "シ",
        "みどり三角のシ",
    ),
    (
        "#2f9e5f",
        "みどり",
        "square",
        "四角",
        "ス",
        "みどり四角のス",
    ),
    ("#2f9e5f", "みどり", "star", "星", "セ", "みどり星のセ"),
    (
        "#2f9e5f",
        "みどり",
        "diamond",
        "菱形",
        "ソ",
        "みどり菱形のソ",
    ),
    ("#e0aa00", "きいろ", "circle", "丸", "タ", "きいろ丸のタ"),
    (
        "#e0aa00",
        "きいろ",
        "triangle",
        "三角",
        "チ",
        "きいろ三角のチ",
    ),
    (
        "#e0aa00",
        "きいろ",
        "square",
        "四角",
        "ツ",
        "きいろ四角のツ",
    ),
    ("#e0aa00", "きいろ", "star", "星", "テ", "きいろ星のテ"),
    (
        "#e0aa00",
        "きいろ",
        "diamond",
        "菱形",
        "ト",
        "きいろ菱形のト",
    ),
    (
        "#ef7d1a",
        "オレンジ",
        "circle",
        "丸",
        "ナ",
        "オレンジ丸のナ",
    ),
    (
        "#ef7d1a",
        "オレンジ",
        "triangle",
        "三角",
        "ニ",
        "オレンジ三角のニ",
    ),
    (
        "#ef7d1a",
        "オレンジ",
        "square",
        "四角",
        "ヌ",
        "オレンジ四角のヌ",
    ),
    ("#ef7d1a", "オレンジ", "star", "星", "ネ", "オレンジ星のネ"),
    (
        "#ef7d1a",
        "オレンジ",
        "diamond",
        "菱形",
        "ノ",
        "オレンジ菱形のノ",
    ),
    (
        "#8b4fc0",
        "むらさき",
        "circle",
        "丸",
        "ハ",
        "むらさき丸のハ",
    ),
    (
        "#8b4fc0",
        "むらさき",
        "triangle",
        "三角",
        "ヒ",
        "むらさき三角のヒ",
    ),
    (
        "#8b4fc0",
        "むらさき",
        "square",
        "四角",
        "フ",
        "むらさき四角のフ",
    ),
    ("#8b4fc0", "むらさき", "star", "星", "ヘ", "むらさき星のヘ"),
    (
        "#8b4fc0",
        "むらさき",
        "diamond",
        "菱形",
        "ホ",
        "むらさき菱形のホ",
    ),
];

/// 命名が時間切れになったときに付く自動名（生き物ごとに固定）。
pub const NANJA_DEFAULT_NAMES: &[&str] = &[
    "モジャ",
    "ポヨン",
    "ニャモ",
    "フワリン",
    "ガブガブ",
    "ピョコ",
    "ムニムニ",
    "トロロ",
    "バブー",
    "コロコロ",
    "スヤスヤ",
    "ノビノビ",
    "ポテポテ",
    "クルリン",
    "モフモフ",
    "プニプニ",
    "ヨチヨチ",
    "ドッシン",
    "ピカリン",
    "スイスイ",
    "ポコポコ",
    "チョロリ",
    "ヌルヌル",
    "ヒョッコリ",
    "ゴロリン",
    "ペタペタ",
    "ワサワサ",
    "ピロリン",
    "タラタラ",
    "ムシャムシャ",
];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 名前文字列の正規化（前後の空白を除き、連続空白を1つに）。
/// 原本の \s は Unicode 空白を含むため char::is_whitespace で寄せる。
pub fn normalize_nanja_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut out = String::new();
    let mut in_ws = false;
    for ch in trimmed.chars() {
        if ch.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(ch);
            in_ws = false;
        }
    }
    out
}

fn ints(v: &Value) -> Vec<i64> {
    v.as_array()
        .map(|a| a.iter().filter_map(|x| x.as_i64()).collect())
        .unwrap_or_default()
}

fn bools(v: &Value) -> Vec<bool> {
    v.as_array()
        .map(|a| a.iter().map(|x| x.as_bool().unwrap_or(false)).collect())
        .unwrap_or_default()
}

fn player_seats(state: &Value) -> Vec<i64> {
    state["players"]
        .as_array()
        .map(|ps| ps.iter().filter_map(|p| p["seat"].as_i64()).collect())
        .unwrap_or_default()
}

fn left_seats(state: &Value) -> Vec<i64> {
    ints(&state["leftSeats"])
}

fn active_seats(state: &Value) -> Vec<i64> {
    let left = left_seats(state);
    player_seats(state)
        .into_iter()
        .filter(|s| !left.contains(s))
        .collect()
}

fn next_active(state: &Value, from: i64) -> i64 {
    let n = state["players"].as_array().map(|p| p.len()).unwrap_or(0) as i64;
    if n == 0 {
        return from;
    }
    let left = left_seats(state);
    for k in 1..=n {
        let cand = (from + k) % n;
        if !left.contains(&cand) {
            return cand;
        }
    }
    from
}

fn finish_game(state: &mut Value) {
    state["phase"] = json!("finished");
    state["namingSeat"] = Value::Null;
    state["namingCreature"] = Value::Null;
    state["namingEndsAt"] = Value::Null;
    state["phaseEndsAt"] = Value::Null;
    let captured = ints(&state["captured"]);
    let best = captured.iter().max().copied().unwrap_or(0);
    let winners: Vec<i64> = player_seats(state)
        .into_iter()
        .filter(|s| captured.get(*s as usize).copied().unwrap_or(0) == best)
        .collect();
    state["winners"] = json!(winners);
}

fn settle_naming(state: &mut Value, name: &str, auto: bool, now: i64) {
    let creature = state["namingCreature"].as_i64();
    let seat = state["namingSeat"].as_i64();
    let (creature, seat) = match (creature, seat) {
        (Some(c), Some(s)) => (c, s),
        _ => return,
    };
    if let Some(names) = state["names"].as_array_mut() {
        if let Some(n) = names.get_mut(creature as usize) {
            *n = json!(name);
        }
    }
    if let Some(by) = state["namedBy"].as_array_mut() {
        if let Some(b) = by.get_mut(creature as usize) {
            *b = json!(seat);
        }
    }
    state["lastEvent"] = json!({
        "type": "named",
        "seat": seat,
        "creature": creature,
        "name": name,
        "auto": auto,
    });
    state["namingSeat"] = Value::Null;
    state["namingCreature"] = Value::Null;
    state["namingEndsAt"] = Value::Null;
    if ints(&state["deck"]).is_empty() {
        finish_game(state);
        return;
    }
    state["phase"] = json!("flip");
    state["phaseEndsAt"] = json!(now + NANJA_FLIP_TIME_MS);
    let last_flipper = state["lastFlipper"].as_i64().unwrap_or(seat);
    let next = next_active(state, last_flipper);
    state["current"] = json!(next);
}

fn settle_dead_round(state: &mut Value, now: i64) {
    state["lastEvent"] = json!({ "type": "dead" });
    let len = state["shoutLocked"]
        .as_array()
        .map(|a| a.len())
        .unwrap_or(0);
    state["shoutLocked"] = json!(vec![false; len]);
    if ints(&state["deck"]).is_empty() {
        finish_game(state);
        return;
    }
    state["phase"] = json!("flip");
    state["phaseEndsAt"] = json!(now + NANJA_FLIP_TIME_MS);
    let from = state["lastFlipper"]
        .as_i64()
        .unwrap_or_else(|| state["current"].as_i64().unwrap_or(0));
    let next = next_active(state, from);
    state["current"] = json!(next);
}

fn apply_flip(state: &mut Value, seat: i64, now: i64) {
    let mut deck = ints(&state["deck"]);
    if deck.is_empty() {
        return;
    }
    let creature = deck.pop().unwrap();
    state["deck"] = json!(deck);
    if let Some(pile) = state["pile"].as_array_mut() {
        pile.push(json!(creature));
    }
    state["lastFlipper"] = json!(seat);
    let len = state["shoutLocked"]
        .as_array()
        .map(|a| a.len())
        .unwrap_or(0);
    state["shoutLocked"] = json!(vec![false; len]);
    state["lastEvent"] = json!({ "type": "flip", "seat": seat, "creature": creature });
    let named = state["names"]
        .as_array()
        .and_then(|ns| ns.get(creature as usize).cloned())
        .unwrap_or(Value::Null);
    if named.is_null() {
        state["phase"] = json!("naming");
        state["namingSeat"] = json!(seat);
        state["namingCreature"] = json!(creature);
        state["namingEndsAt"] = json!(now + NANJA_NAME_TIME_MS);
        state["phaseEndsAt"] = Value::Null;
    } else {
        state["phase"] = json!("shout");
        state["phaseEndsAt"] = json!(now + NANJA_SHOUT_TIME_MS);
    }
}

fn all_active_locked(state: &Value) -> bool {
    let active = active_seats(state);
    let locked = bools(&state["shoutLocked"]);
    !active.is_empty()
        && active
            .iter()
            .all(|s| locked.get(*s as usize).copied().unwrap_or(false))
}

pub fn nanja_standings(state: &Value) -> Vec<Value> {
    let captured = ints(&state["captured"]);
    let left = left_seats(state);
    let mut rows: Vec<Value> = player_seats(state)
        .iter()
        .map(|s| {
            let name = state["players"]
                .as_array()
                .and_then(|ps| ps.iter().find(|p| p["seat"].as_i64() == Some(*s)))
                .map(|p| p["name"].clone())
                .unwrap_or(Value::Null);
            let cap = captured.get(*s as usize).copied().unwrap_or(0);
            let rank = 1 + captured.iter().filter(|c| **c > cap).count() as i64;
            json!({
                "seat": s,
                "name": name,
                "captured": cap,
                "rank": rank,
                "left": left.contains(s),
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        a["rank"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&b["rank"].as_i64().unwrap_or(0))
            .then(
                a["seat"]
                    .as_i64()
                    .unwrap_or(0)
                    .cmp(&b["seat"].as_i64().unwrap_or(0)),
            )
    });
    rows
}

impl OnlineGame for Nanja {
    fn id(&self) -> &'static str {
        "nanja"
    }
    fn title(&self) -> &'static str {
        "ナンジャモンジャ風"
    }
    fn min_players(&self) -> usize {
        2
    }
    fn max_players(&self) -> usize {
        6
    }
    fn cpu_supported(&self) -> bool {
        false
    }
    fn chat_enabled(&self) -> bool {
        true
    }

    fn create_state(
        &self,
        players: &[SeatInfo],
        _options: &Value,
        rng: Rng,
    ) -> Result<Value, String> {
        if players.len() < 2 || players.len() > 6 {
            return Err("ナンジャモンジャ風は2〜6人で遊びます".to_string());
        }
        let mut deck: Vec<i64> = Vec::new();
        for c in 0..NANJA_CREATURES.len() as i64 {
            for _ in 0..NANJA_COPIES_PER_CREATURE {
                deck.push(c);
            }
        }
        for i in (1..deck.len()).rev() {
            let j = (rng() * (i + 1) as f64).floor() as usize;
            deck.swap(i, j);
        }
        Ok(json!({
            "players": players.iter().map(|p| json!({ "seat": p.seat, "name": p.name })).collect::<Vec<_>>(),
            "deck": deck,
            "pile": [],
            "names": vec![Value::Null; NANJA_CREATURES.len()],
            "namedBy": vec![Value::Null; NANJA_CREATURES.len()],
            "current": players[0].seat,
            "lastFlipper": null,
            "phase": "flip",
            "namingSeat": null,
            "namingCreature": null,
            "namingEndsAt": null,
            "phaseEndsAt": now_ms() + NANJA_FLIP_TIME_MS,
            "shoutLocked": vec![false; players.len()],
            "captured": vec![0; players.len()],
            "leftSeats": [],
            "lastEvent": null,
            "winners": null,
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if state["phase"].as_str() == Some("finished") {
            return Err("対局は終了しています".to_string());
        }
        if !player_seats(state).contains(&seat) {
            return Err("参加者ではありません".to_string());
        }
        if left_seats(state).contains(&seat) {
            return Err("退出済みのプレイヤーは操作できません".to_string());
        }
        if !action.is_object() {
            return Err("不明なアクションです".to_string());
        }
        match action["type"].as_str() {
            Some("flip") => {
                if state["phase"].as_str() != Some("flip") {
                    return Err("今はカードをめくれません".to_string());
                }
                if seat != state["current"].as_i64().unwrap_or(-1) {
                    return Err("あなたの手番ではありません".to_string());
                }
                if ints(&state["deck"]).is_empty() {
                    return Err("山札がもうありません".to_string());
                }
                let mut next = state.clone();
                apply_flip(&mut next, seat, now_ms());
                Ok(next)
            }
            Some("name") => {
                if state["phase"].as_str() != Some("naming")
                    || state["namingSeat"].as_i64() != Some(seat)
                {
                    return Err("今は名前を付けられません".to_string());
                }
                let raw_name = action["name"].as_str().unwrap_or("");
                let name = normalize_nanja_name(raw_name);
                if name.is_empty() {
                    return Err("名前を入力してください".to_string());
                }
                if name.chars().count() > NANJA_NAME_MAX {
                    return Err(format!("名前は{}文字までです", NANJA_NAME_MAX));
                }
                let mut next = state.clone();
                settle_naming(&mut next, &name, false, now_ms());
                Ok(next)
            }
            Some("shout") => {
                if state["phase"].as_str() != Some("shout") {
                    return Err("今は叫べません".to_string());
                }
                let locked = bools(&state["shoutLocked"]);
                if locked.get(seat as usize).copied().unwrap_or(false) {
                    return Err("この山ではもう叫べません".to_string());
                }
                let pile = ints(&state["pile"]);
                let top = match pile.last() {
                    Some(t) => *t,
                    None => return Err("場の山がありません".to_string()),
                };
                let answer = state["names"]
                    .as_array()
                    .and_then(|ns| ns.get(top as usize).cloned())
                    .unwrap_or(Value::Null);
                let answer = match answer.as_str() {
                    Some(a) => a.to_string(),
                    None => return Err("この生き物にはまだ名前がありません".to_string()),
                };
                let said = normalize_nanja_name(action["name"].as_str().unwrap_or(""));
                let mut next = state.clone();
                if said == answer {
                    let count = pile.len() as i64;
                    if let Some(cap) = next["captured"].as_array_mut() {
                        if let Some(c) = cap.get_mut(seat as usize) {
                            *c = json!(c.as_i64().unwrap_or(0) + count);
                        }
                    }
                    next["pile"] = json!([]);
                    let len = next["shoutLocked"].as_array().map(|a| a.len()).unwrap_or(0);
                    next["shoutLocked"] = json!(vec![false; len]);
                    next["lastEvent"] = json!({
                        "type": "won",
                        "seat": seat,
                        "creature": top,
                        "name": answer,
                        "count": count,
                    });
                    if ints(&next["deck"]).is_empty() {
                        finish_game(&mut next);
                        return Ok(next);
                    }
                    next["phase"] = json!("flip");
                    next["phaseEndsAt"] = json!(now_ms() + NANJA_FLIP_TIME_MS);
                    next["current"] = json!(seat);
                    return Ok(next);
                }
                if let Some(l) = next["shoutLocked"].as_array_mut() {
                    if let Some(x) = l.get_mut(seat as usize) {
                        *x = json!(true);
                    }
                }
                next["lastEvent"] = json!({ "type": "wrong", "seat": seat });
                if all_active_locked(&next) {
                    settle_dead_round(&mut next, now_ms());
                }
                Ok(next)
            }
            _ => Err("不明なアクションです".to_string()),
        }
    }

    fn view_for(&self, state: &Value, _seat: i64) -> Value {
        let finished = state["phase"].as_str() == Some("finished");
        let names = state["names"].as_array().cloned().unwrap_or_default();
        let pile = ints(&state["pile"]);
        json!({
            "players": state["players"],
            "deckCount": ints(&state["deck"]).len() as i64,
            "pile": pile,
            "pileCount": pile.len() as i64,
            "top": pile.last().copied(),
            "names": if finished {
                Value::Array(names.clone())
            } else {
                Value::Array(vec![Value::Null; names.len()])
            },
            "named": names.iter().map(|n| !n.is_null()).collect::<Vec<_>>(),
            "namedBy": state["namedBy"],
            "current": state["current"],
            "lastFlipper": state["lastFlipper"],
            "phase": state["phase"],
            "namingSeat": state["namingSeat"],
            "namingCreature": state["namingCreature"],
            "namingEndsAt": state["namingEndsAt"],
            "phaseEndsAt": state["phaseEndsAt"],
            "shoutLocked": state["shoutLocked"],
            "captured": state["captured"],
            "leftSeats": state["leftSeats"],
            "lastEvent": state["lastEvent"],
            "winners": state["winners"],
            "standings": if finished { Value::Array(nanja_standings(state)) } else { Value::Null },
            "finished": finished,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "flip" => Some(json!({ "type": "flip" })),
            "name" | "shout" => {
                let name = obj.get("name")?.as_str()?;
                // 原本は JS の .length（UTF-16 単位）で 100 を上限にする。
                if name.encode_utf16().count() > 100 {
                    return None;
                }
                Some(json!({ "type": obj.get("type")?.as_str()?, "name": name }))
            }
            _ => None,
        }
    }

    fn phase_of(&self, state: &Value) -> String {
        state["phase"].as_str().unwrap_or("").to_string()
    }

    fn is_finished(&self, state: &Value) -> bool {
        state["phase"].as_str() == Some("finished")
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        match state["phase"].as_str().unwrap_or("") {
            "naming" => {
                let ends = state["namingEndsAt"].as_i64()?;
                if now < ends {
                    return None;
                }
                let mut next = state.clone();
                let creature = next["namingCreature"].as_i64().unwrap_or(0);
                let name = NANJA_DEFAULT_NAMES
                    .get(creature as usize)
                    .copied()
                    .unwrap_or("モジャ");
                settle_naming(&mut next, name, true, now);
                Some(next)
            }
            "flip" => {
                let ends = state["phaseEndsAt"].as_i64()?;
                if now < ends {
                    return None;
                }
                let mut next = state.clone();
                if ints(&next["deck"]).is_empty() {
                    finish_game(&mut next);
                    return Some(next);
                }
                let current = next["current"].as_i64().unwrap_or(0);
                if left_seats(&next).contains(&current) {
                    let nc = next_active(&next, current);
                    next["current"] = json!(nc);
                    next["phaseEndsAt"] = json!(now + NANJA_FLIP_TIME_MS);
                    return Some(next);
                }
                apply_flip(&mut next, current, now);
                Some(next)
            }
            "shout" => {
                let ends = state["phaseEndsAt"].as_i64()?;
                if now < ends {
                    return None;
                }
                let mut next = state.clone();
                settle_dead_round(&mut next, now);
                Some(next)
            }
            _ => None,
        }
    }

    fn on_player_left(&self, state: &Value, seat: i64) -> Option<Result<Value, String>> {
        if state["phase"].as_str() == Some("finished") {
            return Some(Ok(state.clone()));
        }
        if !player_seats(state).contains(&seat) {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        if !left_seats(&next).contains(&seat) {
            if let Some(left) = next["leftSeats"].as_array_mut() {
                left.push(json!(seat));
            }
        }
        next["lastEvent"] = json!({ "type": "left", "seat": seat });
        if active_seats(&next).len() <= 1 {
            finish_game(&mut next);
            return Some(Ok(next));
        }
        if next["phase"].as_str() == Some("naming") && next["namingSeat"].as_i64() == Some(seat) {
            let creature = next["namingCreature"].as_i64().unwrap_or(0);
            let name = NANJA_DEFAULT_NAMES
                .get(creature as usize)
                .copied()
                .unwrap_or("モジャ");
            settle_naming(&mut next, name, true, now_ms());
            return Some(Ok(next));
        }
        if next["phase"].as_str() == Some("flip") && next["current"].as_i64() == Some(seat) {
            let nc = next_active(&next, seat);
            next["current"] = json!(nc);
            next["phaseEndsAt"] = json!(now_ms() + NANJA_FLIP_TIME_MS);
        }
        if next["phase"].as_str() == Some("shout") && all_active_locked(&next) {
            settle_dead_round(&mut next, now_ms());
            return Some(Ok(next));
        }
        Some(Ok(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players(n: usize) -> Vec<SeatInfo> {
        (0..n)
            .map(|i| SeatInfo {
                seat: i as i64,
                name: format!("P{}", i),
            })
            .collect()
    }

    fn zero_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    #[test]
    fn initial_deck() {
        let mut rng = zero_rng();
        let state = NANJA
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(ints(&state["deck"]).len(), 120);
        assert_eq!(state["phase"], json!("flip"));
        assert_eq!(state["current"], json!(0));
        let view = NANJA.view_for(&state, 0);
        assert_eq!(view["deckCount"], json!(120));
        assert_eq!(view["top"], Value::Null);
        assert_eq!(view["named"].as_array().unwrap().len(), 30);
    }

    #[test]
    fn player_count_error() {
        let mut rng = zero_rng();
        assert_eq!(
            NANJA
                .create_state(&players(1), &Value::Null, &mut rng)
                .unwrap_err(),
            "ナンジャモンジャ風は2〜6人で遊びます"
        );
    }

    #[test]
    fn flip_then_name_then_next_flip() {
        let mut rng = zero_rng();
        let mut state = NANJA
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        // 他人の手番エラー。
        assert_eq!(
            NANJA
                .apply_action(&state, 1, &json!({"type": "flip"}), &mut rng)
                .unwrap_err(),
            "あなたの手番ではありません"
        );
        state = NANJA
            .apply_action(&state, 0, &json!({"type": "flip"}), &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("naming"));
        assert_eq!(state["namingSeat"], json!(0));
        let creature = state["namingCreature"].as_i64().unwrap();
        // 名前はビューで伏せられるが named は立つ。
        let view = NANJA.view_for(&state, 1);
        assert_eq!(view["names"][creature as usize], Value::Null);
        state = NANJA
            .apply_action(
                &state,
                0,
                &json!({"type": "name", "name": "  テスト  "}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("flip"));
        assert_eq!(state["names"][creature as usize], json!("テスト"));
        assert_eq!(state["current"], json!(1)); // 次の手番
        let view = NANJA.view_for(&state, 1);
        assert_eq!(view["named"][creature as usize], json!(true));
        assert_eq!(view["names"][creature as usize], Value::Null); // 対局中は秘匿
    }

    #[test]
    fn naming_timeout_uses_default_name() {
        let mut rng = zero_rng();
        let mut state = NANJA
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        state = NANJA
            .apply_action(&state, 0, &json!({"type": "flip"}), &mut rng)
            .unwrap();
        let creature = state["namingCreature"].as_i64().unwrap();
        let ends = state["namingEndsAt"].as_i64().unwrap();
        assert!(NANJA.tick(&state, ends - 1).is_none());
        let next = NANJA.tick(&state, ends).unwrap();
        assert_eq!(
            next["names"][creature as usize],
            json!(NANJA_DEFAULT_NAMES[creature as usize])
        );
        assert_eq!(next["lastEvent"]["auto"], json!(true));
    }

    #[test]
    fn name_length_error() {
        let mut rng = zero_rng();
        let mut state = NANJA
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        state = NANJA
            .apply_action(&state, 0, &json!({"type": "flip"}), &mut rng)
            .unwrap();
        assert_eq!(
            NANJA
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "name", "name": "あいうえおかきくけこさしす"}),
                    &mut rng
                )
                .unwrap_err(),
            "名前は12文字までです"
        );
        assert_eq!(
            NANJA
                .apply_action(&state, 0, &json!({"type": "name", "name": "   "}), &mut rng)
                .unwrap_err(),
            "名前を入力してください"
        );
    }

    #[test]
    fn shout_win_takes_pile() {
        let mut rng = zero_rng();
        // 手組み状態: 生き物0に名前「モジャ」が付き、場に2枚、山札残りあり。
        let mut state = NANJA
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        state["names"][0] = json!("モジャ");
        state["namedBy"][0] = json!(0);
        state["pile"] = json!([3, 0]);
        state["phase"] = json!("shout");
        state["phaseEndsAt"] = json!(now_ms() + 30000);
        // 誤答でロック。
        let wrong = NANJA
            .apply_action(
                &state,
                1,
                &json!({"type": "shout", "name": "ポヨン"}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(wrong["shoutLocked"][1], json!(true));
        assert_eq!(
            NANJA
                .apply_action(
                    &wrong,
                    1,
                    &json!({"type": "shout", "name": "モジャ"}),
                    &mut rng
                )
                .unwrap_err(),
            "この山ではもう叫べません"
        );
        // 正解で山を取る。
        let won = NANJA
            .apply_action(
                &state,
                1,
                &json!({"type": "shout", "name": "モジャ"}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(won["captured"][1], json!(2));
        assert_eq!(won["pile"].as_array().unwrap().len(), 0);
        assert_eq!(won["phase"], json!("flip"));
        assert_eq!(won["current"], json!(1));
    }

    #[test]
    fn parse_action_validation() {
        assert_eq!(
            NANJA.parse_action(&json!({"type": "flip"})),
            Some(json!({"type": "flip"}))
        );
        assert_eq!(
            NANJA.parse_action(&json!({"type": "name", "name": "x"})),
            Some(json!({"type": "name", "name": "x"}))
        );
        assert_eq!(
            NANJA.parse_action(&json!({"type": "name", "name": 1})),
            None
        );
    }
}
