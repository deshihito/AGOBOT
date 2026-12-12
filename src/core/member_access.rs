//! メンバーキャッシュ方針と、キャッシュに頼らないメンバー取得。
//!
//! メモリ方針（2026-11-12）:
//! - 起動時の全ギルド一括チャンク（chunk_guilds_at_startup）は行わない。
//!   チャンクすると全サーバーの全メンバーが起動直後に常駐し、Pi の
//!   メモリを圧迫する（実測で Bot プロセス約 1.3GB の主因候補）。
//! - その代わり、メンバー全件が本当に必要な機能は必要な瞬間に
//!   ``fetch_members`` で取得する（discord.py の fetch 系はキャッシュに
//!   残らないため、一時的な使用で済む）。
//! - member_cache_flags は既定（joined / voice）のままにする。
//!   joined を切ると GUILD_CREATE 由来や参加・更新イベントで得た
//!   メンバーまで落ち、プレゼンス更新の配信範囲（fujo status の
//!   PRESENCE 検知）も狭まるため、削減対象はチャンクに絞る。
//! - メッセージキャッシュは 500 件に絞る（編集・削除検知は直近分で足りる）。
//! - typing intent は on_typing を使う機能が無いため切る（受信量の削減）。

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

// import logging (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/member_access.py:23:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.member_access"))
}

pub const MAX_MESSAGES: i64 = 500;

pub const MAX_RATELIMIT_TIMEOUT_SECONDS: f64 = 30.0;

// UNIMPLEMENTED: function build_intents: return type annotation has no Rust equivalent in v1 (core/member_access.py:39:0)

pub fn bot_client_kwargs() -> Value {
    serde_json::Value::Object(
        vec![
            (
                ("intents").to_string(),
                serde_json::to_value(&(build_intents())).unwrap(),
            ),
            (
                ("chunk_guilds_at_startup").to_string(),
                serde_json::to_value(&(false)).unwrap(),
            ),
            (
                ("max_messages").to_string(),
                serde_json::to_value(&(MAX_MESSAGES)).unwrap(),
            ),
            (
                ("max_ratelimit_timeout").to_string(),
                serde_json::to_value(&(MAX_RATELIMIT_TIMEOUT_SECONDS)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

// UNIMPLEMENTED: function list_all_members: return type annotation has no Rust equivalent in v1 (core/member_access.py:57:0)

// UNIMPLEMENTED: return type of `get_or_fetch_member` cannot be determined uniquely from its return statements (core/member_access.py:79:0)

fn main() {}
