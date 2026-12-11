//! Admin embed builder: compose an embed and post it to a configured channel.

use std::collections::HashMap;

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
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// from __future__ import annotations (compile-time only)

// import logging (mapped)

// import re (mapped)

// import time (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/embedbuilder.py:9:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): get_settings, update_settings, has_manage_permission (core/support/server_assist/features/embedbuilder.py:11:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/embedbuilder.py:12:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/embedbuilder.py:13:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.embedbuilder"))
}

pub const KEY: &str = "embed";

pub fn __data_COLOR_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^#?([0-9a-fA-F]{6})$"))
}

pub const CREATE_COOLDOWN: f64 = 3.0;

pub const POST_COOLDOWN: f64 = 3.0;

pub fn __data__last_create() -> &'static HashMap<(i64, i64), f64> {
    static DATA: std::sync::OnceLock<HashMap<(i64, i64), f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn __data__last_post() -> &'static HashMap<(i64, i64), f64> {
    static DATA: std::sync::OnceLock<HashMap<(i64, i64), f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub const MAX_TEMPLATES: i64 = 5;

pub const MAX_FIELDS: i64 = 10;

// UNIMPLEMENTED: function `_clean_spec` has unannotated parameter(s): raw (core/support/server_assist/features/embedbuilder.py:41:0)

pub fn _is_http_url(value: String) -> bool {
    (value.starts_with(&"http://") || value.starts_with(&"https://"))
        && ((value).chars().count() as i64) > 10
}

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/embedbuilder.py:79:0)

// UNIMPLEMENTED: function parse_extra_lines: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/embedbuilder.py:100:0)

// UNIMPLEMENTED: function `build_embed_from_spec` has unannotated parameter(s): spec (core/support/server_assist/features/embedbuilder.py:126:0)

// UNIMPLEMENTED: function `parse_color` has unannotated parameter(s): value (core/support/server_assist/features/embedbuilder.py:151:0)

// UNIMPLEMENTED: class EmbedCreateModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/embedbuilder.py:162:0)

// UNIMPLEMENTED: function `handle_create` has unannotated parameter(s): interaction (core/support/server_assist/features/embedbuilder.py:249:0)

// UNIMPLEMENTED: class EmbedCreateButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/embedbuilder.py:269:0)

// UNIMPLEMENTED: class EmbedTemplateSaveModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/embedbuilder.py:282:0)

// UNIMPLEMENTED: class EmbedTemplateSaveButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/embedbuilder.py:309:0)

// UNIMPLEMENTED: class EmbedTemplateSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/embedbuilder.py:328:0)

// UNIMPLEMENTED: class EmbedTemplateDeleteButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/embedbuilder.py:370:0)

// UNIMPLEMENTED: class EmbedSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/embedbuilder.py:390:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/embedbuilder.py:423:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY,
        "埋め込みビルダー",
        "タイトル・本文・色・フッター・画像・フィールドを指定してEmbedを投稿します。",
        90,
        "core.support.server_assist.features.embedbuilder".to_string(),
    );
    // UNIMPLEMENTED: annotated assignment `_last_spec` has an unsupported type annotation (core/support/server_assist/features/embedbuilder.py:38:0)
}
