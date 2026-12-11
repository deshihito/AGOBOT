//! 神経衰弱: 裏向きのカード（ボタン）を 2 枚ずつめくって、同じ絵のペアを集めるゲーム。
//!
//! - スラッシュコマンドは増やさず、/game の「神経衰弱」から募集する（GameHub が start_recruit を呼ぶ）。
//! - カードは 24 枚（12 ペア）。Discord の 1 メッセージのボタン上限 25 個に収まるよう 5・5・5・5・4 で並べる。
//! - 1〜6 人。参加順に手番。そろえば得点してもう一度、外れたら少し見せてから裏に戻して次の人へ。
//! - 手番の時間切れでは core/autoplay.take_idle_turn で代わりにめくる（サーバー設定でオフなら手番を飛ばす）。
//! - 全部そろったら、ペアの数が一番多い人の勝ち（同点は全員勝ち）。
//!   勝利数は core/game/hub/party_ranking.py に記録する（2 人以上の勝負のときだけ。ひとり遊びは数えない）。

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
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
    }
}
fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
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

// import logging (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/shinkei/cog.py:15:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, safe_delete (core/game/shinkei/cog.py:17:0)

pub use crate::core::support::emojis::strip_leading_clock;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.shinkei.cog"))
}

pub use crate::core::support::messages::recruit_join_prompt;

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/shinkei/cog.py:22:0)

// project import `core.game.hub` resolved via crate::

pub const GAME_ID: &str = "shinkei";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 30;

pub const TURN_SECONDS: i64 = 30;

pub const REVEAL_SECONDS: i64 = 2;

pub const MIN_PLAYERS: i64 = 1;

pub const MAX_PLAYERS: i64 = 6;

pub const PAIRS: i64 = 12;

pub const ROW_SIZES: (i64, i64, i64, i64, i64) = (5, 5, 5, 5, 4);

pub const BACK: &str = "?";

// UNIMPLEMENTED: function `deal` has unannotated parameter(s): rng (core/game/shinkei/cog.py:40:0)

pub fn row_of(index: i64) -> i64 {
    let mut total = 0;
    for (row, size) in ROW_SIZES
        .into_iter()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        total += size;
        if index < total {
            return row;
        }
    }
    __xlate_raise("IndexError", format!("{}", index));
}

pub struct ShinkeiGame {
    pub players: Value,
    pub cards: Option<Value>,
    pub matched: Value,
    pub face_up: Vec<i64>,
    pub scores: Value,
    pub turn_index: i64,
    pub phase: String,
    pub turn_done: bool,
    pub message: Option<Value>,
    pub last_notice: Option<Value>,
}
impl ShinkeiGame {
    pub fn new(channel_id: Value, guild_id: Value, host_id: Value, cards: Value) -> Self {
        let mut __this = Self {
            players: serde_json::Value::Null,
            cards: None,
            matched: serde_json::Value::Null,
            face_up: Vec::new(),
            scores: serde_json::Value::Null,
            turn_index: 0i64,
            phase: String::new(),
            turn_done: false,
            message: None,
            last_notice: None,
        };
        // UNIMPLEMENTED: assignment target is unsupported (core/game/shinkei/cog.py:57:8)
        __this.players = serde_json::json!({});
        __this.cards = Some(serde_json::json!(__truthy(&cards) || todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")));
        __this.matched = serde_json::json!({});
        __this.face_up = vec![];
        __this.scores = serde_json::json!({});
        __this.turn_index = 0;
        __this.phase = "recruit".to_string();
        __this.turn_done = false;
        __this.message = None;
        __this.last_notice = None;
        __this
    }
    pub fn order(&mut self) {
        todo!("UNIMPLEMENTED: method `order` return type annotation has no Rust equivalent")
    }
    // UNIMPLEMENTED: return type of `current` cannot be determined uniquely from its return statements (core/game/shinkei/cog.py:74:4)
    pub fn finished(&mut self) -> bool {
        __len(&self.matched) == ((self.cards).len() as i64)
    }
    pub fn hidden(&mut self) {
        todo!("UNIMPLEMENTED: method `hidden` return type annotation has no Rust equivalent")
    }
    pub fn flip<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> String {
        todo!("UNIMPLEMENTED: method `flip` has unannotated parameter `uid`")
    }
    pub fn next_turn(&mut self) {
        self.face_up = vec![];
        self.turn_index = __pymod(self.turn_index + 1, ((self.order()).len() as i64));
    }
    pub fn winners(&mut self) {
        todo!("UNIMPLEMENTED: method `winners` return type annotation has no Rust equivalent")
    }
    pub fn score_text(&mut self) -> String {
        self.players
            .as_object()
            .unwrap()
            .iter()
            .into_iter()
            .filter_map(|__comp_item| {
                let (uid, m) = __comp_item.clone();
                Some(format!(
                    "{}{}: {}ペア",
                    if uid == self.current() && self.phase.as_str() == "playing" {
                        "> "
                    } else {
                        ""
                    },
                    m.mention,
                    __str_of(&__get_or(&self.scores, uid, serde_json::json!(0)))
                ))
            })
            .join("\n")
    }
}

// UNIMPLEMENTED: class CardButton: inheritance from discord.ui.Button is not supported in v1 (core/game/shinkei/cog.py:115:0)

// UNIMPLEMENTED: class BoardView: inheritance from GamePanelView is not supported in v1 (core/game/shinkei/cog.py:131:0)

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (core/game/shinkei/cog.py:153:0)

// UNIMPLEMENTED: class Shinkei: inheritance from commands.Cog is not supported in v1 (core/game/shinkei/cog.py:177:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/shinkei/cog.py:442:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
        let mut SYMBOLS = "ABCDEFGHIJKL"
            .chars()
            .map(|__c| __c.to_string())
            .collect::<Vec<_>>();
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
