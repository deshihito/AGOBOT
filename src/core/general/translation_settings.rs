//! User-scoped automatic message translation settings.

// from __future__ import annotations (compile-time only)

// typing import (Any) (erased)

// project import `core.support.localization` resolved via crate::

pub use crate::core::support::guild_settings::get_store as get_guild_store;

pub use crate::core::general::libretranslate::LibreTranslateClient;

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/general/translation_settings.py:9:0)

pub const TRANSLATION_NAMESPACE: &str = "translation_preferences";

pub fn __data_SOURCE_LOCALES() -> &'static (String) {
    static DATA: std::sync::OnceLock<(String)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        ("auto",) + crate::core::support::localization::localization::SUPPORTED_LOCALES
    })
}

pub async fn ensure_loaded() {
    (_store.load_all()).await;
}

// UNIMPLEMENTED: function `normalize_source_locale` has unannotated parameter(s): value (core/general/translation_settings.py:24:0)

// UNIMPLEMENTED: function `translation_settings` has unannotated parameter(s): store (core/general/translation_settings.py:29:0)

// UNIMPLEMENTED: function update_translation_settings: return type annotation has no Rust equivalent in v1 (core/general/translation_settings.py:52:0)

pub async fn translate_message(
    text: String,
    source_locale: String,
    target_locale: String,
    client: Option<LibreTranslateClient>,
) -> String {
    if !({
        let _ = &text;
        true
    }) || !(!(text.trim().to_string()).is_empty())
    {
        return text;
    }
    source_locale = normalize_source_locale(source_locale);
    target_locale = localization.normalize_locale(target_locale);
    if source_locale.as_str() != "auto" && source_locale == target_locale {
        return text;
    }
    client = {
        let __v = (client).clone();
        if __v.is_some() {
            __v
        } else {
            LibreTranslateClient::new(None, None, 30.0)
        }
    };
    (client.translate(text)).await
}

pub fn main() {
    let mut SOURCE_LOCALE_LABELS =
        todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
    let mut SOURCE_LOCALE_FLAGS =
        todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
    let mut _store = KVStore(TRANSLATION_NAMESPACE);
}
