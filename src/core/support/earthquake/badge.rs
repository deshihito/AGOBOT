//! 最大震度バッジ画像（PIL 自前描画）。
//!
//! 気象庁の震度階級色で塗った角丸の正方形に、「最大震度」の小見出しと
//! 震度ラベル（例: 5弱）を大きな字で描く。外部素材は使わない。
//! フォントは盤面画像系と同じ同梱フォント（M PLUS Rounded 1c）を優先し、
//! 無ければ font.ttf、最後は PIL 既定フォントへ落とす。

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
#[derive(Clone, Debug, Default)]
struct __XlateStringIO {
    buf: String,
    pos: usize,
}
impl __XlateStringIO {
    fn new(init: impl AsRef<str>) -> Self {
        Self {
            buf: init.as_ref().to_string(),
            pos: 0,
        }
    }
    fn write(&mut self, s: impl AsRef<str>) -> i64 {
        let st = s.as_ref();
        let n = st.chars().count() as i64;
        if self.pos >= self.buf.len() {
            self.buf.push_str(st);
            self.pos = self.buf.len();
        } else {
            self.buf.insert_str(self.pos, st);
            self.pos += st.len();
        }
        n
    }
    fn getvalue(&self) -> String {
        self.buf.clone()
    }
    fn read(&mut self) -> String {
        let out = self.buf[self.pos..].to_string();
        self.pos = self.buf.len();
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = (pos as usize).min(self.buf.len());
        self.pos as i64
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
        self.buf.extend_from_slice(b);
        self.pos = self.buf.len();
        b.len() as i64
    }
    fn getvalue(&self) -> Vec<u8> {
        self.buf.clone()
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = (pos as usize).min(self.buf.len());
        self.pos as i64
    }
}

// from __future__ import annotations (compile-time only)

// import io (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/support/earthquake/badge.py:13:0)

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): FONT_PATH (core/support/earthquake/badge.py:15:0)

// project import `core.support.earthquake` resolved via crate::

pub const BADGE_SIZE: i64 = 480;

pub const BADGE_FILENAME: &str = "earthquake_badge.png";

// UNIMPLEMENTED: return type of `_font` cannot be determined uniquely from its return statements (core/support/earthquake/badge.py:25:0)

// UNIMPLEMENTED: function `_centered` has unannotated parameter(s): draw, font, fill (core/support/earthquake/badge.py:34:0)

pub fn render_badge_png(max_scale: i64) -> Vec<u8> {
    let mut color = crate::core::support::earthquake::feed::scale_color(max_scale);
    let mut label = crate::core::support::earthquake::feed::scale_label(max_scale);
    let mut dark = feed.SCALE_DARK_TEXT.contains(&max_scale);
    let mut ink = if dark { (27, 31, 42) } else { (255, 255, 255) };
    let mut sub_ink = if dark { (90, 96, 110) } else { (235, 238, 245) };
    let mut image = Image.new("RGB", (BADGE_SIZE, BADGE_SIZE), color);
    let mut draw = ImageDraw.Draw(image);
    _centered(
        draw,
        __floordiv(BADGE_SIZE, 2),
        84,
        "最大震度".to_string(),
        _font(56),
        sub_ink,
    );
    let mut label_size = if (label.chars().count() as i64) <= 1 {
        250
    } else {
        190
    };
    _centered(
        draw,
        __floordiv(BADGE_SIZE, 2),
        168,
        label,
        _font(label_size),
        ink,
    );
    let mut buffer = __XlateBytesIO::new(Vec::new());
    image.save(buffer);
    buffer.getvalue()
}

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
