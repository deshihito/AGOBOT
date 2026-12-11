//! P2P地震情報 API（v2）の地震情報（code 551）のパースと整形。
//!
//! P2P地震情報は気象庁が発表した地震情報・津波予報を JSON に加工して
//! 無料・キーなしで再配信しているサービス。REST の /v2/history は
//! codes=551 で地震情報だけを新しい順に返し、各レコードが1報（震度速報
//! → 震源に関する情報 → 震度・震源に関する情報 → 各地の震度に関する
//! 情報、のいずれか）に対応する。同じ地震の続報は earthquake.time
//! （発生時刻）が共通するので、それを地震の同一性キーにする。
//!
//! このモジュールは純粋関数のみ（HTTP も Discord も触らない）。

use std::collections::HashMap;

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

// from __future__ import annotations (compile-time only)

// import dataclasses (mapped)

// import datetime (mapped)

pub const HISTORY_URL: &str = "https://api.p2pquake.net/v2/history?codes=551&limit=10";

pub const JMA_QUAKE_URL: &str = "https://www.jma.go.jp/bosai/map.html#contents=earthquake_map";

pub fn __data_SCALE_LABELS() -> &'static HashMap<i64, String> {
    static DATA: std::sync::OnceLock<HashMap<i64, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (10, "1"),
            (20, "2"),
            (30, "3"),
            (40, "4"),
            (45, "5弱"),
            (50, "5強"),
            (55, "6弱"),
            (60, "6強"),
            (70, "7"),
        ])
    })
}

pub fn __data_SCALE_COLORS() -> &'static HashMap<i64, (i64, i64, i64)> {
    static DATA: std::sync::OnceLock<HashMap<i64, (i64, i64, i64)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (70, (180, 0, 104)),
            (60, (165, 0, 33)),
            (55, (255, 40, 0)),
            (50, (255, 153, 0)),
            (45, (255, 230, 0)),
            (40, (250, 230, 150)),
            (30, (0, 65, 255)),
            (20, (0, 170, 255)),
            (10, (242, 242, 255)),
        ])
    })
}

pub fn __data_TSUNAMI_TEXTS() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            ("None", "この地震による津波の心配はありません。"),
            ("Checking", "津波の有無については調査中です。"),
            (
                "NonEffective",
                "若干の海面変動が予想されますが、被害の心配はありません。",
            ),
            ("Watch", "津波注意報が発表されています。"),
            ("Warning", "津波警報が発表されています。"),
        ])
    })
}

pub fn __data_REPORT_LEVELS() -> &'static HashMap<String, i64> {
    static DATA: std::sync::OnceLock<HashMap<String, i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            ("ScalePrompt", 1),
            ("Destination", 1),
            ("ScaleAndDestination", 2),
            ("DetailScale", 3),
        ])
    })
}

pub const POST_LEVEL: i64 = 2;

pub fn scale_label(scale: i64) -> String {
    __data_SCALE_LABELS().get(&scale).cloned().unwrap_or("不明")
}

pub fn scale_color(scale: i64) -> (i64, i64, i64) {
    __data_SCALE_COLORS().get(&scale).cloned().unwrap_or(
        __data_SCALE_COLORS()
            .get(&10)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", 10)))
            .clone(),
    )
}

pub fn tsunami_text(value: Option<String>) -> String {
    if !(value.is_some()) {
        return "".to_string();
    }
    __data_TSUNAMI_TEXTS().get(&value).cloned().unwrap_or("")
}

// UNIMPLEMENTED: function `_parse_jst` has unannotated parameter(s): value (core/support/earthquake/feed.py:104:0)

pub struct QuakePoint {}
impl QuakePoint {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:120:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:121:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:122:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:123:4)
}

pub struct QuakeEvent {}
impl QuakeEvent {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:130:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:131:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:132:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:133:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:134:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:135:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:136:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:137:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:138:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:139:4)
    // UNIMPLEMENTED: decorator `@property` is unsupported by default (core/support/earthquake/feed.py:142:4)
    pub fn level(&self) -> i64 {
        __data_REPORT_LEVELS()
            .get(&self.issue_type)
            .cloned()
            .unwrap_or(0)
    }
}

// UNIMPLEMENTED: function `_as_number` has unannotated parameter(s): value (core/support/earthquake/feed.py:146:0)

// UNIMPLEMENTED: function `parse_report` has unannotated parameter(s): item (core/support/earthquake/feed.py:152:0)

// UNIMPLEMENTED: function `parse_history` has unannotated parameter(s): payload (core/support/earthquake/feed.py:202:0)

pub fn best_reports(events: Vec<QuakeEvent>) -> HashMap<String, QuakeEvent> {
    let mut best: HashMap<String, QuakeEvent> = HashMap::new();
    for event in events {
        let mut current = best.get(event.key);
        if current.is_none() {
            best.insert(event.key, event);
            continue;
        }
        if event.level > current.level {
            best.insert(event.key, event);
        } else if event.level == current.level {
            if event.issue_time
                || datetime.min.replace() >= current.issue_time
                || datetime.min.replace()
            {
                best.insert(event.key, event);
            }
        }
    }
    best
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/earthquake/feed.py:231:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/earthquake/feed.py:281:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/earthquake/feed.py:301:0)

pub fn format_magnitude(magnitude: Option<f64>) -> String {
    if magnitude.is_none() {
        return "―".to_string();
    }
    todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1")
}

pub fn format_depth(depth_km: Option<i64>) -> String {
    if depth_km.is_none() {
        return "―".to_string();
    }
    if depth_km == 0 {
        return "ごく浅い".to_string();
    }
    format!("{}km", depth_km)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut JST = timezone(timedelta());
        // UNIMPLEMENTED: annotated assignment `SCALE_CHOICES` has an unsupported type annotation (core/support/earthquake/feed.py:43:0)
        // UNIMPLEMENTED: annotated assignment `SCALE_DARK_TEXT` has an unsupported type annotation (core/support/earthquake/feed.py:61:0)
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
