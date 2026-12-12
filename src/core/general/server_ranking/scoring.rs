//! サーバー対抗ランキングの期間集計とスコア計算（純関数）。
//!
//! 入力はサーバー分析ストアのスナップショット
//! （``ServerAnalyticsStore.guild_snapshot`` の形: {"started_at", "days"}。
//! days は "YYYY-MM-DD" → {messages, users{uid:件数}, vc_seconds{uid:秒}, …}）。
//!
//! スコアは発言・VC・活動人数の複合 pt。重みとキャップは内部定数として
//! ここにだけ持ち、ユーザー向け文面には出さない（水増し対策を兼ねる）。
//! キャップは「1日あたり」に掛ける: 単日の異常なスパイクで期間合計が
//! 跳ねるのを抑えつつ、継続した活動はそのまま積み上がる形にする。
//!
//! - 発言: 1件 = 1pt（上限 10,000件/日 ≒ 毎分7件ペースの継続発言まで素直に数える）
//! - VC: 延べ1分 = 1pt（上限 6,000分/日 = 延べ100人時間/日）
//! - 活動人数: その日に発言または VC 参加した distinct ユーザー 1人 = 5pt
//!   （上限 300人/日。「人数が集まる活動」に重みを置くための係数）

fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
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
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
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
fn __xlate_round_f64(__v: f64, __ndigits: Option<i64>) -> f64 {
    // Python round(): ties to even on the exact binary value.
    match __ndigits {
        None => {
            let __f = __v.floor();
            let __diff = __v - __f;
            if __diff < 0.5 {
                __f
            } else if __diff > 0.5 {
                __f + 1.0
            } else if (__f % 2.0).abs() == 0.0 {
                __f
            } else {
                __f + 1.0
            }
        }
        Some(__n) => {
            let __p = 10f64.powi(__n as i32);
            __xlate_round_f64(__v * __p, None) / __p
        }
    }
}
fn __xlate_divmod_i64(__a: i64, __b: i64) -> (i64, i64) {
    if __b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let __q = __floordiv(__a, __b);
    (__q, __a - __q * __b)
}
fn __xlate_ord(__s: &str) -> i64 {
    let mut __chars = __s.chars();
    match (__chars.next(), __chars.next()) {
        (Some(__c), None) => __c as i64,
        _ => __xlate_raise(
            "TypeError",
            format!(
                "ord() expected a character, but string of length {} found",
                __s.chars().count()
            ),
        ),
    }
}
fn __xlate_chr(__n: i64) -> String {
    match if (0..0x110000).contains(&__n) {
        char::from_u32(__n as u32)
    } else {
        None
    } {
        Some(__c) => __c.to_string(),
        None => __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string()),
    }
}

// from __future__ import annotations (compile-time only)

// import datetime (mapped)

// UNIMPLEMENTED: import `typing` has runtime use (Mapping) and is not erased (core/general/server_ranking/scoring.py:21:0)

pub const PERIODS: (&str, &str, &str) = ("today", "week", "month");

pub const PERIOD_DAYS: &[(&str, i64)] = &[("today", 1), ("week", 7), ("month", 30)];

pub const PERIOD_LABELS: &[(&str, &str)] = &[("today", "今日"), ("week", "7日"), ("month", "30日")];

pub const MESSAGE_WEIGHT: i64 = 1;

pub const VC_MINUTE_WEIGHT: i64 = 1;

pub const ACTIVE_WEIGHT: i64 = 5;

pub const MESSAGE_CAP_PER_DAY: i64 = 10000;

pub const VC_MINUTES_CAP_PER_DAY: i64 = 6000;

pub const ACTIVE_CAP_PER_DAY: i64 = 300;

pub const PAGE_SIZE: i64 = 10;

// UNIMPLEMENTED: function `_as_int` has unannotated parameter(s): value (core/general/server_ranking/scoring.py:41:0)

// UNIMPLEMENTED: function `_day_activity` has unannotated parameter(s): day (core/general/server_ranking/scoring.py:48:0)

pub fn _day_points(messages: i64, vc_seconds: i64, active_count: i64) -> i64 {
    let mut vc_minutes = __floordiv(vc_seconds, 60);
    std::cmp::min(messages, MESSAGE_CAP_PER_DAY) * MESSAGE_WEIGHT
        + std::cmp::min(vc_minutes, VC_MINUTES_CAP_PER_DAY) * VC_MINUTE_WEIGHT
        + std::cmp::min(active_count, ACTIVE_CAP_PER_DAY) * ACTIVE_WEIGHT
}

// UNIMPLEMENTED: function `aggregate_guild` has unannotated parameter(s): snapshot (core/general/server_ranking/scoring.py:73:0)

// UNIMPLEMENTED: function `build_rows` has unannotated parameter(s): snapshots, opted_out (core/general/server_ranking/scoring.py:112:0)

// UNIMPLEMENTED: function `paginate` has unannotated parameter(s): rows (core/general/server_ranking/scoring.py:145:0)

// UNIMPLEMENTED: function `find_row` has unannotated parameter(s): rows, guild_id (core/general/server_ranking/scoring.py:153:0)

// UNIMPLEMENTED: function `rival_info` has unannotated parameter(s): rows, guild_id (core/general/server_ranking/scoring.py:165:0)

pub fn format_vc(seconds: i64) -> String {
    let mut total_minutes = __floordiv(std::cmp::max(0, _as_int(seconds)), 60);
    let (mut hours, mut minutes) = __xlate_divmod_i64(total_minutes, 60);
    if (hours != 0) {
        return format!("{}時間{}分", hours, minutes);
    }
    format!("{}分", minutes)
}

pub fn format_vc_compact(seconds: i64) -> String {
    let mut total_minutes = __floordiv(std::cmp::max(0, _as_int(seconds)), 60);
    let (mut hours, mut minutes) = __xlate_divmod_i64(total_minutes, 60);
    if (hours != 0) {
        return format!("{}h", hours);
    }
    format!("{}m", minutes)
}

fn main() {}
