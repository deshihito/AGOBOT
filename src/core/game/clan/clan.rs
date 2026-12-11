//! チーム／クラン基盤の単一の置き場。
//!
//! 範囲:
//! - クランの作成（作成コストあり、名前の重複チェック）、参加・脱退・
//!   解散（解散はリーダーのみ）。所属は1人1クランまで
//! - 貢献ポイント: 所属中の経済活動（採掘・合成・ガチャ）で貯まる、
//!   コインとは別の換金不可ポイント。クラン内ランキングの元になる
//! - クランレベル（次期仕様 S2）: レベルは累計貢献ポイント（脱退・解散で
//!   減らない単調増加の累計）から導出し、定員拡張と実績表示を解放する
//! - 原典チーム機能の残り（次期仕様 S6-5）: 招待コード参加、改名、
//!   追放／脱退の再参加クールダウン、クランボーナス（日次・宝箱）
//!
//! 入れないもの: 国庫との接続、クラン対抗戦、共有倉庫、月次1位チーム
//! への専用ロール付与（設計のみ）。WORLD BOX の国（ユニオン）とは混ぜない。
//!
//! 保存は data/clans.json（環境変数 CLAN_DATA_PATH で変更可）に
//! メモリ主体＋バッチフラッシュ＋原子差し替え。コインの支払いは
//! cogs/clan.py が wallet の CAS 経路で行う。

use std::path::PathBuf;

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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
struct __XlateLock {
    state: std::sync::Mutex<bool>,
    cv: std::sync::Condvar,
}
impl __XlateLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new(false),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let mut g = self.state.lock().unwrap();
        while *g {
            g = self.cv.wait(g).unwrap();
        }
        *g = true;
        true
    }
    fn release(&self) {
        let mut g = self.state.lock().unwrap();
        if !*g {
            __xlate_raise("RuntimeError", "release unlocked lock".to_string());
        }
        *g = false;
        self.cv.notify_one();
    }
    fn locked(&self) -> bool {
        *self.state.lock().unwrap()
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/game/clan/clan.py:23:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `secrets` has no Rust mapping (core/game/clan/clan.py:27:0)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `unicodedata` has no Rust mapping (core/game/clan/clan.py:30:0)

// import datetime (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: project import `core.general.items.items` has unresolved symbol(s): JST (core/game/clan/clan.py:35:0)

pub use crate::core::store_flush::DirtyFlushMixin;

pub const CREATE_COST: i64 = 10000;

pub const RENAME_COST: i64 = 1000;

pub const MAX_NAME_LENGTH: i64 = 20;

pub const HISTORY_REASON: &str = "clan_create";

pub const HISTORY_REASON_RENAME: &str = "clan_rename";

pub const POINTS_MINING: i64 = 5;

pub const POINTS_CRAFT: i64 = 5;

pub const POINTS_GACHA_PER_PULL: i64 = 1;

pub const ACTIVITIES: (&str, &str, &str) = ("mining", "craft", "gacha");

pub fn __data_LEVEL_TABLE() -> &'static Vec<(i64, i64, i64)> {
    static DATA: std::sync::OnceLock<Vec<(i64, i64, i64)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            (1, 0, 10),
            (2, 500, 15),
            (3, 2000, 20),
            (4, 5000, 30),
            (5, 12000, 50),
        )
    })
}

pub const STATS_LEVEL: i64 = 3;

pub const KICK_COOLDOWN_DAYS: i64 = 3;

pub const LEAVE_COOLDOWN_DAYS: i64 = 5;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub fn level_for(points: i64) -> i64 {
    points = (points as i64);
    let mut level = (__xlate_index(&__data_LEVEL_TABLE(), 0 as i64)).0;
    for (lv, required, _cap) in __data_LEVEL_TABLE() {
        if points >= required {
            level = lv;
        }
    }
    level
}

pub fn member_cap_for(points: i64) -> i64 {
    let mut level = level_for(points);
    for (lv, _required, cap) in __data_LEVEL_TABLE() {
        if lv == level {
            return cap;
        }
    }
    (__xlate_index(&__data_LEVEL_TABLE(), 0 as i64)).2
}

pub fn next_level_requirement(points: i64) -> Option<i64> {
    let mut level = level_for(points);
    for (lv, required, _cap) in __data_LEVEL_TABLE() {
        if lv == level + 1 {
            return Some(required);
        }
    }
    None
}

pub fn _new_invite_code(clan_id: String) -> String {
    format!("{}-{}", clan_id, secrets.token_hex(3).upper())
}

// UNIMPLEMENTED: class ClanError: inheritance from Exception is not supported in v1 (core/game/clan/clan.py:118:0)

pub fn normalize_name(name: String) -> String {
    let mut normalized = unicodedata
        .normalize("NFKC", format!("{}", name))
        .strip()
        .casefold();
    normalized.split().join(" ")
}

// UNIMPLEMENTED: function _empty_state: return type annotation has no Rust equivalent in v1 (core/game/clan/clan.py:128:0)

// UNIMPLEMENTED: function `_clean_stats` has unannotated parameter(s): raw (core/game/clan/clan.py:133:0)

// UNIMPLEMENTED: function `_clean_state` has unannotated parameter(s): raw (core/game/clan/clan.py:143:0)

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from(std::env::var(&"CLAN_DATA_PATH").ok() || _DEFAULT_PATH)
}

// UNIMPLEMENTED: class ClanStore: inheritance from DirtyFlushMixin is not supported in v1 (core/game/clan/clan.py:212:0)

pub fn shared_store() -> ClanStore {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/game/clan/clan.py:576:4)
    if _shared_store.is_none() {
        // UNIMPLEMENTED: `with` context manager is unsupported (core/game/clan/clan.py:578:8)
    }
    _shared_store
}

pub fn award_points(user_id: String, points: i64, activity: Option<String>) {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                if (points != 0) {
                    shared_store().add_points(format!("{}", user_id), (points as i64), activity);
                }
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
                            || -> Option<()> {
                                logger.exception("clan: 貢献ポイントの加算に失敗 user=%s", user_id);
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
            return;
        }
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.game.clan.clan");
        let mut _DEFAULT_PATH = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .join("data")
            .join("clans.json");
        let mut _shared_store: Option<ClanStore> = ();
        let mut _shared_lock = __XlateLock::new();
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
