//! MIQ の LINE 風レンダラ・アゴ合成・フォーマット登録表。元 cogs/general.py から分割。

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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

macro_rules! __xlate_flag_type {
    ($name:ident, $kind:literal, $(($flag:literal, $bit:expr)),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        struct $name { value: i64 }
        impl $name {
            fn new(value: i64) -> Self { Self { value } }
            fn from_flags(__flags: Vec<(&str, bool)>) -> Self {
                let mut __v: i64 = 0;
                for (__n, __on) in __flags {
                    let __bit: i64 = match __n {
                        $($flag => $bit,)+
                        _ => __xlate_raise("TypeError", format!("'{}' is not a valid {} name.", __n, $kind)),
                    };
                    if __on { __v |= __bit; } else { __v &= !__bit; }
                }
                Self { value: __v }
            }
            fn with_flags(mut self, __flags: Vec<(&str, bool)>) -> Self {
                for (__n, __on) in __flags {
                    let __bit: i64 = match __n {
                        $($flag => $bit,)+
                        _ => __xlate_raise("TypeError", format!("'{}' is not a valid {} name.", __n, $kind)),
                    };
                    if __on { self.value |= __bit; } else { self.value &= !__bit; }
                }
                self
            }
            fn get_value(&self) -> i64 { self.value }
            fn get_flag(&self, __n: &str) -> bool {
                let __bit: i64 = match __n {
                    $($flag => $bit,)+
                    _ => __xlate_raise("AttributeError", format!("'{}' object has no attribute '{}'", stringify!($name), __n)),
                };
                self.value & __bit == __bit
            }
            fn set_flag(&mut self, __n: &str, __on: bool) {
                let __bit: i64 = match __n {
                    $($flag => $bit,)+
                    _ => __xlate_raise("AttributeError", format!("'{}' object has no attribute '{}'", stringify!($name), __n)),
                };
                if __on { self.value |= __bit; } else { self.value &= !__bit; }
            }
            fn flag_items(&self) -> Vec<(String, bool)> {
                vec![$(( $flag.to_string(), self.value & ($bit as i64) == ($bit as i64) )),+]
            }
            fn is_truthy(&self) -> bool { self.value != 0 }
        }
        impl std::ops::BitOr for $name {
            type Output = Self;
            fn bitor(self, __o: Self) -> Self { Self { value: self.value | __o.value } }
        }
        impl std::ops::BitAnd for $name {
            type Output = Self;
            fn bitand(self, __o: Self) -> Self { Self { value: self.value & __o.value } }
        }
        impl std::ops::BitXor for $name {
            type Output = Self;
            fn bitxor(self, __o: Self) -> Self { Self { value: self.value ^ __o.value } }
        }
        impl std::ops::Not for $name {
            type Output = Self;
            fn not(self) -> Self { Self { value: !self.value } }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(__f, "<{} value={}>", stringify!($name).trim_start_matches("__Xlate"), self.value)
            }
        }
    };
}
__xlate_flag_type!(
    __XlatePermissions,
    "permission",
    ("create_instant_invite", 1),
    ("kick_members", 2),
    ("ban_members", 4),
    ("administrator", 8),
    ("manage_channels", 16),
    ("manage_guild", 32),
    ("add_reactions", 64),
    ("view_audit_log", 128),
    ("priority_speaker", 256),
    ("stream", 512),
    ("read_messages", 1024),
    ("view_channel", 1024),
    ("send_messages", 2048),
    ("send_tts_messages", 4096),
    ("manage_messages", 8192),
    ("embed_links", 16384),
    ("attach_files", 32768),
    ("read_message_history", 65536),
    ("mention_everyone", 131072),
    ("external_emojis", 262144),
    ("use_external_emojis", 262144),
    ("view_guild_insights", 524288),
    ("connect", 1048576),
    ("speak", 2097152),
    ("mute_members", 4194304),
    ("deafen_members", 8388608),
    ("move_members", 16777216),
    ("use_voice_activation", 33554432),
    ("change_nickname", 67108864),
    ("manage_nicknames", 134217728),
    ("manage_roles", 268435456),
    ("manage_permissions", 268435456),
    ("manage_webhooks", 536870912),
    ("manage_expressions", 1073741824),
    ("manage_emojis", 1073741824),
    ("manage_emojis_and_stickers", 1073741824),
    ("use_application_commands", 2147483648),
    ("request_to_speak", 4294967296),
    ("manage_events", 8589934592),
    ("manage_threads", 17179869184),
    ("create_public_threads", 34359738368),
    ("create_private_threads", 68719476736),
    ("external_stickers", 137438953472),
    ("use_external_stickers", 137438953472),
    ("send_messages_in_threads", 274877906944),
    ("use_embedded_activities", 549755813888),
    ("moderate_members", 1099511627776),
    ("view_creator_monetization_analytics", 2199023255552),
    ("use_soundboard", 4398046511104),
    ("create_expressions", 8796093022208),
    ("create_events", 17592186044416),
    ("use_external_sounds", 35184372088832),
    ("send_voice_messages", 70368744177664),
    ("set_voice_channel_status", 281474976710656),
    ("send_polls", 562949953421312),
    ("create_polls", 562949953421312),
    ("use_external_apps", 1125899906842624),
    ("pin_messages", 2251799813685248),
    ("bypass_slowmode", 4503599627370496)
);
impl __XlatePermissions {
    fn all() -> Self {
        Self::new(8866461766385663)
    }
    fn none() -> Self {
        Self::new(0)
    }
    fn general() -> Self {
        Self::new(10996995851440)
    }
    fn membership() -> Self {
        Self::new(1099712954375)
    }
    fn text() -> Self {
        Self::new(8515152769448000)
    }
    fn voice() -> Self {
        Self::new(321607217185536)
    }
    fn stage() -> Self {
        Self::new(4294967296)
    }
    fn stage_moderator() -> Self {
        Self::new(20971536)
    }
    fn elevated() -> Self {
        Self::new(1118570553406)
    }
    fn apps() -> Self {
        Self::new(1126451810140160)
    }
    fn events() -> Self {
        Self::new(17600775979008)
    }
    fn advanced() -> Self {
        Self::new(8)
    }
    fn all_channel() -> Self {
        Self::new(8555290110197585)
    }
    fn is_subset(&self, __o: Self) -> bool {
        self.value & __o.value == self.value
    }
    fn is_superset(&self, __o: Self) -> bool {
        self.value & __o.value == __o.value
    }
    fn is_strict_subset(&self, __o: Self) -> bool {
        self.is_subset(__o) && self.value != __o.value
    }
    fn is_strict_superset(&self, __o: Self) -> bool {
        self.is_superset(__o) && self.value != __o.value
    }
    fn update(&mut self, __flags: Vec<(&str, bool)>) {
        *self = self.with_flags(__flags);
    }
    fn handle_overwrite(&mut self, __allow: i64, __deny: i64) {
        self.value = (self.value & !__deny) | __allow;
    }
}
__xlate_flag_type!(
    __XlateIntents,
    "flag",
    ("guilds", 1),
    ("members", 2),
    ("moderation", 4),
    ("bans", 4),
    ("emojis", 8),
    ("emojis_and_stickers", 8),
    ("expressions", 8),
    ("integrations", 16),
    ("webhooks", 32),
    ("invites", 64),
    ("voice_states", 128),
    ("presences", 256),
    ("messages", 4608),
    ("guild_messages", 512),
    ("dm_messages", 4096),
    ("reactions", 9216),
    ("guild_reactions", 1024),
    ("dm_reactions", 8192),
    ("typing", 18432),
    ("guild_typing", 2048),
    ("dm_typing", 16384),
    ("message_content", 32768),
    ("guild_scheduled_events", 65536),
    ("auto_moderation", 3145728),
    ("auto_moderation_configuration", 1048576),
    ("auto_moderation_execution", 2097152),
    ("polls", 50331648),
    ("guild_polls", 16777216),
    ("dm_polls", 33554432)
);
impl __XlateIntents {
    fn all() -> Self {
        Self::new(53608447)
    }
    fn default_intents() -> Self {
        Self::new(53575421)
    }
    fn none() -> Self {
        Self::new(0)
    }
}
__xlate_flag_type!(
    __XlateMessageFlags,
    "flag",
    ("crossposted", 1),
    ("is_crossposted", 2),
    ("suppress_embeds", 4),
    ("source_message_deleted", 8),
    ("urgent", 16),
    ("has_thread", 32),
    ("ephemeral", 64),
    ("loading", 128),
    ("failed_to_mention_some_roles_in_thread", 256),
    ("suppress_notifications", 4096),
    ("silent", 4096),
    ("voice", 8192),
    ("forwarded", 16384),
    ("components_v2", 32768)
);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct __XlatePermissionOverwrite {
    allow: i64,
    deny: i64,
}
impl __XlatePermissionOverwrite {
    fn new() -> Self {
        Self { allow: 0, deny: 0 }
    }
    fn from_flags(__flags: Vec<(&str, Option<bool>)>) -> Self {
        let mut __s = Self::new();
        __s.update(__flags);
        __s
    }
    fn from_pair(__allow: __XlatePermissions, __deny: __XlatePermissions) -> Self {
        Self {
            allow: __allow.value,
            deny: __deny.value,
        }
    }
    fn pair(&self) -> (__XlatePermissions, __XlatePermissions) {
        (
            __XlatePermissions::new(self.allow),
            __XlatePermissions::new(self.deny),
        )
    }
    fn is_empty(&self) -> bool {
        self.allow == 0 && self.deny == 0
    }
    fn get_flag(&self, __n: &str) -> Option<bool> {
        let __bit = __XlatePermissions::from_flags(vec![(__n, true)]).value;
        if self.allow & __bit != 0 {
            Some(true)
        } else if self.deny & __bit != 0 {
            Some(false)
        } else {
            None
        }
    }
    fn set_flag(&mut self, __n: &str, __v: Option<bool>) {
        let __bit = __XlatePermissions::from_flags(vec![(__n, true)]).value;
        match __v {
            Some(true) => {
                self.allow |= __bit;
                self.deny &= !__bit;
            }
            Some(false) => {
                self.deny |= __bit;
                self.allow &= !__bit;
            }
            None => {
                self.allow &= !__bit;
                self.deny &= !__bit;
            }
        }
    }
    fn update(&mut self, __flags: Vec<(&str, Option<bool>)>) {
        for (__n, __v) in __flags {
            // PermissionOverwrite raises ValueError for unknown names.
            if __XlatePermissions::new(0)
                .flag_items()
                .iter()
                .all(|(__f, _)| __f != __n)
            {
                __xlate_raise("ValueError", format!("no permission called {}.", __n));
            }
            self.set_flag(__n, __v);
        }
    }
}
impl std::fmt::Display for __XlatePermissionOverwrite {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "<PermissionOverwrite allow={} deny={}>",
            self.allow, self.deny
        )
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct __XlateDiscordObject {
    id: i64,
}
impl __XlateDiscordObject {
    fn new(id: i64) -> Self {
        Self { id }
    }
    fn get_id(&self) -> i64 {
        self.id
    }
}
impl std::fmt::Display for __XlateDiscordObject {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "<Object id={} type=<class 'discord.object.Object'>>",
            self.id
        )
    }
}
#[derive(Clone, Debug, PartialEq)]
enum __XlateMentionSet {
    Default,
    All,
    None_,
    Ids(Vec<i64>),
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateAllowedMentions {
    everyone: Option<bool>,
    users: __XlateMentionSet,
    roles: __XlateMentionSet,
    replied_user: Option<bool>,
}
impl __XlateAllowedMentions {
    fn new(
        everyone: Option<bool>,
        users: __XlateMentionSet,
        roles: __XlateMentionSet,
        replied_user: Option<bool>,
    ) -> Self {
        Self {
            everyone,
            users,
            roles,
            replied_user,
        }
    }
    fn all() -> Self {
        Self::new(
            Some(true),
            __XlateMentionSet::All,
            __XlateMentionSet::All,
            Some(true),
        )
    }
    fn none() -> Self {
        Self::new(
            Some(false),
            __XlateMentionSet::None_,
            __XlateMentionSet::None_,
            Some(false),
        )
    }
    fn get_everyone(&self) -> bool {
        self.everyone.unwrap_or(true)
    }
    fn get_replied_user(&self) -> bool {
        self.replied_user.unwrap_or(true)
    }
    fn merge(&self, __o: Self) -> Self {
        Self {
            everyone: if __o.everyone.is_none() {
                self.everyone
            } else {
                __o.everyone
            },
            users: if __o.users == __XlateMentionSet::Default {
                self.users.clone()
            } else {
                __o.users
            },
            roles: if __o.roles == __XlateMentionSet::Default {
                self.roles.clone()
            } else {
                __o.roles
            },
            replied_user: if __o.replied_user.is_none() {
                self.replied_user
            } else {
                __o.replied_user
            },
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut __parse: Vec<serde_json::Value> = Vec::new();
        let mut __m = serde_json::Map::new();
        if self.get_everyone() {
            __parse.push(serde_json::json!("everyone"));
        }
        match &self.users {
            __XlateMentionSet::Default | __XlateMentionSet::All => {
                __parse.push(serde_json::json!("users"))
            }
            __XlateMentionSet::None_ => {}
            __XlateMentionSet::Ids(__ids) => {
                __m.insert(
                    "users".to_string(),
                    serde_json::Value::Array(
                        __ids.iter().map(|__i| serde_json::json!(__i)).collect(),
                    ),
                );
            }
        }
        match &self.roles {
            __XlateMentionSet::Default | __XlateMentionSet::All => {
                __parse.push(serde_json::json!("roles"))
            }
            __XlateMentionSet::None_ => {}
            __XlateMentionSet::Ids(__ids) => {
                __m.insert(
                    "roles".to_string(),
                    serde_json::Value::Array(
                        __ids.iter().map(|__i| serde_json::json!(__i)).collect(),
                    ),
                );
            }
        }
        if self.get_replied_user() {
            __m.insert("replied_user".to_string(), serde_json::json!(true));
        }
        __m.insert("parse".to_string(), serde_json::Value::Array(__parse));
        serde_json::Value::Object(__m)
    }
}
impl std::fmt::Display for __XlateAllowedMentions {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "AllowedMentions(everyone={}, replied_user={})",
            self.get_everyone(),
            self.get_replied_user()
        )
    }
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateDiscordFile {
    data: Vec<u8>,
    filename: String,
    spoiler: bool,
    description: Option<String>,
    original_pos: usize,
}
impl __XlateDiscordFile {
    fn __finish(
        __data: Vec<u8>,
        __filename: Option<String>,
        __default_name: String,
        __spoiler: Option<bool>,
        __description: Option<String>,
        __pos: usize,
    ) -> Self {
        let __name = __filename.unwrap_or(__default_name);
        let mut __stripped = __name.as_str();
        while let Some(__rest) = __stripped.strip_prefix("SPOILER_") {
            __stripped = __rest;
        }
        let __filename_spoiler = __stripped != __name;
        Self {
            data: __data,
            filename: __stripped.to_string(),
            spoiler: __spoiler.unwrap_or(__filename_spoiler),
            description: __description,
            original_pos: __pos,
        }
    }
    fn from_bytesio(
        __fp: __XlateBytesIO,
        __filename: Option<String>,
        __spoiler: Option<bool>,
        __description: Option<String>,
    ) -> Self {
        let __pos = __fp.pos;
        Self::__finish(
            __fp.buf,
            __filename,
            "untitled".to_string(),
            __spoiler,
            __description,
            __pos,
        )
    }
    fn from_path(
        __path: String,
        __filename: Option<String>,
        __spoiler: Option<bool>,
        __description: Option<String>,
    ) -> Self {
        let __data = match std::fs::read(&__path) {
            Ok(__d) => __d,
            Err(__e) if __e.kind() == std::io::ErrorKind::NotFound => __xlate_raise(
                "FileNotFoundError",
                format!("[Errno 2] No such file or directory: '{}'", __path),
            ),
            Err(__e) => __xlate_raise("OSError", __e.to_string()),
        };
        let __default = __path.rsplit('/').next().unwrap_or(&__path).to_string();
        Self::__finish(__data, __filename, __default, __spoiler, __description, 0)
    }
    fn get_filename(&self) -> String {
        if self.spoiler {
            format!("SPOILER_{}", self.filename)
        } else {
            self.filename.clone()
        }
    }
    fn set_filename(&mut self, __v: String) {
        let mut __stripped = __v.as_str();
        while let Some(__rest) = __stripped.strip_prefix("SPOILER_") {
            __stripped = __rest;
        }
        self.spoiler = __stripped != __v;
        self.filename = __stripped.to_string();
    }
    fn get_uri(&self) -> String {
        format!("attachment://{}", self.get_filename())
    }
    fn get_spoiler(&self) -> bool {
        self.spoiler
    }
    fn get_description(&self) -> Option<String> {
        self.description.clone()
    }
    fn to_dict(&self, __index: i64) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(__index));
        __m.insert(
            "filename".to_string(),
            serde_json::json!(self.get_filename()),
        );
        if let Some(__d) = &self.description {
            __m.insert("description".to_string(), serde_json::json!(__d));
        }
        serde_json::Value::Object(__m)
    }
    fn reset(&mut self) {}
    fn close(&mut self) {}
}
impl std::fmt::Display for __XlateDiscordFile {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<File filename={:?}>", self.get_filename())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct __XlateClientTimeout {
    total: Option<f64>,
    connect: Option<f64>,
    sock_read: Option<f64>,
    sock_connect: Option<f64>,
    ceil_threshold: f64,
}
impl __XlateClientTimeout {
    fn new(
        total: Option<f64>,
        connect: Option<f64>,
        sock_read: Option<f64>,
        sock_connect: Option<f64>,
        ceil_threshold: f64,
    ) -> Self {
        Self {
            total,
            connect,
            sock_read,
            sock_connect,
            ceil_threshold,
        }
    }
    fn get_total(&self) -> Option<f64> {
        self.total
    }
    fn get_connect(&self) -> Option<f64> {
        self.connect
    }
    fn get_sock_read(&self) -> Option<f64> {
        self.sock_read
    }
    fn get_sock_connect(&self) -> Option<f64> {
        self.sock_connect
    }
    fn get_ceil_threshold(&self) -> f64 {
        self.ceil_threshold
    }
}
impl std::fmt::Display for __XlateClientTimeout {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "ClientTimeout(total={:?}, connect={:?}, sock_read={:?}, sock_connect={:?}, ceil_threshold={:?})",
            self.total, self.connect, self.sock_read, self.sock_connect, self.ceil_threshold)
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
fn __xlate_repr_str(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => {
                __out.push('\\');
                __out.push(__c);
            }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
fn __xlate_repr_vec_str(__xs: &[String]) -> String {
    let __parts: Vec<String> = __xs.iter().map(|__s| __xlate_repr_str(__s)).collect();
    format!("[{}]", __parts.join(", "))
}
fn __xlate_py_repr_debug(__s: &str) -> String {
    // Rust Debug of a container -> Python repr shape: single
    // quotes, True/False/None. Partial for strings containing
    // escaped quotes.
    let mut __out = String::new();
    let mut __chars = __s.chars().peekable();
    let mut __in_str = false;
    while let Some(__c) = __chars.next() {
        if __in_str {
            if __c == '\\' {
                if let Some(__n) = __chars.next() {
                    if __n == '"' {
                        __out.push('"');
                    } else {
                        __out.push('\\');
                        __out.push(__n);
                    }
                }
            } else if __c == '"' {
                __out.push('\'');
                __in_str = false;
            } else if __c == '\'' {
                __out.push_str("\\'");
            } else {
                __out.push(__c);
            }
        } else if __c == '"' {
            __out.push('\'');
            __in_str = true;
        } else if __c.is_alphabetic() {
            let mut __word = String::new();
            __word.push(__c);
            while let Some(&__n) = __chars.peek() {
                if __n.is_alphanumeric() || __n == '_' {
                    __word.push(__chars.next().unwrap());
                } else {
                    break;
                }
            }
            match __word.as_str() {
                "true" => __out.push_str("True"),
                "false" => __out.push_str("False"),
                "None" => __out.push_str("None"),
                "Some" => {}
                _ => __out.push_str(&__word),
            }
        } else {
            __out.push(__c);
        }
    }
    __out
}
fn __xlate_repr_vec_bool(__xs: &[bool]) -> String {
    let __parts: Vec<&str> = __xs
        .iter()
        .map(|__b| if *__b { "True" } else { "False" })
        .collect();
    format!("[{}]", __parts.join(", "))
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

pub use crate::core::general::common::*;

pub use crate::core::general::miq::miq::_miq_clean_text;
pub use crate::core::general::miq::miq::_miq_display_text;
pub use crate::core::general::miq::miq::_miq_emoji_font_path;
pub use crate::core::general::miq::miq::_miq_emoji_width;
pub use crate::core::general::miq::miq::_miq_fallback_fonts;
pub use crate::core::general::miq::miq::_miq_fit;
pub use crate::core::general::miq::miq::_miq_is_emoji_unit;
pub use crate::core::general::miq::miq::_miq_is_image_attachment;
pub use crate::core::general::miq::miq::_miq_split_units;
pub use crate::core::general::miq::miq::_miq_sticker_renderable;
pub use crate::core::general::miq::miq::_miq_unit_bases;
pub use crate::core::general::miq::miq::_miq_unit_font;
pub use crate::core::general::miq::miq::_miq_units_width;
pub use crate::core::general::miq::miq::miq_is_refusing;
pub use crate::core::general::miq::miq::render_miq_png;
pub use crate::core::general::miq::miq::_MIQ_EMOJI_SIZE;
pub use crate::core::general::miq::miq::MIQ_LINE_MAX_IMAGES;
pub use crate::core::general::miq::miq::MIQ_LINE_MAX_MESSAGES;
// UNIMPLEMENTED: project import `miq` has unresolved symbol(s): MIQ_NEW_H, MIQ_NEW_W, _MIQ_REPO_ROOT, _miq_draw_centered, _miq_draw_name_units, _miq_fit_units, _miq_load_font, _miq_mix, _miq_open_avatar, _miq_render_emoji_unit, _miq_save_png, _miq_truncate_units, _miq_unit_width, _miq_wrap, miq_render_options, miq_resolve_format (core/general/miq/miq_line.py:6:0)

// project import `meme` resolved via crate::

pub use crate::core::general::miq::miq_styles::_miq_date_str;
pub use crate::core::general::miq::miq_styles::_miq_rng;
pub use crate::core::general::miq::miq_styles::render_miq_blueprint_png;
pub use crate::core::general::miq::miq_styles::render_miq_gif;
pub use crate::core::general::miq::miq_styles::render_miq_luxury_png;
pub use crate::core::general::miq::miq_styles::render_miq_manga_png;
pub use crate::core::general::miq::miq_styles::render_miq_music_png;
pub use crate::core::general::miq::miq_styles::render_miq_news_png;
pub use crate::core::general::miq::miq_styles::render_miq_novel_png;
pub use crate::core::general::miq::miq_styles::render_miq_pixel_png;
pub use crate::core::general::miq::miq_styles::render_miq_rpg_png;
pub use crate::core::general::miq::miq_styles::render_miq_tate_png;
pub use crate::core::general::miq::miq_styles::render_miq_xpost_png;
// UNIMPLEMENTED: project import `miq_styles` has unresolved symbol(s): _miq_heart (core/general/miq/miq_line.py:19:0)

pub use crate::core::general::miq::miq_cards::render_miq_card_png;
pub use crate::core::general::miq::miq_cards::render_miq_dark_png;
pub use crate::core::general::miq::miq_cards::render_miq_glass_png;
pub use crate::core::general::miq::miq_cards::render_miq_neon_png;
pub use crate::core::general::miq::miq_cards::render_miq_note_png;
pub use crate::core::general::miq::miq_cards::render_miq_pastel_png;
pub use crate::core::general::miq::miq_cards::render_miq_pop_png;
pub use crate::core::general::miq::miq_cards::render_miq_ticket_png;

pub fn __data__MIQ_FORMAT_RENDERERS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("manga").to_string(),
                    serde_json::to_value(&(render_miq_manga_png)).unwrap(),
                ),
                (
                    ("music").to_string(),
                    serde_json::to_value(&(render_miq_music_png)).unwrap(),
                ),
                (
                    ("news").to_string(),
                    serde_json::to_value(&(render_miq_news_png)).unwrap(),
                ),
                (
                    ("xpost").to_string(),
                    serde_json::to_value(&(render_miq_xpost_png)).unwrap(),
                ),
                (
                    ("rpg").to_string(),
                    serde_json::to_value(&(render_miq_rpg_png)).unwrap(),
                ),
                (
                    ("blueprint").to_string(),
                    serde_json::to_value(&(render_miq_blueprint_png)).unwrap(),
                ),
                (
                    ("pixel").to_string(),
                    serde_json::to_value(&(render_miq_pixel_png)).unwrap(),
                ),
                (
                    ("card").to_string(),
                    serde_json::to_value(&(render_miq_card_png)).unwrap(),
                ),
                (
                    ("neon").to_string(),
                    serde_json::to_value(&(render_miq_neon_png)).unwrap(),
                ),
                (
                    ("dark").to_string(),
                    serde_json::to_value(&(render_miq_dark_png)).unwrap(),
                ),
                (
                    ("pop").to_string(),
                    serde_json::to_value(&(render_miq_pop_png)).unwrap(),
                ),
                (
                    ("pastel").to_string(),
                    serde_json::to_value(&(render_miq_pastel_png)).unwrap(),
                ),
                (
                    ("ticket").to_string(),
                    serde_json::to_value(&(render_miq_ticket_png)).unwrap(),
                ),
                (
                    ("note").to_string(),
                    serde_json::to_value(&(render_miq_note_png)).unwrap(),
                ),
                (
                    ("luxury").to_string(),
                    serde_json::to_value(&(render_miq_luxury_png)).unwrap(),
                ),
                (
                    ("tate").to_string(),
                    serde_json::to_value(&(render_miq_tate_png)).unwrap(),
                ),
                (
                    ("novel").to_string(),
                    serde_json::to_value(&(render_miq_novel_png)).unwrap(),
                ),
                (
                    ("glass").to_string(),
                    serde_json::to_value(&(render_miq_glass_png)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn __data__MIQ_DATED_FORMATS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "blueprint".to_string(),
            "card".to_string(),
            "ticket".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub const MIQ_AGO_RARE_RATE: f64 = 0.02;

pub fn __data__MIQ_AGO_DIR() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| _MIQ_REPO_ROOT.join("assets").join("miq_ago"))
}

pub fn __global__MIQ_AGO_CACHE() -> &'static std::sync::Mutex<Option<Vec<Value>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Vec<Value>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _miq_ago_images() -> Vec<Value> {
    if __global__MIQ_AGO_CACHE().lock().unwrap().clone().is_some() {
        return (__global__MIQ_AGO_CACHE().lock().unwrap().clone()).unwrap();
    }
    // PIL import (subset mapped)
    let mut found = vec![];
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (paths) escape into enclosing scope (core/general/miq/miq_line.py:73:4)
    for path in paths {
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (im) escape into enclosing scope (core/general/miq/miq_line.py:79:8)
    }
    *__global__MIQ_AGO_CACHE().lock().unwrap() = Some(found);
    found
}

// UNIMPLEMENTED: function `apply_ago_overlay` has unannotated parameter(s): rng (core/general/miq/miq_line.py:88:0)

#[derive(Clone, serde::Serialize)]
pub struct MiqLineEntry {
    pub name: String,
    pub text: String,
    pub created_at: Option<Value>,
    pub avatar_bytes: Option<Vec<u8>>,
    pub avatar_image: Option<Value>,
    pub author_key: Option<Value>,
    pub segments: Option<Value>,
    pub images: Option<Value>,
    pub stickers: Option<Value>,
}
impl MiqLineEntry {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            text: String::new(),
            created_at: None,
            avatar_bytes: None,
            avatar_image: None,
            author_key: None,
            segments: None,
            images: None,
            stickers: None,
        }
    }
    pub fn new(
        name: String,
        text: String,
        created_at: Value,
        avatar_bytes: Option<Vec<u8>>,
        avatar_image: Value,
        author_key: Value,
        segments: Value,
        images: Value,
        stickers: Value,
    ) -> Self {
        let mut __this = Self {
            name: String::new(),
            text: String::new(),
            created_at: None,
            avatar_bytes: None,
            avatar_image: None,
            author_key: None,
            segments: None,
            images: None,
            stickers: None,
        };
        __this.name = name;
        __this.text = text;
        __this.created_at = Some(created_at);
        __this.avatar_bytes = avatar_bytes;
        __this.avatar_image = Some(avatar_image);
        __this.author_key = Some(author_key);
        __this.segments = Some(segments);
        __this.images = Some(images);
        __this.stickers = Some(stickers);
        __this
    }
    pub fn __repr__(&mut self) -> String {
        format!(
            "MiqLineEntry(name={}, text={}, author_key={})",
            __xlate_repr_str(&self.name),
            __xlate_repr_str(&self.text),
            format!("{:?}", self.author_key)
        )
    }
}

// UNIMPLEMENTED: function `_miq_line_field` has unannotated parameter(s): entry, default (core/general/miq/miq_line.py:156:0)

// UNIMPLEMENTED: function `_miq_line_time_str` has unannotated parameter(s): created_at (core/general/miq/miq_line.py:162:0)

// UNIMPLEMENTED: function `_miq_line_avatar_image` has unannotated parameter(s): entry (core/general/miq/miq_line.py:183:0)

pub fn __global__MIQ_UNICODE_EMOJI_SUPPORTED() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _miq_unicode_emoji_supported() -> bool {
    if __global__MIQ_UNICODE_EMOJI_SUPPORTED()
        .lock()
        .unwrap()
        .clone()
        .is_some()
    {
        return __global__MIQ_UNICODE_EMOJI_SUPPORTED()
            .lock()
            .unwrap()
            .clone();
    }
    *__global__MIQ_UNICODE_EMOJI_SUPPORTED().lock().unwrap() = false;
    let mut path = _miq_emoji_font_path();
    if (path).as_ref().is_some_and(|__x| !__x.is_empty()) {
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_MIQ_UNICODE_EMOJI_SUPPORTED) escape into enclosing scope (core/general/miq/miq_line.py:212:8)
    }
    __global__MIQ_UNICODE_EMOJI_SUPPORTED()
        .lock()
        .unwrap()
        .clone()
}

// UNIMPLEMENTED: function `_miq_line_media_image` has unannotated parameter(s): value (core/general/miq/miq_line.py:225:0)

// UNIMPLEMENTED: function `_miq_line_entry_atoms` has unannotated parameter(s): entry (core/general/miq/miq_line.py:252:0)

pub fn _miq_line_atom_width(
    atom: String,
    draw: __XlateImageDraw,
    chain: Vec<String>,
    size: i64,
    emoji_path: Option<String>,
) -> f64 {
    let (mut kind, mut payload) = atom;
    if kind.as_str() == "cemoji" {
        return (size as f64);
    }
    if kind.as_str() == "uemoji" {
        return if (emoji_path).as_ref().is_some_and(|__x| !__x.is_empty()) {
            _miq_emoji_width(payload, size, emoji_path.clone().unwrap())
        } else {
            (size as f64)
        };
    }
    if kind.as_str() == "newline" {
        return 0.0;
    }
    _miq_unit_width(payload, draw, chain, size, emoji_path)
}

pub fn _miq_line_wrap_atoms(
    atoms: String,
    draw: __XlateImageDraw,
    chain: Vec<String>,
    size: i64,
    emoji_path: Option<String>,
    max_w: f64,
) -> Vec<Value> {
    let mut lines: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut line: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut line_w = 0.0;
    for atom in atoms.chars().map(|__c| __c.to_string()) {
        if __xlate_str_index(&atom, 0 as i64).as_str() == "newline" {
            lines.push(serde_json::to_value(&(line.clone())).unwrap());
            let (mut line, mut line_w) = (vec![], 0.0);
            continue;
        }
        let mut w = _miq_line_atom_width(atom, draw, chain, size, emoji_path);
        if __truthy(
            &({
                let __v = (line).clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(line_w + w > max_w)).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            lines.push(serde_json::to_value(&(line.clone())).unwrap());
            let (mut line, mut line_w) = (vec![], 0.0);
        }
        line.push(serde_json::to_value(&((atom, w))).unwrap());
        line_w += w;
    }
    lines.push(serde_json::to_value(&(line.clone())).unwrap());
    lines
}

// UNIMPLEMENTED: function `_miq_line_draw_atoms` has unannotated parameter(s): img, line_atoms (core/general/miq/miq_line.py:325:0)

pub fn _miq_line_fit_media(image: String, max_w: i64, max_h: i64, scale: f64) -> (i64, i64) {
    let mut w = std::cmp::min(max_w, image.width);
    let mut h = __truediv(
        (image.height * w as f64),
        (std::cmp::max(1, image.width) as f64),
    );
    if h > max_h {
        w = (__truediv((w * max_h as f64), (h as f64)) as i64);
        h = max_h;
    }
    (
        std::cmp::max(1, (w * scale as i64)),
        std::cmp::max(1, (h * scale as i64)),
    )
}

// UNIMPLEMENTED: function `render_miq_line_png` has unannotated parameter(s): entries (core/general/miq/miq_line.py:362:0)

// UNIMPLEMENTED: function `render_miq_pair_png` has unannotated parameter(s): entries (core/general/miq/miq_line.py:561:0)

// UNIMPLEMENTED: function `render_miq_versus_png` has unannotated parameter(s): entries (core/general/miq/miq_line.py:660:0)

// UNIMPLEMENTED: function `miq_collect_line_chain` has unannotated parameter(s): message, channel_resolver (core/general/miq/miq_line.py:782:0)

pub fn __data__MIQ_CUSTOM_EMOJI_TOKEN() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<(a?):(\\w+):(\\d+)>"))
}

pub fn _miq_line_split_segments(mut raw: String, emoji_images: &Value) -> Vec<Value> {
    raw = {
        let __v = (raw).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    };
    let mut segments: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut pos = 0;
    for m in __data__MIQ_CUSTOM_EMOJI_TOKEN().finditer(raw) {
        if m.start() > pos {
            segments.push(serde_json::Value::Object(
                vec![
                    (
                        ("type").to_string(),
                        serde_json::to_value(&("text")).unwrap(),
                    ),
                    (
                        ("text").to_string(),
                        serde_json::to_value(
                            &(__xlate_slice_str(
                                &raw,
                                Some(pos as i64),
                                Some(m.start() as i64),
                                None,
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        let mut eid = (m.group(3) as i64);
        let mut img = __get(
            &{
                let __v = (emoji_images).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                }
            },
            eid,
        );
        if __truthy(&(img)) {
            segments.push(serde_json::Value::Object(
                vec![
                    (
                        ("type").to_string(),
                        serde_json::to_value(&("emoji")).unwrap(),
                    ),
                    (
                        ("name").to_string(),
                        serde_json::to_value(&(m.group(2))).unwrap(),
                    ),
                    (("image").to_string(), (img).clone()),
                ]
                .into_iter()
                .collect(),
            ));
        } else {
            segments.push(serde_json::Value::Object(
                vec![
                    (
                        ("type").to_string(),
                        serde_json::to_value(&("text")).unwrap(),
                    ),
                    (
                        ("text").to_string(),
                        serde_json::to_value(&(format!(":{}:", m.group(2)))).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        pos = m.end();
    }
    if pos < ((raw).chars().count() as i64) {
        segments.push(serde_json::Value::Object(
            vec![
                (
                    ("type").to_string(),
                    serde_json::to_value(&("text")).unwrap(),
                ),
                (
                    ("text").to_string(),
                    serde_json::to_value(&(__xlate_slice_str(&raw, Some(pos as i64), None, None)))
                        .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    segments
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct MiqLineMixin {}
impl MiqLineMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub async fn _miq_render_line_file(
        &self,
        entries: Vec<Value>,
        prefs: &Value,
    ) -> Option<__XlateDiscordFile> {
        let mut opts = miq_render_options(prefs, self.bot.user);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<Option<__XlateDiscordFile>> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<__XlateDiscordFile>> {
                    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/miq/miq_line.py:878:12)
                    return Some(Some(__XlateDiscordFile::from_bytesio(
                        io.BytesIO(data),
                        Some("quote-line.png".to_string()),
                        None,
                        None,
                    )));
                    None
                },
            ));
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
                                || -> Option<Option<__XlateDiscordFile>> {
                                    self._miq_pillow_missing();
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
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Option<__XlateDiscordFile>> {
                                    crate::core::general::common::__data_logger().exception(
                                        &format!("{}", "MIQ: LINE風引用画像の生成に失敗しました"),
                                    );
                                    None
                                },
                            ));
                            match __h_res_4 {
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
            None
        }
    }
    pub async fn _miq_render_pair_file(
        &self,
        entries: Vec<Value>,
        prefs: &Value,
    ) -> Option<__XlateDiscordFile> {
        let mut opts = miq_render_options(prefs, self.bot.user);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_6: Option<Option<__XlateDiscordFile>> = None;
            let mut __try_pend_7: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_5 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<__XlateDiscordFile>> {
                    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/miq/miq_line.py:893:12)
                    return Some(Some(__XlateDiscordFile::from_bytesio(
                        io.BytesIO(data),
                        Some("quote-pair.png".to_string()),
                        None,
                        None,
                    )));
                    None
                },
            ));
            match __try_res_5 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_6 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "ImportError") {
                            let __h_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Option<__XlateDiscordFile>> {
                                    self._miq_pillow_missing();
                                    None
                                },
                            ));
                            match __h_res_8 {
                                Ok(__hr) => {
                                    __try_ret_6 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_7 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_9 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Option<__XlateDiscordFile>> {
                                    crate::core::general::common::__data_logger().exception(
                                        &format!(
                                            "{}",
                                            "MIQ: ペアハート風引用画像の生成に失敗しました"
                                        ),
                                    );
                                    None
                                },
                            ));
                            match __h_res_9 {
                                Ok(__hr) => {
                                    __try_ret_6 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_7 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_7 = Some(__payload);
                        }
                    } else {
                        __try_pend_7 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_7 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_6 {
                return __v;
            }
        }
        {
            None
        }
    }
    pub async fn _miq_render_versus_file(
        &self,
        entries: Vec<Value>,
        prefs: &Value,
    ) -> Option<__XlateDiscordFile> {
        let mut opts = miq_render_options(prefs, self.bot.user);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_11: Option<Option<__XlateDiscordFile>> = None;
            let mut __try_pend_12: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_10 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<__XlateDiscordFile>> {
                    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/miq/miq_line.py:908:12)
                    return Some(Some(__XlateDiscordFile::from_bytesio(
                        io.BytesIO(data),
                        Some("quote-versus.png".to_string()),
                        None,
                        None,
                    )));
                    None
                },
            ));
            match __try_res_10 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_11 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "ImportError") {
                            let __h_res_13 =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                    || -> Option<Option<__XlateDiscordFile>> {
                                        self._miq_pillow_missing();
                                        None
                                    },
                                ));
                            match __h_res_13 {
                                Ok(__hr) => {
                                    __try_ret_11 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_12 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_14 =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                    || -> Option<Option<__XlateDiscordFile>> {
                                        crate::core::general::common::__data_logger().exception(
                                            &format!(
                                                "{}",
                                                "MIQ: VS対決風引用画像の生成に失敗しました"
                                            ),
                                        );
                                        None
                                    },
                                ));
                            match __h_res_14 {
                                Ok(__hr) => {
                                    __try_ret_11 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_12 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_12 = Some(__payload);
                        }
                    } else {
                        __try_pend_12 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_12 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_11 {
                return __v;
            }
        }
        {
            None
        }
    }
    // UNIMPLEMENTED: function `_miq_line_segments_for` has unannotated parameter(s): msg (core/general/miq/miq_line.py:919:4)
    // UNIMPLEMENTED: function `_miq_line_image_bytes_for` has unannotated parameter(s): msg (core/general/miq/miq_line.py:942:4)
    // UNIMPLEMENTED: function `_miq_line_sticker_bytes_for` has unannotated parameter(s): msg (core/general/miq/miq_line.py:962:4)
    pub async fn _miq_build_line_file(
        &self,
        chain_messages: Vec<Value>,
        prefs: &Value,
        size_limit: Option<i64>,
    ) -> Option<__XlateDiscordFile> {
        let mut limit = std::cmp::min(
            ({
                let __v = (size_limit).clone();
                if (__v).as_ref().is_some_and(|__x| (*__x != 0)) {
                    __v.unwrap()
                } else {
                    crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES()
                }
            } as i64),
            crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES(),
        );
        let mut entries: Vec<Value> = Vec::<serde_json::Value>::new();
        let mut avatar_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut emoji_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        for msg in chain_messages {
            let mut segments = (self._miq_line_segments_for(msg, &(emoji_cache), limit)).await;
            let mut images = (self._miq_line_image_bytes_for(msg, limit)).await;
            let mut stickers = (self._miq_line_sticker_bytes_for(msg, limit)).await;
            let mut text = _miq_clean_text(Some(
                (segments.iter().cloned().map(|seg| {
                    if __get(&seg, "type").as_str() == Some("text") {
                        __get_str(&seg, "text", "")
                    } else {
                        format!(
                            ":{}:",
                            __str_of(&{
                                let __v = (__get(&seg, "name")).clone();
                                if __truthy(&(__v)) {
                                    (__v).clone()
                                } else {
                                    serde_json::Value::String(("emoji").to_string())
                                }
                            })
                        )
                    }
                }))
                .collect::<Vec<_>>()
                .join(""),
            ));
            let mut has_emoji_image = segments.iter().any(|seg| {
                __truthy(
                    &({
                        let __v = (__get(&(*seg), "type").as_str() == Some("emoji")).clone();
                        if __v {
                            (__get(&(*seg), "image")).clone()
                        } else {
                            serde_json::to_value(&(__v)).unwrap()
                        }
                    }),
                )
            });
            if !(!(text).is_empty())
                && !(has_emoji_image)
                && !(!(images).is_empty())
                && !(!(stickers).is_empty())
            {
                continue;
            }
            let mut author = msg
                .get("author")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            let mut author_key = {
                let _ = &author;
                ()
            };
            if !avatar_cache.get(&author_key).is_some() {
                avatar_cache[author_key] = serde_json::to_value(
                    &(if author.is_some() {
                        (self._miq_fetch_avatar_bytes(author)).await
                    } else {
                        ()
                    }),
                )
                .unwrap();
            }
            entries.push(serde_json::Value::Object(
                vec![
                    (
                        ("name").to_string(),
                        serde_json::to_value(
                            &({
                                let __v = ({
                                    let _ = &author;
                                    ()
                                })
                                .clone();
                                if {
                                    let _ = (__v);
                                    false
                                } {
                                    __v
                                } else {
                                    {
                                        let __v = ({
                                            let _ = &author;
                                            ""
                                        })
                                        .clone();
                                        if !(__v).is_empty() {
                                            __v
                                        } else {
                                            ""
                                        }
                                    }
                                }
                            }),
                        )
                        .unwrap(),
                    ),
                    (("text").to_string(), serde_json::to_value(&(text)).unwrap()),
                    (
                        ("created_at").to_string(),
                        serde_json::to_value(
                            &(msg
                                .get("created_at")
                                .cloned()
                                .unwrap_or(serde_json::to_value(&(())).unwrap())),
                        )
                        .unwrap(),
                    ),
                    (
                        ("avatar_bytes").to_string(),
                        ((avatar_cache)
                            .get((author_key) as usize)
                            .unwrap_or_else(|| {
                                __xlate_raise("IndexError", "list index out of range".to_string())
                            })
                            .clone())
                        .clone(),
                    ),
                    (
                        ("author_key").to_string(),
                        serde_json::to_value(&(author_key)).unwrap(),
                    ),
                    (
                        ("segments").to_string(),
                        serde_json::to_value(&(segments)).unwrap(),
                    ),
                    (
                        ("images").to_string(),
                        serde_json::to_value(&(images)).unwrap(),
                    ),
                    (
                        ("stickers").to_string(),
                        serde_json::to_value(&(stickers)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        if !(!(entries).is_empty()) {
            return { None };
        }
        (self._miq_render_line_file(entries, prefs)).await
    }
    pub async fn _miq_build_pair_file(
        &self,
        chain_messages: Vec<Value>,
        prefs: &Value,
        size_limit: Option<i64>,
    ) -> Option<__XlateDiscordFile> {
        let mut entries: Vec<Value> = Vec::<serde_json::Value>::new();
        let mut avatar_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut emoji_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut limit = std::cmp::min(
            ({
                let __v = (size_limit).clone();
                if (__v).as_ref().is_some_and(|__x| (*__x != 0)) {
                    __v.unwrap()
                } else {
                    crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES()
                }
            } as i64),
            crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES(),
        );
        for msg in chain_messages {
            let mut segments = (self._miq_line_segments_for(msg, &(emoji_cache), limit)).await;
            let mut text = _miq_clean_text(Some(
                (segments.iter().cloned().map(|seg| {
                    if __get(&seg, "type").as_str() == Some("text") {
                        __get_str(&seg, "text", "")
                    } else {
                        format!(
                            ":{}:",
                            __str_of(&{
                                let __v = (__get(&seg, "name")).clone();
                                if __truthy(&(__v)) {
                                    (__v).clone()
                                } else {
                                    serde_json::Value::String(("emoji").to_string())
                                }
                            })
                        )
                    }
                }))
                .collect::<Vec<_>>()
                .join(""),
            ));
            let mut author = msg
                .get("author")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            let mut author_key = {
                let _ = &author;
                ()
            };
            if !avatar_cache.get(&author_key).is_some() {
                avatar_cache[author_key] = serde_json::to_value(
                    &(if author.is_some() {
                        (self._miq_fetch_avatar_bytes(author)).await
                    } else {
                        ()
                    }),
                )
                .unwrap();
            }
            entries.push(serde_json::Value::Object(
                vec![
                    (
                        ("name").to_string(),
                        serde_json::to_value(
                            &({
                                let __v = ({
                                    let _ = &author;
                                    ()
                                })
                                .clone();
                                if {
                                    let _ = (__v);
                                    false
                                } {
                                    __v
                                } else {
                                    {
                                        let __v = ({
                                            let _ = &author;
                                            ""
                                        })
                                        .clone();
                                        if !(__v).is_empty() {
                                            __v
                                        } else {
                                            ""
                                        }
                                    }
                                }
                            }),
                        )
                        .unwrap(),
                    ),
                    (
                        ("username").to_string(),
                        serde_json::to_value(
                            &({
                                let __v = ({
                                    let _ = &author;
                                    ""
                                })
                                .clone();
                                if !(__v).is_empty() {
                                    __v
                                } else {
                                    ""
                                }
                            }),
                        )
                        .unwrap(),
                    ),
                    (("text").to_string(), serde_json::to_value(&(text)).unwrap()),
                    (
                        ("created_at").to_string(),
                        serde_json::to_value(
                            &(msg
                                .get("created_at")
                                .cloned()
                                .unwrap_or(serde_json::to_value(&(())).unwrap())),
                        )
                        .unwrap(),
                    ),
                    (
                        ("avatar_bytes").to_string(),
                        ((avatar_cache)
                            .get((author_key) as usize)
                            .unwrap_or_else(|| {
                                __xlate_raise("IndexError", "list index out of range".to_string())
                            })
                            .clone())
                        .clone(),
                    ),
                    (
                        ("author_key").to_string(),
                        serde_json::to_value(&(author_key)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        entries = __xlate_slice_vec(&entries, Some(-2 as i64), None, None);
        if !(!(entries).is_empty()) {
            return { None };
        }
        (self._miq_render_pair_file(entries, prefs)).await
    }
    pub async fn _miq_build_versus_file(
        &self,
        chain_messages: Vec<Value>,
        prefs: &Value,
        size_limit: Option<i64>,
    ) -> Option<__XlateDiscordFile> {
        let mut entries: Vec<Value> = Vec::<serde_json::Value>::new();
        let mut avatar_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut emoji_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut limit = std::cmp::min(
            ({
                let __v = (size_limit).clone();
                if (__v).as_ref().is_some_and(|__x| (*__x != 0)) {
                    __v.unwrap()
                } else {
                    crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES()
                }
            } as i64),
            crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES(),
        );
        for msg in chain_messages {
            let mut segments = (self._miq_line_segments_for(msg, &(emoji_cache), limit)).await;
            let mut text = _miq_clean_text(Some(
                (segments.iter().cloned().map(|seg| {
                    if __get(&seg, "type").as_str() == Some("text") {
                        __get_str(&seg, "text", "")
                    } else {
                        format!(
                            ":{}:",
                            __str_of(&{
                                let __v = (__get(&seg, "name")).clone();
                                if __truthy(&(__v)) {
                                    (__v).clone()
                                } else {
                                    serde_json::Value::String(("emoji").to_string())
                                }
                            })
                        )
                    }
                }))
                .collect::<Vec<_>>()
                .join(""),
            ));
            let mut author = msg
                .get("author")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            let mut author_key = {
                let _ = &author;
                ()
            };
            if !avatar_cache.get(&author_key).is_some() {
                avatar_cache[author_key] = serde_json::to_value(
                    &(if author.is_some() {
                        (self._miq_fetch_avatar_bytes(author)).await
                    } else {
                        ()
                    }),
                )
                .unwrap();
            }
            entries.push(serde_json::Value::Object(
                vec![
                    (
                        ("name").to_string(),
                        serde_json::to_value(
                            &({
                                let __v = ({
                                    let _ = &author;
                                    ()
                                })
                                .clone();
                                if {
                                    let _ = (__v);
                                    false
                                } {
                                    __v
                                } else {
                                    {
                                        let __v = ({
                                            let _ = &author;
                                            ""
                                        })
                                        .clone();
                                        if !(__v).is_empty() {
                                            __v
                                        } else {
                                            ""
                                        }
                                    }
                                }
                            }),
                        )
                        .unwrap(),
                    ),
                    (
                        ("username").to_string(),
                        serde_json::to_value(
                            &({
                                let __v = ({
                                    let _ = &author;
                                    ""
                                })
                                .clone();
                                if !(__v).is_empty() {
                                    __v
                                } else {
                                    ""
                                }
                            }),
                        )
                        .unwrap(),
                    ),
                    (("text").to_string(), serde_json::to_value(&(text)).unwrap()),
                    (
                        ("created_at").to_string(),
                        serde_json::to_value(
                            &(msg
                                .get("created_at")
                                .cloned()
                                .unwrap_or(serde_json::to_value(&(())).unwrap())),
                        )
                        .unwrap(),
                    ),
                    (
                        ("avatar_bytes").to_string(),
                        ((avatar_cache)
                            .get((author_key) as usize)
                            .unwrap_or_else(|| {
                                __xlate_raise("IndexError", "list index out of range".to_string())
                            })
                            .clone())
                        .clone(),
                    ),
                    (
                        ("author_key").to_string(),
                        serde_json::to_value(&(author_key)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        entries = __xlate_slice_vec(&entries, Some(-2 as i64), None, None);
        if !(!(entries).is_empty()) {
            return { None };
        }
        (self._miq_render_versus_file(entries, prefs)).await
    }
    // UNIMPLEMENTED: function `_miq_build_file` has unannotated parameter(s): author, created_at (core/general/miq/miq_line.py:1100:4)
    // UNIMPLEMENTED: function `_miq_line_channel_resolver` has unannotated parameter(s): channel_id (core/general/miq/miq_line.py:1191:4)
    // UNIMPLEMENTED: function `_miq_line_file_for` has unannotated parameter(s): target (core/general/miq/miq_line.py:1202:4)
    // UNIMPLEMENTED: function `_miq_pair_file_for` has unannotated parameter(s): target (core/general/miq/miq_line.py:1221:4)
    // UNIMPLEMENTED: function `_miq_versus_file_for` has unannotated parameter(s): target (core/general/miq/miq_line.py:1240:4)
}

fn main() {}
