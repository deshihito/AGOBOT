//! User-scoped automatic message translation settings.

// from __future__ import annotations (compile-time only)

// typing import (Any) (erased)

// project import `core.support.localization` resolved via crate::

pub use crate::core::support::guild_settings::get_store as get_guild_store;

// UNIMPLEMENTED: project import `core.general.libretranslate` has unresolved symbol(s): LibreTranslateClient (core/general/translation_settings.py:8:0)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/general/translation_settings.py:9:0)

pub const TRANSLATION_NAMESPACE: &str = "translation_preferences";

pub async fn ensure_loaded() {
    (_store.load_all()).await;
}

// UNIMPLEMENTED: function `normalize_source_locale` has unannotated parameter(s): value (core/general/translation_settings.py:24:0)

// UNIMPLEMENTED: function `translation_settings` has unannotated parameter(s): store (core/general/translation_settings.py:29:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/translation_settings.py:52:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/translation_settings.py:70:0)

pub fn main() {
    let mut SOURCE_LOCALES =
        ("auto",) + crate::core::support::localization::localization::SUPPORTED_LOCALES;
    let mut SOURCE_LOCALE_LABELS =
        todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
    let mut SOURCE_LOCALE_FLAGS =
        todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
    let mut _store = KVStore(TRANSLATION_NAMESPACE);
}
