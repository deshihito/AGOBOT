//! タイル盤面の PIL 画像描画（ラウンド4の画像盤面経路）。
//!
//! 方針（ユーザー指示 2026-11-06）: 格子/タイル状の盤面をテキストで再現すると
//! 安っぽくなるため、bot 既存の PIL 描画（将棋/チェスと同じ font.ttf 基盤）で
//! 画像化し、Components V2 では ui.File + MediaGallery で送る。
//!
//! - ``render_tiles``: (ラベル, 背景色) のタイルを行列で描く汎用描画。
//! - ``render_gauge``: 価値観ゲージの目盛り帯（中心帯・予想マーカー付き）。
//! - ``render_card`` / ``render_card_hand`` / ``render_card_rows`` /
//!   ``render_card_pile``: 共通トランプ描画（標準52枚＋ジョーカー、裏面）。
//!   スートは同梱フォントに ♠♦♣ のグリフが無いためベクタ描画する。
//! - ``render_hanafuda`` / ``render_hanafuda_hand`` / ``render_hanafuda_rows``:
//!   花札描画（48枚＋裏面）。月モチーフを幾何図形で手続き描画する。
//! - ``render_codenames_board`` / ``render_bingo_board`` / ``render_bars`` /
//!   ``render_mendou_rows`` / ``render_loveletter_cards`` / ``render_hoshi_board``:
//!   残存ギャップ対応（2026-11-08）で追加した盤面・集計・専用カード描画。
//! どちらも PNG の bytes を返す純関数で、単体テストで検証できる。

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
}
fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
    }
}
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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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

#[derive(Clone, Debug)]
enum __XlatePilColor {
    Int(i64),
    Tuple(Vec<i64>),
    Name(String),
}
#[derive(Clone)]
struct __XlateImageInner {
    mode: String,
    w: i64,
    h: i64,
    px: Vec<u8>,
    format: Option<String>,
}
#[derive(Clone)]
struct __XlateImage(std::rc::Rc<std::cell::RefCell<__XlateImageInner>>);
impl std::fmt::Debug for __XlateImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let im = self.0.borrow();
        write!(
            f,
            "<PIL.Image.Image mode={} size={}x{} px={:?}>",
            im.mode, im.w, im.h, im.px
        )
    }
}
#[derive(Clone, Debug)]
struct __XlateImageDraw {
    img: __XlateImage,
}
fn __pil_channels(mode: &str) -> usize {
    match mode {
        "L" => 1,
        "LA" => 2,
        "RGB" => 3,
        "RGBA" => 4,
        _ => __xlate_raise("ValueError", format!("unsupported image mode {:?}", mode)),
    }
}
fn __pil_l_of(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 19595 + g as u32 * 38470 + b as u32 * 7471 + 0x8000) >> 16) as u8
}
fn __pil_named_color(name: &str) -> Option<(u8, u8, u8)> {
    let lower = name.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix('#') {
        if hex.len() == 6 {
            if let Ok(v) = u32::from_str_radix(hex, 16) {
                return Some((
                    ((v >> 16) & 255) as u8,
                    ((v >> 8) & 255) as u8,
                    (v & 255) as u8,
                ));
            }
        }
        if hex.len() == 3 {
            let cs: Vec<char> = hex.chars().collect();
            let p = |c: char| c.to_digit(16).map(|d| (d * 17) as u8);
            if let (Some(r), Some(g), Some(b)) = (p(cs[0]), p(cs[1]), p(cs[2])) {
                return Some((r, g, b));
            }
        }
        return None;
    }
    Some(match lower.as_str() {
        "black" => (0, 0, 0),
        "white" => (255, 255, 255),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "lime" => (0, 255, 0),
        "blue" => (0, 0, 255),
        "yellow" => (255, 255, 0),
        "cyan" | "aqua" => (0, 255, 255),
        "magenta" | "fuchsia" => (255, 0, 255),
        "gray" | "grey" => (128, 128, 128),
        "silver" => (192, 192, 192),
        "maroon" => (128, 0, 0),
        "olive" => (128, 128, 0),
        "purple" => (128, 0, 128),
        "teal" => (0, 128, 128),
        "navy" => (0, 0, 128),
        "orange" => (255, 165, 0),
        "pink" => (255, 192, 203),
        "brown" => (165, 42, 42),
        "gold" => (255, 215, 0),
        "transparent" => (0, 0, 0),
        _ => return None,
    })
}
impl __XlatePilColor {
    fn to_px(&self, mode: &str) -> Vec<u8> {
        let ch = __pil_channels(mode);
        match self {
            __XlatePilColor::Name(name) => {
                let (r, g, b) = match __pil_named_color(name) {
                    Some(c) => c,
                    None => {
                        __xlate_raise("ValueError", format!("unknown color specifier: {:?}", name))
                    }
                };
                match mode {
                    "L" => vec![__pil_l_of(r, g, b)],
                    "LA" => vec![__pil_l_of(r, g, b), 255],
                    "RGB" => vec![r, g, b],
                    _ => vec![r, g, b, 255],
                }
            }
            __XlatePilColor::Int(v) => {
                // Pillow treats an int color as a packed little-endian
                // value, clamped per channel by masking.
                let bytes = (*v as u32).to_le_bytes();
                match mode {
                    "L" => vec![if *v > 255 {
                        255
                    } else if *v < 0 {
                        0
                    } else {
                        *v as u8
                    }],
                    _ => bytes[..ch].to_vec(),
                }
            }
            __XlatePilColor::Tuple(vals) => {
                let ok = match mode {
                    "L" => vals.len() == 1,
                    "LA" => vals.len() == 1 || vals.len() == 2,
                    _ => vals.len() == 1 || vals.len() == 3 || vals.len() == 4,
                };
                if !ok {
                    __xlate_raise(
                        "TypeError",
                        "color must be int or tuple of matching length".to_string(),
                    );
                }
                let mut out: Vec<u8> = vals.iter().map(|v| (*v).clamp(0, 255) as u8).collect();
                if mode == "RGBA" && out.len() == 3 {
                    out.push(255);
                }
                out.truncate(ch);
                while out.len() < ch {
                    out.push(0);
                }
                out
            }
        }
    }
}
impl __XlateImage {
    fn new(mode: &str, w: i64, h: i64, color: __XlatePilColor) -> Self {
        let ch = __pil_channels(mode);
        if w < 0 || h < 0 {
            __xlate_raise("ValueError", "Width and height must be >= 0".to_string());
        }
        let px0 = color.to_px(mode);
        let mut px = Vec::with_capacity((w * h) as usize * ch);
        for _ in 0..(w * h) {
            px.extend_from_slice(&px0);
        }
        __XlateImage(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateImageInner {
                mode: mode.to_string(),
                w,
                h,
                px,
                format: None,
            },
        )))
    }
    fn from_inner(mode: &str, w: i64, h: i64, px: Vec<u8>) -> Self {
        __XlateImage(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateImageInner {
                mode: mode.to_string(),
                w,
                h,
                px,
                format: None,
            },
        )))
    }
    fn mode(&self) -> String {
        self.0.borrow().mode.clone()
    }
    fn format(&self) -> Option<String> {
        self.0.borrow().format.clone()
    }
    fn width(&self) -> i64 {
        self.0.borrow().w
    }
    fn height(&self) -> i64 {
        self.0.borrow().h
    }
    fn size(&self) -> (i64, i64) {
        let im = self.0.borrow();
        (im.w, im.h)
    }
    fn copy(&self) -> Self {
        let im = self.0.borrow();
        __XlateImage::from_inner(&im.mode.clone(), im.w, im.h, im.px.clone())
    }
    fn tobytes(&self) -> Vec<u8> {
        self.0.borrow().px.clone()
    }
    fn getpixel_l(&self, x: i64, y: i64) -> i64 {
        self.getpixel_px(x, y)[0] as i64
    }
    fn getpixel_rgb(&self, x: i64, y: i64) -> (i64, i64, i64) {
        let p = self.getpixel_px(x, y);
        (p[0] as i64, p[1] as i64, p[2] as i64)
    }
    fn getpixel_rgba(&self, x: i64, y: i64) -> (i64, i64, i64, i64) {
        let p = self.getpixel_px(x, y);
        (p[0] as i64, p[1] as i64, p[2] as i64, p[3] as i64)
    }
    fn getpixel_la(&self, x: i64, y: i64) -> (i64, i64) {
        let p = self.getpixel_px(x, y);
        (p[0] as i64, p[1] as i64)
    }
    fn getpixel_px(&self, x: i64, y: i64) -> Vec<u8> {
        let im = self.0.borrow();
        if x < 0 || y < 0 || x >= im.w || y >= im.h {
            __xlate_raise("IndexError", "image index out of range".to_string());
        }
        let ch = __pil_channels(&im.mode);
        let i = ((y * im.w + x) as usize) * ch;
        im.px[i..i + ch].to_vec()
    }
    fn putpixel(&self, x: i64, y: i64, color: __XlatePilColor) {
        let mut im = self.0.borrow_mut();
        if x < 0 || y < 0 || x >= im.w || y >= im.h {
            __xlate_raise("IndexError", "image index out of range".to_string());
        }
        let ch = __pil_channels(&im.mode);
        let p = color.to_px(&im.mode.clone());
        let i = ((y * im.w + x) as usize) * ch;
        im.px[i..i + ch].copy_from_slice(&p);
    }
    fn convert(&self, mode: &str) -> Self {
        let im = self.0.borrow();
        if im.mode == mode {
            return __XlateImage::from_inner(mode, im.w, im.h, im.px.clone());
        }
        let ch = __pil_channels(&im.mode);
        let mut out = Vec::with_capacity((im.w * im.h) as usize * __pil_channels(mode));
        for i in (0..im.px.len()).step_by(ch) {
            let p = &im.px[i..i + ch];
            let (r, g, b, a) = match im.mode.as_str() {
                "L" => (p[0], p[0], p[0], 255),
                "LA" => (p[0], p[0], p[0], p[1]),
                "RGB" => (p[0], p[1], p[2], 255),
                _ => (p[0], p[1], p[2], p[3]),
            };
            match mode {
                "L" => out.push(__pil_l_of(r, g, b)),
                "LA" => {
                    out.push(__pil_l_of(r, g, b));
                    out.push(a);
                }
                "RGB" => out.extend_from_slice(&[r, g, b]),
                "RGBA" => out.extend_from_slice(&[r, g, b, a]),
                _ => __xlate_raise(
                    "ValueError",
                    format!("conversion from {} to {} not supported", im.mode, mode),
                ),
            }
        }
        __XlateImage::from_inner(mode, im.w, im.h, out)
    }
    fn crop(&self, x0: i64, y0: i64, x1: i64, y1: i64) -> Self {
        let im = self.0.borrow();
        let ch = __pil_channels(&im.mode);
        let (w, h) = (x1 - x0, y1 - y0);
        let mut out = vec![0u8; (w.max(0) * h.max(0)) as usize * ch];
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = (x0 + x, y0 + y);
                if sx >= 0 && sy >= 0 && sx < im.w && sy < im.h {
                    let si = ((sy * im.w + sx) as usize) * ch;
                    let di = ((y * w + x) as usize) * ch;
                    out[di..di + ch].copy_from_slice(&im.px[si..si + ch]);
                }
            }
        }
        __XlateImage::from_inner(&im.mode.clone(), w, h, out)
    }
    fn paste(&self, src: &__XlateImage, x: i64, y: i64, mask: Option<&__XlateImage>) {
        // Convert source to destination mode first (Pillow does this
        // when modes differ and no mask is given; with a mask the
        // source must already match, except L/RGB/RGBA promotion
        // through convert is pixel-identical for the proven modes).
        let dst_mode = self.mode();
        let src_c = if src.mode() == dst_mode {
            src.copy()
        } else {
            src.convert(&dst_mode)
        };
        let (sw, sh) = src_c.size();
        if let Some(m) = mask {
            if m.size() != (sw, sh) {
                __xlate_raise("ValueError", "images do not match".to_string());
            }
        }
        let mask_px: Option<(i64, i64, Vec<u8>, usize)> = mask.map(|m| {
            let mi = m.0.borrow();
            (mi.w, mi.h, mi.px.clone(), __pil_channels(&mi.mode))
        });
        let src_px = src_c.0.borrow().px.clone();
        let mut im = self.0.borrow_mut();
        let ch = __pil_channels(&im.mode);
        for sy in 0..sh {
            for sx in 0..sw {
                let (dx, dy) = (x + sx, y + sy);
                if dx < 0 || dy < 0 || dx >= im.w || dy >= im.h {
                    continue;
                }
                let si = ((sy * sw + sx) as usize) * ch;
                let di = ((dy * im.w + dx) as usize) * ch;
                match &mask_px {
                    None => {
                        im.px[di..di + ch].copy_from_slice(&src_px[si..si + ch]);
                    }
                    Some((mw, _mh, mpx, mch)) => {
                        // Mask value: L band, or alpha band of LA/RGBA.
                        let mi = ((sy * mw + sx) as usize) * mch;
                        let mv = if *mch == 1 {
                            mpx[mi]
                        } else {
                            mpx[mi + mch - 1]
                        } as u32;
                        for c in 0..ch {
                            let s = src_px[si + c] as u32;
                            let d = im.px[di + c] as u32;
                            im.px[di + c] = ((s * mv + d * (255 - mv) + 127) / 255) as u8;
                        }
                    }
                }
            }
        }
    }
    fn putalpha_int(&self, alpha: i64) {
        let mut im = self.0.borrow_mut();
        let ch = __pil_channels(&im.mode);
        if ch < 2 {
            __xlate_raise("ValueError", "image has no alpha channel".to_string());
        }
        for i in (0..im.px.len()).step_by(ch) {
            im.px[i + ch - 1] = alpha.clamp(0, 255) as u8;
        }
    }
    fn putalpha_img(&self, alpha: &__XlateImage) {
        let (aw, ah) = alpha.size();
        let apx = alpha.convert("L").0.borrow().px.clone();
        let mut im = self.0.borrow_mut();
        if aw != im.w || ah != im.h {
            __xlate_raise("ValueError", "alpha image size does not match".to_string());
        }
        let ch = __pil_channels(&im.mode);
        if ch < 2 {
            __xlate_raise("ValueError", "image has no alpha channel".to_string());
        }
        for (n, i) in (0..im.px.len()).step_by(ch).enumerate() {
            im.px[i + ch - 1] = apx[n];
        }
    }
    fn split(&self) -> Vec<__XlateImage> {
        let im = self.0.borrow();
        let ch = __pil_channels(&im.mode);
        (0..ch)
            .map(|c| {
                let px: Vec<u8> = (0..im.px.len()).step_by(ch).map(|i| im.px[i + c]).collect();
                __XlateImage::from_inner("L", im.w, im.h, px)
            })
            .collect()
    }
    fn getbbox(&self) -> Option<(i64, i64, i64, i64)> {
        let im = self.0.borrow();
        let ch = __pil_channels(&im.mode);
        let (mut x0, mut y0, mut x1, mut y1) = (im.w, im.h, -1i64, -1i64);
        for y in 0..im.h {
            for x in 0..im.w {
                let i = ((y * im.w + x) as usize) * ch;
                if im.px[i..i + ch].iter().any(|&v| v != 0) {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
        if x1 < 0 {
            None
        } else {
            Some((x0, y0, x1 + 1, y1 + 1))
        }
    }
    fn png_bytes(&self) -> Vec<u8> {
        let im = self.0.borrow();
        let ch = __pil_channels(&im.mode);
        let color_type: u8 = match im.mode.as_str() {
            "L" => 0,
            "RGB" => 2,
            "LA" => 4,
            _ => 6,
        };
        let mut raw: Vec<u8> = Vec::new();
        let row = (im.w as usize) * ch;
        for y in 0..im.h as usize {
            raw.push(0u8);
            raw.extend_from_slice(&im.px[y * row..(y + 1) * row]);
        }
        // zlib stream of stored deflate blocks
        let mut idat: Vec<u8> = vec![0x78, 0x01];
        let mut chunks = raw.chunks(65535).peekable();
        if raw.is_empty() {
            idat.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
        }
        while let Some(chunk) = chunks.next() {
            let last = chunks.peek().is_none();
            idat.push(if last { 1 } else { 0 });
            let len = chunk.len() as u16;
            idat.extend_from_slice(&len.to_le_bytes());
            idat.extend_from_slice(&(!len).to_le_bytes());
            idat.extend_from_slice(chunk);
        }
        let mut adler: u32 = 1;
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        adler = (b << 16) | a;
        idat.extend_from_slice(&adler.to_be_bytes());
        fn crc32(data: &[u8]) -> u32 {
            let mut crc: u32 = 0xffffffff;
            for &byte in data {
                crc ^= byte as u32;
                for _ in 0..8 {
                    crc = if crc & 1 != 0 {
                        (crc >> 1) ^ 0xedb88320
                    } else {
                        crc >> 1
                    };
                }
            }
            !crc
        }
        fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(name);
            out.extend_from_slice(data);
            let mut crc_data = name.to_vec();
            crc_data.extend_from_slice(data);
            out.extend_from_slice(&crc32(&crc_data).to_be_bytes());
        }
        let mut out: Vec<u8> = vec![137, 80, 78, 71, 13, 10, 26, 10];
        let mut ihdr: Vec<u8> = Vec::new();
        ihdr.extend_from_slice(&(im.w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(im.h as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, color_type, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &idat);
        chunk(&mut out, b"IEND", &[]);
        out
    }
}
fn __pil_blend(a: &__XlateImage, b: &__XlateImage, alpha: f64) -> __XlateImage {
    let (ai, bi) = (a.0.borrow(), b.0.borrow());
    if ai.mode != bi.mode || ai.w != bi.w || ai.h != bi.h {
        __xlate_raise("ValueError", "images do not match".to_string());
    }
    let px: Vec<u8> = ai
        .px
        .iter()
        .zip(bi.px.iter())
        .map(|(&x, &y)| (x as f64 * (1.0 - alpha) + y as f64 * alpha) as u8)
        .collect();
    __XlateImage::from_inner(&ai.mode.clone(), ai.w, ai.h, px)
}
fn __pil_composite(a: &__XlateImage, b: &__XlateImage, mask: &__XlateImage) -> __XlateImage {
    let out = b.copy();
    out.paste(a, 0, 0, Some(mask));
    out
}
fn __pil_merge(mode: &str, bands: Vec<__XlateImage>) -> __XlateImage {
    let ch = __pil_channels(mode);
    if bands.len() != ch {
        __xlate_raise("ValueError", "band count does not match mode".to_string());
    }
    let (w, h) = bands[0].size();
    let band_px: Vec<Vec<u8>> = bands
        .iter()
        .map(|b| b.convert("L").0.borrow().px.clone())
        .collect();
    let mut px = vec![0u8; (w * h) as usize * ch];
    for n in 0..(w * h) as usize {
        for c in 0..ch {
            px[n * ch + c] = band_px[c][n];
        }
    }
    __XlateImage::from_inner(mode, w, h, px)
}
fn __pil_difference(a: &__XlateImage, b: &__XlateImage) -> __XlateImage {
    let (ai, bi) = (a.0.borrow(), b.0.borrow());
    if ai.mode != bi.mode || ai.w != bi.w || ai.h != bi.h {
        __xlate_raise("ValueError", "images do not match".to_string());
    }
    let px: Vec<u8> = ai
        .px
        .iter()
        .zip(bi.px.iter())
        .map(|(&x, &y)| x.abs_diff(y))
        .collect();
    __XlateImage::from_inner(&ai.mode.clone(), ai.w, ai.h, px)
}
fn __pil_mirror(a: &__XlateImage) -> __XlateImage {
    let im = a.0.borrow();
    let ch = __pil_channels(&im.mode);
    let mut px = vec![0u8; im.px.len()];
    for y in 0..im.h {
        for x in 0..im.w {
            let si = ((y * im.w + (im.w - 1 - x)) as usize) * ch;
            let di = ((y * im.w + x) as usize) * ch;
            px[di..di + ch].copy_from_slice(&im.px[si..si + ch]);
        }
    }
    __XlateImage::from_inner(&im.mode.clone(), im.w, im.h, px)
}
fn __pil_flip(a: &__XlateImage) -> __XlateImage {
    let im = a.0.borrow();
    let ch = __pil_channels(&im.mode);
    let mut px = vec![0u8; im.px.len()];
    for y in 0..im.h {
        for x in 0..im.w {
            let si = (((im.h - 1 - y) * im.w + x) as usize) * ch;
            let di = ((y * im.w + x) as usize) * ch;
            px[di..di + ch].copy_from_slice(&im.px[si..si + ch]);
        }
    }
    __XlateImage::from_inner(&im.mode.clone(), im.w, im.h, px)
}
fn __pil_invert(a: &__XlateImage) -> __XlateImage {
    let im = a.0.borrow();
    if im.mode == "RGBA" || im.mode == "LA" {
        __xlate_raise("ValueError", format!("not supported for mode {}", im.mode));
    }
    let px: Vec<u8> = im.px.iter().map(|&v| 255 - v).collect();
    __XlateImage::from_inner(&im.mode.clone(), im.w, im.h, px)
}
impl __XlateImageDraw {
    fn set_px(&self, x: i64, y: i64, color: &[u8]) {
        let mut im = self.img.0.borrow_mut();
        if x < 0 || y < 0 || x >= im.w || y >= im.h {
            return;
        }
        let ch = __pil_channels(&im.mode);
        let i = ((y * im.w + x) as usize) * ch;
        im.px[i..i + ch].copy_from_slice(color);
    }
    fn rectangle(
        &self,
        x0: i64,
        y0: i64,
        x1: i64,
        y1: i64,
        fill: Option<__XlatePilColor>,
        outline: Option<__XlatePilColor>,
        width: i64,
    ) {
        if x1 < x0 {
            __xlate_raise(
                "ValueError",
                "x1 must be greater than or equal to x0".to_string(),
            );
        }
        if y1 < y0 {
            __xlate_raise(
                "ValueError",
                "y1 must be greater than or equal to y0".to_string(),
            );
        }
        let mode = self.img.mode();
        if let Some(f) = &fill {
            let c = f.to_px(&mode);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    self.set_px(x, y, &c);
                }
            }
        }
        if let Some(o) = &outline {
            let c = o.to_px(&mode);
            let w = width.max(1);
            for i in 0..w {
                for x in (x0 + i)..=(x1 - i) {
                    self.set_px(x, y0 + i, &c);
                    self.set_px(x, y1 - i, &c);
                }
                for y in (y0 + i)..=(y1 - i) {
                    self.set_px(x0 + i, y, &c);
                    self.set_px(x1 - i, y, &c);
                }
            }
        }
    }
    fn line(&self, pts: &[(i64, i64)], fill: __XlatePilColor) {
        let mode = self.img.mode();
        let c = fill.to_px(&mode);
        for pair in pts.windows(2) {
            let (mut x, mut y) = pair[0];
            let (x1, y1) = pair[1];
            let dx = (x1 - x).abs();
            let dy = -(y1 - y).abs();
            let sx = if x < x1 { 1 } else { -1 };
            let sy = if y < y1 { 1 } else { -1 };
            let mut err = dx + dy;
            loop {
                self.set_px(x, y, &c);
                if x == x1 && y == y1 {
                    break;
                }
                let e2 = 2 * err;
                if e2 >= dy {
                    err += dy;
                    x += sx;
                }
                if e2 <= dx {
                    err += dx;
                    y += sy;
                }
            }
        }
        if pts.len() == 1 {
            self.set_px(pts[0].0, pts[0].1, &c);
        }
    }
    fn point(&self, pts: &[(i64, i64)], fill: __XlatePilColor) {
        let mode = self.img.mode();
        let c = fill.to_px(&mode);
        for &(x, y) in pts {
            self.set_px(x, y, &c);
        }
    }
}

#[derive(Clone, Debug, Default)]
struct __XlateStringIO {
    buf: Vec<char>,
    pos: usize,
}
impl __XlateStringIO {
    fn new(init: impl AsRef<str>) -> Self {
        Self {
            buf: init.as_ref().chars().collect(),
            pos: 0,
        }
    }
    fn write(&mut self, s: impl AsRef<str>) -> i64 {
        let chars: Vec<char> = s.as_ref().chars().collect();
        if chars.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, '\0');
        }
        for ch in &chars {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = *ch;
            } else {
                self.buf.push(*ch);
            }
            self.pos += 1;
        }
        chars.len() as i64
    }
    fn getvalue(&self) -> String {
        self.buf.iter().collect()
    }
    fn read(&mut self) -> String {
        if self.pos >= self.buf.len() {
            return String::new();
        }
        let out: String = self.buf[self.pos..].iter().collect();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> String {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return String::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out: String = self.buf[self.pos..end].iter().collect();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
    }
}
#[derive(Clone, Debug, Default)]
struct __XlateBytesIO {
    buf: Vec<u8>,
    pos: usize,
}
impl __XlateBytesIO {
    fn new(init: Vec<u8>) -> Self {
        Self { buf: init, pos: 0 }
    }
    fn write(&mut self, b: &[u8]) -> i64 {
        if b.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, 0u8);
        }
        for &byte in b {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = byte;
            } else {
                self.buf.push(byte);
            }
            self.pos += 1;
        }
        b.len() as i64
    }
    fn getvalue(&self) -> Vec<u8> {
        self.buf.clone()
    }
    fn read(&mut self) -> Vec<u8> {
        if self.pos >= self.buf.len() {
            return Vec::new();
        }
        let out = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> Vec<u8> {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return Vec::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out = self.buf[self.pos..end].to_vec();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
    }
}

// import io (mapped)

// import collections (mapped)

// import pathlib (mapped)

// project import `core.paths` resolved via crate::

// PIL import (subset mapped)

pub fn __data_FONT_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| crate::core::paths::__data_DEFAULT_FONT_PATH())
}

pub const TILE: i64 = 64;

pub const GAP: i64 = 6;

pub const PAD: i64 = 12;

pub const BG: (i64, i64, i64) = (24, 26, 32);

pub const FG: (i64, i64, i64) = (245, 245, 245);

// UNIMPLEMENTED: return type of `_font` cannot be determined uniquely from its return statements (core/game/hub/board_image.py:38:0)

pub const _CACHE_MAX: i64 = 32;

pub fn __data__render_cache() -> &'static OrderedDict {
    static DATA: std::sync::OnceLock<OrderedDict> = std::sync::OnceLock::new();
    DATA.get_or_init(|| Vec::new())
}

// UNIMPLEMENTED: function `render_cached` has unannotated parameter(s): key, producer (core/game/hub/board_image.py:55:0)

// UNIMPLEMENTED: function `_centered` has unannotated parameter(s): cx, cy, text, font, fill (core/game/hub/board_image.py:67:0)

pub fn render_tiles(
    rows: Vec<Vec<(String, (i64, i64, i64))>>,
    tile: i64,
    title: Option<String>,
) -> Vec<u8> {
    let mut cols = rows
        .iter()
        .cloned()
        .map(|r| ((r).len() as i64))
        .iter()
        .cloned()
        .reduce(|__a: i64, __b: i64| {
            if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) {
                __b
            } else {
                __a
            }
        })
        .unwrap_or_else(|| 0);
    let mut title_h = if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        34
    } else {
        0
    };
    let mut width = PAD * 2 + cols * tile + std::cmp::max(0, cols - 1) * GAP;
    let mut height = PAD * 2
        + title_h
        + ((rows).len() as i64) * tile
        + std::cmp::max(0, ((rows).len() as i64) - 1) * GAP;
    let mut img = __XlateImage::new(
        "RGB",
        (std::cmp::max(width, 120)),
        (std::cmp::max(height, 80)),
        {
            let __pilcol_0 = BG;
            __XlatePilColor::Tuple(vec![__pilcol_0.0, __pilcol_0.1, __pilcol_0.2])
        },
    );
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut y = PAD;
    if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += title_h;
    }
    let mut font = _font(22);
    for row in rows {
        let mut x = PAD;
        for (label, color) in row {
            todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
            if !(label).is_empty() {
                let mut bbox = todo!("UNIMPLEMENTED: PIL ImageDraw.textbbox is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
                let (mut tw, mut th) = (
                    bbox[2 as usize] - bbox[0 as usize],
                    bbox[3 as usize] - bbox[1 as usize],
                );
                todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
            }
            x += tile + GAP;
        }
        y += tile + GAP;
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    {
        let __pil_png = (img).png_bytes();
        (buf).write(&__pil_png);
    };
    buf.getvalue()
}

pub fn render_gauge(
    center: Option<i64>,
    guess: Option<i64>,
    scale: i64,
    left: String,
    right: String,
) -> Vec<u8> {
    let mut cell = 52;
    let mut width = PAD * 2 + (scale + 1) * cell;
    let mut height = 150;
    let mut img = __XlateImage::new("RGB", (width), (height), {
        let __pilcol_1 = BG;
        __XlatePilColor::Tuple(vec![__pilcol_1.0, __pilcol_1.1, __pilcol_1.2])
    });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut font = _font(18);
    let (mut y0, mut y1) = (44, 96);
    for pos in 0..scale + 1 {
        let mut x = PAD + pos * cell;
        let mut color: (i64, i64, i64) = (0i64, 0i64, 0i64);
        if center.is_none() {
            color = (70, 76, 90);
        } else {
            let mut d = (pos - center.unwrap()).abs();
            color = HashMap::from([(0, (255, 193, 7)), (1, (255, 152, 0)), (2, (255, 213, 79))])
                .get(&d)
                .cloned()
                .unwrap_or((70, 76, 90));
        }
        todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
        let mut label = format!("{}", pos);
        let mut bbox = todo!("UNIMPLEMENTED: PIL ImageDraw.textbbox is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    if guess.is_some() {
        let mut x = PAD + guess.unwrap() * cell + __floordiv(cell, 2);
        todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    if center.is_some() {
        let mut x = PAD + center.unwrap() * cell + __floordiv(cell, 2);
        todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    }
    if !(left).is_empty() {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    if !(right).is_empty() {
        let mut bbox = todo!("UNIMPLEMENTED: PIL ImageDraw.textbbox is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    {
        let __pil_png = (img).png_bytes();
        (buf).write(&__pil_png);
    };
    buf.getvalue()
}

pub const MS_NUMBER_COLORS: &[(i64, (i64, i64, i64))] = &[
    (1, (37, 99, 235)),
    (2, (22, 163, 74)),
    (3, (220, 38, 38)),
    (4, (30, 58, 138)),
    (5, (154, 52, 18)),
    (6, (13, 148, 136)),
    (7, (30, 30, 30)),
    (8, (107, 114, 128)),
];

pub const MS_HIDDEN: (i64, i64, i64) = (172, 182, 198);

pub const MS_HIDDEN_LIGHT: (i64, i64, i64) = (226, 232, 240);

pub const MS_HIDDEN_DARK: (i64, i64, i64) = (100, 110, 128);

pub const MS_OPEN_BG: (i64, i64, i64) = (224, 227, 232);

// UNIMPLEMENTED: function `_ms_flag` has unannotated parameter(s): x, y (core/game/hub/board_image.py:164:0)

// UNIMPLEMENTED: function `_ms_mine` has unannotated parameter(s): x, y (core/game/hub/board_image.py:176:0)

// UNIMPLEMENTED: function `render_minesweeper` has unannotated parameter(s): states, selected (core/game/hub/board_image.py:186:0)

pub const TILE2048_COLORS: &[(i64, (i64, i64, i64))] = &[
    (0, (205, 193, 180)),
    (2, (238, 228, 218)),
    (4, (237, 224, 200)),
    (8, (242, 177, 121)),
    (16, (245, 149, 99)),
    (32, (246, 124, 95)),
    (64, (246, 94, 59)),
    (128, (237, 207, 114)),
    (256, (237, 204, 97)),
    (512, (237, 200, 80)),
    (1024, (237, 197, 63)),
    (2048, (237, 194, 46)),
];

pub const TILE2048_SUPER: (i64, i64, i64) = (62, 58, 50);

pub fn render_2048(board: Option<Value>, tile: i64, gap: i64, pad: i64) -> Vec<u8> {
    let mut n = ((board).len() as i64);
    let mut size = pad * 2 + n * tile + (n - 1) * gap;
    let mut img = __XlateImage::new(
        "RGB",
        (size),
        (size),
        __XlatePilColor::Tuple(vec![(187), (173), (160)]),
    );
    let mut draw = __XlateImageDraw { img: (img).clone() };
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    for r in 0..n {
        for c in 0..n {
            let mut v = (board[r as usize])
                .get((c) as usize)
                .unwrap_or_else(|| {
                    __xlate_raise("IndexError", "list index out of range".to_string())
                })
                .clone();
            let (mut x, mut y) = (pad + c * (tile + gap), pad + r * (tile + gap));
            let mut color = TILE2048_COLORS
                .iter()
                .find(|(__k, _)| *__k == v)
                .map(|(_, __v)| *__v)
                .unwrap_or(TILE2048_SUPER);
            todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
            if __truthy(&(v)) {
                let mut digits = ((__str_of(&v)).chars().count() as i64);
                let mut font = _font(if digits <= 2 {
                    44
                } else {
                    if digits == 3 {
                        36
                    } else {
                        if digits == 4 {
                            29
                        } else {
                            24
                        }
                    }
                });
                let mut fill = if v <= 4 {
                    (119, 110, 101)
                } else {
                    (249, 246, 242)
                };
                _centered(
                    draw,
                    x + __floordiv(tile, 2),
                    y + __floordiv(tile, 2),
                    __str_of(&v),
                    font,
                    fill,
                );
            }
        }
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    {
        let __pil_png = (img).png_bytes();
        (buf).write(&__pil_png);
    };
    buf.getvalue()
}

// UNIMPLEMENTED: function `render_sudoku` has unannotated parameter(s): board, givens, selected (core/game/hub/board_image.py:271:0)

// UNIMPLEMENTED: function `render_nonogram` has unannotated parameter(s): selected (core/game/hub/board_image.py:319:0)

pub const WIRE_HIDDEN: (i64, i64, i64) = (96, 110, 130);

pub const WIRE_CUT: (i64, i64, i64) = (129, 199, 132);

pub const WIRE_RED: (i64, i64, i64) = (183, 28, 28);

// UNIMPLEMENTED: function `render_wirecut_board` has unannotated parameter(s): players (core/game/hub/board_image.py:386:0)

pub const BINGO_LETTERS: &str = "BINGO";

pub const BINGO_MARKED: (i64, i64, i64) = (255, 152, 0);

pub const BINGO_FREE: (i64, i64, i64) = (255, 193, 7);

pub const BINGO_UNMARKED: (i64, i64, i64) = (236, 239, 241);

// UNIMPLEMENTED: function `render_bingo_card` has unannotated parameter(s): grid, marked (core/game/hub/board_image.py:446:0)

pub const CARD_RANKS: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
);

pub const CARD_SUITS: (&str, &str, &str, &str) = ("S", "H", "D", "C");

pub const CARD_JOKER: (&str, &str) = ("JOKER", "");

pub const CARD_RED: (i64, i64, i64) = (198, 34, 44);

pub const CARD_BLACK: (i64, i64, i64) = (28, 30, 38);

pub const CARD_FACE_BG: (i64, i64, i64) = (250, 249, 245);

pub const CARD_FACE_EDGE: (i64, i64, i64) = (110, 114, 128);

pub const CARD_BACK_BG: (i64, i64, i64) = (33, 47, 112);

pub const CARD_BACK_INNER: (i64, i64, i64) = (55, 75, 148);

pub const CARD_BACK_LINE: (i64, i64, i64) = (205, 216, 245);

pub const CARD_W: i64 = 104;

pub const CARD_H: i64 = 146;

pub fn suited_card_spec(card: String, joker: String) -> (String, String) {
    if card == joker {
        return {
            let __t = (CARD_JOKER);
            (__t.0.to_string(), __t.1.to_string())
        };
    }
    card_spec(
        __xlate_slice_str(&card, Some(1 as i64), None, None),
        __xlate_str_index(&card, 0 as i64),
    )
}

// UNIMPLEMENTED: function `card_hand_file` has unannotated parameter(s): specs (core/game/hub/board_image.py:508:0)

// UNIMPLEMENTED: function `card_spec` has unannotated parameter(s): rank, suit (core/game/hub/board_image.py:519:0)

// UNIMPLEMENTED: function `_draw_suit` has unannotated parameter(s): suit (core/game/hub/board_image.py:528:0)

pub fn _card_stem(draw: __XlateImageDraw, cx: f64, cy: f64, size: f64, color: (i64, i64, i64)) {
    let mut top = cy + size * 0.08;
    let mut bottom = cy + size * 0.5;
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
}

pub fn _draw_star(draw: __XlateImageDraw, cx: &Value, cy: &Value, r: f64, color: (i64, i64, i64)) {
    // import math (mapped)
    let mut pts = vec![];
    for i in 0..10 {
        let mut ang = __truediv(-std::f64::consts::PI, 2.0)
            + __truediv((i as f64) * std::f64::consts::PI, 5.0);
        let mut rad = if __pymod(i, 2) == 0 { r } else { r * 0.45 };
        pts.push((cx + rad * (ang as f64).cos(), cy + rad * (ang as f64).sin()));
    }
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
}

// UNIMPLEMENTED: function `_card_corner` has unannotated parameter(s): spec (core/game/hub/board_image.py:581:0)

// UNIMPLEMENTED: function `_paint_card` has unannotated parameter(s): spec (core/game/hub/board_image.py:600:0)

// UNIMPLEMENTED: function `render_card` has unannotated parameter(s): spec (core/game/hub/board_image.py:652:0)

// UNIMPLEMENTED: function `render_card_hand` has unannotated parameter(s): cards (core/game/hub/board_image.py:663:0)

// UNIMPLEMENTED: function `render_card_rows` has unannotated parameter(s): rows (core/game/hub/board_image.py:703:0)

pub fn render_card_pile(count: i64, label: Option<String>, card_w: i64) -> Vec<u8> {
    let mut w = card_w;
    let mut h = (__truediv((w * CARD_H as f64), (CARD_W as f64)) as i64);
    let mut fan = 14;
    let mut width = w + fan * 2 + 190 + PAD * 2;
    let mut height = h + fan + PAD * 2;
    let mut img = __XlateImage::new("RGB", (width), (std::cmp::max(height, 120)), {
        let __pilcol_2 = BG;
        __XlatePilColor::Tuple(vec![__pilcol_2.0, __pilcol_2.1, __pilcol_2.2])
    });
    for i in 0..3 {
        _paint_card(
            img,
            PAD + i * fan,
            PAD + (2 - i) * __floordiv(fan, 2),
            w,
            h,
            (),
        );
    }
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut tx = PAD + w + fan * 2 + 22;
    _centered(
        draw,
        tx + 80,
        PAD + __floordiv(h, 2) - 18,
        format!("{}枚", count),
        _font(40),
        FG,
    );
    if (label).as_ref().is_some_and(|__x| !__x.is_empty()) {
        _centered(
            draw,
            tx + 80,
            PAD + __floordiv(h, 2) + 26,
            label.clone().unwrap(),
            _font(19),
            (170, 178, 195),
        );
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    {
        let __pil_png = (img).png_bytes();
        (buf).write(&__pil_png);
    };
    buf.getvalue()
}

// UNIMPLEMENTED: function `render_yotsuba` has unannotated parameter(s): words, hints (core/game/hub/board_image.py:766:0)

// import math (mapped)

// UNIMPLEMENTED: project import `core.game.koikoi.koikoi` has unresolved symbol(s): CARDS (core/game/hub/board_image.py:819:0)

pub const HANA_W: i64 = 88;

pub const HANA_H: i64 = 140;

pub const HANA_FACE: (i64, i64, i64) = (248, 244, 231);

pub const HANA_EDGE: (i64, i64, i64) = (96, 74, 52);

pub const HANA_GOLD: (i64, i64, i64) = (206, 156, 44);

pub const HANA_BAND: (i64, i64, i64) = (197, 48, 49);

pub const HANA_BACK_BG: (i64, i64, i64) = (146, 38, 34);

pub const HANA_BACK_EDGE: (i64, i64, i64) = (70, 22, 20);

pub const HANA_BACK_INNER: (i64, i64, i64) = (110, 26, 24);

pub const HANA_TAN_COLORS: &[(&str, (i64, i64, i64))] =
    &[("redtan", (203, 44, 44)), ("bluetan", (72, 82, 178))];

pub const HANA_TAN_PLAIN: (i64, i64, i64) = (238, 228, 196);

// UNIMPLEMENTED: function `_hana_fade` has unannotated parameter(s): color, f (core/game/hub/board_image.py:834:0)

// UNIMPLEMENTED: function `_hana_lens` has unannotated parameter(s): draw, cx, cy, length, width, ang_deg, fill (core/game/hub/board_image.py:839:0)

// UNIMPLEMENTED: function `_hana_blossom` has unannotated parameter(s): draw, cx, cy, r, petal, center (core/game/hub/board_image.py:858:0)

// UNIMPLEMENTED: function `_hana_bird` has unannotated parameter(s): draw, cx, cy, s, body (core/game/hub/board_image.py:869:0)

// UNIMPLEMENTED: function `_motif_pine` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:892:0)

// UNIMPLEMENTED: function `_motif_plum` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:935:0)

// UNIMPLEMENTED: function `_motif_cherry` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:952:0)

// UNIMPLEMENTED: function `_motif_wisteria` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:979:0)

// UNIMPLEMENTED: function `_motif_iris` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:999:0)

// UNIMPLEMENTED: function `_motif_peony` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1029:0)

// UNIMPLEMENTED: function `_motif_hagi` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1060:0)

// UNIMPLEMENTED: function `_motif_susuki` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1098:0)

// UNIMPLEMENTED: function `_motif_chrysanth` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1135:0)

// UNIMPLEMENTED: function `_motif_maple` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1168:0)

// UNIMPLEMENTED: function `_motif_rain` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1208:0)

// UNIMPLEMENTED: function `_motif_paulownia` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1249:0)

pub fn __data__HANA_MOTIFS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    (1).to_string(),
                    serde_json::to_value(&(_motif_pine)).unwrap(),
                ),
                (
                    (2).to_string(),
                    serde_json::to_value(&(_motif_plum)).unwrap(),
                ),
                (
                    (3).to_string(),
                    serde_json::to_value(&(_motif_cherry)).unwrap(),
                ),
                (
                    (4).to_string(),
                    serde_json::to_value(&(_motif_wisteria)).unwrap(),
                ),
                (
                    (5).to_string(),
                    serde_json::to_value(&(_motif_iris)).unwrap(),
                ),
                (
                    (6).to_string(),
                    serde_json::to_value(&(_motif_peony)).unwrap(),
                ),
                (
                    (7).to_string(),
                    serde_json::to_value(&(_motif_hagi)).unwrap(),
                ),
                (
                    (8).to_string(),
                    serde_json::to_value(&(_motif_susuki)).unwrap(),
                ),
                (
                    (9).to_string(),
                    serde_json::to_value(&(_motif_chrysanth)).unwrap(),
                ),
                (
                    (10).to_string(),
                    serde_json::to_value(&(_motif_maple)).unwrap(),
                ),
                (
                    (11).to_string(),
                    serde_json::to_value(&(_motif_rain)).unwrap(),
                ),
                (
                    (12).to_string(),
                    serde_json::to_value(&(_motif_paulownia)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

// UNIMPLEMENTED: function `_paint_hanafuda` has unannotated parameter(s): x, w, h, card_id (core/game/hub/board_image.py:1302:0)

pub fn hanafuda_size(card_w: i64) -> (i64, i64) {
    (
        card_w,
        (__truediv((card_w * HANA_H as f64), (HANA_W as f64)) as i64),
    )
}

// UNIMPLEMENTED: function `render_hanafuda` has unannotated parameter(s): card_id (core/game/hub/board_image.py:1362:0)

// UNIMPLEMENTED: function `render_hanafuda_hand` has unannotated parameter(s): cards, highlight (core/game/hub/board_image.py:1374:0)

pub fn render_hanafuda_rows(
    rows: Vec<Value>,
    title: Option<String>,
    card_w: i64,
    max_width: i64,
) -> Vec<u8> {
    let (mut w, mut h) = hanafuda_size(card_w);
    let mut label_h = 26;
    let mut title_h = if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        32
    } else {
        0
    };
    let mut per_row = std::cmp::max(1, __floordiv(max_width - PAD * 2 + GAP, w + GAP));
    let mut chunks = vec![];
    let mut height = PAD + title_h + PAD;
    for (label, cards) in rows {
        cards = cards.into_iter().collect::<Vec<_>>();
        let mut n_chunks = std::cmp::max(1, -(__floordiv(-((cards).len() as i64), per_row)));
        chunks.push((label, cards, n_chunks));
        height += label_h + n_chunks * h + (n_chunks - 1) * GAP + GAP;
    }
    height -= GAP;
    let mut img = __XlateImage::new(
        "RGB",
        (std::cmp::max(max_width, 200)),
        (std::cmp::max(height, 100)),
        {
            let __pilcol_3 = BG;
            __XlatePilColor::Tuple(vec![__pilcol_3.0, __pilcol_3.1, __pilcol_3.2])
        },
    );
    let mut draw = __XlateImageDraw { img: (img).clone() };
    if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    let mut label_font = _font(19);
    let mut y = PAD + title_h;
    for (label, cards, n_chunks) in chunks {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += label_h;
        for ci in 0..n_chunks {
            let mut x = PAD;
            for cid in todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported") {
                _paint_hanafuda(img, x, y, w, h, cid);
                x += w + GAP;
            }
            y += h + GAP;
        }
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    {
        let __pil_png = (img).png_bytes();
        (buf).write(&__pil_png);
    };
    buf.getvalue()
}

// UNIMPLEMENTED: function `_fit_font` has unannotated parameter(s): text, max_w (core/game/hub/board_image.py:1468:0)

pub const CODENAMES_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("red", (198, 52, 60)),
    ("blue", (44, 96, 196)),
    ("neutral", (196, 178, 138)),
    ("assassin", (38, 38, 46)),
];

pub const CODENAMES_FACE: (i64, i64, i64) = (238, 233, 218);

// UNIMPLEMENTED: function `render_codenames_board` has unannotated parameter(s): cells (core/game/hub/board_image.py:1488:0)

pub fn codenames_public_cells(
    key: Option<Value>,
    revealed: Vec<bool>,
) -> Vec<(Option<Value>, bool)> {
    (0..25)
        .collect::<Vec<i64>>()
        .iter()
        .map(|i| {
            (
                if __xlate_index(&revealed, (*i) as i64) {
                    Some(key[(*i) as usize])
                } else {
                    {
                        let _ = (());
                        None
                    }
                },
                __xlate_index(&revealed, (*i) as i64),
            )
        })
        .collect::<Vec<_>>()
}

pub fn codenames_key_cells(key: Option<Value>, revealed: Vec<bool>) -> Vec<(Value, bool)> {
    (0..25)
        .collect::<Vec<i64>>()
        .iter()
        .map(|i| (key[(*i) as usize], __xlate_index(&revealed, (*i) as i64)))
        .collect::<Vec<_>>()
}

pub const BINGO_DRAWN: (i64, i64, i64) = (232, 126, 32);

pub const BINGO_UNDRAWN: (i64, i64, i64) = (52, 56, 68);

pub fn render_bingo_board(mut drawn: &Value, cell: i64) -> Vec<u8> {
    drawn = {
        let __v = (drawn);
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    }
    .map(|n| (n as i64))
    .collect::<std::collections::HashSet<_>>();
    let mut header_h = 34;
    let mut width = PAD * 2 + 5 * cell + 4 * GAP;
    let mut height = PAD * 2 + header_h + 15 * cell + 14 * GAP;
    let mut img = __XlateImage::new("RGB", (width), (height), {
        let __pilcol_4 = BG;
        __XlatePilColor::Tuple(vec![__pilcol_4.0, __pilcol_4.1, __pilcol_4.2])
    });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut head_font = _font(24);
    let mut num_font = _font(21);
    for (col, letter) in "BINGO"
        .chars()
        .map(|__c| __c.to_string())
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        let mut x = PAD + col * (cell + GAP);
        _centered(
            draw,
            x + __floordiv(cell, 2),
            PAD + __floordiv(header_h, 2),
            letter,
            head_font,
            FG,
        );
        for row in 0..15 {
            let mut n = col * 15 + row + 1;
            let mut y = PAD + header_h + row * (cell + GAP);
            let mut color: (i64, i64, i64) = (0i64, 0i64, 0i64);
            if drawn.get(&n).is_some() {
                todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
                color = (255, 255, 255);
            } else {
                todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
                color = (148, 154, 168);
            }
            _centered(
                draw,
                x + __floordiv(cell, 2),
                y + __floordiv(cell, 2),
                format!("{}", n),
                num_font,
                color,
            );
        }
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    {
        let __pil_png = (img).png_bytes();
        (buf).write(&__pil_png);
    };
    buf.getvalue()
}

pub const BAR_BG: (i64, i64, i64) = (246, 247, 250);

pub const BAR_INK: (i64, i64, i64) = (27, 31, 42);

pub const BAR_TRACK: (i64, i64, i64) = (231, 234, 241);

pub const BAR_DEFAULT: (i64, i64, i64) = (66, 110, 210);

// UNIMPLEMENTED: function `render_bars` has unannotated parameter(s): rows, bar_color (core/game/hub/board_image.py:1587:0)

pub const MENDOU_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("宿題", (64, 110, 190)),
    ("残業", (96, 84, 170)),
    ("掃除当番", (38, 148, 120)),
    ("ゴミ出し", (110, 140, 60)),
    ("買い出し", (200, 130, 40)),
    ("プレゼン", (178, 74, 92)),
    ("修理", (90, 100, 116)),
    ("洗濯", (52, 140, 178)),
];

// UNIMPLEMENTED: function `_mendou_tiles_height` has unannotated parameter(s): rows, per_row (core/game/hub/board_image.py:1641:0)

// UNIMPLEMENTED: function `render_mendou_rows` has unannotated parameter(s): rows (core/game/hub/board_image.py:1651:0)

pub const LOVELETTER_COLORS: &[(i64, (i64, i64, i64))] = &[
    (1, (96, 104, 118)),
    (2, (64, 110, 190)),
    (3, (178, 74, 92)),
    (4, (64, 158, 120)),
    (5, (150, 96, 190)),
    (6, (200, 140, 40)),
    (7, (190, 84, 150)),
    (8, (210, 170, 60)),
];

pub fn render_loveletter_cards(mut cards: Vec<(Value, String)>, title: Option<String>) -> Vec<u8> {
    cards = {
        let __src: Vec<(i64, String)> = (cards
            .iter()
            .filter_map(|__comp_item| {
                let (rank, name) = __comp_item.clone();
                Some(((rank as i64), format!("{}", name)))
            })
            .collect::<Vec<_>>());
        __src
            .into_iter()
            .map(|__x| {
                let __t = (__x);
                (serde_json::to_value(&(__t.0)).unwrap(), __t.1)
            })
            .collect::<Vec<(Value, String)>>()
    };
    let mut title_h = if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        34
    } else {
        0
    };
    let mut width = PAD * 2
        + ((cards).len() as i64) * LOVELETTER_W
        + std::cmp::max(0, ((cards).len() as i64) - 1) * GAP;
    let mut height = PAD * 2 + title_h + LOVELETTER_H;
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut y = PAD;
    if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += title_h;
    }
    let mut rank_font = _font(52);
    for (i, (rank, name)) in cards
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        let mut x = PAD + i * (LOVELETTER_W + GAP);
        let mut color = LOVELETTER_COLORS
            .iter()
            .find(|(__k, _)| *__k == rank)
            .map(|(_, __v)| *__v)
            .unwrap_or((100, 104, 118));
        todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
        _centered(
            draw,
            x + __floordiv(LOVELETTER_W, 2),
            y + 22,
            format!("{}", rank),
            _font(26),
            (255, 255, 255),
        );
        _centered(
            draw,
            x + __floordiv(LOVELETTER_W, 2),
            y + 96,
            format!("{}", rank),
            rank_font,
            color,
        );
        let mut font = _fit_font(draw, name, LOVELETTER_W - 12, 24, 10);
        _centered(
            draw,
            x + __floordiv(LOVELETTER_W, 2),
            y + 148,
            name,
            font,
            (43, 45, 56),
        );
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    {
        let __pil_png = (img).png_bytes();
        (buf).write(&__pil_png);
    };
    buf.getvalue()
}

pub fn render_hoshi_board(rows: Vec<Value>, title: Option<String>) -> Vec<u8> {
    let mut disc = 46;
    let mut label_w = 250;
    let mut row_h = 62;
    let mut title_h = if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        36
    } else {
        0
    };
    let mut max_discs = rows
        .iter()
        .cloned()
        .map(|r| {
            (__get_or(&r, "stack", serde_json::to_value(&(0)).unwrap()) as i64)
                + __len(&__get_or(&r, "flipped", serde_json::Value::Array(vec![])))
        })
        .iter()
        .cloned()
        .reduce(|__a: i64, __b: i64| {
            if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) {
                __b
            } else {
                __a
            }
        })
        .unwrap_or_else(|| 0);
    let mut width = PAD * 2 + label_w + std::cmp::max(1, max_discs) * (disc + GAP);
    let mut height = PAD * 2 + title_h + std::cmp::max(1, ((rows).len() as i64)) * row_h;
    let mut img = __XlateImage::new(
        "RGB",
        (std::cmp::min(width, 1024)),
        (std::cmp::max(height, 80)),
        {
            let __pilcol_5 = BG;
            __XlatePilColor::Tuple(vec![__pilcol_5.0, __pilcol_5.1, __pilcol_5.2])
        },
    );
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut y = PAD;
    if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += title_h;
    }
    let mut label_font = _font(19);
    for row in rows {
        let mut label = format!("{}", __get_str(&row, "label", ""));
        let mut font = _fit_font(draw, label, label_w - 10, 19, 10);
        let mut color = if __truthy(&(__get(&row, "active"))) {
            (250, 204, 21)
        } else {
            FG
        };
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        let mut x = PAD + label_w;
        let mut cy = y + __floordiv(row_h, 2);
        for kind in {
            let __v = (__get_or(&row, "flipped", serde_json::Value::Array(vec![])));
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        } {
            if kind.as_str() == Some("star") {
                todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
                _draw_star(
                    draw,
                    &(serde_json::to_value(&(x + __floordiv(disc, 2))).unwrap()),
                    &(serde_json::to_value(&(cy)).unwrap()),
                    (disc as f64) * 0.3,
                    (120, 84, 8),
                );
            } else {
                todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
                todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
            }
            x += disc + GAP;
        }
        for _ in 0..(__get_or(&row, "stack", serde_json::to_value(&(0)).unwrap()) as i64) {
            todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
            _centered(
                draw,
                x + __floordiv(disc, 2),
                cy,
                "?",
                _font(22),
                (220, 214, 250),
            );
            x += disc + GAP;
        }
        y += row_h;
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    {
        let __pil_png = (img).png_bytes();
        (buf).write(&__pil_png);
    };
    buf.getvalue()
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (mut MENDOU_TILE_W, mut MENDOU_TILE_H) = (104, 64);
        let (mut LOVELETTER_W, mut LOVELETTER_H) = (132, 184);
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
