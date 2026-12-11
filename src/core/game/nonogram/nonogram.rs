//! ノノグラム（ピクロス）の絵柄・ヒント計算・盤面状態。
//!
//! 絵柄は同梱のピクセルアート（'#' が正解の塗りマス）。行・列のヒント数字は
//! 絵柄から自動計算する。プレイヤーの盤面は 未定0 / 塗り1 / バツ2 で持つ。
//! クリア判定は「塗りマスの集合が絵柄と一致すること」（バツは不問）。

use serde_json::Value;

fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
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

// from __future__ import annotations (compile-time only)

// import random (mapped)

pub const PATTERNS: &[(&str, &[(&str, &[&str])])] = &[
    (
        "5x5",
        &[
            ("ハート", &["01110", "11111", "11111", "01110", "00100"]),
            ("星", &["00100", "01110", "11111", "01110", "10101"]),
            ("家", &["00100", "01110", "11111", "01110", "01110"]),
            ("きのこ", &["01110", "11111", "00100", "00100", "01110"]),
            ("魚", &["01100", "11110", "11111", "11110", "01100"]),
            ("矢印", &["00100", "01100", "11111", "01100", "00100"]),
        ],
    ),
    (
        "8x8",
        &[
            (
                "ロケット",
                &[
                    "00011000", "00111100", "00111100", "01111110", "01111110", "00111100",
                    "01011010", "10000001",
                ],
            ),
            (
                "城",
                &[
                    "01010101", "01111110", "01111110", "01111110", "01111110", "01111110",
                    "01011010", "01111110",
                ],
            ),
            (
                "猫",
                &[
                    "01000010", "01100110", "01111110", "01111110", "00111100", "00111100",
                    "01111110", "00000000",
                ],
            ),
            (
                "船",
                &[
                    "00001000", "00001100", "00011110", "00001000", "10001001", "11011111",
                    "01111110", "00111100",
                ],
            ),
            (
                "木",
                &[
                    "00011000", "00111100", "01111110", "11111111", "00111100", "00011000",
                    "00011000", "00111100",
                ],
            ),
            (
                "笑顔",
                &[
                    "00111100", "01111110", "01011010", "01111110", "01111110", "01000010",
                    "00111100", "00000000",
                ],
            ),
        ],
    ),
];

pub const SIZES: (&str, &str) = ("5x5", "8x8");

// UNIMPLEMENTED: function `clues_for` has unannotated parameter(s): line (core/game/nonogram/nonogram.py:39:0)

pub struct NonogramPuzzle {
    pub size_key: String,
    pub name: String,
    pub solution: Vec<Vec<i64>>,
    pub n: i64,
    pub row_clues: Option<Value>,
    pub col_clues: Option<Value>,
}
impl NonogramPuzzle {
    pub fn new(size_key: String, name: String, rows: Value) -> Self {
        let mut __this = Self {
            size_key: String::new(),
            name: String::new(),
            solution: Vec::new(),
            n: 0i64,
            row_clues: None,
            col_clues: None,
        };
        __this.size_key = size_key;
        __this.name = name;
        __this.solution = rows
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .map(|row| {
                row.as_array()
                    .into_iter()
                    .flat_map(|__a| __a.iter().cloned())
                    .map(|ch| if ch.as_str() == Some("1") { 1 } else { 0 })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        __this.n = __len(&rows);
        __this.row_clues = Some(serde_json::json!(rows
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .map(|row| clues_for(row))
            .collect::<Vec<_>>()));
        __this.col_clues = Some(serde_json::json!((0..__this.n)
            .collect::<Vec<i64>>()
            .into_iter()
            .map(|c| clues_for(
                (0..__this.n)
                    .collect::<Vec<i64>>()
                    .into_iter()
                    .map(|r| rows
                        .get(r as usize)
                        .unwrap_or_else(|| __xlate_raise(
                            "IndexError",
                            "list index out of range".to_string()
                        ))
                        .clone()
                        .get(c as usize)
                        .unwrap_or_else(|| __xlate_raise(
                            "IndexError",
                            "list index out of range".to_string()
                        ))
                        .clone())
                    .join("")
            ))
            .collect::<Vec<_>>()));
        __this
    }
    pub fn pick<__T0, __T1>(__arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `pick` has unannotated parameter `rng`")
    }
}

// UNIMPLEMENTED: class NonogramBoard: field `n` has no usable type annotation (from the __init__ parameter) (core/game/nonogram/nonogram.py:70:0)

fn main() {}
