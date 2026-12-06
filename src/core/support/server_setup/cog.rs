//! サーバーに入ったときのあいさつと、旧管理者向け初期設定画面の表示部品。
//!
//! Slash の /setup コマンド登録は廃止済み。
//!   1. 認証: 付けるロール・自己紹介チャンネル・フォームの有効/無効（cogs/auth.py が使う）
//!   2. グローバルチャット: このチャンネルをつなぐ / 外す（cogs/globalchat.py の保存先をそのまま使う）
//!   3. ミュート管理ロール: muted.py が設定を保存できる場合だけ表示する
//!   4. まとめ: 設定内容と、機能ごとに Bot に足りない権限
//! 設定は core/support/guild_settings.py（Supabase の bot_kv。使えないときはローカルの JSON）に保存する。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:10:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:12:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:13:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:14:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:16:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:17:0)

// UNIMPLEMENTED: import core.channel_safety (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:19:0)

// UNIMPLEMENTED: import core.help.help.command_catalog (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:20:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:21:0)

// UNIMPLEMENTED: import core.support.guild_settings (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:22:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:23:0)

// UNIMPLEMENTED: import core.support.localization (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:24:0)

// UNIMPLEMENTED: import core.support.panel_recovery.cog (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:25:0)

const EMBED_COLOR: i64 = 5793266;

const FIELD_VALUE_LIMIT: i64 = 1024;

// UNIMPLEMENTED: function channel_list_text: parameter `channel_ids` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:35:0)

// UNIMPLEMENTED: function can_post: parameter `channel` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:61:0)

// UNIMPLEMENTED: function pick_welcome_channel: parameter `guild` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:71:0)

// UNIMPLEMENTED: function can_post_v2: parameter `channel` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:83:0)

// UNIMPLEMENTED: function pick_welcome_channel_v2: parameter `guild` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:93:0)

const ONBOARDING_SECTION: &str = "onboarding";

const WELCOME_VERSION: i64 = 2;

const SITE_URL: &str = "https://agobot.app";

const SUPPORT_SERVER_URL: &str = "https://discord.gg/dCAQzJUaa9";

const _WELCOME_PANELS: &[(&str, (&str, &str))] = &[
    ("game", ("game", "/game")),
    ("music", ("vc", "/vc")),
    ("help", ("help", "/help")),
    ("support", ("support", "/support")),
];

// UNIMPLEMENTED: function welcome_stats: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:125:0)

// UNIMPLEMENTED: function _welcome_texts: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:145:0)

// UNIMPLEMENTED: function _app_emoji: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:186:0)

// UNIMPLEMENTED: class WelcomeView: inheritance from discord.ui.LayoutView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:193:0)

// UNIMPLEMENTED: function build_welcome_view: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:273:0)

// UNIMPLEMENTED: function _welcomed_recently: parameter `onboarding` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:277:0)

// UNIMPLEMENTED: function _missing: parameter `perms` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:292:0)

// UNIMPLEMENTED: function _channel_missing: parameter `channel` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:296:0)

// UNIMPLEMENTED: function check_permissions: parameter `guild` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:305:0)

// UNIMPLEMENTED: function format_permission_report: parameter `results` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:366:0)

// UNIMPLEMENTED: function check_onboarding_permissions: parameter `guild` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:383:0)

// UNIMPLEMENTED: function has_missing_permissions: parameter `results` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:412:0)

// UNIMPLEMENTED: function format_onboarding_report: parameter `results` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:416:0)

// UNIMPLEMENTED: class ServerSetup: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:421:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut WELCOME_RESEND_GUARD = timedelta();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_setup/cog.py:604:0)
}
