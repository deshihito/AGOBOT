//! ProBot-compatible server assist features, grouped under /support.
//!
//! Each feature lives in ``core.support.server_assist.features`` and exports a
//! ``FEATURE`` object plus optional event hooks.  The small registry below lets
//! us add a feature without adding another top-level slash command.

pub mod cog;
pub mod features;
pub mod ui;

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

// UNIMPLEMENTED: import `importlib` has no Rust mapping (core/support/server_assist/__init__.py:9:0)

// import logging (mapped)

// UNIMPLEMENTED: import `pkgutil` has no Rust mapping (core/support/server_assist/__init__.py:11:0)

// import dataclasses (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: project import `core.channel_safety` has unresolved symbol(s): is_hidden_channel (core/support/server_assist/__init__.py:15:0)

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist"))
}

pub const SECTION_PREFIX: &str = "assist_";

pub const FEATURE_PACKAGE: &str = "core.support.server_assist.features";

#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub key: String,
    pub label: String,
    pub description: String,
    pub order: i64,
    pub module_name: String,
}
impl std::fmt::Display for Feature {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Feature(")?;
        write!(
            __f,
            "key='{}'",
            self.key.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "label='{}'",
            self.label.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "description='{}'",
            self.description.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "order={}", self.order)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "module_name='{}'",
            self.module_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl Feature {
    pub fn new(
        key: String,
        label: String,
        description: String,
        order: i64,
        module_name: String,
    ) -> Self {
        Self {
            key,
            label,
            description,
            order,
            module_name,
        }
    }
    // UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/__init__.py:34:4)
}

pub fn section(key: String) -> String {
    format!("{}{}", SECTION_PREFIX, key)
}

// UNIMPLEMENTED: function get_settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/__init__.py:46:0)

// UNIMPLEMENTED: function update_settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/__init__.py:50:0)

// UNIMPLEMENTED: function `has_manage_permission` has unannotated parameter(s): interaction (core/support/server_assist/__init__.py:56:0)

// UNIMPLEMENTED: function `as_int` has unannotated parameter(s): value (core/support/server_assist/__init__.py:64:0)

// UNIMPLEMENTED: function `register_persistent_views` has unannotated parameter(s): cog (core/support/server_assist/__init__.py:68:0)

// UNIMPLEMENTED: function `usable_text_channels` has unannotated parameter(s): guild (core/support/server_assist/__init__.py:80:0)

// UNIMPLEMENTED: function `can_assign_roles` has unannotated parameter(s): interaction, guild (core/support/server_assist/__init__.py:100:0)

// UNIMPLEMENTED: function `format_template` has unannotated parameter(s): member, guild (core/support/server_assist/__init__.py:122:0)

pub fn __global__features() -> &'static std::sync::Mutex<Option<Vec<Feature>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Vec<Feature>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn discover_features(refresh: bool) -> Vec<Feature> {
    if __global__features().lock().unwrap().clone().is_some() && !(refresh) {
        return __global__features()
            .lock()
            .unwrap()
            .clone()
            .into_iter()
            .collect::<Vec<_>>();
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_features, package) escape into enclosing scope (core/support/server_assist/__init__.py:151:4)
    let mut found: Vec<Feature> = vec![];
    for info in {
        let mut __v = pkgutil.iter_modules(package.__path__).clone();
        let __kf = |item| item.name;
        __v.sort_by(|__a, __b| {
            __kf(__a)
                .partial_cmp(&__kf(__b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if false {
            __v.reverse();
        }
        __v
    } {
        if info.name.startswith("_") {
            continue;
        }
        let mut module_name = format!("{}.{}", FEATURE_PACKAGE, info.name);
        // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/support/server_assist/__init__.py:163:8)
    }
    *__global__features().lock().unwrap() = Some({
        let mut __v = found.clone();
        let __kf = |item| (item.order, item.label);
        __v.sort_by(|__a, __b| {
            __kf(__a)
                .partial_cmp(&__kf(__b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if false {
            __v.reverse();
        }
        __v
    });
    __global__features()
        .lock()
        .unwrap()
        .clone()
        .into_iter()
        .collect::<Vec<_>>()
}

pub fn find_feature(key: String) -> Option<Feature> {
    for feature in discover_features(false) {
        if feature.key == key {
            return Some(feature);
        }
    }
    None
}

fn main() {}
