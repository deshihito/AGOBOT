//! コメントガチャのサーバー単位設定（/support「自動化」>「コメントガチャ」）。
//!
//! 従来は設定なしの常時オンだったが、サーバー管理者が制限できるよう
//! GuildSettings の ``commentgacha`` セクションに保存する。未設定の
//! サーバーは従来どおり（有効・クールダウン1秒・ブラックリストなし）。
//!
//! - enabled: サーバー全体のオン/オフ
//! - cooldown_seconds: 発動チャンネル単位のクールダウン（プリセットのみ）
//! - blocked_source_channel_ids: 掘り返し元にできないチャンネル（最大25）
//! - blocked_trigger_channel_ids: 発動自体を無視するチャンネル（最大25）
//!
//! 読み取りはフェイルオープン: 設定の読み込みに失敗しても通常動作を
//! 止めない（BOT fixer の guard と同じ方針）。

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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

// import logging (mapped)

// typing import (Any) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.commentgacha")))
}

pub const SECTION: &str = "commentgacha";

pub fn __data_COOLDOWN_PRESETS() -> &'static Vec<i64> {
    static DATA: std::sync::OnceLock<Vec<i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| (0, 1, 5, 10, 30, 60, 300))
}

pub const COOLDOWN_LABELS: &[(i64, &str)] = &[
    (0, "なし"),
    (1, "1秒"),
    (5, "5秒"),
    (10, "10秒"),
    (30, "30秒"),
    (60, "60秒"),
    (300, "5分"),
];

pub const DEFAULT_COOLDOWN_SECONDS: i64 = 1;

pub const MAX_BLOCKED_CHANNELS: i64 = 25;

pub fn _clean_channel_ids(value: &Value) -> Vec<i64> {
    let mut result: Vec<i64> = Vec::<i64>::new();
    if (value.is_array()) {
        for item in value.as_array().unwrap().clone() {
            if (item.is_boolean()) || !(item.is_boolean() || item.is_i64() || item.is_u64()) {
                continue;
            }
            if !result.contains(
                &({
                    let __v = &(item);
                    if let Some(__b) = __v.as_bool() {
                        __b as i64
                    } else {
                        __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                    }
                }),
            ) {
                result.push({
                    let __v = &(item);
                    if let Some(__b) = __v.as_bool() {
                        __b as i64
                    } else {
                        __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                    }
                });
            }
            if ((result).len() as i64) >= MAX_BLOCKED_CHANNELS {
                break;
            }
        }
    }
    result
}

pub fn normalize_settings(mut raw: &Value) -> Value {
    if !(raw.is_object()) {
        raw = serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut enabled = __get(&raw, "enabled");
    if !(enabled.is_boolean()) {
        enabled = true;
    }
    let mut cooldown = __get(&raw, "cooldown_seconds");
    if (cooldown.is_boolean()) || !__data_COOLDOWN_PRESETS().contains(&(cooldown)) {
        cooldown = DEFAULT_COOLDOWN_SECONDS;
    }
    serde_json::Value::Object(
        vec![
            (("enabled").to_string(), (enabled).clone()),
            (("cooldown_seconds").to_string(), (cooldown).clone()),
            (
                ("blocked_source_channel_ids").to_string(),
                serde_json::to_value(
                    &(_clean_channel_ids(__get(&raw, "blocked_source_channel_ids"))),
                )
                .unwrap(),
            ),
            (
                ("blocked_trigger_channel_ids").to_string(),
                serde_json::to_value(
                    &(_clean_channel_ids(__get(&raw, "blocked_trigger_channel_ids"))),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

// UNIMPLEMENTED: function `get_settings` has unannotated parameter(s): store (core/general/commentgacha/settings.py:79:0)

pub async fn fetch_settings(guild_id: i64) -> Value {
    // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/general/commentgacha/settings.py:86:4)
    unreachable!();
}

pub fn main() {
    let mut DEFAULTS: Value = serde_json::Value::Object(
        vec![
            (
                ("enabled").to_string(),
                serde_json::to_value(&(true)).unwrap(),
            ),
            (
                ("cooldown_seconds").to_string(),
                serde_json::to_value(&(DEFAULT_COOLDOWN_SECONDS)).unwrap(),
            ),
            (
                ("blocked_source_channel_ids").to_string(),
                serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
            ),
            (
                ("blocked_trigger_channel_ids").to_string(),
                serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
}
