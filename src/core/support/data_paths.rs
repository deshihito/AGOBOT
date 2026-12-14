//! data/ 保存先のパス解決と、保存先ずれ期間のデータの移行読み取り。
//!
//! core 再編成 (#505–#514 系) で各ストアモジュールが1階層深い場所へ移動した
//! 際、`Path(__file__).resolve().parent.parent / "data" / ...` の計算がそのまま
//! コピーされ、保存先が本来の ``<repo>/data/`` ではなく ``<repo>/core/data/``
//! (zetamodoki_custom は ``<repo>/core/game/data/``) を指していた。その期間の
//! 書き込みは旧パス (stray) 側に行われている。
//!
//! 移行読み取りの意味論 (2026-11-16 変更):
//!
//! - 書き込みは常に正規パス (``default_path``) だけに行う
//! - 読み取りは正規パスを正とする。stray は「正規ファイルが存在しない
//!   (読めない) ときだけ」初回移行として読む
//! - 正規ファイルが存在する場合は stray があっても無視し、警告ログを出す
//!   (同じ stray についてプロセス内で1回だけ)。無視される stray は
//!   退避・削除して構わない
//! - 環境変数で保存先が指定されている場合は移行処理を働かせない
//!   (呼び出し側が「保存先 = 既定パス」のときだけ移行読み取りを行う)
//!
//! 旧意味論 (stray 優先・マージ) は、移行完了後も起動のたびに stray を
//! 読み続けるため、正規パス側で行ったリセット等の変更が凍結した stray の
//! 値で毎起動巻き戻される事故 (2026-11-14 の経済リセット巻き戻し) を
//! 起こした。そのため「初回移行のみ」に改めた (PR #525 の MIQ と同じ方式)。

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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

// import json (mapped)

// import logging (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

pub use crate::core::paths::repo_root as _shared_repo_root;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.data_paths"))
}

pub fn repo_root() -> PathBuf {
    _shared_repo_root()
}

pub fn data_path(filename: String) -> PathBuf {
    _REPO_ROOT.join("data").join(&filename)
}

pub fn stray_path(module_file: &PathBuf, filename: String) -> PathBuf {
    std::path::PathBuf::from(module_file)
        .canonicalize()
        .unwrap_or_else(|_| std::path::PathBuf::from(module_file).to_path_buf())
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .to_path_buf()
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .to_path_buf()
        .join("data")
        .join(&filename)
}

pub fn read_json(path: &PathBuf) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Option<Value>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(
                    serde_json::from_str::<serde_json::Value>(
                        &std::fs::read_to_string(&std::path::PathBuf::from(path)).unwrap(),
                    )
                    .unwrap(),
                ));
                None
            }));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_3 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                } else {
                    __try_pend_2 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return __v;
        }
    }
    unreachable!();
}

pub fn __global__warned_strays() -> &'static std::sync::Mutex<HashSet<String>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashSet<String>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()))
}

pub fn note_stray_ignored(stray: &PathBuf, canonical: Option<PathBuf>) {
    let mut key = std::path::PathBuf::from(stray)
        .to_string_lossy()
        .into_owned();
    if __global__warned_strays()
        .lock()
        .unwrap()
        .clone()
        .contains(&key)
    {
        return;
    }
    {
        let __ga0 = key;
        let mut __g = __global__warned_strays().lock().unwrap();
        __g.add(__ga0)
    };
    __data_logger().warning(&format!("data_paths: 旧保存先 {} にデータが残っていますが、正規保存先 {} が存在するため無視します (stray は正規ファイルが無い場合の初回移行にだけ使います)。旧ファイルは退避・削除できます", stray, canonical));
}

pub fn fill_merge(canonical: &Value, stray: &Value) -> Value {
    if (!(canonical.is_object()) || !(stray.is_object())) {
        return (stray).clone();
    }
    let mut merged: Value = serde_json::to_value(&(canonical)).unwrap_or(serde_json::Value::Null);
    for (key, stray_value) in stray.as_object().unwrap().iter() {
        let mut canonical_value = (__get(&merged, key)).clone();
        if ((canonical_value.is_object()) && (stray_value.is_object())) {
            let mut inner =
                serde_json::to_value(&(canonical_value)).unwrap_or(serde_json::Value::Null);
            {
                let __src = (stray_value).clone();
                if let Some(__o) = __src.as_object() {
                    for (__k, __v) in __o {
                        (inner)
                            .as_object_mut()
                            .unwrap()
                            .insert(__k.clone(), __v.clone());
                    }
                }
            };
            merged[key] = serde_json::to_value(&(inner)).unwrap();
        } else {
            merged[key] = serde_json::to_value(&(stray_value)).unwrap();
        }
    }
    merged
}

pub fn load_migrated(path: &PathBuf, stray: &PathBuf, fill: bool) -> Option<Value> {
    let mut canonical_raw = read_json(path);
    if canonical_raw.is_some() {
        if (std::path::PathBuf::from(stray) != std::path::PathBuf::from(path)
            && read_json(stray).is_some())
        {
            note_stray_ignored(stray, Some((path).clone()));
        }
        return Some(canonical_raw.clone().unwrap());
    }
    if std::path::PathBuf::from(stray) != std::path::PathBuf::from(path) {
        return read_json(stray);
    }
    {
        None
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _REPO_ROOT = repo_root();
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
