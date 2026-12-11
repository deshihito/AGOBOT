//! じゃんけん: チャンネルのみんなで（または Bot と）遊ぶじゃんけん。
//!
//! - スラッシュコマンドは増やさず、/game の「じゃんけん」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 手はボタンで選び、返事は本人にだけ見える（ephemeral）。全員そろうか時間切れで一斉に公開する。
//! - 参加者が 1 人だけなら Bot が相手になる。
//! - 3 種類の手がそろう／全員同じ手のときは「あいこ」で、同じ人でもう一度。
//!   勝った手の人だけが残り、最後の 1 人が勝ち。時間内に出さなかった人は負け。
//! - 勝利数は core/game/hub/party_ranking.py に記録する（人間 2 人以上の勝負のときだけ。Bot 戦は数えない）。
//! - 放置した人の手を代わりに出す共通の仕組み（Lunancy さん担当）ができたら ``auto_hand`` を差し替えて使える。
//! - 賭け金は開始時に参加者から預かり、精算までメモリ上の ``escrow`` に置かれる。
//!   預かりは都度 data/janken_escrow.json の台帳にも記録し、精算前に Bot が
//!   再起動したら起動時に台帳から全額返金する（ポーカーのチップ台帳と同じ考え方）。

use std::collections::HashMap;

use std::path::PathBuf;

use serde_json::Value;

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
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

// import asyncio (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import pathlib (mapped)

pub use crate::core::support::emojis::CROCK;

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/janken/cog.py:24:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): INSUFFICIENT (core/game/janken/cog.py:25:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, safe_delete (core/game/janken/cog.py:28:0)

// project import `core.support` resolved via crate::

pub use crate::core::support::messages::recruit_join_prompt;

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/janken/cog.py:31:0)

// project import `core.game.hub` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.janken.cog"))
}

pub const GAME_ID: &str = "janken";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 30;

pub const HAND_SECONDS: i64 = 20;

pub const MAX_PLAYERS: i64 = 10;

pub const MAX_ROUNDS: i64 = 20;

pub const BOT_ID: i64 = 0;

pub const HANDS: (&str, &str, &str) = ("rock", "scissors", "paper");

pub const HAND_LABELS: &[(&str, &str)] = &[
    ("rock", "✊ グー"),
    ("scissors", "✌ チョキ"),
    ("paper", "✋ パー"),
];

pub const BEATS: &[(&str, &str)] = &[
    ("rock", "scissors"),
    ("scissors", "paper"),
    ("paper", "rock"),
];

// UNIMPLEMENTED: function `judge` has unannotated parameter(s): choices (core/game/janken/cog.py:52:0)

// UNIMPLEMENTED: function `auto_hand` has unannotated parameter(s): rng (core/game/janken/cog.py:62:0)

pub fn escrow_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"JANKEN_ESCROW_PATH").ok()).clone();
        if __v.is_some() {
            __v
        } else {
            crate::core::support::data_paths::data_path("janken_escrow.json".to_string())
        }
    })
}

pub struct EscrowLedger {
    pub path: PathBuf,
    pub data: Value,
}
impl EscrowLedger {
    pub fn new(path: Value) -> Self {
        let mut __this = Self {
            path: std::path::PathBuf::new(),
            data: serde_json::Value::Null,
        };
        __this.path = if __truthy(&path) {
            std::path::PathBuf::from(path)
        } else {
            escrow_path()
        };
        __this.data = serde_json::json!({});
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<()> {
                    let mut raw = serde_json::from_str::<serde_json::Value>(
                        &std::fs::read_to_string(&__this.path).unwrap(),
                    )
                    .unwrap();
                    if (raw.is_object()) {
                        for (ch, entry) in raw.as_object().unwrap().iter() {
                            if !(entry.is_object()) {
                                continue;
                            }
                            let mut wager =
                                (__get_or(&entry, "wager", serde_json::json!(0)) as i64);
                            let mut users = __get_or(&entry, "users", serde_json::json!(vec![]))
                                .as_array()
                                .into_iter()
                                .flat_map(|__a| __a.iter().cloned())
                                .filter(|u| (u as i64) > 0)
                                .map(|u| (u as i64))
                                .collect::<Vec<_>>();
                            if {
                                let __v = (wager > 0).clone();
                                if __v {
                                    users
                                } else {
                                    __v
                                }
                            } {
                                __this.data[format!("{}", ch)] = serde_json::json!(
                                    serde_json::json!({ "guild_id": (__get_or(&entry, "guild_id", serde_json::json!(0)) as i64), "wager": wager, "users": users })
                                );
                            }
                        }
                    }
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
                        if __xlate_exc_matches(&__exc, "FileNotFoundError") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> { None },
                            ));
                            match __h_res_3 {
                                Ok(__hr) => {
                                    __try_ret_1 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_2 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    __data_logger().exception(&format!("{}", "janken: 預かり台帳の読み込みに失敗しました（空として開始）"));
                                    None
                                },
                            ));
                            match __h_res_4 {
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
                return;
            }
        }
        __this
    }
    pub fn _save(&mut self) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_6: Option<()> = None;
            let mut __try_pend_7: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_5 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    {
                        match std::fs::create_dir_all(
                            &self
                                .path
                                .parent()
                                .unwrap_or(std::path::Path::new(""))
                                .to_path_buf(),
                        ) {
                            Ok(()) => (),
                            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                            Err(__e) => __xlate_raise("OSError", __e.to_string()),
                        }
                    };
                    let mut tmp = self.path.with_extension(".tmp".trim_start_matches('.'));
                    std::fs::write(&tmp, &serde_json::to_string(&self.data).unwrap()).unwrap();
                    {
                        std::fs::rename(&tmp, &self.path).unwrap();
                        std::path::PathBuf::from(&self.path)
                    };
                    None
                }));
            match __try_res_5 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_6 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "janken: 預かり台帳の保存に失敗しました"
                                    ));
                                    None
                                },
                            ));
                            match __h_res_8 {
                                Ok(__hr) => {
                                    __try_ret_6 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_7 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_7 = Some(__payload);
                        }
                    } else {
                        __try_pend_7 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_7 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_6 {
                return;
            }
        }
    }
    pub fn record<__T0, __T1, __T2, __T3>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
    ) {
        todo!("UNIMPLEMENTED: method `record` has unannotated parameter `channel_id`")
    }
    pub fn remove_user<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `remove_user` has unannotated parameter `channel_id`")
    }
    pub fn clear_channel<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `clear_channel` has unannotated parameter `channel_id`")
    }
    pub fn entries(&mut self) -> HashMap<i64, Value> {
        self.data.as_object().unwrap().iter().into_iter().filter_map(|__comp_item| { let (ch, e) = __comp_item.clone(); if e["users"] { Some(((ch as i64), serde_json::json!({ "guild_id": e["guild_id"], "wager": e["wager"], "users": e["users"].into_iter().collect::<Vec<_>>() }))) } else { None } }).collect::<std::collections::HashMap<_, _>>()
    }
}

pub struct JankenGame {
    pub players: Value,
    pub alive: Vec<Value>,
    pub choices: Value,
    pub phase: String,
    pub round: i64,
    pub log: Vec<Value>,
    pub wager: i64,
    pub escrow: Vec<Value>,
    pub last_reveal: Option<Value>,
}
impl JankenGame {
    pub fn new(channel_id: i64, guild_id: i64, host_id: i64) -> Self {
        let mut __this = Self {
            players: serde_json::Value::Null,
            alive: Vec::new(),
            choices: serde_json::Value::Null,
            phase: String::new(),
            round: 0i64,
            log: Vec::new(),
            wager: 0i64,
            escrow: Vec::new(),
            last_reveal: None,
        };
        // UNIMPLEMENTED: assignment target is unsupported (core/game/janken/cog.py:150:8)
        __this.players = serde_json::json!({});
        __this.alive = vec![];
        __this.choices = serde_json::json!({});
        __this.phase = "recruit".to_string();
        __this.round = 0;
        __this.log = vec![];
        __this.wager = 0;
        __this.escrow = vec![];
        __this.last_reveal = None;
        __this
    }
    pub fn vs_bot(&mut self) -> bool {
        self.players.get(&BOT_ID).is_some()
    }
    pub fn name<__T0>(&mut self, __arg0: __T0) -> String {
        todo!("UNIMPLEMENTED: method `name` has unannotated parameter `uid`")
    }
}

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (core/game/janken/cog.py:169:0)

// UNIMPLEMENTED: return type of `_janken_join_hook` cannot be determined uniquely from its return statements (core/game/janken/cog.py:192:0)

// UNIMPLEMENTED: class HandPanel: inheritance from GamePanelView is not supported in v1 (core/game/janken/cog.py:201:0)

// UNIMPLEMENTED: class Janken: inheritance from commands.Cog is not supported in v1 (core/game/janken/cog.py:236:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/janken/cog.py:446:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
        let mut HandView = HandPanel;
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
