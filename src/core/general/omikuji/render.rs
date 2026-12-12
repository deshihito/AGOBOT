//! おみくじの札画像（PIL、縦型）。
//!
//! 実物の札に寄せた体裁：和紙風背景、二重枠、上部に「第○番」（漢数字）、
//! 大きな運勢、その右から左へ読む縦書きの和歌と総合、段組みの項目別
//! 運勢、フッターに AGO 表記。背景には AGO BOT のアイコン
//! （web/public/img/nomal.png）を透かしとして大きく淡く敷く。
//! フォントは story54 と同じ ZenOldMincho を使う。
//!
//! 札の見た目はフォーマット（通常/豪華/辛口/ゲーミング）ごとのテーマで
//! 切り替わる。レイアウト・寸法は全フォーマット共通で、テーマは紙色・
//! 文字色・差し色・透かしの色・上部の見出し・枠の太さだけを持つ。
//! ゲーミングだけは例外で、枠まわりの差し色が虹色に遷移する
//! アニメーション GIF になる（本文の配色は通常系で可読性を保つ）。
//!
//! 描画は「墨色の土台」と「差し色の透明レイヤー」に分けてあり、
//! 差し色は合成時に付ける。これにより GIF では土台を1回だけ描き、
//! フレームごとに差し色だけを差し替える。

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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
fn __pymod_f64(__a: f64, __b: f64) -> f64 {
    if __b == 0.0 {
        __xlate_raise("ZeroDivisionError", "float modulo".to_string());
    }
    let __r = __a % __b;
    if __r != 0.0 && ((__r < 0.0) != (__b < 0.0)) {
        __r + __b
    } else {
        __r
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

// UNIMPLEMENTED: import `colorsys` has no Rust mapping (core/general/omikuji/render.py:22:0)

// import io (mapped)

// import logging (mapped)

// import dataclasses (mapped)

// UNIMPLEMENTED: project import `core.general.miq.miq` has unresolved symbol(s): _MIQ_ASSET_FONTS, _miq_load_font (core/general/omikuji/render.py:27:0)

// project import `core.support` resolved via crate::

pub use crate::core::general::omikuji::fortunes::Fortune;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.omikuji.render"))
}

pub const CANVAS_W: i64 = 920;

pub const CANVAS_H: i64 = 1980;

#[derive(Clone, Debug, PartialEq)]
pub struct _Theme {
    pub paper: (i64, i64, i64),
    pub ink: (i64, i64, i64),
    pub accent: (i64, i64, i64),
    pub watermark_tint: (i64, i64, i64),
    pub header: String,
    pub frame_outer_w: i64,
    pub frame_inner_w: i64,
}
impl std::fmt::Display for _Theme {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "_Theme(")?;
        write!(__f, "paper={:?}", self.paper)?;
        write!(__f, ", ")?;
        write!(__f, "ink={:?}", self.ink)?;
        write!(__f, ", ")?;
        write!(__f, "accent={:?}", self.accent)?;
        write!(__f, ", ")?;
        write!(__f, "watermark_tint={:?}", self.watermark_tint)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "header='{}'",
            self.header.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "frame_outer_w={}", self.frame_outer_w)?;
        write!(__f, ", ")?;
        write!(__f, "frame_inner_w={}", self.frame_inner_w)?;
        write!(__f, ")")
    }
}
impl _Theme {
    pub fn __xlate_placeholder() -> Self {
        Self {
            paper: (0i64, 0i64, 0i64),
            ink: (0i64, 0i64, 0i64),
            accent: (0i64, 0i64, 0i64),
            watermark_tint: (0i64, 0i64, 0i64),
            header: String::new(),
            frame_outer_w: 0i64,
            frame_inner_w: 0i64,
        }
    }
    pub fn new(
        paper: (i64, i64, i64),
        ink: (i64, i64, i64),
        accent: (i64, i64, i64),
        watermark_tint: (i64, i64, i64),
        header: String,
        frame_outer_w: i64,
        frame_inner_w: i64,
    ) -> Self {
        Self {
            paper,
            ink,
            accent,
            watermark_tint,
            header,
            frame_outer_w,
            frame_inner_w,
        }
    }
}

pub fn _rainbow_color(phase: f64) -> (i64, i64, i64) {
    let (mut r, mut g, mut b) = colorsys.hsv_to_rgb(__pymod_f64(phase, 1.0), 0.78, 0.88);
    ((r * 255 as i64), (g * 255 as i64), (b * 255 as i64))
}

pub const GAMING_FRAMES: i64 = 16;

pub const GAMING_FRAME_MS: i64 = 100;

pub const _GIF_COLORS: i64 = 128;

pub const _WATERMARK_SIZE: i64 = 680;

pub const _WATERMARK_OPACITY: f64 = 0.15;

pub const _FRAME_OUTER: i64 = 26;

pub const _FRAME_INNER: i64 = 46;

pub const _PUNCT: (&str, &str, &str, &str) = ("、", "。", "，", "．");

pub const _SMALL_KANA: &str = "ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮ";

pub const _KANJI_DIGITS: &str = "一二三四五六七八九";

pub fn _font_path() -> Option<String> {
    let mut path = __truediv(
        (_MIQ_ASSET_FONTS as f64),
        ("ZenOldMincho-Regular.ttf" as f64),
    );
    Some(if path.exists() {
        format!("{}", path)
    } else {
        ()
    })
}

pub fn kanji_number(number: i64) -> String {
    if number == 100 {
        return "百".to_string();
    }
    let (mut tens, mut ones) = __xlate_divmod_i64(number, 10);
    let mut out = "";
    if (tens != 0) {
        out += (if tens > 1 {
            __xlate_str_index(&_KANJI_DIGITS, tens - 1 as i64)
        } else {
            ""
        }) + "十";
    }
    if (ones != 0) {
        out += __xlate_str_index(&_KANJI_DIGITS, ones - 1 as i64);
    }
    out.to_string()
}

// UNIMPLEMENTED: function `_draw_vertical` has unannotated parameter(s): draw, font, fill (core/general/omikuji/render.py:124:0)

pub fn _split_columns(text: String, max_columns: i64) -> Vec<String> {
    text = text.replace(&" ", &"").replace(&"　", &"");
    if !(!(text).is_empty()) {
        return vec![];
    }
    let mut chunk = -(__floordiv(-((text).chars().count() as i64), max_columns));
    {
        let __start = 0;
        let __stop = ((text).chars().count() as i64);
        let __step = chunk;
        if __step == 0 {
            __xlate_raise("ValueError", "range() arg 3 must not be zero".to_string());
        }
        let mut __v = Vec::new();
        let mut __i = __start;
        while (__step > 0 && __i < __stop) || (__step < 0 && __i > __stop) {
            __v.push(__i);
            __i += __step;
        }
        __v
    }
    .iter()
    .map(|i| __xlate_slice_str(&text, Some(*i as i64), Some(*i + chunk as i64), None))
    .collect::<Vec<_>>()
}

// UNIMPLEMENTED: function `_apply_watermark` has unannotated parameter(s): img, tint_color (core/general/omikuji/render.py:151:0)

// UNIMPLEMENTED: return type of `_font_loader` cannot be determined uniquely from its return statements (core/general/omikuji/render.py:169:0)

// UNIMPLEMENTED: function `_draw_base` has unannotated parameter(s): theme (core/general/omikuji/render.py:178:0)

// UNIMPLEMENTED: function `_accent_layer` has unannotated parameter(s): theme (core/general/omikuji/render.py:218:0)

// UNIMPLEMENTED: function `_compose` has unannotated parameter(s): base, layer, accent (core/general/omikuji/render.py:262:0)

pub fn render_omikuji_png(fortune: Fortune) -> Vec<u8> {
    let mut theme = __get_or(
        &_THEMES,
        fortune.format,
        serde_json::to_value(
            &((_THEMES)
                .get("normal")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "normal")))
                .clone()),
        )
        .unwrap(),
    );
    let mut img = _compose(
        _draw_base(fortune, theme),
        _accent_layer(fortune, theme),
        theme.accent,
    );
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf, "PNG");
    buf.getvalue()
}

pub fn render_omikuji_gif(fortune: Fortune) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/omikuji/render.py:292:4)
    let mut theme = (_THEMES)
        .get("gaming")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "gaming")))
        .clone();
    let mut base = _draw_base(fortune, theme);
    let mut layer = _accent_layer(fortune, theme);
    let mut frames = (0..GAMING_FRAMES)
        .collect::<Vec<i64>>()
        .iter()
        .map(|i| {
            _compose(
                base,
                layer,
                _rainbow_color(__truediv((*i as f64), (GAMING_FRAMES as f64))),
            )
            .quantize()
        })
        .collect::<Vec<_>>();
    let mut buf = __XlateBytesIO::new(Vec::new());
    frames[0 as usize].save(buf, "GIF");
    buf.getvalue()
}

pub fn render_omikuji_image(fortune: Fortune) -> (Vec<u8>, String) {
    if fortune.format.as_str() == "gaming" {
        return (render_omikuji_gif(fortune), "omikuji.gif".to_string());
    }
    (render_omikuji_png(fortune), "omikuji.png".to_string())
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // UNIMPLEMENTED: annotated assignment `_THEMES` has an unsupported type annotation (core/general/omikuji/render.py:62:0)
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
