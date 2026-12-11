//! Per-guild language selection and the onboarding language reaction panel.

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        if lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// from __future__ import annotations (compile-time only)

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/localization/cog.py:4:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/support/localization/cog.py:5:0)

// project import `core.support.localization` resolved via crate::

pub use crate::core::support::guild_settings::get_store;

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2, wrap_panel_view (core/support/localization/cog.py:8:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.localization.cog"))
}

// UNIMPLEMENTED: return type of `_get_store` cannot be determined uniquely from its return statements (core/support/localization/cog.py:13:0)

pub const _PATCHED: bool = false;

pub fn install_discord_localization() {
    if _PATCHED {
        return;
    }
    let mut _PATCHED = true;
    // UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/localization/cog.py:27:4)
    // UNIMPLEMENTED: import `discord.abc` has no Rust mapping (core/support/localization/cog.py:28:4)
    let mut targets = (
        (discord.abc.Messageable, "send"),
        (discord.InteractionResponse, "send_message"),
        (discord.InteractionResponse, "edit_message"),
        (discord.InteractionResponse, "send_modal"),
        (discord.Webhook, "send"),
        (discord.Webhook, "edit_message"),
        (discord.Message, "edit"),
        (discord.Interaction, "edit_original_response"),
    );
    for (cls, method_name) in targets {
        let mut original = getattr(cls, method_name, ());
        if {
            let __v = (original.is_none()).clone();
            if __v {
                __v
            } else {
                original
                    .get("_agobot_localized")
                    .cloned()
                    .unwrap_or(serde_json::json!(false))
            }
        } {
            continue;
        }
        // UNIMPLEMENTED: function `localized` has unannotated parameter(s): self, __original (core/support/localization/cog.py:43:8)
        localized._agobot_localized = true;
        setattr(cls, method_name, localized);
    }
}

// UNIMPLEMENTED: class LanguageSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/localization/cog.py:63:0)

// UNIMPLEMENTED: class LanguageView: inheritance from discord.ui.View is not supported in v1 (core/support/localization/cog.py:81:0)

// UNIMPLEMENTED: class LocalizationCog: inheritance from commands.Cog is not supported in v1 (core/support/localization/cog.py:92:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/support/localization/cog.py:153:0)

fn main() {}
