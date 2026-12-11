//! コメントガチャの /support 設定パネル。
//!
//! 設定の正は core/general/commentgacha/settings.py（GuildSettings の
//! ``commentgacha`` セクション）。ここは表示と保存だけを担う。
//! 判定（無効・ブラックリスト・クールダウン）は CommentGachaCog 側。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/support/commentgacha.py:10:0)

// project import `core.general.commentgacha` resolved via crate::

pub use crate::core::support::messages::MANAGE_GUILD_REQUIRED;
pub use crate::core::support::messages::SETTINGS_UPDATE_FAILED;

// UNIMPLEMENTED: function `_channel_mentions` has unannotated parameter(s): channel_ids (core/support/commentgacha.py:17:0)

// UNIMPLEMENTED: class _BlockedSourceSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (core/support/commentgacha.py:26:0)

// UNIMPLEMENTED: class _BlockedTriggerSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (core/support/commentgacha.py:49:0)

// UNIMPLEMENTED: class _CooldownSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/commentgacha.py:72:0)

// UNIMPLEMENTED: class CommentGachaSettingsView: inheritance from discord.ui.View is not supported in v1 (core/support/commentgacha.py:99:0)

pub struct CommentGachaSupportMixin {}
impl CommentGachaSupportMixin {
    // UNIMPLEMENTED: function `show_commentgacha_settings` has unannotated parameter(s): interaction (core/support/commentgacha.py:174:4)
}

pub fn main() {
    let mut SECTION = crate::core::general::commentgacha::settings::SECTION;
}
