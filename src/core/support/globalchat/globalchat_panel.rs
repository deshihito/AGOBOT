//! グローバルチャット（サーバーをまたぐ中継）の /support 設定パネル。
//!
//! 中継そのものは core/support/globalchat/cog.py の GlobalChatCog が担い、
//! 登録は同 cog の保存先（global_channels.json の active_channels）を
//! そのまま使う。荒らし対策の設定は core/support/globalchat_moderation
//! （guild_settings の "globalchat" セクション）で、保存形式は変えない。
//! 旧 /setup ウィザード廃止で導線が消えていた登録/解除と荒らし対策を、
//! /support のアクション「グローバルチャット」として復活させたもの。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:11:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:13:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:15:0)

// UNIMPLEMENTED: import core.support.embeds (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:17:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:18:0)

// UNIMPLEMENTED: import core.support.common (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:19:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:20:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:21:0)

// UNIMPLEMENTED: import core.support.globalchat (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:22:0)

// UNIMPLEMENTED: import core.support.server_setup.cog (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:23:0)

const GLOBALCHAT_BOT_PERMISSIONS: (&str, &str, &str) =
    ("view_channel", "manage_webhooks", "add_reactions");

const _PERMISSION_LABELS: &[(&str, &str)] = &[
    ("view_channel", "チャンネルを見る"),
    ("manage_webhooks", "ウェブフックの管理"),
    ("add_reactions", "リアクションの追加"),
];

// UNIMPLEMENTED: function globalchat_cog: parameter `bot` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:36:0)

// UNIMPLEMENTED: function guild_globalchat_channel_ids: parameter `guild` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:44:0)

// UNIMPLEMENTED: function set_globalchat_connection: parameter `cog` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:51:0)

// UNIMPLEMENTED: function missing_bot_permissions: parameter `channel` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:60:0)

// UNIMPLEMENTED: class GlobalChatModerationModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:71:0)

// UNIMPLEMENTED: class GlobalChatSettingsView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:112:0)

struct GlobalChatSupportMixin {}

impl GlobalChatSupportMixin {
    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:210:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_panel.py:219:4)
}

fn main() {
    let mut logger = logging::getLogger("cogs.support");
}
