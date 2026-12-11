//! ブラックジャックの盤面画像（PIL）レンダラ。
//!
//! 対局状態を「フェルト＋実物カード絵＋アバター＋合計バッジ」の1枚画像で
//! 見せるための純関数群。ゲームの判定・確率・配当は一切持たず、表示専用
//! （ロジックは core/game/gambling/gambling.py が正）。
//!
//! 情報開示規則（現行テキスト表示と厳密に一致させる）:
//! - ディーラーの伏せ札は裏面で描く。隠れている間は dealer_hand の
//!   先頭1枚しか描画に使わず、2枚目以降の値には一切触れない
//!   （画像から隠し情報が漏れないことをテストで担保する）。
//! - ディーラーの合計バッジは、伏せ札がある間は「見えている分の合計 + ?」
//!   とし、オープン後にだけ実合計を出す。
//!
//! AGO 側の作り替えポイント（競合UIの模倣にしない）:
//! - フェルトは紺→ティールのグラデーション＋金細線のテーブルアーク。
//! - カード裏面は紺地にティールのダイヤ格子＋金円に「AGO」の独自デザイン。
//! - 手札の値は gambling.py の値モデル（1〜10、A は 1）そのまま。
//!   スートは値と位置から決まる演出専用の飾りで、判定には無関係。

use std::collections::HashMap;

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
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
}

// from __future__ import annotations (compile-time only)

// import io (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/game/gambling/blackjack_image.py:25:0)

pub use crate::core::game::gambling::gambling::calc_total;

// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): _font, circle_avatar (core/game/gambling/blackjack_image.py:28:0)

pub const FILENAME: &str = "blackjack_board.png";

pub const BOARD_W: i64 = 1000;

pub const BOARD_H: i64 = 600;

pub const CARD_W: i64 = 118;

pub const CARD_H: i64 = 164;

pub const _CARD_GAP: i64 = 14;

pub const FELT_TOP: (i64, i64, i64) = (15, 23, 52);

pub const FELT_BOTTOM: (i64, i64, i64) = (7, 55, 62);

pub const FELT_ARC: (i64, i64, i64) = (52, 168, 158);

pub const GOLD: (i64, i64, i64) = (240, 200, 92);

pub const PAPER: (i64, i64, i64) = (250, 250, 247);

pub const CARD_BORDER: (i64, i64, i64) = (196, 202, 214);

pub const INK: (i64, i64, i64) = (24, 28, 40);

pub const SUIT_RED: (i64, i64, i64) = (198, 42, 60);

pub const BADGE_BG: (i64, i64, i64) = (10, 14, 28);

pub const BADGE_INK: (i64, i64, i64) = (240, 244, 252);

pub const LABEL_INK: (i64, i64, i64) = (214, 226, 238);

pub const WIN_INK: (i64, i64, i64) = (92, 224, 148);

pub const LOSE_INK: (i64, i64, i64) = (255, 110, 110);

pub const PUSH_INK: (i64, i64, i64) = (200, 208, 224);

pub const _BACK_BASE: (i64, i64, i64) = (18, 26, 58);

pub const _BACK_LINE: (i64, i64, i64) = (46, 140, 132);

pub const _SUITS: (&str, &str, &str, &str) = ("spade", "heart", "diamond", "club");

pub const _OUTCOME_TEXT: &[(&str, &str)] = &[
    ("win", "勝ち"),
    ("lose", "負け"),
    ("push", "引き分け"),
    ("bust", "バースト"),
];

pub fn card_rank_label(value: i64) -> String {
    value = (value as i64);
    if value == 1 {
        return "A".to_string();
    }
    format!("{}", value)
}

pub fn card_suit(value: i64, index: i64) -> String {
    _SUITS[__pymod(
        (value as i64) * 5 + (index as i64) * 3,
        ((_SUITS).len() as i64),
    ) as usize]
}

pub fn dealer_visible_total(dealer_hand: Vec<i64>) -> i64 {
    if !(!(dealer_hand).is_empty()) {
        return 0;
    }
    calc_total(
        __xlate_slice_vec(&dealer_hand, None, Some(1 as i64), None)
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
    )
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/gambling/blackjack_image.py:103:0)

pub fn player_badge_text(player_hand: Vec<i64>) -> String {
    format!(
        "{}",
        calc_total(player_hand.iter().cloned().collect::<Vec<_>>())
    )
}

pub fn format_delta(delta: i64) -> String {
    delta = (delta as i64);
    if delta == 0 {
        return "±0 AGO".to_string();
    }
    todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1")
}

// UNIMPLEMENTED: function `_draw_suit` has unannotated parameter(s): draw, color (core/game/gambling/blackjack_image.py:127:0)

// UNIMPLEMENTED: function `_draw_card_face` has unannotated parameter(s): draw (core/game/gambling/blackjack_image.py:171:0)

// UNIMPLEMENTED: function _card_back_tile: return type annotation has no Rust equivalent in v1 (core/game/gambling/blackjack_image.py:186:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/gambling/blackjack_image.py:213:0)

pub fn _hand_xs(count: i64) -> Vec<i64> {
    if count <= 0 {
        return vec![];
    }
    if count == 1 {
        return vec![__floordiv(BOARD_W - CARD_W, 2)];
    }
    let mut step = CARD_W + _CARD_GAP;
    let mut total_w = CARD_W + step * (count - 1);
    if total_w > _HAND_MAX_W {
        step = __floordiv(_HAND_MAX_W - CARD_W, count - 1);
        total_w = CARD_W + step * (count - 1);
    }
    let mut start = __floordiv(BOARD_W - total_w, 2);
    (0..count)
        .collect::<Vec<i64>>()
        .into_iter()
        .map(|i| start + step * i)
        .collect::<Vec<_>>()
}

// UNIMPLEMENTED: function _felt_background: return type annotation has no Rust equivalent in v1 (core/game/gambling/blackjack_image.py:241:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/gambling/blackjack_image.py:266:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _HAND_MAX_W = BOARD_W - 80;
        let mut _RED_SUITS = frozenset(("heart", "diamond"));
        let mut _OUTCOME_INK = HashMap::from([
            ("win".to_string(), WIN_INK),
            ("lose".to_string(), LOSE_INK),
            ("push".to_string(), PUSH_INK),
            ("bust".to_string(), LOSE_INK),
        ]);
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
