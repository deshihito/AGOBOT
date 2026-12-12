//! グローバルチャット（サーバーをまたぐ中継）の /support 設定パネル。
//!
//! 中継そのものは core/support/globalchat/cog.py の GlobalChatCog が担い、
//! 登録は同 cog の保存先（global_channels.json の active_channels）を
//! そのまま使う。荒らし対策の設定は core/support/globalchat_moderation
//! （guild_settings の "globalchat" セクション）で、保存形式は変えない。
//! 旧 /setup ウィザード廃止で導線が消えていた登録/解除と荒らし対策を、
//! /support のアクション「グローバルチャット」として復活させたもの。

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/globalchat/globalchat_panel.py:15:0)

pub use crate::core::support::embeds::we;

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::SUCCESS;

// UNIMPLEMENTED: project import `core.support.common` has unresolved symbol(s): can_manage_guild (core/support/globalchat/globalchat_panel.py:19:0)

pub use crate::core::support::messages::MANAGE_GUILD_REQUIRED;

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2 (core/support/globalchat/globalchat_panel.py:21:0)

// project import `core.support.globalchat` resolved via crate::

// UNIMPLEMENTED: project import `core.support.server_setup.cog` has unresolved symbol(s): channel_list_text (core/support/globalchat/globalchat_panel.py:23:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.support")))
}

pub const GLOBALCHAT_BOT_PERMISSIONS: (&str, &str, &str) =
    ("view_channel", "manage_webhooks", "add_reactions");

pub const _PERMISSION_LABELS: &[(&str, &str)] = &[
    ("view_channel", "チャンネルを見る"),
    ("manage_webhooks", "ウェブフックの管理"),
    ("add_reactions", "リアクションの追加"),
];

// UNIMPLEMENTED: function `globalchat_cog` has unannotated parameter(s): bot (core/support/globalchat/globalchat_panel.py:36:0)

// UNIMPLEMENTED: function `guild_globalchat_channel_ids` has unannotated parameter(s): guild, cog (core/support/globalchat/globalchat_panel.py:44:0)

// UNIMPLEMENTED: function `set_globalchat_connection` has unannotated parameter(s): cog (core/support/globalchat/globalchat_panel.py:51:0)

// UNIMPLEMENTED: function `missing_bot_permissions` has unannotated parameter(s): channel (core/support/globalchat/globalchat_panel.py:60:0)

// UNIMPLEMENTED: class GlobalChatModerationModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/globalchat/globalchat_panel.py:71:0)

// UNIMPLEMENTED: class GlobalChatSettingsView: inheritance from discord.ui.View is not supported in v1 (core/support/globalchat/globalchat_panel.py:112:0)

#[derive(Clone)]
pub struct GlobalChatSupportMixin {}
impl GlobalChatSupportMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: function `show_globalchat_settings` has unannotated parameter(s): interaction (core/support/globalchat/globalchat_panel.py:210:4)
    // UNIMPLEMENTED: function `show_globalchat_moderation` has unannotated parameter(s): interaction (core/support/globalchat/globalchat_panel.py:219:4)
}

fn main() {}
