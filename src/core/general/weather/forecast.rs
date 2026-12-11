//! 気象庁 bosai 予報JSONの取得とパース。
//!
//! データ源: https://www.jma.go.jp/bosai/forecast/data/forecast/{office}.json
//! （無料・キー不要、発表官署ごとに 今日/明日/明後日 の詳細予報と
//! 向こう7日の週間予報が入った2レポート構成）。
//!
//! パースは純関数（parse_forecast）に寄せ、実APIに依存せずフィクスチャで
//! 検証できるようにする。取得失敗は WeatherFetchError として呼び出し側に
//! 返し、古いデータを最新と偽る経路は作らない（呼び出し側は取得時刻を
//! カードに明記する）。

use std::collections::HashMap;

fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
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

// import logging (mapped)

// import dataclasses (mapped)

// import datetime (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/weather/forecast.py:20:0)

pub const FORECAST_URL: &str = "https://www.jma.go.jp/bosai/forecast/data/forecast/{code}.json";

pub const USER_AGENT: &str = "AGOBOT/1.0 (+https://agobot.app; weather)";

// UNIMPLEMENTED: class WeatherFetchError: inheritance from RuntimeError is not supported in v1 (core/general/weather/forecast.py:32:0)

pub struct DayForecast {}
impl DayForecast {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:40:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:41:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:42:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:43:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:44:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:45:4)
}

pub struct WeeklyDay {}
impl WeeklyDay {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:52:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:53:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:54:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:55:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:56:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:57:4)
}

pub struct AreaForecast {}
impl AreaForecast {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:64:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:65:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:66:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:67:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:68:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:69:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:70:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/weather/forecast.py:71:4)
}

pub fn weather_kind(weather_code: Option<String>) -> String {
    let mut code = (if weather_code.is_some() || !"".is_empty() {
        "True"
    } else {
        "False"
    })
    .to_string()
    .trim()
    .to_string();
    if !(!code.is_empty()) {
        return "unknown".to_string();
    }
    __get_str(
        &HashMap::from([
            ("1", "sunny"),
            ("2", "cloudy"),
            ("3", "rain"),
            ("4", "snow"),
        ]),
        __xlate_str_index(&code, 0 as i64),
        "unknown",
    )
}

// UNIMPLEMENTED: function `_to_int` has unannotated parameter(s): value (core/general/weather/forecast.py:87:0)

pub fn _date_of(iso: String) -> String {
    __xlate_str_index(
        &format!("{}", iso),
        todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
    )
}

// UNIMPLEMENTED: function `_parse_dt` has unannotated parameter(s): iso (core/general/weather/forecast.py:100:0)

// UNIMPLEMENTED: function `_series_with` has unannotated parameter(s): report (core/general/weather/forecast.py:107:0)

// UNIMPLEMENTED: function `_area_by_code` has unannotated parameter(s): series (core/general/weather/forecast.py:115:0)

// UNIMPLEMENTED: function `_daily_temps` has unannotated parameter(s): series (core/general/weather/forecast.py:124:0)

// UNIMPLEMENTED: function `_daily_pops` has unannotated parameter(s): series (core/general/weather/forecast.py:162:0)

// UNIMPLEMENTED: function `parse_forecast` has unannotated parameter(s): payload, fetched_at (core/general/weather/forecast.py:177:0)

// UNIMPLEMENTED: function `_parse_weekly` has unannotated parameter(s): report (core/general/weather/forecast.py:254:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/weather/forecast.py:285:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.general.weather.forecast");
        let mut JST = timezone(timedelta());
        let mut TIMEOUT = aiohttp.ClientTimeout();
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
