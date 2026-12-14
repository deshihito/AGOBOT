//! 翻訳設定の UI と翻訳リスナー。元 cogs/general.py から分割。

use serde_json::Value;

// from __future__ import annotations (compile-time only)

pub use crate::core::general::common::*;

// UNIMPLEMENTED: class TranslationLocaleSelect: inheritance from discord.ui.Select is not supported in v1 (core/general/translation.py:7:0)

// UNIMPLEMENTED: class TranslationToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/general/translation.py:42:0)

pub async fn translation_settings_update(
    user_id: i64,
    enabled: Option<bool>,
    source_locale: Option<String>,
    target_locale: Option<String>,
) -> Value {
    (crate::core::general::translation_settings::update_translation_settings(
        user_id,
        enabled,
        source_locale,
        target_locale,
    ))
    .await
}

// UNIMPLEMENTED: class TranslationView: inheritance from discord.ui.View is not supported in v1 (core/general/translation.py:68:0)

#[derive(Clone, Debug, serde::Serialize)]
pub struct TranslationMixin {}
impl TranslationMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: function `_translation_webhook` has unannotated parameter(s): channel (core/general/translation.py:107:4)
    // UNIMPLEMENTED: decorator `@commands.Cog.listener("on_message")` is unsupported by default (core/general/translation.py:122:4)
    // UNIMPLEMENTED: function `on_message_translation` has unannotated parameter(s): message (core/general/translation.py:122:4)
}

fn main() {}
