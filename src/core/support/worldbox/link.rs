//! WORLD BOX の Discord チャンネル連携設定の純粋ロジック（discord 非依存）。
//!
//! 連携レコードは Web 側（web/lib/worldbox/chat-online.ts の
//! loadUnionChatSettings / storeUnionChatSettings）と同一の bot_kv
//! 名前空間 ``worldbox_union_settings``（キー = ギルド ID）に置き、
//! 保存形式も Web と厳密に一致させる:
//!
//!     {"mode": "global" | "channel" | "none",
//!      "channelId": "<17〜20桁の文字列>" | null,
//!      "updatedAt": <ミリ秒エポック>}
//!
//! を JSON 文字列化したもの。解釈規則は Web の parseUnionChatSettings
//! （および Bot ワーカー core/general/circulation/worldbox_discord.py の
//! parse_union_link）と揃える: mode "global" / "none" は channelId を
//! 持たず、mode "channel" は正しい形式の channelId が必須、旧形式
//! { chatChannelId } は mode "channel" として移行読込する。

use std::collections::HashSet;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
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
        std::panic::set_hook(std::boxed::Box::new(move |info| {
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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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
fn __xlate_repr_str(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => {
                __out.push('\\');
                __out.push(__c);
            }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
fn __xlate_repr_vec_str(__xs: &[String]) -> String {
    let __parts: Vec<String> = __xs.iter().map(|__s| __xlate_repr_str(__s)).collect();
    format!("[{}]", __parts.join(", "))
}
fn __xlate_py_repr_debug(__s: &str) -> String {
    // Rust Debug of a container -> Python repr shape: single
    // quotes, True/False/None. Partial for strings containing
    // escaped quotes.
    let mut __out = String::new();
    let mut __chars = __s.chars().peekable();
    let mut __in_str = false;
    while let Some(__c) = __chars.next() {
        if __in_str {
            if __c == '\\' {
                if let Some(__n) = __chars.next() {
                    if __n == '"' {
                        __out.push('"');
                    } else {
                        __out.push('\\');
                        __out.push(__n);
                    }
                }
            } else if __c == '"' {
                __out.push('\'');
                __in_str = false;
            } else if __c == '\'' {
                __out.push_str("\\'");
            } else {
                __out.push(__c);
            }
        } else if __c == '"' {
            __out.push('\'');
            __in_str = true;
        } else if __c.is_alphabetic() {
            let mut __word = String::new();
            __word.push(__c);
            while let Some(&__n) = __chars.peek() {
                if __n.is_alphanumeric() || __n == '_' {
                    __word.push(__chars.next().unwrap());
                } else {
                    break;
                }
            }
            match __word.as_str() {
                "true" => __out.push_str("True"),
                "false" => __out.push_str("False"),
                "None" => __out.push_str("None"),
                "Some" => {}
                _ => __out.push_str(&__word),
            }
        } else {
            __out.push(__c);
        }
    }
    __out
}
fn __xlate_repr_vec_bool(__xs: &[bool]) -> String {
    let __parts: Vec<&str> = __xs
        .iter()
        .map(|__b| if *__b { "True" } else { "False" })
        .collect();
    format!("[{}]", __parts.join(", "))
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

// import json (mapped)

// import re (mapped)

// typing import (Any, Optional) (erased)

pub const UNION_SETTINGS_NS: &str = "worldbox_union_settings";

pub const NATIONS_NS: &str = "worldbox_nations";

pub const LINK_MODES: (&str, &str, &str) = ("global", "channel", "none");

pub fn __data__CHANNEL_ID_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^\\d{17,20}$"))
}

pub fn _as_dict(raw: &Value) -> Option<Value> {
    if (raw.is_object()) {
        return Some((raw).clone());
    }
    if (raw.is_string()) {
        let mut parsed: Value = serde_json::Value::Null;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<Option<Value>> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<Value>> {
                    parsed = serde_json::from_str::<serde_json::Value>(
                        &raw.as_str().unwrap().to_string(),
                    )
                    .unwrap();
                    None
                },
            ));
            match __try_res_0 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_1 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "ValueError|TypeError") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Option<Value>> {
                                    return Some({ None });
                                    None
                                },
                            ));
                            match __h_res_3 {
                                Ok(__hr) => {
                                    __try_ret_1 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_2 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_2 = Some(__payload);
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_2 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_1 {
                return __v;
            }
        }
        return if (parsed.is_object()) {
            Some(parsed)
        } else {
            {
                let _ = (());
                None
            }
        };
    }
    {
        None
    }
}

pub fn is_channel_id(value: &Value) -> bool {
    (value.is_string())
        && (__data__CHANNEL_ID_RE().match_(&value.as_str().unwrap().to_string()))
            .as_ref()
            .is_some_and(|__x| true)
}

pub fn parse_union_link(raw: &Value) -> (String, Option<String>) {
    let mut data = _as_dict(raw);
    if data.is_none() {
        return ("none".to_string(), { None });
    }
    let mut mode = __get(&data.clone().unwrap(), "mode");
    if mode.as_str() == Some("global") {
        return ("global".to_string(), { None });
    }
    if mode.as_str() == Some("channel") {
        let mut channel_id = __get(&data.clone().unwrap(), "channelId");
        if is_channel_id(channel_id) {
            return ("channel".to_string(), channel_id);
        }
        return ("none".to_string(), { None });
    }
    if mode.as_str() == Some("none") {
        return ("none".to_string(), { None });
    }
    let mut legacy = __get(&data.clone().unwrap(), "chatChannelId");
    if is_channel_id(legacy) {
        return ("channel".to_string(), legacy);
    }
    ("none".to_string(), { None })
}

pub fn parse_union_events(raw: &Value) -> bool {
    let mut data = _as_dict(raw);
    if data.is_none() {
        return true;
    }
    __get(&data.clone().unwrap(), "events") != false
}

pub fn build_union_settings_record(
    mode: String,
    channel_id: Option<String>,
    now_ms: i64,
    events: Option<bool>,
) -> String {
    if !LINK_MODES.contains(&mode) {
        __xlate_raise(
            "ValueError",
            format!(
                "{}",
                format!("未知の連携モードです: {}", __xlate_repr_str(&mode))
            ),
        );
    }
    let mut stored_id: Option<String> = None;
    if mode.as_str() == "channel" {
        if !(is_channel_id(&(serde_json::to_value(&(channel_id)).unwrap()))) {
            __xlate_raise(
                "ValueError",
                format!("{}", "mode 'channel' には正しい形式の channelId が必要です"),
            );
        }
        let mut stored_id: Option<String> = channel_id;
    } else {
        stored_id = {
            let _ = (());
            None
        };
    }
    let mut payload: Value = serde_json::Value::Object(
        vec![
            (("mode").to_string(), serde_json::to_value(&(mode)).unwrap()),
            (
                ("channelId").to_string(),
                serde_json::to_value(&(stored_id)).unwrap(),
            ),
            (
                ("updatedAt").to_string(),
                serde_json::to_value(&(now_ms as i64)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    if events == false {
        payload["events"] = serde_json::to_value(&(false)).unwrap();
    }
    serde_json::to_string(&payload).unwrap()
}

pub fn parse_nation_guild_ids(raw: &Value) -> HashSet<String> {
    let mut data = _as_dict(raw);
    if data.is_none() {
        return {
            let __src: HashSet<Value> = (std::collections::HashSet::new());
            __src
                .into_iter()
                .map(|__x| __str_of(&(__x)))
                .collect::<HashSet<String>>()
        };
    }
    let mut inner = __get(&data.clone().unwrap(), "nations");
    if !(inner.is_object()) {
        return {
            let __src: HashSet<Value> = (std::collections::HashSet::new());
            __src
                .into_iter()
                .map(|__x| __str_of(&(__x)))
                .collect::<HashSet<String>>()
        };
    }
    {
        let __src: HashSet<Value> = ({
            let __v = (inner);
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        }
        .filter(|key| (key.is_string()) && key.isdigit())
        .map(|key| key)
        .collect::<std::collections::HashSet<_>>());
        __src
            .into_iter()
            .map(|__x| __str_of(&(__x)))
            .collect::<HashSet<String>>()
    }
}

pub fn global_reuse_channel_id(
    guild_channel_ids: Vec<i64>,
    global_channel_ids: Option<HashSet<Value>>,
) -> Option<i64> {
    let mut global_set = {
        let __v = (global_channel_ids).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            Some(__v.unwrap())
        } else {
            {
                let _ = (());
                None
            }
        }
    }
    .into_iter()
    .map(|cid| format!("{}", cid))
    .collect::<std::collections::HashSet<_>>();
    for channel_id in guild_channel_ids {
        if global_set.contains(&format!("{}", channel_id)) {
            return Some((channel_id as i64));
        }
    }
    {
        None
    }
}

pub fn build_link_status_fields(
    mode: String,
    channel_id: Option<String>,
    channel_name: Option<String>,
    global_channel_name: Option<String>,
    has_nation: bool,
    missing_bot_permissions: Vec<String>,
) -> Vec<(String, String)> {
    let mut fields: Vec<(String, String)> = Vec::<(String, String)>::new();
    if mode.as_str() == "channel" {
        if (channel_name).as_ref().is_some_and(|__x| !__x.is_empty()) {
            fields.push((
                "状態".to_string(),
                format!("専用チャンネル連携中: #{}", channel_name.clone().unwrap()),
            ));
        } else {
            fields.push(("状態".to_string(), "専用チャンネル連携中（連携先チャンネルが見つかりません。削除された可能性があります）".to_string()));
        }
    } else if mode.as_str() == "global" {
        if (global_channel_name)
            .as_ref()
            .is_some_and(|__x| !__x.is_empty())
        {
            fields.push((
                "状態".to_string(),
                format!(
                    "グローバルチャット流用中: #{}",
                    global_channel_name.clone().unwrap()
                ),
            ));
        } else {
            fields.push(("状態".to_string(), "グローバルチャット流用中（このサーバーのグローバルチャット連携チャンネルが見つかりません）".to_string()));
        }
    } else {
        fields.push(("状態".to_string(), "未連携".to_string()));
    }
    if !(has_nation) {
        fields.push((
            ("WORLD BOX の国").to_string(),
            "まだ建国されていません（連携設定は保存され、建国後にそのまま有効になります）"
                .to_string(),
        ));
    }
    if !(missing_bot_permissions).is_empty() {
        fields.push((
            ("Bot の権限").to_string(),
            format!(
                "{}{}",
                "連携先チャンネルで足りない権限: ",
                missing_bot_permissions.join("、")
            ),
        ));
    }
    fields
}

fn main() {}
