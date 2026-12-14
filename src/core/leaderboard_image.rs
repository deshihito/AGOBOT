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

use std::path::PathBuf;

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

fn __xlate_unicode_normalize(__form: &str, __s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    match __form {
        "NFC" => __s.nfc().collect(),
        "NFD" => __s.nfd().collect(),
        "NFKC" => __s.nfkc().collect(),
        "NFKD" => __s.nfkd().collect(),
        _ => __xlate_raise(
            "ValueError",
            format!("invalid normalization form {:?}", __form),
        ),
    }
}
fn __xlate_html_unescape(__s: &str) -> String {
    fn named(__name: &str) -> Option<&'static str> {
        Some(match __name {
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "quot" => "\"",
            "apos" => "'",
            "nbsp" => "\u{a0}",
            "copy" => "\u{a9}",
            "reg" => "\u{ae}",
            "trade" => "\u{2122}",
            "hellip" => "\u{2026}",
            "mdash" => "\u{2014}",
            "ndash" => "\u{2013}",
            "lsquo" => "\u{2018}",
            "rsquo" => "\u{2019}",
            "ldquo" => "\u{201c}",
            "rdquo" => "\u{201d}",
            "laquo" => "\u{ab}",
            "raquo" => "\u{bb}",
            "times" => "\u{d7}",
            "divide" => "\u{f7}",
            "plusmn" => "\u{b1}",
            "deg" => "\u{b0}",
            "micro" => "\u{b5}",
            "para" => "\u{b6}",
            "middot" => "\u{b7}",
            "bull" => "\u{2022}",
            "dagger" => "\u{2020}",
            "Dagger" => "\u{2021}",
            "permil" => "\u{2030}",
            "prime" => "\u{2032}",
            "Prime" => "\u{2033}",
            "euro" => "\u{20ac}",
            "pound" => "\u{a3}",
            "yen" => "\u{a5}",
            "cent" => "\u{a2}",
            "curren" => "\u{a4}",
            "sect" => "\u{a7}",
            "uml" => "\u{a8}",
            "ordf" => "\u{aa}",
            "ordm" => "\u{ba}",
            "iexcl" => "\u{a1}",
            "iquest" => "\u{bf}",
            "szlig" => "\u{df}",
            "agrave" => "\u{e0}",
            "aacute" => "\u{e1}",
            "acirc" => "\u{e2}",
            "atilde" => "\u{e3}",
            "auml" => "\u{e4}",
            "aring" => "\u{e5}",
            "aelig" => "\u{e6}",
            "ccedil" => "\u{e7}",
            "egrave" => "\u{e8}",
            "eacute" => "\u{e9}",
            "ecirc" => "\u{ea}",
            "euml" => "\u{eb}",
            "igrave" => "\u{ec}",
            "iacute" => "\u{ed}",
            "icirc" => "\u{ee}",
            "iuml" => "\u{ef}",
            "ntilde" => "\u{f1}",
            "ograve" => "\u{f2}",
            "oacute" => "\u{f3}",
            "ocirc" => "\u{f4}",
            "otilde" => "\u{f5}",
            "ouml" => "\u{f6}",
            "oslash" => "\u{f8}",
            "ugrave" => "\u{f9}",
            "uacute" => "\u{fa}",
            "ucirc" => "\u{fb}",
            "uuml" => "\u{fc}",
            "yacute" => "\u{fd}",
            "yuml" => "\u{ff}",
            "alpha" => "\u{3b1}",
            "beta" => "\u{3b2}",
            "gamma" => "\u{3b3}",
            "delta" => "\u{3b4}",
            "epsilon" => "\u{3b5}",
            "lambda" => "\u{3bb}",
            "mu" => "\u{3bc}",
            "pi" => "\u{3c0}",
            "sigma" => "\u{3c3}",
            "omega" => "\u{3c9}",
            "infin" => "\u{221e}",
            "ne" => "\u{2260}",
            "le" => "\u{2264}",
            "ge" => "\u{2265}",
            "minus" => "\u{2212}",
            "lowast" => "\u{2217}",
            "radic" => "\u{221a}",
            "prop" => "\u{221d}",
            "part" => "\u{2202}",
            "int" => "\u{222b}",
            "asymp" => "\u{2248}",
            "equiv" => "\u{2261}",
            "isin" => "\u{2208}",
            "notin" => "\u{2209}",
            "prod" => "\u{220f}",
            "sum" => "\u{2211}",
            "larr" => "\u{2190}",
            "uarr" => "\u{2191}",
            "rarr" => "\u{2192}",
            "darr" => "\u{2193}",
            "harr" => "\u{2194}",
            "spades" => "\u{2660}",
            "clubs" => "\u{2663}",
            "hearts" => "\u{2665}",
            "diams" => "\u{2666}",
            "check" => "\u{2713}",
            "cross" => "\u{2717}",
            "star" => "\u{2605}",
            "phone" => "\u{260e}",
            "female" => "\u{2640}",
            "male" => "\u{2642}",
            "music" => "\u{266b}",
            _ => return None,
        })
    }
    let mut __out = String::new();
    let mut __rest = __s;
    while let Some(__amp) = __rest.find('&') {
        __out.push_str(&__rest[..__amp]);
        let __tail = &__rest[__amp + 1..];
        let __semi = __tail.find(';').filter(|__i| *__i <= 32);
        match __semi {
            Some(__i) => {
                let __ent = &__tail[..__i];
                let __decoded: Option<String> = if let Some(__num) = __ent.strip_prefix('#') {
                    let __cp = if let Some(__hex) = __num.strip_prefix(['x', 'X']) {
                        u32::from_str_radix(__hex, 16).ok()
                    } else {
                        __num.parse::<u32>().ok()
                    };
                    __cp.and_then(char::from_u32).map(|__c| __c.to_string())
                } else {
                    named(__ent).map(|__v| __v.to_string())
                };
                match __decoded {
                    Some(__d) => {
                        __out.push_str(&__d);
                        __rest = &__tail[__i + 1..];
                    }
                    None => {
                        __out.push('&');
                        __rest = __tail;
                    }
                }
            }
            None => {
                __out.push('&');
                __rest = __tail;
            }
        }
    }
    __out.push_str(__rest);
    __out
}
fn __xlate_html_escape(__s: &str, __quote: bool) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '&' => __out.push_str("&amp;"),
            '<' => __out.push_str("&lt;"),
            '>' => __out.push_str("&gt;"),
            '"' if __quote => __out.push_str("&quot;"),
            '\'' if __quote => __out.push_str("&#x27;"),
            _ => __out.push(__c),
        }
    }
    __out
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

// import hashlib (mapped)

// import io (mapped)

// import unicodedata (mapped)

// import dataclasses (mapped)

// PIL import (subset mapped)

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached (core/leaderboard_image.py:24:0)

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

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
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

pub fn __data__BOARD_FONT_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::core::game::hub::board_image::__data_FONT_PATH()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .join("assets")
            .join("fonts")
            .join("MPLUSRounded1c-Regular.ttf")
    })
}

// UNIMPLEMENTED: return type of `_font` cannot be determined uniquely from its return statements (core/leaderboard_image.py:72:0)

// UNIMPLEMENTED: function `_text_w` has unannotated parameter(s): font (core/leaderboard_image.py:81:0)

pub fn _has_ink(text: String) -> bool {
    let mut font = _font(32);
    let mut probe = __XlateImageDraw {
        img: (__XlateImage::new("L", (8), (8), __XlatePilColor::Int(0))).clone(),
    };
    let mut bbox = todo!("UNIMPLEMENTED: PIL ImageDraw.textbbox is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut canvas = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL Image.getextrema is unsupported (no proven rule)")[(1) as usize] > 0
}

pub fn board_safe_name(name: Option<String>, fallback: String) -> String {
    let mut folded = __xlate_unicode_normalize(
        &"NFKC",
        &format!("{}", {
            let __v = (name).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                "".to_string()
            }
        }),
    )
    .trim()
    .to_string();
    if __truthy(
        &({
            let __v = (folded).clone();
            if !(__v).is_empty() {
                serde_json::to_value(&(_has_ink(folded))).unwrap()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        return folded;
    }
    format!("{}", {
        let __v = (fallback).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    })
}

// UNIMPLEMENTED: function `fit_text` has unannotated parameter(s): font (core/leaderboard_image.py:111:0)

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

pub fn placeholder_avatar(user_id: Option<i64>, name: String, size: i64) -> __XlateImage {
    let mut seed = if user_id.is_some() {
        ((user_id.unwrap()) as i64)
    } else {
        {
            let __v = (name).clone();
            if !(__v).is_empty() {
                __v
            } else {
                "?".to_string()
            }
        }
        .chars()
        .map(|__c| __c.to_string())
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
        .collect::<Vec<_>>()
        .iter()
        .map(|(i, c)| (i + 1) * __xlate_ord(&c))
        .sum::<i64>()
    };
    let mut color = {
        let __tup = _PLACEHOLDER_COLORS;
        match (__pymod(seed, ((_PLACEHOLDER_COLORS).len() as i64)) as i64) {
            0 => __tup.0.clone(),
            1 => __tup.1.clone(),
            2 => __tup.2.clone(),
            3 => __tup.3.clone(),
            4 => __tup.4.clone(),
            5 => __tup.5.clone(),
            6 => __tup.6.clone(),
            7 => __tup.7.clone(),
            -8 => __tup.0.clone(),
            -7 => __tup.1.clone(),
            -6 => __tup.2.clone(),
            -5 => __tup.3.clone(),
            -4 => __tup.4.clone(),
            -3 => __tup.5.clone(),
            -2 => __tup.6.clone(),
            -1 => __tup.7.clone(),
            _ => __xlate_raise("IndexError", "tuple index out of range".to_string()),
        }
    };
    let mut img = __XlateImage::new("RGB", (size), (size), {
        let __pilcol_0 = color;
        __XlatePilColor::Tuple(vec![__pilcol_0.0, __pilcol_0.1, __pilcol_0.2])
    });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut initial = {
        let __v = (__xlate_slice_str(
            &{
                let __v = (name).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "?".to_string()
                }
            }
            .trim()
            .to_string(),
            None,
            Some(1 as i64),
            None,
        ))
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            "?".to_string()
        }
    };
    let mut font = _font((((size as f64) * 0.52) as i64));
    let mut bbox = todo!("UNIMPLEMENTED: PIL ImageDraw.textbbox is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    img
}

pub fn circle_avatar(
    user_id: Option<i64>,
    name: String,
    avatar_bytes: Option<Vec<u8>>,
    size: i64,
) -> __XlateImage {
    let mut img = ();
    if (avatar_bytes).as_ref().is_some_and(|__x| !__x.is_empty()) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_2: Option<__XlateImage> = None;
            let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_1 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<__XlateImage> {
                    let mut src = todo!("UNIMPLEMENTED: PIL Image.open is unsupported (image decoding (PNG/JPEG/GIF) is not proven pixel-identical)").convert("RGBA");
                    src.thumbnail((size * 2, size * 2), Image.LANCZOS);
                    let mut canvas = __XlateImage::new(
                        "RGBA",
                        (size),
                        (size),
                        __XlatePilColor::Tuple(vec![(0), (0), (0), (0)]),
                    );
                    let mut scale = std::cmp::max(
                        __truediv((size as f64), (src.width as f64)),
                        __truediv((size as f64), (src.height as f64)),
                    );
                    let mut resized = src.resize(
                        (
                            std::cmp::max(1, ((src.width * scale) as i64)),
                            std::cmp::max(1, ((src.height * scale) as i64)),
                        ),
                        Image.LANCZOS,
                    );
                    todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)");
                    img = canvas;
                    None
                },
            ));
            match __try_res_1 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_2 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<__XlateImage> {
                                    img = ();
                                    None
                                },
                            ));
                            match __h_res_4 {
                                Ok(__hr) => {
                                    __try_ret_2 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_3 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_3 = Some(__payload);
                        }
                    } else {
                        __try_pend_3 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_3 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_2 {
                return __v;
            }
        }
    }
    if img.is_none() {
        img = (placeholder_avatar(user_id, name, size)).convert("RGBA");
    }
    let mut mask = __XlateImage::new("L", (size), (size), __XlatePilColor::Int(0));
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    let mut out = __XlateImage::new(
        "RGBA",
        (size),
        (size),
        __XlatePilColor::Tuple(vec![(0), (0), (0), (0)]),
    );
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    out
}

// UNIMPLEMENTED: function `draw_bar` has unannotated parameter(s): color (core/leaderboard_image.py:172:0)

// UNIMPLEMENTED: function `_darken` has unannotated parameter(s): color (core/leaderboard_image.py:181:0)

// UNIMPLEMENTED: function `_tint` has unannotated parameter(s): color (core/leaderboard_image.py:185:0)

// UNIMPLEMENTED: function `_card_rect` has unannotated parameter(s): box, fill, border (core/leaderboard_image.py:190:0)

pub fn _medal(draw: __XlateImageDraw, cx: i64, cy: i64, r: i64, rank: i64) {
    let mut color = MEDAL_FILLS
        .iter()
        .find(|(__k, _)| *__k == rank)
        .map(|(_, __v)| *__v);
    if color.is_none() {
        return;
    }
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    let mut font = _font((((r as f64) * 1.1) as i64));
    let mut text = format!("{}", rank);
    let mut bbox = todo!("UNIMPLEMENTED: PIL ImageDraw.textbbox is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
}

// UNIMPLEMENTED: function `_version_of` has unannotated parameter(s): sections, avatars (core/leaderboard_image.py:216:0)

// UNIMPLEMENTED: function `render_leaderboard_png` has unannotated parameter(s): sections, accent, highlight_user_id, avatars (core/leaderboard_image.py:230:0)

// UNIMPLEMENTED: function `_draw_leaderboard` has unannotated parameter(s): sections, accent, highlight_user_id, avatars (core/leaderboard_image.py:250:0)

// UNIMPLEMENTED: function `_draw_podium` has unannotated parameter(s): top_rows, avatars, highlight_user_id, accent (core/leaderboard_image.py:305:0)

// UNIMPLEMENTED: function `_draw_row` has unannotated parameter(s): row, rank, avatars, highlight_user_id, accent (core/leaderboard_image.py:347:0)

// UNIMPLEMENTED: function `fetch_avatar_bytes` has unannotated parameter(s): bot, user_ids (core/leaderboard_image.py:383:0)

fn main() {}
