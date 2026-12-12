//! EXPランキングの集計と盤面/カード画像の描画。
//!
//! 集計（軸別ソート・全体合算・ページング・ライバル計算）は純関数として
//! 切り出し、盤面の描画は共通リーダーボード基盤 core.leaderboard_image
//! （白基調テーマ）に寄せる。個人ランクカードも同じ白基調で描く。
//! 再描画は board_image.render_cached の LRU で抑える（Pi 負荷対策）。

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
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

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/exp/exp_board.py:13:0)

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached (core/general/exp/exp_board.py:15:0)

pub use crate::core::leaderboard_image::BoardRow;
pub use crate::core::leaderboard_image::BG;
pub use crate::core::leaderboard_image::BOARD_W;
pub use crate::core::leaderboard_image::HEADER_H;
pub use crate::core::leaderboard_image::INK;
pub use crate::core::leaderboard_image::MUTE;
pub use crate::core::leaderboard_image::PODIUM_H;
pub use crate::core::leaderboard_image::ROW_H;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): circle_avatar, draw_bar, fit_text, render_leaderboard_png (core/general/exp/exp_board.py:16:0)

// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): _font, _text_w (core/general/exp/exp_board.py:20:0)

pub use crate::core::general::common::CHAT_EXP_BASE;
pub use crate::core::general::common::CHAT_EXP_RATIO;
pub use crate::core::general::common::VC_EXP_BASE;
pub use crate::core::general::common::VC_EXP_RATIO;

pub use crate::core::general::exp::exp::general_level;
pub use crate::core::general::exp::exp::level_from_exp;
// UNIMPLEMENTED: project import `exp` has unresolved symbol(s): _as_int (core/general/exp/exp_board.py:23:0)

pub const PAGE_SIZE: i64 = 10;

pub const AXES: (&str, &str, &str) = ("general", "chat", "vc");

pub const AXIS_LABELS: &[(&str, &str)] = &[("general", "総合"), ("chat", "チャット"), ("vc", "VC")];

pub const AXIS_ACCENTS: &[(&str, (i64, i64, i64))] = &[
    ("general", (169, 112, 220)),
    ("chat", (88, 150, 255)),
    ("vc", (72, 199, 142)),
];

pub const RANK_GOLD: (i64, i64, i64) = (184, 134, 11);

// UNIMPLEMENTED: function `_row_from` has unannotated parameter(s): user_id (core/general/exp/exp_board.py:42:0)

// UNIMPLEMENTED: function `build_rows` has unannotated parameter(s): data, guild_id (core/general/exp/exp_board.py:72:0)

pub fn paginate(rows: Vec<Value>, page: i64, per_page: i64) -> (Vec<Value>, i64, i64) {
    let mut total_pages = std::cmp::max(
        1,
        __floordiv(((rows).len() as i64) + per_page - 1, per_page),
    );
    page = std::cmp::min(std::cmp::max((page as i64), 0), total_pages - 1);
    let mut start = page * per_page;
    (
        __xlate_slice_vec(
            &rows,
            Some(start as i64),
            Some(start + per_page as i64),
            None,
        ),
        total_pages,
        page,
    )
}

// UNIMPLEMENTED: function `find_rank` has unannotated parameter(s): user_id (core/general/exp/exp_board.py:129:0)

// UNIMPLEMENTED: function `rival_info` has unannotated parameter(s): user_id (core/general/exp/exp_board.py:141:0)

pub fn top_clan(clans: Vec<Value>) -> Option<Value> {
    let mut best = ();
    for clan in {
        let __v = (clans).clone();
        if !__v.is_empty() {
            __v
        } else {
            {
                let __src: Vec<String> = (vec![]);
                __src
                    .into_iter()
                    .map(|__x| serde_json::to_value(&(__x)).unwrap())
                    .collect::<Vec<Value>>()
            }
        }
    } {
        if !(clan.is_object()) {
            continue;
        }
        if best.is_none()
            || _as_int(__get(&clan, "total_points"), 0) > _as_int(best.get("total_points"), 0)
        {
            best = clan;
        }
    }
    {
        let _ = (best);
        None
    }
}

// UNIMPLEMENTED: function `render_board_png` has unannotated parameter(s): highlight_user_id (core/general/exp/exp_board.py:173:0)

pub fn render_card_png(
    user_id: i64,
    name: String,
    avatar_bytes: Option<Vec<u8>>,
    chat_exp: i64,
    vc_exp: i64,
    server_rank: Option<i64>,
    global_rank: Option<i64>,
) -> Vec<u8> {
    let mut key = (
        "exp-card".to_string(),
        user_id,
        name,
        chat_exp,
        vc_exp,
        server_rank,
        global_rank,
    );
    render_cached(key, || {
        _render_card(
            user_id,
            name,
            avatar_bytes,
            chat_exp,
            vc_exp,
            server_rank,
            global_rank,
        )
    })
}

// UNIMPLEMENTED: function `_render_card` has unannotated parameter(s): user_id, name, avatar_bytes, chat_exp, vc_exp, server_rank, global_rank (core/general/exp/exp_board.py:220:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (mut CARD_W, mut CARD_H) = (1000, 400);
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
