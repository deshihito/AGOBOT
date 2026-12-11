//! UNO の盤面と手札を PIL で描く純関数群。
//!
//! 方針は core/game/hub/board_image.py と同じ（テキスト再現だと安っぽく
//! なる盤面は画像化する）。Discord オブジェクトには触れず、カード文字列と
//! プレイヤー情報だけを受け取って PNG の bytes を返すので単体テストできる。
//!
//! カード文字列の形式は core/game/uno/cog.py の UnoGame と同じ:
//!     "赤の5" / "青のSkip" / "黄のReverse" / "緑の+2" / "Wild" / "Wild+4"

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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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

// import io (mapped)

// UNIMPLEMENTED: import `functools` has no Rust mapping (core/game/uno/board.py:14:0)

// import pathlib (mapped)

pub use crate::core::paths::font_path;
// UNIMPLEMENTED: project import `core.paths` has unresolved symbol(s): DEFAULT_FONT_PATH, REPO_ROOT (core/game/uno/board.py:16:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/game/uno/board.py:18:0)

pub const _SS: i64 = 2;

pub const BG: (i64, i64, i64) = (24, 26, 32);

pub const FG: (i64, i64, i64) = (245, 245, 245);

pub const MUTE: (i64, i64, i64) = (168, 175, 188);

pub const TABLE: (i64, i64, i64) = (17, 84, 57);

pub const TABLE_EDGE: (i64, i64, i64) = (11, 58, 40);

pub const ACCENT: (i64, i64, i64) = (250, 204, 21);

pub const DANGER: (i64, i64, i64) = (220, 38, 38);

pub const CARD_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("赤", (214, 40, 49)),
    ("青", (30, 100, 200)),
    ("黄", (238, 178, 17)),
    ("緑", (24, 158, 76)),
];

pub const WILD_BASE: (i64, i64, i64) = (28, 28, 32);

pub const BOARD_FILENAME: &str = "uno_board.png";

pub const HAND_FILENAME: &str = "uno_hand.png";

// UNIMPLEMENTED: decorator `@lru_cache(maxsize=64)` is unsupported by default (core/game/uno/board.py:48:0)
// UNIMPLEMENTED: return type of `_font` cannot be determined uniquely from its return statements (core/game/uno/board.py:48:0)

pub fn _s(v: f64) -> i64 {
    (round(v * (_SS as f64)) as i64)
}

pub fn _safe_name(name: String) -> String {
    let mut out = vec![];
    for ch in format!("{}", {
        let __v = (name).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    })
    .chars()
    .map(|__c| __c.to_string())
    {
        let mut o = ord(ch);
        if o >= 126976
            || {
                let __cmp_0 = o;
                (8592 <= __cmp_0) && (__cmp_0 <= 11263)
            }
            || (8205, 65039, 65038).contains(&o)
            || o < 32
        {
            continue;
        }
        out.push(ch);
    }
    {
        let __v = (out.join("").trim().to_string()).clone();
        if !__v.is_empty() {
            __v
        } else {
            "プレイヤー"
        }
    }
}

// UNIMPLEMENTED: function `_fit_text` has unannotated parameter(s): draw, font (core/game/uno/board.py:77:0)

// UNIMPLEMENTED: function `_centered` has unannotated parameter(s): draw, font, fill (core/game/uno/board.py:85:0)

pub fn parse_card(card: String) -> (Option<String>, String) {
    if ("Wild", "Wild+4").contains(&card) {
        return ((), card);
    }
    if format!("{}", card).contains("の") {
        let (mut color, mut value) = {
            let __m = 1;
            if __m < 0 {
                format!("{}", card)
                    .split(&"の")
                    .map(|__s| __s.to_string())
                    .collect::<Vec<String>>()
            } else {
                format!("{}", card)
                    .splitn((__m + 1) as usize, &"の")
                    .map(|__s| __s.to_string())
                    .collect::<Vec<String>>()
            }
        };
        return (color, value);
    }
    ((), format!("{}", card))
}

// UNIMPLEMENTED: function `_draw_glyph` has unannotated parameter(s): draw (core/game/uno/board.py:107:0)

// UNIMPLEMENTED: function _oval_layer: return type annotation has no Rust equivalent in v1 (core/game/uno/board.py:135:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/uno/board.py:162:0)

pub fn board_height(player_count: i64) -> i64 {
    let mut rows = std::cmp::max(1, __floordiv(std::cmp::max(1, player_count) + 5, 6));
    484 + rows * 100 + (rows - 1) * 10 + 16
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/uno/board.py:235:0)

// UNIMPLEMENTED: function `_draw_direction` has unannotated parameter(s): d (core/game/uno/board.py:311:0)

// UNIMPLEMENTED: function `_draw_players` has unannotated parameter(s): d, img, players (core/game/uno/board.py:327:0)

// UNIMPLEMENTED: function `render_hand` has unannotated parameter(s): playable (core/game/uno/board.py:372:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _ROOT = REPO_ROOT;
        let mut _FONT_PATH = DEFAULT_FONT_PATH;
        let mut _DISPLAY_FONT_PATH = font_path("DelaGothicOne-Regular.ttf".to_string());
        let (mut BOARD_W, mut BOARD_H) = (1000, 600);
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
