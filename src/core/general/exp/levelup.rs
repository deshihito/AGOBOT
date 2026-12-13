//! レベルアップカードの描画と通知。元 cogs/general.py から分割。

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
fn __xlate_group_digits(__int_part: &str, __sep: char) -> String {
    let __neg = __int_part.starts_with('-');
    let __digits = if __neg { &__int_part[1..] } else { __int_part };
    let mut __out = String::new();
    if __neg {
        __out.push('-');
    }
    for (__i, __c) in __digits.chars().enumerate() {
        if __i > 0 && (__digits.len() - __i) % 3 == 0 {
            __out.push(__sep);
        }
        __out.push(__c);
    }
    __out
}
struct __XlateSpec {
    fill: char,
    align: Option<char>,
    sign: Option<char>,
    zero: bool,
    width: usize,
    grouping: Option<char>,
    precision: Option<usize>,
    ty: Option<char>,
}
fn __xlate_parse_spec(__spec: &str) -> __XlateSpec {
    let __chars: Vec<char> = __spec.chars().collect();
    let mut __i = 0usize;
    let mut __fill = ' ';
    let mut __align = None;
    if __chars.len() >= 2 && matches!(__chars[1], '<' | '>' | '=' | '^') {
        __fill = __chars[0];
        __align = Some(__chars[1]);
        __i = 2;
    } else if !__chars.is_empty() && matches!(__chars[0], '<' | '>' | '=' | '^') {
        __align = Some(__chars[0]);
        __i = 1;
    }
    let mut __sign = None;
    if __i < __chars.len() && matches!(__chars[__i], '+' | '-' | ' ') {
        __sign = Some(__chars[__i]);
        __i += 1;
    }
    if __i < __chars.len() && __chars[__i] == '#' {
        __i += 1;
    }
    let mut __zero = false;
    if __i < __chars.len() && __chars[__i] == '0' {
        __zero = true;
        __i += 1;
    }
    let mut __width = 0usize;
    while __i < __chars.len() && __chars[__i].is_ascii_digit() {
        __width = __width * 10 + (__chars[__i] as usize - '0' as usize);
        __i += 1;
    }
    let mut __grouping = None;
    if __i < __chars.len() && matches!(__chars[__i], ',' | '_') {
        __grouping = Some(__chars[__i]);
        __i += 1;
    }
    let mut __precision = None;
    if __i < __chars.len() && __chars[__i] == '.' {
        __i += 1;
        let mut __p = 0usize;
        while __i < __chars.len() && __chars[__i].is_ascii_digit() {
            __p = __p * 10 + (__chars[__i] as usize - '0' as usize);
            __i += 1;
        }
        __precision = Some(__p);
    }
    let __ty = if __i < __chars.len() {
        Some(__chars[__i])
    } else {
        None
    };
    __XlateSpec {
        fill: __fill,
        align: __align,
        sign: __sign,
        zero: __zero,
        width: __width,
        grouping: __grouping,
        precision: __precision,
        ty: __ty,
    }
}
fn __xlate_pad_spec(__body: String, __sp: &__XlateSpec, __numeric: bool) -> String {
    let __len = __body.chars().count();
    if __sp.width <= __len {
        return __body;
    }
    let __pad = __sp.width - __len;
    let __align = __sp.align.unwrap_or(if __numeric { '>' } else { '<' });
    if __sp.zero && __sp.align.is_none() && __numeric {
        let __sign_len =
            if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
                1
            } else {
                0
            };
        return format!(
            "{}{}{}",
            &__body[..__sign_len],
            "0".repeat(__pad),
            &__body[__sign_len..]
        );
    }
    match __align {
        '<' => format!("{}{}", __body, __sp.fill.to_string().repeat(__pad)),
        '^' => {
            let __left = __pad / 2;
            format!(
                "{}{}{}",
                __sp.fill.to_string().repeat(__left),
                __body,
                __sp.fill.to_string().repeat(__pad - __left)
            )
        }
        '=' if __numeric => {
            let __sign_len =
                if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
                    1
                } else {
                    0
                };
            format!(
                "{}{}{}",
                &__body[..__sign_len],
                __sp.fill.to_string().repeat(__pad),
                &__body[__sign_len..]
            )
        }
        _ => format!("{}{}", __sp.fill.to_string().repeat(__pad), __body),
    }
}
fn __xlate_apply_sign(__body: String, __neg: bool, __sp: &__XlateSpec) -> String {
    if __neg {
        format!("-{}", __body)
    } else {
        match __sp.sign {
            Some('+') => format!("+{}", __body),
            Some(' ') => format!(" {}", __body),
            _ => __body,
        }
    }
}
fn __xlate_group_body(__body: &str, __sp: &__XlateSpec) -> String {
    if let Some(__sep) = __sp.grouping {
        let (__int, __rest) = match __body.find('.') {
            Some(__p) => (&__body[..__p], &__body[__p..]),
            None => (__body, ""),
        };
        format!("{}{}", __xlate_group_digits(__int, __sep), __rest)
    } else {
        __body.to_string()
    }
}
fn __xlate_pyformat_f64(__v: f64, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __ty = __sp.ty.unwrap_or('g');
    if __v.is_nan() {
        let __body = if __ty.is_uppercase() { "NAN" } else { "nan" };
        let __signed = __xlate_apply_sign(__body.to_string(), __v.is_sign_negative(), &__sp);
        return __xlate_pad_spec(__signed, &__sp, true);
    }
    if __v.is_infinite() {
        let __body = if __ty.is_uppercase() { "INF" } else { "inf" };
        let __signed = __xlate_apply_sign(__body.to_string(), __v.is_sign_negative(), &__sp);
        return __xlate_pad_spec(__signed, &__sp, true);
    }
    let __neg = __v.is_sign_negative();
    let __a = __v.abs();
    let __body = match __ty {
        'f' | 'F' => {
            let __p = __sp.precision.unwrap_or(6);
            __xlate_group_body(&format!("{:.*}", __p, __a), &__sp)
        }
        '%' => {
            let __p = __sp.precision.unwrap_or(6);
            format!(
                "{}%",
                __xlate_group_body(&format!("{:.*}", __p, __a * 100.0), &__sp)
            )
        }
        'e' | 'E' => {
            let __p = __sp.precision.unwrap_or(6);
            let __raw = format!("{:.*e}", __p, __a);
            let (__mant, __exp) = __raw.split_once('e').unwrap();
            let __exp: i32 = __exp.parse().unwrap_or(0);
            format!(
                "{}{}{}{:02}",
                __mant,
                if __ty == 'E' { 'E' } else { 'e' },
                if __exp < 0 { '-' } else { '+' },
                __exp.abs()
            )
        }
        _ => {
            // 'g' / 'G' / default
            let __p = __sp.precision.unwrap_or(6).max(1);
            if __a == 0.0 {
                "0".to_string()
            } else {
                let __exp = __a.log10().floor() as i32;
                if __exp < -4 || __exp >= __p as i32 {
                    let __raw = format!("{:.*e}", __p - 1, __a);
                    let (__mant, __e) = __raw.split_once('e').unwrap();
                    let __mant = __mant.trim_end_matches('0').trim_end_matches('.');
                    let __e: i32 = __e.parse().unwrap_or(0);
                    format!(
                        "{}{}{}{:02}",
                        __mant,
                        if __ty == 'G' { 'E' } else { 'e' },
                        if __e < 0 { '-' } else { '+' },
                        __e.abs()
                    )
                } else {
                    let __dec = (__p as i32 - 1 - __exp).max(0) as usize;
                    let __raw = format!("{:.*}", __dec, __a);
                    let __trimmed = if __raw.contains('.') {
                        __raw
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                            .to_string()
                    } else {
                        __raw
                    };
                    __xlate_group_body(&__trimmed, &__sp)
                }
            }
        }
    };
    let __signed = __xlate_apply_sign(__body, __neg, &__sp);
    __xlate_pad_spec(__signed, &__sp, true)
}
fn __xlate_pyformat_i64(__v: i64, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __ty = __sp.ty.unwrap_or('d');
    if matches!(__ty, 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | '%') {
        return __xlate_pyformat_f64(__v as f64, __spec);
    }
    let __neg = __v < 0;
    let __a = (__v as i128).unsigned_abs() as u64;
    let __body = match __ty {
        'x' => format!("{:x}", __a),
        'X' => format!("{:X}", __a),
        'o' => format!("{:o}", __a),
        'b' => format!("{:b}", __a),
        'c' => char::from_u32(__a as u32)
            .map(|__c| __c.to_string())
            .unwrap_or_default(),
        _ => __xlate_group_body(&__a.to_string(), &__sp),
    };
    let __signed = __xlate_apply_sign(__body, __neg, &__sp);
    __xlate_pad_spec(__signed, &__sp, true)
}
fn __xlate_pyformat_str(__v: &str, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __body: String = match __sp.precision {
        Some(__p) => __v.chars().take(__p).collect(),
        None => __v.to_string(),
    };
    __xlate_pad_spec(__body, &__sp, false)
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

pub use crate::core::general::exp::exp::level_from_exp;
// UNIMPLEMENTED: project import `exp` has unresolved symbol(s): _REPO_ROOT (core/general/exp/levelup.py:6:0)

pub const LEVELUP_SECTION: &str = "levelup_notify";

// UNIMPLEMENTED: function `get_levelup_settings` has unannotated parameter(s): store (core/general/exp/levelup.py:11:0)

pub const _LEVELUP_SS: i64 = 2;

pub const _LEVELUP_LATIN_FONTS: (&str, &str, &str, &str) = (
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "C:/Windows/Fonts/arialbd.ttf",
    "/System/Library/Fonts/Helvetica.ttc",
);

pub fn __global__LEVELUP_FONT_PICK() -> &'static std::sync::Mutex<Option<(Option<String>, bool)>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<(Option<String>, bool)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _levelup_pick_font() -> (Option<String>, bool) {
    if __global__LEVELUP_FONT_PICK()
        .lock()
        .unwrap()
        .clone()
        .is_some()
    {
        return (__global__LEVELUP_FONT_PICK().lock().unwrap().clone()).unwrap();
    }
    // PIL import (subset mapped)
    let mut pick: (Option<String>, bool) = ({ None }, false);
    for (cjk, paths) in ((true, _LEVELUP_CJK_FONTS), (false, _LEVELUP_LATIN_FONTS)).into_iter() {
        for path in paths {
            if !(path) || !(std::path::Path::new(&path).exists()) {
                continue;
            }
            {
                __xlate_install_exc_hook();
                let mut __try_ret_2: Option<(Option<String>, bool)> = None;
                let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
                let mut __try_jump_0: u8 = 0;
                let __try_res_1 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Option<(Option<String>, bool)> {
                        todo!("UNIMPLEMENTED: PIL ImageFont.truetype is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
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
                                let __h_res_4 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(
                                        || -> Option<(Option<String>, bool)> {
                                            crate::core::general::common::__data_logger().debug(&format!("{}", "レベルアップカード: フォント候補の読み込みに失敗しました"));
                                            {
                                                __try_jump_0 = 2;
                                                return None;
                                            }
                                            None
                                        },
                                    ),
                                );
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
                if __try_jump_0 == 1 {
                    break;
                } else if __try_jump_0 == 2 {
                    continue;
                }
            }
            pick = (path, cjk);
            break;
        }
        if ((pick).0).as_ref().is_some_and(|__x| !__x.is_empty()) {
            break;
        }
    }
    *__global__LEVELUP_FONT_PICK().lock().unwrap() = Some(pick);
    pick
}

pub fn _levelup_pick_display_font() -> Option<String> {
    if _LEVELUP_DISPLAY_PICK != false {
        return _LEVELUP_DISPLAY_PICK;
    }
    // PIL import (subset mapped)
    let mut chosen: Option<String> = { None };
    for path in {
        let __t = (_LEVELUP_DISPLAY_FONTS);
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
            __t.5.clone(),
            __t.6.clone(),
            __t.7.clone(),
            __t.8.clone(),
            __t.9.clone(),
            __t.10.clone(),
            __t.11.clone(),
            __t.12.clone(),
            __t.13.clone(),
            __t.14.clone(),
            __t.15.clone(),
            __t.16.clone(),
            __t.17.clone(),
            __t.18.clone(),
            __t.19.clone(),
            __t.20.clone(),
            __t.21.clone(),
            __t.22.clone(),
            __t.23.clone(),
            __t.24.clone(),
        ]
        .into_iter()
    } {
        if !(!(path).is_empty()) || !(std::path::Path::new(&path).exists()) {
            continue;
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_7: Option<Option<String>> = None;
            let mut __try_pend_8: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_5: u8 = 0;
            let __try_res_6 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<String>> {
                    todo!("UNIMPLEMENTED: PIL ImageFont.truetype is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
                    None
                },
            ));
            match __try_res_6 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_7 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_9 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Option<String>> {
                                    crate::core::general::common::__data_logger().debug(&format!("{}", "レベルアップカード: 表示フォント候補の読み込みに失敗しました"));
                                    {
                                        __try_jump_5 = 2;
                                        return None;
                                    }
                                    None
                                },
                            ));
                            match __h_res_9 {
                                Ok(__hr) => {
                                    __try_ret_7 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_8 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_8 = Some(__payload);
                        }
                    } else {
                        __try_pend_8 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_8 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_7 {
                return __v;
            }
            if __try_jump_5 == 1 {
                break;
            } else if __try_jump_5 == 2 {
                continue;
            }
        }
        chosen = Some(path);
        break;
    }
    if chosen.is_none() {
        chosen = (_levelup_pick_font()).0;
    }
    let mut _LEVELUP_DISPLAY_PICK = chosen;
    chosen
}

// UNIMPLEMENTED: return type of `_levelup_font` cannot be determined uniquely from its return statements (core/general/exp/levelup.py:151:0)

// UNIMPLEMENTED: return type of `_levelup_display_font` cannot be determined uniquely from its return statements (core/general/exp/levelup.py:166:0)

// UNIMPLEMENTED: function `_levelup_draw_tracked` has unannotated parameter(s): xy, font, fill (core/general/exp/levelup.py:178:0)

pub fn _levelup_safe_name(name: String, can_cjk: bool) -> String {
    let mut out: Vec<String> = Vec::new();
    for ch in format!("{}", {
        let __v = (name).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    })
    .chars()
    .map(|__c| __c.to_string())
    {
        let mut o = __xlate_ord(&ch);
        if o >= 126976
            || {
                let __cmp_10 = o;
                (8592 <= __cmp_10) && (__cmp_10 <= 11263)
            }
            || (8205, 65039, 65038).contains(&o)
            || o < 32
        {
            continue;
        }
        if !(can_cjk) && o > 126 {
            continue;
        }
        out.push(ch.clone());
    }
    out.join("").trim().to_string()
}

pub fn levelup_xp_info(chat_exp: i64, vc_exp: i64) -> (f64, i64, i64) {
    let (_, mut ccur, mut cneed) = level_from_exp(
        ({
            let __v = (chat_exp).clone();
            if (__v != 0) {
                __v
            } else {
                0
            }
        } as i64),
        CHAT_EXP_BASE,
        CHAT_EXP_RATIO,
    );
    let (_, mut vcur, mut vneed) = level_from_exp(
        ({
            let __v = (vc_exp).clone();
            if (__v != 0) {
                __v
            } else {
                0
            }
        } as i64),
        VC_EXP_BASE,
        VC_EXP_RATIO,
    );
    let mut frac = 0.0;
    if cneed > 0 {
        frac += __truediv((ccur as f64), (cneed as f64));
    }
    if vneed > 0 {
        frac += __truediv((vcur as f64), (vneed as f64));
    }
    (
        (1.0).min(__truediv(frac, 2.0)),
        std::cmp::max(0, cneed - ccur),
        std::cmp::max(0, vneed - vcur),
    )
}

pub fn render_levelup_card(
    avatar_bytes: Option<Vec<u8>>,
    name: String,
    before: i64,
    after: i64,
    seed: i64,
    bot_avatar_bytes: Option<Vec<u8>>,
    theme: String,
    xp_progress: Option<f64>,
    xp_remain_chat: Option<i64>,
    xp_remain_vc: Option<i64>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let mut S = _LEVELUP_SS;
    let (mut W, mut H) = (LEVELUP_CARD_W * S, LEVELUP_CARD_H * S);
    let (_, mut can_cjk) = _levelup_pick_font();
    fn px(v: f64) -> i64 {
        (__xlate_round_f64(v * (S as f64), None) as i64 as i64)
    }
    let mut pal = crate::core::general::exp::levelup_card::palette(Some(theme));
    let mut BG = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut INK = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut MUTE = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut LINE = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut ACCENT = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut RING = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut d = __XlateImageDraw { img: (img).clone() };
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    let mut D = px(196.0);
    let (mut ax, mut ay) = (px(56.0), __floordiv(H - D, 2));
    let mut ring_w = px(4.0);
    let mut R = __floordiv(D, 2) + px(8.0) + ring_w;
    let (mut acx, mut acy) = (ax + __floordiv(D, 2), ay + __floordiv(D, 2));
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    let mut avatar = ();
    if (avatar_bytes).as_ref().is_some_and(|__x| !__x.is_empty()) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_12: Option<Vec<u8>> = None;
            let mut __try_pend_13: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_11 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Vec<u8>> {
                    avatar = todo!("UNIMPLEMENTED: PIL Image.open is unsupported (image decoding (PNG/JPEG/GIF) is not proven pixel-identical)").convert("RGBA").resize((D, D), Image.LANCZOS);
                    None
                },
            ));
            match __try_res_11 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_12 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_14 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
                                    crate::core::general::common::__data_logger().debug(&format!(
                                        "{}",
                                        "レベルアップカード: アバターの取得に失敗しました"
                                    ));
                                    avatar = ();
                                    None
                                }),
                            );
                            match __h_res_14 {
                                Ok(__hr) => {
                                    __try_ret_12 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_13 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_13 = Some(__payload);
                        }
                    } else {
                        __try_pend_13 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_13 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_12 {
                return __v;
            }
        }
    }
    if avatar.is_none() {
        avatar = __XlateImage::new(
            "RGBA",
            (D),
            (D),
            __XlatePilColor::Tuple(vec![(235), (238), (245), (255)]),
        );
        let mut ad =
            todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    }
    let mut amask = __XlateImage::new("L", (D), (D), __XlatePilColor::Int(0));
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    let mut BOT_D = px(56.0);
    let mut BOT_MARGIN = px(28.0);
    let mut bx = W - BOT_MARGIN - BOT_D;
    let mut by = BOT_MARGIN;
    if (bot_avatar_bytes)
        .as_ref()
        .is_some_and(|__x| !__x.is_empty())
    {
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (bot_avatar) escape into enclosing scope (core/general/exp/levelup.py:308:8)
        if bot_avatar.is_some() {
            let mut bring_w = px(2.0);
            let mut bR = __floordiv(BOT_D, 2) + px(4.0) + bring_w;
            let (mut bcx, mut bcy) = (bx + __floordiv(BOT_D, 2), by + __floordiv(BOT_D, 2));
            todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
            let mut bmask = __XlateImage::new("L", (BOT_D), (BOT_D), __XlatePilColor::Int(0));
            todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
            todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
        }
    }
    let mut TX = ax + D + px(52.0);
    let mut right = W - px(56.0);
    let mut center_y = __floordiv(H, 2);
    let mut up_text = "LEVEL UP";
    let mut up_size = px(64.0);
    let mut up_font = _levelup_display_font(up_size);
    let mut max_up_w = (right - TX) * 0.58;
    while up_size > px(30.0) && todo!("UNIMPLEMENTED: PIL ImageDraw.textlength is unsupported (font rendering is the appearance itself and is not proven pixel-identical)") > max_up_w {
        up_size -= px(2.0);
        up_font = _levelup_display_font(up_size);
    }
    let mut up_tracking = px(3.0);
    let mut up_w = up_text.chars().map(|__c| __c.to_string()).map(|ch| todo!("UNIMPLEMENTED: PIL ImageDraw.textlength is unsupported (font rendering is the appearance itself and is not proven pixel-identical)")).sum::<i64>() + up_tracking * (((up_text).chars().count() as i64) - 1);
    let (mut prev_text, mut new_text) = (format!("{}", before), format!("{}", after));
    let mut arrow_w = px(56.0);
    let mut arrow_h = px(26.0);
    let mut shaft_h = std::cmp::max(px(4.0), ((arrow_h as f64) * 0.18 as i64));
    let mut gap_before = px(20.0);
    let mut gap_after = px(16.0);
    let (mut p_size, mut n_size) = (px(42.0), px(72.0));
    while true {
        let mut pfont = _levelup_display_font(p_size);
        let mut nfont = _levelup_display_font(n_size);
        let mut p_w = todo!("UNIMPLEMENTED: PIL ImageDraw.textlength is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        let mut n_w = todo!("UNIMPLEMENTED: PIL ImageDraw.textlength is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        let mut group_w = p_w + gap_before + arrow_w + gap_after + n_w;
        let mut group_x = TX + up_w + px(56.0);
        if group_x + group_w <= right || n_size <= px(40.0) {
            break;
        }
        p_size -= px(2.0);
        n_size -= px(2.0);
    }
    if group_x + group_w > right {
        let mut group_x = std::cmp::max(TX, right - group_w);
    }
    let mut heading_cy = if xp_progress.is_some() {
        px(124.0)
    } else {
        center_y
    };
    // UNIMPLEMENTED: function `centered_baseline` has unannotated parameter(s): text, font (core/general/exp/levelup.py:383:4)
    let mut up_top = centered_baseline(up_text, up_font);
    _levelup_draw_tracked(
        d,
        (TX, up_top),
        up_text.to_string(),
        up_font,
        INK,
        ((up_tracking) as f64),
        "ls".to_string(),
    );
    let mut p_top = centered_baseline(prev_text, pfont);
    let mut n_top = centered_baseline(new_text, nfont);
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut arrow_x0 = group_x + p_w + gap_before;
    let mut arrow_cy = heading_cy;
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    let mut tip_x = arrow_x0 + arrow_w;
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    if xp_progress.is_some() {
        let mut prog = (1.0).min((0.0).max((xp_progress.unwrap() as f64)));
        let mut label: String = String::new();
        if xp_remain_chat.is_some() && xp_remain_vc.is_some() {
            label = format!(
                "次のレベルまで あと {} EXP（チャット {} / VC {}）",
                __xlate_pyformat_i64(xp_remain_chat.unwrap() + xp_remain_vc.unwrap(), ","),
                __xlate_pyformat_i64(xp_remain_chat.unwrap(), ","),
                __xlate_pyformat_i64(xp_remain_vc.unwrap(), ",")
            );
        } else {
            label = "次のレベルまで".to_string();
        }
        let mut pct_text = format!("{}%", __xlate_pyformat_f64(prog * 100.0, ".0f"));
        let mut label_size = px(21.0);
        let mut lfont = _levelup_font(label_size);
        while label_size > px(14.0) && todo!("UNIMPLEMENTED: PIL ImageDraw.textlength is unsupported (font rendering is the appearance itself and is not proven pixel-identical)") + px(16.0) + todo!("UNIMPLEMENTED: PIL ImageDraw.textlength is unsupported (font rendering is the appearance itself and is not proven pixel-identical)") > right - TX {
            label_size -= px(1.0);
            lfont = _levelup_font(label_size);
        }
        let mut label_y = px(196.0);
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        let (mut bar_y0, mut bar_y1) = (px(228.0), px(244.0));
        let mut track = (0..3)
            .collect::<Vec<i64>>()
            .iter()
            .cloned()
            .map(|i| (BG[i as usize] * 0.35 + LINE[i as usize] * 0.65 as i64))
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            + (255,);
        todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
        if prog > 0.0 {
            let mut fill_w = std::cmp::max(px(16.0), ((right - TX) * prog as i64));
            todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
        }
    }
    let mut line_y = H - px(58.0);
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    let mut shown = _levelup_safe_name(name, can_cjk);
    if !(shown).is_empty() {
        let mut nfont_small = _levelup_font(px(20.0));
        let mut maxw = W - px(112.0);
        let mut text = shown;
        while ((text).chars().count() as i64) > 1 && todo!("UNIMPLEMENTED: PIL ImageDraw.textlength is unsupported (font rendering is the appearance itself and is not proven pixel-identical)") > maxw {
            text = __xlate_slice_str(&text, None, Some(-1 as i64), None);
        }
        if text != shown {
            text = format!(
                "{}{}",
                text.trim_end().to_string(),
                if can_cjk { "…" } else { "..." }
            );
        }
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    let mut out = todo!("UNIMPLEMENTED: PIL Image.resize is unsupported (resampling filter is not proven pixel-identical)");
    let mut buf = __XlateBytesIO::new(Vec::new());
    out.save(buf);
    buf.getvalue()
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct LevelUpMixin {}
impl LevelUpMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: function `_levelup_user` has unannotated parameter(s): guild (core/general/exp/levelup.py:496:4)
    // UNIMPLEMENTED: function `_levelup_can_post` has unannotated parameter(s): channel, me (core/general/exp/levelup.py:512:4)
    pub async fn _fetch_bot_avatar(&self) -> Option<Vec<u8>> {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_16: Option<Option<Vec<u8>>> = None;
            let mut __try_pend_17: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_15 = __xlate_catch_future((async || -> Option<Option<Vec<u8>>> {
                let mut bot_user = self.bot.user;
                if bot_user.is_none() {
                    return Some({ None });
                }
                return Some((bot_user.display_avatar.replace().read()).await);
                None
            })())
            .await;
            match __try_res_15 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_16 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_18 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Option<Vec<u8>>> {
                                    crate::core::general::common::__data_logger()
                                        .debug(&format!("{}", "BOTアイコンの取得に失敗しました"));
                                    return Some({ None });
                                    None
                                }),
                            );
                            match __h_res_18 {
                                Ok(__hr) => {
                                    __try_ret_16 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_17 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_17 = Some(__payload);
                        }
                    } else {
                        __try_pend_17 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_17 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_16 {
                return __v;
            }
        }
        unreachable!();
    }
    // UNIMPLEMENTED: function `render_levelup_image` has unannotated parameter(s): user (core/general/exp/levelup.py:533:4)
    // UNIMPLEMENTED: function `_notify_levelup` has unannotated parameter(s): guild, user, fallback_channel (core/general/exp/levelup.py:573:4)
    // UNIMPLEMENTED: function `_notify_level_rewards` has unannotated parameter(s): guild, member (core/general/exp/levelup.py:631:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (mut LEVELUP_CARD_W, mut LEVELUP_CARD_H) = (1000, 360);
        let mut _LEVELUP_CJK_FONTS = (
            {
                let __v = (std::env::var(&"LEVELUP_FONT_PATH").ok()).clone();
                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    __v.unwrap()
                } else {
                    "".to_string()
                }
            },
            _REPO_ROOT
                .join("assets")
                .join("fonts")
                .join("MPLUSRounded1c-Regular.ttf")
                .to_string_lossy()
                .into_owned(),
            _REPO_ROOT.join("font.ttf").to_string_lossy().into_owned(),
            "C:/Windows/Fonts/meiryob.ttc".to_string(),
            "C:/Windows/Fonts/YuGothB.ttc".to_string(),
            "C:/Windows/Fonts/msgothic.ttc".to_string(),
            ("/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc").to_string(),
            ("/System/Library/Fonts/Hiragino Sans GB.ttc").to_string(),
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc".to_string(),
            "/usr/share/fonts/opentype/noto/NotoSansCJKjp-Bold.otf".to_string(),
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Bold.ttc".to_string(),
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc".to_string(),
            "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Bold.ttc".to_string(),
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".to_string(),
            "/usr/share/fonts/opentype/ipaexfont-gothic/ipaexg.ttf".to_string(),
            "/usr/share/fonts/truetype/fonts-japanese-gothic.ttf".to_string(),
            "/usr/share/fonts/truetype/takao-gothic/TakaoPGothic.ttf".to_string(),
        );
        let mut _LEVELUP_DISPLAY_FONTS = (
            {
                let __v = (std::env::var(&"LEVELUP_DISPLAY_FONT_PATH").ok()).clone();
                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    __v.unwrap()
                } else {
                    "".to_string()
                }
            },
            _REPO_ROOT
                .join("assets")
                .join("fonts")
                .join("DelaGothicOne-Regular.ttf")
                .to_string_lossy()
                .into_owned(),
            "/usr/share/fonts/truetype/bahnschrift/bahnschrift.ttf".to_string(),
            "/usr/share/fonts/truetype/oswald/Oswald-Medium.ttf".to_string(),
            "/usr/share/fonts/truetype/oswald/Oswald-SemiBold.ttf".to_string(),
            "/usr/share/fonts/truetype/barlow-condensed/BarlowCondensed-SemiBold.ttf".to_string(),
            "/usr/share/fonts/truetype/barlow-condensed/BarlowCondensed-Bold.ttf".to_string(),
            "C:/Windows/Fonts/bahnschrift.ttf".to_string(),
            "C:/Windows/Fonts/BAHNSCHRIFT.TTF".to_string(),
            "/usr/share/fonts/truetype/anton/Anton-Regular.ttf".to_string(),
            "/usr/share/fonts/truetype/bebasneue/BebasNeue-Regular.ttf".to_string(),
            "/usr/share/fonts/truetype/archivo-black/ArchivoBlack-Regular.ttf".to_string(),
            "/usr/share/fonts/truetype/barlow-condensed/BarlowCondensed-Bold.ttf".to_string(),
            "/usr/share/fonts/truetype/oswald/Oswald-Bold.ttf".to_string(),
            "/usr/share/fonts/truetype/noto/NotoSansDisplay-Black.ttf".to_string(),
            "/usr/share/fonts/truetype/noto/NotoSansDisplay-CondensedBlack.ttf".to_string(),
            "/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed-Bold.ttf".to_string(),
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf".to_string(),
            "/System/Library/Fonts/Supplemental/Impact.ttf".to_string(),
            ("/System/Library/Fonts/Supplemental/Arial Black.ttf").to_string(),
            ("/System/Library/Fonts/Supplemental/Arial Bold.ttf").to_string(),
            "/System/Library/Fonts/Helvetica.ttc".to_string(),
            "C:/Windows/Fonts/impact.ttf".to_string(),
            "C:/Windows/Fonts/ariblk.ttf".to_string(),
            "C:/Windows/Fonts/arialbd.ttf".to_string(),
        );
        // UNIMPLEMENTED: annotated assignment `_LEVELUP_DISPLAY_PICK` has an unsupported type annotation (core/general/exp/levelup.py:95:0)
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
