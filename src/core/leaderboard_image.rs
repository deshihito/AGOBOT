//! リーダーボード共通の画像レンダラ（白基調テーマで統一）。
//!
//! EXPランキング盤面（PR #566）で確立した「盤面は画像、操作はボタンに分離」
//! のパターンを、コイン/資産/RTA/ゲーム/生存確認などの各ランキングへ
//! 横展開するための共通基盤。描画は PIL の純関数で、再描画は
//! core.game.hub.board_image.render_cached の LRU で抑える（Pi 負荷対策）。
//!
//! テーマ（白基調）:
//! - 背景はごく薄いグレー、行は白カード＋薄い境界と影で浮かせる。
//! - 1〜3位は金・銀・銅のアクセント、進捗バーや見出し線はボードごとの
//!   アクセントカラーで識別する。
//! - 先頭セクションは（行があれば）1位中央・2位左・3位右の表彰台にする。

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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

// import hashlib (mapped)

// import io (mapped)

// UNIMPLEMENTED: import `unicodedata` has no Rust mapping (core/leaderboard_image.py:19:0)

// import dataclasses (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/leaderboard_image.py:22:0)

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): FONT_PATH, render_cached (core/leaderboard_image.py:24:0)

pub const BOARD_W: i64 = 1000;

pub const HEADER_H: i64 = 68;

pub const PODIUM_H: i64 = 304;

pub const ROW_H: i64 = 92;

pub const SECTION_H: i64 = 52;

pub const BG: (i64, i64, i64) = (246, 247, 250);

pub const CARD: (i64, i64, i64) = (255, 255, 255);

pub const CARD_BORDER: (i64, i64, i64) = (221, 225, 233);

pub const SHADOW: (i64, i64, i64) = (230, 233, 240);

pub const INK: (i64, i64, i64) = (27, 31, 42);

pub const MUTE: (i64, i64, i64) = (107, 114, 130);

pub const TRACK: (i64, i64, i64) = (231, 234, 241);

pub const MEDAL_FILLS: &[(i64, (i64, i64, i64))] = &[
    (1, (245, 197, 66)),
    (2, (203, 213, 225)),
    (3, (232, 168, 110)),
];

pub const MEDAL_INK: (i64, i64, i64) = (74, 56, 10);

pub const RANK_INKS: &[(i64, (i64, i64, i64))] = &[
    (1, (184, 134, 11)),
    (2, (119, 130, 148)),
    (3, (176, 106, 54)),
];

pub const DEFAULT_ACCENT: (i64, i64, i64) = (88, 101, 242);

#[derive(Clone, Debug, PartialEq)]
pub struct BoardRow {
    pub name: String,
    pub value: String,
    pub user_id: Option<i64>,
    pub sub: String,
    pub bar: Option<f64>,
}
impl std::fmt::Display for BoardRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "BoardRow(")?;
        write!(
            __f,
            "name='{}'",
            self.name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "value='{}'",
            self.value.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "user_id={:?}", self.user_id)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "sub='{}'",
            self.sub.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "bar={:?}", self.bar)?;
        write!(__f, ")")
    }
}
impl BoardRow {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            value: String::new(),
            user_id: None,
            sub: String::new(),
            bar: None,
        }
    }
    pub fn new(
        name: String,
        value: String,
        user_id: Option<i64>,
        sub: String,
        bar: Option<f64>,
    ) -> Self {
        Self {
            name,
            value,
            user_id,
            sub,
            bar,
        }
    }
}

// UNIMPLEMENTED: function `fmt_int` has unannotated parameter(s): value (core/leaderboard_image.py:58:0)

// UNIMPLEMENTED: return type of `_font` cannot be determined uniquely from its return statements (core/leaderboard_image.py:72:0)

// UNIMPLEMENTED: function `_text_w` has unannotated parameter(s): draw, font (core/leaderboard_image.py:81:0)

pub fn _has_ink(text: String) -> bool {
    let mut font = _font(32);
    let mut probe = ImageDraw.Draw(Image.new("L", (8, 8), 0));
    let mut bbox = probe.textbbox((0, 0), text);
    let mut canvas = Image.new(
        "L",
        (
            std::cmp::max(1, bbox[2 as usize] - bbox[0 as usize]) + 4,
            std::cmp::max(1, bbox[3 as usize] - bbox[1 as usize]) + 4,
        ),
        0,
    );
    ImageDraw
        .Draw(canvas)
        .text((2 - bbox[0 as usize], 2 - bbox[1 as usize]), text);
    canvas.getextrema()[1 as usize] > 0
}

// UNIMPLEMENTED: function `board_safe_name` has unannotated parameter(s): name (core/leaderboard_image.py:98:0)

// UNIMPLEMENTED: function `fit_text` has unannotated parameter(s): draw, font (core/leaderboard_image.py:111:0)

pub const _PLACEHOLDER_COLORS: (
    (i64, i64, i64),
    (i64, i64, i64),
    (i64, i64, i64),
    (i64, i64, i64),
    (i64, i64, i64),
    (i64, i64, i64),
    (i64, i64, i64),
    (i64, i64, i64),
) = (
    (88, 101, 242),
    (235, 69, 158),
    (87, 178, 115),
    (250, 166, 26),
    (32, 167, 201),
    (155, 89, 182),
    (231, 76, 60),
    (52, 152, 219),
);

// UNIMPLEMENTED: function placeholder_avatar: return type annotation has no Rust equivalent in v1 (core/leaderboard_image.py:131:0)

// UNIMPLEMENTED: function circle_avatar: return type annotation has no Rust equivalent in v1 (core/leaderboard_image.py:146:0)

// UNIMPLEMENTED: function `draw_bar` has unannotated parameter(s): draw, color (core/leaderboard_image.py:172:0)

// UNIMPLEMENTED: function `_darken` has unannotated parameter(s): color (core/leaderboard_image.py:181:0)

// UNIMPLEMENTED: function `_tint` has unannotated parameter(s): color (core/leaderboard_image.py:185:0)

// UNIMPLEMENTED: function `_card_rect` has unannotated parameter(s): draw, box, fill, border (core/leaderboard_image.py:190:0)

// UNIMPLEMENTED: function `_medal` has unannotated parameter(s): draw (core/leaderboard_image.py:200:0)

// UNIMPLEMENTED: function `_version_of` has unannotated parameter(s): sections, avatars (core/leaderboard_image.py:216:0)

// UNIMPLEMENTED: function `render_leaderboard_png` has unannotated parameter(s): sections, accent, highlight_user_id, avatars (core/leaderboard_image.py:230:0)

// UNIMPLEMENTED: function `_draw_leaderboard` has unannotated parameter(s): title, sections, accent, subtitle, podium, highlight_user_id, avatars, empty_text (core/leaderboard_image.py:250:0)

// UNIMPLEMENTED: function `_draw_podium` has unannotated parameter(s): draw, img, top_rows, y, avatars, highlight_user_id, accent (core/leaderboard_image.py:305:0)

// UNIMPLEMENTED: function `_draw_row` has unannotated parameter(s): draw, img, row, rank, y, avatars, highlight_user_id, accent (core/leaderboard_image.py:347:0)

// UNIMPLEMENTED: function `fetch_avatar_bytes` has unannotated parameter(s): bot, user_ids (core/leaderboard_image.py:383:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _BOARD_FONT_PATH = __truediv(
            (__truediv(
                (__truediv((FONT_PATH.parent as f64), ("assets" as f64)) as f64),
                ("fonts" as f64),
            ) as f64),
            ("MPLUSRounded1c-Regular.ttf" as f64),
        );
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
