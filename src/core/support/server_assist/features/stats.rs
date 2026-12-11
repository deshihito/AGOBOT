//! Server stat voice-channel counters.

use std::collections::HashMap;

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

// import asyncio (mapped)

// import logging (mapped)

// import time (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/stats.py:9:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): as_int, get_settings, update_settings (core/support/server_assist/features/stats.py:11:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/stats.py:12:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, channel_permission_check, required_field (core/support/server_assist/features/stats.py:13:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.stats"))
}

pub const KEY: &str = "stats";

pub const INTERVAL_SECONDS: i64 = 600;

pub const MIN_RENAME_INTERVAL_SECONDS: i64 = 600;

pub const EDIT_TIMEOUT_SECONDS: i64 = 20;

pub const RATE_LIMIT_BLOCK_SECONDS: i64 = 3600;

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/stats.py:40:0)

// UNIMPLEMENTED: function `_counts` has unannotated parameter(s): guild (core/support/server_assist/features/stats.py:52:0)

// UNIMPLEMENTED: function `_as_epoch` has unannotated parameter(s): value (core/support/server_assist/features/stats.py:66:0)

pub fn _last_renames_by_channel(guild_id: i64) -> HashMap<i64, f64> {
    let mut raw = get_settings(guild_id, KEY);
    let mut stored = raw.get("last_rename_channels");
    let mut result: HashMap<i64, f64> = HashMap::new();
    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
        for (raw_id, raw_ts) in stored.iter() {
            // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/support/server_assist/features/stats.py:83:12)
            let mut epoch = _as_epoch(raw_ts);
            if epoch > 0.0 {
                result.insert(channel_id, epoch);
            }
        }
    }
    result
}

pub async fn _record_renames(guild_id: i64, renames: HashMap<i64, f64>, now: f64) {
    let mut pruned = renames
        .iter()
        .map(|(__k, __v)| (__k.clone(), __v.clone()))
        .collect::<Vec<_>>()
        .iter()
        .filter_map(|__comp_item| {
            let (channel_id, ts) = __comp_item.clone();
            if ts > now - 86400.0 {
                Some((format!("{}", channel_id), ts))
            } else {
                None
            }
        })
        .collect::<std::collections::HashMap<_, _>>();
    // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/support/server_assist/features/stats.py:100:4)
}

// UNIMPLEMENTED: function `update_stats` has unannotated parameter(s): guild, current (core/support/server_assist/features/stats.py:106:0)

// UNIMPLEMENTED: function `_runner` has unannotated parameter(s): cog (core/support/server_assist/features/stats.py:153:0)

// UNIMPLEMENTED: function `start_tasks` has unannotated parameter(s): cog (core/support/server_assist/features/stats.py:163:0)

// UNIMPLEMENTED: class StatsRefreshButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/stats.py:168:0)

// UNIMPLEMENTED: class StatsSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/stats.py:188:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/stats.py:218:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY,
        "サーバースタッツ",
        "メンバー数・オンライン数・ブースト数をVC名に反映します。",
        90,
        "core.support.server_assist.features.stats".to_string(),
    );
}
