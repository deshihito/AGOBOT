//! Scheduled announcements and one-shot reminders posted by the server-assist hub.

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

// import asyncio (mapped)

// import logging (mapped)

// import os (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `uuid` has no Rust mapping (core/support/server_assist/features/timed.py:8:0)

// import datetime (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `zoneinfo` has no Rust mapping (core/support/server_assist/features/timed.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/timed.py:13:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2, edit_panel_v2 (core/support/server_assist/features/timed.py:15:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): get_settings, update_settings (core/support/server_assist/features/timed.py:16:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/timed.py:17:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, channel_permission_check, required_field (core/support/server_assist/features/timed.py:18:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub const KEY: &str = "timed";

pub const MAX_SCHEDULES: i64 = 10;

pub const MAX_REMINDERS: i64 = 25;

pub const REMINDER_MIN_SECONDS: i64 = 30;

pub const REMINDER_STALE_DAYS: i64 = 7;

pub const CATCHUP_MINUTES: i64 = 2;

pub fn parse_time(value: String) -> Option<(i64, i64)> {
    let mut r#match = TIME_RE.fullmatch(
        {
            let __v = (value).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        }
        .strip(),
    );
    if !(r#match) {
        return None;
    }
    Some(((r#match.group(1) as i64), (r#match.group(2) as i64)))
}

// UNIMPLEMENTED: function `_normalize` has unannotated parameter(s): raw (core/support/server_assist/features/timed.py:53:0)

// UNIMPLEMENTED: function parse_relative_time: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/timed.py:70:0)

// UNIMPLEMENTED: function `_parse_due_at` has unannotated parameter(s): value (core/support/server_assist/features/timed.py:83:0)

// UNIMPLEMENTED: function `_normalize_reminder` has unannotated parameter(s): raw (core/support/server_assist/features/timed.py:93:0)

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/timed.py:110:0)

// UNIMPLEMENTED: function `_save` has unannotated parameter(s): schedules (core/support/server_assist/features/timed.py:140:0)

// UNIMPLEMENTED: function `_save_reminders` has unannotated parameter(s): reminders (core/support/server_assist/features/timed.py:144:0)

// UNIMPLEMENTED: function `due_schedules` has unannotated parameter(s): current, now (core/support/server_assist/features/timed.py:148:0)

// UNIMPLEMENTED: function `send_due` has unannotated parameter(s): guild, current, now (core/support/server_assist/features/timed.py:162:0)

// UNIMPLEMENTED: function `due_reminders` has unannotated parameter(s): current, now (core/support/server_assist/features/timed.py:197:0)

// UNIMPLEMENTED: function `send_due_reminders` has unannotated parameter(s): guild, current, now (core/support/server_assist/features/timed.py:206:0)

// UNIMPLEMENTED: function `_runner` has unannotated parameter(s): cog (core/support/server_assist/features/timed.py:250:0)

// UNIMPLEMENTED: function `start_tasks` has unannotated parameter(s): cog (core/support/server_assist/features/timed.py:263:0)

// UNIMPLEMENTED: class TimedScheduleSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/timed.py:268:0)

// UNIMPLEMENTED: class TimedAddButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/timed.py:291:0)

// UNIMPLEMENTED: class TimedEditButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/timed.py:308:0)

// UNIMPLEMENTED: class TimedDeleteButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/timed.py:324:0)

// UNIMPLEMENTED: class TimedModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/timed.py:345:0)

// UNIMPLEMENTED: class ReminderModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/timed.py:409:0)

// UNIMPLEMENTED: class ReminderAddButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/timed.py:460:0)

// UNIMPLEMENTED: class ReminderDeleteSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/timed.py:475:0)

// UNIMPLEMENTED: class ReminderDeleteView: inheritance from discord.ui.View is not supported in v1 (core/support/server_assist/features/timed.py:507:0)

// UNIMPLEMENTED: class ReminderDeleteButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/timed.py:513:0)

// UNIMPLEMENTED: class TimedSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/timed.py:529:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/timed.py:588:0)

pub fn main() {
    let mut logger = __XlateLogger::new("core.support.server_assist.features.timed");
    let mut TIME_RE = __XlatePattern::new(&"^([01]?\\d|2[0-3]):([0-5]\\d)$");
    let mut RELATIVE_RE = __XlatePattern::new(&"^(\\d+)\\s*(秒|s|分|m|時間|h|日|d)?$");
    let mut REMINDER_MAX_SECONDS = 30 * 24 * 3600;
    // UNIMPLEMENTED: except handler for unmodeled exception `ZoneInfoNotFoundError` is unsupported (inheritance hierarchy cannot be verified statically) (core/support/server_assist/features/timed.py:32:0)
    let mut FEATURE = Feature::new();
}
