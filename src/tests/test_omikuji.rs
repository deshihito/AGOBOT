//! おみくじのテスト。
//!
//! Discord に接続せず、次を確認する：
//! - 運勢の重み（合計100・境界の割り当て）
//! - 文面プールの網羅（全12ランク×和歌/総合/10項目）と吉凶の矛盾がないこと
//! - 日次固定（同日は同一結果・日付が変われば再抽選）
//! - トリガ条件（ja ギルドのみ・Bot/Webhook/DM では発動しない・クールダウン）
//! - 画像生成（想定サイズで生成できる・空でない）
//! - /general へのジャンル/アクション登録

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}
fn __xlate_block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    unsafe fn clone(_: *const ()) -> RawWaker {
        raw()
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}
    fn raw() -> RawWaker {
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    let waker = unsafe { Waker::from_raw(raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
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
fn __xlate_normpath(__p: &str) -> String {
    if __p.is_empty() {
        return ".".to_string();
    }
    let __absolute = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__x| *__x != "..") {
                    __parts.pop();
                } else if !__absolute {
                    __parts.push("..");
                }
            }
            _ => __parts.push(__part),
        }
    }
    let mut __out = if __absolute {
        format!("/{}", __parts.join("/"))
    } else if __parts.is_empty() {
        ".".to_string()
    } else {
        __parts.join("/")
    };
    if __out.is_empty() {
        __out = "/".to_string();
    }
    __out
}
fn __xlate_abspath(__p: &str) -> String {
    if __p.starts_with('/') {
        return __xlate_normpath(__p);
    }
    let __cwd = std::env::current_dir()
        .map(|__d| __d.to_string_lossy().into_owned())
        .unwrap_or_default();
    __xlate_normpath(&format!("{}/{}", __cwd.trim_end_matches('/'), __p))
}
fn __xlate_expanduser(__p: &str) -> String {
    if __p == "~" || __p.starts_with("~/") {
        if let Ok(__home) = std::env::var("HOME") {
            if !__home.is_empty() {
                return format!("{}{}", __home.trim_end_matches('/'), &__p[1..]);
            }
        }
    }
    __p.to_string()
}
fn __xlate_expandvars(__p: &str) -> String {
    let mut __out = String::new();
    let __bytes: Vec<char> = __p.chars().collect();
    let mut __i = 0usize;
    while __i < __bytes.len() {
        if __bytes[__i] == '$' && __i + 1 < __bytes.len() {
            if __bytes[__i + 1] == '{' {
                if let Some(__end) = __bytes[__i + 2..].iter().position(|__c| *__c == '}') {
                    let __name: String = __bytes[__i + 2..__i + 2 + __end].iter().collect();
                    match std::env::var(&__name) {
                        Ok(__v) => __out.push_str(&__v),
                        Err(_) => {
                            __out.push_str("${");
                            __out.push_str(&__name);
                            __out.push('}');
                        }
                    }
                    __i += 2 + __end + 1;
                    continue;
                }
            } else if __bytes[__i + 1].is_ascii_alphabetic() || __bytes[__i + 1] == '_' {
                let mut __j = __i + 1;
                while __j < __bytes.len()
                    && (__bytes[__j].is_ascii_alphanumeric() || __bytes[__j] == '_')
                {
                    __j += 1;
                }
                let __name: String = __bytes[__i + 1..__j].iter().collect();
                match std::env::var(&__name) {
                    Ok(__v) => __out.push_str(&__v),
                    Err(_) => {
                        __out.push('$');
                        __out.push_str(&__name);
                    }
                }
                __i = __j;
                continue;
            }
        }
        __out.push(__bytes[__i]);
        __i += 1;
    }
    __out
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateNamespace {
    attrs: Vec<(String, serde_json::Value)>,
}
impl __XlateNamespace {
    fn new(attrs: Vec<(String, serde_json::Value)>) -> Self {
        Self { attrs }
    }
    fn get_attr(&self, name: &str) -> serde_json::Value {
        match self.attrs.iter().find(|(k, _)| k == name) {
            Some((_, v)) => v.clone(),
            None => __xlate_raise(
                "AttributeError",
                format!("'types.SimpleNamespace' object has no attribute '{}'", name),
            ),
        }
    }
    fn set_attr(&mut self, name: &str, value: serde_json::Value) {
        if let Some(e) = self.attrs.iter_mut().find(|(k, _)| k == name) {
            e.1 = value;
        } else {
            self.attrs.push((name.to_string(), value));
        }
    }
    fn py_repr(&self) -> String {
        fn val_repr(v: &serde_json::Value) -> String {
            match v {
                serde_json::Value::Null => "None".to_string(),
                serde_json::Value::Bool(b) => {
                    if *b {
                        "True".to_string()
                    } else {
                        "False".to_string()
                    }
                }
                serde_json::Value::String(s) => format!("'{}'", s),
                serde_json::Value::Array(a) => format!(
                    "[{}]",
                    a.iter().map(val_repr).collect::<Vec<_>>().join(", ")
                ),
                serde_json::Value::Object(o) => format!(
                    "{{{}}}",
                    o.iter()
                        .map(|(k, v)| format!("'{}': {}", k, val_repr(v)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                other => other.to_string(),
            }
        }
        let parts: Vec<String> = self
            .attrs
            .iter()
            .map(|(k, v)| format!("{}={}", k, val_repr(v)))
            .collect();
        format!("namespace({})", parts.join(", "))
    }
}
impl std::fmt::Display for __XlateNamespace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.py_repr())
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlatePyVal {
    Null,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    List(Vec<__XlatePyVal>),
    Tuple(Vec<__XlatePyVal>),
    Set(Vec<__XlatePyVal>),
    Dict(Vec<(__XlatePyVal, __XlatePyVal)>),
    Path(String),
    Repr(String, String),
}
#[allow(dead_code)]
enum __XlateCleanup {
    Named(String),
    Closure(Box<dyn FnMut()>),
}
#[allow(dead_code)]
struct __XlateTestCase {
    cleanups: Vec<__XlateCleanup>,
    sub_failures: Vec<(String, String, String)>,
    long_message: bool,
    max_diff: Option<i64>,
    test_id: String,
}
impl __XlateTestCase {
    fn new() -> Self {
        Self {
            cleanups: Vec::new(),
            sub_failures: Vec::new(),
            long_message: true,
            max_diff: None,
            test_id: String::new(),
        }
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateRaisedExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateRaisedExc {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.msg)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateExcContext {
    exception: __XlateRaisedExc,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogRecord {
    levelno: i64,
    levelname: String,
    name: String,
    msg: String,
}
impl __XlateLogRecord {
    fn get_message(&self) -> String {
        self.msg.clone()
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogsContext {
    output: Vec<String>,
    records: Vec<__XlateLogRecord>,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarning {
    message: String,
    category: String,
}
impl std::fmt::Display for __XlateWarning {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarnContext {
    warning: __XlateWarning,
    filename: String,
    lineno: i64,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestSummary {
    success: bool,
    tests_run: i64,
    failures: i64,
    errors: i64,
    skipped: i64,
}
impl __XlateTestSummary {
    fn was_successful(&self) -> bool {
        self.success
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestProgram {
    result: __XlateTestSummary,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestOpts {
    verbosity: i64,
    failfast: bool,
    buffer: bool,
    names: Vec<String>,
    patterns: Vec<String>,
}
fn __xlate_py_float_repr(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v < 0.0 {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __a = __v.abs();
    if __a >= 1e16 || __a < 1e-4 {
        let __s = format!("{:e}", __v);
        if let Some((__m, __e)) = __s.split_once('e') {
            let __exp: i64 = __e.parse().unwrap_or(0);
            let __mant = if __m.contains('.') {
                __m.to_string()
            } else {
                format!("{}.0", __m)
            };
            return format!(
                "{}e{}{:02}",
                __mant,
                if __exp < 0 { "-" } else { "+" },
                __exp.abs()
            );
        }
        return __s;
    }
    let __s = format!("{}", __v);
    if __s.contains('.') || __s.contains('e') {
        __s
    } else {
        format!("{}.0", __s)
    }
}
fn __xlate_py_str_repr(__s: &str) -> String {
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
fn __xlate_py_bytes_repr(__b: &[u8]) -> String {
    let mut __out = String::from("b'");
    for &__byte in __b {
        match __byte {
            b'\\' => __out.push_str("\\\\"),
            b'\'' => __out.push_str("\\'"),
            b'\n' => __out.push_str("\\n"),
            b'\r' => __out.push_str("\\r"),
            b'\t' => __out.push_str("\\t"),
            0x20..=0x7e => __out.push(__byte as char),
            _ => __out.push_str(&format!("\\x{:02x}", __byte)),
        }
    }
    __out.push('\'');
    __out
}
fn __xlate_py_repr(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "None".to_string(),
        __XlatePyVal::Bool(__b) => {
            if *__b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        __XlatePyVal::Int(__n) => format!("{}", __n),
        __XlatePyVal::Float(__f) => __xlate_py_float_repr(*__f),
        __XlatePyVal::Str(__s) => __xlate_py_str_repr(__s),
        __XlatePyVal::Bytes(__b) => __xlate_py_bytes_repr(__b),
        __XlatePyVal::List(__xs) => format!(
            "[{}]",
            __xs.iter()
                .map(__xlate_py_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        __XlatePyVal::Tuple(__xs) => {
            if __xs.len() == 1 {
                format!("({},)", __xlate_py_repr(&__xs[0]))
            } else {
                format!(
                    "({})",
                    __xs.iter()
                        .map(__xlate_py_repr)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        __XlatePyVal::Set(__xs) => {
            if __xs.is_empty() {
                "set()".to_string()
            } else {
                format!(
                    "{{{}}}",
                    __xs.iter()
                        .map(__xlate_py_repr)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        __XlatePyVal::Dict(__pairs) => format!(
            "{{{}}}",
            __pairs
                .iter()
                .map(|(__k, __val)| format!("{}: {}", __xlate_py_repr(__k), __xlate_py_repr(__val)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        __XlatePyVal::Path(__p) => format!("PosixPath({})", __xlate_py_str_repr(__p)),
        __XlatePyVal::Repr(__r, _) => __r.clone(),
    }
}
fn __xlate_py_str(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Str(__s) => __s.clone(),
        __XlatePyVal::Path(__p) => __p.clone(),
        _ => __xlate_py_repr(__v),
    }
}
fn __xlate_py_type_name(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "NoneType".to_string(),
        __XlatePyVal::Bool(_) => "bool".to_string(),
        __XlatePyVal::Int(_) => "int".to_string(),
        __XlatePyVal::Float(_) => "float".to_string(),
        __XlatePyVal::Str(_) => "str".to_string(),
        __XlatePyVal::Bytes(_) => "bytes".to_string(),
        __XlatePyVal::List(_) => "list".to_string(),
        __XlatePyVal::Tuple(_) => "tuple".to_string(),
        __XlatePyVal::Set(_) => "set".to_string(),
        __XlatePyVal::Dict(_) => "dict".to_string(),
        __XlatePyVal::Path(_) => "PosixPath".to_string(),
        __XlatePyVal::Repr(_, __t) => __t.clone(),
    }
}
fn __xlate_py_num(__v: &__XlatePyVal) -> Option<f64> {
    match __v {
        __XlatePyVal::Bool(__b) => Some(if *__b { 1.0 } else { 0.0 }),
        __XlatePyVal::Int(__n) => Some(*__n as f64),
        __XlatePyVal::Float(__f) => Some(*__f),
        _ => None,
    }
}
fn __xlate_py_path_norm(__p: &str) -> String {
    let __abs = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__l| *__l != "..") {
                    __parts.pop();
                } else if !__abs {
                    __parts.push("..");
                }
            }
            __part => __parts.push(__part),
        }
    }
    let __joined = __parts.join("/");
    if __abs {
        format!("/{}", __joined)
    } else if __joined.is_empty() {
        ".".to_string()
    } else {
        __joined
    }
}
fn __xlate_py_eq(__a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    match (__a, __b) {
        (Null, Null) => true,
        (Bool(__x), Bool(__y)) => __x == __y,
        (Int(__x), Int(__y)) => __x == __y,
        (Str(__x), Str(__y)) => __x == __y,
        (Bytes(__x), Bytes(__y)) => __x == __y,
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .zip(__y.iter())
                    .all(|(__u, __w)| __xlate_py_eq(__u, __w))
        }
        (Set(__x), Set(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .all(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w)))
        }
        (Dict(__x), Dict(__y)) => {
            __x.len() == __y.len()
                && __x.iter().all(|(__k, __v)| {
                    __y.iter()
                        .any(|(__k2, __v2)| __xlate_py_eq(__k, __k2) && __xlate_py_eq(__v, __v2))
                })
        }
        (Path(__x), Path(__y)) => __xlate_py_path_norm(__x) == __xlate_py_path_norm(__y),
        (Repr(__x, _), Repr(__y, _)) => __x == __y,
        _ => match (__xlate_py_num(__a), __xlate_py_num(__b)) {
            (Some(__x), Some(__y)) => __x == __y,
            _ => false,
        },
    }
}
fn __xlate_py_truthy(__v: &__XlatePyVal) -> bool {
    match __v {
        __XlatePyVal::Null => false,
        __XlatePyVal::Bool(__b) => *__b,
        __XlatePyVal::Int(__n) => *__n != 0,
        __XlatePyVal::Float(__f) => *__f != 0.0,
        __XlatePyVal::Str(__s) => !__s.is_empty(),
        __XlatePyVal::Bytes(__b) => !__b.is_empty(),
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => {
            !__xs.is_empty()
        }
        __XlatePyVal::Dict(__pairs) => !__pairs.is_empty(),
        __XlatePyVal::Path(_) | __XlatePyVal::Repr(_, _) => true,
    }
}
fn __xlate_py_cmp(__a: &__XlatePyVal, __b: &__XlatePyVal) -> Option<std::cmp::Ordering> {
    use __XlatePyVal::*;
    match (__a, __b) {
        (Str(__x), Str(__y)) => Some(__x.cmp(__y)),
        (Bytes(__x), Bytes(__y)) => Some(__x.cmp(__y)),
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            for (__u, __w) in __x.iter().zip(__y.iter()) {
                if !__xlate_py_eq(__u, __w) {
                    return __xlate_py_cmp(__u, __w);
                }
            }
            Some(__x.len().cmp(&__y.len()))
        }
        _ => {
            let __x = __xlate_py_num(__a)?;
            let __y = __xlate_py_num(__b)?;
            __x.partial_cmp(&__y)
        }
    }
}
fn __xlate_py_from_json(__v: &serde_json::Value) -> __XlatePyVal {
    match __v {
        serde_json::Value::Null => __XlatePyVal::Null,
        serde_json::Value::Bool(__b) => __XlatePyVal::Bool(*__b),
        serde_json::Value::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __XlatePyVal::Int(__i as i128)
            } else if let Some(__u) = __n.as_u64() {
                __XlatePyVal::Int(__u as i128)
            } else {
                __XlatePyVal::Float(__n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(__s) => __XlatePyVal::Str(__s.clone()),
        serde_json::Value::Array(__xs) => {
            __XlatePyVal::List(__xs.iter().map(__xlate_py_from_json).collect())
        }
        serde_json::Value::Object(__map) => __XlatePyVal::Dict(
            __map
                .iter()
                .map(|(__k, __val)| (__XlatePyVal::Str(__k.clone()), __xlate_py_from_json(__val)))
                .collect(),
        ),
    }
}
fn __xlate_assert_fail(__long: bool, __standard: String, __msg: Option<String>) -> ! {
    let __text = match __msg {
        Some(__m) => {
            if __long && !__standard.is_empty() {
                format!("{} : {}", __standard, __m)
            } else {
                __m
            }
        }
        None => __standard,
    };
    __xlate_raise("AssertionError", __text)
}
fn __xlate_diff_caret(__a: &str, __b: &str) -> String {
    // difflib-style caret line under the first differing position,
    // as CPython's assertSequenceEqual/assertDictEqual emit it.
    let __ac: Vec<char> = __a.chars().collect();
    let __bc: Vec<char> = __b.chars().collect();
    let mut __i = 0;
    while __i < __ac.len() && __i < __bc.len() && __ac[__i] == __bc[__i] {
        __i += 1;
    }
    format!("? {}^", " ".repeat(__i))
}
fn __xlate_eq_standard_msg(__a: &__XlatePyVal, __b: &__XlatePyVal) -> String {
    use __XlatePyVal::*;
    let __ra = __xlate_py_repr(__a);
    let __rb = __xlate_py_repr(__b);
    match (__a, __b) {
        (Str(__x), Str(__y)) => {
            if __x.contains('\n') || __y.contains('\n') {
                let __xl: Vec<&str> = __x.split('\n').collect();
                let __yl: Vec<&str> = __y.split('\n').collect();
                // LCS line diff in ndiff notation (partial: difflib
                // may choose a different alignment on repeats).
                let __n = __xl.len();
                let __m = __yl.len();
                let mut __dp = vec![vec![0usize; __m + 1]; __n + 1];
                for __i in (0..__n).rev() {
                    for __j in (0..__m).rev() {
                        __dp[__i][__j] = if __xl[__i] == __yl[__j] {
                            __dp[__i + 1][__j + 1] + 1
                        } else {
                            __dp[__i + 1][__j].max(__dp[__i][__j + 1])
                        };
                    }
                }
                let mut __out = format!("{} != {}\n", __ra, __rb);
                let (mut __i, mut __j) = (0, 0);
                while __i < __n && __j < __m {
                    if __xl[__i] == __yl[__j] {
                        __out.push_str(&format!("  {}\n", __xl[__i]));
                        __i += 1;
                        __j += 1;
                    } else if __dp[__i + 1][__j] >= __dp[__i][__j + 1] {
                        __out.push_str(&format!("- {}\n", __xl[__i]));
                        __i += 1;
                    } else {
                        __out.push_str(&format!("+ {}\n", __yl[__j]));
                        __j += 1;
                    }
                }
                while __i < __n {
                    __out.push_str(&format!("- {}\n", __xl[__i]));
                    __i += 1;
                }
                while __j < __m {
                    __out.push_str(&format!("+ {}\n", __yl[__j]));
                    __j += 1;
                }
                __out
            } else {
                format!("{} != {}\n- {}\n+ {}\n", __ra, __rb, __x, __y)
            }
        }
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            let __kind = if matches!(__a, List(_)) {
                "Lists"
            } else {
                "Tuples"
            };
            let __singular = if matches!(__a, List(_)) {
                "list"
            } else {
                "tuple"
            };
            let mut __out = format!("{} differ: {} != {}\n", __kind, __ra, __rb);
            let __min = __x.len().min(__y.len());
            let mut __first: Option<usize> = None;
            for __i in 0..__min {
                if !__xlate_py_eq(&__x[__i], &__y[__i]) {
                    __first = Some(__i);
                    break;
                }
            }
            if let Some(__i) = __first {
                __out.push_str(&format!(
                    "\nFirst differing element {}:\n{}\n{}\n",
                    __i,
                    __xlate_py_repr(&__x[__i]),
                    __xlate_py_repr(&__y[__i])
                ));
            }
            if __x.len() > __y.len() {
                __out.push_str(&format!(
                    "\nFirst {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __x.len() - __y.len(),
                    __y.len(),
                    __xlate_py_repr(&__x[__y.len()])
                ));
            } else if __y.len() > __x.len() {
                __out.push_str(&format!(
                    "\nSecond {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __y.len() - __x.len(),
                    __x.len(),
                    __xlate_py_repr(&__y[__x.len()])
                ));
            }
            __out.push_str(&format!("\n- {}\n", __ra));
            if __first.is_some() {
                __out.push_str(&format!("{}\n", __xlate_diff_caret(&__ra, &__rb)));
            }
            __out.push_str(&format!("\n+ {}", __rb));
            if __first.is_some() {
                __out.push_str(&format!("\n{}\n", __xlate_diff_caret(&__rb, &__ra)));
            }
            __out
        }
        (Dict(_), Dict(_)) => {
            let mut __out = format!("{} != {}\n- {}\n", __ra, __rb, __ra);
            // CPython adds caret lines only when the reprs share a
            // differing position inside both (same key sets roughly);
            // approximate by length equality of the shared prefix.
            let __caret = __ra.len() == __rb.len();
            if __caret {
                __out.push_str(&format!("{}\n", __xlate_diff_caret(&__ra, &__rb)));
            }
            __out.push_str(&format!("\n+ {}", __rb));
            if __caret {
                __out.push_str(&format!("\n{}\n", __xlate_diff_caret(&__rb, &__ra)));
            }
            __out
        }
        (Set(__x), Set(__y)) => {
            let __only_a: Vec<String> = __x
                .iter()
                .filter(|__u| !__y.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .map(__xlate_py_repr)
                .collect();
            let __only_b: Vec<String> = __y
                .iter()
                .filter(|__u| !__x.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .map(__xlate_py_repr)
                .collect();
            let mut __parts = Vec::new();
            if !__only_a.is_empty() {
                __parts.push(format!(
                    "Items in the first set but not the second:\n{}",
                    __only_a.join("\n")
                ));
            }
            if !__only_b.is_empty() {
                __parts.push(format!(
                    "Items in the second set but not the first:\n{}",
                    __only_b.join("\n")
                ));
            }
            __parts.join("\n")
        }
        _ => format!("{} != {}", __ra, __rb),
    }
}
fn __xlate_assert_eq(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_eq(&__a, &__b) {
        let __standard = __xlate_eq_standard_msg(&__a, &__b);
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_ne(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_eq(&__a, &__b) {
        __xlate_assert_fail(
            __long,
            format!("{} == {}", __xlate_py_repr(&__a), __xlate_py_repr(&__b)),
            __msg,
        );
    }
}
fn __xlate_assert_true(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_truthy(&__v) {
        __xlate_assert_fail(
            __long,
            format!("{} is not true", __xlate_py_repr(&__v)),
            __msg,
        );
    }
}
fn __xlate_assert_false(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_truthy(&__v) {
        __xlate_assert_fail(
            __long,
            format!("{} is not false", __xlate_py_repr(&__v)),
            __msg,
        );
    }
}
fn __xlate_py_contains(__container: &__XlatePyVal, __member: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    match __container {
        Str(__s) => match __member {
            Str(__m) => __s.contains(__m.as_str()),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "'in <string>' requires string as left operand, not {}",
                    __xlate_py_type_name(__member)
                ),
            ),
        },
        Bytes(__b) => match __member {
            Bytes(__m) => {
                if __m.is_empty() {
                    true
                } else {
                    __b.windows(__m.len()).any(|__w| __w == __m.as_slice())
                }
            }
            Int(__n) => __n >= &0 && __n <= &255 && __b.contains(&(*__n as u8)),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "a bytes-like object is required, not '{}'",
                    __xlate_py_type_name(__member)
                ),
            ),
        },
        List(__xs) | Tuple(__xs) | Set(__xs) => __xs.iter().any(|__x| __xlate_py_eq(__x, __member)),
        Dict(__pairs) => __pairs.iter().any(|(__k, _)| __xlate_py_eq(__k, __member)),
        _ => __xlate_raise(
            "TypeError",
            format!(
                "argument of type '{}' is not iterable",
                __xlate_py_type_name(__container)
            ),
        ),
    }
}
fn __xlate_assert_in(
    __member: __XlatePyVal,
    __container: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    if !__xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(
            __long,
            format!(
                "{} not found in {}",
                __xlate_py_repr(&__member),
                __xlate_py_repr(&__container)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_not_in(
    __member: __XlatePyVal,
    __container: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    if __xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(
            __long,
            format!(
                "{} unexpectedly found in {}",
                __xlate_py_repr(&__member),
                __xlate_py_repr(&__container)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_cmp(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __op: &str,
    __long: bool,
    __msg: Option<String>,
) {
    let __ord = match __xlate_py_cmp(&__a, &__b) {
        Some(__o) => __o,
        None => {
            let __sym = match __op {
                "greater" => ">",
                "greater_equal" => ">=",
                "less" => "<",
                _ => "<=",
            };
            __xlate_raise(
                "TypeError",
                format!(
                    "'{}' not supported between instances of '{}' and '{}'",
                    __sym,
                    __xlate_py_type_name(&__a),
                    __xlate_py_type_name(&__b)
                ),
            );
        }
    };
    use std::cmp::Ordering::*;
    let (__ok, __phrase) = match __op {
        "greater" => (__ord == Greater, "not greater than"),
        "greater_equal" => (__ord != Less, "not greater than or equal to"),
        "less" => (__ord == Less, "not less than"),
        _ => (__ord != Greater, "not less than or equal to"),
    };
    if !__ok {
        __xlate_assert_fail(
            __long,
            format!(
                "{} {} {}",
                __xlate_py_repr(&__a),
                __phrase,
                __xlate_py_repr(&__b)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_is_instance(
    __v: __XlatePyVal,
    __types: &[&str],
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let __actual = __xlate_py_type_name(&__v);
    let __matches = |__expected: &str| -> bool {
        if __expected == "object" {
            return true;
        }
        if __expected == __actual {
            return true;
        }
        match (__actual.as_str(), __expected) {
            ("bool", "int") => true,
            ("PosixPath", "Path" | "PurePath" | "PurePosixPath") => true,
            _ => false,
        }
    };
    let __is = __types.iter().any(|__t| __matches(__t));
    let __class_repr = if __types.len() == 1 {
        format!("<class '{}'>", __types[0])
    } else {
        format!(
            "({})",
            __types
                .iter()
                .map(|__t| format!("<class '{}'>", __t))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    if __is == __negate {
        let __standard = if __negate {
            format!(
                "{} is an instance of {}",
                __xlate_py_repr(&__v),
                __class_repr
            )
        } else {
            format!(
                "{} is not an instance of {}",
                __xlate_py_repr(&__v),
                __class_repr
            )
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_almost_eq(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __places: Option<i64>,
    __delta: Option<f64>,
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let (__x, __y) = match (__xlate_py_num(&__a), __xlate_py_num(&__b)) {
        (Some(__x), Some(__y)) => (__x, __y),
        _ => __xlate_raise(
            "TypeError",
            "assertAlmostEqual requires numeric arguments".to_string(),
        ),
    };
    let __diff = (__x - __y).abs();
    if let Some(__d) = __delta {
        let __ok = if __negate {
            __diff > __d
        } else {
            __diff <= __d
        };
        if !__ok {
            let __standard = if __negate {
                format!(
                    "{} == {} within {} delta ({} difference)",
                    __xlate_py_repr(&__a),
                    __xlate_py_repr(&__b),
                    __xlate_py_float_repr(__d),
                    __xlate_py_float_repr(__diff)
                )
            } else {
                format!(
                    "{} != {} within {} delta ({} difference)",
                    __xlate_py_repr(&__a),
                    __xlate_py_repr(&__b),
                    __xlate_py_float_repr(__d),
                    __xlate_py_float_repr(__diff)
                )
            };
            __xlate_assert_fail(__long, __standard, __msg);
        }
        return;
    }
    let __places = __places.unwrap_or(7);
    let __factor = 10f64.powi(__places as i32);
    let __rounded = (__diff * __factor).round() / __factor;
    let __ok = if __negate {
        __rounded != 0.0
    } else {
        __rounded == 0.0
    };
    if !__ok {
        let __standard = if __negate {
            format!(
                "{} == {} within {} places",
                __xlate_py_repr(&__a),
                __xlate_py_repr(&__b),
                __places
            )
        } else {
            format!(
                "{} != {} within {} places ({} difference)",
                __xlate_py_repr(&__a),
                __xlate_py_repr(&__b),
                __places,
                __xlate_py_float_repr(__diff)
            )
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_regex(
    __text: String,
    __pattern: String,
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let __re = match regex::Regex::new(&__pattern) {
        Ok(__r) => __r,
        Err(__e) => __xlate_raise("error", format!("{}", __e)),
    };
    match __re.find(&__text) {
        Some(__m) => {
            if __negate {
                __xlate_assert_fail(
                    __long,
                    format!(
                        "Regex matched: {} matches {} in {}",
                        __xlate_py_str_repr(&__pattern),
                        __xlate_py_str_repr(__m.as_str()),
                        __xlate_py_str_repr(&__text)
                    ),
                    __msg,
                );
            }
        }
        None => {
            if !__negate {
                __xlate_assert_fail(
                    __long,
                    format!(
                        "Regex didn't match: {} not found in {}",
                        __xlate_py_str_repr(&__pattern),
                        __xlate_py_str_repr(&__text)
                    ),
                    __msg,
                );
            }
        }
    }
}
fn __xlate_exc_payload(__payload: Box<dyn std::any::Any + Send>) -> (String, String) {
    if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
        let __kind = __e
            .kind
            .split('|')
            .next()
            .unwrap_or("Exception")
            .to_string();
        return (__kind, __e.msg.clone());
    }
    if let Some(__s) = __payload.downcast_ref::<&str>() {
        return ("RuntimeError".to_string(), __s.to_string());
    }
    if let Some(__s) = __payload.downcast_ref::<String>() {
        let __kind = if __s.starts_with("index out of bounds") {
            "IndexError"
        } else if __s.starts_with("attempt to divide by zero") {
            "ZeroDivisionError"
        } else {
            "RuntimeError"
        };
        return (__kind.to_string(), __s.clone());
    }
    ("RuntimeError".to_string(), "unknown panic".to_string())
}
fn __xlate_catch<F: FnOnce()>(__f: F) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(__f)) {
        Ok(()) => Ok(()),
        Err(__payload) => Err(__xlate_exc_payload(__payload)),
    }
}
async fn __xlate_catch_future<F: std::future::Future<Output = ()>>(
    __f: F,
) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(())) => std::task::Poll::Ready(Ok(())),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__xlate_exc_payload(__payload))),
        }
    })
    .await
}
fn __xlate_skip(__reason: String) -> ! {
    __xlate_raise("__XlateSkipTest", __reason)
}
fn __xlate_is_skip(__kind: &str) -> bool {
    __kind == "__XlateSkipTest" || __kind == "SkipTest"
}
fn __xlate_exc_body(__kind: &str, __msg: &str) -> String {
    // Partial traceback: header and final line match CPython, the
    // frame list is not reproduced.
    if __msg.is_empty() {
        format!("Traceback (most recent call last):\n{}: \n", __kind)
    } else {
        format!(
            "Traceback (most recent call last):\n{}: {}\n",
            __kind, __msg
        )
    }
}
#[allow(dead_code)]
struct __XlateTestResult {
    verbosity: i64,
    failfast: bool,
    tests_run: i64,
    failures: Vec<(String, String)>,
    errors: Vec<(String, String)>,
    skipped: i64,
    expected_failures: i64,
    unexpected: Vec<String>,
    start: std::time::Instant,
}
impl __XlateTestResult {
    fn new(__opts: &__XlateTestOpts) -> Self {
        Self {
            verbosity: __opts.verbosity,
            failfast: __opts.failfast,
            tests_run: 0,
            failures: Vec::new(),
            errors: Vec::new(),
            skipped: 0,
            expected_failures: 0,
            unexpected: Vec::new(),
            start: std::time::Instant::now(),
        }
    }
    fn should_stop(&self) -> bool {
        self.failfast
            && (!self.failures.is_empty() || !self.errors.is_empty() || !self.unexpected.is_empty())
    }
    fn start_test(&self, __display: &str) {
        use std::io::Write;
        if self.verbosity > 1 {
            eprint!("{} ... ", __display);
            let _ = std::io::stderr().flush();
        }
    }
    fn dot(&self, __ch: char) {
        use std::io::Write;
        if self.verbosity == 1 {
            eprint!("{}", __ch);
            let _ = std::io::stderr().flush();
        }
    }
    fn verbose_word(&self, __word: &str) {
        if self.verbosity > 1 {
            eprintln!("{}", __word);
        }
    }
    // outcome: ok | fail | error | skip | xfail | xpass
    fn finish_test(
        &mut self,
        __display: &str,
        __id: &str,
        __outcome: &str,
        __body: &str,
        __skip_reason: &str,
        __sub_failures: &[(String, String, String)],
        __extra: &[(String, String, String)],
    ) {
        self.tests_run += 1;
        let mut __sub_failed = false;
        for (__label, __kind, __msg) in __sub_failures {
            __sub_failed = true;
            let __header = if __label.is_empty() {
                __display.to_string()
            } else {
                format!("{} ({})", __display, __label)
            };
            self.failures
                .push((__header, __xlate_exc_body(__kind, __msg)));
        }
        // CPython: a passing / expected-failure / unexpected-success
        // outcome is suppressed when tearDown or cleanups error;
        // other outcomes are reported alongside the extra outcomes.
        let __suppress_main = (__outcome == "ok" && !__sub_failed && !__extra.is_empty())
            || ((__outcome == "xfail" || __outcome == "xpass")
                && __extra.iter().any(|(__k, _, _)| __k == "error"));
        if !__suppress_main {
            match __outcome {
                "ok" => {
                    if __sub_failed {
                        for _ in __sub_failures {
                            self.dot('F');
                        }
                        if self.verbosity > 1 {
                            eprintln!();
                            for (__label, _, _) in __sub_failures {
                                if __label.is_empty() {
                                    eprintln!("  {} ... FAIL", __display);
                                } else {
                                    eprintln!("  {} ({}) ... FAIL", __display, __label);
                                }
                            }
                        }
                    } else {
                        self.dot('.');
                        self.verbose_word("ok");
                    }
                }
                "fail" => {
                    self.dot('F');
                    self.verbose_word("FAIL");
                    self.failures
                        .push((__display.to_string(), __body.to_string()));
                }
                "error" => {
                    self.dot('E');
                    self.verbose_word("ERROR");
                    self.errors
                        .push((__display.to_string(), __body.to_string()));
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    if self.verbosity > 1 {
                        eprintln!("skipped {}", __xlate_py_str_repr(__skip_reason));
                    }
                }
                "xfail" => {
                    self.dot('x');
                    self.expected_failures += 1;
                    self.verbose_word("expected failure");
                }
                "xpass" => {
                    self.dot('u');
                    self.verbose_word("unexpected success");
                    self.unexpected.push(__display.to_string());
                }
                _ => {}
            }
        }
        for (__i, (__kind, __ebody, __ereason)) in __extra.iter().enumerate() {
            let __word = match __kind.as_str() {
                "error" => {
                    self.dot('E');
                    self.errors.push((__display.to_string(), __ebody.clone()));
                    "ERROR".to_string()
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    format!("skipped {}", __xlate_py_str_repr(__ereason))
                }
                _ => continue,
            };
            if self.verbosity > 1 {
                if __i == 0 && __suppress_main {
                    eprintln!("{}", __word);
                } else {
                    eprintln!("{} ... {}", __display, __word);
                }
            }
        }
        let _ = __id;
    }
    fn class_error(&mut self, __display: &str, __kind: &str, __msg: &str) {
        if __xlate_is_skip(__kind) {
            self.skipped += 1;
            if self.verbosity > 1 {
                eprintln!("{} ... skipped {}", __display, __xlate_py_str_repr(__msg));
            } else {
                self.dot('s');
            }
            return;
        }
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors
            .push((__display.to_string(), __xlate_exc_body(__kind, __msg)));
    }
    fn failed_test(&mut self, __name: &str, __module: &str) {
        self.tests_run += 1;
        let __display = format!("{} (unittest.loader._FailedTest.{})", __name, __name);
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors.push((
            __display,
            format!(
                "AttributeError: module '{}' has no attribute '{}'\n",
                __module, __name
            ),
        ));
    }
    fn summary(&mut self) -> bool {
        let __elapsed = self.start.elapsed().as_secs_f64();
        if self.verbosity >= 1 {
            eprintln!();
        }
        for (__title, __list) in [("ERROR", &self.errors), ("FAIL", &self.failures)] {
            for (__header, __body) in __list.iter() {
                eprintln!("{}", "=".repeat(70));
                eprintln!("{}: {}", __title, __header);
                eprintln!("{}", "-".repeat(70));
                eprint!("{}", __body);
                if !__body.ends_with('\n') {
                    eprintln!();
                }
                eprintln!();
            }
        }
        for __header in &self.unexpected {
            eprintln!("{}", "=".repeat(70));
            eprintln!("UNEXPECTED SUCCESS: {}", __header);
        }
        eprintln!("{}", "-".repeat(70));
        eprintln!(
            "Ran {} test{} in {:.3}s",
            self.tests_run,
            if self.tests_run == 1 { "" } else { "s" },
            __elapsed
        );
        eprintln!();
        let __no_tests = self.tests_run == 0
            && self.skipped == 0
            && self.failures.is_empty()
            && self.errors.is_empty()
            && self.unexpected.is_empty();
        let __success = !__no_tests
            && self.failures.is_empty()
            && self.errors.is_empty()
            && self.unexpected.is_empty();
        let mut __infos: Vec<String> = Vec::new();
        if !self.failures.is_empty() {
            __infos.push(format!("failures={}", self.failures.len()));
        }
        if !self.errors.is_empty() {
            __infos.push(format!("errors={}", self.errors.len()));
        }
        if self.skipped > 0 {
            __infos.push(format!("skipped={}", self.skipped));
        }
        if self.expected_failures > 0 {
            __infos.push(format!("expected failures={}", self.expected_failures));
        }
        if !self.unexpected.is_empty() {
            __infos.push(format!("unexpected successes={}", self.unexpected.len()));
        }
        if __no_tests {
            eprintln!("NO TESTS RAN");
        } else if __success {
            if __infos.is_empty() {
                eprintln!("OK");
            } else {
                eprintln!("OK ({})", __infos.join(", "));
            }
        } else {
            eprintln!("FAILED ({})", __infos.join(", "));
        }
        __success
    }
}
fn __xlate_test_usage(__prog: &str) -> String {
    format!(
        "usage: {0} [-h] [-v] [-q] [--locals] [--durations N] [-f] [-c] [-b]\n                 [-k TESTNAMEPATTERNS]\n                 [tests ...]\n",
        __prog
    )
}
fn __xlate_parse_test_argv(
    __argv: Option<Vec<String>>,
    __verbosity: Option<i64>,
    __failfast: Option<bool>,
    __buffer: Option<bool>,
) -> __XlateTestOpts {
    let __raw: Vec<String> = match __argv {
        Some(__a) => __a,
        None => std::env::args().collect(),
    };
    let __prog_full = __raw
        .first()
        .cloned()
        .unwrap_or_else(|| "unittest".to_string());
    let __prog = __prog_full
        .rsplit('/')
        .next()
        .unwrap_or(&__prog_full)
        .to_string();
    let mut __opts = __XlateTestOpts {
        verbosity: __verbosity.unwrap_or(1),
        failfast: __failfast.unwrap_or(false),
        buffer: __buffer.unwrap_or(false),
        names: Vec::new(),
        patterns: Vec::new(),
    };
    let mut __verbose = false;
    let mut __quiet = false;
    let mut __i = 1;
    let mut __positional_only = false;
    while __i < __raw.len() {
        let __arg = __raw[__i].clone();
        __i += 1;
        if __positional_only || !__arg.starts_with('-') || __arg == "-" {
            __opts.names.push(__arg);
            continue;
        }
        if __arg == "--" {
            __positional_only = true;
            continue;
        }
        if let Some(__long) = __arg.strip_prefix("--") {
            let (__name, __value) = match __long.split_once('=') {
                Some((__n, __v)) => (__n, Some(__v.to_string())),
                None => (__long, None),
            };
            match __name {
                "help" => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                "verbose" => __verbose = true,
                "quiet" => __quiet = true,
                "failfast" => __opts.failfast = true,
                "catch" => {}
                "buffer" => __opts.buffer = true,
                "locals" => {}
                "durations" => {
                    if __value.is_none() {
                        __i += 1;
                    }
                }
                _ => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: {}", __prog, __arg);
                    std::process::exit(2);
                }
            }
            continue;
        }
        // short options, possibly combined
        let __chars: Vec<char> = __arg[1..].chars().collect();
        let mut __j = 0;
        while __j < __chars.len() {
            match __chars[__j] {
                'h' => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                'v' => __verbose = true,
                'q' => __quiet = true,
                'f' => __opts.failfast = true,
                'c' => {}
                'b' => __opts.buffer = true,
                'k' => {
                    let __rest: String = __chars[__j + 1..].iter().collect();
                    if !__rest.is_empty() {
                        __opts.patterns.push(__rest);
                    } else if __i < __raw.len() {
                        __opts.patterns.push(__raw[__i].clone());
                        __i += 1;
                    } else {
                        eprint!("{}", __xlate_test_usage(&__prog));
                        eprintln!("{}: error: argument -k: expected one argument", __prog);
                        std::process::exit(2);
                    }
                    break;
                }
                __other => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: -{}", __prog, __other);
                    std::process::exit(2);
                }
            }
            __j += 1;
        }
    }
    if __verbose {
        __opts.verbosity = 2;
    }
    if __quiet {
        __opts.verbosity = 0;
    }
    __opts
}
fn __xlate_fnmatch(__pattern: &str, __text: &str) -> bool {
    // Minimal fnmatch: * and ? wildcards.
    let __p: Vec<char> = __pattern.chars().collect();
    let __t: Vec<char> = __text.chars().collect();
    fn __m(__p: &[char], __t: &[char]) -> bool {
        if __p.is_empty() {
            return __t.is_empty();
        }
        match __p[0] {
            '*' => {
                for __k in 0..=__t.len() {
                    if __m(&__p[1..], &__t[__k..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__t.is_empty() && __m(&__p[1..], &__t[1..]),
            __c => !__t.is_empty() && __t[0] == __c && __m(&__p[1..], &__t[1..]),
        }
    }
    __m(&__p, &__t)
}
fn __xlate_test_selected(
    __opts: &__XlateTestOpts,
    __module: &str,
    __class: &str,
    __method: &str,
) -> bool {
    let __id = format!("{}.{}.{}", __module, __class, __method);
    if !__opts.patterns.is_empty()
        && !__opts
            .patterns
            .iter()
            .any(|__p| __id.contains(__p.as_str()) || __xlate_fnmatch(__p, &__id))
    {
        return false;
    }
    if __opts.names.is_empty() {
        return true;
    }
    __opts.names.iter().any(|__name| {
        __name == __module
            || __name == __class
            || __name == &format!("{}.{}", __module, __class)
            || __name == &format!("{}.{}", __class, __method)
            || __name == &__id
    })
}
fn __xlate_test_name_known(
    __opts: &__XlateTestOpts,
    __name: &str,
    __module: &str,
    __classes: &[(&str, &[&str])],
) -> bool {
    if __name == __module {
        return true;
    }
    for (__class, __methods) in __classes {
        if __name == *__class || __name == format!("{}.{}", __module, __class) {
            return true;
        }
        for __method in __methods.iter() {
            if __name == format!("{}.{}", __class, __method)
                || __name == format!("{}.{}.{}", __module, __class, __method)
            {
                return true;
            }
        }
    }
    let _ = __opts;
    false
}
thread_local! {
    static __XLATE_WARN_CAPTURES: std::cell::RefCell<Vec<Vec<__XlateWarning>>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn __xlate_warn(__category: &str, __message: String) {
    let __warning = __XlateWarning {
        message: __message,
        category: __category.to_string(),
    };
    let __captured = __XLATE_WARN_CAPTURES.with(|__caps| {
        let mut __caps = __caps.borrow_mut();
        if let Some(__top) = __caps.last_mut() {
            __top.push(__warning.clone());
            true
        } else {
            false
        }
    });
    if !__captured {
        eprintln!("{}: {}", __warning.category, __warning.message);
    }
}
fn __xlate_warn_capture_begin() {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().push(Vec::new()));
}
fn __xlate_warn_capture_end() -> Vec<__XlateWarning> {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().pop().unwrap_or_default())
}
fn __xlate_warning_matches(__actual: &str, __expected: &str) -> bool {
    __actual == __expected || __expected == "Warning" || __expected == "Exception"
}
fn __xlate_check_raises(
    __res: Result<(), (String, String)>,
    __match: &str,
    __display: &str,
    __regex: Option<String>,
    __long: bool,
    __msg: Option<String>,
) -> __XlateExcContext {
    match __res {
        Ok(()) => {
            __xlate_assert_fail(__long, format!("{} not raised", __display), __msg);
        }
        Err((__kind, __text)) => {
            let __exc = __XlateExc {
                kind: __kind.clone(),
                msg: __text.clone(),
            };
            if !__xlate_exc_matches(&__exc, __match) {
                __xlate_raise(&__kind, __text);
            }
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__text) {
                    __xlate_assert_fail(
                        __long,
                        format!("{:?} does not match {:?}", __pattern, __text),
                        __msg,
                    );
                }
            }
            __XlateExcContext {
                exception: __XlateRaisedExc {
                    kind: __kind,
                    msg: __text,
                },
            }
        }
    }
}
fn __xlate_check_logs(
    __res: Result<(), (String, String)>,
    __records: Vec<(i64, String, String)>,
    __target_name: String,
    __level: i64,
    __no_logs: bool,
    __long: bool,
) -> __XlateLogsContext {
    if let Err((__kind, __msg)) = __res {
        __xlate_raise(&__kind, __msg);
    }
    let __output: Vec<String> = __records
        .iter()
        .map(|(__lvl, __name, __msg)| {
            format!("{}:{}:{}", __xlate_log_level_name(*__lvl), __name, __msg)
        })
        .collect();
    if __no_logs {
        if !__records.is_empty() {
            __xlate_assert_fail(
                __long,
                format!(
                    "Unexpected logs found: [{}]",
                    __output
                        .iter()
                        .map(|__s| __xlate_py_str_repr(__s))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None,
            );
        }
    } else if __records.is_empty() {
        __xlate_assert_fail(
            __long,
            format!(
                "no logs of level {} or higher triggered on {}",
                __xlate_log_level_name(__level),
                __target_name
            ),
            None,
        );
    }
    __XlateLogsContext {
        output: __output,
        records: __records
            .into_iter()
            .map(|(__lvl, __name, __msg)| __XlateLogRecord {
                levelno: __lvl,
                levelname: __xlate_log_level_name(__lvl),
                name: __name,
                msg: __msg,
            })
            .collect(),
    }
}
fn __xlate_check_warns(
    __res: Result<(), (String, String)>,
    __warnings: Vec<__XlateWarning>,
    __expected: &str,
    __regex: Option<String>,
    __long: bool,
    __msg: Option<String>,
) -> __XlateWarnContext {
    if let Err((__kind, __text)) = __res {
        __xlate_raise(&__kind, __text);
    }
    let __found = __warnings
        .iter()
        .find(|__w| __xlate_warning_matches(&__w.category, __expected));
    match __found {
        None => {
            __xlate_assert_fail(__long, format!("{} not triggered", __expected), __msg);
        }
        Some(__w) => {
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__w.message) {
                    __xlate_assert_fail(
                        __long,
                        format!("{:?} does not match {:?}", __pattern, __w.message),
                        __msg,
                    );
                }
            }
            __XlateWarnContext {
                warning: __w.clone(),
                filename: String::new(),
                lineno: 0,
            }
        }
    }
}

fn __xlate_assert_count_eq(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    let __xs = match &__a {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        _ => vec![__a.clone()],
    };
    let __ys = match &__b {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        _ => vec![__b.clone()],
    };
    let mut __distinct: Vec<__XlatePyVal> = Vec::new();
    for __x in __xs.iter().chain(__ys.iter()) {
        if !__distinct.iter().any(|__d| __xlate_py_eq(__d, __x)) {
            __distinct.push(__x.clone());
        }
    }
    let mut __lines: Vec<String> = Vec::new();
    for __d in &__distinct {
        let __c1 = __xs.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        let __c2 = __ys.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        if __c1 != __c2 {
            __lines.push(format!(
                "First has {}, Second has {}:  {}",
                __c1,
                __c2,
                __xlate_py_repr(__d)
            ));
        }
    }
    if !__lines.is_empty() {
        __xlate_assert_fail(
            __long,
            format!("Element counts were not equal:\n{}", __lines.join("\n")),
            __msg,
        );
    }
}

// import io (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import types (SimpleNamespace mapped)

// import unittest (mapped)

// UNIMPLEMENTED: from unittest import mock is unsupported (tests/test_omikuji.py:18:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (tests/test_omikuji.py:24:0)

// project import `core.general.omikuji` resolved via crate::

// project import `core.general.omikuji` resolved via crate::

pub use crate::core::general::omikuji::store::OmikujiStore;

pub struct _FixedRoll {
    pub roll: Option<Value>,
}
impl _FixedRoll {
    pub fn new(roll: Value) -> Self {
        let mut __this = Self { roll: None };
        __this.roll = Some(roll);
        __this
    }
    pub fn randint<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `randint` has unannotated parameter `a`")
    }
}

pub struct RankWeightsTest {
    pub __base: __XlateTestCase,
}
impl RankWeightsTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_weights_sum_to_100" => __xlate_catch(|| {
                            self.test_weights_sum_to_100();
                        }),
                        "test_rank_boundaries" => __xlate_catch(|| {
                            self.test_rank_boundaries();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_weights_sum_to_100(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Int((F.RANK_WEIGHTS.into_iter().sum::<i64>()) as i128),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((F.RANKS).len() as i64) as i128),
            __XlatePyVal::Int((12) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((F.RANK_WEIGHTS).len() as i64) as i128),
            __XlatePyVal::Int((12) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉"),
            (12, "大吉"),
            (13, "中吉"),
            (30, "中吉"),
            (31, "小吉"),
            (46, "小吉"),
            (47, "吉"),
            (66, "吉"),
            (67, "半吉"),
            (72, "半吉"),
            (73, "末吉"),
            (81, "末吉"),
            (82, "末小吉"),
            (84, "末小吉"),
            (85, "凶"),
            (92, "凶"),
            (93, "小凶"),
            (95, "小凶"),
            (96, "半凶"),
            (97, "半凶"),
            (98, "末凶"),
            (99, "末凶"),
            (100, "大凶"),
        ];
        for (roll, expected) in boundaries {
            // UNIMPLEMENTED: subTest parameter type cannot be proven (tests/test_omikuji.py:58:12)
        }
    }
}

pub struct PoolCoverageTest {
    pub __base: __XlateTestCase,
}
impl PoolCoverageTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_all_ranks_have_full_pools" => __xlate_catch(|| {
                            self.test_all_ranks_have_full_pools();
                        }),
                        "test_text_lengths_fit_the_slip_layout" => __xlate_catch(|| {
                            self.test_text_lengths_fit_the_slip_layout();
                        }),
                        "test_bad_ranks_have_no_contradictory_texts" => __xlate_catch(|| {
                            self.test_bad_ranks_have_no_contradictory_texts();
                        }),
                        "test_daikichi_has_no_negative_texts" => __xlate_catch(|| {
                            self.test_daikichi_has_no_negative_texts();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_all_ranks_have_full_pools(&mut self) {
        for rank in F.RANKS {
            // UNIMPLEMENTED: variable(s) assigned inside `with self.subTest` (name, pools) escape into enclosing scope (tests/test_omikuji.py:65:12)
        }
    }
    pub fn test_text_lengths_fit_the_slip_layout(&mut self) {
        for rank in F.RANKS {
            for (name, texts) in F.ITEM_FORTUNES[rank].iter() {
                for text in texts {
                    __xlate_assert_cmp(
                        __XlatePyVal::Int(((text).len() as i64) as i128),
                        __XlatePyVal::Int((15) as i128),
                        "less_equal",
                        self.__base.long_message,
                        Some(format!("{}", (rank, name, text))),
                    );
                }
            }
            for (kami, shimo) in F.WAKA[rank] {
                for part in (kami, shimo) {
                    let mut visible = part.replace(" ", "").replace("　", "");
                    __xlate_assert_cmp(
                        __XlatePyVal::Int(((visible).len() as i64) as i128),
                        __XlatePyVal::Int((16) as i128),
                        "less_equal",
                        self.__base.long_message,
                        Some(format!("{}", (rank, part))),
                    );
                }
            }
            for summary in F.SUMMARIES[rank] {
                __xlate_assert_cmp(
                    __XlatePyVal::Int(((summary).len() as i64) as i128),
                    __XlatePyVal::Int((45) as i128),
                    "less_equal",
                    self.__base.long_message,
                    Some(format!("{}", (rank, summary))),
                );
            }
        }
    }
    pub fn test_bad_ranks_have_no_contradictory_texts(&mut self) {
        let mut bad_ranks = ("凶", "小凶", "半凶", "末凶", "大凶");
        for rank in bad_ranks.into_iter() {
            for (name, texts) in F.ITEM_FORTUNES[rank].iter() {
                for text in texts {
                    todo!("UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison");
                    todo!("UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison");
                    todo!("UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison");
                }
            }
            todo!("UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_daikichi_has_no_negative_texts(&mut self) {
        let mut negatives = ("叶わない", "来ない", "出ない", "控えよ", "諦め");
        for (name, texts) in F.ITEM_FORTUNES["大吉"].iter() {
            for text in texts {
                for word in negatives.into_iter() {
                    todo!("UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison");
                }
            }
        }
    }
}

// UNIMPLEMENTED: class DailyFixTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_omikuji.py:106:0)

// UNIMPLEMENTED: class UnlimitedUserTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_omikuji.py:148:0)

pub struct RenderTest {
    pub __base: __XlateTestCase,
}
impl RenderTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_kanji_numbers" => __xlate_catch(|| {
                            self.test_kanji_numbers();
                        }),
                        "test_render_every_rank" => __xlate_catch(|| {
                            self.test_render_every_rank();
                        }),
                        "test_longest_items_do_not_reach_footer" => __xlate_catch(|| {
                            self.test_longest_items_do_not_reach_footer();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_kanji_numbers(&mut self) {
        let mut cases = HashMap::from([
            (1, "一"),
            (7, "七"),
            (10, "十"),
            (11, "十一"),
            (20, "二十"),
            (23, "二十三"),
            (99, "九十九"),
            (100, "百"),
        ]);
        for (number, expected) in cases.as_object().unwrap().iter() {
            let __ut_label_2 = vec![format!(
                "number={}",
                __xlate_py_repr(&__XlatePyVal::Str(number.to_string()))
            )]
            .join(", ");
            let __ut_res_1 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        crate::core::general::omikuji::render::kanji_number(number).to_string(),
                    ),
                    __xlate_py_from_json(expected),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_1 {
                if __kind == "AssertionError" {
                    self.__base.sub_failures.push((__ut_label_2, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_render_every_rank(&mut self) {
        for rank in F.RANKS {
            let mut pools = F.ITEM_FORTUNES[rank];
            let mut fortune = crate::core::general::omikuji::fortunes::Fortune::new(
                100,
                rank,
                F.WAKA[rank][0 as usize],
                F.SUMMARIES[rank][0 as usize],
                F.ITEMS
                    .into_iter()
                    .map(|name| (name, pools[name][0 as usize]))
                    .into_iter()
                    .collect::<Vec<_>>(),
                "normal",
            );
            let mut data = crate::core::general::omikuji::render::render_omikuji_png(fortune);
            // UNIMPLEMENTED: variable(s) assigned inside `with self.subTest` (img) escape into enclosing scope (tests/test_omikuji.py:212:12)
        }
    }
    pub fn test_longest_items_do_not_reach_footer(&mut self) {
        let mut pools = F.ITEM_FORTUNES["大凶"];
        let mut fortune = crate::core::general::omikuji::fortunes::Fortune::new(
            23,
            "大凶",
            F.WAKA["大凶"][0 as usize],
            F.SUMMARIES["大凶"][0 as usize],
            F.ITEMS
                .into_iter()
                .map(|name| (name, max(pools[name])))
                .into_iter()
                .collect::<Vec<_>>(),
            "normal",
        );
        let mut img = Image
            .open(
                io.BytesIO(crate::core::general::omikuji::render::render_omikuji_png(
                    fortune,
                )),
            )
            .convert("RGB");
        // UNIMPLEMENTED: function `is_ink` has unannotated parameter(s): px (tests/test_omikuji.py:229:8)
        let mut invaded =
            todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

// UNIMPLEMENTED: function `_fake_message` has unannotated parameter(s): guild_id, user_id, content, bot, webhook_id, dm (tests/test_omikuji.py:237:0)

pub struct TriggerTest {
    pub __base: __XlateTestCase,
    pub _tmp: Option<Value>,
    pub now: Vec<f64>,
    pub cog: Option<Value>,
}
impl TriggerTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _tmp: None,
            now: Vec::new(),
            cog: None,
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "_dispatch" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self._dispatch(
                                    todo!("UNIMPLEMENTED: cleanup method argument"),
                                    todo!("UNIMPLEMENTED: cleanup method argument"),
                                ))
                                .await;
                            });
                        }),
                        "test_ja_guild_trigger_posts_result" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_ja_guild_trigger_posts_result()).await;
                            });
                        }),
                        "test_bot_fixer_blocked_guild_does_not_trigger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_bot_fixer_blocked_guild_does_not_trigger()).await;
                            });
                        }),
                        "test_non_ja_guild_does_not_trigger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_non_ja_guild_does_not_trigger()).await;
                            });
                        }),
                        "test_bot_author_does_not_trigger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_bot_author_does_not_trigger()).await;
                            });
                        }),
                        "test_webhook_does_not_trigger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_webhook_does_not_trigger()).await;
                            });
                        }),
                        "test_dm_does_not_trigger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_dm_does_not_trigger()).await;
                            });
                        }),
                        "test_no_trigger_phrase_no_post" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_no_trigger_phrase_no_post()).await;
                            });
                        }),
                        "test_exempt_user_can_trigger_repeatedly" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_exempt_user_can_trigger_repeatedly()).await;
                            });
                        }),
                        "test_cooldown_blocks_repeat_and_same_image_after" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_cooldown_blocks_repeat_and_same_image_after()).await;
                            });
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub async fn __xlate_run_cleanups_async(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "_dispatch" => {
                            __xlate_catch_future(async {
                                (self._dispatch(
                                    todo!("UNIMPLEMENTED: cleanup method argument"),
                                    todo!("UNIMPLEMENTED: cleanup method argument"),
                                ))
                                .await;
                            })
                            .await
                        }
                        "test_ja_guild_trigger_posts_result" => {
                            __xlate_catch_future(async {
                                (self.test_ja_guild_trigger_posts_result()).await;
                            })
                            .await
                        }
                        "test_bot_fixer_blocked_guild_does_not_trigger" => {
                            __xlate_catch_future(async {
                                (self.test_bot_fixer_blocked_guild_does_not_trigger()).await;
                            })
                            .await
                        }
                        "test_non_ja_guild_does_not_trigger" => {
                            __xlate_catch_future(async {
                                (self.test_non_ja_guild_does_not_trigger()).await;
                            })
                            .await
                        }
                        "test_bot_author_does_not_trigger" => {
                            __xlate_catch_future(async {
                                (self.test_bot_author_does_not_trigger()).await;
                            })
                            .await
                        }
                        "test_webhook_does_not_trigger" => {
                            __xlate_catch_future(async {
                                (self.test_webhook_does_not_trigger()).await;
                            })
                            .await
                        }
                        "test_dm_does_not_trigger" => {
                            __xlate_catch_future(async {
                                (self.test_dm_does_not_trigger()).await;
                            })
                            .await
                        }
                        "test_no_trigger_phrase_no_post" => {
                            __xlate_catch_future(async {
                                (self.test_no_trigger_phrase_no_post()).await;
                            })
                            .await
                        }
                        "test_exempt_user_can_trigger_repeatedly" => {
                            __xlate_catch_future(async {
                                (self.test_exempt_user_can_trigger_repeatedly()).await;
                            })
                            .await
                        }
                        "test_cooldown_blocks_repeat_and_same_image_after" => {
                            __xlate_catch_future(async {
                                (self.test_cooldown_blocks_repeat_and_same_image_after()).await;
                            })
                            .await
                        }
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._tmp = Some(serde_json::json!(tempfile.TemporaryDirectory()));
        // UNIMPLEMENTED: project import `core.general.omikuji.cog` has unresolved symbol(s): OmikujiCog (tests/test_omikuji.py:257:8)
        self.now = vec![1000.0];
        self.cog = Some(serde_json::json!(OmikujiCog()));
    }
    pub fn tearDown(&mut self) {
        self._tmp.cleanup();
    }
    pub async fn _dispatch<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_dispatch` has unannotated parameter `message`")
    }
    pub async fn test_ja_guild_trigger_posts_result(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", false, (), false);
        (self._dispatch(message)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((replies).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
    }
    pub async fn test_bot_fixer_blocked_guild_does_not_trigger(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", false, (), false);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_omikuji.py:282:8)
        guard.assert_awaited_once();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_non_ja_guild_does_not_trigger(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", false, (), false);
        (self._dispatch(message)).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_bot_author_does_not_trigger(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", true, (), false);
        (self._dispatch(message)).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_webhook_does_not_trigger(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", false, 999, false);
        (self._dispatch(message)).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_dm_does_not_trigger(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", false, (), true);
        (self._dispatch(message)).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_no_trigger_phrase_no_post(&mut self) {
        let (mut message, mut replies) = _fake_message(111, 222, "こんにちは", false, (), false);
        (self._dispatch(message)).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_exempt_user_can_trigger_repeatedly(&mut self) {
        let (mut message, mut replies) = _fake_message(
            111,
            1320705325686587408,
            "おみくじ引きたい",
            false,
            (),
            false,
        );
        (self._dispatch(message)).await;
        (self._dispatch(message)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((replies).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_cooldown_blocks_repeat_and_same_image_after(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", false, (), false);
        (self._dispatch(message)).await;
        (self._dispatch(message)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((replies).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_index(&self.now, 0 as i64) += 31;
        (self._dispatch(message)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((replies).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        let mut first_bytes = replies[0 as usize]["file"].fp.getvalue();
        let mut second_bytes = replies[1 as usize]["file"].fp.getvalue();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

pub struct PanelTest {
    pub __base: __XlateTestCase,
}
impl PanelTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_panel_posts_publicly_then_cooldown_is_ephemeral" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_panel_posts_publicly_then_cooldown_is_ephemeral())
                                        .await;
                                });
                            })
                        }
                        "test_exempt_user_panel_is_not_cooldowned" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_exempt_user_panel_is_not_cooldowned()).await;
                            });
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub async fn __xlate_run_cleanups_async(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_panel_posts_publicly_then_cooldown_is_ephemeral" => {
                            __xlate_catch_future(async {
                                (self.test_panel_posts_publicly_then_cooldown_is_ephemeral()).await;
                            })
                            .await
                        }
                        "test_exempt_user_panel_is_not_cooldowned" => {
                            __xlate_catch_future(async {
                                (self.test_exempt_user_panel_is_not_cooldowned()).await;
                            })
                            .await
                        }
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub async fn test_panel_posts_publicly_then_cooldown_is_ephemeral(&mut self) {
        // UNIMPLEMENTED: project import `core.general.omikuji.cog` has unresolved symbol(s): OmikujiCog (tests/test_omikuji.py:335:8)
        let mut tmp = tempfile.TemporaryDirectory();
        todo!("UNIMPLEMENTED: addCleanup: addCleanup callable form is unsupported");
        let mut cog = OmikujiCog();
        let mut sent = vec![];
        pub struct _Response {}
        impl _Response {
            pub async fn send_message(&self, args: Vec<Value>, kwargs: HashMap<String, Value>) {
                if !(args).is_empty() {
                    kwargs.insert("content", __xlate_index(&args, 0 as i64));
                }
                sent.push(kwargs);
            }
        }
        let mut interaction = __XlateNamespace::new(vec![
            ("guild_id".to_string(), serde_json::json!(111)),
            (
                "user".to_string(),
                serde_json::json!(__XlateNamespace::new(vec![
                    ("id".to_string(), serde_json::json!(222)),
                    ("display_name".to_string(), serde_json::json!("テスト"))
                ])),
            ),
            ("response".to_string(), serde_json::json!(_Response())),
        ]);
        (cog.open_panel(interaction)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((sent).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        (cog.open_panel(interaction)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((sent).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub async fn test_exempt_user_panel_is_not_cooldowned(&mut self) {
        // UNIMPLEMENTED: project import `core.general.omikuji.cog` has unresolved symbol(s): OmikujiCog (tests/test_omikuji.py:366:8)
        let mut tmp = tempfile.TemporaryDirectory();
        todo!("UNIMPLEMENTED: addCleanup: addCleanup callable form is unsupported");
        let mut cog = OmikujiCog();
        let mut sent = vec![];
        pub struct _Response {}
        impl _Response {
            pub async fn send_message(&self, args: Vec<Value>, kwargs: HashMap<String, Value>) {
                if !(args).is_empty() {
                    kwargs.insert("content", __xlate_index(&args, 0 as i64));
                }
                sent.push(kwargs);
            }
        }
        let mut interaction = __XlateNamespace::new(vec![
            ("guild_id".to_string(), serde_json::json!(111)),
            (
                "user".to_string(),
                serde_json::json!(__XlateNamespace::new(vec![
                    ("id".to_string(), serde_json::json!(1320705325686587408)),
                    ("display_name".to_string(), serde_json::json!("本人"))
                ])),
            ),
            ("response".to_string(), serde_json::json!(_Response())),
        ]);
        (cog.open_panel(interaction)).await;
        (cog.open_panel(interaction)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((sent).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
    }
}

pub struct FormatWeightsTest {
    pub __base: __XlateTestCase,
}
impl FormatWeightsTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_format_weights_sum_to_100" => __xlate_catch(|| {
                            self.test_format_weights_sum_to_100();
                        }),
                        "test_format_boundaries" => __xlate_catch(|| {
                            self.test_format_boundaries();
                        }),
                        "test_each_format_rank_table_sums_to_100" => __xlate_catch(|| {
                            self.test_each_format_rank_table_sums_to_100();
                        }),
                        "test_luxury_rank_boundaries" => __xlate_catch(|| {
                            self.test_luxury_rank_boundaries();
                        }),
                        "test_luxury_never_picks_zero_weight_ranks" => __xlate_catch(|| {
                            self.test_luxury_never_picks_zero_weight_ranks();
                        }),
                        "test_gaming_rank_boundaries" => __xlate_catch(|| {
                            self.test_gaming_rank_boundaries();
                        }),
                        "test_gaming_never_picks_suekyou" => __xlate_catch(|| {
                            self.test_gaming_never_picks_suekyou();
                        }),
                        "test_spicy_rank_boundaries" => __xlate_catch(|| {
                            self.test_spicy_rank_boundaries();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_format_weights_sum_to_100(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((F.FORMAT_WEIGHTS).len() as i64) as i128),
            __XlatePyVal::Int(((F.FORMATS).len() as i64) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((F.FORMAT_WEIGHTS.into_iter().sum::<i64>()) as i128),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_format_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "normal"),
            (55, "normal"),
            (56, "luxury"),
            (70, "luxury"),
            (71, "spicy"),
            (95, "spicy"),
            (96, "gaming"),
            (100, "gaming"),
        ];
        for (roll, expected) in boundaries {
            // UNIMPLEMENTED: subTest parameter type cannot be proven (tests/test_omikuji.py:413:12)
        }
    }
    pub fn test_each_format_rank_table_sums_to_100(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        for fmt in F.FORMATS {
            let mut weights = F.FORMAT_RANK_WEIGHTS[fmt];
            __xlate_assert_eq(
                __XlatePyVal::Int(((weights).len() as i64) as i128),
                __XlatePyVal::Int(((F.RANKS).len() as i64) as i128),
                self.__base.long_message,
                Some(format!("{}", fmt)),
            );
            __xlate_assert_eq(
                __XlatePyVal::Int((weights.into_iter().sum::<i64>()) as i128),
                __XlatePyVal::Int((100) as i128),
                self.__base.long_message,
                Some(format!("{}", fmt)),
            );
        }
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_luxury_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉"),
            (22, "大吉"),
            (23, "中吉"),
            (44, "中吉"),
            (45, "小吉"),
            (62, "小吉"),
            (63, "吉"),
            (84, "吉"),
            (85, "半吉"),
            (89, "半吉"),
            (90, "末吉"),
            (95, "末吉"),
            (96, "末小吉"),
            (97, "末小吉"),
            (98, "凶"),
            (99, "凶"),
            (100, "小凶"),
        ];
        for (roll, expected) in boundaries {
            // UNIMPLEMENTED: subTest parameter type cannot be proven (tests/test_omikuji.py:434:12)
        }
    }
    pub fn test_luxury_never_picks_zero_weight_ranks(&mut self) {
        for roll in 1..101 {
            todo!("UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_gaming_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉"),
            (18, "大吉"),
            (19, "中吉"),
            (38, "中吉"),
            (39, "小吉"),
            (54, "小吉"),
            (55, "吉"),
            (76, "吉"),
            (77, "半吉"),
            (82, "半吉"),
            (83, "末吉"),
            (90, "末吉"),
            (91, "末小吉"),
            (93, "末小吉"),
            (94, "凶"),
            (97, "凶"),
            (98, "小凶"),
            (99, "半凶"),
            (100, "大凶"),
        ];
        for (roll, expected) in boundaries {
            // UNIMPLEMENTED: subTest parameter type cannot be proven (tests/test_omikuji.py:452:12)
        }
    }
    pub fn test_gaming_never_picks_suekyou(&mut self) {
        for roll in 1..101 {
            todo!("UNIMPLEMENTED: assertNotEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_spicy_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉"),
            (4, "大吉"),
            (5, "中吉"),
            (12, "中吉"),
            (13, "小吉"),
            (22, "小吉"),
            (23, "吉"),
            (38, "吉"),
            (39, "半吉"),
            (46, "半吉"),
            (47, "末吉"),
            (58, "末吉"),
            (59, "末小吉"),
            (64, "末小吉"),
            (65, "凶"),
            (80, "凶"),
            (81, "小凶"),
            (87, "小凶"),
            (88, "半凶"),
            (92, "半凶"),
            (93, "末凶"),
            (96, "末凶"),
            (97, "大凶"),
            (100, "大凶"),
        ];
        for (roll, expected) in boundaries {
            // UNIMPLEMENTED: subTest parameter type cannot be proven (tests/test_omikuji.py:470:12)
        }
    }
}

pub struct FormatStorageTest {
    pub __base: __XlateTestCase,
}
impl FormatStorageTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_fortune" => __xlate_catch(|| {
                            self._fortune(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_draw_includes_a_format" => __xlate_catch(|| {
                            self.test_draw_includes_a_format();
                        }),
                        "test_seeded_draws_cover_all_formats" => __xlate_catch(|| {
                            self.test_seeded_draws_cover_all_formats();
                        }),
                        "test_round_trip_preserves_format" => __xlate_catch(|| {
                            self.test_round_trip_preserves_format();
                        }),
                        "test_legacy_record_without_format_is_normal" => __xlate_catch(|| {
                            self.test_legacy_record_without_format_is_normal();
                        }),
                        "test_unknown_format_falls_back_to_normal" => __xlate_catch(|| {
                            self.test_unknown_format_falls_back_to_normal();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn _fortune<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_fortune` has unannotated parameter `fmt`")
    }
    pub fn test_draw_includes_a_format(&mut self) {
        let mut fortune = F.draw_fortune(F.seeded_rng(1, 2, "2026-11-09"));
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
    }
    pub fn test_seeded_draws_cover_all_formats(&mut self) {
        let mut seen = (0..300)
            .collect::<Vec<i64>>()
            .into_iter()
            .map(|user| F.draw_fortune(F.seeded_rng(1, user, "2026-11-09")).format)
            .collect::<std::collections::HashSet<_>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_round_trip_preserves_format(&mut self) {
        for fmt in F.FORMATS {
            let mut fortune = self._fortune(fmt);
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_legacy_record_without_format_is_normal(&mut self) {
        let mut raw = self._fortune("luxury").to_dict();
        // UNIMPLEMENTED: statement Delete is not supported in v1 (tests/test_omikuji.py:501:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_unknown_format_falls_back_to_normal(&mut self) {
        let mut raw = self._fortune("luxury").to_dict();
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_omikuji.py:506:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

// UNIMPLEMENTED: class FormatDailyFixTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_omikuji.py:510:0)

pub struct RenderFormatTest {
    pub __base: __XlateTestCase,
}
impl RenderFormatTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_fortune" => __xlate_catch(|| {
                            self._fortune(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_render_every_format" => __xlate_catch(|| {
                            self.test_render_every_format();
                        }),
                        "test_luxury_header_differs_from_normal" => __xlate_catch(|| {
                            self.test_luxury_header_differs_from_normal();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn _fortune<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_fortune` has unannotated parameter `fmt`")
    }
    pub fn test_render_every_format(&mut self) {
        let mut expected_paper = HashMap::from([
            ("normal".to_string(), (247, 242, 231)),
            ("luxury".to_string(), (36, 28, 20)),
            ("spicy".to_string(), (252, 252, 250)),
            ("gaming".to_string(), (247, 242, 231)),
        ]);
        for fmt in F.FORMATS {
            for rank in ("大吉", "大凶").into_iter() {
                let mut data = crate::core::general::omikuji::render::render_omikuji_png(
                    self._fortune(fmt, rank),
                );
                // UNIMPLEMENTED: variable(s) assigned inside `with self.subTest` (img) escape into enclosing scope (tests/test_omikuji.py:559:16)
            }
        }
    }
    pub fn test_luxury_header_differs_from_normal(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

pub struct RenderGamingTest {
    pub __base: __XlateTestCase,
}
impl RenderGamingTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_fortune" => __xlate_catch(|| {
                            self._fortune(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_gaming_renders_animated_gif" => __xlate_catch(|| {
                            self.test_gaming_renders_animated_gif();
                        }),
                        "test_other_formats_stay_png" => __xlate_catch(|| {
                            self.test_other_formats_stay_png();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn _fortune<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_fortune` has unannotated parameter `fmt`")
    }
    pub fn test_gaming_renders_animated_gif(&mut self) {
        let (mut data, mut filename) =
            crate::core::general::omikuji::render::render_omikuji_image(self._fortune("gaming"));
        __xlate_assert_eq(
            __XlatePyVal::Str(filename.to_string()),
            __XlatePyVal::Str("omikuji.gif".to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool(data.starts_with(&vec![71u8, 73u8, 70u8, 56u8])),
            self.__base.long_message,
            None,
        );
        let mut img = Image.open(io.BytesIO(data));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        img.seek(0);
        let mut first = img.convert("RGB").getpixel((29, 990));
        img.seek(__floordiv(
            crate::core::general::omikuji::render::GAMING_FRAMES,
            2,
        ));
        let mut middle = img.convert("RGB").getpixel((29, 990));
        todo!("UNIMPLEMENTED: assertNotEqual: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertGreater: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertLess: argument type cannot be proven for assertion comparison");
    }
    pub fn test_other_formats_stay_png(&mut self) {
        for fmt in ("normal", "luxury", "spicy").into_iter() {
            let (mut data, mut filename) =
                crate::core::general::omikuji::render::render_omikuji_image(self._fortune(fmt));
            // UNIMPLEMENTED: subTest parameter type cannot be proven (tests/test_omikuji.py:606:12)
        }
    }
}

pub struct RegistryTest {
    pub __base: __XlateTestCase,
}
impl RegistryTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_omikuji_is_registered_in_fortune_genre" => __xlate_catch(|| {
                            self.test_omikuji_is_registered_in_fortune_genre();
                        }),
                        "test_cog_module_loads" => __xlate_catch(|| {
                            self.test_cog_module_loads();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_omikuji_is_registered_in_fortune_genre(&mut self) {
        // project import `core.general` resolved via crate::
        use crate::core::general::common::GENERAL_GENRES;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        let mut spec =
            crate::core::general::action_registry::default_registry().get("general:omikuji");
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_cog_module_loads(&mut self) {
        // UNIMPLEMENTED: project import `core.general.omikuji.cog` has unresolved symbol(s): OmikujiCog (tests/test_omikuji.py:623:8)
        // UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_omikuji.py:624:8)
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = std::path::Path::new(
            &std::path::Path::new(&__xlate_abspath(&std::path::PathBuf::from(file!())))
                .parent()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
        .parent()
        .map(|__s| __s.to_string_lossy().into_owned())
        .unwrap_or_default();
        if !Vec::<String>::new().contains(&ROOT) {
            {
                let _ = 0;
                let _ = ROOT;
            };
        }
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(
                    &__ut_opts,
                    &__ut_name,
                    "tests.test_omikuji",
                    &[
                        (
                            "RankWeightsTest",
                            &["test_rank_boundaries", "test_weights_sum_to_100"],
                        ),
                        (
                            "PoolCoverageTest",
                            &[
                                "test_all_ranks_have_full_pools",
                                "test_bad_ranks_have_no_contradictory_texts",
                                "test_daikichi_has_no_negative_texts",
                                "test_text_lengths_fit_the_slip_layout",
                            ],
                        ),
                        (
                            "RenderTest",
                            &[
                                "test_kanji_numbers",
                                "test_longest_items_do_not_reach_footer",
                                "test_render_every_rank",
                            ],
                        ),
                        (
                            "TriggerTest",
                            &[
                                "test_bot_author_does_not_trigger",
                                "test_bot_fixer_blocked_guild_does_not_trigger",
                                "test_cooldown_blocks_repeat_and_same_image_after",
                                "test_dm_does_not_trigger",
                                "test_exempt_user_can_trigger_repeatedly",
                                "test_ja_guild_trigger_posts_result",
                                "test_no_trigger_phrase_no_post",
                                "test_non_ja_guild_does_not_trigger",
                                "test_webhook_does_not_trigger",
                            ],
                        ),
                        (
                            "PanelTest",
                            &[
                                "test_exempt_user_panel_is_not_cooldowned",
                                "test_panel_posts_publicly_then_cooldown_is_ephemeral",
                            ],
                        ),
                        (
                            "FormatWeightsTest",
                            &[
                                "test_each_format_rank_table_sums_to_100",
                                "test_format_boundaries",
                                "test_format_weights_sum_to_100",
                                "test_gaming_never_picks_suekyou",
                                "test_gaming_rank_boundaries",
                                "test_luxury_never_picks_zero_weight_ranks",
                                "test_luxury_rank_boundaries",
                                "test_spicy_rank_boundaries",
                            ],
                        ),
                        (
                            "FormatStorageTest",
                            &[
                                "test_draw_includes_a_format",
                                "test_legacy_record_without_format_is_normal",
                                "test_round_trip_preserves_format",
                                "test_seeded_draws_cover_all_formats",
                                "test_unknown_format_falls_back_to_normal",
                            ],
                        ),
                        (
                            "RenderFormatTest",
                            &[
                                "test_luxury_header_differs_from_normal",
                                "test_render_every_format",
                            ],
                        ),
                        (
                            "RenderGamingTest",
                            &[
                                "test_gaming_renders_animated_gif",
                                "test_other_formats_stay_png",
                            ],
                        ),
                        (
                            "RegistryTest",
                            &[
                                "test_cog_module_loads",
                                "test_omikuji_is_registered_in_fortune_genre",
                            ],
                        ),
                    ],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_omikuji");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatStorageTest",
                "test_draw_includes_a_format",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatStorageTest",
                "test_legacy_record_without_format_is_normal",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatStorageTest",
                "test_round_trip_preserves_format",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatStorageTest",
                "test_seeded_draws_cover_all_formats",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatStorageTest",
                "test_unknown_format_falls_back_to_normal",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatStorageTest",
                        "test_draw_includes_a_format",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_draw_includes_a_format (tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_draw_includes_a_format (tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format)", "tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatStorageTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_draw_includes_a_format();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_draw_includes_a_format (tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format)", "tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatStorageTest",
                        "test_legacy_record_without_format_is_normal",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_legacy_record_without_format_is_normal (tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_legacy_record_without_format_is_normal (tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal)", "tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatStorageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_legacy_record_without_format_is_normal();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_legacy_record_without_format_is_normal (tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal)", "tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatStorageTest",
                        "test_round_trip_preserves_format",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_round_trip_preserves_format (tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_round_trip_preserves_format (tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format)", "tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatStorageTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_round_trip_preserves_format();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_round_trip_preserves_format (tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format)", "tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatStorageTest",
                        "test_seeded_draws_cover_all_formats",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_seeded_draws_cover_all_formats (tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_seeded_draws_cover_all_formats (tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats)", "tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatStorageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_seeded_draws_cover_all_formats();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_seeded_draws_cover_all_formats (tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats)", "tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatStorageTest",
                        "test_unknown_format_falls_back_to_normal",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unknown_format_falls_back_to_normal (tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unknown_format_falls_back_to_normal (tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal)", "tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatStorageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_unknown_format_falls_back_to_normal();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_unknown_format_falls_back_to_normal (tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal)", "tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_each_format_rank_table_sums_to_100",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_format_boundaries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_format_weights_sum_to_100",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_gaming_never_picks_suekyou",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_gaming_rank_boundaries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_luxury_never_picks_zero_weight_ranks",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_luxury_rank_boundaries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_spicy_rank_boundaries",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_each_format_rank_table_sums_to_100",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_each_format_rank_table_sums_to_100 (tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_each_format_rank_table_sums_to_100 (tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100)", "tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_each_format_rank_table_sums_to_100();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_each_format_rank_table_sums_to_100 (tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100)", "tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_format_boundaries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_boundaries (tests.test_omikuji.FormatWeightsTest.test_format_boundaries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_boundaries (tests.test_omikuji.FormatWeightsTest.test_format_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_format_boundaries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_format_boundaries"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_format_boundaries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_boundaries (tests.test_omikuji.FormatWeightsTest.test_format_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_format_boundaries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_format_weights_sum_to_100",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_weights_sum_to_100 (tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_weights_sum_to_100 (tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100)", "tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_format_weights_sum_to_100();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_weights_sum_to_100 (tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100)", "tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_gaming_never_picks_suekyou",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gaming_never_picks_suekyou (tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gaming_never_picks_suekyou (tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou)", "tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_gaming_never_picks_suekyou();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_gaming_never_picks_suekyou (tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou)", "tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_gaming_rank_boundaries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gaming_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gaming_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_gaming_rank_boundaries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_gaming_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_luxury_never_picks_zero_weight_ranks",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_never_picks_zero_weight_ranks (tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_never_picks_zero_weight_ranks (tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks)", "tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_luxury_never_picks_zero_weight_ranks();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_luxury_never_picks_zero_weight_ranks (tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks)", "tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_luxury_rank_boundaries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_luxury_rank_boundaries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_luxury_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_spicy_rank_boundaries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_spicy_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_spicy_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_spicy_rank_boundaries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_spicy_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PanelTest",
                "test_exempt_user_panel_is_not_cooldowned",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PanelTest",
                "test_panel_posts_publicly_then_cooldown_is_ephemeral",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PanelTest",
                        "test_exempt_user_panel_is_not_cooldowned",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_exempt_user_panel_is_not_cooldowned (tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_exempt_user_panel_is_not_cooldowned (tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned)", "tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_exempt_user_panel_is_not_cooldowned(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_exempt_user_panel_is_not_cooldowned (tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned)", "tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PanelTest",
                        "test_panel_posts_publicly_then_cooldown_is_ephemeral",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_panel_posts_publicly_then_cooldown_is_ephemeral (tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_panel_posts_publicly_then_cooldown_is_ephemeral (tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral)", "tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_panel_posts_publicly_then_cooldown_is_ephemeral(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_panel_posts_publicly_then_cooldown_is_ephemeral (tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral)", "tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PoolCoverageTest",
                "test_all_ranks_have_full_pools",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PoolCoverageTest",
                "test_bad_ranks_have_no_contradictory_texts",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PoolCoverageTest",
                "test_daikichi_has_no_negative_texts",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PoolCoverageTest",
                "test_text_lengths_fit_the_slip_layout",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PoolCoverageTest",
                        "test_all_ranks_have_full_pools",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_all_ranks_have_full_pools (tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_all_ranks_have_full_pools (tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools)", "tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PoolCoverageTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_all_ranks_have_full_pools();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_all_ranks_have_full_pools (tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools)", "tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PoolCoverageTest",
                        "test_bad_ranks_have_no_contradictory_texts",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_bad_ranks_have_no_contradictory_texts (tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_bad_ranks_have_no_contradictory_texts (tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts)", "tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PoolCoverageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_bad_ranks_have_no_contradictory_texts();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_bad_ranks_have_no_contradictory_texts (tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts)", "tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PoolCoverageTest",
                        "test_daikichi_has_no_negative_texts",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_daikichi_has_no_negative_texts (tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_daikichi_has_no_negative_texts (tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts)", "tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PoolCoverageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_daikichi_has_no_negative_texts();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_daikichi_has_no_negative_texts (tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts)", "tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PoolCoverageTest",
                        "test_text_lengths_fit_the_slip_layout",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_text_lengths_fit_the_slip_layout (tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_text_lengths_fit_the_slip_layout (tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout)", "tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PoolCoverageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_text_lengths_fit_the_slip_layout();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_text_lengths_fit_the_slip_layout (tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout)", "tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RankWeightsTest",
                "test_rank_boundaries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RankWeightsTest",
                "test_weights_sum_to_100",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RankWeightsTest",
                        "test_rank_boundaries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rank_boundaries (tests.test_omikuji.RankWeightsTest.test_rank_boundaries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rank_boundaries (tests.test_omikuji.RankWeightsTest.test_rank_boundaries)", "tests.test_omikuji.RankWeightsTest.test_rank_boundaries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RankWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RankWeightsTest.test_rank_boundaries".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_rank_boundaries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_rank_boundaries (tests.test_omikuji.RankWeightsTest.test_rank_boundaries)", "tests.test_omikuji.RankWeightsTest.test_rank_boundaries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RankWeightsTest",
                        "test_weights_sum_to_100",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_weights_sum_to_100 (tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_weights_sum_to_100 (tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100)", "tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RankWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_weights_sum_to_100();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_weights_sum_to_100 (tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100)", "tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RegistryTest",
                "test_cog_module_loads",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RegistryTest",
                "test_omikuji_is_registered_in_fortune_genre",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RegistryTest",
                        "test_cog_module_loads",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_cog_module_loads (tests.test_omikuji.RegistryTest.test_cog_module_loads)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_cog_module_loads (tests.test_omikuji.RegistryTest.test_cog_module_loads)", "tests.test_omikuji.RegistryTest.test_cog_module_loads", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RegistryTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RegistryTest.test_cog_module_loads".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_cog_module_loads();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_cog_module_loads (tests.test_omikuji.RegistryTest.test_cog_module_loads)", "tests.test_omikuji.RegistryTest.test_cog_module_loads", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RegistryTest",
                        "test_omikuji_is_registered_in_fortune_genre",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_omikuji_is_registered_in_fortune_genre (tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_omikuji_is_registered_in_fortune_genre (tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre)", "tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RegistryTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_omikuji_is_registered_in_fortune_genre();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_omikuji_is_registered_in_fortune_genre (tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre)", "tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderFormatTest",
                "test_luxury_header_differs_from_normal",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderFormatTest",
                "test_render_every_format",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderFormatTest",
                        "test_luxury_header_differs_from_normal",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_header_differs_from_normal (tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_header_differs_from_normal (tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal)", "tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_luxury_header_differs_from_normal();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_luxury_header_differs_from_normal (tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal)", "tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderFormatTest",
                        "test_render_every_format",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_render_every_format (tests.test_omikuji.RenderFormatTest.test_render_every_format)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_render_every_format (tests.test_omikuji.RenderFormatTest.test_render_every_format)", "tests.test_omikuji.RenderFormatTest.test_render_every_format", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderFormatTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderFormatTest.test_render_every_format"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_render_every_format();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_render_every_format (tests.test_omikuji.RenderFormatTest.test_render_every_format)", "tests.test_omikuji.RenderFormatTest.test_render_every_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderGamingTest",
                "test_gaming_renders_animated_gif",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderGamingTest",
                "test_other_formats_stay_png",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderGamingTest",
                        "test_gaming_renders_animated_gif",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gaming_renders_animated_gif (tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gaming_renders_animated_gif (tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif)", "tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderGamingTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_gaming_renders_animated_gif();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_gaming_renders_animated_gif (tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif)", "tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderGamingTest",
                        "test_other_formats_stay_png",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_other_formats_stay_png (tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_other_formats_stay_png (tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png)", "tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderGamingTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_other_formats_stay_png();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_other_formats_stay_png (tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png)", "tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderTest",
                "test_kanji_numbers",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderTest",
                "test_longest_items_do_not_reach_footer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderTest",
                "test_render_every_rank",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderTest",
                        "test_kanji_numbers",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test(
                        "test_kanji_numbers (tests.test_omikuji.RenderTest.test_kanji_numbers)",
                    );
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test(
                            "test_kanji_numbers (tests.test_omikuji.RenderTest.test_kanji_numbers)",
                            "tests.test_omikuji.RenderTest.test_kanji_numbers",
                            "skip",
                            "",
                            &__ut_reason,
                            &[],
                            &[],
                        );
                    } else {
                        let mut __ut_case = RenderTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderTest.test_kanji_numbers".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_kanji_numbers();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test(
                            "test_kanji_numbers (tests.test_omikuji.RenderTest.test_kanji_numbers)",
                            "tests.test_omikuji.RenderTest.test_kanji_numbers",
                            __ut_outcome,
                            &__ut_body,
                            &__ut_skip_reason,
                            &__ut_sub,
                            &__ut_extra,
                        );
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderTest",
                        "test_longest_items_do_not_reach_footer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_longest_items_do_not_reach_footer (tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_longest_items_do_not_reach_footer (tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer)", "tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_longest_items_do_not_reach_footer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_longest_items_do_not_reach_footer (tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer)", "tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderTest",
                        "test_render_every_rank",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_render_every_rank (tests.test_omikuji.RenderTest.test_render_every_rank)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_render_every_rank (tests.test_omikuji.RenderTest.test_render_every_rank)", "tests.test_omikuji.RenderTest.test_render_every_rank", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderTest.test_render_every_rank".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_render_every_rank();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_render_every_rank (tests.test_omikuji.RenderTest.test_render_every_rank)", "tests.test_omikuji.RenderTest.test_render_every_rank", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_bot_author_does_not_trigger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_bot_fixer_blocked_guild_does_not_trigger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_cooldown_blocks_repeat_and_same_image_after",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_dm_does_not_trigger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_exempt_user_can_trigger_repeatedly",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_ja_guild_trigger_posts_result",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_no_trigger_phrase_no_post",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_non_ja_guild_does_not_trigger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_webhook_does_not_trigger",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_bot_author_does_not_trigger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_bot_author_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_bot_author_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_bot_author_does_not_trigger(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_bot_author_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_bot_fixer_blocked_guild_does_not_trigger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_bot_fixer_blocked_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_bot_fixer_blocked_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_bot_fixer_blocked_guild_does_not_trigger(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_bot_fixer_blocked_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_cooldown_blocks_repeat_and_same_image_after",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_cooldown_blocks_repeat_and_same_image_after (tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_cooldown_blocks_repeat_and_same_image_after (tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after)", "tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_cooldown_blocks_repeat_and_same_image_after(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_cooldown_blocks_repeat_and_same_image_after (tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after)", "tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_dm_does_not_trigger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_dm_does_not_trigger (tests.test_omikuji.TriggerTest.test_dm_does_not_trigger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_dm_does_not_trigger (tests.test_omikuji.TriggerTest.test_dm_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_dm_does_not_trigger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_dm_does_not_trigger".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_dm_does_not_trigger(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_dm_does_not_trigger (tests.test_omikuji.TriggerTest.test_dm_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_dm_does_not_trigger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_exempt_user_can_trigger_repeatedly",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_exempt_user_can_trigger_repeatedly (tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_exempt_user_can_trigger_repeatedly (tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly)", "tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_exempt_user_can_trigger_repeatedly(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_exempt_user_can_trigger_repeatedly (tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly)", "tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_ja_guild_trigger_posts_result",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ja_guild_trigger_posts_result (tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ja_guild_trigger_posts_result (tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result)", "tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_ja_guild_trigger_posts_result(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_ja_guild_trigger_posts_result (tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result)", "tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_no_trigger_phrase_no_post",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_no_trigger_phrase_no_post (tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_no_trigger_phrase_no_post (tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post)", "tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_no_trigger_phrase_no_post(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_no_trigger_phrase_no_post (tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post)", "tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_non_ja_guild_does_not_trigger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_non_ja_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_non_ja_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_non_ja_guild_does_not_trigger(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_non_ja_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_webhook_does_not_trigger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_webhook_does_not_trigger (tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_webhook_does_not_trigger (tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_webhook_does_not_trigger(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_webhook_does_not_trigger (tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            let __ut_success = __ut_result.summary();
            if true {
                std::process::exit(
                    if __ut_result.tests_run == 0
                        && __ut_result.skipped == 0
                        && __ut_result.failures.is_empty()
                        && __ut_result.errors.is_empty()
                    {
                        5
                    } else if __ut_success {
                        0
                    } else {
                        1
                    },
                );
            }
            __XlateTestProgram {
                result: __XlateTestSummary {
                    success: __ut_success,
                    tests_run: __ut_result.tests_run,
                    failures: __ut_result.failures.len() as i64,
                    errors: __ut_result.errors.len() as i64,
                    skipped: __ut_result.skipped,
                },
            }
        };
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
