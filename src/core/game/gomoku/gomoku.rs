//! 五目並べ（15×15）の純粋ロジックと脅威検出ベースの簡易 CPU。
//!
//! CPU の選点は決定的: ① 自分の五連完成 > ② 相手の五連阻止 >
//! ③ パターン評価（連の長さと両端の空き）で攻撃＋防御を最大化するマス。
//! 同点は中央に近い順→座標順で選ぶ。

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

pub const SIZE: i64 = 15;

pub fn __data_DIRECTIONS() -> &'static ((i64, i64), (i64, i64), (i64, i64), (i64, i64)) {
    static DATA: std::sync::OnceLock<((i64, i64), (i64, i64), (i64, i64), (i64, i64))> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| ((0, 1), (1, 0), (1, 1), (1, -1)))
}

// UNIMPLEMENTED: return type of `new_board` cannot be determined uniquely from its return statements (core/game/gomoku/gomoku.py:15:0)

pub fn opponent(player: String) -> String {
    if player == BLACK {
        WHITE
    } else {
        BLACK
    }
}

// UNIMPLEMENTED: function `_in` has unannotated parameter(s): r, c (core/game/gomoku/gomoku.py:23:0)

// UNIMPLEMENTED: function `line_run` has unannotated parameter(s): board, player, r, c, dr, dc (core/game/gomoku/gomoku.py:27:0)

// UNIMPLEMENTED: function `is_win_at` has unannotated parameter(s): board, player, r, c (core/game/gomoku/gomoku.py:38:0)

// UNIMPLEMENTED: function `winner` has unannotated parameter(s): board (core/game/gomoku/gomoku.py:50:0)

pub fn legal_moves(board: Option<Value>) -> Vec<(i64, i64)> {
    {
        let mut __out: Vec<_> = Vec::new();
        for r in (0..SIZE).collect::<Vec<i64>>().iter() {
            for c in (0..SIZE).collect::<Vec<i64>>().iter() {
                if (((board).as_ref().expect("NoneType is not subscriptable"))
                    .get((*r) as usize)
                    .unwrap_or_else(|| {
                        __xlate_raise("IndexError", "list index out of range".to_string())
                    })
                    .clone())
                .get((*c) as usize)
                .unwrap_or_else(|| {
                    __xlate_raise("IndexError", "list index out of range".to_string())
                })
                .clone()
                    == EMPTY
                {
                    __out.push(((*r), (*c)));
                }
            }
        }
        __out
    }
}

// UNIMPLEMENTED: function `is_full` has unannotated parameter(s): board (core/game/gomoku/gomoku.py:63:0)

// UNIMPLEMENTED: function `_pattern_score` has unannotated parameter(s): board, r, c (core/game/gomoku/gomoku.py:67:0)

// UNIMPLEMENTED: function `candidates` has unannotated parameter(s): board (core/game/gomoku/gomoku.py:91:0)

// UNIMPLEMENTED: function `choose_ai_move` has unannotated parameter(s): board (core/game/gomoku/gomoku.py:106:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (mut EMPTY, mut BLACK, mut WHITE) = (".".to_string(), "●".to_string(), "○".to_string());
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
