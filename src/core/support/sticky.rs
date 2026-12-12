//! Sticky パネルの UI。元 cogs/support.py から分割。

// from __future__ import annotations (compile-time only)

pub use crate::core::support::common::*;

pub use crate::core::support::messages::MANAGE_GUILD_REQUIRED;
pub use crate::core::support::messages::SETTINGS_UPDATE_FAILED;

// UNIMPLEMENTED: class StickyChannelSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (core/support/sticky.py:9:0)

// UNIMPLEMENTED: class StickyTextModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/sticky.py:73:0)

// UNIMPLEMENTED: class StickySettingsView: inheritance from discord.ui.View is not supported in v1 (core/support/sticky.py:128:0)

#[derive(Clone, Debug, serde::Serialize)]
pub struct StickySupportMixin {}
impl StickySupportMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: return type of `show_sticky_settings` cannot be determined uniquely from its return statements (core/support/sticky.py:220:4)
    // UNIMPLEMENTED: function `_sticky_channel` has unannotated parameter(s): guild (core/support/sticky.py:235:4)
    // UNIMPLEMENTED: function `send_sticky_panel` has unannotated parameter(s): guild (core/support/sticky.py:259:4)
}

fn main() {}
