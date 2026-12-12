//! 31ゲーム（カウントゲーム）の純粋ロジック。
//!
//! 順番に 1〜3 個ずつ数字を数え進める。自分の番で「31」を口にした人が脱落し、
//! カウントは 0 から仕切り直す。最後の 1 人が勝者。
//! 2 人のときは、31 を言った相手ではない方がそのまま勝者になる。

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

// from __future__ import annotations (compile-time only)

pub const TARGET: i64 = 31;

pub const MAX_STEP: i64 = 3;

#[derive(Debug)]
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
        let mut ids = player_ids
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .collect::<Vec<_>>();
        if !({
            let __cmp_0 = ((ids).len() as i64);
            (2 <= __cmp_0) && (__cmp_0 <= 8)
        }) {
            __xlate_raise("ValueError", format!("{}", "31ゲームは2〜8人です"));
        }
        __this.players = Some(serde_json::json!(ids));
        __this.alive = Some(serde_json::json!(ids.into_iter().collect::<Vec<_>>()));
        __this.total = 0;
        __this.turn_index = Some(serde_json::json!(0));
        __this.eliminated = vec![];
        __this.last_said = Some(serde_json::json!(vec![]));
        __this.finished = false;
        __this.winner = None;
        __this
    }
    // UNIMPLEMENTED: return type of `current` cannot be determined uniquely from its return statements (core/game/thirtyone/thirtyone.py:29:4)
    pub fn apply<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `apply` return type annotation has no Rust equivalent")
    }
}

fn main() {}
