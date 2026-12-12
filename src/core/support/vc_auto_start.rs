//! VC参加時の自動開始の設定パネル。元は /support「通知」から開く。

// from __future__ import annotations (compile-time only)

pub use crate::core::support::common::*;

pub use crate::core::support::messages::MANAGE_GUILD_REQUIRED;
pub use crate::core::support::messages::SETTINGS_UPDATE_FAILED;

pub use crate::core::vc::auto_start::VC_AUTO_START_SECTION;
// UNIMPLEMENTED: project import `core.vc.auto_start` has unresolved symbol(s): AUTO_START_FEATURES, get_vc_auto_start_settings (core/support/vc_auto_start.py:7:0)

// UNIMPLEMENTED: class VcAutoStartToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/support/vc_auto_start.py:14:0)

// UNIMPLEMENTED: class VcAutoStartRoomModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/vc_auto_start.py:33:0)

// UNIMPLEMENTED: class VcAutoStartRoomButton: inheritance from discord.ui.Button is not supported in v1 (core/support/vc_auto_start.py:53:0)

// UNIMPLEMENTED: class VcAutoStartPanel: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/vc_auto_start.py:62:0)

#[derive(Clone)]
pub struct VcAutoStartSupportMixin {}
impl VcAutoStartSupportMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: function `show_vc_auto_start_settings` has unannotated parameter(s): interaction (core/support/vc_auto_start.py:144:4)
}

fn main() {}
