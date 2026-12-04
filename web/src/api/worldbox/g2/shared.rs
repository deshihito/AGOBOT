//! G2 ルート共通の api 側ヘルパー。
//! 他グループ担当 lib（presence / save / profile / nations / war / economy /
//! party / ops / metrics / stalls）の保存形式は、原本 *-online.ts の
//! 名前空間・キー・値形式をここで直接読み書きする（weblib へは重複移植
//! しない）。profile / presence / economy の読み書きは g3 の online 実装
//! （原本 profile-online / presence-online / economy-bridge-online の移植）
//! を再利用する。

use std::collections::HashMap;

use serde_json::{json, Map, Value};

use crate::api::worldbox::{
    wb_kv_get_json, wb_kv_get_string, wb_kv_list, wb_kv_set_json, wb_kv_set_string, wb_user_lock,
};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::worldbox::g1::save::{parse_save, serialize_save, WorldBoxState};
use crate::AppState;

pub use crate::weblib::worldbox::g1::presence::presence_id_for;
pub use crate::weblib::worldbox::g3::util::{rand_f64, random_uuid};

// ---------------------------------------------------------------------------
// profile / presence / economy-bridge の online 層。
// g3 の online は非公開モジュールのため、原本 profile-online.ts /
// presence-online.ts / economy-bridge-online.ts の保存形式をここで直接
// 読み書きする（weblib の parse/serialize は g3 の pub モジュールを再利用）。
// submit の直接適用は g2 ルートが発行する spend / earn の範囲を実装し、
// それ以外の種別は原本のキュー経路に倒す。

use crate::api::worldbox::wb_bot_api;
use crate::db::bot_api::BotApiFilter;
use crate::weblib::worldbox::g3::bridge as wb_bridge;
use crate::weblib::worldbox::g3::profile as wb_profile;
use crate::weblib::worldbox::g3::shared as wb_shared;

pub const NS_PROFILES: &str = "worldbox_profiles";
pub const NS_ECONOMY_APPLIED: &str = "worldbox_economy_applied";
pub const NS_ECONOMY_METRICS: &str = "worldbox_metrics_econ";
pub const WORLDBOX_HISTORY_ID: &str = "WORLD_BOX";
pub const NEW_USER_BALANCE: i64 = 10_000;
const SPAWN_PROTECT_MS: i64 = 5 * 60 * 1000;

/// kvGet の生値。失敗・未設定は None。
pub async fn kv_raw(state: &AppState, namespace: &str, key: &str) -> Option<Value> {
    let client = wb_bot_api(state)?;
    client.kv_get(namespace, key).await.ok().flatten()
}

/// kvSet の生値版（オブジェクトのまま保存する）。
pub async fn kv_set_raw(state: &AppState, namespace: &str, key: &str, value: Value) -> bool {
    let Some(client) = wb_bot_api(state) else {
        return false;
    };
    client.kv_set(namespace, key, value).await.is_ok()
}

/// 原本 loadProfile。読み取り失敗時は既定値（保存しない）、
/// レコードが無い場合だけスポーン保護を刻んで保存する。
pub async fn load_profile(state: &AppState, owner_key: &str) -> Value {
    let Some(client) = wb_bot_api(state) else {
        return wb_profile::default_profile();
    };
    match client.kv_get(NS_PROFILES, owner_key).await {
        Ok(Some(raw)) => {
            let text = match raw {
                Value::String(s) => s,
                other => other.to_string(),
            };
            wb_profile::parse_profile(&Value::String(text))
        }
        Ok(None) => {
            let mut fresh = wb_profile::parse_profile(&Value::Null);
            if let Some(obj) = fresh.as_object_mut() {
                obj.insert(
                    "spawnProtectedUntil".to_string(),
                    json!(now_ms() + SPAWN_PROTECT_MS),
                );
            }
            let text = wb_profile::serialize_profile(&fresh);
            let _ = wb_kv_set_string(state, NS_PROFILES, owner_key, &text).await;
            fresh
        }
        Err(_) => wb_profile::default_profile(),
    }
}

/// 原本 storeProfile。
pub async fn store_profile(state: &AppState, owner_key: &str, profile: &Value) -> bool {
    if !enabled(state) {
        return false;
    }
    let text = wb_profile::serialize_profile(profile);
    wb_kv_set_string(state, NS_PROFILES, owner_key, &text).await
}

/// 原本 loadMyPresence（鮮度切れは None）。
pub async fn load_my_presence(state: &AppState, owner_key: &str) -> Option<Value> {
    if !enabled(state) {
        return None;
    }
    let raw = kv_raw(state, NS_PRESENCE, owner_key).await?;
    let entry = wb_shared::parse_presence_entry(&wb_shared::presence_id_for(owner_key), &raw)?;
    if !wb_shared::is_fresh_presence(&entry, now_ms()) {
        return None;
    }
    Some(entry)
}

/// 原本 listPresence（鮮度フィルタなし）。
pub async fn list_presence(state: &AppState) -> Vec<Value> {
    if !enabled(state) {
        return Vec::new();
    }
    let rows = wb_kv_list(state, NS_PRESENCE).await;
    let mut entries = Vec::new();
    for (key, raw) in &rows {
        if let Some(entry) = wb_shared::parse_presence_entry(&wb_shared::presence_id_for(key), raw)
        {
            entries.push(entry);
        }
    }
    entries
}

// ---------------------------------------------------------------- economy

fn balance_of_row(row: &Value) -> Option<i64> {
    match row.get("balance") {
        None | Some(Value::Null) => Some(0),
        Some(Value::Number(n)) => {
            let f = n.as_f64()?;
            if f.is_finite() {
                Some(f.trunc() as i64)
            } else {
                None
            }
        }
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                Some(0)
            } else {
                t.parse::<f64>().ok().map(|f| f.trunc() as i64)
            }
        }
        Some(Value::Bool(b)) => Some(if *b { 1 } else { 0 }),
        _ => None,
    }
}

/// 原本 readUserBalance（users テーブルへの select のみ）。
pub async fn read_user_balance(state: &AppState, discord_id: &str) -> Option<i64> {
    let client = wb_bot_api(state)?;
    let rows = client
        .table_select(
            "users",
            "balance",
            vec![BotApiFilter::eq("user_id", json!(discord_id))],
            1,
        )
        .await
        .ok()?;
    if rows.is_empty() {
        return Some(0);
    }
    balance_of_row(&rows[0])
}

/// 原本 loadAllEconomyOps。
pub async fn load_all_economy_ops(state: &AppState) -> Vec<Value> {
    if !enabled(state) {
        return Vec::new();
    }
    let rows = wb_kv_list(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE).await;
    rows.iter()
        .filter_map(|(_, raw)| wb_bridge::parse_economy_op(raw))
        .collect()
}

/// 原本 loadMyEconomyOps。
pub async fn load_my_economy_ops(state: &AppState, user_key: &str) -> Vec<Value> {
    let all = load_all_economy_ops(state).await;
    wb_bridge::recent_economy_ops(&all, user_key, wb_bridge::ECONOMY_RECENT_OPS)
}

/// 原本 findEconomyOp。
pub async fn find_economy_op(state: &AppState, user_key: &str, op_id: &str) -> Option<Value> {
    if !enabled(state) {
        return None;
    }
    let raw = kv_raw(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE, op_id).await?;
    let op = wb_bridge::parse_economy_op(&raw)?;
    if op.get("userKey").and_then(|v| v.as_str()) == Some(user_key) {
        Some(op)
    } else {
        None
    }
}

/// 原本 waitForOpDone（既定 3000ms / 200ms）。
pub async fn wait_for_op_done(
    state: &AppState,
    user_key: &str,
    op_id: &str,
    timeout_ms: Option<i64>,
) -> Option<Value> {
    let timeout = timeout_ms.unwrap_or(3_000).max(0);
    let deadline = now_ms() + timeout;
    loop {
        let op = find_economy_op(state, user_key, op_id).await;
        match &op {
            None => return None,
            Some(op) => {
                if op.get("status").and_then(|v| v.as_str()) != Some("pending") {
                    return Some(op.clone());
                }
            }
        }
        let remaining = deadline - now_ms();
        if remaining <= 0 {
            return op;
        }
        tokio::time::sleep(std::time::Duration::from_millis(
            (200i64).min(remaining) as u64
        ))
        .await;
    }
}

async fn queue_economy_op(state: &AppState, op: &Value) -> bool {
    if !enabled(state) {
        return false;
    }
    let id = op.get("id").and_then(|v| v.as_str()).unwrap_or("");
    kv_set_raw(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE, id, op.clone()).await
}

// ---- 適用台帳
fn parse_applied_ledger(raw: &Value) -> Option<Value> {
    let value: Value = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let record = value.as_object()?;
    let status = record.get("status").and_then(|v| v.as_str())?;
    if !["applying", "applied", "failed"].contains(&status) {
        return None;
    }
    let mut entry = Map::new();
    entry.insert("status".into(), json!(status));
    entry.insert(
        "at".into(),
        json!(record
            .get("at")
            .and_then(|v| v.as_f64())
            .filter(|n| n.is_finite())
            .unwrap_or(0.0) as i64),
    );
    if let Some(applied) = record.get("appliedAmount").and_then(|v| v.as_f64()) {
        if applied.fract() == 0.0 && applied >= 0.0 {
            entry.insert("appliedAmount".into(), json!(applied as i64));
        }
    }
    if let Some(b) = record.get("metricRecorded").and_then(|v| v.as_bool()) {
        entry.insert("metricRecorded".into(), json!(b));
    }
    if let Some(e) = record.get("error").and_then(|v| v.as_str()) {
        if !e.is_empty() {
            entry.insert("error".into(), json!(e));
        }
    }
    Some(Value::Object(entry))
}

async fn load_applied_ledger(state: &AppState, op_id: &str) -> Option<Value> {
    let raw = kv_raw(state, NS_ECONOMY_APPLIED, op_id).await?;
    parse_applied_ledger(&raw)
}

async fn save_applied_ledger(state: &AppState, op_id: &str, entry: Value) -> bool {
    kv_set_raw(state, NS_ECONOMY_APPLIED, op_id, entry).await
}

/// オプ記録を終端状態で書き直す（claim は落とす）。
async fn write_op_terminal(
    state: &AppState,
    op: &Value,
    status: &str,
    applied_amount: Option<i64>,
    error: Option<&str>,
) -> Value {
    let mut record = op.clone();
    if let Some(obj) = record.as_object_mut() {
        obj.insert("status".to_string(), json!(status));
        obj.insert("appliedAt".to_string(), json!(now_ms()));
        if let Some(amount) = applied_amount {
            obj.insert("appliedAmount".to_string(), json!(amount));
        }
        if let Some(error) = error {
            obj.insert("error".to_string(), json!(error));
        }
        obj.remove("claim");
    }
    let id = op.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let _ = kv_set_raw(
        state,
        wb_bridge::WORLDBOX_ECONOMY_NAMESPACE,
        id,
        record.clone(),
    )
    .await;
    record
}

// ---- 残高 CAS
#[allow(dead_code)]
enum ChangeBalance {
    Ok(i64),
    Definite(&'static str),
    Ambiguous,
}

/// 原本 changeBalanceDirect。
async fn change_balance_direct(
    state: &AppState,
    discord_id: &str,
    delta: i64,
    require_funds: bool,
    create_with: Option<i64>,
) -> ChangeBalance {
    let Some(client) = wb_bot_api(state) else {
        return ChangeBalance::Ambiguous;
    };
    for _attempt in 0..5 {
        let rows = match client
            .table_select(
                "users",
                "balance",
                vec![BotApiFilter::eq("user_id", json!(discord_id))],
                1,
            )
            .await
        {
            Ok(rows) => rows,
            Err(_) => return ChangeBalance::Ambiguous,
        };
        if rows.is_empty() {
            if require_funds {
                return ChangeBalance::Definite("insufficient_funds");
            }
            let Some(create) = create_with else {
                return ChangeBalance::Definite("balance_update_failed");
            };
            let new_balance = create + delta;
            match client
                .table_insert(
                    "users",
                    json!({ "user_id": discord_id, "balance": new_balance, "debt": 0 }),
                )
                .await
            {
                Ok(()) => return ChangeBalance::Ok(new_balance),
                Err(_) => continue,
            }
        }
        let old_balance = match balance_of_row(&rows[0]) {
            Some(b) => b,
            None => return ChangeBalance::Definite("balance_update_failed"),
        };
        let new_balance = old_balance + delta;
        if require_funds && new_balance < 0 {
            return ChangeBalance::Definite("insufficient_funds");
        }
        match client
            .table_update(
                "users",
                json!({ "balance": new_balance }),
                vec![
                    BotApiFilter::eq("user_id", json!(discord_id)),
                    BotApiFilter::eq("balance", json!(old_balance)),
                ],
            )
            .await
        {
            Ok(updated) => {
                if !updated.is_empty() {
                    return ChangeBalance::Ok(new_balance);
                }
            }
            Err(_) => {
                if read_user_balance(state, discord_id).await == Some(new_balance) {
                    return ChangeBalance::Ok(new_balance);
                }
                return ChangeBalance::Ambiguous;
            }
        }
    }
    ChangeBalance::Definite("balance_update_failed")
}

/// 取引履歴の記録（ベストエフォート）。
async fn record_history_direct(
    state: &AppState,
    sender_id: &str,
    receiver_id: &str,
    amount: i64,
    reason: &str,
) {
    if let Some(client) = wb_bot_api(state) {
        let _ = client
            .table_insert(
                "transaction_history",
                json!({
                    "sender_id": sender_id, "receiver_id": receiver_id,
                    "amount": amount, "reason": reason,
                }),
            )
            .await;
    }
}

// ---- 原資（economy_pool）
use std::sync::{Mutex as StdMutex, OnceLock};

static POOL_PROBE: OnceLock<StdMutex<Option<(i64, bool)>>> = OnceLock::new();

async fn is_pool_db_available(state: &AppState) -> bool {
    {
        let cache = POOL_PROBE.get_or_init(|| StdMutex::new(None));
        if let Some((at, available)) = *cache.lock().unwrap() {
            if now_ms() - at < 60_000 {
                return available;
            }
        }
    }
    let available = match wb_bot_api(state) {
        Some(client) => client
            .table_select(
                "economy_pool_state",
                "pool",
                vec![BotApiFilter::eq("id", json!(1))],
                1,
            )
            .await
            .is_ok(),
        None => false,
    };
    let cache = POOL_PROBE.get_or_init(|| StdMutex::new(None));
    *cache.lock().unwrap() = Some((now_ms(), available));
    available
}

async fn read_bankroll_direct(state: &AppState) -> Option<i64> {
    let client = wb_bot_api(state)?;
    let rows = client
        .table_select(
            "economy_pool_state",
            "pool,treasury",
            vec![BotApiFilter::eq("id", json!(1))],
            1,
        )
        .await
        .ok()?;
    if rows.is_empty() {
        return Some(0);
    }
    let pool = rows[0].get("pool").and_then(|v| v.as_f64())?;
    let treasury = rows[0].get("treasury").and_then(|v| v.as_f64())?;
    if !pool.is_finite() || !treasury.is_finite() {
        return None;
    }
    Some(pool.trunc() as i64 + treasury.trunc() as i64)
}

struct PayHouseBreakdown {
    paid: i64,
    pool: i64,
    treasury: i64,
}

fn to_breakdown(raw: &Value) -> Option<PayHouseBreakdown> {
    let row = match raw {
        Value::Array(arr) => arr.first()?,
        other => other,
    };
    let record = row.as_object()?;
    let paid = record.get("paid").and_then(|v| v.as_f64())?;
    let pool = record.get("pool_part").and_then(|v| v.as_f64())?;
    let treasury = record.get("treasury_part").and_then(|v| v.as_f64())?;
    if !paid.is_finite() || !pool.is_finite() || !treasury.is_finite() {
        return None;
    }
    Some(PayHouseBreakdown {
        paid: paid.trunc() as i64,
        pool: pool.trunc() as i64,
        treasury: treasury.trunc() as i64,
    })
}

async fn pay_house_direct(state: &AppState, amount: i64) -> Result<PayHouseBreakdown, ()> {
    let client = wb_bot_api(state).ok_or(())?;
    let raw = client
        .rpc("economy_pool_pay_house", json!({ "p_amount": amount }))
        .await
        .map_err(|_| ())?;
    to_breakdown(&raw).ok_or(())
}

async fn refund_house_direct(state: &AppState, breakdown: &PayHouseBreakdown) {
    if let Some(client) = wb_bot_api(state) {
        let _ = client
            .rpc(
                "economy_pool_refund_house",
                json!({ "p_pool_part": breakdown.pool, "p_treasury_part": breakdown.treasury }),
            )
            .await;
    }
}

// ---- 計測
fn apply_metric_record(record: &Value, op: &Value, applied: i64, bankroll: Option<i64>) -> Value {
    let mut earn: Map<String, Value> = Map::new();
    let mut spend: Map<String, Value> = Map::new();
    let mut out_bankroll: Option<i64> = None;
    if let Some(source) = record.as_object() {
        if let Some(b) = source.get("bankroll").and_then(|v| v.as_f64()) {
            if b.is_finite() {
                out_bankroll = Some(b.trunc() as i64);
            }
        }
        for (key, target) in [("earn", &mut earn), ("spend", &mut spend)] {
            if let Some(part) = source.get(key).and_then(|v| v.as_object()) {
                for (name, value) in part {
                    if let Some(n) = value.as_f64().filter(|n| n.is_finite()) {
                        target.insert(name.clone(), json!(n.trunc() as i64));
                    }
                }
            }
        }
    }
    let kind = op.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    let reason = op.get("reason").and_then(|v| v.as_str()).unwrap_or("");
    let bump = |map: &mut Map<String, Value>, key: &str, by: i64| {
        let cur = map.get(key).and_then(|v| v.as_i64()).unwrap_or(0);
        map.insert(key.to_string(), json!(cur + by));
    };
    match kind {
        "earn" => bump(&mut earn, reason, applied),
        "spend" => bump(&mut spend, reason, applied),
        "gamble" => {
            let amount = op.get("amount").and_then(|v| v.as_i64()).unwrap_or(0);
            bump(&mut spend, "casino_bet", amount);
            bump(&mut earn, "casino_payout", applied);
        }
        _ => {}
    }
    if let Some(b) = bankroll {
        out_bankroll = Some(b);
    }
    json!({
        "earn": earn, "spend": spend,
        "bankroll": out_bankroll.map(Value::from).unwrap_or(Value::Null),
    })
}

async fn record_metric_direct(state: &AppState, op: &Value, applied: i64) -> bool {
    let date = crate::db::bot_api::iso_from_unix_ms(now_ms())[..10].to_string();
    let current = kv_raw(state, NS_ECONOMY_METRICS, &date)
        .await
        .unwrap_or(Value::Null);
    let bankroll = read_bankroll_direct(state).await;
    let next = apply_metric_record(&current, op, applied, bankroll);
    kv_set_raw(state, NS_ECONOMY_METRICS, &date, next).await
}

// ---- 直接適用
enum DirectError {
    Failure(&'static str),
    Ambiguous,
}

fn op_str<'a>(op: &'a Value, key: &str) -> &'a str {
    op.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

fn op_i64(op: &Value, key: &str) -> i64 {
    op.get(key).and_then(|v| v.as_i64()).unwrap_or(0)
}

async fn apply_spend_direct(state: &AppState, op: &Value) -> Result<i64, DirectError> {
    match change_balance_direct(
        state,
        op_str(op, "discordId"),
        -op_i64(op, "amount"),
        true,
        None,
    )
    .await
    {
        ChangeBalance::Ok(_) => {
            record_history_direct(
                state,
                op_str(op, "discordId"),
                WORLDBOX_HISTORY_ID,
                op_i64(op, "amount"),
                op_str(op, "reason"),
            )
            .await;
            Ok(op_i64(op, "amount"))
        }
        ChangeBalance::Definite(code) => Err(DirectError::Failure(code)),
        ChangeBalance::Ambiguous => Err(DirectError::Ambiguous),
    }
}

async fn apply_earn_direct(state: &AppState, op: &Value) -> Result<i64, DirectError> {
    let breakdown = pay_house_direct(state, op_i64(op, "amount"))
        .await
        .map_err(|_| DirectError::Ambiguous)?;
    let paid = breakdown.paid;
    if paid <= 0 {
        return Ok(0);
    }
    match change_balance_direct(
        state,
        op_str(op, "discordId"),
        paid,
        false,
        Some(NEW_USER_BALANCE),
    )
    .await
    {
        ChangeBalance::Ok(_) => {
            record_history_direct(
                state,
                WORLDBOX_HISTORY_ID,
                op_str(op, "discordId"),
                paid,
                op_str(op, "reason"),
            )
            .await;
            Ok(paid)
        }
        ChangeBalance::Definite(_) => {
            refund_house_direct(state, &breakdown).await;
            Err(DirectError::Failure("credit_failed"))
        }
        ChangeBalance::Ambiguous => {
            refund_house_direct(state, &breakdown).await;
            Err(DirectError::Ambiguous)
        }
    }
}

/// g2 ロートが発行する種別だけを直接適用対象にする（spend は常時、
/// earn は原資 DB があるとき）。transfer / steal / gamble は g3 側の
/// submit が担当する前提で、ここでは原本のキュー経路に倒す。
async fn is_direct_kind(state: &AppState, op: &Value) -> bool {
    match op_str(op, "kind") {
        "spend" => true,
        "earn" => is_pool_db_available(state).await,
        _ => false,
    }
}

async fn apply_direct_by_kind(state: &AppState, op: &Value) -> Result<i64, DirectError> {
    match op_str(op, "kind") {
        "spend" => apply_spend_direct(state, op).await,
        "earn" => apply_earn_direct(state, op).await,
        _ => Err(DirectError::Failure("invalid_op")),
    }
}

/// submitEconomyOp の結果。
#[allow(dead_code)]
pub enum SubmitResult {
    Done(Value),
    Failed(Value),
    Pending(Value),
    Unavailable,
}

/// 原本 submitEconomyOp（直接適用が正、キューはフォールバック）。
pub async fn submit_economy_op(state: &AppState, op: &Value) -> SubmitResult {
    if !enabled(state) {
        return SubmitResult::Unavailable;
    }
    let op_id = op_str(op, "id").to_string();
    let existing_raw = kv_raw(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE, &op_id).await;
    if let Some(raw) = &existing_raw {
        if let Some(existing) = wb_bridge::parse_economy_op(raw) {
            return match existing.get("status").and_then(|v| v.as_str()) {
                Some("done") => SubmitResult::Done(existing),
                Some("failed") => SubmitResult::Failed(existing),
                _ => SubmitResult::Pending(existing),
            };
        }
    }
    let ledger = load_applied_ledger(state, &op_id).await;
    if let Some(ledger) = &ledger {
        match ledger.get("status").and_then(|v| v.as_str()) {
            Some("applied") => {
                let applied = ledger
                    .get("appliedAmount")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let record = write_op_terminal(state, op, "done", Some(applied), None).await;
                return SubmitResult::Done(record);
            }
            Some("failed") => {
                let error = ledger
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("apply_failed");
                let record = write_op_terminal(state, op, "failed", None, Some(error)).await;
                return SubmitResult::Failed(record);
            }
            Some("applying") => {
                if queue_economy_op(state, op).await {
                    return SubmitResult::Pending(op.clone());
                }
                return SubmitResult::Unavailable;
            }
            _ => {}
        }
    }
    if !is_direct_kind(state, op).await {
        if queue_economy_op(state, op).await {
            return SubmitResult::Pending(op.clone());
        }
        return SubmitResult::Unavailable;
    }
    let token = random_uuid();
    let mut claimed = op.clone();
    if let Some(obj) = claimed.as_object_mut() {
        obj.insert(
            "claim".to_string(),
            json!({ "token": token, "at": now_ms() }),
        );
    }
    let claim_ok = kv_set_raw(
        state,
        wb_bridge::WORLDBOX_ECONOMY_NAMESPACE,
        &op_id,
        claimed,
    )
    .await;
    if claim_ok {
        let current = kv_raw(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE, &op_id).await;
        let current_token = current
            .as_ref()
            .and_then(|c| c.get("claim"))
            .and_then(|c| c.get("token"))
            .and_then(|t| t.as_str())
            .map(str::to_string);
        if current_token.as_deref() != Some(token.as_str()) {
            if let Some(current_op) = current.as_ref().and_then(wb_bridge::parse_economy_op) {
                return SubmitResult::Pending(current_op);
            }
            return SubmitResult::Unavailable;
        }
    } else {
        if queue_economy_op(state, op).await {
            return SubmitResult::Pending(op.clone());
        }
        return SubmitResult::Unavailable;
    }
    if !save_applied_ledger(
        state,
        &op_id,
        json!({ "status": "applying", "at": now_ms() }),
    )
    .await
    {
        if queue_economy_op(state, op).await {
            return SubmitResult::Pending(op.clone());
        }
        return SubmitResult::Unavailable;
    }
    match apply_direct_by_kind(state, op).await {
        Ok(applied) => {
            let metric_recorded = record_metric_direct(state, op, applied).await;
            let _ = save_applied_ledger(
                state,
                &op_id,
                json!({
                    "status": "applied", "appliedAmount": applied,
                    "metricRecorded": metric_recorded, "at": now_ms(),
                }),
            )
            .await;
            let record = write_op_terminal(state, op, "done", Some(applied), None).await;
            SubmitResult::Done(record)
        }
        Err(DirectError::Failure(code)) => {
            let _ = save_applied_ledger(
                state,
                &op_id,
                json!({ "status": "failed", "error": code, "at": now_ms() }),
            )
            .await;
            let record = write_op_terminal(state, op, "failed", None, Some(code)).await;
            SubmitResult::Failed(record)
        }
        Err(DirectError::Ambiguous) => {
            let record = write_op_terminal(state, op, "failed", None, Some("apply_failed")).await;
            SubmitResult::Failed(record)
        }
    }
}

/// 原本 enqueueEconomyOp。
pub async fn enqueue_economy_op(state: &AppState, op: &Value) -> bool {
    !matches!(
        submit_economy_op(state, op).await,
        SubmitResult::Unavailable
    )
}

/// 原本 enqueueEconomyOpOnce（冪等登録）。
pub async fn enqueue_economy_op_once(state: &AppState, op: &Value) -> bool {
    enqueue_economy_op(state, op).await
}

pub const NS_TILES: &str = "worldbox_tiles";
pub const NS_OBJECTS: &str = "worldbox_objects";
pub const NS_CONTAINERS: &str = "worldbox_containers";
pub const NS_MACHINES: &str = "worldbox_machines";
pub const NS_GROUND_ITEMS: &str = "worldbox_ground_items";
pub const NS_INSTANCES: &str = "worldbox_instances";
pub const NS_SAVE: &str = "worldbox_save";
pub const NS_PRESENCE: &str = "worldbox_presence";
pub const NS_NATIONS: &str = "worldbox_nations";
pub const NS_WARS: &str = "worldbox_wars";
pub const NS_WARP: &str = "worldbox_warp";
pub const NS_STALLS: &str = "worldbox_stalls";
pub const NS_PARTY: &str = "worldbox_party";
pub const NS_OPS: &str = "worldbox_ops";
pub const NS_JOURNAL: &str = "worldbox_tile_journal";
pub const NS_METRICS: &str = "worldbox_metrics";
pub const NS_METRICS_USERS: &str = "worldbox_metrics_users";
pub const NS_REST: &str = "worldbox_rest";

pub fn now_ms() -> i64 {
    unix_ms_now()
}

/// 原本 isBotApiConfigured()。
pub fn enabled(state: &AppState) -> bool {
    state.bot_api.is_some()
}

// ---------------------------------------------------------------- save

/// 原本 loadWorldBoxSave（生文字列）。
pub async fn load_save_raw(state: &AppState, owner_key: &str) -> Option<String> {
    wb_kv_get_string(state, NS_SAVE, owner_key).await
}

/// 原本 parseSave(loadWorldBoxSave(...))。
pub async fn load_save(state: &AppState, owner_key: &str) -> Option<WorldBoxState> {
    let raw = load_save_raw(state, owner_key).await;
    parse_save(raw.as_deref())
}

/// 原本 storeWorldBoxSave。
pub async fn store_save(
    state: &AppState,
    owner_key: &str,
    save: &WorldBoxState,
    tp_at: Option<i64>,
) -> bool {
    let text = serialize_save(save, tp_at);
    wb_kv_set_string(state, NS_SAVE, owner_key, &text).await
}

// ---------------------------------------------------------------- presence

/// 原本 putPresence（ハートビート + ts + 任意 tpTs）。
#[allow(clippy::too_many_arguments)]
pub async fn put_presence(
    state: &AppState,
    owner_key: &str,
    name: &str,
    x: f64,
    y: f64,
    space: &str,
    ts: i64,
    tp_ts: Option<i64>,
) -> bool {
    let mut m = Map::new();
    m.insert("name".into(), json!(name));
    m.insert("x".into(), json!(x));
    m.insert("y".into(), json!(y));
    m.insert("vx".into(), json!(0));
    m.insert("vy".into(), json!(0));
    m.insert("face".into(), json!(1));
    m.insert("space".into(), json!(space));
    m.insert("ts".into(), json!(ts));
    if let Some(tp) = tp_ts.filter(|t| *t > 0) {
        m.insert("tpTs".into(), json!(tp));
    }
    wb_kv_set_string(state, NS_PRESENCE, owner_key, &Value::Object(m).to_string()).await
}

/// プレゼンスエントリ（listPresence の1件）から数値を取る。
pub fn entry_f64(entry: &Value, key: &str) -> Option<f64> {
    entry.get(key).and_then(|v| v.as_f64())
}

/// 本人の位置（プレゼンス → セーブ、空間一致のみ）。原本各ルートの
/// actorPos / actorWorldPosition / actorPosition と同型。
pub async fn actor_pos_in_space(
    state: &AppState,
    owner_key: &str,
    space: &str,
) -> Option<(f64, f64)> {
    let self_id = presence_id_for(owner_key);
    let entries = list_presence(state).await;
    let now = now_ms();
    for e in &entries {
        if e.get("id").and_then(|v| v.as_str()) == Some(self_id.as_str())
            && e.get("space").and_then(|v| v.as_str()) == Some(space)
        {
            let ts = entry_f64(e, "ts").unwrap_or(f64::MIN);
            if now as f64 - ts <= 15_000.0 {
                return Some((entry_f64(e, "x")?, entry_f64(e, "y")?));
            }
        }
    }
    let saved = load_save(state, owner_key).await?;
    if saved.space == space {
        return Some((saved.x, saved.y));
    }
    None
}

/// 原本 ground-items-online の loadMyPosition（空間つき）。
pub async fn load_my_position(state: &AppState, owner_key: &str) -> Option<(String, i64, i64)> {
    if let Some(p) = load_my_presence(state, owner_key).await {
        let space = p.get("space")?.as_str()?.to_string();
        let tx = entry_f64(&p, "x")?.floor() as i64;
        let ty = entry_f64(&p, "y")?.floor() as i64;
        return Some((space, tx, ty));
    }
    let saved = load_save(state, owner_key).await?;
    Some((
        saved.space.clone(),
        saved.x.floor() as i64,
        saved.y.floor() as i64,
    ))
}

// ---------------------------------------------------------------- nations

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Nation {
    pub guild_id: String,
    pub name: String,
    pub capital: (i64, i64),
}

#[derive(Debug, Clone, Default)]
pub struct NationsState {
    pub nations: HashMap<String, Nation>,
    /// ownerKey → nationId
    pub members: HashMap<String, String>,
}

const NATION_PALETTE: [&str; 10] = [
    "#e5484d", "#f76b15", "#ffb224", "#46a758", "#12a594", "#0091ff", "#6e56cf", "#d6409f",
    "#8d6e63", "#697177",
];

fn parse_nation(raw: &Value) -> Option<Nation> {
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
    let king = v.get("kingKey")?.as_str()?;
    if king.is_empty() {
        return None;
    }
    let cap = v.get("capital")?.as_object()?;
    let cx = cap.get("x")?.as_f64()?;
    let cy = cap.get("y")?.as_f64()?;
    if !cx.is_finite() || !cy.is_finite() {
        return None;
    }
    let (cx, cy) = (cx.floor() as i64, cy.floor() as i64);
    if cx.abs() > 1_000_000 || cy.abs() > 1_000_000 {
        return None;
    }
    v.get("createdAt")?.as_f64().filter(|n| n.is_finite())?;
    Some(Nation {
        guild_id: guild_id.to_string(),
        name: name.to_string(),
        capital: (cx, cy),
    })
}

/// 原本 loadNationsState + parseNationsState。
pub async fn load_nations_state(state: &AppState) -> NationsState {
    let mut out = NationsState::default();
    if !enabled(state) {
        return out;
    }
    let raw_nations = wb_kv_get_json(state, NS_NATIONS, "nations").await;
    let raw_members = wb_kv_get_json(state, NS_NATIONS, "members").await;
    let Some(wrapped) = raw_nations.as_ref().and_then(|v| v.as_object()) else {
        return out;
    };
    if wrapped.get("v").and_then(|v| v.as_f64()) != Some(2.0) {
        return out;
    }
    if let Some(nations_raw) = wrapped.get("nations").and_then(|n| n.as_object()) {
        for raw in nations_raw.values() {
            if let Some(n) = parse_nation(raw) {
                out.nations.insert(n.guild_id.clone(), n);
            }
        }
    }
    if let Some(members_raw) = raw_members.as_ref().and_then(|m| m.as_object()) {
        for (owner_key, raw) in members_raw {
            let Some(m) = raw.as_object() else { continue };
            let Some(nation_id) = m.get("nationId").and_then(|n| n.as_str()) else {
                continue;
            };
            if !out.nations.contains_key(nation_id) {
                continue;
            }
            match m.get("role").and_then(|r| r.as_str()) {
                Some("king" | "minister" | "citizen") => {
                    out.members.insert(owner_key.clone(), nation_id.to_string());
                }
                _ => continue,
            }
        }
    }
    out
}

/// 原本 nationIdForPresenceId。
pub fn nation_id_for_presence_id(state: &NationsState, presence_id: &str) -> Option<String> {
    for (member_key, nation_id) in &state.members {
        if presence_id_for(member_key) == presence_id {
            return Some(nation_id.clone());
        }
    }
    None
}

// ---------------------------------------------------------------- war

#[derive(Debug, Clone)]
pub struct WarEntry {
    pub attacker_id: String,
    pub defender_id: String,
    pub status: String,
    pub ends_at: i64,
}

fn parse_war(raw: &Value) -> Option<WarEntry> {
    let v = raw.as_object()?;
    let id = v.get("id")?.as_str()?;
    if id.is_empty() {
        return None;
    }
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let attacker = v.get("attackerId")?.as_str()?;
    let defender = v.get("defenderId")?.as_str()?;
    if !digits(attacker) || !digits(defender) {
        return None;
    }
    v.get("attackerName")?.as_str()?;
    v.get("defenderName")?.as_str()?;
    let declared = v.get("declaredAt")?.as_f64()?;
    let ends = v.get("endsAt")?.as_f64()?;
    if !declared.is_finite() || !ends.is_finite() {
        return None;
    }
    let mark_hp = v.get("markHp")?.as_f64()?;
    let mark_max = v.get("markMax")?.as_f64()?;
    if !mark_hp.is_finite() || !mark_max.is_finite() || mark_max <= 0.0 {
        return None;
    }
    let status = v.get("status")?.as_str()?;
    if status != "active" && status != "closed" {
        return None;
    }
    match v.get("outcome") {
        Some(Value::Null) | Some(Value::String(_)) => {}
        _ => return None,
    }
    if let Some(o) = v.get("outcome") {
        if let Some(s) = o.as_str() {
            if s != "attacker_win" && s != "expired" {
                return None;
            }
        }
    }
    match v.get("endedAt") {
        Some(Value::Null) => {}
        Some(n) if n.as_f64().is_some() => {}
        _ => return None,
    }
    Some(WarEntry {
        attacker_id: attacker.to_string(),
        defender_id: defender.to_string(),
        status: status.to_string(),
        ends_at: ends as i64,
    })
}

/// 原本 loadWarState + parseWarState（tiles の略奪判定に要る範囲）。
pub async fn load_war_state(state: &AppState) -> Vec<WarEntry> {
    if !enabled(state) {
        return Vec::new();
    }
    let Some(raw) = wb_kv_get_json(state, NS_WARS, "state").await else {
        return Vec::new();
    };
    let Some(wrapped) = raw.as_object() else {
        return Vec::new();
    };
    if wrapped.get("v").and_then(|v| v.as_f64()) != Some(1.0) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(wars) = wrapped.get("wars").and_then(|w| w.as_object()) {
        for raw_war in wars.values() {
            if let Some(w) = parse_war(raw_war) {
                out.push(w);
            }
        }
    }
    out
}

/// 原本 canBreakOthersBlock（WAR_TERRITORY_RADIUS = 12）。
pub fn can_break_others_block(
    wars: &[WarEntry],
    attacker_nation_id: &str,
    defender_nation_id: &str,
    x: i64,
    y: i64,
    defender_capital: (i64, i64),
    now: i64,
) -> bool {
    if attacker_nation_id == defender_nation_id {
        return false;
    }
    let war = wars.iter().find(|w| {
        w.status == "active"
            && w.attacker_id == attacker_nation_id
            && w.defender_id == defender_nation_id
    });
    let Some(war) = war else { return false };
    if !(war.status == "active" && now <= war.ends_at) {
        return false;
    }
    (x - defender_capital.0)
        .abs()
        .max((y - defender_capital.1).abs())
        <= 12
}

// ---------------------------------------------------------------- ops / metrics

/// 原本 loadFrozen。
pub async fn load_frozen(state: &AppState) -> bool {
    if !enabled(state) {
        return false;
    }
    let raw = wb_kv_get_json(state, NS_OPS, "state").await;
    raw.as_ref()
        .and_then(|v| v.get("frozen"))
        .and_then(|f| f.as_bool())
        == Some(true)
}

/// 原本 dayKeyOf（UTC 日付）。
pub fn day_key_of(now: i64) -> String {
    let days = now.div_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn parse_journal(raw: Option<&Value>) -> Vec<Value> {
    let data: Value = match raw {
        Some(Value::String(s)) => match serde_json::from_str(s) {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        },
        Some(other) => other.clone(),
        None => return Vec::new(),
    };
    let Some(arr) = data.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in arr {
        let Some(o) = e.as_object() else { continue };
        if o.get("key").and_then(|k| k.as_str()).is_none()
            || o.get("actor").and_then(|a| a.as_str()).is_none()
        {
            continue;
        }
        let Some(at) = o
            .get("at")
            .and_then(|a| a.as_f64())
            .filter(|n| n.is_finite())
        else {
            continue;
        };
        let mut entry = Map::new();
        entry.insert("key".into(), o.get("key").cloned().unwrap_or(Value::Null));
        entry.insert("prev".into(), o.get("prev").cloned().unwrap_or(Value::Null));
        entry.insert("next".into(), o.get("next").cloned().unwrap_or(Value::Null));
        entry.insert(
            "actor".into(),
            o.get("actor").cloned().unwrap_or(Value::Null),
        );
        entry.insert("at".into(), json!(at.floor() as i64));
        out.push(Value::Object(entry));
    }
    let skip = out.len().saturating_sub(500);
    out.split_off(skip)
}

/// 原本 appendTileJournal（ベストエフォート）。
pub async fn append_tile_journal(
    state: &AppState,
    key: &str,
    prev: Option<Value>,
    next: Option<Value>,
    actor: &str,
    at: i64,
) {
    if !enabled(state) {
        return;
    }
    let date = day_key_of(at);
    let _guard = wb_user_lock("ops:journal").await;
    let current = parse_journal(wb_kv_get_json(state, NS_JOURNAL, &date).await.as_ref());
    let mut entries = current;
    let mut entry = Map::new();
    entry.insert("key".into(), json!(key));
    entry.insert("prev".into(), prev.unwrap_or(Value::Null));
    entry.insert("next".into(), next.unwrap_or(Value::Null));
    entry.insert("actor".into(), json!(actor));
    entry.insert("at".into(), json!(at));
    entries.push(Value::Object(entry));
    let skip = entries.len().saturating_sub(500);
    let entries: Vec<Value> = entries.split_off(skip);
    let _ = wb_kv_set_json(state, NS_JOURNAL, &date, &Value::Array(entries)).await;
}

fn parse_day_metrics(raw: Option<&Value>, date: &str) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("date".into(), json!(date));
    out.insert("dau".into(), json!([]));
    for f in [
        "peak",
        "blocksPlaced",
        "harvests",
        "chatsNear",
        "chatsGlobal",
        "chatsUnion",
        "guildShopVolume",
        "unionMembers",
    ] {
        out.insert(f.into(), json!(0));
    }
    let data: Value = match raw {
        Some(Value::String(s)) => match serde_json::from_str(s) {
            Ok(v) => v,
            Err(_) => return out,
        },
        Some(other) => other.clone(),
        None => return out,
    };
    let Some(v) = data.as_object() else {
        return out;
    };
    if let Some(dau) = v.get("dau").and_then(|d| d.as_array()) {
        let list: Vec<Value> = dau
            .iter()
            .filter(|k| k.is_string())
            .take(2000)
            .cloned()
            .collect();
        out.insert("dau".into(), Value::Array(list));
    }
    for f in [
        "peak",
        "blocksPlaced",
        "harvests",
        "chatsNear",
        "chatsGlobal",
        "chatsUnion",
        "guildShopVolume",
        "unionMembers",
    ] {
        let n = v
            .get(f)
            .and_then(|n| n.as_f64())
            .filter(|n| n.is_finite() && *n > 0.0)
            .map(|n| n.floor() as i64)
            .unwrap_or(0);
        out.insert(f.into(), json!(n));
    }
    out
}

/// 原本 bumpMetric（ベストエフォート）。
pub async fn bump_metric(state: &AppState, field: &str, by: i64, now: i64) {
    if !enabled(state) || by <= 0 {
        return;
    }
    let date = day_key_of(now);
    let _guard = wb_user_lock("metrics:day").await;
    let mut day = parse_day_metrics(
        wb_kv_get_json(state, NS_METRICS, &date).await.as_ref(),
        &date,
    );
    let cur = day.get(field).and_then(|v| v.as_i64()).unwrap_or(0);
    day.insert(field.into(), json!(cur + by));
    let _ = wb_kv_set_json(state, NS_METRICS, &date, &Value::Object(day)).await;
}

/// 原本 recordFirstStep（ベストエフォート）。
pub async fn record_first_step(state: &AppState, owner_key: &str, step: &str, now: i64) {
    if !enabled(state) {
        return;
    }
    let _guard = wb_user_lock(&format!("metrics:user:{owner_key}")).await;
    let raw = wb_kv_get_json(state, NS_METRICS_USERS, owner_key).await;
    let current = parse_user_first_steps(raw.as_ref());
    let mut next: Map<String, Value> = match &current {
        Some(c) => c.clone(),
        None => {
            let mut m = Map::new();
            m.insert("firstAt".into(), json!(now));
            m
        }
    };
    let field = match step {
        "gather" => Some("gatherAt"),
        "place" => Some("placeAt"),
        "lobby" => Some("lobbyAt"),
        _ => None,
    };
    if let Some(f) = field {
        if next.get(f).is_none() {
            next.insert(f.into(), json!(now));
        }
    }
    if current.is_none() || Value::Object(next.clone()) != Value::Object(current.unwrap()) {
        let _ = wb_kv_set_json(state, NS_METRICS_USERS, owner_key, &Value::Object(next)).await;
    }
}

fn parse_user_first_steps(raw: Option<&Value>) -> Option<Map<String, Value>> {
    let data: Value = match raw {
        Some(Value::String(s)) => serde_json::from_str(s).ok()?,
        Some(other) => other.clone(),
        None => return None,
    };
    let v = data.as_object()?;
    let first = v.get("firstAt")?.as_f64()?;
    if !first.is_finite() || first <= 0.0 {
        return None;
    }
    let mut out = Map::new();
    out.insert("firstAt".into(), json!(first.floor() as i64));
    for key in ["gatherAt", "placeAt", "lobbyAt"] {
        if let Some(n) = v.get(key).and_then(|n| n.as_f64()) {
            if n.is_finite() && n > 0.0 {
                out.insert(key.into(), json!(n.floor() as i64));
            }
        }
    }
    Some(out)
}

// ---------------------------------------------------------------- stalls

/// 原本 loadStall + parseStall（tiles ルートは count だけを見る）。
pub async fn load_stall_count(state: &AppState, x: i64, y: i64) -> Option<i64> {
    if !enabled(state) {
        return None;
    }
    let raw = wb_kv_get_json(state, NS_STALLS, &format!("{x},{y}")).await?;
    let v = raw.as_object()?;
    let owner = v.get("ownerKey")?.as_str()?;
    if owner.is_empty() {
        return None;
    }
    let item_id = v.get("itemId")?.as_str()?;
    crate::weblib::worldbox::g2::items::item_by_id(item_id)?;
    let price = v.get("price")?.as_f64()?;
    let count = v.get("count")?.as_f64()?;
    if !price.is_finite() || !count.is_finite() {
        return None;
    }
    let price = price.floor() as i64;
    let count = count.floor() as i64;
    if !(1..=1_000_000).contains(&price) || !(1..=99).contains(&count) {
        return None;
    }
    Some(count)
}

// ---------------------------------------------------------------- tiles / objects KV

use crate::weblib::worldbox::g2::tiles::{parse_tile_override, parse_tile_overrides, TileOverride};

/// 原本 loadTileOverrides。
pub async fn load_tile_overrides(state: &AppState) -> HashMap<String, TileOverride> {
    if !enabled(state) {
        return HashMap::new();
    }
    let rows = wb_kv_list(state, NS_TILES).await;
    parse_tile_overrides(&rows)
}

/// 原本 loadTileOverride。
pub async fn load_tile_override(state: &AppState, x: i64, y: i64) -> Option<TileOverride> {
    if !enabled(state) {
        return None;
    }
    let raw = wb_kv_get_json(state, NS_TILES, &format!("{x},{y}")).await;
    parse_tile_override(raw.as_ref())
}

/// 原本 storeTileOverride（None は削除）。
pub async fn store_tile_override(
    state: &AppState,
    x: i64,
    y: i64,
    ov: Option<&TileOverride>,
) -> bool {
    if !enabled(state) {
        return false;
    }
    let key = format!("{x},{y}");
    match ov {
        None => crate::api::worldbox::wb_kv_delete(state, NS_TILES, &key).await,
        Some(o) => wb_kv_set_string(state, NS_TILES, &key, &o.to_value().to_string()).await,
    }
}

/// 有効な上書きだけに絞る（原本 activeOverrides）。
pub fn active_overrides(
    all: &HashMap<String, TileOverride>,
    now: i64,
) -> HashMap<String, TileOverride> {
    all.iter()
        .filter(|(_, ov)| crate::weblib::worldbox::g2::tiles::is_override_active(Some(ov), now))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

// ---------------------------------------------------------------- containers / machines KV

use crate::weblib::worldbox::g2::containers::{parse_container_state, ContainerState};
use crate::weblib::worldbox::g2::machines::{parse_machine_state, MachineState};

pub fn container_key(space: &str, x: i64, y: i64) -> String {
    format!("{space}|{x},{y}")
}

/// 原本 loadContainer（world は旧形式キーへフォールバック）。
pub async fn load_container(
    state: &AppState,
    space: &str,
    x: i64,
    y: i64,
    item_id: &str,
) -> Option<ContainerState> {
    if !enabled(state) {
        return None;
    }
    let stored = wb_kv_get_json(state, NS_CONTAINERS, &container_key(space, x, y)).await;
    if stored.is_some() {
        return parse_container_state(stored.as_ref(), item_id);
    }
    if space == "world" {
        let legacy = wb_kv_get_json(state, NS_CONTAINERS, &format!("{x},{y}")).await;
        return parse_container_state(legacy.as_ref(), item_id);
    }
    None
}

/// 原本 storeContainer（None は削除）。
pub async fn store_container(
    state: &AppState,
    space: &str,
    x: i64,
    y: i64,
    st: Option<&ContainerState>,
) -> bool {
    if !enabled(state) {
        return false;
    }
    match st {
        None => {
            let ok = crate::api::worldbox::wb_kv_delete(
                state,
                NS_CONTAINERS,
                &container_key(space, x, y),
            )
            .await;
            if space == "world" {
                let _ =
                    crate::api::worldbox::wb_kv_delete(state, NS_CONTAINERS, &format!("{x},{y}"))
                        .await;
            }
            ok
        }
        Some(s) => {
            wb_kv_set_string(
                state,
                NS_CONTAINERS,
                &container_key(space, x, y),
                &s.to_value().to_string(),
            )
            .await
        }
    }
}

pub fn machine_key(x: i64, y: i64) -> String {
    format!("world|{x},{y}")
}

/// 原本 loadMachine（旧形式キーへフォールバック）。
pub async fn load_machine(state: &AppState, x: i64, y: i64) -> Option<MachineState> {
    if !enabled(state) {
        return None;
    }
    let stored = wb_kv_get_json(state, NS_MACHINES, &machine_key(x, y)).await;
    if stored.is_some() {
        return parse_machine_state(stored.as_ref());
    }
    let legacy = wb_kv_get_json(state, NS_MACHINES, &format!("{x},{y}")).await;
    parse_machine_state(legacy.as_ref())
}

/// 原本 storeMachine。
pub async fn store_machine(state: &AppState, x: i64, y: i64, st: &MachineState) -> bool {
    if !enabled(state) {
        return false;
    }
    wb_kv_set_string(
        state,
        NS_MACHINES,
        &machine_key(x, y),
        &st.to_value().to_string(),
    )
    .await
}

/// 原本 deleteMachine。
pub async fn delete_machine(state: &AppState, x: i64, y: i64) {
    if !enabled(state) {
        return;
    }
    let _ = crate::api::worldbox::wb_kv_delete(state, NS_MACHINES, &machine_key(x, y)).await;
    let _ = crate::api::worldbox::wb_kv_delete(state, NS_MACHINES, &format!("{x},{y}")).await;
}

// ---------------------------------------------------------------- party

/// 原本 loadPartyOf + partyKeyOf（パーティ ID だけを返す）。
pub async fn load_party_key(state: &AppState, owner_key: &str) -> String {
    let solo = format!("solo:{owner_key}");
    if !enabled(state) {
        return solo;
    }
    let Some(id) = wb_kv_get_string(state, NS_PARTY, &format!("member:{owner_key}")).await else {
        return solo;
    };
    let Some(raw) = wb_kv_get_json(state, NS_PARTY, &id).await else {
        return solo;
    };
    if parse_party_id(&raw).is_some() {
        id
    } else {
        solo
    }
}

fn parse_party_id(raw: &Value) -> Option<String> {
    let v = raw.as_object()?;
    let id = v.get("id")?.as_str()?;
    v.get("leaderKey")?.as_str()?;
    let entrance = v.get("entrance")?.as_object()?;
    entrance.get("x")?.as_f64()?;
    entrance.get("y")?.as_f64()?;
    let members = v.get("members")?.as_array()?;
    if members.is_empty() {
        return None;
    }
    for m in members {
        m.get("ownerKey")?.as_str()?;
        m.get("name")?.as_str()?;
    }
    Some(id.to_string())
}

// ---------------------------------------------------------------- lobby station

use crate::weblib::worldbox::g2::lobby::{self, LobbyObject};

/// 原本 loadMyLobbyStation（station-online）。
pub async fn load_my_lobby_station(state: &AppState, owner_key: &str) -> Option<String> {
    if !enabled(state) {
        return None;
    }
    // プレゼンス優先
    if let Some(p) = load_my_presence(state, owner_key).await {
        let space = p.get("space")?.as_str()?.to_string();
        let tx = entry_f64(&p, "x")?.floor() as i64;
        let ty = entry_f64(&p, "y")?.floor() as i64;
        let objects = indoor_objects(state, owner_key, &space).await?;
        return lobby::station_near(&objects, tx, ty).map(|s| s.to_string());
    }
    let saved = load_save(state, owner_key).await?;
    let objects = indoor_objects(state, owner_key, &saved.space).await?;
    lobby::station_near(&objects, saved.x.floor() as i64, saved.y.floor() as i64)
        .map(|s| s.to_string())
}

async fn indoor_objects(
    state: &AppState,
    owner_key: &str,
    space: &str,
) -> Option<Vec<LobbyObject>> {
    match space {
        "lobby" => Some(lobby::tables::LOBBY_OBJECTS.to_vec()),
        "lobby2" => Some(lobby::tables::LOBBY2_OBJECTS.to_vec()),
        "lobby3" => Some(lobby::tables::LOBBY3_OBJECTS.to_vec()),
        "tent" => {
            let profile = load_profile(state, owner_key).await;
            let tier = profile
                .get("tentTier")
                .and_then(|t| t.as_i64())
                .unwrap_or(0);
            Some(lobby::tent_objects(tier))
        }
        _ => None,
    }
}

/// コンテナ解決用の室内オブジェクト（所有者プロフィール依存の tent を含む）。
pub async fn indoor_objects_for(
    state: &AppState,
    owner_key: &str,
    space: &str,
) -> Option<Vec<LobbyObject>> {
    indoor_objects(state, owner_key, space).await
}
