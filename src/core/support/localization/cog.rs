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
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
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
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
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
