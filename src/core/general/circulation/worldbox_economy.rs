//! AGO WORLD BOX の経済ブリッジ（Bot 側ワーカー）。
//!
//! Web は残高を直接触らない。Web が bot_kv の名前空間 ``worldbox_economy``
//! （キー = オプID）に積んだ経済オプを、このワーカーが既存の経済機構で
//! 適用して結果を同じレコードへ書き戻す
//! （設計: ago-coin-connection-design.md 案B）。
//!
//! - spend: wallet から require_funds で引き落とす。残高不足は failed。
//! - earn: EconomyPoolStore.pay_house で原資（プール→国庫、バンクロール上限）
//!   を確保できた分だけ wallet へ入金する。部分払い・ゼロ払いも done として
//!   実際に動いた額（appliedAmount）を記録する。入金に失敗したら
//!   refund_house で原資を戻して failed（新規発行はしない）。
//! - transfer: WalletCog._transfer_atomic（transfer_coins RPC）で送金し、
//!   RPC が使えない環境では WalletCog.pay と同じ二段フォールバック。
//! - steal: fromDiscordId（被害者）→ discordId（実行者）の移転。Web 側で
//!   検証・抽選・額の算出まで済んでいるため、ここでは被害者の現在残高を
//!   上限に min(amount, 残高) だけを二段フォールバックで移し、実際に
//!   動いた額を appliedAmount に記録する（残高0なら done で 0）。
//! - gamble: カジノの1プレイ（amount = ベット、payout = 確定配当の総額）。
//!   ベットを引き落としてから配当を払う原子的な適用で、引き落としが
//!   できなければ配当も払わない。配当の利益分（payout - ベット）は
//!   pay_house でバンクロールから確保できた分だけ払い（Plan A、
//!   Discord 側ギャンブルと同じ決済）、負け（payout = 0）のベットは
//!   add_loss で還流する（70% プール / 30% 国庫）。実際に払った総額を
//!   appliedAmount に記録する。prepaid = true のときはベットが spend
//!   オプで先払い済みなので引き落としを省き、配当の払いと負けの還流
//!   だけを行う（セッション型カジノの精算）。
//!
//! 冪等性: status が "pending" のものだけを拾い、適用前に claim
//! （トークン + 時刻）を書き込んで再読込で自分の claim か確認してから
//! 適用する。二重適用はしない。claim が古い（＝適用前に死んだ）オプは
//! 再び拾える。失敗は status=failed + error コードとして記録し、
//! ループ自体は決して落とさない。接続エラーは警告1行（traceback なし）。
//!
//! さらに適用台帳（bot_kv 名前空間 ``worldbox_economy_applied``、
//! キー = オプID）で「財布への適用そのもの」を冪等化する。適用前に
//! ``applying`` を書き、適用が終わったら ``applied`` + 適用額を書く。
//! 結果の書き戻しが失敗して同じオプが再処理されても、台帳が
//! ``applied`` なら適用をスキップして結果だけ書き直す。台帳が
//! ``applying`` のまま（適用の成否が曖昧）なら再適用せず
//! failed=apply_uncertain として安全側に倒す。残高不足等の確定失敗は
//! 台帳も ``failed`` で終端化し、再処理で apply_uncertain に化けない
//! ようにする。台帳は終端オプの間引きのタイミングで一緒に消す。
//!
//! このモジュールは discord / config / economy_helpers を import しない。
//! kv・wallet・原資ストア・履歴記録は CirculationCog から差し込む
//! （テストはフェイクで差し替える）。

use std::collections::HashMap;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:50:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:52:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:54:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:55:0)

// UNIMPLEMENTED: import uuid (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:56:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:57:0)

const NAMESPACE: &str = "worldbox_economy";

const METRICS_NAMESPACE: &str = "worldbox_metrics_econ";

const APPLIED_NAMESPACE: &str = "worldbox_economy_applied";

fn apply_metric(
    record: Any,
    op: HashMap<String, Any>,
    applied: i64,
    bankroll: Option<i64>,
) -> HashMap<String, Any> {
    "日次経済集計に1オプぶんを足す（純粋関数）。\n\n    earn は理由別に実適用額、spend も理由別。gamble はベットを\n    casino_bet、配当を casino_payout として分けて数える。\n    transfer / steal は内部移動なので数えない。\n    ";
    let mut out: HashMap<String, Any> = HashMap::from([
        ("earn", HashMap::new()),
        ("spend", HashMap::new()),
        ("bankroll", ()),
    ]);
    if isinstance(record, dict) {
        if isinstance(record.get("bankroll"), (int, float)) {
            out.insert("bankroll", (record["bankroll"] as i64));
        }
        if isinstance(record.get("earn"), dict) {
            out.insert("earn", unimplemented!());
        }
        if isinstance(record.get("spend"), dict) {
            out.insert("spend", unimplemented!());
        }
    }
    let mut kind = op.get(&"kind").cloned();
    let mut reason = (op.get(&"reason").cloned() || "unknown".to_string());
    if kind == "earn" {
        out["earn"][(reason) as usize] = out["earn"].get(reason, 0) + (applied as i64);
    } else if kind == "spend" {
        out["spend"][(reason) as usize] = out["spend"].get(reason, 0) + (applied as i64);
    } else if kind == "gamble" {
        out["spend"]["casino_bet"] =
            out["spend"].get("casino_bet", 0) + (op.get(&"amount").cloned() || 0 as i64);
        out["earn"]["casino_payout"] = out["earn"].get("casino_payout", 0) + (applied as i64);
    }
    if bankroll != () {
        out.insert("bankroll", (bankroll as i64));
    }
    out
}

const WORLDBOX_ID: &str = "WORLD_BOX";

const AMOUNT_MIN: i64 = 1;

const AMOUNT_MAX: i64 = 1000000;

const PAYOUT_MAX: i64 = 300000000;

const REASON_MAX: i64 = 40;

const POLL_SECONDS: f64 = 1.0;

const FULL_SCAN_INTERVAL_MS: i64 = 600000;

const PRUNE_KEEP_TERMINAL: i64 = 1000;

const METRIC_FLUSH_OPS: i64 = 20;

const METRIC_FLUSH_SECONDS: f64 = 10.0;

const POLL_BUSY_SECONDS: f64 = 0.4;

const MAX_BATCH: i64 = 100;

const CLAIM_STALE_SECONDS: f64 = 90.0;

fn _now_ms() -> i64 {
    (time::time() * 1000 as i64)
}

fn _is_discord_id(value: Any) -> bool {
    isinstance(value, str)
        && value.isdigit()
        && 5 <= (value.len() as i64)
        && (value.len() as i64) <= 25
}

fn parse_op(raw: Any) -> Option<HashMap<String, Any>> {
    "保存値をオプとして解釈する。dict でも JSON 文字列でも受ける。\n\n    必須フィールドが壊れていれば None（呼び出し側で invalid_op として\n    終端化する）。適用に必要な値だけを正規化して返す。\n    ";
    let mut value = raw;
    if isinstance(value, str) {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:162:8)
        value = serde_json::from_str::<serde_json::Value>(&value).unwrap();
    }
    if !value.is_object() {
        return None;
    }
    let mut op_id = __get(&value, "id");
    let mut kind = __get(&value, "kind");
    let mut discord_id = __get(&value, "discordId");
    let mut amount = __get(&value, "amount");
    let mut reason = __get(&value, "reason");
    let mut created_at = __get(&value, "createdAt");
    if !op_id.is_string() || !__truthy(op_id) {
        return None;
    }
    if !OP_KINDS.contains(&kind) {
        return None;
    }
    if !_is_discord_id(discord_id) {
        return None;
    }
    if amount.is_boolean() || !amount.is_number() {
        return None;
    }
    if !AMOUNT_MIN <= amount && amount <= AMOUNT_MAX {
        return None;
    }
    if !reason.is_string()
        || !1 <= (reason.strip().len() as i64) && (reason.strip().len() as i64) <= REASON_MAX
    {
        return None;
    }
    if created_at.is_boolean() || !isinstance(created_at, (int, float)) {
        return None;
    }
    let mut op: HashMap<String, Any> = HashMap::from([
        ("id", op_id),
        ("kind", kind),
        (
            "userKey",
            if __get(&value, "userKey").is_string() {
                __get(&value, "userKey")
            } else {
                ""
            },
        ),
        ("discordId", discord_id),
        ("amount", amount),
        ("reason", reason.strip()),
        ("status", __get(&value, "status")),
        ("createdAt", (created_at as i64)),
    ]);
    if kind.as_str() == Some("transfer") {
        let mut to_id = __get(&value, "toDiscordId");
        if !_is_discord_id(to_id) || to_id == discord_id {
            return None;
        }
        op.insert("toDiscordId", to_id);
    }
    if kind.as_str() == Some("steal") {
        let mut from_id = __get(&value, "fromDiscordId");
        if !_is_discord_id(from_id) || from_id == discord_id {
            return None;
        }
        op.insert("fromDiscordId", from_id);
    }
    if kind.as_str() == Some("gamble") {
        let mut payout = __get(&value, "payout");
        if payout.is_boolean() || !payout.is_number() {
            return None;
        }
        if !0 <= payout && payout <= PAYOUT_MAX {
            return None;
        }
        op.insert("payout", payout);
        if __get(&value, "prepaid").as_bool() == Some(true) {
            op.insert("prepaid", true);
        }
    }
    Some(op)
}

fn select_pending(records: HashMap<String, Any>, now_ms: i64, limit: i64) -> Vec<(String, Any)> {
    "適用候補（pending で claim が無い/古いもの）を古い順に limit 件返す。\n\n    戻り値は (キー, 生の保存値)。解釈できない pending は呼び出し側で\n    invalid_op として終端化するために生のまま含める。\n    ";
    let mut candidates: Vec<(String, Any, i64)> = vec![];
    for (key, raw) in records.iter() {
        let mut value = raw;
        if isinstance(value, str) {
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:230:12)
            value = serde_json::from_str::<serde_json::Value>(&value).unwrap();
        }
        if !value.is_object() {
            candidates.push((key, raw, 0));
            continue;
        }
        if __get(&value, "status").as_str() != Some("pending") {
            continue;
        }
        let mut claim = __get(&value, "claim");
        if claim.is_object() {
            let mut claimed_at = __get(&claim, "at");
            if isinstance(claimed_at, (int, float))
                && now_ms - (claimed_at as i64) < CLAIM_STALE_SECONDS * 1000.0
            {
                continue;
            }
        }
        let mut created = __get(&value, "createdAt");
        let mut sort_key = if isinstance(created, (int, float)) && !created.is_boolean() {
            (created as i64)
        } else {
            0
        };
        candidates.push((key, raw, sort_key));
    }
    candidates.sort();
    candidates[unimplemented!()]
        .iter()
        .map(|(key, raw, _)| (key, raw))
        .collect()
}

// UNIMPLEMENTED: class _OpFailed: inheritance from Exception is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:253:0)

// UNIMPLEMENTED: class WorldBoxEconomyWorker: field `_kv` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:261:0)

fn next_poll_delay(handled: i64, previous: f64) -> f64 {
    "次のポーリングまでの間隔を決める（適応ポーリングの純粋関数）。\n\n    - バッチ上限まで処理した（pending がまだ残っている可能性が高い）\n      ときは間隔ゼロで即座に次バッチを回す。\n    - 1件以上処理したら、続けて積まれるオプ（カジノの精算オプ等）を\n      早く拾うため短間隔（POLL_BUSY_SECONDS）にする。\n    - 何も無ければ前回間隔を倍々にし、上限 POLL_SECONDS まで backoff\n      する（idle 時の読み取りコストは固定 5 秒時代と変わらない）。\n    ";
    if handled >= MAX_BATCH {
        return 0.0;
    }
    if handled > 0 {
        return POLL_BUSY_SECONDS;
    }
    std::cmp::min(
        POLL_SECONDS,
        std::cmp::max(POLL_BUSY_SECONDS, previous * 2.0),
    )
}

// UNIMPLEMENTED: class AdaptiveEconomyLoop: field `_worker` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/general/circulation/worldbox_economy.py:876:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut EARN_REASONS = frozenset(unimplemented!());
    let mut GAMBLE_REASONS = frozenset(unimplemented!());
    let mut OP_KINDS = frozenset(unimplemented!());
    let mut RPC_FALLBACK_CODES = frozenset(unimplemented!());
}
