//! 原本 web/lib/worldbox/casino.ts / casino-games.ts / casino-session.ts と
//! web/lib/games/blackjack.ts の純粋ロジック移植。
//!
//! 乱数は呼び出し側が `&mut dyn FnMut() -> f64` で注入する（原本の rng 引数）。
//! ブラックジャックの状態は原本どおり JSON 値（BjState）で保持する。

use serde_json::{json, Map, Value};

use super::super::g2::lobby::LobbyObject;

// ---------------------------------------------------------------- casino.ts

pub const CASINO_BET_MIN: i64 = 10;
pub const CASINO_BET_MAX: i64 = 1_000_000;
pub const CASINO_SESSION_TTL_MS: i64 = 30 * 60 * 1000;

pub fn validate_casino_bet(value: &Value) -> Option<i64> {
    let n = value.as_f64()?;
    if !n.is_finite() || n.fract() != 0.0 {
        return None;
    }
    let n = n as i64;
    if !(CASINO_BET_MIN..=CASINO_BET_MAX).contains(&n) {
        return None;
    }
    Some(n)
}

/// (glyph, weight, triple)
pub const SLOT_SYMBOLS: &[(&str, i64, f64)] = &[
    ("7", 1, 300.0),
    ("◆", 3, 60.0),
    ("★", 5, 20.0),
    ("●", 8, 8.0),
    ("▲", 11, 4.0),
    ("■", 14, 3.0),
];
pub const SLOT_PAIR_MULTIPLIER: f64 = 1.2;

fn draw_symbol(rng: &mut dyn FnMut() -> f64) -> usize {
    let total: i64 = SLOT_SYMBOLS.iter().map(|s| s.1).sum();
    let mut roll = rng() * total as f64;
    for (i, s) in SLOT_SYMBOLS.iter().enumerate() {
        roll -= s.1 as f64;
        if roll < 0.0 {
            return i;
        }
    }
    SLOT_SYMBOLS.len() - 1
}

pub fn slot_multiplier(reels: [usize; 3]) -> f64 {
    let (a, b, c) = (reels[0], reels[1], reels[2]);
    if a == b && b == c {
        return SLOT_SYMBOLS[a].2;
    }
    if a == b || b == c || a == c {
        return SLOT_PAIR_MULTIPLIER;
    }
    0.0
}

/// 原本 playSlot。戻り値は { reels, multiplier, payout }。
pub fn play_slot(bet: i64, rng: &mut dyn FnMut() -> f64) -> Value {
    let reels = [draw_symbol(rng), draw_symbol(rng), draw_symbol(rng)];
    let multiplier = slot_multiplier(reels);
    json!({
        "reels": [reels[0], reels[1], reels[2]],
        "multiplier": multiplier,
        "payout": (bet as f64 * multiplier).floor() as i64,
    })
}

pub const ROULETTE_RED: &[i64] = &[
    1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36,
];

pub fn roulette_color(n: i64) -> &'static str {
    if n == 0 {
        "green"
    } else if ROULETTE_RED.contains(&n) {
        "red"
    } else {
        "black"
    }
}

/// 原本 playRoulette。戻り値は { number, color, payout }。
pub fn play_roulette(bet: i64, pick: &str, rng: &mut dyn FnMut() -> f64) -> Value {
    let number = ((rng() * 37.0).floor() as i64).min(36);
    let color = roulette_color(number);
    json!({
        "number": number,
        "color": color,
        "payout": if color == pick { bet * 2 } else { 0 },
    })
}

pub fn casino_reason(game: &str) -> &'static str {
    match game {
        "slot" => "casino_slot",
        "roulette" => "casino_roulette",
        _ => "casino_dice",
    }
}

pub const SLOT7_PREPAY_REASON: &str = "casino_slot7_prepay";
pub const SLOT7_SETTLE_REASON: &str = "casino_slot7";
pub const SLOT7_PENALTY_REASON: &str = "casino_slot7_penalty";
pub const DOUBLE_BET_REASON: &str = "casino_double_bet";
pub const DOUBLE_SETTLE_REASON: &str = "casino_double";
pub const BLACKJACK_BET_REASON: &str = "casino_blackjack_bet";
pub const BLACKJACK_SETTLE_REASON: &str = "casino_blackjack";

pub fn is_casino_spend_reason(reason: &str) -> bool {
    reason.starts_with("casino_")
}

pub fn sprite_machine(sprite: &str) -> Option<&'static str> {
    Some(match sprite {
        "slot_machine" => "slot",
        "slot7_machine" => "slot7",
        "roulette_table" | "casino_table" => "roulette",
        "dice_table" => "dice",
        "blackjack_table" => "blackjack",
        "double_machine" => "double",
        _ => return None,
    })
}

/// 原本 casinoMachineNear（オブジェクト矩形を1タイル広げた範囲、距離は
/// max(|tx-x|, |ty-y|) の最小）。
pub fn casino_machine_near(objects: &[LobbyObject], tx: i64, ty: i64) -> Option<&'static str> {
    let mut best: Option<&'static str> = None;
    let mut best_dist = i64::MAX;
    for o in objects {
        let Some(machine) = sprite_machine(o.sprite) else {
            continue;
        };
        if tx < o.x - 1 || tx > o.x + o.w || ty < o.y - 1 || ty > o.y + o.h {
            continue;
        }
        let dist = (tx - o.x).abs().max((ty - o.y).abs());
        if dist < best_dist {
            best_dist = dist;
            best = Some(machine);
        }
    }
    best
}

// ---------------------------------------------------------------- casino-games.ts

#[derive(Clone, Debug, PartialEq)]
pub struct CasinoUserState {
    pub kakuhen: i64,
    pub six_counter: i64,
    pub lose_streak: i64,
    pub win_streak: i64,
    pub internal_mode: String,
}

impl Default for CasinoUserState {
    fn default() -> Self {
        CasinoUserState {
            kakuhen: 0,
            six_counter: 0,
            lose_streak: 0,
            win_streak: 0,
            internal_mode: "NORMAL".to_string(),
        }
    }
}

pub fn clean_casino_user_state(raw: Option<&Value>) -> CasinoUserState {
    let mut out = CasinoUserState::default();
    let Some(r) = raw.and_then(|v| v.as_object()) else {
        return out;
    };
    for (key, slot) in [
        ("kakuhen", &mut out.kakuhen),
        ("sixCounter", &mut out.six_counter),
        ("loseStreak", &mut out.lose_streak),
        ("winStreak", &mut out.win_streak),
    ] {
        if let Some(v) = r.get(key).and_then(|v| v.as_f64()) {
            if v.is_finite() && v > 0.0 {
                *slot = v.floor() as i64;
            }
        }
    }
    if let Some(mode) = r.get("internalMode").and_then(|v| v.as_str()) {
        if ["NORMAL", "HELL", "CHARGE", "FEVER"].contains(&mode) {
            out.internal_mode = mode.to_string();
        }
    }
    out
}

pub fn casino_user_state_value(st: &CasinoUserState) -> Value {
    json!({
        "kakuhen": st.kakuhen,
        "sixCounter": st.six_counter,
        "loseStreak": st.lose_streak,
        "winStreak": st.win_streak,
        "internalMode": st.internal_mode,
    })
}

pub fn public_user_state_view(st: &CasinoUserState) -> Value {
    json!({ "kakuhen": st.kakuhen, "internalMode": st.internal_mode })
}

pub fn slot7_reel_weights(kakuhen: bool) -> [i64; 10] {
    let six = if kakuhen { 14 } else { 16 };
    [8, 8, 8, 8, 8, 8, six, 5, 8, 8]
}

fn pick_weighted(weights: &[i64], rng: &mut dyn FnMut() -> f64) -> i64 {
    let total: i64 = weights.iter().sum();
    let mut x = rng() * total as f64;
    for (i, w) in weights.iter().enumerate() {
        x -= *w as f64;
        if x < 0.0 {
            return i as i64;
        }
    }
    (weights.len() - 1) as i64
}

fn slot7_base_multiplier(max_match: i64) -> f64 {
    match max_match {
        2 => 1.1,
        3 => 6.0,
        4 => 25.0,
        5 => 120.0,
        6 => 500.0,
        7 => 2000.0,
        _ => 0.0,
    }
}

/// 原本 spinSlot7（userState を破壊的に更新）。戻り値は Spin 結果 JSON。
pub fn spin_slot7(st: &mut CasinoUserState, bet: i64, rng: &mut dyn FnMut() -> f64) -> Value {
    let kakuhen_active = st.kakuhen > 0;
    let streak = st.lose_streak;
    if kakuhen_active {
        st.six_counter += 1;
    }
    let mut force_six = false;
    if !kakuhen_active {
        let counter = st.six_counter;
        if rng() < counter as f64 * 0.01 {
            st.six_counter = 0;
            force_six = rng() < 0.5;
        }
    }
    let weights = slot7_reel_weights(kakuhen_active);
    let mut reels: Vec<i64> = Vec::new();
    if force_six {
        reels.extend([6; 5]);
        reels.push(pick_weighted(&[1; 10], rng));
        reels.push(pick_weighted(&[1; 10], rng));
    } else {
        for _ in 0..7 {
            reels.push(pick_weighted(&weights, rng));
        }
    }
    let mut counts = [0i64; 10];
    for d in &reels {
        counts[*d as usize] += 1;
    }
    let max_match = *counts.iter().max().unwrap_or(&0);
    let matched = reels
        .iter()
        .copied()
        .find(|d| counts[*d as usize] == max_match)
        .unwrap_or(reels[0]);
    let mut events: Vec<&str> = Vec::new();
    let mut reward: i64 = 0;
    let mut penalty: i64 = 0;
    let mut six_event = false;
    if streak >= 3 {
        reward = bet * 50;
        st.lose_streak = 0;
        events.push("pity");
    } else if max_match >= 2 {
        reward = (bet as f64 * slot7_base_multiplier(max_match)).floor() as i64;
        if matched == 7 {
            reward *= 5;
            events.push("seven_bonus");
            if max_match >= 3 {
                st.kakuhen = 7;
                events.push("kakuhen_start");
            }
        } else if matched == 6 && !kakuhen_active {
            if max_match >= 5 {
                six_event = true;
                reward = 0;
                events.push("six_confiscate");
            } else {
                penalty = (bet as f64 * 9.0).floor() as i64;
                reward = 0;
                events.push("six_penalty");
            }
        }
        if kakuhen_active {
            if max_match >= 3 && matched == 6 {
                st.kakuhen -= 1;
                events.push("kakuhen_decrease");
            } else {
                reward = (reward as f64 * 3.0).floor() as i64;
                events.push("kakuhen_multiplier");
            }
            if counts[7] >= 2 {
                st.kakuhen += 1;
                events.push("kakuhen_extend");
            }
            if reels.iter().all(|d| *d == 7) {
                reward = bet * 100_000;
                six_event = false;
                events.push("super_jackpot");
            }
        }
        st.lose_streak = 0;
    } else {
        st.lose_streak = streak + 1;
    }
    if kakuhen_active {
        st.kakuhen -= 1;
        if st.kakuhen <= 0 {
            st.kakuhen = 0;
            events.push("kakuhen_end");
        }
    }
    json!({
        "reels": reels,
        "maxMatch": max_match,
        "matchedNumber": matched,
        "reward": reward,
        "penalty": penalty,
        "sixEvent": six_event,
        "events": events,
        "kakuhen": st.kakuhen,
    })
}

// ---- ダブルアップ

pub struct DoubleState {
    pub bet: i64,
    pub multiplier: f64,
    pub streak: i64,
}

/// 原本 doubleGo。戻り値は { win, multiplier, streak, currentValue, finished }。
pub fn double_go(
    session: &mut DoubleState,
    st: &mut CasinoUserState,
    rng: &mut dyn FnMut() -> f64,
) -> Value {
    let rate = if st.internal_mode == "FEVER" {
        0.75
    } else {
        0.6
    };
    let win = rng() < rate;
    if win {
        session.streak += 1;
        session.multiplier *= 1.6;
        st.win_streak += 1;
        st.lose_streak = 0;
        if st.internal_mode == "CHARGE" {
            st.internal_mode = "FEVER".to_string();
        }
        if st.internal_mode == "FEVER" && st.win_streak >= 3 {
            st.internal_mode = "NORMAL".to_string();
            st.win_streak = 0;
        }
        return json!({
            "win": true,
            "multiplier": session.multiplier,
            "streak": session.streak,
            "currentValue": (session.bet as f64 * session.multiplier).floor() as i64,
            "finished": false,
        });
    }
    st.lose_streak += 1;
    st.win_streak = 0;
    if st.lose_streak >= 6 {
        st.internal_mode = "CHARGE".to_string();
    } else if st.lose_streak >= 3 {
        st.internal_mode = "HELL".to_string();
    }
    json!({
        "win": false,
        "multiplier": session.multiplier,
        "streak": session.streak,
        "currentValue": (session.bet as f64 * session.multiplier).floor() as i64,
        "finished": true,
    })
}

/// 原本 doubleCashout（500 超で HELL 落ち）。
pub fn double_cashout(session: &DoubleState, st: &mut CasinoUserState) -> i64 {
    let payout = (session.bet as f64 * session.multiplier).floor() as i64;
    if payout > 500 {
        st.internal_mode = "HELL".to_string();
    }
    payout
}

// ---- ダイス

/// 原本 validateDice。問題があればエラーコード、無ければ None。
pub fn validate_dice(max_value: f64, number: f64) -> Option<&'static str> {
    if !max_value.is_finite() || max_value.fract() != 0.0 || !(5.0..=10000.0).contains(&max_value) {
        return Some("invalid_dice_range");
    }
    if !number.is_finite() || number.fract() != 0.0 || number < 1.0 || number > max_value {
        return Some("invalid_dice_number");
    }
    None
}

pub fn roll_dice(max_value: i64, rng: &mut dyn FnMut() -> f64) -> i64 {
    (rng() * max_value as f64).floor() as i64 + 1
}

// ---------------------------------------------------------------- casino-session.ts

#[derive(Clone, Debug, PartialEq)]
pub enum CasinoSession {
    Slot7 {
        bet: i64,
        total: i64,
        remaining: i64,
        prepay_op_id: String,
        pending_reward: i64,
        pending_penalty: i64,
        last_reels: Option<Vec<i64>>,
        last_events: Vec<String>,
        created_at: i64,
    },
    Double {
        bet: i64,
        multiplier: f64,
        streak: i64,
        prepay_op_id: String,
        busted: bool,
        created_at: i64,
    },
    Blackjack {
        bet: i64,
        spend_op_ids: Vec<String>,
        bj: Value,
        created_at: i64,
    },
}

impl CasinoSession {
    pub fn kind(&self) -> &'static str {
        match self {
            CasinoSession::Slot7 { .. } => "slot7",
            CasinoSession::Double { .. } => "double",
            CasinoSession::Blackjack { .. } => "blackjack",
        }
    }
    pub fn created_at(&self) -> i64 {
        match self {
            CasinoSession::Slot7 { created_at, .. }
            | CasinoSession::Double { created_at, .. }
            | CasinoSession::Blackjack { created_at, .. } => *created_at,
        }
    }
    /// 先払い spend オプ ID 群。
    pub fn spend_ids(&self) -> Vec<String> {
        match self {
            CasinoSession::Slot7 { prepay_op_id, .. }
            | CasinoSession::Double { prepay_op_id, .. } => vec![prepay_op_id.clone()],
            CasinoSession::Blackjack { spend_op_ids, .. } => spend_op_ids.clone(),
        }
    }
    pub fn to_value(&self) -> Value {
        match self {
            CasinoSession::Slot7 {
                bet,
                total,
                remaining,
                prepay_op_id,
                pending_reward,
                pending_penalty,
                last_reels,
                last_events,
                created_at,
            } => json!({
                "kind": "slot7", "bet": bet, "total": total, "remaining": remaining,
                "prepayOpId": prepay_op_id, "pendingReward": pending_reward,
                "pendingPenalty": pending_penalty, "lastReels": last_reels,
                "lastEvents": last_events, "createdAt": created_at,
            }),
            CasinoSession::Double {
                bet,
                multiplier,
                streak,
                prepay_op_id,
                busted,
                created_at,
            } => {
                let mut m = Map::new();
                m.insert("kind".into(), json!("double"));
                m.insert("bet".into(), json!(bet));
                m.insert("multiplier".into(), json!(multiplier));
                m.insert("streak".into(), json!(streak));
                m.insert("prepayOpId".into(), json!(prepay_op_id));
                m.insert("createdAt".into(), json!(created_at));
                if *busted {
                    m.insert("busted".into(), json!(true));
                }
                Value::Object(m)
            }
            CasinoSession::Blackjack {
                bet,
                spend_op_ids,
                bj,
                created_at,
            } => json!({
                "kind": "blackjack", "bet": bet, "spendOpIds": spend_op_ids,
                "bj": bj, "createdAt": created_at,
            }),
        }
    }
}

fn pos_int(v: Option<&Value>) -> Option<i64> {
    let n = v?.as_f64()?;
    if n.is_finite() && n.fract() == 0.0 && n > 0.0 {
        Some(n as i64)
    } else {
        None
    }
}

/// 原本 cleanCasinoSession。
pub fn clean_casino_session(raw: Option<&Value>) -> Option<CasinoSession> {
    let r = raw?.as_object()?;
    let created_at = match r.get("createdAt").and_then(|v| v.as_f64()) {
        Some(n) if n > 0.0 => n as i64,
        _ => 0,
    };
    if created_at == 0 {
        return None;
    }
    match r.get("kind").and_then(|v| v.as_str()) {
        Some("slot7") => {
            let bet = pos_int(r.get("bet"))?;
            let total = pos_int(r.get("total"))?;
            let remaining = match r.get("remaining").and_then(|v| v.as_f64()) {
                Some(n) if n >= 0.0 => n.floor() as i64,
                _ => return None,
            };
            let prepay_op_id = r.get("prepayOpId")?.as_str()?.to_string();
            let nonneg = |key: &str| -> i64 {
                match r.get(key).and_then(|v| v.as_f64()) {
                    Some(n) if n > 0.0 => n.floor() as i64,
                    _ => 0,
                }
            };
            let last_reels = match r.get("lastReels") {
                Some(Value::Array(a)) => Some(
                    a.iter()
                        .filter_map(|v| v.as_f64().map(|n| n as i64))
                        .collect::<Vec<i64>>(),
                ),
                _ => None,
            };
            let last_events = match r.get("lastEvents") {
                Some(Value::Array(a)) => a
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect(),
                _ => Vec::new(),
            };
            Some(CasinoSession::Slot7 {
                bet,
                total,
                remaining,
                prepay_op_id,
                pending_reward: nonneg("pendingReward"),
                pending_penalty: nonneg("pendingPenalty"),
                last_reels,
                last_events,
                created_at,
            })
        }
        Some("double") => {
            let bet = pos_int(r.get("bet"))?;
            let prepay_op_id = r.get("prepayOpId")?.as_str()?.to_string();
            let multiplier = match r.get("multiplier").and_then(|v| v.as_f64()) {
                Some(n) if n >= 1.0 => n,
                _ => 1.0,
            };
            let streak = match r.get("streak").and_then(|v| v.as_f64()) {
                Some(n) if n >= 0.0 => n.floor() as i64,
                _ => 0,
            };
            Some(CasinoSession::Double {
                bet,
                multiplier,
                streak,
                prepay_op_id,
                busted: r.get("busted").and_then(|v| v.as_bool()) == Some(true),
                created_at,
            })
        }
        Some("blackjack") => {
            let bet = pos_int(r.get("bet"))?;
            let ids: Vec<String> = match r.get("spendOpIds") {
                Some(Value::Array(a)) => a
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect(),
                _ => return None,
            };
            if ids.is_empty() {
                return None;
            }
            let bj = r.get("bj")?;
            if !bj.is_object() {
                return None;
            }
            Some(CasinoSession::Blackjack {
                bet,
                spend_op_ids: ids,
                bj: bj.clone(),
                created_at,
            })
        }
        _ => None,
    }
}

/// 原本 publicSessionView。
pub fn public_session_view(session: &CasinoSession) -> Value {
    match session {
        CasinoSession::Slot7 {
            bet,
            total,
            remaining,
            pending_reward,
            pending_penalty,
            last_reels,
            last_events,
            ..
        } => json!({
            "kind": "slot7", "bet": bet, "total": total, "remaining": remaining,
            "pendingReward": pending_reward, "pendingPenalty": pending_penalty,
            "lastReels": last_reels, "lastEvents": last_events,
        }),
        CasinoSession::Double {
            bet,
            multiplier,
            streak,
            busted,
            ..
        } => json!({
            "kind": "double", "bet": bet, "multiplier": multiplier, "streak": streak,
            "currentValue": (*bet as f64 * *multiplier).floor() as i64,
            "busted": busted,
        }),
        CasinoSession::Blackjack { bet, bj, .. } => {
            let in_play = bj.get("phase").and_then(|v| v.as_str()) == Some("player");
            let dealer = bj.get("dealerHand").cloned().unwrap_or(json!([]));
            let dealer_view = if in_play {
                match &dealer {
                    Value::Array(a) => Value::Array(a.iter().take(1).cloned().collect()),
                    other => other.clone(),
                }
            } else {
                dealer
            };
            let outcome = bj
                .get("result")
                .and_then(|r| r.get("outcome"))
                .cloned()
                .unwrap_or(Value::Null);
            json!({
                "kind": "blackjack", "bet": bet,
                "totalBet": bj.get("bet").cloned().unwrap_or(json!(0)),
                "doubled": bj.get("doubled").cloned().unwrap_or(json!(false)),
                "playerHand": bj.get("playerHand").cloned().unwrap_or(json!([])),
                "dealerHand": dealer_view,
                "dealerHidden": in_play,
                "phase": bj.get("phase").cloned().unwrap_or(Value::Null),
                "outcome": outcome,
            })
        }
    }
}

// ---------------------------------------------------------------- blackjack.ts
// BjState は JSON 値で保持する（保存形式を原本と同一にする）。

pub const BJ_MIN_BET: i64 = 10;
pub const BJ_INITIAL_CHIPS: i64 = 1000;

fn bj_next_random(rng: i32) -> (f64, i32) {
    let mut t = rng.wrapping_add(0x6d2b79f5);
    t = (t ^ ((t as u32 >> 15) as i32)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ ((t as u32 >> 7) as i32)).wrapping_mul(t | 61));
    let value = ((t ^ ((t as u32 >> 14) as i32)) as u32) as f64 / 4294967296.0;
    (value, t)
}

fn bj_create_deck() -> Vec<Value> {
    let mut deck = Vec::new();
    for suit in ["spade", "heart", "diamond", "club"] {
        for rank in 1..=13 {
            deck.push(json!({ "suit": suit, "rank": rank }));
        }
    }
    deck
}

fn bj_shuffle(mut deck: Vec<Value>, rng_state: i32) -> (Vec<Value>, i32) {
    let mut r = rng_state;
    let mut i = deck.len();
    while i > 1 {
        i -= 1;
        let (value, next) = bj_next_random(r);
        r = next;
        let j = (value * (i + 1) as f64).floor() as usize;
        deck.swap(i, j);
    }
    (deck, r)
}

pub fn bj_create_game(seed: i64, chips: i64) -> Value {
    let (deck, rng) = bj_shuffle(bj_create_deck(), seed as i32);
    json!({
        "chips": chips.max(0),
        "bet": 0,
        "doubled": false,
        "deck": deck,
        "playerHand": [],
        "dealerHand": [],
        "phase": "betting",
        "result": null,
        "rng": rng,
        "round": 0,
    })
}

/// 原本 handValue。戻り値 (total, soft)。
pub fn bj_hand_value(hand: &Value) -> (i64, bool) {
    let mut total = 0i64;
    let mut aces = 0i64;
    if let Some(cards) = hand.as_array() {
        for card in cards {
            let rank = card.get("rank").and_then(|v| v.as_i64()).unwrap_or(0);
            if rank == 1 {
                aces += 1;
                total += 11;
            } else {
                total += rank.min(10);
            }
        }
    }
    let mut soft_aces = aces;
    while total > 21 && soft_aces > 0 {
        total -= 10;
        soft_aces -= 1;
    }
    (total, soft_aces > 0)
}

fn bj_is_blackjack(hand: &Value) -> bool {
    hand.as_array().map(|a| a.len()) == Some(2) && bj_hand_value(hand).0 == 21
}

fn bj_settle(state: &Value, outcome: &str, message: String) -> Value {
    let bet = state.get("bet").and_then(|v| v.as_i64()).unwrap_or(0);
    let returned = match outcome {
        "blackjack" => bet + (bet * 3) / 2,
        "win" => bet * 2,
        "push" => bet,
        _ => 0,
    };
    let chips = state.get("chips").and_then(|v| v.as_i64()).unwrap_or(0);
    let mut out = state.clone();
    out["chips"] = json!(chips + returned);
    out["phase"] = json!("settled");
    out["result"] = json!({
        "outcome": outcome,
        "delta": returned - bet,
        "message": message,
    });
    out
}

fn bj_dealer_play_and_settle(state: &Value) -> Value {
    let mut deck: Vec<Value> = state
        .get("deck")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    let mut dealer: Vec<Value> = state
        .get("dealerHand")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    while bj_hand_value(&Value::Array(dealer.clone())).0 < 17 && !deck.is_empty() {
        dealer.push(deck.remove(0));
    }
    let mut s = state.clone();
    s["deck"] = json!(deck);
    s["dealerHand"] = json!(dealer);
    let player = bj_hand_value(s.get("playerHand").unwrap_or(&Value::Null)).0;
    let dealer_total = bj_hand_value(s.get("dealerHand").unwrap_or(&Value::Null)).0;
    if dealer_total > 21 {
        return bj_settle(
            &s,
            "win",
            format!("ディーラーが {dealer_total} でバースト。あなたの勝ちです。"),
        );
    }
    if player > dealer_total {
        return bj_settle(
            &s,
            "win",
            format!("{player} 対 {dealer_total}。あなたの勝ちです。"),
        );
    }
    if player < dealer_total {
        return bj_settle(
            &s,
            "lose",
            format!("{player} 対 {dealer_total}。ディーラーの勝ちです。"),
        );
    }
    bj_settle(
        &s,
        "push",
        format!("{player} 対 {dealer_total}。引き分け（プッシュ）で賭け金が戻ります。"),
    )
}

pub fn bj_start_round(state: &Value, bet: i64) -> Value {
    if state.get("phase").and_then(|v| v.as_str()) == Some("player") {
        return state.clone();
    }
    let chips = state.get("chips").and_then(|v| v.as_i64()).unwrap_or(0);
    if bet < BJ_MIN_BET || bet > chips {
        return state.clone();
    }
    let mut deck: Vec<Value> = state
        .get("deck")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    let mut rng = state.get("rng").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    if deck.len() < 15 {
        let (d, r) = bj_shuffle(bj_create_deck(), rng);
        deck = d;
        rng = r;
    }
    if deck.len() < 4 {
        return state.clone();
    }
    let player_hand = vec![deck[0].clone(), deck[2].clone()];
    let dealer_hand = vec![deck[1].clone(), deck[3].clone()];
    let mut s = state.clone();
    s["chips"] = json!(chips - bet);
    s["bet"] = json!(bet);
    s["doubled"] = json!(false);
    s["deck"] = json!(deck[4..].to_vec());
    s["playerHand"] = json!(player_hand);
    s["dealerHand"] = json!(dealer_hand);
    s["phase"] = json!("player");
    s["result"] = Value::Null;
    s["rng"] = json!(rng);
    s["round"] = json!(state.get("round").and_then(|v| v.as_i64()).unwrap_or(0) + 1);
    let player_bj = bj_is_blackjack(s.get("playerHand").unwrap_or(&Value::Null));
    let dealer_bj = bj_is_blackjack(s.get("dealerHand").unwrap_or(&Value::Null));
    if player_bj && dealer_bj {
        return bj_settle(
            &s,
            "push",
            "両方ブラックジャック。引き分けで賭け金が戻ります。".to_string(),
        );
    }
    if player_bj {
        return bj_settle(
            &s,
            "blackjack",
            "ブラックジャック！ 配当 3:2 です。".to_string(),
        );
    }
    if dealer_bj {
        return bj_settle(
            &s,
            "dealer_blackjack",
            "ディーラーのブラックジャック。あなたの負けです。".to_string(),
        );
    }
    s
}

pub fn bj_hit(state: &Value) -> Value {
    if state.get("phase").and_then(|v| v.as_str()) != Some("player") {
        return state.clone();
    }
    let deck: Vec<Value> = state
        .get("deck")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    if deck.is_empty() {
        return state.clone();
    }
    let mut player: Vec<Value> = state
        .get("playerHand")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    player.push(deck[0].clone());
    let mut s = state.clone();
    s["deck"] = json!(deck[1..].to_vec());
    s["playerHand"] = json!(player);
    let total = bj_hand_value(s.get("playerHand").unwrap_or(&Value::Null)).0;
    if total > 21 {
        return bj_settle(
            &s,
            "bust",
            format!("{total} でバースト。あなたの負けです。"),
        );
    }
    if total == 21 {
        return bj_dealer_play_and_settle(&s);
    }
    s
}

pub fn bj_stand(state: &Value) -> Value {
    if state.get("phase").and_then(|v| v.as_str()) != Some("player") {
        return state.clone();
    }
    bj_dealer_play_and_settle(state)
}

pub fn bj_can_double(state: &Value) -> bool {
    let chips = state.get("chips").and_then(|v| v.as_i64()).unwrap_or(0);
    let bet = state.get("bet").and_then(|v| v.as_i64()).unwrap_or(0);
    state.get("phase").and_then(|v| v.as_str()) == Some("player")
        && state.get("doubled").and_then(|v| v.as_bool()) != Some(true)
        && state
            .get("playerHand")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            == Some(2)
        && chips >= bet
}

pub fn bj_double_down(state: &Value) -> Value {
    if !bj_can_double(state) {
        return state.clone();
    }
    let deck: Vec<Value> = state
        .get("deck")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    if deck.is_empty() {
        return state.clone();
    }
    let chips = state.get("chips").and_then(|v| v.as_i64()).unwrap_or(0);
    let bet = state.get("bet").and_then(|v| v.as_i64()).unwrap_or(0);
    let mut player: Vec<Value> = state
        .get("playerHand")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    player.push(deck[0].clone());
    let mut s = state.clone();
    s["chips"] = json!(chips - bet);
    s["bet"] = json!(bet * 2);
    s["doubled"] = json!(true);
    s["deck"] = json!(deck[1..].to_vec());
    s["playerHand"] = json!(player);
    let total = bj_hand_value(s.get("playerHand").unwrap_or(&Value::Null)).0;
    if total > 21 {
        return bj_settle(
            &s,
            "bust",
            format!("ダブルダウンで {total}。バーストして負けです。"),
        );
    }
    bj_dealer_play_and_settle(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq_rng(values: Vec<f64>) -> impl FnMut() -> f64 {
        let mut iter = values.into_iter().cycle();
        move || iter.next().unwrap_or(0.0)
    }

    #[test]
    fn slot_triple_and_pair() {
        assert_eq!(slot_multiplier([0, 0, 0]), 300.0);
        assert_eq!(slot_multiplier([1, 1, 2]), 1.2);
        assert_eq!(slot_multiplier([0, 1, 2]), 0.0);
    }

    #[test]
    fn roulette_colors() {
        assert_eq!(roulette_color(0), "green");
        assert_eq!(roulette_color(1), "red");
        assert_eq!(roulette_color(2), "black");
    }

    #[test]
    fn dice_validation() {
        assert_eq!(validate_dice(4.0, 1.0), Some("invalid_dice_range"));
        assert_eq!(validate_dice(6.0, 7.0), Some("invalid_dice_number"));
        assert_eq!(validate_dice(6.0, 6.0), None);
        assert_eq!(validate_dice(f64::NAN, 1.0), Some("invalid_dice_range"));
    }

    #[test]
    fn user_state_clean() {
        let st = clean_casino_user_state(Some(&json!({
            "kakuhen": 3.9, "sixCounter": -2, "loseStreak": 2, "internalMode": "FEVER"
        })));
        assert_eq!(st.kakuhen, 3);
        assert_eq!(st.six_counter, 0);
        assert_eq!(st.lose_streak, 2);
        assert_eq!(st.internal_mode, "FEVER");
        let st2 = clean_casino_user_state(Some(&json!({ "internalMode": "X" })));
        assert_eq!(st2.internal_mode, "NORMAL");
    }

    #[test]
    fn slot7_pity_after_three_losses() {
        // loseStreak=3 なら抽選結果によらず天井 (bet*50)
        let mut st = CasinoUserState {
            lose_streak: 3,
            ..Default::default()
        };
        let mut rng = seq_rng(vec![0.99]);
        let spin = spin_slot7(&mut st, 100, &mut rng);
        assert_eq!(spin["reward"], json!(5000));
        assert_eq!(spin["events"], json!(["pity"]));
        assert_eq!(st.lose_streak, 0);
    }

    #[test]
    fn double_go_win_and_bust() {
        let mut st = CasinoUserState::default();
        let mut session = DoubleState {
            bet: 100,
            multiplier: 1.0,
            streak: 0,
        };
        let mut rng = seq_rng(vec![0.5]); // 0.5 < 0.6 で勝ち
        let go = double_go(&mut session, &mut st, &mut rng);
        assert_eq!(go["win"], json!(true));
        assert_eq!(session.streak, 1);
        let mut rng2 = seq_rng(vec![0.9]); // 負け
        let go2 = double_go(&mut session, &mut st, &mut rng2);
        assert_eq!(go2["finished"], json!(true));
        assert_eq!(st.lose_streak, 1);
    }

    #[test]
    fn blackjack_deterministic_and_settles() {
        let g1 = bj_create_game(42, 1000);
        let g2 = bj_create_game(42, 1000);
        assert_eq!(g1, g2);
        assert_eq!(g1["deck"].as_array().unwrap().len(), 52);
        let started = bj_start_round(&g1, 100);
        assert_eq!(started["chips"], json!(900));
        assert_eq!(started["bet"], json!(100));
        // スタンドまで進めると必ず settled になる
        let stood = bj_stand(&started);
        if started["phase"] == json!("player") {
            assert_eq!(stood["phase"], json!("settled"));
            let delta = stood["result"]["delta"].as_i64().unwrap();
            assert_eq!(
                stood["chips"].as_i64().unwrap(),
                900 + started["bet"].as_i64().unwrap() + delta
            );
        }
    }

    #[test]
    fn session_roundtrip() {
        let s = CasinoSession::Double {
            bet: 100,
            multiplier: 1.6,
            streak: 2,
            prepay_op_id: "op-1".into(),
            busted: false,
            created_at: 123,
        };
        let v = s.to_value();
        assert_eq!(clean_casino_session(Some(&v)), Some(s));
        assert_eq!(
            clean_casino_session(Some(&json!({ "kind": "double" }))),
            None
        );
        assert_eq!(clean_casino_session(None), None);
    }

    #[test]
    fn machine_near_finds_machines() {
        use crate::weblib::worldbox::g2::lobby::tables::LOBBY_OBJECTS;
        // ロビーのカジノ機器のタイル上では何らかの機器が返る
        let mut found = 0;
        for o in LOBBY_OBJECTS.iter() {
            if sprite_machine(o.sprite).is_some() {
                found += 1;
                assert!(casino_machine_near(LOBBY_OBJECTS, o.x, o.y).is_some());
            }
        }
        assert!(found >= 6);
        assert_eq!(casino_machine_near(LOBBY_OBJECTS, -500, -500), None);
    }
}
