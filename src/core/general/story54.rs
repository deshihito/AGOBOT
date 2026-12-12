//! 54字の物語（54字ぴったりの文章を原稿用紙風の画像にする）。元は新規追加。
//!
//! ユーザーが入力した54字ぴったりの文章を、縦書き9行×6列のマス目に
//! 1マス1文字で流し込んだ原稿用紙風画像 (PNG) にして返す。
//! 文字数は、改行と前後の空白を取り除いた上で残りの全文字
//! （句読点・記号・スペース含む）を各1字として数える。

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

// from __future__ import annotations (compile-time only)

pub use crate::core::general::common::*;

// UNIMPLEMENTED: project import `miq.miq` has unresolved symbol(s): _MIQ_ASSET_FONTS, _miq_load_font (core/general/story54.py:12:0)

pub const STORY54_REQUIRED: i64 = 54;

pub const STORY54_ROWS: i64 = 9;

pub const STORY54_COLS: i64 = 6;

pub const STORY54_CANVAS: i64 = 1080;

pub const _PAPER: (i64, i64, i64) = (247, 242, 231);

pub const _INK: (i64, i64, i64) = (43, 39, 34);

pub const _BROWN: (i64, i64, i64) = (149, 95, 49);

pub const _DASH: (i64, i64, i64) = (178, 158, 124);

pub const _FRAME_OUTER: i64 = 74;

pub const _FRAME_OUTER_W: i64 = 8;

pub const _FRAME_INNER: i64 = 94;

pub const _FRAME_INNER_W: i64 = 3;

pub const _GRID_X: i64 = 108;

pub const _GRID_Y: i64 = 108;

pub const _GRID_W: i64 = 864;

pub const _GRID_H: i64 = 864;

pub const _CHAR_SIZE: i64 = 66;

pub const _FOOTER_SIZE: i64 = 34;

pub const _FOOTER_Y: i64 = 1042;

pub const _PUNCT_TOP_RIGHT: (&str, &str) = ("、", "。");

pub fn _story54_font_path() -> Option<String> {
    let mut path = __truediv(
        (_MIQ_ASSET_FONTS as f64),
        ("ZenOldMincho-Regular.ttf" as f64),
    );
    if path.exists() {
        Some(format!("{}", path))
    } else {
        {
            let _ = (());
            None
        }
    }
}

pub fn normalize_story54_text(text: String) -> String {
    {
        let __v = (text).clone();
        if !__v.is_empty() {
            __v
        } else {
            "".to_string()
        }
    }
    .replace(&"\r", &"")
    .replace(&"\n", &"")
    .trim()
    .to_string()
}

pub fn story54_char_count(text: String) -> i64 {
    ((normalize_story54_text(text)).chars().count() as i64)
}

pub fn render_story54_png(text: String) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/story54.py:62:4)
    let mut chars = normalize_story54_text(text);
    if ((chars).chars().count() as i64) != STORY54_REQUIRED {
        __xlate_raise(
            "ValueError",
            format!(
                "{}",
                format!(
                    "54字ぴったりではありません（{}字）",
                    ((chars).chars().count() as i64)
                )
            ),
        );
    }
    let mut img = Image.new("RGB", (STORY54_CANVAS, STORY54_CANVAS), _PAPER);
    let mut draw = ImageDraw.Draw(img);
    let mut edge = STORY54_CANVAS - _FRAME_OUTER;
    draw.rectangle(vec![_FRAME_OUTER, _FRAME_OUTER, edge, edge]);
    edge = STORY54_CANVAS - _FRAME_INNER;
    draw.rectangle(vec![_FRAME_INNER, _FRAME_INNER, edge, edge]);
    let mut cell_w = __floordiv(_GRID_W, STORY54_COLS);
    let mut cell_h = __floordiv(_GRID_H, STORY54_ROWS);
    fn dashed_v(x: i64) {
        for y in (_GRID_Y.._GRID_Y + _GRID_H).step_by(12 as usize) {
            draw.line(vec![(x, y), (x, std::cmp::min(y + 6, _GRID_Y + _GRID_H))]);
        }
    }
    fn dashed_h(y: i64) {
        for x in (_GRID_X.._GRID_X + _GRID_W).step_by(12 as usize) {
            draw.line(vec![(x, y), (std::cmp::min(x + 6, _GRID_X + _GRID_W), y)]);
        }
    }
    for col in 0..STORY54_COLS + 1 {
        dashed_v(_GRID_X + col * cell_w);
    }
    for row in 0..STORY54_ROWS + 1 {
        dashed_h(_GRID_Y + row * cell_h);
    }
    let mut font_path = _story54_font_path();
    let mut font = _miq_load_font(font_path, _CHAR_SIZE);
    for (i, ch) in chars
        .chars()
        .map(|__c| __c.to_string())
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        let mut col = __floordiv(i, STORY54_ROWS);
        let mut row = __pymod(i, STORY54_ROWS);
        let mut cx = _GRID_X + (STORY54_COLS - 1 - col) * cell_w + __floordiv(cell_w, 2);
        let mut cy = _GRID_Y + row * cell_h + __floordiv(cell_h, 2);
        if _PUNCT_TOP_RIGHT.contains(&ch) {
            cx += __floordiv(cell_w, 6);
            cy -= __floordiv(cell_h, 6);
        }
        draw.text((cx, cy), ch);
    }
    let mut footer_font = _miq_load_font(font_path, _FOOTER_SIZE);
    draw.text((_FRAME_OUTER + 2, _FOOTER_Y), "54字の物語");
    draw.text((STORY54_CANVAS - _FRAME_OUTER - 2, _FOOTER_Y), "9×6");
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf, "PNG");
    buf.getvalue()
}

// UNIMPLEMENTED: class Story54Modal: inheritance from discord.ui.Modal is not supported in v1 (core/general/story54.py:121:0)

#[derive(Clone)]
pub struct Story54Mixin {}
impl Story54Mixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: function `_story54_text_done` has unannotated parameter(s): interaction (core/general/story54.py:154:4)
}

fn main() {}
