//! Bot が参加しているサーバーの一覧（Web ダッシュボードの導入判定用）。
//!
//! core/support/storage.py（自前API の bot_kv、namespace "guild_registry"）に、サーバーごとに
//! ``{"name": ..., "member_count": ..., "icon": ..., "updated_at": ...}`` を保存する。
//! Web ダッシュボードはこの一覧を「Bot が導入されているサーバー」の正として読む
//! （設定の有無では判定できないため）。
//!
//! 加えて、ダッシュボードのチャンネル/ロール選択UIのために、サーバー構造の
//! スナップショット（channels / roles / bots / bot: ID・名前・種別・並び順のみ。
//! メッセージ内容や一般メンバーの個人情報は載せない）も同じ値に含める。
//!
//! 起動時（on_ready）に全件を書き直し、参加・退出のたびに 1 件だけ更新する。
//! 構造の定期更新は公開ランキング Cog の1時間ループが sync_all を兼ねる。
//! 書き込みはすべて background（失敗しても Bot の動作は止めない。次回起動時に直る）。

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

// import datetime (mapped)

// import logging (mapped)

// typing import (Any, Optional) (erased)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/support/guild_registry.py:22:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.guild_registry"))
}

pub const NAMESPACE: &str = "guild_registry";

pub const HISTORY_NAMESPACE: &str = "guild_history";

pub fn _now_iso() -> String {
    datetime.datetime.now(datetime.timezone.utc).isoformat()
}

// UNIMPLEMENTED: function `count_recent_joins` has unannotated parameter(s): events, now (core/support/guild_registry.py:34:0)

// UNIMPLEMENTED: function `_structure` has unannotated parameter(s): guild (core/support/guild_registry.py:57:0)

// UNIMPLEMENTED: function `_guild_value` has unannotated parameter(s): guild (core/support/guild_registry.py:115:0)

#[derive(Debug)]
pub struct GuildRegistry {
    pub kv: Option<Value>,
    pub history_kv: Option<Value>,
}
impl GuildRegistry {
    pub fn new(kv: Option<KVStore>, history_kv: Option<KVStore>) -> Self {
        let mut __this = Self {
            kv: None,
            history_kv: None,
        };
        __this.kv = Some(serde_json::json!((kv).is_some() || KVStore(NAMESPACE)));
        __this.history_kv = Some(serde_json::json!(
            (history_kv).is_some() || KVStore(HISTORY_NAMESPACE)
        ));
        __this
    }
    pub async fn record<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `record` has unannotated parameter `guild`")
    }
    pub async fn record_event<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `record_event` has unannotated parameter `guild`")
    }
    pub async fn load_history(&mut self) {
        todo!("UNIMPLEMENTED: method `load_history` return type annotation has no Rust equivalent")
    }
    pub async fn remove(&mut self, guild_id: i64) {
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/support/guild_registry.py:170:8)
    }
    pub async fn sync_all<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `sync_all` has unannotated parameter `guilds`")
    }
}

pub fn __global__registry() -> &'static std::sync::Mutex<Option<GuildRegistry>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<GuildRegistry>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn get_registry() -> GuildRegistry {
    if __global__registry().lock().unwrap().clone().is_none() {
        *__global__registry().lock().unwrap() = Some(GuildRegistry::new(None, None));
    }
    __global__registry().lock().unwrap().clone().unwrap()
}

pub fn set_registry(registry: Option<GuildRegistry>) {
    *__global__registry().lock().unwrap() = registry;
}

fn main() {}
