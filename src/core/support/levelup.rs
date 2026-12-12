//! レベルアップ通知パネルの UI。元 cogs/support.py から分割。

// from __future__ import annotations (compile-time only)

pub use crate::core::support::common::*;

pub use crate::core::support::messages::MANAGE_GUILD_REQUIRED;
pub use crate::core::support::messages::SETTINGS_UPDATE_FAILED;

// UNIMPLEMENTED: class LevelUpChannelSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (core/support/levelup.py:9:0)

// UNIMPLEMENTED: class LevelUpToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/support/levelup.py:29:0)

// UNIMPLEMENTED: class LevelUpResetChannelButton: inheritance from discord.ui.Button is not supported in v1 (core/support/levelup.py:47:0)

// UNIMPLEMENTED: class LevelUpPreviewButton: inheritance from discord.ui.Button is not supported in v1 (core/support/levelup.py:64:0)

// UNIMPLEMENTED: class LevelUpCardThemeButton: inheritance from discord.ui.Button is not supported in v1 (core/support/levelup.py:89:0)

// UNIMPLEMENTED: class LevelUpNotifyPanel: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/levelup.py:108:0)

#[derive(Clone, Debug, serde::Serialize)]
pub struct LevelUpSupportMixin {}
impl LevelUpSupportMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: return type of `show_levelup_notify_settings` cannot be determined uniquely from its return statements (core/support/levelup.py:213:4)
    // UNIMPLEMENTED: return type of `show_levelup_card_theme_settings` cannot be determined uniquely from its return statements (core/support/levelup.py:230:4)
}

fn main() {}
