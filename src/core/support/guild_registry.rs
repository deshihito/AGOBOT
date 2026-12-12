//! Bot が参加しているサーバーの一覧（Web ダッシュボードの導入判定用）。
//!
//! core/support/storage.py（自前API の bot_kv、namespace "guild_registry"）に、サーバーごとに
//! ``{"name": ..., "member_count": ..., "icon": ..., "updated_at": ...}`` を保存する。
//! Web ダッシュボードはこの一覧を「Bot が導入されているサーバー」の正として読む
//! （設定の有無では判定できないため）。
//!
//! 加えて、ダッシュボードのチャンネル/ロール選択UIのために、サーバー構造の
//! スナップショット（channels / roles / bots / bot: ID・名前・種別・並び順のみ。
//! メッセージ内容や一般メンバーの個人情報は載せない）も同じ値に含める。
//!
//! 起動時（on_ready）に全件を書き直し、参加・退出のたびに 1 件だけ更新する。
//! 構造の定期更新は公開ランキング Cog の1時間ループが sync_all を兼ねる。
//! 書き込みはすべて background（失敗しても Bot の動作は止めない。次回起動時に直る）。

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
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

// import datetime (mapped)

// import logging (mapped)

// typing import (Any, Optional) (erased)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/support/guild_registry.py:22:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.guild_registry"))
}

pub const NAMESPACE: &str = "guild_registry";

pub const HISTORY_NAMESPACE: &str = "guild_history";

pub fn _now_iso() -> String {
    datetime.datetime.now(datetime.timezone.utc).isoformat()
}

// UNIMPLEMENTED: function `count_recent_joins` has unannotated parameter(s): now (core/support/guild_registry.py:34:0)

pub fn _structure(guild: &Value) -> Value {
    let mut channels: Vec<Value> = vec![];
    for channel in {
        let __v = (guild
            .get("channels")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if __v {
            __v
        } else {
            vec![]
        }
    } {
        let mut channel_id = getattr(channel, "id", ());
        if !({
            let _ = &channel_id;
            false
        }) || {
            let _ = &channel_id;
            false
        } {
            continue;
        }
        let mut ctype = getattr(channel, "type", ());
        channels.push(serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&(format!("{}", channel_id))).unwrap(),
                ),
                (
                    ("name").to_string(),
                    serde_json::to_value(
                        &(format!("{}", {
                            let __v = (getattr(channel, "name", "")).clone();
                            if !__v.is_empty() {
                                __v
                            } else {
                                ""
                            }
                        })),
                    )
                    .unwrap(),
                ),
                (
                    ("type").to_string(),
                    serde_json::to_value(
                        &({
                            let __v = ({
                                let _ = &ctype;
                                0
                            })
                            .clone();
                            if (__v != 0) {
                                __v
                            } else {
                                0
                            }
                        } as i64),
                    )
                    .unwrap(),
                ),
                (
                    ("position").to_string(),
                    serde_json::to_value(
                        &({
                            let __v = (getattr(channel, "position", 0)).clone();
                            if (__v != 0) {
                                __v
                            } else {
                                0
                            }
                        } as i64),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    channels.sort_by_cached_key(|item| {
        (
            (*item)
                .get("position")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "position")))
                .clone(),
            ((*item)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone() as i64),
        )
    });
    let mut roles: Vec<Value> = vec![];
    for role in {
        let __v = (guild
            .get("roles")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if __v {
            __v
        } else {
            vec![]
        }
    } {
        let mut role_id = getattr(role, "id", ());
        if !({
            let _ = &role_id;
            false
        }) || {
            let _ = &role_id;
            false
        } {
            continue;
        }
        roles.push(serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&(format!("{}", role_id))).unwrap(),
                ),
                (
                    ("name").to_string(),
                    serde_json::to_value(
                        &(format!("{}", {
                            let __v = (getattr(role, "name", "")).clone();
                            if !__v.is_empty() {
                                __v
                            } else {
                                ""
                            }
                        })),
                    )
                    .unwrap(),
                ),
                (
                    ("position").to_string(),
                    serde_json::to_value(
                        &({
                            let __v = (getattr(role, "position", 0)).clone();
                            if (__v != 0) {
                                __v
                            } else {
                                0
                            }
                        } as i64),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    roles.sort_by_cached_key(|item| {
        (
            -(*item)
                .get("position")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "position")))
                .clone(),
            ((*item)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone() as i64),
        )
    });
    let mut bots: Vec<HashMap<String, String>> = vec![];
    for member in {
        let __v = (guild
            .get("members")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if __v {
            __v
        } else {
            vec![]
        }
    } {
        let mut member_id = getattr(member, "id", ());
        if !(getattr(member, "bot", false)) {
            continue;
        }
        if !({
            let _ = &member_id;
            false
        }) || {
            let _ = &member_id;
            false
        } {
            continue;
        }
        bots.push(HashMap::from([
            ("id".to_string(), format!("{}", member_id)),
            (
                "name".to_string(),
                format!("{}", {
                    let __v = (getattr(member, "display_name", ())).clone();
                    if __v {
                        __v
                    } else {
                        {
                            let __v = (getattr(member, "name", "")).clone();
                            if !__v.is_empty() {
                                __v
                            } else {
                                ""
                            }
                        }
                    }
                }),
            ),
        ]));
    }
    bots.sort_by_cached_key(|item| {
        __xlate_parse_int(
            &*item
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "id")))
                .clone(),
        )
    });
    let mut me = guild
        .get("me")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    let mut me_id = if me.is_some() {
        {
            let _ = &me;
            ()
        }
    } else {
        ()
    };
    let mut bot_info = ();
    if {
        let _ = &me_id;
        false
    } && !({
        let _ = &me_id;
        false
    }) {
        bot_info = HashMap::from([
            ("id".to_string(), format!("{}", me_id)),
            (
                "name".to_string(),
                format!("{}", {
                    let __v = ({
                        let _ = &me;
                        ()
                    })
                    .clone();
                    if __v {
                        __v
                    } else {
                        {
                            let __v = ({
                                let _ = &me;
                                ""
                            })
                            .clone();
                            if !__v.is_empty() {
                                __v
                            } else {
                                ""
                            }
                        }
                    }
                }),
            ),
        ]);
    }
    serde_json::Value::Object(
        vec![
            (
                ("channels").to_string(),
                serde_json::to_value(&(channels)).unwrap(),
            ),
            (
                ("roles").to_string(),
                serde_json::to_value(&(roles)).unwrap(),
            ),
            (("bots").to_string(), serde_json::to_value(&(bots)).unwrap()),
            (
                ("bot").to_string(),
                serde_json::to_value(&(bot_info)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn _guild_value(guild: &Value) -> Value {
    let mut icon = guild
        .get("icon")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    let mut icon_key = if icon.is_some() {
        {
            let _ = &icon;
            ()
        }
    } else {
        ()
    };
    todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust")
}

#[derive(Debug)]
pub struct GuildRegistry {
    pub kv: Option<Value>,
    pub history_kv: Option<Value>,
}
impl GuildRegistry {
    pub fn new(kv: Option<KVStore>, history_kv: Option<KVStore>) -> Self {
        let mut __this = Self {
            kv: None,
            history_kv: None,
        };
        __this.kv = Some(serde_json::to_value(&((kv).is_some() || KVStore(NAMESPACE))).unwrap());
        __this.history_kv = Some(
            serde_json::to_value(&((history_kv).is_some() || KVStore(HISTORY_NAMESPACE))).unwrap(),
        );
        __this
    }
    pub async fn record(&mut self, guild: &Value) {
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/support/guild_registry.py:133:8)
    }
    pub async fn record_event(&mut self, guild: &Value, event: String) {
        if !("joined", "removed").contains(&event) {
            return;
        }
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/support/guild_registry.py:146:8)
    }
    pub async fn load_history(&mut self) -> Vec<Value> {
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/support/guild_registry.py:162:8)
        rows.values()
            .into_iter()
            .filter(|value| todo!("UNIMPLEMENTED: isinstance target/class is not statically known"))
            .map(|value| value)
            .collect::<Vec<_>>()
    }
    pub async fn remove(&mut self, guild_id: i64) {
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/support/guild_registry.py:170:8)
    }
    pub async fn sync_all(&mut self, guilds: &Value) {
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/support/guild_registry.py:177:8)
        let mut seen: HashSet<String> = std::collections::HashSet::new();
        for guild in {
            let __v = (guilds);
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
        } {
            let mut guild_id = guild
                .get("id")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            if !({
                let _ = &guild_id;
                false
            }) || {
                let _ = &guild_id;
                false
            } {
                continue;
            }
            {
                seen.insert(format!("{}", guild_id));
            };
            (self.record(&guild)).await;
        }
        for key in current.into_iter().collect::<Vec<_>>() {
            if !seen.contains(&key) {
                (self.remove((key as i64))).await;
            }
        }
    }
}

pub fn __global__registry() -> &'static std::sync::Mutex<Option<GuildRegistry>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<GuildRegistry>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn get_registry() -> GuildRegistry {
    if __global__registry().lock().unwrap().clone().is_none() {
        *__global__registry().lock().unwrap() = Some(GuildRegistry::new(None, None));
    }
    __global__registry().lock().unwrap().clone().unwrap()
}

pub fn set_registry(registry: Option<GuildRegistry>) {
    *__global__registry().lock().unwrap() = registry;
}

fn main() {}
