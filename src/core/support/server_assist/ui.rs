//! Shared UI helpers for server-assist feature views.

// from __future__ import annotations (compile-time only)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/ui.py:6:0)

// UNIMPLEMENTED: project import `core.support.auto_defer` has unresolved symbol(s): defer_if_not_done (core/support/server_assist/ui.py:8:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2 (core/support/server_assist/ui.py:9:0)

// UNIMPLEMENTED: class BackToSupportButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/ui.py:12:0)

// UNIMPLEMENTED: class AssistFeatureView: inheritance from discord.ui.View is not supported in v1 (core/support/server_assist/ui.py:25:0)

// UNIMPLEMENTED: function `channel_label` has unannotated parameter(s): channel_id (core/support/server_assist/ui.py:57:0)

pub fn notice_line(notice: Option<String>) -> String {
    if (notice).is_some() {
        format!("\n\n**{}**", notice)
    } else {
        ""
    }
}

// UNIMPLEMENTED: return type of `channel_permission_check` cannot be determined uniquely from its return statements (core/support/server_assist/ui.py:65:0)

// UNIMPLEMENTED: class AssistChannelSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (core/support/server_assist/ui.py:77:0)

// UNIMPLEMENTED: class AssistToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/ui.py:167:0)

// UNIMPLEMENTED: return type of `required_field` cannot be determined uniquely from its return statements (core/support/server_assist/ui.py:218:0)

fn main() {}
