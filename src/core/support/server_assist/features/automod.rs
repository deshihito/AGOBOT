//! Configurable AutoMod filters for invite links, links, mentions, caps, and spam.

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

// import collections (mapped)

// import datetime (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/automod.py:11:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): get_settings, update_settings (core/support/server_assist/features/automod.py:13:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/automod.py:14:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/automod.py:15:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.automod"))
}

pub const KEY: &str = "automod";

pub const SPAM_WINDOW_SECONDS: f64 = 10.0;

pub const SPAM_DUP_WINDOW_SECONDS: f64 = 60.0;

pub const SPAM_DUP_COUNT: i64 = 3;

pub const SPAM_COUNT_CHOICES: (i64, i64, i64, i64) = (0, 3, 5, 8);

pub const CROSS_WINDOW_SECONDS: f64 = 60.0;

pub const CROSS_MIN_TEXT_LENGTH: i64 = 5;

pub const CROSS_COUNT_CHOICES: (i64, i64, i64) = (0, 3, 5);

pub const RAID_USER_CHOICES: (i64, i64, i64, i64) = (0, 3, 5, 10);

pub fn __data_INVITE_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __XlatePattern::new(&format!(
            "(?i){}",
            "(?:discord(?:app)?\\.(?:gg|com/invite)/[A-Za-z0-9-]+)"
        ))
    })
}

pub fn __data_LINK_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&format!("(?i){}", "(?:https?://|www\\.)\\S+")))
}

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/automod.py:52:0)

// UNIMPLEMENTED: function `detect_spam` has unannotated parameter(s): current (core/support/server_assist/features/automod.py:92:0)

// UNIMPLEMENTED: function `detect_cross_spam` has unannotated parameter(s): current (core/support/server_assist/features/automod.py:121:0)

// UNIMPLEMENTED: function `detect_violation` has unannotated parameter(s): current (core/support/server_assist/features/automod.py:163:0)

// UNIMPLEMENTED: function `_exempt` has unannotated parameter(s): message (core/support/server_assist/features/automod.py:181:0)

// UNIMPLEMENTED: function `_log_embed` has unannotated parameter(s): message (core/support/server_assist/features/automod.py:193:0)

// UNIMPLEMENTED: function `on_message` has unannotated parameter(s): cog, message (core/support/server_assist/features/automod.py:212:0)

// UNIMPLEMENTED: class AutoModMentionSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/automod.py:266:0)

// UNIMPLEMENTED: class AutoModCapsSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/automod.py:288:0)

pub const TIMEOUT_CHOICES: (i64, i64, i64, i64, i64) = (0, 1, 5, 10, 60);

// UNIMPLEMENTED: class AutoModTimeoutButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/automod.py:313:0)

// UNIMPLEMENTED: class AutoModCrossSpamButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/automod.py:334:0)

// UNIMPLEMENTED: class AutoModRaidButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/automod.py:355:0)

// UNIMPLEMENTED: class AutoModInvitesButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/automod.py:376:0)

// UNIMPLEMENTED: class AutoModLinksButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/automod.py:392:0)

// UNIMPLEMENTED: class AutoModSpamButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/automod.py:408:0)

// UNIMPLEMENTED: class AutoModSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/automod.py:429:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/automod.py:482:0)

pub fn main() {
    let mut FEATURE = Feature::new(KEY, "AutoMod", "招待リンク・外部リンク・メンションスパム・大文字スパム・連投・チャンネル横断のコピペ荒らしを自動削除します。", 70, "core.support.server_assist.features.automod".to_string());
    // UNIMPLEMENTED: annotated assignment `_spam_events` has an unsupported type annotation (core/support/server_assist/features/automod.py:36:0)
    // UNIMPLEMENTED: annotated assignment `_cross_events` has an unsupported type annotation (core/support/server_assist/features/automod.py:46:0)
}
