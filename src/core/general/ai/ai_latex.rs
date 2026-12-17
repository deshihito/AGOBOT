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

fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer division or modulo by zero".to_string());
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) { q - 1 } else { q }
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
    std::panic::panic_any(__XlateExc { kind: kind.to_string(), msg })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => Some("UnicodeError"),
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded" | "LoginFailure" | "ConnectionClosed" | "PrivilegedIntentsRequired" | "InvalidData" => Some("ClientException"),
        "ExtensionFailed" | "ExtensionNotFound" | "NoEntryPointError" | "ExtensionAlreadyLoaded" | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => Some("ClientError"),
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError" | "ConnectionAbortedError" | "ConnectionRefusedError" | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning"
        | "Error" => Some("Exception"),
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
        let target_norm = if target == "IOError" || target == "EnvironmentError" { "OSError" } else { target };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" { "OSError" } else { cur };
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
async fn __xlate_catch_future<T, F: std::future::Future<Output = T>>(__f: F) -> Result<T, Box<dyn std::any::Any + Send>> {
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
fn __xlate_slice_indices(__len: i64, __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 { __xlate_raise("ValueError", "slice step cannot be zero".to_string()); }
    let (__lower, __upper) = if __step > 0 { (0i64, __len) } else { (-1i64, __len - 1) };
    let mut __start = match __lo { None => if __step > 0 { __lower } else { __upper }, Some(mut __v) => { if __v < 0 { __v += __len; if __v < __lower { __v = __lower; } } else if __v > __upper { __v = __upper; } __v } };
    let __stop = match __hi { None => if __step > 0 { __upper } else { __lower }, Some(mut __v) => { if __v < 0 { __v += __len; if __v < __lower { __v = __lower; } } else if __v > __upper { __v = __upper; } __v } };
    let mut __out = Vec::new();
    if __step > 0 { while __start < __stop { __out.push(__start as usize); __start += __step; } } else { while __start > __stop { __out.push(__start as usize); __start += __step; } }
    __out
}
fn __xlate_slice_vec<T: Clone>(__xs: &[T], __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step).into_iter().map(|__i| __xs[__i].clone()).collect()
}
fn __xlate_slice_str(__s: impl AsRef<str>, __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step).into_iter().map(|__i| __chars[__i]).collect()
}
#[derive(Clone, Debug)]
struct __XlateLogger { name: String }
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> = std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> = std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures().lock().unwrap().push(__XlateLogCapture { target: __target, level: __level, records: Vec::new() });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures().lock().unwrap().pop().map(|__c| __c.records).unwrap_or_default()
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
    fn new(name: impl AsRef<str>) -> Self { Self { name: name.as_ref().to_string() } }
    fn set_level(&self, level: i64) { __xlate_logger_levels().lock().unwrap().insert(self.name.clone(), level); }
    fn eff_level(&self) -> i64 { *__xlate_logger_levels().lock().unwrap().get(&self.name).unwrap_or(&30) }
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
                        __cap.records.push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() { eprintln!("{}", msg.as_ref()); }
    }
    fn debug(&self, msg: impl AsRef<str>) { self.emit(10, msg); }
    fn info(&self, msg: impl AsRef<str>) { self.emit(20, msg); }
    fn warning(&self, msg: impl AsRef<str>) { self.emit(30, msg); }
    fn error(&self, msg: impl AsRef<str>) { self.emit(40, msg); }
    fn critical(&self, msg: impl AsRef<str>) { self.emit(50, msg); }
    fn exception(&self, msg: impl AsRef<str>) { self.emit(40, msg); }
}
#[derive(Clone, Debug, Default)]
struct __XlateStringIO { buf: Vec<char>, pos: usize }
impl __XlateStringIO {
    fn new(init: impl AsRef<str>) -> Self { Self { buf: init.as_ref().chars().collect(), pos: 0 } }
    fn write(&mut self, s: impl AsRef<str>) -> i64 {
        let chars: Vec<char> = s.as_ref().chars().collect();
        if chars.is_empty() { return 0; }
        if self.pos > self.buf.len() { self.buf.resize(self.pos, '\0'); }
        for ch in &chars {
            if self.pos < self.buf.len() { self.buf[self.pos] = *ch; } else { self.buf.push(*ch); }
            self.pos += 1;
        }
        chars.len() as i64
    }
    fn getvalue(&self) -> String { self.buf.iter().collect() }
    fn read(&mut self) -> String {
        if self.pos >= self.buf.len() { return String::new(); }
        let out: String = self.buf[self.pos..].iter().collect();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> String {
        if n < 0 { return self.read(); }
        if n == 0 || self.pos >= self.buf.len() { return String::new(); }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out: String = self.buf[self.pos..end].iter().collect();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 { __xlate_raise("ValueError", "negative seek position".to_string()); }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 { self.pos as i64 }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => { if sz < 0 { __xlate_raise("ValueError", "negative size value".to_string()); } sz as usize }
            None => self.pos,
        };
        if target < self.buf.len() { self.buf.truncate(target); }
        target as i64
    }
}
#[derive(Clone, Debug, Default)]
struct __XlateBytesIO { buf: Vec<u8>, pos: usize }
impl __XlateBytesIO {
    fn new(init: Vec<u8>) -> Self { Self { buf: init, pos: 0 } }
    fn write(&mut self, b: &[u8]) -> i64 {
        if b.is_empty() { return 0; }
        if self.pos > self.buf.len() { self.buf.resize(self.pos, 0u8); }
        for &byte in b {
            if self.pos < self.buf.len() { self.buf[self.pos] = byte; } else { self.buf.push(byte); }
            self.pos += 1;
        }
        b.len() as i64
    }
    fn getvalue(&self) -> Vec<u8> { self.buf.clone() }
    fn read(&mut self) -> Vec<u8> {
        if self.pos >= self.buf.len() { return Vec::new(); }
        let out = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> Vec<u8> {
        if n < 0 { return self.read(); }
        if n == 0 || self.pos >= self.buf.len() { return Vec::new(); }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out = self.buf[self.pos..end].to_vec();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 { __xlate_raise("ValueError", "negative seek position".to_string()); }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 { self.pos as i64 }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => { if sz < 0 { __xlate_raise("ValueError", "negative size value".to_string()); } sz as usize }
            None => self.pos,
        };
        if target < self.buf.len() { self.buf.truncate(target); }
        target as i64
    }
}
struct __XlateLock { state: std::sync::Mutex<bool>, cv: std::sync::Condvar }
impl __XlateLock {
    fn new() -> std::sync::Arc<Self> { std::sync::Arc::new(Self { state: std::sync::Mutex::new(false), cv: std::sync::Condvar::new() }) }
    fn acquire(&self) -> bool { let mut g = self.state.lock().unwrap(); while *g { g = self.cv.wait(g).unwrap(); } *g = true; true }
    fn release(&self) { let mut g = self.state.lock().unwrap(); if !*g { __xlate_raise("RuntimeError", "release unlocked lock".to_string()); } *g = false; self.cv.notify_one(); }
    fn locked(&self) -> bool { *self.state.lock().unwrap() }
}
struct __XlateRLock { state: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>, cv: std::sync::Condvar }
impl __XlateRLock {
    fn new() -> std::sync::Arc<Self> { std::sync::Arc::new(Self { state: std::sync::Mutex::new((None, 0)), cv: std::sync::Condvar::new() }) }
    fn acquire(&self) -> bool { let me = std::thread::current().id(); let mut g = self.state.lock().unwrap(); loop { match g.0 { None => { *g = (Some(me), 1); return true; } Some(owner) if owner == me => { g.1 += 1; return true; } _ => { g = self.cv.wait(g).unwrap(); } } } }
    fn release(&self) { let me = std::thread::current().id(); let mut g = self.state.lock().unwrap(); if g.0 != Some(me) { __xlate_raise("RuntimeError", "cannot release un-acquired lock".to_string()); } g.1 -= 1; if g.1 == 0 { g.0 = None; self.cv.notify_one(); } }
    fn locked(&self) -> bool { self.state.lock().unwrap().0.is_some() }
    fn _is_owned(&self) -> bool { self.state.lock().unwrap().0 == Some(std::thread::current().id()) }
}
struct __XlateLockGuard { lock: std::sync::Arc<__XlateLock> }
impl Drop for __XlateLockGuard { fn drop(&mut self) { self.lock.release(); } }
struct __XlateRLockGuard { lock: std::sync::Arc<__XlateRLock> }
impl Drop for __XlateRLockGuard { fn drop(&mut self) { self.lock.release(); } }
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    named: std::collections::HashMap<String, String>,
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
    fn group_name(&self, __name: &str) -> Option<String> {
        self.named.get(__name).cloned()
    }
    fn groupdict(&self) -> std::collections::HashMap<String, String> {
        self.named.clone()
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
            re: regex::Regex::new(&__translated)
                .unwrap_or_else(|__e| panic!("re.error: {}", __e)),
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
        Some(self.__build_match(__text, &__caps))
    }
    fn __build_match(&self, __text: &str, __caps: &regex::Captures) -> __XlateMatch {
        let __whole = __caps.get(0).unwrap();
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        let mut __named = std::collections::HashMap::new();
        for __opt_name in self.re.capture_names() {
            if let Some(__name) = __opt_name {
                if let Some(__m) = __caps.name(__name) {
                    __named.insert(__name.to_string(), __m.as_str().to_string());
                }
            }
        }
        __XlateMatch {
            groups: __groups,
            named: __named,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        }
    }
    fn finditer(&self, __text: &str) -> Vec<__XlateMatch> {
        self.re
            .captures_iter(__text)
            .map(|__c| self.__build_match(__text, &__c))
            .collect()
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
        self.re.replace_all(__text, __translated.as_str()).into_owned()
    }
    fn sub_n(&self, __repl: &str, __text: &str, __count: i64) -> String {
        if __count <= 0 {
            return self.sub(__repl, __text);
        }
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
        self.re.replacen(__text, __count as usize, __translated.as_str()).into_owned()
    }
    fn sub_fn<F: FnMut(&__XlateMatch) -> String>(&self, mut __f: F, __text: &str) -> String {
        self.re
            .replace_all(__text, |__caps: &regex::Captures| {
                let __m = self.__build_match(__text, __caps);
                __f(&__m)
            })
            .into_owned()
    }
    fn sub_fn_n<F: FnMut(&__XlateMatch) -> String>(&self, mut __f: F, __text: &str, __count: i64) -> String {
        if __count <= 0 {
            return self.sub_fn(__f, __text);
        }
        self.re
            .replacen(__text, __count as usize, |__caps: &regex::Captures| {
                let __m = self.__build_match(__text, __caps);
                __f(&__m)
            })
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
    pub fn new(message: String) -> Self { Self { message } }
    pub fn __xlate_placeholder() -> Self { Self { message: String::new() } }
}
impl std::fmt::Display for LatexRenderError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self.message) }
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
        write!(__f, "marker='{}'", self.marker.replace('\\', "\\\\").replace('\'', "\\'"))?;
        write!(__f, ", ")?;
        write!(__f, "filename='{}'", self.filename.replace('\\', "\\\\").replace('\'', "\\'"))?;
        write!(__f, ", ")?;
        write!(__f, "data={:?}", self.data)?;
        write!(__f, ", ")?;
        write!(__f, "alt='{}'", self.alt.replace('\\', "\\\\").replace('\'', "\\'"))?;
        write!(__f, ")")
    }
}
impl MathImage {
    pub fn __xlate_placeholder() -> Self { Self { number: 0i64, marker: String::new(), filename: String::new(), data: Vec::new(), alt: String::new() } }
    pub fn new(number: i64, marker: String, filename: String, data: Vec<u8>, alt: String) -> Self {
        Self { number, marker, filename, data, alt }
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
        write!(__f, "text='{}'", self.text.replace('\\', "\\\\").replace('\'', "\\'"))?;
        write!(__f, ", ")?;
        write!(__f, "images={:?}", self.images)?;
        write!(__f, ")")
    }
}
impl LatexResult {
    pub fn __xlate_placeholder() -> Self { Self { text: String::new(), images: Vec::new() } }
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
        write!(__f, "src='{}'", self.src.replace('\\', "\\\\").replace('\'', "\\'"))?;
        write!(__f, ", ")?;
        write!(__f, "display={}", if self.display { "True" } else { "False" })?;
        write!(__f, ", ")?;
        write!(__f, "text='{}'", self.text.replace('\\', "\\\\").replace('\'', "\\'"))?;
        write!(__f, ")")
    }
}
impl _Formula {
    pub fn __xlate_placeholder() -> Self { Self { src: String::new(), display: false, text: String::new() } }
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
    if (__data__WIDE_CHAR_RE().search(&s)).as_ref().is_some_and(|__x| true) {
        __xlate_raise("LatexRenderError|Exception|Exception", format!("{}", "日本語など描画できない文字を含む"));
    }
    if ((s).chars().count() as i64) > MAX_FORMULA_CHARS {
        __xlate_raise("LatexRenderError|Exception|Exception", format!("{}", "式が長すぎる"));
    }
    for (pattern, repl) in __data__PREPARE_SUBS().iter().cloned() {
        s = pattern.sub(&repl, &s);
    }
    s = __data__TEXT_RE().sub_fn(|m: &__XlateMatch| format!("{}{}", format!("{}{}", "\\text{", m.group(1).replace(" ", "\\ ")), "}"), &s);
    s = __XlatePattern::new(&"\\\\begin\\{(?:align|aligned|gather|equation|eqnarray)\\*?\\}|\\\\end\\{(?:align|aligned|gather|equation|eqnarray)\\*?\\}").sub(&"", &s);
    s = s.replace("&", " ");
    let mut rows = __data__ROW_SPLIT_RE().split(&s).iter().map(|r| (*r).trim().to_string()).collect::<Vec<_>>();
    rows = rows.iter().filter(|r| !((**r)).is_empty()).map(|r| ((*r)).clone()).collect::<Vec<_>>();
    if !(!(rows).is_empty()) {
        __xlate_raise("LatexRenderError|Exception|Exception", format!("{}", "空の式"));
    }
    if ((rows).len() as i64) > MAX_FORMULA_ROWS {
        __xlate_raise("LatexRenderError|Exception|Exception", format!("{}", "行数が多すぎる"));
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
        let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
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
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
                            let exc: String = __exc.msg.clone();
                            __xlate_raise("LatexRenderError|Exception|Exception", format!("{}", "matplotlibが未インストール"));
                            None
                        }));
                        match __h_res_3 {
                            Ok(__hr) => { __try_ret_1 = __hr; }
                            Err(__hp) => { __try_pend_2 = Some(__hp); }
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
        let __try_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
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
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
                            __xlate_raise(&__exc.kind, __exc.msg.clone());
                            None
                        }));
                        match __h_res_7 {
                            Ok(__hr) => { __try_ret_5 = __hr; }
                            Err(__hp) => { __try_pend_6 = Some(__hp); }
                        }
                    } else if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
                            let exc: String = __exc.msg.clone();
                            __xlate_raise("LatexRenderError|Exception|Exception", format!("{}", format!("mathtextで描画できない: {}", exc)));
                            None
                        }));
                        match __h_res_8 {
                            Ok(__hr) => { __try_ret_5 = __hr; }
                            Err(__hp) => { __try_pend_6 = Some(__hp); }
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

pub const _GREEK: &[(&str, &str)] = &[("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ϵ"), ("varepsilon", "ε"), ("zeta", "ζ"), ("eta", "η"), ("theta", "θ"), ("vartheta", "ϑ"), ("iota", "ι"), ("kappa", "κ"), ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"), ("pi", "π"), ("varpi", "ϖ"), ("rho", "ρ"), ("varrho", "ϱ"), ("sigma", "σ"), ("varsigma", "ς"), ("tau", "τ"), ("upsilon", "υ"), ("phi", "ϕ"), ("varphi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"), ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"), ("Xi", "Ξ"), ("Pi", "Π"), ("Sigma", "Σ"), ("Upsilon", "Υ"), ("Phi", "Φ"), ("Psi", "Ψ"), ("Omega", "Ω")];

pub const _SYMBOLS: &[(&str, &str)] = &[("times", "×"), ("cdot", "·"), ("div", "÷"), ("pm", "±"), ("mp", "∓"), ("leq", "≤"), ("le", "≤"), ("leqslant", "≤"), ("geq", "≥"), ("ge", "≥"), ("geqslant", "≥"), ("neq", "≠"), ("ne", "≠"), ("approx", "≈"), ("equiv", "≡"), ("sim", "∼"), ("simeq", "≃"), ("propto", "∝"), ("infty", "∞"), ("partial", "∂"), ("nabla", "∇"), ("in", "∈"), ("notin", "∉"), ("ni", "∋"), ("subset", "⊂"), ("subseteq", "⊆"), ("supset", "⊃"), ("supseteq", "⊇"), ("cup", "∪"), ("cap", "∩"), ("emptyset", "∅"), ("varnothing", "∅"), ("setminus", "∖"), ("forall", "∀"), ("exists", "∃"), ("neg", "¬"), ("lnot", "¬"), ("wedge", "∧"), ("land", "∧"), ("vee", "∨"), ("lor", "∨"), ("to", "→"), ("rightarrow", "→"), ("leftarrow", "←"), ("leftrightarrow", "↔"), ("Rightarrow", "⇒"), ("Leftarrow", "⇐"), ("Leftrightarrow", "⇔"), ("implies", "⇒"), ("iff", "⇔"), ("mapsto", "↦"), ("uparrow", "↑"), ("downarrow", "↓"), ("sum", "∑"), ("prod", "∏"), ("int", "∫"), ("oint", "∮"), ("ldots", "…"), ("dots", "…"), ("cdots", "⋯"), ("circ", "∘"), ("degree", "°"), ("angle", "∠"), ("perp", "⊥"), ("parallel", "∥"), ("hbar", "ℏ"), ("ell", "ℓ"), ("Re", "ℜ"), ("Im", "ℑ"), ("aleph", "ℵ"), ("therefore", "∴"), ("because", "∵"), ("ll", "≪"), ("gg", "≫"), ("star", "⋆"), ("ast", "∗"), ("dagger", "†"), ("prime", "′"), ("langle", "⟨"), ("rangle", "⟩"), ("lfloor", "⌊"), ("rfloor", "⌋"), ("lceil", "⌈"), ("rceil", "⌉"), ("mid", "∣"), ("oplus", "⊕"), ("otimes", "⊗"), ("triangle", "△"), ("square", "□"), ("quad", " "), ("qquad", "  "), ("lbrace", "{"), ("rbrace", "}"), ("vert", "|"), ("lvert", "|"), ("rvert", "|"), ("Vert", "‖")];

pub fn __data__FUNCS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::collections::HashSet::from(["sin".to_string(), "cos".to_string(), "tan".to_string(), "cot".to_string(), "sec".to_string(), "csc".to_string(), "arcsin".to_string(), "arccos".to_string(), "arctan".to_string(), "sinh".to_string(), "cosh".to_string(), "tanh".to_string(), "log".to_string(), "ln".to_string(), "lg".to_string(), "exp".to_string(), "lim".to_string(), "limsup".to_string(), "liminf".to_string(), "max".to_string(), "min".to_string(), "sup".to_string(), "inf".to_string(), "det".to_string(), "gcd".to_string(), "arg".to_string(), "deg".to_string(), "dim".to_string(), "ker".to_string(), "Pr".to_string(), "mod".to_string()]))
}

pub const _BLACKBOARD: &[(&str, &str)] = &[("R", "ℝ"), ("N", "ℕ"), ("Z", "ℤ"), ("Q", "ℚ"), ("C", "ℂ"), ("P", "ℙ"), ("H", "ℍ")];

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
    if (__XlatePattern::new(&"[\\w.·]+").fullmatch(&text)).as_ref().is_some_and(|__x| true) { text } else { format!("({})", text) }
}

pub fn _script(kind: String, mut body: String) -> String {
    body = body.trim().to_string();
    if (body.starts_with(&"{") && body.ends_with(&"}")) {
        body = __xlate_slice_str(&body, Some(1 as i64), Some(-1 as i64), None);
    }
    let mut table = if kind.as_str() == "^" { _SUP } else { _SUB };
    if (!(body).is_empty() && body.chars().map(|__c| __c.to_string()).all(|ch| table.contains_key((ch).as_str()))) {
        return (body.chars().map(|__c| __c.to_string()).map(|ch| (table).get((ch).as_str()).unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ch))).clone())).collect::<Vec<_>>().join("");
    }
    if ((body).chars().count() as i64) == 1 { format!("{}{}", kind, body) } else { format!("{}({})", kind, body) }
}

pub fn _command(r#match: __XlateMatch) -> String {
    let mut name = r#match.group(1);
    if _GREEK.iter().any(|(__k, _)| *__k == name.as_str()) {
        return _GREEK.iter().find(|(__k, _)| *__k == name).map(|(_, __v)| *__v).unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", name))).to_string();
    }
    if _SYMBOLS.iter().any(|(__k, _)| *__k == name.as_str()) {
        return _SYMBOLS.iter().find(|(__k, _)| *__k == name).map(|(_, __v)| *__v).unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", name))).to_string();
    }
    if __data__FUNCS().contains((name).as_str()) {
        return name;
    }
    if std::collections::HashSet::from([",".to_string(), ";".to_string(), ":".to_string(), "!".to_string(), " ".to_string()]).contains((name).as_str()) {
        return (if name.as_str() != "!" { (" ").to_string() } else { "".to_string() }).to_string();
    }
    if name.as_str() == "|" {
        return "‖".to_string();
    }
    r#match.group(0)
}

pub fn to_unicode(src: String) -> Option<String> {
    let mut s = src.trim().to_string();
    s = s.replace("\\{", "\0L").replace("\\}", "\0R").replace("\\$", "$").replace("\\%", "%").replace("\\&", "&");
    s = __XlatePattern::new(&"\\\\(?:left|right)\\s*\\.").sub(&"", &s);
    s = __XlatePattern::new(&"\\\\(?:left|right|big|Big|bigg|Bigg|displaystyle|textstyle)[lrm]?(?![a-zA-Z])").sub(&"", &s);
    s = __data__BB_RE().sub_fn(|m: &__XlateMatch| (m.group(1).chars().map(|__c| __c.to_string()).map(|c| _BLACKBOARD.iter().find(|(__k, _)| *__k == c.as_str()).map(|(_, __v)| *__v).unwrap_or(c))).collect::<Vec<_>>().join(""), &s);
    for _ in 0..6 {
        let mut before = s;
        s = __data__WRAP_RE().sub(&"\\1", &s);
        s = __data__SQRT_RE().sub_fn(|m: &__XlateMatch| format!("{}{}", "√", _paren(m.group(1))), &s);
        s = __data__FRAC_RE().sub_fn(|m: &__XlateMatch| format!("{}/{}", _paren(m.group(1)), _paren(m.group(2))), &s);
        if s == before {
            break;
        }
    }
    s = __data__CMD_RE().sub_fn(|__m: &__XlateMatch| _command(__m.clone()), &s);
    s = __data__SCRIPT_RE().sub_fn(|m: &__XlateMatch| _script(m.group(1), m.group(2)), &s);
    s = s.replace("{", "").replace("}", "");
    s = s.replace("\0L", "{").replace("\0R", "}");
    if s.contains("\\") {
        return { None };
    }
    s = __XlatePattern::new(&"[ \\t]{2,}").sub(&" ", &s).trim().to_string();
    if !(s).is_empty() { Some(__XlatePattern::new(&"([*_~|`])").sub(&"\\\\\\1", &s)) } else { { let _ = (()); None } }
}

pub async fn process(answer: String) -> LatexResult {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_10: Option<LatexResult> = None;
        let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_9 = __xlate_catch_future((async || -> Option<LatexResult> {
            return Some((_process(answer)).await);
            None
        })()).await;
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
                        let __h_res_12 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<LatexResult> {
                            __data_logger().exception(&format!("{}", "LaTeX変換に失敗しました"));
                            return Some(LatexResult::new(answer, Vec::new()));
                            None
                        }));
                        match __h_res_12 {
                            Ok(__hr) => { __try_ret_10 = __hr; }
                            Err(__hp) => { __try_pend_11 = Some(__hp); }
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
    if (!answer.contains("$") && !answer.contains("\\[") && !answer.contains("\\(") && !answer.contains("\\begin")) {
        return LatexResult::new(answer, Vec::new());
    }
    // UNIMPLEMENTED: annotated assignment `parts` has an unsupported type annotation (core/general/ai/ai_latex.py:290:4)
    for segment in __data__CODE_RE().split(&answer).iter().cloned() {
        if !(!(segment).is_empty()) {
            continue;
        }
        if (__data__CODE_RE().fullmatch(&segment)).as_ref().is_some_and(|__x| true) {
            parts.push(segment.clone());
            continue;
        }
        let mut pos = 0;
        for m in __data__MATH_RE().finditer(&segment).iter().cloned() {
            if m.start() > pos {
                parts.push(__xlate_slice_str(&segment, Some(pos as i64), Some(m.start() as i64), None));
            }
            let mut body = { let __v = (m.group_name("d1")).clone(); if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) { __v.unwrap() } else { { let __v = (m.group_name("d2")).clone(); if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) { __v.unwrap() } else { { let __v = (m.group_name("d3")).clone(); if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) { __v.unwrap() } else { { let __v = (m.group_name("i1")).clone(); if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) { __v.unwrap() } else { { let __v = (m.group_name("i2")).clone(); if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) { __v.unwrap() } else { "".to_string() } } } } } } } } } };
            let mut display = ((m.group_name("d1")).as_ref().is_some_and(|__x| !__x.is_empty()) || (m.group_name("d2")).as_ref().is_some_and(|__x| !__x.is_empty()) || (m.group_name("d3")).as_ref().is_some_and(|__x| !__x.is_empty()));
            parts.push(_Formula::new(body.trim().to_string(), display, "".to_string()));
            pos = m.end();
        }
        if pos < ((segment).chars().count() as i64) {
            parts.push(__xlate_slice_str(&segment, Some(pos as i64), None, None));
        }
    }
    let mut images: Vec<MathImage> = Vec::<MathImage>::new();
    for part in parts {
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            continue;
        }
        part.text = (_resolve(part, images)).await;
    }
    let mut text = (parts.into_iter().map(|p| if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") { p } else { p.text })).collect::<Vec<_>>().join("");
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
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (data) escape into enclosing scope (core/general/ai/ai_latex.py:327:8)
    }
    if formula.display {
        return format!("\n```latex\n{}\n```\n", formula.src);
    }
    format!("`{}`", formula.src)
}

pub fn _compose_sync(images: Vec<MathImage>) -> (Vec<u8>, String) {
    if ((images).len() as i64) == 1 {
        return (__xlate_index(&(images), 0 as i64).data, __xlate_index(&(images), 0 as i64).alt);
    }
    // UNIMPLEMENTED: import `matplotlib` has no Rust mapping (core/general/ai/ai_latex.py:345:4)
    // PIL import (subset mapped)
    let mut font_path = mpl.get_data_path() + "/fonts/ttf/DejaVuSans.ttf";
    let mut font = todo!("UNIMPLEMENTED: PIL ImageFont.truetype is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut rows = images.iter().map(|img| todo!("UNIMPLEMENTED: method `convert` has no rule")).collect::<Vec<_>>();
    let mut labels = images.iter().map(|img| format!("({})", (*img).number)).collect::<Vec<_>>();
    let mut label_w = ((max(labels.iter().cloned().map(|t| match font {}))) as i64) + 16;
    let mut width = label_w + max(rows.into_iter().map(|r| r.width));
    let mut height = rows.into_iter().map(|r| r.height).sum::<i64>() + ((rows).len() as i64) - 1;
    let mut canvas = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut draw = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let mut y = 0;
    for (i, (row, label)) in rows.into_iter().zip(labels.iter()).map(|(__a, __b)| (__a.clone(), __b.clone())).collect::<Vec<_>>().into_iter().enumerate().map(|(__i, __x)| (__i as i64 + 0, __x)) {
        match canvas {};
        match draw {};
        y += row.height;
        if i < ((rows).len() as i64) - 1 {
            match draw {};
            y += 1;
        }
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    match canvas {};
    let mut alt = (images.iter().cloned().map(|img| format!("({}) {}", img.number, img.alt))).collect::<Vec<_>>().join("\n");
    (buf.getvalue(), __xlate_slice_str(&alt, None, Some(1000 as i64), None))
}

pub async fn compose(images: Vec<MathImage>) -> Option<(Vec<u8>, String)> {
    if !(!(images).is_empty()) {
        return { None };
    }
    {
        __xlate_install_exc_hook();
        let mut __try_ret_14: Option<Option<(Vec<u8>, String)>> = None;
        let mut __try_pend_15: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_13 = __xlate_catch_future((async || -> Option<Option<(Vec<u8>, String)>> {
            return Some(todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported"));
            None
        })()).await;
        match __try_res_13 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_14 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_16 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<(Vec<u8>, String)>> {
                            __data_logger().exception(&format!("{}", "数式画像の結合に失敗しました"));
                            return Some({ None });
                            None
                        }));
                        match __h_res_16 {
                            Ok(__hr) => { __try_ret_14 = __hr; }
                            Err(__hp) => { __try_pend_15 = Some(__hp); }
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
    unreachable!();
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _SUP = "0123456789+-=()ni".chars().map(|__c| __c.to_string()).zip("⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ".chars().map(|__c| __c.to_string())).map(|(__a, __b)| (__a.clone(), __b.clone())).collect::<Vec<_>>().into_iter().collect::<std::collections::HashMap<_, _>>();
        let mut _SUB = "0123456789+-=()aehijklmnoprstuvx".chars().map(|__c| __c.to_string()).zip("₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ".chars().map(|__c| __c.to_string())).map(|(__a, __b)| (__a.clone(), __b.clone())).collect::<Vec<_>>().into_iter().collect::<std::collections::HashMap<_, _>>();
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
