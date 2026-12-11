//! 小さなキー・バリューの保存先（自前API のテーブル ``bot_kv``、使えなければローカルの JSON ファイル）。
//!
//! ラズパイは git から自動で更新されるため、ローカルのファイルは消えることがある。そこで本命は 自前API に置き、
//! 自前API が未設定・テーブルがまだ無い・通信エラーのときはローカルの JSON ファイルに切り替える（落ちない）。
//! ローカルのファイルには常に同じ内容を書いておく（自前API が一時的に使えないときの控え）。
//!
//! まだ 自前API に送れていない変更は、同じファイルの ``__pending__`` に残す。起動時に読み直しても
//! 未送信の値を古いリモート値で上書きせず、再接続後に送り直す。同じキーへの set / delete は 1 本の順序で送るので、
//! 遅い古い保存が新しい保存や削除を打ち消すことはない。
//!
//! テーブルは docs/sql/bot_kv.sql で作る。
//!
//!     store = KVStore("muted")
//!     data = await store.load_all()        # {key: value}
//!     await store.set("123", {"a": 1})
//!     await store.delete("123")

fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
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

// import datetime (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import tempfile (mapped)

// import threading (mapped)

// UNIMPLEMENTED: import `weakref` has no Rust mapping (core/support/storage.py:27:0)

// typing import (Any, Callable) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.storage"))
}

pub const TABLE: &str = "bot_kv";

pub const DEFAULT_PATH: &str = "bot_kv.json";

pub const REMOTE_TIMEOUT: f64 = 10.0;

pub const PAGE_SIZE: i64 = 1000;

pub const RETRY_DELAY: f64 = 5.0;

pub const MAX_RETRY_DELAY: f64 = 60.0;

pub const FLUSH_TIMEOUT: f64 = 5.0;

pub const PENDING_SECTION: &str = "__pending__";

// UNIMPLEMENTED: function _lock_for: return type annotation has no Rust equivalent in v1 (core/support/storage.py:46:0)

// UNIMPLEMENTED: function `_value_matches` has unannotated parameter(s): value, match (core/support/storage.py:50:0)

pub fn is_missing_table(error: Exception) -> bool {
    let mut text = format!(
        "{} {} {}",
        __str_of(&getattr(error, "code", "")),
        __str_of(&getattr(error, "message", "")),
        error
    );
    (
        "TABLE_NOT_FOUND",
        "TABLE_NOT_ALLOWED",
        "PGRST205",
        "42P01",
        "does not exist",
        "Could not find the table",
    )
        .into_iter()
        .any(|s| text.contains(&*s))
}

// UNIMPLEMENTED: class KVStore: field `client` has no usable type annotation (from the __init__ parameter) (core/support/storage.py:71:0)

pub async fn flush_all(timeout: f64) -> bool {
    let mut stores = _instances
        .into_iter()
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|store| store._pending)
        .map(|store| store)
        .collect::<Vec<_>>();
    if !(stores) {
        return true;
    }
    let mut results = (todo!("UNIMPLEMENTED: `asyncio.gather()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    results.into_iter().all(|result| *result == true)
}

pub fn main() {
    let mut _MISSING = object();
    // UNIMPLEMENTED: annotated assignment `_file_locks` has an unsupported type annotation (core/support/storage.py:42:0)
    // UNIMPLEMENTED: annotated assignment `_instances` has an unsupported type annotation (core/support/storage.py:43:0)
}
