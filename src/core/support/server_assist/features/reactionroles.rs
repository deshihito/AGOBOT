//! Reaction roles: map emoji reactions on a message to roles.

use std::collections::HashMap;

#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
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

pub use crate::core::support::emojis::BOOK;
pub use crate::core::support::emojis::GAME;

// import logging (mapped)

// import re (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/reactionroles.py:9:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;
pub use crate::core::support::messages::ROLE_HIERARCHY_ALREADY_SET;
pub use crate::core::support::messages::ROLE_HIERARCHY_CANNOT_SET;

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): can_assign_roles, get_settings, update_settings (core/support/server_assist/features/reactionroles.py:12:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/reactionroles.py:13:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/reactionroles.py:14:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.reactionroles"))
}

pub const KEY: &str = "reactionroles";

pub const MAX_MAPPINGS: i64 = 25;

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/reactionroles.py:30:0)

pub fn parse_mappings(value: String) -> HashMap<String, i64> {
    let mut mappings: HashMap<String, i64> = HashMap::new();
    for token in __XlatePattern::new(&"[\\n,]+").split(&{
        let __v = (value).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    }) {
        token = token.trim().to_string();
        if !(!(token).is_empty()) {
            continue;
        }
        let mut separator = if token.contains("=") {
            "="
        } else {
            if token.contains(":") {
                ":"
            } else {
                ()
            }
        };
        if separator.is_none() {
            __xlate_raise(
                "ValueError",
                format!("{}", "絵文字=ロールID の形式で入力してください。"),
            );
        }
        let (mut emoji, mut role_text) = {
            let __m = 1;
            if __m < 0 {
                token
                    .split(&separator)
                    .map(|__s| __s.to_string())
                    .collect::<Vec<String>>()
            } else {
                token
                    .splitn((__m + 1) as usize, &separator)
                    .map(|__s| __s.to_string())
                    .collect::<Vec<String>>()
            }
        };
        emoji = emoji.strip();
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (role_id) escape into enclosing scope (core/support/server_assist/features/reactionroles.py:62:8)
        if !(emoji) || role_id <= 0 {
            __xlate_raise(
                "ValueError",
                format!("{}", "絵文字とロールIDを確認してください。"),
            );
        }
        mappings.insert(emoji, role_id);
    }
    if ((mappings).len() as i64) > MAX_MAPPINGS {
        __xlate_raise(
            "ValueError",
            format!(
                "{}",
                format!("リアクションロールは最大{}件です。", MAX_MAPPINGS)
            ),
        );
    }
    mappings
}

// UNIMPLEMENTED: function _emoji: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/reactionroles.py:74:0)

// UNIMPLEMENTED: function `_target_message` has unannotated parameter(s): guild, current (core/support/server_assist/features/reactionroles.py:81:0)

// UNIMPLEMENTED: function `apply_reactions` has unannotated parameter(s): guild, current (core/support/server_assist/features/reactionroles.py:91:0)

// UNIMPLEMENTED: function `_member` has unannotated parameter(s): guild (core/support/server_assist/features/reactionroles.py:108:0)

// UNIMPLEMENTED: function `_role_allowed` has unannotated parameter(s): guild, role (core/support/server_assist/features/reactionroles.py:118:0)

// UNIMPLEMENTED: function `_toggle` has unannotated parameter(s): cog, payload (core/support/server_assist/features/reactionroles.py:131:0)

// UNIMPLEMENTED: function `on_raw_reaction_add` has unannotated parameter(s): cog, payload (core/support/server_assist/features/reactionroles.py:158:0)

// UNIMPLEMENTED: function `on_raw_reaction_remove` has unannotated parameter(s): cog, payload (core/support/server_assist/features/reactionroles.py:162:0)

// UNIMPLEMENTED: class ReactionRoleMessageButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/reactionroles.py:166:0)

// UNIMPLEMENTED: class ReactionRoleMappingButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/reactionroles.py:179:0)

// UNIMPLEMENTED: class ReactionRoleRefreshButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/reactionroles.py:194:0)

// UNIMPLEMENTED: class ReactionRoleMessageModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/reactionroles.py:212:0)

// UNIMPLEMENTED: class ReactionRoleMappingModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/reactionroles.py:241:0)

// UNIMPLEMENTED: function `_toggle_require` has unannotated parameter(s): view, interaction, value (core/support/server_assist/features/reactionroles.py:279:0)

// UNIMPLEMENTED: class ReactionRoleSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/reactionroles.py:293:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/reactionroles.py:329:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FEATURE = Feature::new(
            KEY,
            "リアクションロール",
            "対象メッセージの絵文字リアクションでロールを付与・解除します。",
            120,
            "core.support.server_assist.features.reactionroles".to_string(),
        );
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
