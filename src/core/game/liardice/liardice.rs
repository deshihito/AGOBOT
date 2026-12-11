//! 「ライアーズダイス」（Perudo 系の伝統ダイスブラフゲーム）の純ロジック。
//!
//! ルール（AGO版 v1・適応は実装ログ参照）:
//! - 各自ダイス5個を伏せて振る（自分の出目だけ ephemeral で確認）。
//! - 手番の人は「場全体で（値）の目が（個数）個ある」と宣言する。
//!   次の人は宣言を上げるか、「嘘だ！」で全ダイスを公開して判定する。
//! - 1の目はワイルド（宣言した値として数える。1そのものの宣言では1だけ数える）。
//! - 宣言が本当なら指摘者が、嘘なら宣言者がダイスを1個失う。失った人が次の親。
//! - ダイスを全て失うと脱落。最後に残った1人の勝ち。
//!
//! 伝統ゲーム（パブリックドメイン）なのでルール自体の権利問題はない。

fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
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

// import random (mapped)

pub const DICE_START: i64 = 5;

pub fn count_matching(all_dice: Vec<i64>, face: i64) -> i64 {
    if face == 1 {
        return all_dice.iter().filter(|d| **d == 1).count() as i64;
    }
    all_dice.iter().filter(|d| **d == face || **d == 1).count() as i64
}

pub fn is_legal_raise(prev: Option<(i64, i64)>, new: (i64, i64)) -> bool {
    let (mut count, mut face) = new;
    if count < 1 || face < 1 || face > 6 {
        return false;
    }
    if prev.is_none() {
        return face != 1;
    }
    let (mut pcount, mut pface) = prev;
    if pface == 1 {
        if face == 1 {
            return count > pcount;
        }
        return count >= pcount * 2 + 1;
    }
    if face == 1 {
        return count >= __floordiv(pcount + 1, 2);
    }
    count > pcount || (count == pcount && face > pface)
}

// UNIMPLEMENTED: class LiarDiceGame: field `players` has no usable type annotation (from the __init__ parameter) (core/game/liardice/liardice.py:49:0)

fn main() {}
