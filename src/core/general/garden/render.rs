//! 植物栽培の庭画像（PIL 描画）。
//!
//! 3鉢を横に並べ、種類×成長段階で絵が変わる1枚絵を返す。段階の差が
//! 一目で分かることを優先し、装飾は最小限のフラットな描画に留める。
//! フォントは盤面画像・fujo 分析と同じリポジトリ同梱 font.ttf。
//! 個体ごとの見た目のばらつきは planted_at を種にした決定的な乱数で出す
//! （同じ植物は開くたびに同じ姿になる）。

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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

// import io (mapped)

// import math (mapped)

// import random (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// project import `core.support` resolved via crate::

// project import `core.general.garden` resolved via crate::

pub const WIDTH: i64 = 1080;

pub const HEIGHT: i64 = 470;

pub fn __data_CELL() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __floordiv(WIDTH, crate::core::general::garden::garden::POT_COUNT))
}

pub const GROUND_Y: i64 = 412;

pub const SOIL_Y: i64 = 330;

pub const _BG: (i64, i64, i64) = (247, 243, 232);

pub const _GROUND: (i64, i64, i64) = (222, 210, 182);

pub const _POT_BODY: (i64, i64, i64) = (198, 106, 66);

pub const _POT_RIM: (i64, i64, i64) = (168, 82, 47);

pub const _POT_DARK: (i64, i64, i64) = (146, 68, 38);

pub const _SOIL: (i64, i64, i64) = (96, 66, 44);

pub const _TRUNK: (i64, i64, i64) = (110, 76, 48);

pub const _TRUNK_DARK: (i64, i64, i64) = (88, 58, 36);

pub const _LEAF: (i64, i64, i64) = (84, 166, 84);

pub const _LEAF_DARK: (i64, i64, i64) = (58, 138, 66);

pub const _LEAF_LIGHT: (i64, i64, i64) = (122, 190, 110);

pub const _GRASS: (i64, i64, i64) = (74, 160, 80);

pub const _FRUIT: (i64, i64, i64) = (226, 72, 61);

pub const _FLOWER: (i64, i64, i64) = (245, 197, 66);

pub const _TEXT: (i64, i64, i64) = (62, 54, 44);

pub const _TEXT_SUB: (i64, i64, i64) = (122, 110, 94);

// UNIMPLEMENTED: return type of `_font` cannot be determined uniquely from its return statements (core/general/garden/render.py:47:0)

// UNIMPLEMENTED: function `_centered` has unannotated parameter(s): draw, font, fill (core/general/garden/render.py:56:0)

// UNIMPLEMENTED: function `_draw_pot` has unannotated parameter(s): draw (core/general/garden/render.py:61:0)

// UNIMPLEMENTED: function `_draw_seed` has unannotated parameter(s): draw (core/general/garden/render.py:83:0)

// UNIMPLEMENTED: function `_draw_sprout` has unannotated parameter(s): draw, rng (core/general/garden/render.py:89:0)

// UNIMPLEMENTED: function `_draw_grass` has unannotated parameter(s): draw, rng (core/general/garden/render.py:97:0)

// UNIMPLEMENTED: function `_draw_tree` has unannotated parameter(s): draw, rng (core/general/garden/render.py:115:0)

pub fn _bonsai_trunk_points(r#trait: String, cx: f64, base_y: f64, height: f64) -> Vec<(f64, f64)> {
    let mut steps = 24;
    let mut points = vec![];
    for i in 0..steps + 1 {
        let mut t = __truediv((i as f64), (steps as f64));
        let mut y = base_y - height * t;
        if r#trait.as_str() == "斜幹" {
            let mut x = cx + (34.0 * t as f64);
        } else if r#trait.as_str() == "曲幹" {
            let mut x = cx + (26.0 * (t * std::f64::consts::PI * 1.6 as f64).sin() as f64);
        } else if r#trait.as_str() == "懸崖" {
            if t < 0.3 {
                let mut x = cx + (20.0 * __truediv(t, 0.3) as f64);
                y = base_y - height * 0.34 * __truediv(t, 0.3);
            } else {
                let mut s = __truediv(t - 0.3, 0.7);
                let mut x = cx + 20.0 + (44.0 * s as f64);
                y = base_y - height * 0.34 + height * 0.95 * s * s;
            }
        } else {
            let mut x = cx + (3.0 * (t * 5.0 as f64).sin() as f64);
        }
        points.push((x, y));
    }
    points
}

// UNIMPLEMENTED: function `_draw_bonsai` has unannotated parameter(s): draw, rng, plant (core/general/garden/render.py:167:0)

// UNIMPLEMENTED: function `_pot_label` has unannotated parameter(s): plant (core/general/garden/render.py:205:0)

// UNIMPLEMENTED: function `render_garden_png` has unannotated parameter(s): pots (core/general/garden/render.py:217:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _FONT_PATH = crate::core::support::data_paths::repo_root().join("font.ttf");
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
