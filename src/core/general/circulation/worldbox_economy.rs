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

use std::collections::HashSet;

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import json (mapped)

// import logging (mapped)

// import time (mapped)

// import uuid (mapped)

// typing import (Any, Awaitable, Callable, Optional) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.circulation.worldbox_economy"))
}

pub const NAMESPACE: &str = "worldbox_economy";

pub const METRICS_NAMESPACE: &str = "worldbox_metrics_econ";

pub const APPLIED_NAMESPACE: &str = "worldbox_economy_applied";

// UNIMPLEMENTED: function `apply_metric` has unannotated parameter(s): record, op (core/general/circulation/worldbox_economy.py:70:0)

pub const WORLDBOX_ID: &str = "WORLD_BOX";

pub const AMOUNT_MIN: i64 = 1;

pub const AMOUNT_MAX: i64 = 1000000;

pub const PAYOUT_MAX: i64 = 300000000;

pub const REASON_MAX: i64 = 40;

pub const POLL_SECONDS: f64 = 1.0;

pub const FULL_SCAN_INTERVAL_MS: i64 = 600000;

pub const PRUNE_KEEP_TERMINAL: i64 = 1000;

pub const METRIC_FLUSH_OPS: i64 = 20;

pub const METRIC_FLUSH_SECONDS: f64 = 10.0;

pub const POLL_BUSY_SECONDS: f64 = 0.4;

pub const MAX_BATCH: i64 = 100;

pub const CLAIM_STALE_SECONDS: f64 = 90.0;

pub fn _now_ms() -> i64 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0 as i64)
}

// UNIMPLEMENTED: function `_is_discord_id` has unannotated parameter(s): value (core/general/circulation/worldbox_economy.py:146:0)

// UNIMPLEMENTED: function `parse_op` has unannotated parameter(s): raw (core/general/circulation/worldbox_economy.py:154:0)

// UNIMPLEMENTED: function `select_pending` has unannotated parameter(s): records (core/general/circulation/worldbox_economy.py:220:0)

#[derive(Clone, Debug)]
pub struct _OpFailed {
    pub message: String,
}
impl _OpFailed {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl std::fmt::Display for _OpFailed {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

// UNIMPLEMENTED: class WorldBoxEconomyWorker: field `_kv` has no usable type annotation (from the __init__ parameter) (core/general/circulation/worldbox_economy.py:261:0)

pub fn next_poll_delay(handled: i64, previous: f64) -> f64 {
    if handled >= MAX_BATCH {
        return 0.0;
    }
    if handled > 0 {
        return POLL_BUSY_SECONDS;
    }
    (POLL_SECONDS).min((POLL_BUSY_SECONDS).max(previous * 2.0))
}

// UNIMPLEMENTED: class AdaptiveEconomyLoop: field `_before` has no usable type annotation (from the __init__ parameter) (core/general/circulation/worldbox_economy.py:876:0)

pub fn main() {
    let mut EARN_REASONS = std::collections::HashSet::from([
        "harvest".to_string(),
        "guild_shop_sale".to_string(),
        "arena_prize".to_string(),
        "arena_pvp_prize".to_string(),
        "arena_pvp_fee_refund".to_string(),
        "arena_tournament_prize".to_string(),
        "arena_tournament_refund".to_string(),
        "casino_tournament_prize".to_string(),
        "casino_tournament_refund".to_string(),
        "shop_sale".to_string(),
        "guild_request_reward".to_string(),
        "guild_request_refund".to_string(),
        "ruins_complete".to_string(),
        "dungeon_clear".to_string(),
        "nation_treasury_withdraw".to_string(),
        "token_sell".to_string(),
    ])
    .iter()
    .cloned()
    .collect::<std::collections::HashSet<_>>();
    let mut GAMBLE_REASONS = std::collections::HashSet::from([
        "casino_slot".to_string(),
        "casino_roulette".to_string(),
        "casino_dice".to_string(),
        "casino_slot7".to_string(),
        "casino_blackjack".to_string(),
        "casino_double".to_string(),
        "horse_racing".to_string(),
    ])
    .iter()
    .cloned()
    .collect::<std::collections::HashSet<_>>();
    let mut OP_KINDS = std::collections::HashSet::from([
        "spend".to_string(),
        "earn".to_string(),
        "transfer".to_string(),
        "steal".to_string(),
        "gamble".to_string(),
    ])
    .iter()
    .cloned()
    .collect::<std::collections::HashSet<_>>();
    let mut RPC_FALLBACK_CODES =
        std::collections::HashSet::from(["RPC_NOT_ALLOWED".to_string(), "42883".to_string()])
            .iter()
            .cloned()
            .collect::<std::collections::HashSet<_>>();
}
