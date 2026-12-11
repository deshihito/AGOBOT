//! 地震情報フィードの設定（guild_settings）と既読状態の保存。
//!
//! 設定は guild_settings の "earthquake" セクションに
//! {"enabled": bool, "channel_id": int, "min_scale": int} を持つ
//! （min_scale は震度×10 表記、既定は震度3=30）。未設定は OFF。
//!
//! 既読状態（どの地震をどの詳しさまで見て、投稿済みか）は Bot 全体で
//! 1つの JSON ファイル（data/earthquake_feed.json）に保存し、再起動を
//! またいでも同じ地震を二重投稿しない。投稿は稀なイベントなので、
//! 更新のたびに即時保存する（バッチフラッシュにはしない）。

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

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import threading (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// project import `core.support` resolved via crate::

// project import `core.support.earthquake` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.earthquake.store"))
}

pub const EARTHQUAKE_SECTION: &str = "earthquake";

pub const DEFAULT_MIN_SCALE: i64 = 30;

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from(
        (std::env::var(&"EARTHQUAKE_FEED_PATH").ok()).is_some() || _DEFAULT_PATH,
    )
}

// UNIMPLEMENTED: function `_support_int` has unannotated parameter(s): value (core/support/earthquake/store.py:38:0)

// UNIMPLEMENTED: function `get_earthquake_settings` has unannotated parameter(s): store, guild_id (core/support/earthquake/store.py:44:0)

// UNIMPLEMENTED: class PostedEvents: field `_path` has no usable type annotation (from the __init__ parameter) (core/support/earthquake/store.py:66:0)

pub fn main() {
    let mut _DEFAULT_PATH =
        crate::core::support::data_paths::data_path("earthquake_feed.json".to_string());
}
