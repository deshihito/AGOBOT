//! 原本 lib/worldbox/economy-bridge.ts の移植（オプの形・検証・解釈）。
//! オプは JSON 値として扱う（保存形式は economy-bridge-online 側）。

use serde_json::{json, Map, Value};

pub const WORLDBOX_ECONOMY_NAMESPACE: &str = "worldbox_economy";
pub const ECONOMY_AMOUNT_MIN: i64 = 1;
pub const ECONOMY_AMOUNT_MAX: i64 = 1_000_000;
pub const ECONOMY_REASON_MAX: usize = 40;
pub const ECONOMY_RECENT_OPS: usize = 20;
pub const GAMBLE_PAYOUT_MAX: i64 = 300_000_000;

pub const EARN_REASONS: [&str; 16] = [
    "harvest",
    "guild_shop_sale",
    "arena_prize",
    "arena_pvp_prize",
    "arena_pvp_fee_refund",
    "arena_tournament_prize",
    "arena_tournament_refund",
    "casino_tournament_prize",
    "casino_tournament_refund",
    "shop_sale",
    "guild_request_reward",
    "guild_request_refund",
    "ruins_complete",
    "dungeon_clear",
    "nation_treasury_withdraw",
    "token_sell",
];

pub const GAMBLE_REASONS: [&str; 7] = [
    "casino_slot",
    "casino_roulette",
    "casino_dice",
    "casino_slot7",
    "casino_blackjack",
    "casino_double",
    "horse_racing",
];

fn op_id_valid(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// 金額: 整数 1..1,000,000 のときだけ通す。
pub fn validate_economy_amount(value: &Value) -> Option<i64> {
    let n = value.as_f64()?;
    if !n.is_finite() || n.fract() != 0.0 {
        return None;
    }
    let n = n as i64;
    if (ECONOMY_AMOUNT_MIN..=ECONOMY_AMOUNT_MAX).contains(&n) {
        Some(n)
    } else {
        None
    }
}

/// 理由: 前後の空白を落として 1..40 文字のときだけ通す。
pub fn validate_economy_reason(value: &Value) -> Option<String> {
    let reason = value.as_str()?.trim();
    let len = reason.encode_utf16().count();
    if len == 0 || len > ECONOMY_REASON_MAX {
        return None;
    }
    Some(reason.to_string())
}

/// Discord ユーザーIDの形（数字 5〜25 桁）。
pub fn validate_discord_id(value: &Value) -> Option<String> {
    let s = value.as_str()?;
    if (5..=25).contains(&s.len()) && s.chars().all(|c| c.is_ascii_digit()) {
        Some(s.to_string())
    } else {
        None
    }
}

pub fn validate_gamble_payout(value: &Value) -> Option<i64> {
    let n = value.as_f64()?;
    if !n.is_finite() || n.fract() != 0.0 {
        return None;
    }
    let n = n as i64;
    if (0..=GAMBLE_PAYOUT_MAX).contains(&n) {
        Some(n)
    } else {
        None
    }
}

pub struct BuildOpInput<'a> {
    pub kind: &'a str,
    pub user_key: &'a str,
    pub discord_id: &'a Value,
    pub amount: &'a Value,
    pub reason: &'a Value,
    pub to_discord_id: Option<&'a Value>,
    pub from_discord_id: Option<&'a Value>,
    pub payout: Option<&'a Value>,
    pub prepaid: Option<&'a Value>,
}

/// オプを組み立てる。検証を通らなければ None。
pub fn build_economy_op(input: &BuildOpInput, id: &str, now: i64) -> Option<Value> {
    if !op_id_valid(id) {
        return None;
    }
    if input.user_key.is_empty() {
        return None;
    }
    let discord_id = validate_discord_id(input.discord_id)?;
    let amount = validate_economy_amount(input.amount)?;
    let reason = validate_economy_reason(input.reason)?;
    if input.kind == "earn" && !EARN_REASONS.contains(&reason.as_str()) {
        return None;
    }
    if input.kind == "gamble" && !GAMBLE_REASONS.contains(&reason.as_str()) {
        return None;
    }
    let mut op = Map::new();
    op.insert("id".into(), json!(id));
    op.insert("kind".into(), json!(input.kind));
    op.insert("userKey".into(), json!(input.user_key));
    op.insert("discordId".into(), json!(discord_id));
    op.insert("amount".into(), json!(amount));
    op.insert("reason".into(), json!(reason));
    op.insert("status".into(), json!("pending"));
    op.insert("createdAt".into(), json!(now));
    if input.kind == "transfer" {
        let to = validate_discord_id(input.to_discord_id?)?;
        if to == discord_id {
            return None;
        }
        op.insert("toDiscordId".into(), json!(to));
    }
    if input.kind == "steal" {
        let from = validate_discord_id(input.from_discord_id?)?;
        if from == discord_id {
            return None;
        }
        op.insert("fromDiscordId".into(), json!(from));
    }
    if input.kind == "gamble" {
        let payout = validate_gamble_payout(input.payout?)?;
        op.insert("payout".into(), json!(payout));
        if input.prepaid.and_then(|v| v.as_bool()) == Some(true) {
            op.insert("prepaid".into(), json!(true));
        }
    }
    Some(Value::Object(op))
}

/// 保存済みの値をオプとして解釈する。形が壊れていれば None。
pub fn parse_economy_op(raw: &Value) -> Option<Value> {
    let value: Value = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let v = value.as_object()?;
    let id = v.get("id").and_then(|x| x.as_str())?;
    if !op_id_valid(id) {
        return None;
    }
    let kind = v.get("kind").and_then(|x| x.as_str())?;
    if !["spend", "earn", "transfer", "steal", "gamble"].contains(&kind) {
        return None;
    }
    let user_key = v.get("userKey").and_then(|x| x.as_str())?;
    if user_key.is_empty() {
        return None;
    }
    let discord_id = validate_discord_id(v.get("discordId")?)?;
    let status = v.get("status").and_then(|x| x.as_str())?;
    if !["pending", "done", "failed"].contains(&status) {
        return None;
    }
    let amount = validate_economy_amount(v.get("amount")?)?;
    let reason = validate_economy_reason(v.get("reason")?)?;
    let created_at = v.get("createdAt").and_then(|x| x.as_f64())?;
    if !created_at.is_finite() {
        return None;
    }
    let mut op = Map::new();
    op.insert("id".into(), json!(id));
    op.insert("kind".into(), json!(kind));
    op.insert("userKey".into(), json!(user_key));
    op.insert("discordId".into(), json!(discord_id));
    op.insert("amount".into(), json!(amount));
    op.insert("reason".into(), json!(reason));
    op.insert("status".into(), json!(status));
    op.insert("createdAt".into(), super::profile::js_num(created_at));
    if kind == "transfer" {
        let to = validate_discord_id(v.get("toDiscordId")?)?;
        op.insert("toDiscordId".into(), json!(to));
    }
    if kind == "steal" {
        let from = validate_discord_id(v.get("fromDiscordId")?)?;
        op.insert("fromDiscordId".into(), json!(from));
    }
    if kind == "gamble" {
        let payout = validate_gamble_payout(v.get("payout")?)?;
        op.insert("payout".into(), json!(payout));
        if v.get("prepaid").and_then(|x| x.as_bool()) == Some(true) {
            op.insert("prepaid".into(), json!(true));
        }
    }
    if let Some(error) = v.get("error").and_then(|x| x.as_str()) {
        if !error.is_empty() {
            op.insert("error".into(), json!(error));
        }
    }
    if let Some(applied) = v.get("appliedAmount").and_then(|x| x.as_f64()) {
        if applied.fract() == 0.0 && applied >= 0.0 {
            op.insert("appliedAmount".into(), json!(applied as i64));
        }
    }
    if let Some(applied_at) = v.get("appliedAt").and_then(|x| x.as_f64()) {
        if applied_at.is_finite() {
            op.insert("appliedAt".into(), super::profile::js_num(applied_at));
        }
    }
    Some(Value::Object(op))
}

/// 自分のオプを新しい順に最大 limit 件。
pub fn recent_economy_ops(ops: &[Value], user_key: &str, limit: usize) -> Vec<Value> {
    let mut mine: Vec<Value> = ops
        .iter()
        .filter(|op| op.get("userKey").and_then(|v| v.as_str()) == Some(user_key))
        .cloned()
        .collect();
    mine.sort_by(|a, b| {
        let ca = a.get("createdAt").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let cb = b.get("createdAt").and_then(|v| v.as_f64()).unwrap_or(0.0);
        cb.partial_cmp(&ca)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                let ia = a.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let ib = b.get("id").and_then(|v| v.as_str()).unwrap_or("");
                ib.cmp(ia)
            })
    });
    mine.truncate(limit);
    mine
}
