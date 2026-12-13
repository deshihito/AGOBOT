//! AI回答に含まれるLaTeX数式をDiscordで読める形に変換する。
//!
//! Discordは数式を描画できないため、次のように処理する。
//!
//! * ``$$...$$`` / ``\[...\]`` / ``\begin{align}...`` などの独立数式
//!     → matplotlib(mathtext)でPNG画像にし、本文には ``【数式 n】`` を置く。
//!       複数ある場合は ``compose()`` で縦に並べた1枚の画像にまとめ、embedの画像として使う
//! * ``$...$`` / ``\(...\)`` などの文中数式
//!     → Unicode文字（α, x², √2 など）に置き換える。変換できない場合は画像にする
//! * 描画できない式（行列・日本語入り・未対応コマンドなど）
//!     → ```latex コードブロックとして原文のまま表示する
//!
//! コードブロック・インラインコードの中身は一切変換しない。
//! 依存: matplotlib（無い場合は画像化せずコードブロック表示にフォールバック）。

use std::collections::HashMap;

use std::collections::HashSet;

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
async fn __xlate_catch_future<T, F: std::future::Future<Output = T>>(
    __f: F,
) -> Result<T, Box<dyn std::any::Any + Send>> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(__v)) => std::task::Poll::Ready(Ok(__v)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__payload)),
        }
    })
    .await
}
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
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
struct __XlateLock {
    state: std::sync::Mutex<bool>,
    cv: std::sync::Condvar,
}
impl __XlateLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new(false),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let mut g = self.state.lock().unwrap();
        while *g {
            g = self.cv.wait(g).unwrap();
        }
        *g = true;
        true
    }
    fn release(&self) {
        let mut g = self.state.lock().unwrap();
        if !*g {
            __xlate_raise("RuntimeError", "release unlocked lock".to_string());
        }
        *g = false;
        self.cv.notify_one();
    }
    fn locked(&self) -> bool {
        *self.state.lock().unwrap()
    }
}
struct __XlateRLock {
    state: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    cv: std::sync::Condvar,
}
impl __XlateRLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new((None, 0)),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        loop {
            match g.0 {
                None => {
                    *g = (Some(me), 1);
                    return true;
                }
                Some(owner) if owner == me => {
                    g.1 += 1;
                    return true;
                }
                _ => {
                    g = self.cv.wait(g).unwrap();
                }
            }
        }
    }
    fn release(&self) {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        if g.0 != Some(me) {
            __xlate_raise(
                "RuntimeError",
                "cannot release un-acquired lock".to_string(),
            );
        }
        g.1 -= 1;
        if g.1 == 0 {
            g.0 = None;
            self.cv.notify_one();
        }
    }
    fn locked(&self) -> bool {
        self.state.lock().unwrap().0.is_some()
    }
    fn _is_owned(&self) -> bool {
        self.state.lock().unwrap().0 == Some(std::thread::current().id())
    }
}
struct __XlateLockGuard {
    lock: std::sync::Arc<__XlateLock>,
}
impl Drop for __XlateLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}
struct __XlateRLockGuard {
    lock: std::sync::Arc<__XlateRLock>,
}
impl Drop for __XlateRLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// import re (mapped)

// import threading (mapped)

// import dataclasses (mapped)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.ai.ai_latex"))
}

pub const MAX_IMAGES: i64 = 8;

pub const MAX_FORMULA_CHARS: i64 = 1500;

pub const MAX_FORMULA_ROWS: i64 = 12;

pub const FONT_SIZE: i64 = 12;

pub const DPI: i64 = 150;

pub const PAD_PX: i64 = 14;

pub const ROW_GAP_RATIO: f64 = 0.4;

pub const FG_COLOR: &str = "#111111";

pub const BG_COLOR: &str = "#ffffff";

pub const SYSTEM_HINT: &str = "数式はLaTeX記法で書いてください。独立した数式は $$...$$、文中の数式は $...$ を使います。数式の中に日本語は入れず、\\frac, \\sqrt, \\sum, \\int, 上付き・下付き、ギリシャ文字などの基本的なコマンドだけを使い、\\begin{pmatrix} や \\begin{cases} などの環境は避けてください。複数行になる式は行ごとに別々の $$...$$ に分けてください。ドル記号そのものは \\$ と書いてください。";

#[derive(Clone, Debug, serde::Serialize)]
pub struct LatexRenderError {
    pub message: String,
}
impl LatexRenderError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for LatexRenderError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct MathImage {
    pub number: i64,
    pub marker: String,
    pub filename: String,
    pub data: Vec<u8>,
    pub alt: String,
}
impl std::fmt::Display for MathImage {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "MathImage(")?;
        write!(__f, "number={}", self.number)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "marker='{}'",
            self.marker.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "filename='{}'",
            self.filename.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "data={:?}", self.data)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "alt='{}'",
            self.alt.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl MathImage {
    pub fn __xlate_placeholder() -> Self {
        Self {
            number: 0i64,
            marker: String::new(),
            filename: String::new(),
            data: Vec::new(),
            alt: String::new(),
        }
    }
    pub fn new(number: i64, marker: String, filename: String, data: Vec<u8>, alt: String) -> Self {
        Self {
            number,
            marker,
            filename,
            data,
            alt,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct LatexResult {
    pub text: String,
    pub images: Vec<MathImage>,
}
impl std::fmt::Display for LatexResult {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "LatexResult(")?;
        write!(
            __f,
            "text='{}'",
            self.text.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "images={:?}", self.images)?;
        write!(__f, ")")
    }
}
impl LatexResult {
    pub fn __xlate_placeholder() -> Self {
        Self {
            text: String::new(),
            images: Vec::new(),
        }
    }
    pub fn new(text: String, images: Vec<MathImage>) -> Self {
        Self { text, images }
    }
}

pub fn __data__CODE_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&format!("(?s){}", "(```.*?```|`[^`\\n]+`)")))
}

pub fn __data__MATH_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&format!("(?s){}", "\\$\\$(?P<d1>.+?)\\$\\$|\\\\\\[(?P<d2>.+?)\\\\\\]|\\\\begin\\{(?P<env>align\\*?|aligned\\*?|equation\\*?|gather\\*?|eqnarray\\*?)\\}(?P<d3>.+?)\\\\end\\{(?P=env)\\}|\\\\\\((?P<i1>.+?)\\\\\\)|(?<![\\\\$])\\$(?![\\s$])(?P<i2>[^$\\n]+?)(?<![\\s\\\\])\\$(?![\\d$])")))
}

pub fn __data__WIDE_CHAR_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"[\\u3000-\\u9fff\\uff00-\\uffef\\uac00-\\ud7af]"))
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct _Formula {
    pub src: String,
    pub display: bool,
    pub text: String,
}
impl std::fmt::Display for _Formula {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "_Formula(")?;
        write!(
            __f,
            "src='{}'",
            self.src.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "display={}",
            if self.display { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "text='{}'",
            self.text.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl _Formula {
    pub fn __xlate_placeholder() -> Self {
        Self {
            src: String::new(),
            display: false,
            text: String::new(),
        }
    }
    pub fn new(src: String, display: bool, text: String) -> Self {
        Self { src, display, text }
    }
}

pub fn __data__PREPARE_SUBS() -> &'static Vec<(__XlatePattern, String)> {
    static DATA: std::sync::OnceLock<Vec<(__XlatePattern, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| vec![(__XlatePattern::new(&"\\\\(?:displaystyle|textstyle|scriptstyle|scriptscriptstyle|limits|nolimits|nonumber|notag)(?![a-zA-Z])"), "".to_string()), (__XlatePattern::new(&"\\\\(?:label|tag)\\{[^{}]*\\}"), "".to_string()), (__XlatePattern::new(&"\\\\(?:big|Big|bigg|Bigg)[lrm]?(?![a-zA-Z])"), "".to_string()), (__XlatePattern::new(&"\\\\(?:dfrac|tfrac)(?![a-zA-Z])"), "\\\\frac".to_string()), (__XlatePattern::new(&"\\\\implies(?![a-zA-Z])"), "\\\\Rightarrow".to_string()), (__XlatePattern::new(&"\\\\impliedby(?![a-zA-Z])"), "\\\\Leftarrow".to_string()), (__XlatePattern::new(&"\\\\land(?![a-zA-Z])"), "\\\\wedge".to_string()), (__XlatePattern::new(&"\\\\lor(?![a-zA-Z])"), "\\\\vee".to_string()), (__XlatePattern::new(&"\\\\[lr]vert(?![a-zA-Z])"), "|".to_string()), (__XlatePattern::new(&"\\\\coloneqq(?![a-zA-Z])"), ":=".to_string()), (__XlatePattern::new(&"\\\\(?:bm|boldsymbol|textbf)(?![a-zA-Z])"), "\\\\mathbf".to_string()), (__XlatePattern::new(&"\\\\textit(?![a-zA-Z])"), "\\\\mathit".to_string()), (__XlatePattern::new(&"\\\\(?:operatorname\\*?|textrm|mbox)(?![a-zA-Z])"), "\\\\mathrm".to_string()), (__XlatePattern::new(&"\\\\pmod\\{([^{}]*)\\}"), ("\\\\ (\\\\mathrm{mod}\\\\ \\1)").to_string()), (__XlatePattern::new(&"\\\\bmod(?![a-zA-Z])"), ("\\\\ \\\\mathrm{mod}\\\\ ").to_string()), (__XlatePattern::new(&"\\\\(?:underline|boxed|cancel)\\{([^{}]*)\\}"), "\\1".to_string()), (__XlatePattern::new(&"\\\\(?:underbrace|overbrace)\\{([^{}]*)\\}(?:[_^]\\{[^{}]*\\})?"), "\\1".to_string()), (__XlatePattern::new(&"\\\\xrightarrow\\{[^{}]*\\}"), "\\\\rightarrow".to_string()), (__XlatePattern::new(&"\\\\stackrel\\{[^{}]*\\}\\{([^{}]*)\\}"), "\\1".to_string()), (__XlatePattern::new(&"\\\\square(?![a-zA-Z])"), "\\\\Box".to_string())])
}

pub fn __data__TEXT_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"\\\\text\\{([^{}]*)\\}"))
}

pub fn __data__ROW_SPLIT_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"\\\\\\\\(?:\\[[^\\]]*\\])?"))
}

pub fn _prepare_rows(src: String) -> Vec<String> {
    let mut s = src.trim().to_string();
    if (__data__WIDE_CHAR_RE().search(&s))
        .as_ref()
        .is_some_and(|__x| true)
    {
        __xlate_raise(
            "LatexRenderError|Exception|Exception",
            format!("{}", "日本語など描画できない文字を含む"),
        );
    }
    if ((s).chars().count() as i64) > MAX_FORMULA_CHARS {
        __xlate_raise(
            "LatexRenderError|Exception|Exception",
            format!("{}", "式が長すぎる"),
        );
    }
    for (pattern, repl) in __data__PREPARE_SUBS() {
        s = pattern.sub(&repl, &s);
    }
    s = __data__TEXT_RE().sub(
        &|m| {
            format!(
                "{}{}",
                format!("{}{}", "\\text{", m.group(1).replace(" ", "\\ ")),
                "}"
            )
        },
        &s,
    );
    s = __XlatePattern::new(&"\\\\begin\\{(?:align|aligned|gather|equation|eqnarray)\\*?\\}|\\\\end\\{(?:align|aligned|gather|equation|eqnarray)\\*?\\}").sub(&"", &s);
    s = s.replace(&"&", &" ");
    let mut rows = __data__ROW_SPLIT_RE()
        .split(&s)
        .iter()
        .map(|r| (*r).trim().to_string())
        .collect::<Vec<_>>();
    rows = rows
        .iter()
        .filter(|r| !(**r).is_empty())
        .map(|r| (*r).clone())
        .collect::<Vec<_>>();
    if !(!(rows).is_empty()) {
        __xlate_raise(
            "LatexRenderError|Exception|Exception",
            format!("{}", "空の式"),
        );
    }
    if ((rows).len() as i64) > MAX_FORMULA_ROWS {
        __xlate_raise(
            "LatexRenderError|Exception|Exception",
            format!("{}", "行数が多すぎる"),
        );
    }
    rows
}

pub fn __data__RENDER_LOCK() -> &'static std::sync::Arc<__XlateLock> {
    static DATA: std::sync::OnceLock<std::sync::Arc<__XlateLock>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLock::new())
}

pub fn _render_png(src: String) -> Vec<u8> {
    let mut rows = _prepare_rows(src);
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Vec<u8>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
                // UNIMPLEMENTED: import `matplotlib` has no Rust mapping (core/general/ai/ai_latex.py:140:8)
                // UNIMPLEMENTED: import `matplotlib.backends.backend_agg` has no Rust mapping (core/general/ai/ai_latex.py:141:8)
                // UNIMPLEMENTED: import `matplotlib.figure` has no Rust mapping (core/general/ai/ai_latex.py:142:8)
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
                    if __xlate_exc_matches(&__exc, "ImportError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<u8>> {
                                let exc: String = __exc.msg.clone();
                                __xlate_raise(
                                    "LatexRenderError|Exception|Exception",
                                    format!("{}", "matplotlibが未インストール"),
                                );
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
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<Vec<u8>> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
                // UNIMPLEMENTED: `with` context manager is unsupported (core/general/ai/ai_latex.py:147:8)
                None
            }));
        match __try_res_4 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_5 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "LatexRenderError") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<u8>> {
                                __xlate_raise(&__exc.kind, __exc.msg.clone());
                                None
                            },
                        ));
                        match __h_res_7 {
                            Ok(__hr) => {
                                __try_ret_5 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_6 = Some(__hp);
                            }
                        }
                    } else if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<u8>> {
                                let exc: String = __exc.msg.clone();
                                __xlate_raise(
                                    "LatexRenderError|Exception|Exception",
                                    format!("{}", format!("mathtextで描画できない: {}", exc)),
                                );
                                None
                            },
                        ));
                        match __h_res_8 {
                            Ok(__hr) => {
                                __try_ret_5 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_6 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_6 = Some(__payload);
                    }
                } else {
                    __try_pend_6 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_6 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_5 {
            return __v;
        }
    }
    unreachable!();
}

pub const _GREEK: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ϵ"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("vartheta", "ϑ"),
    ("iota", "ι"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("varpi", "ϖ"),
    ("rho", "ρ"),
    ("varrho", "ϱ"),
    ("sigma", "σ"),
    ("varsigma", "ς"),
    ("tau", "τ"),
    ("upsilon", "υ"),
    ("phi", "ϕ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Sigma", "Σ"),
    ("Upsilon", "Υ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
];

pub const _SYMBOLS: &[(&str, &str)] = &[
    ("times", "×"),
    ("cdot", "·"),
    ("div", "÷"),
    ("pm", "±"),
    ("mp", "∓"),
    ("leq", "≤"),
    ("le", "≤"),
    ("leqslant", "≤"),
    ("geq", "≥"),
    ("ge", "≥"),
    ("geqslant", "≥"),
    ("neq", "≠"),
    ("ne", "≠"),
    ("approx", "≈"),
    ("equiv", "≡"),
    ("sim", "∼"),
    ("simeq", "≃"),
    ("propto", "∝"),
    ("infty", "∞"),
    ("partial", "∂"),
    ("nabla", "∇"),
    ("in", "∈"),
    ("notin", "∉"),
    ("ni", "∋"),
    ("subset", "⊂"),
    ("subseteq", "⊆"),
    ("supset", "⊃"),
    ("supseteq", "⊇"),
    ("cup", "∪"),
    ("cap", "∩"),
    ("emptyset", "∅"),
    ("varnothing", "∅"),
    ("setminus", "∖"),
    ("forall", "∀"),
    ("exists", "∃"),
    ("neg", "¬"),
    ("lnot", "¬"),
    ("wedge", "∧"),
    ("land", "∧"),
    ("vee", "∨"),
    ("lor", "∨"),
    ("to", "→"),
    ("rightarrow", "→"),
    ("leftarrow", "←"),
    ("leftrightarrow", "↔"),
    ("Rightarrow", "⇒"),
    ("Leftarrow", "⇐"),
    ("Leftrightarrow", "⇔"),
    ("implies", "⇒"),
    ("iff", "⇔"),
    ("mapsto", "↦"),
    ("uparrow", "↑"),
    ("downarrow", "↓"),
    ("sum", "∑"),
    ("prod", "∏"),
    ("int", "∫"),
    ("oint", "∮"),
    ("ldots", "…"),
    ("dots", "…"),
    ("cdots", "⋯"),
    ("circ", "∘"),
    ("degree", "°"),
    ("angle", "∠"),
    ("perp", "⊥"),
    ("parallel", "∥"),
    ("hbar", "ℏ"),
    ("ell", "ℓ"),
    ("Re", "ℜ"),
    ("Im", "ℑ"),
    ("aleph", "ℵ"),
    ("therefore", "∴"),
    ("because", "∵"),
    ("ll", "≪"),
    ("gg", "≫"),
    ("star", "⋆"),
    ("ast", "∗"),
    ("dagger", "†"),
    ("prime", "′"),
    ("langle", "⟨"),
    ("rangle", "⟩"),
    ("lfloor", "⌊"),
    ("rfloor", "⌋"),
    ("lceil", "⌈"),
    ("rceil", "⌉"),
    ("mid", "∣"),
    ("oplus", "⊕"),
    ("otimes", "⊗"),
    ("triangle", "△"),
    ("square", "□"),
    ("quad", " "),
    ("qquad", "  "),
    ("lbrace", "{"),
    ("rbrace", "}"),
    ("vert", "|"),
    ("lvert", "|"),
    ("rvert", "|"),
    ("Vert", "‖"),
];

pub fn __data__FUNCS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "sin".to_string(),
            "cos".to_string(),
            "tan".to_string(),
            "cot".to_string(),
            "sec".to_string(),
            "csc".to_string(),
            "arcsin".to_string(),
            "arccos".to_string(),
            "arctan".to_string(),
            "sinh".to_string(),
            "cosh".to_string(),
            "tanh".to_string(),
            "log".to_string(),
            "ln".to_string(),
            "lg".to_string(),
            "exp".to_string(),
            "lim".to_string(),
            "limsup".to_string(),
            "liminf".to_string(),
            "max".to_string(),
            "min".to_string(),
            "sup".to_string(),
            "inf".to_string(),
            "det".to_string(),
            "gcd".to_string(),
            "arg".to_string(),
            "deg".to_string(),
            "dim".to_string(),
            "ker".to_string(),
            "Pr".to_string(),
            "mod".to_string(),
        ])
    })
}

pub const _BLACKBOARD: &[(&str, &str)] = &[
    ("R", "ℝ"),
    ("N", "ℕ"),
    ("Z", "ℤ"),
    ("Q", "ℚ"),
    ("C", "ℂ"),
    ("P", "ℙ"),
    ("H", "ℍ"),
];

pub fn __data__WRAP_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"\\\\(?:text|mathrm|mathbf|mathit|mathsf|mathtt|mathcal|mathscr|mathfrak|operatorname|boldsymbol|bm)\\{([^{}]*)\\}"))
}

pub fn __data__BB_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"\\\\mathbb\\{([^{}]*)\\}"))
}

pub fn __data__FRAC_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"\\\\[dt]?frac\\{([^{}]*)\\}\\{([^{}]*)\\}"))
}

pub fn __data__SQRT_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"\\\\sqrt\\{([^{}]*)\\}"))
}

pub fn __data__CMD_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"\\\\([a-zA-Z]+|[,;:! |])"))
}

pub fn __data__SCRIPT_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"([\\^_])(\\{[^{}]*\\}|[^\\s{}])"))
}

pub fn _paren(mut text: String) -> String {
    text = text.trim().to_string();
    if (__XlatePattern::new(&"[\\w.·]+").fullmatch(&text))
        .as_ref()
        .is_some_and(|__x| true)
    {
        text
    } else {
        format!("({})", text)
    }
}

pub fn _script(kind: String, mut body: String) -> String {
    body = body.trim().to_string();
    if body.starts_with(&"{") && body.ends_with(&"}") {
        body = __xlate_slice_str(&body, Some(1 as i64), Some(-1 as i64), None);
    }
    let mut table = if kind.as_str() == "^" { _SUP } else { _SUB };
    if __truthy(
        &({
            let __v = (body).clone();
            if !(__v).is_empty() {
                serde_json::to_value(
                    &(body
                        .chars()
                        .map(|__c| __c.to_string())
                        .all(|ch| table.contains_key(&(*ch)))),
                )
                .unwrap()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        return (body.chars().map(|__c| __c.to_string()).map(|ch| {
            table
                .get(&ch)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ch)))
                .clone()
        }))
        .collect::<Vec<_>>()
        .join("");
    }
    if ((body).chars().count() as i64) == 1 {
        format!("{}{}", kind, body)
    } else {
        format!("{}({})", kind, body)
    }
}

// UNIMPLEMENTED: function `_command` has unannotated parameter(s): match (core/general/ai/ai_latex.py:237:0)

pub fn to_unicode(src: String) -> Option<String> {
    let mut s = src.trim().to_string();
    s = s
        .replace(&"\\{", &"\0L")
        .replace(&"\\}", &"\0R")
        .replace(&"\\$", &"$")
        .replace(&"\\%", &"%")
        .replace(&"\\&", &"&");
    s = __XlatePattern::new(&"\\\\(?:left|right)\\s*\\.").sub(&"", &s);
    s = __XlatePattern::new(
        &"\\\\(?:left|right|big|Big|bigg|Bigg|displaystyle|textstyle)[lrm]?(?![a-zA-Z])",
    )
    .sub(&"", &s);
    s = __data__BB_RE().sub(
        &|m| {
            (m.group(1).into_iter().map(|c| {
                _BLACKBOARD
                    .iter()
                    .find(|(__k, _)| *__k == c)
                    .map(|(_, __v)| *__v)
                    .unwrap_or(c)
            }))
            .collect::<Vec<_>>()
            .join("")
        },
        &s,
    );
    for _ in 0..6 {
        let mut before = s;
        s = __data__WRAP_RE().sub(&"\\1", &s);
        s = __data__SQRT_RE().sub(&|m| format!("{}{}", "√", _paren(m.group(1))), &s);
        s = __data__FRAC_RE().sub(
            &|m| format!("{}/{}", _paren(m.group(1)), _paren(m.group(2))),
            &s,
        );
        if s == before {
            break;
        }
    }
    s = __data__CMD_RE().sub(&_command, &s);
    s = __data__SCRIPT_RE().sub(&|m| _script(m.group(1), m.group(2)), &s);
    s = s.replace(&"{", &"").replace(&"}", &"");
    s = s.replace(&"\0L", &"{").replace(&"\0R", &"}");
    if s.contains("\\") {
        return { None };
    }
    s = __XlatePattern::new(&"[ \\t]{2,}")
        .sub(&" ", &s)
        .trim()
        .to_string();
    if !(s).is_empty() {
        Some(__XlatePattern::new(&"([*_~|`])").sub(&"\\\\\\1", &s))
    } else {
        {
            let _ = (());
            None
        }
    }
}

pub async fn process(answer: String) -> LatexResult {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_10: Option<LatexResult> = None;
        let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_9 = __xlate_catch_future((async || -> Option<LatexResult> {
            return Some((_process(answer)).await);
            None
        })())
        .await;
        match __try_res_9 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_10 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_12 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<LatexResult> {
                                __data_logger()
                                    .exception(&format!("{}", "LaTeX変換に失敗しました"));
                                return Some(LatexResult::new(answer, Vec::new()));
                                None
                            },
                        ));
                        match __h_res_12 {
                            Ok(__hr) => {
                                __try_ret_10 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_11 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_11 = Some(__payload);
                    }
                } else {
                    __try_pend_11 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_11 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_10 {
            return __v;
        }
    }
    unreachable!();
}

pub async fn _process(answer: String) -> LatexResult {
    if !answer.contains("$")
        && !answer.contains("\\[")
        && !answer.contains("\\(")
        && !answer.contains("\\begin")
    {
        return LatexResult::new(answer, Vec::new());
    }
    // UNIMPLEMENTED: annotated assignment `parts` has an unsupported type annotation (core/general/ai/ai_latex.py:290:4)
    for segment in __data__CODE_RE().split(&answer) {
        if !(!(segment).is_empty()) {
            continue;
        }
        if (__data__CODE_RE().fullmatch(&segment))
            .as_ref()
            .is_some_and(|__x| true)
        {
            parts.push(segment.clone());
            continue;
        }
        let mut pos = 0;
        for m in __data__MATH_RE().finditer(segment) {
            if m.start() > pos {
                parts.push(__xlate_slice_str(
                    &segment,
                    Some(pos as i64),
                    Some(m.start() as i64),
                    None,
                ));
            }
            let mut body = m.group("d1")
                || m.group("d2")
                || m.group("d3")
                || m.group("i1")
                || m.group("i2")
                || !("").is_empty();
            let mut display = m.group("d1") || m.group("d2") || m.group("d3");
            parts.push(_Formula::new(body.strip(), display, "".to_string()));
            pos = m.end();
        }
        if pos < ((segment).chars().count() as i64) {
            parts.push(__xlate_slice_str(&segment, Some(pos as i64), None, None));
        }
    }
    let mut images: Vec<MathImage> = Vec::<MathImage>::new();
    for part in parts {
        if !(todo!("UNIMPLEMENTED: isinstance target/class is not statically known")) {
            continue;
        }
        part.text = (_resolve(part, images)).await;
    }
    let mut text = (parts.into_iter().map(|p| {
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            p
        } else {
            p.text
        }
    }))
    .collect::<Vec<_>>()
    .join("");
    text = __XlatePattern::new(&"\\n{3,}").sub(&"\n\n", &text);
    LatexResult::new(text, images)
}

pub async fn _resolve(formula: _Formula, mut images: Vec<MathImage>) -> String {
    if !(!(formula.src).is_empty()) {
        return "".to_string();
    }
    if !(formula.display) {
        let mut converted = to_unicode(formula.src);
        if converted.is_some() {
            return converted.clone().unwrap();
        }
    }
    if ((images).len() as i64) < MAX_IMAGES {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_14: Option<String> = None;
            let mut __try_pend_15: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_13 = __xlate_catch_future((async || -> Option<String> {
                let mut data = (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
                None
            })()).await;
            match __try_res_13 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_14 = __r;
                    } else {
                        let __else_res_16 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<String> {
                                let mut n = ((images).len() as i64) + 1;
                                let mut marker = format!("【数式 {}】", n);
                                images.push(MathImage::new(
                                    n,
                                    marker,
                                    format!("math-{}.png", n),
                                    data,
                                    __xlate_slice_str(&formula.src, None, Some(1000 as i64), None),
                                ));
                                return Some(if formula.display {
                                    format!("\n**{}**\n", marker)
                                } else {
                                    format!("**{}**", marker)
                                });
                                None
                            },
                        ));
                        match __else_res_16 {
                            Ok(__er) => {
                                __try_ret_14 = __er;
                            }
                            Err(__ep) => {
                                __try_pend_15 = Some(__ep);
                            }
                        }
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "LatexRenderError") {
                            let __h_res_17 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    let exc: String = __exc.msg.clone();
                                    __data_logger().info(&format!(
                                        "数式を画像化できませんでした ({}): {}",
                                        exc,
                                        __xlate_slice_str(
                                            &formula.src,
                                            None,
                                            Some(80 as i64),
                                            None
                                        )
                                    ));
                                    None
                                }),
                            );
                            match __h_res_17 {
                                Ok(__hr) => {
                                    __try_ret_14 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_15 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_15 = Some(__payload);
                        }
                    } else {
                        __try_pend_15 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_15 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_14 {
                return __v;
            }
        }
    }
    if formula.display {
        return format!("\n```latex\n{}\n```\n", formula.src);
    }
    format!("`{}`", formula.src)
}

pub fn _compose_sync(images: Vec<MathImage>) -> (Vec<u8>, String) {
    if ((images).len() as i64) == 1 {
        return (
            __xlate_index(&images, 0 as i64).data,
            __xlate_index(&images, 0 as i64).alt,
        );
    }
    // UNIMPLEMENTED: import `matplotlib` has no Rust mapping (core/general/ai/ai_latex.py:345:4)
    // PIL import (subset mapped)
    let mut font_path = mpl.get_data_path() + "/fonts/ttf/DejaVuSans.ttf";
    let mut font = todo!("UNIMPLEMENTED: PIL ImageFont.truetype is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut rows = images.iter().map(|img| todo!("UNIMPLEMENTED: PIL Image.open is unsupported (image decoding (PNG/JPEG/GIF) is not proven pixel-identical)").convert("RGB")).collect::<Vec<_>>();
    let mut labels = images
        .iter()
        .map(|img| format!("({})", (*img).number))
        .collect::<Vec<_>>();
    let mut label_w = (max(labels.iter().cloned().map(|t| font.getlength(t))) as i64) + 16;
    let mut width = label_w + max(rows.into_iter().map(|r| r.width));
    let mut height = rows.into_iter().map(|r| r.height).sum::<i64>() + ((rows).len() as i64) - 1;
    let mut canvas = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut draw = __XlateImageDraw {
        img: (canvas).clone(),
    };
    let mut y = 0;
    for (i, (row, label)) in rows
        .into_iter()
        .zip(labels.iter())
        .map(|(__a, __b)| (__a.clone(), __b.clone()))
        .collect::<Vec<_>>()
        .into_iter()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += row.height;
        if i < ((rows).len() as i64) - 1 {
            todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (points shape not proven)");
            y += 1;
        }
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    {
        let __pil_png = (canvas).png_bytes();
        (buf).write(&__pil_png);
    };
    let mut alt = (images
        .iter()
        .cloned()
        .map(|img| format!("({}) {}", img.number, img.alt)))
    .collect::<Vec<_>>()
    .join("\n");
    (
        buf.getvalue(),
        __xlate_slice_str(&alt, None, Some(1000 as i64), None),
    )
}

pub async fn compose(images: Vec<MathImage>) -> Option<(Vec<u8>, String)> {
    if !(!(images).is_empty()) {
        return { None };
    }
    {
        __xlate_install_exc_hook();
        let mut __try_ret_19: Option<Option<(Vec<u8>, String)>> = None;
        let mut __try_pend_20: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_18 = __xlate_catch_future((async || -> Option<Option<(Vec<u8>, String)>> {
            return Some((todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await);
            None
        })()).await;
        match __try_res_18 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_19 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_21 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<(Vec<u8>, String)>> {
                                __data_logger()
                                    .exception(&format!("{}", "数式画像の結合に失敗しました"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_21 {
                            Ok(__hr) => {
                                __try_ret_19 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_20 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_20 = Some(__payload);
                    }
                } else {
                    __try_pend_20 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_20 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_19 {
            return __v;
        }
    }
    unreachable!();
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _SUP = "0123456789+-=()ni"
            .chars()
            .map(|__c| __c.to_string())
            .zip("⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ".chars().map(|__c| __c.to_string()))
            .map(|(__a, __b)| (__a.clone(), __b.clone()))
            .collect::<Vec<_>>()
            .into_iter()
            .collect::<std::collections::HashMap<_, _>>();
        let mut _SUB = "0123456789+-=()aehijklmnoprstuvx"
            .chars()
            .map(|__c| __c.to_string())
            .zip(
                "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ"
                    .chars()
                    .map(|__c| __c.to_string()),
            )
            .map(|(__a, __b)| (__a.clone(), __b.clone()))
            .collect::<Vec<_>>()
            .into_iter()
            .collect::<std::collections::HashMap<_, _>>();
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
