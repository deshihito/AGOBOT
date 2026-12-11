//! 生存確認（/fujo）機能。
//!
//! 自前DB APIの ``fujo_users``（登録者と設定）と ``fujo_activities``（検知ログ）を使う。
//! 必要な列は ``docs/sql/fujo.sql`` を参照。
//!
//! - DB API クライアントは同期なので、呼び出しはすべて ``asyncio.to_thread`` で行い、
//!   Bot 全体が止まらないようにする。
//! - 検知はユーザーごとに ``RECORD_INTERVAL`` に 1 回までに間引く（オンライン状態の変化は
//!   サーバーごとに何度も届くため）。
//! - 登録者は起動後にまとめて読み込み、メモリに持つ。未登録者の発言では DB を触らない。
//! - 「アクティブ頻度」の表示は回数ではなく「現在の高度」で表す。各検知が高度を
//!   押し上げ（ブースト）、その寄与は時間とともに指数減衰する（``compute_altitude``）。
//!   既存の検知ログから遅延計算するので DB スキーマ変更は不要。
//! - 見回りタスクはエラーが出ても止まらない。
//! - HTTP接続が瞬間的に切断される（``h2.ConnectionTerminated`` 等）ことがあるため、
//!   検知ログの INSERT は「一時エラー判定 + 指数バックオフ + ジッター + 直列化」で行う
//!   （``_is_transient_error`` / ``_insert_activity_with_retry``）。

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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
        std::panic::set_hook(Box::new(move |info| {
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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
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
        if lvl >= self.eff_level() {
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
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// import math (mapped)

// import random (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/seizon/cog.py:28:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/seizon/cog.py:29:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/seizon/cog.py:30:0)

pub use crate::core::support::api_client::is_connection_error;
pub use crate::core::support::api_client::API_NOT_CONFIGURED_MESSAGE;

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_embed_v2, wrap_panel_view (core/game/seizon/cog.py:32:0)

// UNIMPLEMENTED: project import `core.support.api_retry` has unresolved symbol(s): run_with_retry (core/game/seizon/cog.py:33:0)

pub use crate::core::game::seizon::analysis::ANALYSIS_WINDOW_DAYS;
// UNIMPLEMENTED: project import `core.game.seizon.analysis` has unresolved symbol(s): average_hourly_profile, render_hourly_chart (core/game/seizon/cog.py:34:0)

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): cached_display_name (core/game/seizon/cog.py:39:0)

pub use crate::core::leaderboard_image::BoardRow;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): fetch_avatar_bytes, render_leaderboard_png (core/game/seizon/cog.py:40:0)

pub const FUJO_BOARD_FILENAME: &str = "fujo_leaderboard.png";

pub const ALTITUDE_ACCENT: (i64, i64, i64) = (22, 163, 74);

pub const FOSSIL_ACCENT: (i64, i64, i64) = (100, 116, 139);

// UNIMPLEMENTED: function `_fossil_age` has unannotated parameter(s): dt, now (core/game/seizon/cog.py:49:0)

pub const PAGE_SIZE: i64 = 1000;

pub const FOOTER: &str = "fujo status";

pub const USER_COLUMNS: &str = "user_id, streak_count, last_streak_date, is_frozen, last_pester_level, panic_days, panic_message, panic_channel_id, last_panic_at";

pub const _ACTIVITY_INSERT_MAX_ATTEMPTS: i64 = 3;

pub const _ACTIVITY_INSERT_BASE_DELAY: f64 = 0.5;

pub const _ACTIVITY_INSERT_MAX_DELAY: f64 = 4.0;

pub const _ACTIVITY_INSERT_JITTER: f64 = 0.3;

// UNIMPLEMENTED: function _get_insert_sem: return type annotation has no Rust equivalent in v1 (core/game/seizon/cog.py:105:0)

pub fn _is_gateway_html_error(exc: Exception) -> bool {
    let mut text = format!("{}", exc);
    let mut low = text.to_lowercase();
    if low.contains("<html") && (low.contains("cloudflare") || low.contains("400 bad request")) {
        return true;
    }
    let mut details = getattr(exc, "details", ());
    if details.is_string() && details.lower().contains(&"<html") {
        return true;
    }
    false
}

pub fn _is_transient_error(exc: Exception) -> bool {
    if getattr(exc, "code", ()) == "API_UNAVAILABLE" {
        return true;
    }
    if _is_gateway_html_error(exc) {
        return true;
    }
    for cls in r#type(exc).__mro__ {
        if _TRANSIENT_EXCEPTION_NAMES.contains(&cls.__name__) {
            return true;
        }
    }
    let mut text = format!("{}", exc);
    let mut low = text.to_lowercase();
    if low.contains("connectionterminated") || low.contains("connection terminated") {
        return true;
    }
    if low.contains("connection reset") || low.contains("connection aborted") {
        return true;
    }
    if low.contains("remoteprotocolerror") || low.contains("protocol error") {
        return true;
    }
    false
}

// UNIMPLEMENTED: function _parse_ts: return type annotation has no Rust equivalent in v1 (core/game/seizon/cog.py:159:0)

// UNIMPLEMENTED: function _today: return type annotation has no Rust equivalent in v1 (core/game/seizon/cog.py:164:0)

pub const ALTITUDE_HALF_LIFE_HOURS: f64 = 30.0;

pub const ALTITUDE_WINDOW_DAYS: i64 = 14;

pub const ALTITUDE_BOOSTS: &[(&str, f64)] =
    &[("VOICE", 120.0), ("MESSAGE", 90.0), ("PRESENCE", 30.0)];

pub const ALTITUDE_DEFAULT_BOOST: f64 = 60.0;

pub const ALTITUDE_CRASH_FLOOR: f64 = 1.0;

// UNIMPLEMENTED: function `altitude_boost` has unannotated parameter(s): signal_type (core/game/seizon/cog.py:200:0)

// UNIMPLEMENTED: function `_record_dt` has unannotated parameter(s): record (core/game/seizon/cog.py:209:0)

// UNIMPLEMENTED: function `compute_altitude` has unannotated parameter(s): records, now (core/game/seizon/cog.py:218:0)

pub fn altitude_band(altitude: f64) -> (String, i64) {
    for (floor, label, color) in ALTITUDE_BANDS {
        if altitude >= floor {
            return (label, color);
        }
    }
    (
        ALTITUDE_BANDS[-1 as usize][1 as usize],
        ALTITUDE_BANDS[-1 as usize][2 as usize],
    )
}

pub fn hours_until_crash(altitude: f64) -> Option<f64> {
    if altitude < ALTITUDE_CRASH_FLOOR {
        return None;
    }
    Some(ALTITUDE_HALF_LIFE_HOURS * math.log2(__truediv(altitude, ALTITUDE_CRASH_FLOOR)))
}

// UNIMPLEMENTED: class FujoAnalysisView: inheritance from discord.ui.View is not supported in v1 (core/game/seizon/cog.py:254:0)

// UNIMPLEMENTED: class FujoSurvival: inheritance from commands.Cog is not supported in v1 (core/game/seizon/cog.py:275:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/seizon/cog.py:1025:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut log = __XlateLogger::new("core.game.seizon.cog");
        let mut JST = timezone(timedelta());
        let mut RECORD_INTERVAL = timedelta();
        // UNIMPLEMENTED: annotated assignment `_ACTIVITY_INSERT_SEM` has an unsupported type annotation (core/game/seizon/cog.py:74:0)
        // UNIMPLEMENTED: annotated assignment `_TRANSIENT_EXCEPTION_NAMES` has an unsupported type annotation (core/game/seizon/cog.py:82:0)
        let mut ALTITUDE_BANDS = (
            (3000.0, "成層圏", 3447003),
            (1000.0, "巡航高度", 3066993),
            (300.0, "低空飛行", 15844367),
            (50.0, "降下中", 15105570),
            (ALTITUDE_CRASH_FLOOR, "墜落寸前", 15158332),
            (0.0, "墜落", 3426654),
        );
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
