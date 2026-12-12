//! アクションの利用履歴（ユーザ個人単位の「よく使う／最近使った」）。
//!
//! 集計範囲はギルド×ユーザの個人単位のみで、サーバー全体の人気集計はしない
//! （仕様書 D-2 の決定）。保存先は guild_settings ストアの新規セクション
//! ``action_usage`` で、ユーザごとに ``{"recent": [...], "counts": {...}}`` を持つ。
//!
//! - recent: 新しい順・重複なし・最大 ``MAX_RECENT`` 件の action id
//! - counts: レジストリ登録済み action id だけの利用回数。フットプリントは
//!   小さいため保持期間は設けない
//!
//! 記録が失敗しても呼び出し側（dispatch）を壊さないことが前提なので、
//! ``record`` 側のエラーは呼び出し側で握る想定だが、このモジュール自体も
//! 不正な action id を黙って捨てるなど防御的に作る。

use std::collections::HashSet;

use serde_json::Value;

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

// import copy (mapped)

// import logging (mapped)

// typing import (Any, Iterable) (erased)

// project import `core.general` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.action_usage"))
}

pub const SECTION: &str = "action_usage";

pub const MAX_RECENT: i64 = 10;

// UNIMPLEMENTED: function `_all` has unannotated parameter(s): store (core/general/action_usage.py:30:0)

// UNIMPLEMENTED: function `_for_user` has unannotated parameter(s): store (core/general/action_usage.py:35:0)

// UNIMPLEMENTED: function `record` has unannotated parameter(s): store (core/general/action_usage.py:48:0)

// UNIMPLEMENTED: function `recent_for` has unannotated parameter(s): store (core/general/action_usage.py:67:0)

// UNIMPLEMENTED: function `frequent_for` has unannotated parameter(s): store (core/general/action_usage.py:72:0)

// UNIMPLEMENTED: function `history_panel_specs` has unannotated parameter(s): store (core/general/action_usage.py:78:0)

pub async fn record_safely(
    guild_id: Option<i64>,
    user_id: Option<i64>,
    action_id: String,
    mut store: &Value,
) {
    // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/general/action_usage.py:125:4)
}

pub fn __global__background_tasks() -> &'static std::sync::Mutex<HashSet<Task>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashSet<Task>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()))
}

pub fn record_safely_in_background(
    guild_id: Option<i64>,
    user_id: Option<i64>,
    action_id: String,
    store: &Value,
) -> Option<Task> {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (loop) escape into enclosing scope (core/general/action_usage.py:157:4)
    let mut task = r#loop.create_task(record_safely(guild_id, user_id, action_id, store));
    {
        let __ga0 = task;
        let mut __g = __global__background_tasks().lock().unwrap();
        __g.add(__ga0)
    };
    task.add_done_callback(__global__background_tasks().lock().unwrap().clone().discard);
    task
}

fn main() {}
