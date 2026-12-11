//! Welcome and goodbye messages (ProBot-style join/leave notices).

use std::path::PathBuf;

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
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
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
        if lvl >= self.eff_level() {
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

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// import pathlib (mapped)

pub use crate::core::paths::repo_root as _shared_repo_root;

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/welcome.py:11:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): format_template, get_settings, update_settings (core/support/server_assist/features/welcome.py:13:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/welcome.py:14:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/welcome.py:15:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.welcome"))
}

pub const KEY: &str = "welcome";

pub const MAX_MESSAGE: i64 = 1500;

pub const DEFAULT_WELCOME: &str = "**{user}** さん、{server} へようこそ！";

pub const DEFAULT_GOODBYE: &str = "**{name}** さんが退出しました。";

pub const PLACEHOLDERS: &str = "{user} / {name} / {server} / {count} / {id}";

pub const DEFAULT_CARD_THEME: &str = "white";

pub const _CARD_SS: i64 = 2;

pub fn _repo_root() -> PathBuf {
    _shared_repo_root()
}

pub fn __data__FONT_CANDIDATES() -> &'static (String, String, String, String, String, String, String)
{
    static DATA: std::sync::OnceLock<(String, String, String, String, String, String, String)> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            format!(
                "{}",
                __truediv(
                    (__truediv(
                        (__truediv((_REPO_ROOT as f64), ("assets" as f64)) as f64),
                        ("fonts" as f64)
                    ) as f64),
                    ("MPLUSRounded1c-Regular.ttf" as f64)
                )
            ),
            format!(
                "{}",
                __truediv(
                    (__truediv(
                        (__truediv((_REPO_ROOT as f64), ("assets" as f64)) as f64),
                        ("fonts" as f64)
                    ) as f64),
                    ("HachiMaruPop-Regular.ttf" as f64)
                )
            ),
            format!("{}", __truediv((_REPO_ROOT as f64), ("font.ttf" as f64))),
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc".to_string(),
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".to_string(),
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf".to_string(),
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".to_string(),
        )
    })
}

pub const _JP_PROBE: &str = "あア漢字かなカナ、。ーへようこそメンバー人！・";

pub fn _font_covers_japanese(path: String) -> bool {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<bool> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                // UNIMPLEMENTED: import `fontTools.ttLib` has no Rust mapping (core/support/server_assist/features/welcome.py:80:8)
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
                            || -> Option<bool> {
                                return Some(true);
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
        let mut __try_ret_5: Option<bool> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (cmap) escape into enclosing scope (core/support/server_assist/features/welcome.py:84:8)
                return Some(
                    _JP_PROBE
                        .chars()
                        .map(|__c| __c.to_string())
                        .all(|ch| cmap.contains(&__xlate_ord(&*ch))),
                );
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
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<bool> {
                                return Some(false);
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

pub fn _pick_card_font_path() -> Option<String> {
    if _CARD_FONT_PATH != false {
        return Some(_CARD_FONT_PATH);
    }
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/support/server_assist/features/welcome.py:107:4)
    let mut chosen: Option<String> = None;
    let mut fallback: Option<String> = None;
    for path in __data__FONT_CANDIDATES().into_iter() {
        if !(path) || !(std::path::PathBuf::from(path).is_file()) {
            continue;
        }
        // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/support/server_assist/features/welcome.py:114:8)
        if fallback.is_none() {
            fallback = path;
        }
        if _font_covers_japanese(path) {
            chosen = path;
            break;
        }
    }
    if chosen.is_none() {
        chosen = fallback;
        if chosen.is_some() {
            __data_logger().warning(&format!(
                "ウェルカムカード: 日本語を描けるフォントが見つかりませんでした ({} を使用)",
                chosen
            ));
        }
    }
    let mut _CARD_FONT_PATH = chosen;
    chosen
}

// UNIMPLEMENTED: return type of `_card_font` cannot be determined uniquely from its return statements (core/support/server_assist/features/welcome.py:134:0)

pub fn _card_safe_name(name: String) -> String {
    let mut out = vec![];
    for ch in format!("{}", {
        let __v = (name).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    })
    .chars()
    .map(|__c| __c.to_string())
    {
        let mut o = __xlate_ord(&ch);
        if o >= 126976
            || {
                let __cmp_8 = o;
                (8592 <= __cmp_8) && (__cmp_8 <= 11263)
            }
            || (8205, 65039, 65038).contains(&o)
            || o < 32
        {
            continue;
        }
        out.push(ch);
    }
    {
        let __v = (out.join("").trim().to_string()).clone();
        if !__v.is_empty() {
            __v
        } else {
            "メンバー"
        }
    }
}

pub fn render_welcome_card(
    avatar_bytes: Option<Vec<u8>>,
    name: String,
    guild_name: String,
    member_count: Option<i64>,
    theme: String,
) -> Vec<u8> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/support/server_assist/features/welcome.py:171:4)
    let mut palette = CARD_THEMES.get(theme) || CARD_THEMES[DEFAULT_CARD_THEME];
    let mut S = _CARD_SS;
    let (mut W, mut H) = (CARD_W * S, CARD_H * S);
    fn px(v: f64) -> i64 {
        (__xlate_round_f64(v * (S as f64), None) as i64 as i64)
    }
    let mut bg = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut ink = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut mute = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut accent = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut ring = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut line = (
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        255,
    );
    let mut img = Image.new("RGBA", (W, H), (0, 0, 0, 0));
    let mut d = ImageDraw.Draw(img);
    d.rounded_rectangle(vec![0, 0, W - 1, H - 1]);
    let mut D = px(196.0);
    let (mut ax, mut ay) = (px(56.0), __floordiv(H - D, 2));
    let mut ring_w = px(4.0);
    let mut R = __floordiv(D, 2) + px(8.0) + ring_w;
    let (mut acx, mut acy) = (ax + __floordiv(D, 2), ay + __floordiv(D, 2));
    d.ellipse(vec![acx - R, acy - R, acx + R, acy + R]);
    let mut avatar = ();
    if (avatar_bytes).is_some() {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_10: Option<Vec<u8>> = None;
            let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_9 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
                    avatar = Image
                        .open(io.BytesIO(avatar_bytes))
                        .convert("RGBA")
                        .resize((D, D), Image.LANCZOS);
                    None
                }));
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
                            let __h_res_12 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
                                    __data_logger().debug(&format!(
                                        "{}",
                                        "ウェルカムカード: アバターの取得に失敗しました"
                                    ));
                                    avatar = ();
                                    None
                                }),
                            );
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
    }
    if avatar.is_none() {
        avatar = Image.new("RGBA", (D, D), (235, 238, 245, 255));
        let mut ad = ImageDraw.Draw(avatar);
        ad.ellipse(vec![
            (D as f64) * 0.34,
            (D as f64) * 0.2,
            (D as f64) * 0.66,
            (D as f64) * 0.52,
        ]);
        ad.ellipse(vec![
            (D as f64) * 0.18,
            (D as f64) * 0.58,
            (D as f64) * 0.82,
            (D as f64) * 1.15,
        ]);
    }
    let mut amask = Image.new("L", (D, D), 0);
    ImageDraw.Draw(amask).ellipse(vec![0, 0, D - 1, D - 1]);
    img.paste(avatar, (ax, ay), amask);
    let mut TX = ax + D + px(52.0);
    let mut right = W - px(56.0);
    let mut shown = _card_safe_name(name);
    let mut guild_shown = _card_safe_name(guild_name);
    let mut head_font = _card_font(px(54.0));
    let mut head = "WELCOME";
    while head_font.size > px(28.0) && d.textlength(head) > (right - TX) * 0.62 {
        head_font = _card_font(head_font.size - px(2.0));
    }
    d.text((TX, px(72.0)), head);
    let mut name_font = _card_font(px(64.0));
    while name_font.size > px(30.0) && d.textlength(shown) > right - TX {
        name_font = _card_font(name_font.size - px(2.0));
    }
    d.text((TX, px(148.0)), shown);
    let mut sub = format!("{} へようこそ！", guild_shown);
    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") && member_count >= 0
    {
        sub.push_str(&format!(" • メンバー {}人", member_count));
    }
    let mut sub_font = _card_font(px(30.0));
    while sub_font.size > px(20.0) && d.textlength(sub) > right - TX {
        sub_font = _card_font(sub_font.size - px(2.0));
    }
    d.text((TX, px(248.0)), sub);
    let mut out = img.resize((CARD_W, CARD_H), Image.LANCZOS);
    let mut buf = __XlateBytesIO::new(Vec::new());
    out.save(buf);
    buf.getvalue()
}

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/welcome.py:245:0)

// UNIMPLEMENTED: function `_member_name` has unannotated parameter(s): member (core/support/server_assist/features/welcome.py:260:0)

// UNIMPLEMENTED: function `_avatar_url` has unannotated parameter(s): member (core/support/server_assist/features/welcome.py:264:0)

// UNIMPLEMENTED: function `build_embed` has unannotated parameter(s): member, guild (core/support/server_assist/features/welcome.py:269:0)

// UNIMPLEMENTED: class WelcomeMessageButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/welcome.py:290:0)

// UNIMPLEMENTED: class WelcomeTestButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/welcome.py:308:0)

// UNIMPLEMENTED: class WelcomeImageThemeButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/welcome.py:334:0)

// UNIMPLEMENTED: class WelcomeMessageModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/welcome.py:352:0)

// UNIMPLEMENTED: class WelcomeSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/welcome.py:382:0)

// UNIMPLEMENTED: function `_welcome_image_file` has unannotated parameter(s): member, guild, settings_value (core/support/server_assist/features/welcome.py:428:0)

// UNIMPLEMENTED: function `_send` has unannotated parameter(s): guild, member, settings_value (core/support/server_assist/features/welcome.py:452:0)

// UNIMPLEMENTED: function `on_member_join` has unannotated parameter(s): cog, member (core/support/server_assist/features/welcome.py:503:0)

// UNIMPLEMENTED: function `on_member_remove` has unannotated parameter(s): cog, member (core/support/server_assist/features/welcome.py:512:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/welcome.py:521:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FEATURE = Feature::new(
            KEY,
            "参加・退出メッセージ",
            "メンバーの参加・退出を、選んだチャンネルへお知らせします。",
            10,
            "core.support.server_assist.features.welcome".to_string(),
        );
        // UNIMPLEMENTED: annotated assignment `CARD_THEMES` has an unsupported type annotation (core/support/server_assist/features/welcome.py:36:0)
        let (mut CARD_W, mut CARD_H) = (1000, 360);
        let mut _REPO_ROOT = _repo_root();
        // UNIMPLEMENTED: annotated assignment `_CARD_FONT_PATH` has an unsupported type annotation (core/support/server_assist/features/welcome.py:95:0)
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
