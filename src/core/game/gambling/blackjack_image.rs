//! ブラックジャックの盤面画像（PIL）レンダラ。
//!
//! 対局状態を「フェルト＋実物カード絵＋アバター＋合計バッジ」の1枚画像で
//! 見せるための純関数群。ゲームの判定・確率・配当は一切持たず、表示専用
//! （ロジックは core/game/gambling/gambling.py が正）。
//!
//! 情報開示規則（現行テキスト表示と厳密に一致させる）:
//! - ディーラーの伏せ札は裏面で描く。隠れている間は dealer_hand の
//!   先頭1枚しか描画に使わず、2枚目以降の値には一切触れない
//!   （画像から隠し情報が漏れないことをテストで担保する）。
//! - ディーラーの合計バッジは、伏せ札がある間は「見えている分の合計 + ?」
//!   とし、オープン後にだけ実合計を出す。
//!
//! AGO 側の作り替えポイント（競合UIの模倣にしない）:
//! - フェルトは紺→ティールのグラデーション＋金細線のテーブルアーク。
//! - カード裏面は紺地にティールのダイヤ格子＋金円に「AGO」の独自デザイン。
//! - 手札の値は gambling.py の値モデル（1〜10、A は 1）そのまま。
//!   スートは値と位置から決まる演出専用の飾りで、判定には無関係。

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

// from __future__ import annotations (compile-time only)

// import io (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/game/gambling/blackjack_image.py:25:0)

pub use crate::core::game::gambling::gambling::calc_total;

// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): _font, circle_avatar (core/game/gambling/blackjack_image.py:28:0)

pub const FILENAME: &str = "blackjack_board.png";

pub const BOARD_W: i64 = 1000;

pub const BOARD_H: i64 = 600;

pub const CARD_W: i64 = 118;

pub const CARD_H: i64 = 164;

pub const _CARD_GAP: i64 = 14;

pub fn __data__HAND_MAX_W() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| BOARD_W - 80)
}

pub const FELT_TOP: (i64, i64, i64) = (15, 23, 52);

pub const FELT_BOTTOM: (i64, i64, i64) = (7, 55, 62);

pub const FELT_ARC: (i64, i64, i64) = (52, 168, 158);

pub const GOLD: (i64, i64, i64) = (240, 200, 92);

pub const PAPER: (i64, i64, i64) = (250, 250, 247);

pub const CARD_BORDER: (i64, i64, i64) = (196, 202, 214);

pub const INK: (i64, i64, i64) = (24, 28, 40);

pub const SUIT_RED: (i64, i64, i64) = (198, 42, 60);

pub const BADGE_BG: (i64, i64, i64) = (10, 14, 28);

pub const BADGE_INK: (i64, i64, i64) = (240, 244, 252);

pub const LABEL_INK: (i64, i64, i64) = (214, 226, 238);

pub const WIN_INK: (i64, i64, i64) = (92, 224, 148);

pub const LOSE_INK: (i64, i64, i64) = (255, 110, 110);

pub const PUSH_INK: (i64, i64, i64) = (200, 208, 224);

pub const _BACK_BASE: (i64, i64, i64) = (18, 26, 58);

pub const _BACK_LINE: (i64, i64, i64) = (46, 140, 132);

pub const _SUITS: (&str, &str, &str, &str) = ("spade", "heart", "diamond", "club");

pub fn __data__RED_SUITS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        {
            let __t = (("heart".to_string(), "diamond".to_string()));
            vec![__t.0.clone(), __t.1.clone()].into_iter()
        }
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub const _OUTCOME_TEXT: &[(&str, &str)] = &[
    ("win", "勝ち"),
    ("lose", "負け"),
    ("push", "引き分け"),
    ("bust", "バースト"),
];

pub fn __data__OUTCOME_INK() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("win").to_string(),
                    serde_json::to_value(&(WIN_INK)).unwrap(),
                ),
                (
                    ("lose").to_string(),
                    serde_json::to_value(&(LOSE_INK)).unwrap(),
                ),
                (
                    ("push").to_string(),
                    serde_json::to_value(&(PUSH_INK)).unwrap(),
                ),
                (
                    ("bust").to_string(),
                    serde_json::to_value(&(LOSE_INK)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn card_rank_label(value: i64) -> String {
    value = (value as i64);
    if value == 1 {
        return "A".to_string();
    }
    format!("{}", value)
}

pub fn card_suit(value: i64, index: i64) -> String {
    _SUITS[__pymod(
        (value as i64) * 5 + (index as i64) * 3,
        ((_SUITS).len() as i64),
    ) as usize]
}

pub fn dealer_visible_total(dealer_hand: Vec<i64>) -> i64 {
    if !(!(dealer_hand).is_empty()) {
        return 0;
    }
    calc_total(
        __xlate_slice_vec(&dealer_hand, None, Some(1 as i64), None)
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
    )
}

pub fn dealer_badge_text(dealer_hand: Vec<i64>, dealer_hidden: bool) -> String {
    if dealer_hidden {
        return format!("{} + ?", dealer_visible_total(dealer_hand));
    }
    format!(
        "{}",
        calc_total(dealer_hand.iter().cloned().collect::<Vec<_>>())
    )
}

pub fn player_badge_text(player_hand: Vec<i64>) -> String {
    format!(
        "{}",
        calc_total(player_hand.iter().cloned().collect::<Vec<_>>())
    )
}

pub fn format_delta(delta: i64) -> String {
    delta = (delta as i64);
    if delta == 0 {
        return ("±0 AGO").to_string();
    }
    format!("{} AGO", __xlate_pyformat_i64(delta, "+,"))
}

// UNIMPLEMENTED: function `_draw_suit` has unannotated parameter(s): draw, color (core/game/gambling/blackjack_image.py:127:0)

// UNIMPLEMENTED: function `_draw_card_face` has unannotated parameter(s): draw (core/game/gambling/blackjack_image.py:171:0)

// UNIMPLEMENTED: function _card_back_tile: return type annotation has no Rust equivalent in v1 (core/game/gambling/blackjack_image.py:186:0)

// UNIMPLEMENTED: function `_draw_badge` has unannotated parameter(s): draw, fill, ink (core/game/gambling/blackjack_image.py:213:0)

pub fn _hand_xs(count: i64) -> Vec<i64> {
    if count <= 0 {
        return vec![];
    }
    if count == 1 {
        return vec![__floordiv(BOARD_W - CARD_W, 2)];
    }
    let mut step = CARD_W + _CARD_GAP;
    let mut total_w = CARD_W + step * (count - 1);
    if total_w > __data__HAND_MAX_W() {
        step = __floordiv(__data__HAND_MAX_W() - CARD_W, count - 1);
        total_w = CARD_W + step * (count - 1);
    }
    let mut start = __floordiv(BOARD_W - total_w, 2);
    (0..count)
        .collect::<Vec<i64>>()
        .iter()
        .map(|i| start + step * *i)
        .collect::<Vec<_>>()
}

// UNIMPLEMENTED: function _felt_background: return type annotation has no Rust equivalent in v1 (core/game/gambling/blackjack_image.py:241:0)

pub fn render_blackjack_png(
    player_hand: Vec<i64>,
    dealer_hand: Vec<i64>,
    dealer_hidden: bool,
    bet: i64,
    player_name: String,
    user_id: Option<i64>,
    avatar_bytes: Option<Vec<u8>>,
    outcome: Option<String>,
    delta: Option<i64>,
) -> Vec<u8> {
    let mut player = player_hand.iter().map(|v| (*v as i64)).collect::<Vec<_>>();
    let mut dealer = dealer_hand.iter().map(|v| (*v as i64)).collect::<Vec<_>>();
    let mut img = _felt_background();
    let mut draw = ImageDraw.Draw(img);
    let mut title_font = _font(36);
    draw.text((36, 26), "ブラックジャック");
    let mut bet_text = format!("BET {} AGO", __xlate_pyformat_i64((bet as i64), ","));
    let mut bet_font = _font(28);
    let mut bbox = draw.textbbox((0, 0), bet_text);
    let mut bw = bbox[2 as usize] - bbox[0 as usize] + 36;
    draw.rounded_rectangle((BOARD_W - 36 - bw, 24, BOARD_W - 36, 68));
    draw.text(
        (
            BOARD_W
                - 36
                - __truediv((bw as f64), 2.0)
                - __truediv((bbox[2 as usize] - bbox[0 as usize] as f64), 2.0)
                - bbox[0 as usize],
            46 - __truediv((bbox[3 as usize] - bbox[1 as usize] as f64), 2.0) - bbox[1 as usize],
        ),
        bet_text,
    );
    let mut label_font = _font(26);
    draw.text((36, 92), "ディーラー");
    _draw_badge(
        draw,
        BOARD_W - 110,
        105,
        dealer_badge_text(dealer, dealer_hidden),
        (10, 14, 28),
        (240, 244, 252),
        28,
    );
    let mut dealer_y = 128;
    if dealer_hidden {
        let mut visible = __xlate_slice_vec(&dealer, None, Some(1 as i64), None);
        let mut xs = if !(visible).is_empty() {
            _hand_xs(((visible).len() as i64) + 1)
        } else {
            _hand_xs(1)
        };
        for (i, value) in visible
            .iter()
            .cloned()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            _draw_card_face(draw, __xlate_index(&xs, i as i64), dealer_y, value, i);
        }
        let mut back = _card_back_tile();
        img.paste(
            back,
            (
                __xlate_index(&xs, ((visible).len() as i64) as i64),
                dealer_y,
            ),
        );
        draw = ImageDraw.Draw(img);
    } else {
        let mut xs = _hand_xs(((dealer).len() as i64));
        for (i, value) in dealer
            .iter()
            .cloned()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            _draw_card_face(draw, __xlate_index(&xs, i as i64), dealer_y, value, i);
        }
    }
    if _OUTCOME_TEXT.iter().any(|(__k, _)| *__k == outcome) {
        let mut text = _OUTCOME_TEXT
            .iter()
            .find(|(__k, _)| *__k == outcome)
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", outcome)));
        if delta.is_some() {
            text = format!("{}  {}", text, format_delta((delta).unwrap()));
        }
        let mut font = _font(40);
        bbox = draw.textbbox((0, 0), text);
        draw.text(
            (
                __truediv(
                    (BOARD_W - (bbox[2 as usize] - bbox[0 as usize]) as f64),
                    2.0,
                ) - bbox[0 as usize],
                316 - bbox[1 as usize],
            ),
            text,
        );
    }
    let mut player_y = 356;
    let mut xs = _hand_xs(((player).len() as i64));
    for (i, value) in player
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        _draw_card_face(draw, __xlate_index(&xs, i as i64), player_y, value, i);
    }
    let mut avatar = circle_avatar(
        user_id,
        {
            let __v = (player_name).clone();
            if !__v.is_empty() {
                __v
            } else {
                "あなた".to_string()
            }
        },
        avatar_bytes,
        52,
    );
    img.paste(avatar, (36, BOARD_H - 66), avatar);
    draw = ImageDraw.Draw(img);
    let mut name_font = _font(26);
    let mut name = format!("{}", {
        let __v = (player_name).clone();
        if !__v.is_empty() {
            __v
        } else {
            "あなた".to_string()
        }
    });
    bbox = draw.textbbox((0, 0), name);
    if bbox[2 as usize] - bbox[0 as usize] > 380 {
        while __truthy(
            &({
                let __v = (name).clone();
                if !__v.is_empty() {
                    serde_json::to_value(&(bbox[2 as usize] - bbox[0 as usize] > 380)).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            name = __xlate_slice_str(&name, None, Some(-1 as i64), None);
            bbox = draw.textbbox((0, 0), format!("{}{}", name, "…"));
        }
        name = format!("{}{}", name, "…");
    }
    draw.text((102, BOARD_H - 62), name);
    _draw_badge(
        draw,
        BOARD_W - 110,
        BOARD_H - 40,
        player_badge_text(player),
        (10, 14, 28),
        (240, 244, 252),
        28,
    );
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf);
    buf.getvalue()
}

fn main() {}
