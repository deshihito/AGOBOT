//! MIQ 設定パネルの UI。元 cogs/general.py から分割。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/general/miq/miq_ui.py:5:0)

pub use crate::core::general::miq::miq::_miq_available_fonts;
pub use crate::core::general::miq::miq::MIQ_MAX_CHARS;
pub use crate::core::general::miq::miq::MIQ_THEMES;
// UNIMPLEMENTED: project import `miq` has unresolved symbol(s): MIQ_DEFAULT_PREFS, MIQ_FORMATS, miq_get_prefs, miq_resolve_format, miq_save_prefs (core/general/miq/miq_ui.py:6:0)

pub use crate::core::general::meme::MEME_MAX_TEXT;

pub const MIQ_TOGGLES: (
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
) = (
    ("grayscale", "モノクロ"),
    ("color_text", "文字色連動"),
    ("flip", "左右反転"),
    ("bold", "太字"),
    ("full", "全面レイアウト"),
);

// UNIMPLEMENTED: class MiqToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/general/miq/miq_ui.py:21:0)

// UNIMPLEMENTED: class MiqFontSelect: inheritance from discord.ui.Select is not supported in v1 (core/general/miq/miq_ui.py:37:0)

// UNIMPLEMENTED: class MiqThemeSelect: inheritance from discord.ui.Select is not supported in v1 (core/general/miq/miq_ui.py:54:0)

// UNIMPLEMENTED: class MiqFormatSelect: inheritance from discord.ui.Select is not supported in v1 (core/general/miq/miq_ui.py:71:0)

// UNIMPLEMENTED: class MiqPreviewButton: inheritance from discord.ui.Button is not supported in v1 (core/general/miq/miq_ui.py:88:0)

// UNIMPLEMENTED: class MiqResetButton: inheritance from discord.ui.Button is not supported in v1 (core/general/miq/miq_ui.py:158:0)

pub const MIQ_OUTPUT_TIMEOUT: i64 = 3600;

// UNIMPLEMENTED: function `miq_output_can_manage` has unannotated parameter(s): user_id, requester_id, target_author_id (core/general/miq/miq_ui.py:181:0)

// UNIMPLEMENTED: class MiqOutputFormatSelect: inheritance from discord.ui.Select is not supported in v1 (core/general/miq/miq_ui.py:187:0)

// UNIMPLEMENTED: class MiqOutputDeleteButton: inheritance from discord.ui.Button is not supported in v1 (core/general/miq/miq_ui.py:203:0)

// UNIMPLEMENTED: class MiqOutputView: inheritance from discord.ui.View is not supported in v1 (core/general/miq/miq_ui.py:215:0)

// UNIMPLEMENTED: class MiqSettingsView: inheritance from discord.ui.View is not supported in v1 (core/general/miq/miq_ui.py:313:0)

// UNIMPLEMENTED: class MiqRefuseToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/general/miq/miq_ui.py:387:0)

// UNIMPLEMENTED: class MiqRefuseView: inheritance from discord.ui.View is not supported in v1 (core/general/miq/miq_ui.py:404:0)

// UNIMPLEMENTED: class MiqCreateModal: inheritance from discord.ui.Modal is not supported in v1 (core/general/miq/miq_ui.py:447:0)

fn main() {}
