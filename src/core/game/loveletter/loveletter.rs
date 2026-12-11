//! ラブレター型カードゲーム（AGO オリジナル名称）の純粋ロジック。
//!
//! アゴ姫へ手紙を届ける宮廷が舞台。カードは全て AGO オリジナルの名前で、
//! 構成（16枚）と効果の型だけを古典的な小箱ゲームに倣う。
//!
//! - 1 門番（×5）: 相手の手札を当てる。当たれば相手は脱落
//! - 2 密偵（×2）: 相手の手札を見る
//! - 3 騎士（×2）: 相手と手札を見せ合い、数字の小さい方が脱落
//! - 4 侍女（×2）: 次の自分の番まで、他人のカードの対象にならない
//! - 5 道化（×2）: 指名した相手（自分も可）の手札を捨てさせ、1枚引かせる
//! - 6 王子（×2）: 指名した相手と手札を交換する
//! - 7 女伯爵（×1）: 道化か王子を手札に持っている間は必ず出さなければならない
//! - 8 アゴ姫（×1）: 捨てたら脱落
//!
//! ラウンド制で、先に規定数の「届いた手紙」（トークン）を集めた人が勝ち。
//! 規定数は人数で変わる（2人: 3、3人: 2、4人: 2）。最大6ラウンドで打ち切り、
//! その場合はトークン数→最終ラウンド勝者の順で決める。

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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
}

// from __future__ import annotations (compile-time only)

// import random (mapped)

pub const CARD_INFO: &[(i64, (&str, i64, &str))] = &[
    (1, ("門番", 5, "相手の手札（門番以外）を当てると相手が脱落")),
    (2, ("密偵", 2, "相手の手札を見る")),
    (3, ("騎士", 2, "相手と手札を見せ合い、小さい方が脱落")),
    (4, ("侍女", 2, "次の自分の番まで対象にならない")),
    (
        5,
        ("道化", 2, "相手（自分可）の手札を捨てさせ、1枚引かせる"),
    ),
    (6, ("王子", 1, "相手と手札を交換する")),
    (7, ("女伯爵", 1, "道化か王子を持っている間は必ず出す")),
    (8, ("アゴ姫", 1, "捨てたら脱落")),
];

pub const TARGET_TOKENS: &[(i64, i64)] = &[(2, 3), (3, 2), (4, 2)];

pub const MAX_ROUNDS: i64 = 6;

pub fn card_name(rank: i64) -> String {
    __xlate_str_index(
        &CARD_INFO
            .iter()
            .find(|(__k, _)| *__k == rank)
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank))),
        0 as i64,
    )
}

// UNIMPLEMENTED: function `build_deck` has unannotated parameter(s): rng (core/game/loveletter/loveletter.py:44:0)

// UNIMPLEMENTED: class LoveLetterGame: field `players` has no usable type annotation (from the __init__ parameter) (core/game/loveletter/loveletter.py:50:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut NEEDS_TARGET = std::collections::HashSet::from([1, 2, 3, 5, 6]);
        let mut SELF_TARGET_OK = std::collections::HashSet::from([5]);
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
