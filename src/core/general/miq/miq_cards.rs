//! MIQ のスタイル別レンダラ（トレカ・ネオン・ダーク・ポップ・パステル・チケット・ノート）。元 cogs/general.py から分割。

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}
fn __xlate_round_f64(__v: f64, __ndigits: Option<i64>) -> f64 {
    // Python round(): ties to even on the exact binary value.
    match __ndigits {
        None => {
            let __f = __v.floor();
            let __diff = __v - __f;
            if __diff < 0.5 {
                __f
            } else if __diff > 0.5 {
                __f + 1.0
            } else if (__f % 2.0).abs() == 0.0 {
                __f
            } else {
                __f + 1.0
            }
        }
        Some(__n) => {
            let __p = 10f64.powi(__n as i32);
            __xlate_round_f64(__v * __p, None) / __p
        }
    }
}
fn __xlate_divmod_i64(__a: i64, __b: i64) -> (i64, i64) {
    if __b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let __q = __floordiv(__a, __b);
    (__q, __a - __q * __b)
}
fn __xlate_ord(__s: &str) -> i64 {
    let mut __chars = __s.chars();
    match (__chars.next(), __chars.next()) {
        (Some(__c), None) => __c as i64,
        _ => __xlate_raise(
            "TypeError",
            format!(
                "ord() expected a character, but string of length {} found",
                __s.chars().count()
            ),
        ),
    }
}
fn __xlate_chr(__n: i64) -> String {
    match if (0..0x110000).contains(&__n) {
        char::from_u32(__n as u32)
    } else {
        None
    } {
        Some(__c) => __c.to_string(),
        None => __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string()),
    }
}

// from __future__ import annotations (compile-time only)

pub use crate::core::general::common::*;

pub use crate::core::general::miq::miq::_miq_display_text;
pub use crate::core::general::miq::miq::_miq_emoji_font_path;
pub use crate::core::general::miq::miq::_miq_fallback_fonts;
pub use crate::core::general::miq::miq::_miq_split_units;
pub use crate::core::general::miq::miq::_miq_unit_bases;
// UNIMPLEMENTED: project import `miq` has unresolved symbol(s): MIQ_NEW_H, MIQ_NEW_W, _miq_draw_name_units, _miq_draw_units_line, _miq_fit, _miq_fit_units, _miq_load_font, _miq_mix, _miq_open_avatar, _miq_render_emoji_unit, _miq_save_png, _miq_truncate_units, _miq_unit_font, _miq_unit_width, _miq_units_width, _miq_wrap_units (core/general/miq/miq_cards.py:6:0)

pub use crate::core::general::miq::miq_styles::_miq_special_font_path;
// UNIMPLEMENTED: project import `miq_styles` has unresolved symbol(s): _miq_circle_avatar, _miq_date_str, _miq_glow_lines, _miq_glow_lines_units, _miq_hash_int, _miq_heart, _miq_rng, _miq_rounded_avatar, _miq_star4, _miq_star5 (core/general/miq/miq_cards.py:14:0)

pub const _MIQ_CARD_RARITIES: (
    (i64, (i64, i64), f64, &str),
    (i64, (i64, i64), f64, &str),
    (i64, (i64, i64), f64, &str),
    (i64, (i64, i64), f64, &str),
) = (
    (70, (1, 3), 1.0, "normal"),
    (20, (3, 4), 1.6, "rare"),
    (7, (4, 5), 2.4, "super"),
    (3, (5, 5), 3.6, "ultra"),
);

pub const _MIQ_CARD_FRAME_STOPS: &[(&str, &[(i64, i64, i64)])] = &[
    (
        "normal",
        &[
            (255, 80, 120),
            (255, 170, 40),
            (250, 235, 90),
            (90, 220, 120),
            (70, 170, 255),
            (170, 100, 255),
        ],
    ),
    (
        "rare",
        &[
            (70, 140, 255),
            (60, 200, 255),
            (140, 240, 255),
            (80, 160, 255),
            (150, 120, 255),
            (50, 110, 240),
        ],
    ),
    (
        "super",
        &[
            (255, 216, 92),
            (255, 178, 40),
            (255, 242, 175),
            (232, 164, 32),
            (255, 205, 80),
            (214, 144, 24),
        ],
    ),
    (
        "ultra",
        &[
            (255, 40, 110),
            (255, 150, 0),
            (255, 255, 40),
            (40, 255, 110),
            (0, 190, 255),
            (190, 60, 255),
        ],
    ),
];

// UNIMPLEMENTED: function `_miq_pick_card_rarity` has unannotated parameter(s): rng (core/general/miq/miq_cards.py:39:0)

pub fn render_miq_card_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
    date_str: Option<String>,
) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq_cards.py:47:4)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !__v.is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !__v.is_empty() {
            __v
        } else {
            text
        }
    };
    // UNIMPLEMENTED: assignment target is unsupported (core/general/miq/miq_cards.py:53:4)
    let mut img = Image.new("RGB", (W, H), (26, 10, 46));
    let mut bd = ImageDraw.Draw(img);
    for yy in 0..H {
        bd.line(vec![(0, yy), (W, yy)]);
    }
    let mut sparkle_layer = Image.new("RGBA", (W, H), (0, 0, 0, 0));
    let mut sd = ImageDraw.Draw(sparkle_layer);
    let mut srng = _miq_rng(shown_text, "card-bg");
    for _ in 0..26 {
        let (mut sx, mut sy) = (srng.randrange(W), srng.randrange(H));
        _miq_star4(
            sd,
            sx,
            sy,
            srng.choice((4, 6, 8)),
            (255, 255, 255, srng.choice((90, 140, 190))),
            (),
            2,
        );
        sd.ellipse(vec![sx - 1, sy - 1, sx + 1, sy + 1]);
    }
    img = Image
        .alpha_composite(img.convert("RGBA"), sparkle_layer)
        .convert("RGB");
    let mut d = ImageDraw.Draw(img);
    let (mut cx0, mut cy0, mut cw, mut ch) = (40, 30, 368, 615);
    let mut grad = Image.new("RGB", (cw, ch));
    let mut gstops = _MIQ_CARD_FRAME_STOPS
        .iter()
        .find(|(__k, _)| *__k == frame_key)
        .map(|(_, __v)| *__v)
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", frame_key)));
    let mut gdraw = ImageDraw.Draw(grad);
    for gx in 0..cw {
        let mut t = __truediv((gx as f64), (std::cmp::max(1, cw - 1) as f64));
        let mut pos = t * (((gstops).len() as i64) - 1 as f64);
        let mut i0 = std::cmp::min(((gstops).len() as i64) - 2, (pos as i64));
        gdraw.line(vec![(gx, 0), (gx, ch)]);
    }
    let mut cmask = Image.new("L", (cw, ch), 0);
    ImageDraw.Draw(cmask).rounded_rectangle(vec![0, 0, cw, ch]);
    img.paste(grad, (cx0, cy0), cmask);
    d = ImageDraw.Draw(img);
    let (mut ix0, mut iy0, mut ix1, mut iy1) = (cx0 + 11, cy0 + 11, cx0 + cw - 11, cy0 + ch - 11);
    d.rounded_rectangle(vec![ix0, iy0, ix1, iy1]);
    let mut band = vec![ix0 + 12, iy0 + 12, ix1 - 12, iy0 + 64];
    d.rounded_rectangle(band);
    let mut name_font = _miq_load_font(font_path, 23);
    let mut band_name = _miq_truncate_units(d, shown_name, font_path, 23, 190, true);
    _miq_draw_name_units(
        img,
        d,
        __xlate_index(&band, 0 as i64) + 14,
        __floordiv(
            __xlate_index(&band, 1 as i64) + __xlate_index(&band, 3 as i64),
            2,
        ),
        band_name,
        23,
        font_path,
        (255, 255, 255),
        "lm",
        1,
    );
    let mut star_n = star_lo + _miq_hash_int(shown_text, "card-stars") % (star_hi - star_lo + 1);
    for i in 0..star_n {
        _miq_star5(
            d,
            __xlate_index(&band, 2 as i64) - 18 - i * 27,
            __floordiv(
                __xlate_index(&band, 1 as i64) + __xlate_index(&band, 3 as i64),
                2,
            ),
            11,
            (245, 197, 66),
        );
    }
    let (mut ax0, mut ay0, mut ax1, mut ay1) = (
        ix0 + 12,
        __xlate_index(&band, 3 as i64) + 12,
        ix1 - 12,
        __xlate_index(&band, 3 as i64) + 334,
    );
    let mut av = ImageOps.fit(
        _miq_open_avatar(avatar_bytes).convert("RGB"),
        (ax1 - ax0, ay1 - ay0),
        Image.LANCZOS,
    );
    img.paste(av, (ax0, ay0));
    d = ImageDraw.Draw(img);
    d.rectangle(vec![ax0, ay0, ax1, ay1]);
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            ax0,
            ay1 + 14,
            format!("@{}", shown_user),
            20,
            font_path,
            (96, 96, 108),
            "la",
            0,
        );
    }
    d.text((ax0, ay1 + 50), (date_str).is_some() || _miq_date_str(()));
    let mut atk = 100 + __pymod(_miq_hash_int(shown_text, "card-atk"), 9900);
    let mut dfn = 100 + __pymod(_miq_hash_int(shown_text, "card-def"), 9900);
    if stat_mult != 1.0 {
        atk = std::cmp::min(9999, (100 + (atk - 100) * stat_mult as i64));
        dfn = std::cmp::min(9999, (100 + (dfn - 100) * stat_mult as i64));
    }
    let mut stat_font = _miq_load_font(font_path, 24);
    d.text((ax0, iy1 - 42), format!("ATK {}", atk));
    d.text((ax1, iy1 - 42), format!("DEF {}", dfn));
    if ("super".to_string(), "ultra".to_string()).contains(&frame_key) {
        let mut fx = _miq_rng(shown_text, "card-rare-fx");
        let mut fx_layer = Image.new("RGBA", (W, H), (0, 0, 0, 0));
        let mut fd = ImageDraw.Draw(fx_layer);
        for _ in 0..10 {
            let mut fx_x = fx.randrange(cx0 + cw + 30, W - 20);
            let mut fx_y = fx.randrange(30, H - 30);
            _miq_star4(
                fd,
                fx_x,
                fx_y,
                fx.choice((6, 9, 12)),
                (245, 197, 66, 200),
                (),
                2,
            );
        }
        img = Image
            .alpha_composite(img.convert("RGBA"), fx_layer)
            .convert("RGB");
        d = ImageDraw.Draw(img);
    }
    if frame_key == "ultra" {
        let mut sheen = Image.new("RGBA", (cw, ch), (0, 0, 0, 0));
        let mut shd = ImageDraw.Draw(sheen);
        for sx in (-ch..cw + ch).step_by(54 as usize) {
            shd.polygon(vec![
                (sx, 0),
                (sx + 20, 0),
                (sx + 20 - ((ch as f64) * 0.45 as i64), ch),
                (sx - ((ch as f64) * 0.45 as i64), ch),
            ]);
        }
        img.paste(
            Image
                .alpha_composite(
                    img.crop((cx0, cy0, cx0 + cw, cy0 + ch)).convert("RGBA"),
                    sheen,
                )
                .convert("RGB"),
            (cx0, cy0),
            cmask,
        );
        d = ImageDraw.Draw(img);
    }
    let mut serif = {
        let __v = (_miq_special_font_path(vec!["ZenOldMincho".to_string()])).clone();
        if __v.is_some() {
            Some(__v.unwrap())
        } else {
            font_path
        }
    };
    let mut tx = cx0 + cw + 46;
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, serif, W - tx - 50, 300, 56, 22, 1.34);
    let mut ty = 150;
    for line in lines {
        if line {
            d = _miq_draw_units_line(img, d, tx, ty, line, _size, serif, (255, 255, 255), 0);
        }
        ty += lh;
    }
    let mut sig_font = _miq_load_font(serif, 27);
    _miq_draw_name_units(
        img,
        d,
        tx,
        528,
        _miq_truncate_units(d, format!("― {}", shown_name), serif, 27, W - tx - 50, true),
        27,
        serif,
        (235, 230, 250),
        "la",
        0,
    );
    _miq_star4(d, tx + 6, 586, 9, (255, 255, 255, 255), (), 2);
    _miq_save_png(img)
}

pub fn render_miq_neon_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq_cards.py:156:4)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !__v.is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !__v.is_empty() {
            __v
        } else {
            text
        }
    };
    let mut img = Image.new("RGB", (W, H), (8, 4, 16));
    let mut bd = ImageDraw.Draw(img);
    for yy in 0..H {
        bd.line(vec![(0, yy), (W, yy)]);
    }
    let mut d = ImageDraw.Draw(img);
    let (mut ccx, mut ccy, mut r) = (884, 330, 186);
    let mut glow = Image.new("RGBA", (W, H), (0, 0, 0, 0));
    ImageDraw
        .Draw(glow)
        .ellipse(vec![ccx - r - 16, ccy - r - 16, ccx + r + 16, ccy + r + 16]);
    glow = glow.filter(ImageFilter.GaussianBlur(36));
    img = Image.alpha_composite(img.convert("RGBA"), glow);
    img = Image.alpha_composite(img, glow).convert("RGB");
    let mut av = _miq_circle_avatar(avatar_bytes, r * 2);
    img.paste(av, (ccx - r, ccy - r), av);
    d = ImageDraw.Draw(img);
    d.ellipse(vec![ccx - r - 9, ccy - r - 9, ccx + r + 9, ccy + r + 9]);
    d.ellipse(vec![ccx - r + 4, ccy - r + 4, ccx + r - 4, ccy + r - 4]);
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, 540, 360, 58, 22, 1.34);
    let mut ty = std::cmp::max(90, __floordiv(470 - ((lines).len() as i64) * lh, 2) + 40);
    img = _miq_glow_lines_units(
        img,
        lines,
        64,
        ty,
        lh,
        _size,
        font_path,
        (196, 255, 255),
        (0, 224, 255),
        9,
    );
    d = ImageDraw.Draw(img);
    let mut name_font = _miq_load_font(font_path, 30);
    shown_name = _miq_truncate_units(d, shown_name, font_path, 30, 540, true);
    let mut name_lines = _miq_wrap_units(d, shown_name, font_path, 30, 540);
    img = _miq_glow_lines_units(
        img,
        name_lines,
        64,
        548,
        40,
        30,
        font_path,
        (255, 190, 248),
        (255, 43, 214),
        7,
    );
    d = ImageDraw.Draw(img);
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            64,
            596,
            format!("@{}", shown_user),
            22,
            font_path,
            (168, 168, 186),
            "la",
            0,
        );
    }
    _miq_save_png(img)
}

pub fn render_miq_dark_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq_cards.py:201:4)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !__v.is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !__v.is_empty() {
            __v
        } else {
            text
        }
    };
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut img = ImageOps.fit(src.convert("RGB"), (W, H), Image.LANCZOS);
    img = ImageOps.grayscale(img).convert("RGB");
    img = ImageEnhance.Brightness(img).enhance(0.85);
    img = ImageEnhance.Contrast(img).enhance(1.06);
    let mut shade = Image.new("RGBA", (W, H), (0, 0, 0, 0));
    let mut shd = ImageDraw.Draw(shade);
    for yy in 0..H {
        if yy < 260 {
            continue;
        }
        let mut alpha = (__truediv(
            (238 * (yy - 260) as f64),
            (std::cmp::max(1, H - 260) as f64),
        ) as i64);
        shd.line(vec![(0, yy), (W, yy)]);
    }
    img = Image
        .alpha_composite(img.convert("RGBA"), shade)
        .convert("RGB");
    let mut d = ImageDraw.Draw(img);
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, 830, 290, 64, 24, 1.34);
    let mut ty = 472 - ((lines).len() as i64) * lh;
    for line in lines {
        if line {
            d = _miq_draw_units_line(img, d, 56, ty, line, _size, font_path, (255, 255, 255), 2);
        }
        ty += lh;
    }
    d.line(vec![(56, 496), (172, 496)]);
    let mut name_font = _miq_load_font(font_path, 29);
    _miq_draw_name_units(
        img,
        d,
        56,
        512,
        _miq_truncate_units(d, shown_name, font_path, 29, 700, true),
        29,
        font_path,
        (255, 255, 255),
        "la",
        1,
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            56,
            552,
            format!("@{}", shown_user),
            21,
            font_path,
            (203, 203, 203),
            "la",
            0,
        );
    }
    _miq_save_png(img)
}

pub fn render_miq_pop_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq_cards.py:242:4)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !__v.is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !__v.is_empty() {
            __v
        } else {
            text
        }
    };
    let mut img = Image.new("RGB", (W, H), (255, 208, 40));
    let mut d = ImageDraw.Draw(img);
    for gx in (14..W).step_by(27 as usize) {
        for gy in (14..H).step_by(27 as usize) {
            d.ellipse(vec![gx - 2, gy - 2, gx + 2, gy + 2]);
        }
    }
    let mut card = vec![36, 64, 800, 610];
    d.rounded_rectangle(vec![
        __xlate_index(&card, 0 as i64) + 13,
        __xlate_index(&card, 1 as i64) + 13,
        __xlate_index(&card, 2 as i64) + 13,
        __xlate_index(&card, 3 as i64) + 13,
    ]);
    d.rounded_rectangle(card);
    _miq_star4(d, 798, 56, 30, (255, 255, 255), (0, 0, 0), 3);
    let mut dela = {
        let __v = (_miq_special_font_path(vec!["DelaGothicOne".to_string()])).clone();
        if __v.is_some() {
            Some(__v.unwrap())
        } else {
            font_path
        }
    };
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, dela, 684, 420, 54, 22, 1.34);
    let mut ty = __floordiv(
        __xlate_index(&card, 1 as i64) + __xlate_index(&card, 3 as i64),
        2,
    ) - __floordiv(((lines).len() as i64) * lh, 2);
    for line in lines {
        if line {
            d = _miq_draw_units_line(img, d, 74, ty, line, _size, dela, (10, 10, 10), 0);
        }
        ty += lh;
    }
    let mut av_box = vec![848, 88, 1140, 380];
    d.rounded_rectangle(vec![
        __xlate_index(&av_box, 0 as i64) + 10,
        __xlate_index(&av_box, 1 as i64) + 10,
        __xlate_index(&av_box, 2 as i64) + 10,
        __xlate_index(&av_box, 3 as i64) + 10,
    ]);
    let mut av = _miq_rounded_avatar(
        avatar_bytes,
        __xlate_index(&av_box, 2 as i64) - __xlate_index(&av_box, 0 as i64),
        18,
    );
    img.paste(
        av,
        (
            __xlate_index(&av_box, 0 as i64),
            __xlate_index(&av_box, 1 as i64),
        ),
        av,
    );
    d = ImageDraw.Draw(img);
    d.rounded_rectangle(av_box);
    let mut pill = vec![848, 420, 1140, 484];
    d.rounded_rectangle(vec![
        __xlate_index(&pill, 0 as i64) + 6,
        __xlate_index(&pill, 1 as i64) + 6,
        __xlate_index(&pill, 2 as i64) + 6,
        __xlate_index(&pill, 3 as i64) + 6,
    ]);
    d.rounded_rectangle(pill);
    let mut name_font = _miq_load_font(font_path, 25);
    let mut pill_name = _miq_truncate_units(d, shown_name, font_path, 25, 252, true);
    _miq_draw_name_units(
        img,
        d,
        __floordiv(
            __xlate_index(&pill, 0 as i64) + __xlate_index(&pill, 2 as i64),
            2,
        ),
        __floordiv(
            __xlate_index(&pill, 1 as i64) + __xlate_index(&pill, 3 as i64),
            2,
        ),
        pill_name,
        25,
        font_path,
        (10, 10, 10),
        "mm",
        0,
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            __floordiv(
                __xlate_index(&pill, 0 as i64) + __xlate_index(&pill, 2 as i64),
                2,
            ),
            522,
            _miq_truncate_units(d, format!("@{}", shown_user), font_path, 23, 280, true),
            23,
            font_path,
            (10, 10, 10),
            "ma",
            1,
        );
    }
    _miq_save_png(img)
}

pub fn render_miq_pastel_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq_cards.py:292:4)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !__v.is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !__v.is_empty() {
            __v
        } else {
            text
        }
    };
    let mut img = Image.new("RGB", (W, H), (253, 216, 233));
    let mut bd = ImageDraw.Draw(img);
    let mut stops = vec![(253, 216, 233), (216, 206, 245), (188, 226, 250)];
    for gx in 0..W {
        let mut t = __truediv((gx as f64), (std::cmp::max(1, W - 1) as f64));
        if t < 0.5 {
            let mut c = _miq_mix(
                __xlate_index(&stops, 0 as i64),
                __xlate_index(&stops, 1 as i64),
                t * 2,
            );
        } else {
            let mut c = _miq_mix(
                __xlate_index(&stops, 1 as i64),
                __xlate_index(&stops, 2 as i64),
                (t - 0.5) * 2,
            );
        }
        bd.line(vec![(gx, 0), (gx, H)]);
    }
    let mut dots = Image.new("RGBA", (W, H), (0, 0, 0, 0));
    let mut dd = ImageDraw.Draw(dots);
    for gx in (15..W).step_by(30 as usize) {
        for gy in (15..H).step_by(30 as usize) {
            dd.ellipse(vec![gx - 2, gy - 2, gx + 2, gy + 2]);
        }
    }
    img = Image
        .alpha_composite(img.convert("RGBA"), dots)
        .convert("RGB");
    let mut d = ImageDraw.Draw(img);
    _miq_heart(d, 676, 108, 46, (248, 130, 175));
    _miq_heart(d, 796, 74, 26, (250, 205, 80));
    _miq_star4(d, 876, 156, 17, (255, 255, 255), (), 2);
    _miq_star4(d, 1078, 108, 21, (250, 205, 80), (), 2);
    _miq_star4(d, 726, 470, 19, (110, 220, 190), (), 2);
    _miq_star4(d, 1128, 500, 25, (248, 130, 175), (), 2);
    let (mut ccx, mut ccy) = (922, 302);
    d.ellipse(vec![ccx - 180, ccy - 180, ccx + 180, ccy + 180]);
    d.ellipse(vec![ccx - 169, ccy - 169, ccx + 169, ccy + 169]);
    let mut av = _miq_circle_avatar(avatar_bytes, 318);
    img.paste(av, (ccx - 159, ccy - 159), av);
    d = ImageDraw.Draw(img);
    let mut name_font = _miq_load_font(font_path, 24);
    let mut pill_name = _miq_truncate_units(d, shown_name, font_path, 24, 300, true);
    let mut tw = _miq_units_width(d, pill_name, font_path, 24);
    let mut pill = vec![
        ccx - __truediv((tw as f64), 2.0) - 26,
        506,
        ccx + __truediv((tw as f64), 2.0) + 26,
        552,
    ];
    d.rounded_rectangle(pill);
    _miq_draw_name_units(
        img,
        d,
        ccx,
        529,
        pill_name,
        24,
        font_path,
        (238, 108, 160),
        "mm",
        0,
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            ccx,
            574,
            format!("@{}", shown_user),
            20,
            font_path,
            (122, 126, 152),
            "ma",
            0,
        );
    }
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, 576, 380, 47, 20, 1.34);
    let mut ty = __floordiv(H - ((lines).len() as i64) * lh, 2);
    for line in lines {
        if line {
            d = _miq_draw_units_line(img, d, 60, ty, line, _size, font_path, (76, 74, 98), 0);
        }
        ty += lh;
    }
    _miq_save_png(img)
}

pub const _MIQ_TICKET_PALETTES: (
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
) = (
    (
        52,
        (37, 41, 17),
        (96, 104, 44),
        (246, 242, 230),
        (84, 90, 38),
    ),
    (
        12,
        (46, 22, 22),
        (150, 44, 44),
        (248, 238, 232),
        (150, 44, 44),
    ),
    (
        12,
        (16, 28, 48),
        (44, 84, 150),
        (236, 242, 250),
        (44, 84, 150),
    ),
    (
        12,
        (34, 20, 52),
        (106, 62, 160),
        (242, 238, 250),
        (106, 62, 160),
    ),
    (
        7,
        (16, 16, 16),
        (24, 24, 24),
        (240, 234, 214),
        (148, 114, 40),
    ),
    (
        5,
        (66, 30, 48),
        (214, 96, 140),
        (252, 240, 246),
        (196, 70, 118),
    ),
);

// UNIMPLEMENTED: function `_miq_pick_ticket_palette` has unannotated parameter(s): rng (core/general/miq/miq_cards.py:366:0)

pub fn render_miq_ticket_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
    date_str: Option<String>,
) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq_cards.py:374:4)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !__v.is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !__v.is_empty() {
            __v
        } else {
            text
        }
    };
    let (mut _weight, mut bg_color, mut band_color, mut paper_color, mut accent_color) =
        _miq_pick_ticket_palette(());
    let mut ink = (22, 22, 20);
    let mut img = Image.new("RGB", (W, H), bg_color);
    let (mut tx0, mut ty0, mut tx1, mut ty1) = (52, 150, 1148, 525);
    let mut ticket = Image.new("RGBA", (W, H), (0, 0, 0, 0));
    let mut td = ImageDraw.Draw(ticket);
    td.rounded_rectangle(vec![tx0, ty0, tx1, ty1]);
    td.rectangle(vec![tx0, ty0, tx0 + 18, ty1]);
    let mut tmask = Image.new("L", (W, H), 0);
    ImageDraw
        .Draw(tmask)
        .rounded_rectangle(vec![tx0, ty0, tx1, ty1]);
    ticket.putalpha(tmask);
    img.paste(ticket, (0, 0), ticket);
    let mut d = ImageDraw.Draw(img);
    let mut perf_x = 928;
    for yy in (ty0 + 18..ty1 - 16).step_by(18 as usize) {
        d.line(vec![(perf_x, yy), (perf_x, yy + 10)]);
    }
    d.ellipse(vec![perf_x - 15, ty0 - 15, perf_x + 15, ty0 + 15]);
    d.ellipse(vec![perf_x - 15, ty1 - 15, perf_x + 15, ty1 + 15]);
    let mut head_font = _miq_load_font(font_path, 20);
    d.text((94, 178), "ADMIT ONE");
    let mut no_str = format!(
        "No.{}",
        100000 + __pymod(_miq_hash_int(shown_text, "ticket-no"), 900000)
    );
    d.text((896, 178), no_str);
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, 786, 176, 50, 21, 1.34);
    let mut ty = 226;
    for line in lines {
        if line {
            d = _miq_draw_units_line(img, d, 94, ty, line, _size, font_path, ink, 1);
        }
        ty += lh;
    }
    d.line(vec![(94, 448), (896, 448)]);
    let mut label_font = _miq_load_font(font_path, 15);
    let mut value_font = _miq_load_font(font_path, 22);
    let mut seat = format!(
        "{}-{}",
        __xlate_chr(__xlate_ord(&"A") + __pymod(_miq_hash_int(shown_text, "ticket-seat"), 26)),
        1 + __pymod(_miq_hash_int(shown_text, "ticket-seat2"), 20)
    );
    let mut cols = vec![
        (
            94,
            "GUEST".to_string(),
            _miq_truncate_units(d, shown_name, font_path, 22, 240, true),
        ),
        (
            380,
            "DATE".to_string(),
            (date_str).is_some() || _miq_date_str(()),
        ),
        (640, "SEAT".to_string(), seat),
    ];
    for (col_x, label, value) in cols {
        d.text((col_x, 462), label);
        _miq_draw_name_units(img, d, col_x, 482, value, 22, font_path, ink, "la", 0);
    }
    let (mut scx, mut scy) = (1038, 250);
    d.ellipse(vec![scx - 69, scy - 69, scx + 69, scy + 69]);
    let mut av = _miq_circle_avatar(avatar_bytes, 124);
    img.paste(av, (scx - 62, scy - 62), av);
    d = ImageDraw.Draw(img);
    if !(shown_user).is_empty() {
        let mut user_font = _miq_load_font(font_path, 20);
        _miq_draw_name_units(
            img,
            d,
            scx,
            338,
            _miq_truncate_units(d, format!("@{}", shown_user), font_path, 20, 190, true),
            20,
            font_path,
            ink,
            "ma",
            0,
        );
    }
    let mut brng = _miq_rng(shown_text, "ticket-barcode");
    let mut bx = 964;
    while bx < 1106 {
        let mut bw = brng.choice((2, 3, 4, 6));
        if brng.random() < 0.78 {
            d.rectangle(vec![bx, 418, bx + bw, 496]);
        }
        bx += bw + brng.choice((2, 3, 4));
    }
    _miq_save_png(img)
}

pub fn render_miq_note_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq_cards.py:453:4)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !__v.is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !__v.is_empty() {
            __v
        } else {
            text
        }
    };
    let mut img = Image.new("RGB", (W, H), (250, 247, 238));
    let mut d = ImageDraw.Draw(img);
    for yy in (64..H).step_by(44 as usize) {
        d.line(vec![(0, yy), (W, yy)]);
    }
    d.line(vec![(104, 0), (104, H)]);
    for hy in {
        let __t = ((180, 480));
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    } {
        d.ellipse(vec![40 - 14, hy - 14, 40 + 14, hy + 14]);
    }
    let mut hand = {
        let __v = (_miq_special_font_path(vec!["YuseiMagic".to_string()])).clone();
        if __v.is_some() {
            Some(__v.unwrap())
        } else {
            font_path
        }
    };
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, hand, 586, 340, 46, 20, 1.34);
    let mut ty = __floordiv(H - ((lines).len() as i64) * lh, 2);
    for line in lines {
        if line {
            d = _miq_draw_units_line(img, d, 150, ty, line, _size, hand, (40, 54, 112), 0);
        }
        ty += lh;
    }
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut photo = Image.new("RGBA", (332, 366), (0, 0, 0, 0));
    ImageDraw.Draw(photo).rectangle(vec![0, 0, 332, 366]);
    photo.paste(
        ImageOps.fit(src.convert("RGB"), (300, 300), Image.LANCZOS),
        (16, 16),
    );
    let mut rot = photo.rotate(-4);
    let mut shadow = Image.new("RGBA", rot.size, (0, 0, 0, 0));
    ImageDraw
        .Draw(shadow)
        .rectangle(vec![0, 0, rot.size[0 as usize], rot.size[1 as usize]]);
    shadow.putalpha(rot.split()[-1 as usize].point(|v| (v * 0.28 as i64)));
    let mut shadow_rgb = Image.new("RGBA", rot.size, (60, 55, 40, 255));
    shadow_rgb.putalpha(shadow.split()[-1 as usize]);
    img.paste(shadow_rgb, (796, 76), shadow_rgb);
    img.paste(rot, (788, 66), rot);
    let mut tape = Image.new("RGBA", (150, 40), (250, 231, 150, 190));
    tape = tape.rotate(8);
    img.paste(tape, (872, 48), tape);
    d = ImageDraw.Draw(img, "RGBA");
    _miq_star4(d, 758, 452, 14, (40, 54, 112), (), 2);
    let mut name_font = _miq_load_font(hand, 26);
    let mut disp_name = _miq_truncate_units(d, shown_name, hand, 26, 330, true);
    let mut tw = _miq_units_width(d, disp_name, hand, 26);
    d.rectangle(vec![800, 470, 800 + tw + 16, 506]);
    _miq_draw_name_units(img, d, 808, 474, disp_name, 26, hand, (32, 36, 60), "la", 0);
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            808,
            516,
            format!("@{}", shown_user),
            19,
            font_path,
            (115, 115, 125),
            "la",
            0,
        );
    }
    _miq_save_png(if img.mode == "RGBA" {
        img.convert("RGB")
    } else {
        img
    })
}

// UNIMPLEMENTED: function `_miq_glass_wrap` has unannotated parameter(s): draw, text, chain, emoji_path (core/general/miq/miq_cards.py:515:0)

// UNIMPLEMENTED: function `_miq_glass_draw_line` has unannotated parameter(s): img, draw, line, chain, emoji_path, fill (core/general/miq/miq_cards.py:537:0)

pub fn render_miq_glass_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq_cards.py:563:4)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !__v.is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !__v.is_empty() {
            __v
        } else {
            text
        }
    };
    let mut mesh = Image.new("RGB", (2, 2));
    mesh.putpixel((0, 0), (18, 186, 168));
    mesh.putpixel((1, 0), (96, 58, 208));
    mesh.putpixel((0, 1), (219, 66, 138));
    mesh.putpixel((1, 1), (52, 84, 196));
    let mut img = mesh.resize((W, H), Image.BICUBIC);
    let mut card = vec![64, 104, W - 64, H - 104];
    let mut region = img
        .crop(card.into_iter().collect::<Vec<_>>())
        .filter(ImageFilter.GaussianBlur(22))
        .convert("RGBA");
    region = Image.alpha_composite(region, Image.new("RGBA", region.size, (255, 255, 255, 58)));
    let mut mask = Image.new("L", region.size, 0);
    ImageDraw.Draw(mask).rounded_rectangle(vec![
        0,
        0,
        region.size[0 as usize],
        region.size[1 as usize],
    ]);
    img.paste(
        region.convert("RGB"),
        (card[0 as usize], card[1 as usize]),
        mask,
    );
    let mut frame = Image.new("RGBA", (W, H), (0, 0, 0, 0));
    ImageDraw.Draw(frame).rounded_rectangle(card);
    img = Image
        .alpha_composite(img.convert("RGBA"), frame)
        .convert("RGB");
    let mut d = ImageDraw.Draw(img);
    let mut av_size = 92;
    let (mut ax, mut ay) = (card[0 as usize] + 52, card[1 as usize] + 46);
    let mut av = _miq_circle_avatar(avatar_bytes, av_size);
    img.paste(av, (ax, ay), av);
    d = ImageDraw.Draw(img);
    let mut name_font = _miq_load_font(font_path, 34);
    let mut disp_name = _miq_truncate_units(d, shown_name, font_path, 34, 760, true);
    _miq_draw_name_units(
        img,
        d,
        ax + av_size + 26,
        ay + 4,
        disp_name,
        34,
        font_path,
        (255, 255, 255),
        "la",
        1,
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            ax + av_size + 26,
            ay + 52,
            format!("@{}", shown_user),
            23,
            font_path,
            (235, 238, 250),
            "la",
            0,
        );
    }
    let mut emoji_path = ();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Vec<u8>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
                use crate::core::general::miq::miq_line::_miq_unicode_emoji_supported;
                if _miq_unicode_emoji_supported() {
                    emoji_path = _miq_emoji_font_path();
                }
                None
            }));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<u8>> {
                                logger.debug(&format!(
                                    "{}",
                                    "MIQ: Unicode絵文字対応の判定に失敗しました"
                                ));
                                emoji_path = ();
                                None
                            },
                        ));
                        match __h_res_3 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                } else {
                    __try_pend_2 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return __v;
        }
    }
    let (mut body_x, mut body_w) = (
        card[0 as usize] + 52,
        card[2 as usize] - card[0 as usize] - 104,
    );
    let (mut body_top, mut body_h) = (
        card[1 as usize] + 196,
        card[3 as usize] - card[1 as usize] - 196 - 44,
    );
    let mut size = 54;
    while true {
        let mut chain = _miq_fallback_fonts(font_path, size);
        let mut lines = _miq_glass_wrap(d, shown_text, chain, size, emoji_path, body_w);
        let mut lh = ((size as f64) * 1.42 as i64);
        if ((lines).len() as i64) * lh <= body_h || size <= 24 {
            break;
        }
        size -= 2;
    }
    let mut max_lines = std::cmp::max(1, __floordiv(body_h, lh));
    if ((lines).len() as i64) > max_lines {
        let mut lines = todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported");
    }
    let mut ty = body_top;
    for line in lines {
        d = _miq_glass_draw_line(
            img,
            d,
            body_x,
            ty,
            line,
            size,
            chain,
            emoji_path,
            (255, 255, 255),
        );
        ty += lh;
    }
    _miq_save_png(img)
}

fn main() {}
