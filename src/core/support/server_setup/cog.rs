//! サーバーに入ったときのあいさつと、旧管理者向け初期設定画面の表示部品。
//!
//! Slash の /setup コマンド登録は廃止済み。
//!   1. 認証: 付けるロール・自己紹介チャンネル・フォームの有効/無効（cogs/auth.py が使う）
//!   2. グローバルチャット: このチャンネルをつなぐ / 外す（cogs/globalchat.py の保存先をそのまま使う）
//!   3. ミュート管理ロール: muted.py が設定を保存できる場合だけ表示する
//!   4. まとめ: 設定内容と、機能ごとに Bot に足りない権限
//! 設定は core/support/guild_settings.py（Supabase の bot_kv。使えないときはローカルの JSON）に保存する。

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

// from __future__ import annotations (compile-time only)

// import logging (mapped)

// import datetime (mapped)

// typing import (Optional) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_setup/cog.py:16:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/support/server_setup/cog.py:17:0)

// UNIMPLEMENTED: project import `core.channel_safety` has unresolved symbol(s): is_hidden_channel (core/support/server_setup/cog.py:19:0)

pub use crate::core::help::help::command_catalog::permission_label;

pub use crate::core::support::emojis::BOOK;
pub use crate::core::support::emojis::COIN;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::GAME;
pub use crate::core::support::emojis::GEAR;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::SUCCESS;

pub use crate::core::support::guild_settings::get_store;

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2 (core/support/server_setup/cog.py:23:0)

// project import `core.support.localization` resolved via crate::

// UNIMPLEMENTED: project import `core.support.panel_recovery.cog` has unresolved symbol(s): build_panel (core/support/server_setup/cog.py:25:0)

pub const EMBED_COLOR: i64 = 5793266;

pub const FIELD_VALUE_LIMIT: i64 = 1024;

// UNIMPLEMENTED: function `channel_list_text` has unannotated parameter(s): channel_ids (core/support/server_setup/cog.py:35:0)

// UNIMPLEMENTED: function `can_post` has unannotated parameter(s): channel, me (core/support/server_setup/cog.py:61:0)

// UNIMPLEMENTED: function `pick_welcome_channel` has unannotated parameter(s): guild (core/support/server_setup/cog.py:71:0)

// UNIMPLEMENTED: function `can_post_v2` has unannotated parameter(s): channel, me (core/support/server_setup/cog.py:83:0)

// UNIMPLEMENTED: function `pick_welcome_channel_v2` has unannotated parameter(s): guild (core/support/server_setup/cog.py:93:0)

pub const ONBOARDING_SECTION: &str = "onboarding";

pub const WELCOME_VERSION: i64 = 2;

pub const SITE_URL: &str = "https://agobot.app";

pub const SUPPORT_SERVER_URL: &str = "https://discord.gg/dCAQzJUaa9";

pub const _WELCOME_PANELS: &[(&str, (&str, &str))] = &[
    ("game", ("game", "/game")),
    ("music", ("vc", "/vc")),
    ("help", ("help", "/help")),
    ("support", ("support", "/support")),
];

// UNIMPLEMENTED: function welcome_stats: return type annotation has no Rust equivalent in v1 (core/support/server_setup/cog.py:125:0)

// UNIMPLEMENTED: function _welcome_texts: return type annotation has no Rust equivalent in v1 (core/support/server_setup/cog.py:145:0)

// UNIMPLEMENTED: return type of `_app_emoji` cannot be determined uniquely from its return statements (core/support/server_setup/cog.py:186:0)

// UNIMPLEMENTED: class WelcomeView: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/server_setup/cog.py:193:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/server_setup/cog.py:273:0)

// UNIMPLEMENTED: function `_welcomed_recently` has unannotated parameter(s): onboarding, now (core/support/server_setup/cog.py:277:0)

// UNIMPLEMENTED: function `_missing` has unannotated parameter(s): perms, names (core/support/server_setup/cog.py:292:0)

// UNIMPLEMENTED: function `_channel_missing` has unannotated parameter(s): channel, me, names (core/support/server_setup/cog.py:296:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/server_setup/cog.py:305:0)

// UNIMPLEMENTED: function `format_permission_report` has unannotated parameter(s): results (core/support/server_setup/cog.py:366:0)

// UNIMPLEMENTED: function `check_onboarding_permissions` has unannotated parameter(s): guild, channel (core/support/server_setup/cog.py:383:0)

// UNIMPLEMENTED: function `has_missing_permissions` has unannotated parameter(s): results (core/support/server_setup/cog.py:412:0)

// UNIMPLEMENTED: function `format_onboarding_report` has unannotated parameter(s): results (core/support/server_setup/cog.py:416:0)

// UNIMPLEMENTED: class ServerSetup: inheritance from commands.Cog is not supported in v1 (core/support/server_setup/cog.py:421:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/support/server_setup/cog.py:604:0)

pub fn main() {
    let mut logger = __XlateLogger::new("core.support.server_setup.cog");
    let mut WELCOME_RESEND_GUARD = timedelta();
}
