//! Resident shiritori: in a designated channel, every kana message is a move.
//!
//! Unlike the session-based /game shiritori, there is no lobby or turn order:
//! the bot silently tracks the chain behind ordinary conversation and only
//! posts when the chain breaks.  Word judgement reuses the session game's
//! pure helpers (``core.game.shiritori.cog``).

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

// import logging (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/shiritori_resident.py:13:0)

pub use crate::core::game::shiritori::cog::is_kana_word;
pub use crate::core::game::shiritori::cog::normalize;
// UNIMPLEMENTED: project import `core.game.shiritori.cog` has unresolved symbol(s): check_answer (core/support/server_assist/features/shiritori_resident.py:15:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2, edit_panel_v2 (core/support/server_assist/features/shiritori_resident.py:16:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): get_settings, update_settings (core/support/server_assist/features/shiritori_resident.py:17:0)

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): cached_display_name (core/support/server_assist/features/shiritori_resident.py:18:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView (core/support/server_assist/features/shiritori_resident.py:19:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/shiritori_resident.py:20:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __XlateLogger::new("core.support.server_assist.features.shiritori_resident")
    })
}

pub const KEY: &str = "shiritori_resident";

pub const MAX_CHANNELS: i64 = 5;

// UNIMPLEMENTED: function _empty_state: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/shiritori_resident.py:37:0)

// UNIMPLEMENTED: function `_normalize_state` has unannotated parameter(s): raw (core/support/server_assist/features/shiritori_resident.py:48:0)

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/shiritori_resident.py:70:0)

// UNIMPLEMENTED: function `_serialize` has unannotated parameter(s): channels (core/support/server_assist/features/shiritori_resident.py:86:0)

// UNIMPLEMENTED: function `_save_channels` has unannotated parameter(s): channels (core/support/server_assist/features/shiritori_resident.py:90:0)

// UNIMPLEMENTED: function `apply_word` has unannotated parameter(s): state, word, user_id (core/support/server_assist/features/shiritori_resident.py:94:0)

// UNIMPLEMENTED: function `_count_player` has unannotated parameter(s): state, user_id (core/support/server_assist/features/shiritori_resident.py:134:0)

// UNIMPLEMENTED: function `on_message` has unannotated parameter(s): cog, message (core/support/server_assist/features/shiritori_resident.py:139:0)

// UNIMPLEMENTED: class ShiritoriChannelSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (core/support/server_assist/features/shiritori_resident.py:172:0)

// UNIMPLEMENTED: class ShiritoriRegisterButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/shiritori_resident.py:194:0)

// UNIMPLEMENTED: class ShiritoriResetButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/shiritori_resident.py:222:0)

// UNIMPLEMENTED: class ShiritoriResidentSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/shiritori_resident.py:245:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/shiritori_resident.py:294:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY,
        "常駐しりとり",
        "指定チャンネルの発言がそのまましりとりの手になる常駐モードです。",
        145,
        "core.support.server_assist.features.shiritori_resident".to_string(),
    );
}
