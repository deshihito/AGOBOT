//! 新規ユーザーのスターター（初期体験の階段）の単一の置き場。
//!
//! 新規ユーザーの初期残高は 10 AGO しかないのに、経済コンテンツの
//! 価格帯は数百〜数千 AGO から始まるため、入口で詰みやすかった。
//! マネーパネルに「スターターを受け取る」を1回だけ出し、受け取ると
//! スターター一式が付与される。受け取り済みは二度と表示しない。
//!
//! このモジュールは受け取り状態の永続化だけを持ち、実際のコイン・
//! アイテム付与は cogs/money_panel.py が wallet / items の経路で行う。
//! 保存は core/prison.py と同じ流儀（data/starter.json、環境変数
//! STARTER_DATA_PATH で変更可、バッチフラッシュ＋原子差し替え）。

use std::path::PathBuf;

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
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/general/money_panel/starter.py:16:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import threading (mapped)

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: project import `core.general.items.items` has unresolved symbol(s): JST (core/general/money_panel/starter.py:26:0)

pub use crate::core::store_flush::DirtyFlushMixin;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.money_panel.starter"))
}

pub const STARTER_COINS: i64 = 3000;

pub const STARTER_SCRAPS: i64 = 3;

pub const STARTER_SCRAP_ITEM: &str = "scrap";

pub const GUIDE_BALANCE_THRESHOLD: i64 = 1000;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

// UNIMPLEMENTED: function _empty_state: return type annotation has no Rust equivalent in v1 (core/general/money_panel/starter.py:46:0)

// UNIMPLEMENTED: function `_clean_state` has unannotated parameter(s): raw (core/general/money_panel/starter.py:50:0)

pub fn __data__DEFAULT_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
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
            .join("starter.json")
    })
}

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"STARTER_DATA_PATH").ok()).clone();
        if __v.is_some() {
            __v
        } else {
            __data__DEFAULT_PATH()
        }
    })
}

// UNIMPLEMENTED: class StarterStore: inheritance from DirtyFlushMixin is not supported in v1 (core/general/money_panel/starter.py:69:0)

fn main() {}
