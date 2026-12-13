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

use std::collections::HashSet;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(std::boxed::Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.rsplit('.').next().unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
}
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

pub fn apply_metric(record: &Value, op: &Value, applied: i64, bankroll: Option<i64>) -> Value {
    let mut out: Value = serde_json::Value::Object(
        vec![
            (
                ("earn").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
            (
                ("spend").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
            (
                ("bankroll").to_string(),
                serde_json::to_value(&(())).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    if (record.is_object()) {
        if ({
            let __v = &(__get(&record, "bankroll"));
            ((__v.is_boolean() || __v.is_i64() || __v.is_u64()) || __v.is_f64())
        }) {
            out["bankroll"] = serde_json::to_value(
                &((record)
                    .get("bankroll")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "bankroll")))
                    .clone() as i64),
            )
            .unwrap();
        }
        if ({
            let __v = &(__get(&record, "earn"));
            (__v.is_object())
        }) {
            out["earn"] = serde_json::to_value(
                &((record)
                    .get("earn")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
                    .clone()
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<(String, serde_json::Value)>>()
                    .iter()
                    .filter_map(|__comp_item| {
                        let (k, v) = __comp_item.clone();
                        if ((v.is_boolean() || v.is_i64() || v.is_u64()) || v.is_f64()) {
                            Some((format!("{}", k), (v as i64)))
                        } else {
                            None
                        }
                    })
                    .collect::<std::collections::HashMap<_, _>>()),
            )
            .unwrap();
        }
        if ({
            let __v = &(__get(&record, "spend"));
            (__v.is_object())
        }) {
            out["spend"] = serde_json::to_value(
                &((record)
                    .get("spend")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
                    .clone()
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<(String, serde_json::Value)>>()
                    .iter()
                    .filter_map(|__comp_item| {
                        let (k, v) = __comp_item.clone();
                        if ((v.is_boolean() || v.is_i64() || v.is_u64()) || v.is_f64()) {
                            Some((format!("{}", k), (v as i64)))
                        } else {
                            None
                        }
                    })
                    .collect::<std::collections::HashMap<_, _>>()),
            )
            .unwrap();
        }
    }
    let mut kind = __get(&op, "kind");
    let mut reason = __str_of(&{
        let __v = (__get(&op, "reason")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::String(("unknown").to_string())
        }
    });
    if kind.as_str() == Some("earn") {
        (out)
            .get("earn")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
            .clone()[reason] = serde_json::to_value(
            &(__get_or(
                &(out)
                    .get("earn")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
                    .clone(),
                &reason,
                serde_json::to_value(&(0)).unwrap(),
            ) + (applied as i64)),
        )
        .unwrap();
    } else if kind.as_str() == Some("spend") {
        (out)
            .get("spend")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
            .clone()[reason] = serde_json::to_value(
            &(__get_or(
                &(out)
                    .get("spend")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
                    .clone(),
                &reason,
                serde_json::to_value(&(0)).unwrap(),
            ) + (applied as i64)),
        )
        .unwrap();
    } else if kind.as_str() == Some("gamble") {
        (out)
            .get("spend")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
            .clone()["casino_bet"] = serde_json::to_value(
            &(__get_or(
                &(out)
                    .get("spend")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
                    .clone(),
                "casino_bet",
                serde_json::to_value(&(0)).unwrap(),
            ) + ({
                let __v = (__get(&op, "amount")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::to_value(&(0)).unwrap()
                }
            } as i64)),
        )
        .unwrap();
        (out)
            .get("earn")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
            .clone()["casino_payout"] = serde_json::to_value(
            &(__get_or(
                &(out)
                    .get("earn")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
                    .clone(),
                "casino_payout",
                serde_json::to_value(&(0)).unwrap(),
            ) + (applied as i64)),
        )
        .unwrap();
    }
    if bankroll.is_some() {
        out["bankroll"] = serde_json::to_value(&(bankroll.unwrap() as i64)).unwrap();
    }
    out
}

pub const WORLDBOX_ID: &str = "WORLD_BOX";

pub fn __data_EARN_REASONS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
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
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_GAMBLE_REASONS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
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
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_OP_KINDS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "spend".to_string(),
            "earn".to_string(),
            "transfer".to_string(),
            "steal".to_string(),
            "gamble".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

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

pub fn __data_RPC_FALLBACK_CODES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from(["RPC_NOT_ALLOWED".to_string(), "42883".to_string()])
            .iter()
            .cloned()
            .collect::<std::collections::HashSet<_>>()
    })
}

pub fn _now_ms() -> i64 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0 as i64)
}

pub fn _is_discord_id(value: &Value) -> bool {
    (value.is_string())
        && (!value.as_str().unwrap().to_string().is_empty()
            && value
                .as_str()
                .unwrap()
                .to_string()
                .chars()
                .all(|__c| __c.is_numeric()))
        && {
            let __cmp_0 = ((value.as_str().unwrap().to_string()).chars().count() as i64);
            (5 <= __cmp_0) && (__cmp_0 <= 25)
        }
}

pub fn parse_op(raw: &Value) -> Option<Value> {
    let mut value = raw;
    if (value.is_string()) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_2: Option<Option<Value>> = None;
            let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_1 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<Value>> {
                    value = serde_json::from_str::<serde_json::Value>(
                        &value.as_str().unwrap().to_string(),
                    )
                    .unwrap();
                    None
                },
            ));
            match __try_res_1 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_2 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "ValueError|TypeError") {
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Option<Value>> {
                                    return Some({ None });
                                    None
                                },
                            ));
                            match __h_res_4 {
                                Ok(__hr) => {
                                    __try_ret_2 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_3 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_3 = Some(__payload);
                        }
                    } else {
                        __try_pend_3 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_3 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_2 {
                return __v;
            }
        }
    }
    if !(value.is_object()) {
        return { None };
    }
    let mut op_id = __get(&value, "id");
    let mut kind = __get(&value, "kind");
    let mut discord_id = __get(&value, "discordId");
    let mut amount = __get(&value, "amount");
    let mut reason = __get(&value, "reason");
    let mut created_at = __get(&value, "createdAt");
    if !(op_id.is_string()) || !(!(op_id.as_str().unwrap().to_string()).is_empty()) {
        return { None };
    }
    if !__data_OP_KINDS().contains(&kind) {
        return { None };
    }
    if !(_is_discord_id(discord_id)) {
        return { None };
    }
    if (amount.is_boolean()) || !(amount.is_boolean() || amount.is_i64() || amount.is_u64()) {
        return { None };
    }
    if !({
        let __cmp_5 = {
            let __v = &(amount);
            if let Some(__b) = __v.as_bool() {
                __b as i64
            } else {
                __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
            }
        };
        (AMOUNT_MIN <= __cmp_5) && (__cmp_5 <= AMOUNT_MAX)
    }) {
        return { None };
    }
    if !(reason.is_string())
        || !({
            let __cmp_6 = ((reason.as_str().unwrap().to_string().trim().to_string())
                .chars()
                .count() as i64);
            (1 <= __cmp_6) && (__cmp_6 <= REASON_MAX)
        })
    {
        return { None };
    }
    if (created_at.is_boolean())
        || !((created_at.is_boolean() || created_at.is_i64() || created_at.is_u64())
            || created_at.is_f64())
    {
        return { None };
    }
    let mut op: Value = serde_json::Value::Object(
        vec![
            (
                ("id").to_string(),
                serde_json::to_value(&(op_id.as_str().unwrap().to_string())).unwrap(),
            ),
            (("kind").to_string(), (kind).clone()),
            (
                ("userKey").to_string(),
                (if ({
                    let __v = &(__get(&value, "userKey"));
                    (__v.is_string())
                }) {
                    (__get(&value, "userKey")).clone()
                } else {
                    serde_json::Value::String(("").to_string())
                })
                .clone(),
            ),
            (("discordId").to_string(), (discord_id).clone()),
            (
                ("amount").to_string(),
                serde_json::to_value(
                    &({
                        let __v = &(amount);
                        if let Some(__b) = __v.as_bool() {
                            __b as i64
                        } else {
                            __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                        }
                    }),
                )
                .unwrap(),
            ),
            (
                ("reason").to_string(),
                serde_json::to_value(&(reason.as_str().unwrap().to_string().trim().to_string()))
                    .unwrap(),
            ),
            (("status").to_string(), (__get(&value, "status")).clone()),
            (
                ("createdAt").to_string(),
                serde_json::to_value(&(created_at as i64)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    if kind.as_str() == Some("transfer") {
        let mut to_id = __get(&value, "toDiscordId");
        if !(_is_discord_id(to_id)) || to_id == discord_id {
            return { None };
        }
        op["toDiscordId"] = serde_json::to_value(&(to_id)).unwrap();
    }
    if kind.as_str() == Some("steal") {
        let mut from_id = __get(&value, "fromDiscordId");
        if !(_is_discord_id(from_id)) || from_id == discord_id {
            return { None };
        }
        op["fromDiscordId"] = serde_json::to_value(&(from_id)).unwrap();
    }
    if kind.as_str() == Some("gamble") {
        let mut payout = __get(&value, "payout");
        if (payout.is_boolean()) || !(payout.is_boolean() || payout.is_i64() || payout.is_u64()) {
            return { None };
        }
        if !({
            let __cmp_7 = {
                let __v = &(payout);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            };
            (0 <= __cmp_7) && (__cmp_7 <= PAYOUT_MAX)
        }) {
            return { None };
        }
        op["payout"] = serde_json::to_value(
            &({
                let __v = &(payout);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            }),
        )
        .unwrap();
        if __get(&value, "prepaid") == true {
            op["prepaid"] = serde_json::to_value(&(true)).unwrap();
        }
    }
    Some(op)
}

pub fn select_pending(records: &Value, now_ms: i64, limit: i64) -> Vec<(String, Value)> {
    let mut candidates: Vec<(String, Value, i64)> = Vec::<(String, Value, i64)>::new();
    for (key, raw) in records.as_object().unwrap().iter() {
        let mut value = raw;
        if (value.is_string()) {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_9: Option<Vec<(String, Value)>> = None;
                let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Option<Vec<(String, Value)>> {
                        value = serde_json::from_str::<serde_json::Value>(
                            &value.as_str().unwrap().to_string(),
                        )
                        .unwrap();
                        None
                    },
                ));
                match __try_res_8 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_9 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "ValueError|TypeError") {
                                let __h_res_11 =
                                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                        || -> Option<Vec<(String, Value)>> {
                                            value = {
                                                let _ = (());
                                                &serde_json::Value::Null
                                            };
                                            None
                                        },
                                    ));
                                match __h_res_11 {
                                    Ok(__hr) => {
                                        __try_ret_9 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_10 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_10 = Some(__payload);
                            }
                        } else {
                            __try_pend_10 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_10 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_9 {
                    return __v;
                }
            }
        }
        if !(value.is_object()) {
            candidates.push({
                let __t = ((key.to_string(), raw, 0));
                (__t.0, (__t.1).clone(), __t.2)
            });
            continue;
        }
        if __get(&value, "status").as_str() != Some("pending") {
            continue;
        }
        let mut claim = __get(&value, "claim");
        if (claim.is_object()) {
            let mut claimed_at = __get(&claim, "at");
            if ((claimed_at.is_boolean() || claimed_at.is_i64() || claimed_at.is_u64())
                || claimed_at.is_f64())
                && (now_ms - (claimed_at as i64) as f64) < CLAIM_STALE_SECONDS * 1000.0
            {
                continue;
            }
        }
        let mut created = __get(&value, "createdAt");
        let mut sort_key = if ((created.is_boolean() || created.is_i64() || created.is_u64())
            || created.is_f64())
            && !(created.is_boolean())
        {
            (created as i64)
        } else {
            0
        };
        candidates.push({
            let __t = ((key.to_string(), raw, sort_key));
            (__t.0, (__t.1).clone(), __t.2)
        });
    }
    candidates.sort_by_cached_key(|item| ((*item).2, (*item).0));
    __xlate_slice_vec(&candidates, None, Some(limit as i64), None)
        .iter()
        .filter_map(|__comp_item| {
            let (key, raw, _) = __comp_item.clone();
            Some((key, raw))
        })
        .collect::<Vec<_>>()
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _OpFailed {
    pub message: String,
}
impl _OpFailed {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for _OpFailed {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

// UNIMPLEMENTED: class WorldBoxEconomyWorker: field `_wallet_provider` has no usable type annotation (from the __init__ parameter) (core/general/circulation/worldbox_economy.py:261:0)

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

fn main() {}
