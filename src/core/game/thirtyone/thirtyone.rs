//! 31ゲーム（カウントゲーム）の純粋ロジック。
//!
//! 順番に 1〜3 個ずつ数字を数え進める。自分の番で「31」を口にした人が脱落し、
//! カウントは 0 から仕切り直す。最後の 1 人が勝者。
//! 2 人のときは、31 を言った相手ではない方がそのまま勝者になる。

use serde_json::Value;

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

// from __future__ import annotations (compile-time only)

pub const TARGET: i64 = 31;

pub const MAX_STEP: i64 = 3;

#[derive(Clone, Debug, serde::Serialize)]
pub struct ThirtyOneGame {
    pub players: Option<Value>,
    pub alive: Option<Value>,
    pub total: i64,
    pub turn_index: Option<Value>,
    pub eliminated: Vec<Value>,
    pub last_said: Option<Value>,
    pub finished: bool,
    pub winner: Option<Value>,
}
impl ThirtyOneGame {
    pub fn __xlate_placeholder() -> Self {
        Self {
            players: None,
            alive: None,
            total: 0i64,
            turn_index: None,
            eliminated: Vec::new(),
            last_said: None,
            finished: false,
            winner: None,
        }
    }
    pub fn new(player_ids: Value) -> Self {
        let mut __this = Self {
            players: None,
            alive: None,
            total: 0i64,
            turn_index: None,
            eliminated: Vec::new(),
            last_said: None,
            finished: false,
            winner: None,
        };
        let mut ids = {
            let __v = (player_ids);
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
        .collect::<Vec<_>>();
        if !({
            let __cmp_0 = ((ids).len() as i64);
            (2 <= __cmp_0) && (__cmp_0 <= 8)
        }) {
            __xlate_raise("ValueError", format!("{}", "31ゲームは2〜8人です"));
        }
        __this.players = Some(serde_json::to_value(&(ids)).unwrap());
        __this.alive =
            Some(serde_json::to_value(&(ids.iter().cloned().collect::<Vec<_>>())).unwrap());
        __this.total = 0;
        __this.turn_index = Some(serde_json::to_value(&(0)).unwrap());
        __this.eliminated = Vec::<serde_json::Value>::new();
        __this.last_said = Some(serde_json::Value::Array(vec![]));
        __this.finished = false;
        __this.winner = None;
        __this
    }
    pub fn current(&mut self) -> Option<Value> {
        if self.finished {
            return { None };
        }
        Some(self.alive[__pymod(self.turn_index, ((self.alive).len() as i64))])
    }
    pub fn apply(&mut self, step: i64) -> Value {
        if self.finished {
            __xlate_raise("ValueError", format!("{}", "ゲームは終了しています"));
        }
        if !({
            let __cmp_1 = step;
            (1 <= __cmp_1) && (__cmp_1 <= MAX_STEP)
        }) {
            __xlate_raise("ValueError", format!("{}", "1〜3個までです"));
        }
        let mut player = self.current();
        let mut said = (self.total + 1..self.total + step + 1)
            .collect::<Vec<i64>>()
            .iter()
            .cloned()
            .collect::<Vec<_>>();
        self.last_said = Some(serde_json::to_value(&(said)).unwrap());
        let mut hit31 = said.contains(&(TARGET));
        let mut eliminated = ();
        if hit31 {
            eliminated = player;
            self.eliminated.push((player.clone()).unwrap());
            let mut idx = self.alive.index(player);
            self.alive.pop(idx);
            self.total = 0;
            if ((self.alive).len() as i64) == 1 {
                self.finished = true;
                self.winner = Some(self.alive[0 as usize]);
                self.turn_index = Some(serde_json::to_value(&(0)).unwrap());
            } else {
                self.turn_index = Some(
                    serde_json::to_value(&(__pymod(idx, ((self.alive).len() as i64)))).unwrap(),
                );
            }
        } else {
            self.total += step;
            self.turn_index = __pymod(self.turn_index + 1, ((self.alive).len() as i64));
        }
        serde_json::Value::Object(
            vec![
                (
                    ("player").to_string(),
                    serde_json::to_value(&(player)).unwrap(),
                ),
                (("said").to_string(), serde_json::to_value(&(said)).unwrap()),
                (
                    ("hit31").to_string(),
                    serde_json::to_value(&(hit31)).unwrap(),
                ),
                (
                    ("eliminated").to_string(),
                    serde_json::to_value(&(eliminated)).unwrap(),
                ),
                (
                    ("winner").to_string(),
                    serde_json::to_value(&(self.winner)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
}

fn main() {}
