//! Tests for the X (FxTwitter / FxEmbed API) source of SNS notify.

use std::collections::HashMap;

use std::path::PathBuf;

use serde_json::Value;

fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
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
fn __xlate_py_items(__v: __XlatePyVal) -> Vec<__XlatePyVal> {
    // Python iteration items: dict yields keys, str yields
    // one-character strings, bytes yields ints.
    match __v {
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => __xs,
        __XlatePyVal::Dict(__pairs) => __pairs.into_iter().map(|(__k, _)| __k).collect(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        __XlatePyVal::Bytes(__b) => __b
            .into_iter()
            .map(|__x| __XlatePyVal::Int(__x as i128))
            .collect(),
        __other => vec![__other],
    }
}
fn __xlate_py_set_of(__v: __XlatePyVal) -> __XlatePyVal {
    let mut __out: Vec<__XlatePyVal> = Vec::new();
    for __item in __xlate_py_items(__v) {
        if !__out.iter().any(|__u| __xlate_py_eq(__u, &__item)) {
            __out.push(__item);
        }
    }
    __XlatePyVal::Set(__out)
}
fn __xlate_py_list_of(__v: __XlatePyVal) -> __XlatePyVal {
    __XlatePyVal::List(__xlate_py_items(__v))
}
fn __xlate_py_tuple_of(__v: __XlatePyVal) -> __XlatePyVal {
    __XlatePyVal::Tuple(__xlate_py_items(__v))
}
fn __xlate_py_dict_of(__v: __XlatePyVal) -> __XlatePyVal {
    match __v {
        __XlatePyVal::Dict(__pairs) => __XlatePyVal::Dict(__pairs),
        __other => {
            let mut __pairs: Vec<(__XlatePyVal, __XlatePyVal)> = Vec::new();
            for __item in __xlate_py_items(__other) {
                let __kv = __xlate_py_items(__item);
                if __kv.len() == 2 {
                    if let Some(__slot) = __pairs
                        .iter_mut()
                        .find(|(__k, _)| __xlate_py_eq(__k, &__kv[0]))
                    {
                        __slot.1 = __kv[1].clone();
                    } else {
                        __pairs.push((__kv[0].clone(), __kv[1].clone()));
                    }
                }
            }
            __XlatePyVal::Dict(__pairs)
        }
    }
}
fn __xlate_py_sorted_of(__v: __XlatePyVal) -> __XlatePyVal {
    let mut __items = __xlate_py_items(__v);
    __items.sort_by(|__a, __b| __xlate_py_cmp(__a, __b).unwrap_or(std::cmp::Ordering::Equal));
    __XlatePyVal::List(__items)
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

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import sys (mapped)

// import unittest (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_sns_fxtwitter.py:13:0)

pub use crate::core::support::sns::_sns_fx_base;
pub use crate::core::support::sns::sns_epoch;
pub use crate::core::support::sns::sns_metrics_text;
pub use crate::core::support::sns::SnsError;
pub use crate::core::support::sns::SnsFetcher;
pub use crate::core::support::sns::SnsItem;
pub use crate::core::support::sns::SnsMedia;
// UNIMPLEMENTED: project import `core.support.sns` has unresolved symbol(s): SnsNotifyMessage, parse_fx_profile, parse_fx_statuses (tests/test_sns_fxtwitter.py:15:0)

pub const OWNER: &[(&str, &str)] = &[("screen_name", "jack"), ("name", "jack"), ("id", "12")];

pub const OTHER: &[(&str, &str)] = &[
    ("screen_name", "willemaw"),
    ("name", "Willem"),
    ("id", "2045"),
];

pub fn _status(
    post_id: i64,
    author: &Value,
    text: String,
    ts: Option<i64>,
    reposted_by: Option<Value>,
    replying_to: Option<Value>,
    quote: Option<Value>,
    created_at: String,
    metrics: Option<Value>,
    media: Option<Value>,
) -> Value {
    let mut row = serde_json::Value::Object(
        vec![
            (
                ("type").to_string(),
                serde_json::to_value(&("status")).unwrap(),
            ),
            (
                ("id").to_string(),
                serde_json::to_value(&(format!("{}", post_id))).unwrap(),
            ),
            (
                ("url").to_string(),
                serde_json::to_value(
                    &(format!(
                        "https://x.com/{}/status/{}",
                        __str_of(
                            &(author)
                                .get("screen_name")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "screen_name")
                                ))
                                .clone()
                        ),
                        post_id
                    )),
                )
                .unwrap(),
            ),
            (("text").to_string(), serde_json::to_value(&(text)).unwrap()),
            (
                ("created_at").to_string(),
                serde_json::to_value(&(created_at)).unwrap(),
            ),
            (("author").to_string(), (author).clone()),
            (
                ("reposted_by").to_string(),
                serde_json::to_value(&(reposted_by)).unwrap(),
            ),
            (
                ("replying_to").to_string(),
                serde_json::to_value(&(replying_to)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    if ts.is_some() {
        row["created_timestamp"] = serde_json::to_value(&(ts.unwrap())).unwrap();
    }
    if quote.is_some() {
        row["quote"] = serde_json::to_value(&(quote.clone().unwrap())).unwrap();
    }
    if metrics.is_some() {
        {
            let __src = metrics.clone().unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (row)
                        .as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
    }
    if media.is_some() {
        row["media"] = serde_json::to_value(&(media.clone().unwrap())).unwrap();
    }
    row
}

pub const FX_PHOTO1: &[(&str, &str)] = &[
    ("type", "photo"),
    ("id", "111"),
    ("url", "https://pbs.twimg.com/media/AAA.jpg?name=orig"),
    ("width", 4096),
    ("height", 2732),
    ("altText", "写真1"),
];

pub const FX_PHOTO2: &[(&str, &str)] = &[
    ("type", "photo"),
    ("id", "112"),
    ("url", "https://pbs.twimg.com/media/BBB.jpg?name=orig"),
    ("width", 4096),
    ("height", 2731),
    ("altText", "写真2"),
];

pub const FX_VIDEO: &[(&str, &str)] = &[
    ("type", "video"),
    ("id", "222"),
    (
        "url",
        "https://video.twimg.com/amplify_video/222/vid/avc1/1080x1920/xxx.mp4?tag=16",
    ),
    ("thumbnail_url", "https://pbs.twimg.com/media/CCC.jpg"),
    ("duration", 63.463),
    ("width", 1080),
    ("height", 1920),
    ("format", "video/mp4"),
    (
        "formats",
        &[&[
            (
                "url",
                "https://video.twimg.com/amplify_video/222/pl/abc.m3u8?tag=16",
            ),
            ("container", "m3u8"),
        ]],
    ),
];

pub const FX_GIF: &[(&str, &str)] = &[
    ("type", "gif"),
    ("id", "333"),
    ("url", "https://video.twimg.com/tweet_video/DDD.mp4"),
    (
        "thumbnail_url",
        "https://pbs.twimg.com/tweet_video_thumb/DDD.jpg",
    ),
    ("duration", 0),
    ("width", 500),
    ("height", 500),
    ("format", "video/mp4"),
    (
        "formats",
        &[&[
            ("url", "https://video.twimg.com/tweet_video/DDD.mp4"),
            ("bitrate", 0),
            ("container", "mp4"),
        ]],
    ),
];

pub const PROFILE_PAYLOAD: &[(&str, i64)] = &[
    ("code", 200),
    ("message", "OK"),
    (
        "user",
        &[
            ("id", "12"),
            ("screen_name", "jack"),
            ("name", "jack dorsey"),
            ("protected", false),
        ],
    ),
];

pub struct ParseFxStatusesTest {
    pub __base: __XlateTestCase,
}
impl ParseFxStatusesTest {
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
                        "test_keeps_only_own_posts" => __xlate_catch(|| {
                            self.test_keeps_only_own_posts();
                        }),
                        "test_fields_and_timestamp_priority" => __xlate_catch(|| {
                            self.test_fields_and_timestamp_priority();
                        }),
                        "test_created_at_fallback" => __xlate_catch(|| {
                            self.test_created_at_fallback();
                        }),
                        "test_screen_name_case_insensitive" => __xlate_catch(|| {
                            self.test_screen_name_case_insensitive();
                        }),
                        "test_non_200_code_raises" => __xlate_catch(|| {
                            self.test_non_200_code_raises();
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
    pub fn test_keeps_only_own_posts(&mut self) {
        let mut items = parse_fx_statuses(STATUSES_PAYLOAD, "jack");
        __xlate_assert_eq(
            __XlatePyVal::List(
                (items.iter().map(|i| (*i).id).collect::<Vec<_>>())
                    .iter()
                    .map(|__pyv_1| __XlatePyVal::Str((__pyv_1).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Str(("1001").to_string()),
                __XlatePyVal::Str(("1004").to_string()),
                __XlatePyVal::Str(("1005").to_string()),
                __XlatePyVal::Str(("1006").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_fields_and_timestamp_priority(&mut self) {
        let mut items = parse_fx_statuses(STATUSES_PAYLOAD, "jack");
        let mut first = __xlate_index(&items, 0 as i64);
        __xlate_assert_eq(
            __XlatePyVal::Str((first.title).to_string()),
            __XlatePyVal::Str(("first post").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((first.url).to_string()),
            __XlatePyVal::Str(("https://x.com/jack/status/1001").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((first.author).to_string()),
            __XlatePyVal::Str(("jack").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            match &(sns_epoch(first.published)) {
                Some(__pyv_3) => __XlatePyVal::Int((*(__pyv_3)) as i128),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Int((1794030109) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_created_at_fallback(&mut self) {
        let mut items = parse_fx_statuses(STATUSES_PAYLOAD, "jack");
        let mut last = __xlate_index(&items, -1 as i64);
        __xlate_assert_eq(
            __XlatePyVal::Str((last.id).to_string()),
            __XlatePyVal::Str(("1006").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            match &(last.published) {
                Some(__pyv_5) => __XlatePyVal::Str((__pyv_5).to_string()),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Str(("Sat Nov 07 08:41:49 +0000 2026").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_screen_name_case_insensitive(&mut self) {
        let mut payload = serde_json::Value::Object(
            vec![
                (("code").to_string(), serde_json::to_value(&(200)).unwrap()),
                (
                    ("results").to_string(),
                    serde_json::to_value(
                        &(vec![_status(
                            2001,
                            &(serde_json::Value::Object(
                                vec![
                                    (
                                        ("screen_name").to_string(),
                                        serde_json::to_value(&("Jack")).unwrap(),
                                    ),
                                    (("name").to_string(), serde_json::to_value(&("j")).unwrap()),
                                ]
                                .into_iter()
                                .collect(),
                            )),
                            "hello".to_string(),
                            Some(1794030109),
                            { None },
                            { None },
                            { None },
                            ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                            { None },
                            { None },
                        )]),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut items = parse_fx_statuses(payload, "jack");
        __xlate_assert_eq(
            __XlatePyVal::List(
                (items.iter().map(|i| (*i).id).collect::<Vec<_>>())
                    .iter()
                    .map(|__pyv_7| __XlatePyVal::Str((__pyv_7).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Str(("2001").to_string())]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_non_200_code_raises(&mut self) {
        let __ut_res_8 = __xlate_catch(|| {
            parse_fx_statuses(
                serde_json::Value::Object(
                    vec![
                        (("code").to_string(), serde_json::to_value(&(404)).unwrap()),
                        (
                            ("message").to_string(),
                            serde_json::to_value(&("User not found")).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
                "jack",
            );
        });
        let _ = __xlate_check_raises(
            __ut_res_8,
            "SnsError",
            "SnsError",
            None,
            self.__base.long_message,
            None,
        );
        let __ut_res_9 = __xlate_catch(|| {
            parse_fx_statuses((), "jack");
        });
        let _ = __xlate_check_raises(
            __ut_res_9,
            "SnsError",
            "SnsError",
            None,
            self.__base.long_message,
            None,
        );
    }
}

pub struct ParseFxMetricsMediaTest {
    pub __base: __XlateTestCase,
    pub items: HashMap<String, SnsItem>,
}
impl ParseFxMetricsMediaTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            items: std::collections::HashMap::new(),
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
                        "test_metrics_parsed" => __xlate_catch(|| {
                            self.test_metrics_parsed();
                        }),
                        "test_photo_media_parsed" => __xlate_catch(|| {
                            self.test_photo_media_parsed();
                        }),
                        "test_video_media_uses_playable_url_and_thumbnail" => __xlate_catch(|| {
                            self.test_video_media_uses_playable_url_and_thumbnail();
                        }),
                        "test_gif_media_becomes_video" => __xlate_catch(|| {
                            self.test_gif_media_becomes_video();
                        }),
                        "test_quoted_media_not_included" => __xlate_catch(|| {
                            self.test_quoted_media_not_included();
                        }),
                        "test_missing_metrics_and_media" => __xlate_catch(|| {
                            self.test_missing_metrics_and_media();
                        }),
                        "test_invalid_metric_and_media_types_ignored" => __xlate_catch(|| {
                            self.test_invalid_metric_and_media_types_ignored();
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
    pub fn setUp(&mut self) {
        self.items = parse_fx_statuses(MEDIA_PAYLOAD, "jack")
            .iter()
            .map(|i| ((*i).id, *i))
            .collect::<std::collections::HashMap<_, _>>();
    }
    pub fn test_metrics_parsed(&mut self) {
        let mut item = self
            .items
            .get("3001")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "3001")))
            .clone();
        __xlate_assert_eq(
            match &(item.views) {
                Some(__pyv_11) => __XlatePyVal::Int((*(__pyv_11)) as i128),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Int((131668) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            match &(item.likes) {
                Some(__pyv_13) => __XlatePyVal::Int((*(__pyv_13)) as i128),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Int((333) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            match &(item.reposts) {
                Some(__pyv_15) => __XlatePyVal::Int((*(__pyv_15)) as i128),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Int((32) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_photo_media_parsed(&mut self) {
        let mut item = self
            .items
            .get("3001")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "3001")))
            .clone();
        __xlate_assert_eq(
            __XlatePyVal::List(
                (item
                    .media
                    .iter()
                    .map(|m| ((*m).kind, (*m).url))
                    .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_18| {
                    let __pyt_19 = (__pyv_18);
                    __XlatePyVal::Tuple(vec![
                        __XlatePyVal::Str((&__pyt_19.0).to_string()),
                        __XlatePyVal::Str((&__pyt_19.1).to_string()),
                    ])
                })
                .collect(),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Tuple(vec![
                    __XlatePyVal::Str(("photo").to_string()),
                    __XlatePyVal::Str(
                        (FX_PHOTO1
                            .iter()
                            .find(|(__k, _)| *__k == "url")
                            .map(|(_, __v)| *__v)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "url"))))
                        .to_string(),
                    ),
                ]),
                __XlatePyVal::Tuple(vec![
                    __XlatePyVal::Str(("photo").to_string()),
                    __XlatePyVal::Str(
                        (FX_PHOTO2
                            .iter()
                            .find(|(__k, _)| *__k == "url")
                            .map(|(_, __v)| *__v)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "url"))))
                        .to_string(),
                    ),
                ]),
            ]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_video_media_uses_playable_url_and_thumbnail(&mut self) {
        let mut item = self
            .items
            .get("3002")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "3002")))
            .clone();
        __xlate_assert_eq(
            __XlatePyVal::Int(((item.media).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut media = __xlate_index(&item.media, 0 as i64);
        __xlate_assert_eq(
            __XlatePyVal::Str((media.kind).to_string()),
            __XlatePyVal::Str(("video").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((media.url).to_string()),
            __XlatePyVal::Str(
                (FX_VIDEO
                    .iter()
                    .find(|(__k, _)| *__k == "url")
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "url"))))
                .to_string(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            match &(media.thumbnail) {
                Some(__pyv_21) => __XlatePyVal::Str((__pyv_21).to_string()),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Str(
                (FX_VIDEO
                    .iter()
                    .find(|(__k, _)| *__k == "thumbnail_url")
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| {
                        __xlate_raise("KeyError", format!("{:?}", "thumbnail_url"))
                    }))
                .to_string(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_gif_media_becomes_video(&mut self) {
        let mut item = self
            .items
            .get("3003")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "3003")))
            .clone();
        __xlate_assert_eq(
            __XlatePyVal::List(
                (item
                    .media
                    .iter()
                    .map(|m| ((*m).kind, (*m).url))
                    .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_24| {
                    let __pyt_25 = (__pyv_24);
                    __XlatePyVal::Tuple(vec![
                        __XlatePyVal::Str((&__pyt_25.0).to_string()),
                        __XlatePyVal::Str((&__pyt_25.1).to_string()),
                    ])
                })
                .collect(),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Tuple(vec![
                __XlatePyVal::Str(("video").to_string()),
                __XlatePyVal::Str(
                    (FX_GIF
                        .iter()
                        .find(|(__k, _)| *__k == "url")
                        .map(|(_, __v)| *__v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "url"))))
                    .to_string(),
                ),
            ])]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_quoted_media_not_included(&mut self) {
        let mut item = self
            .items
            .get("3004")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "3004")))
            .clone();
        __xlate_assert_eq(
            __XlatePyVal::List(
                (item.media)
                    .iter()
                    .map(|__pyv_27| {
                        __XlatePyVal::Repr(format!("{:?}", (__pyv_27)), "SnsMedia".to_string())
                    })
                    .collect(),
            ),
            __XlatePyVal::Tuple(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            match &(item.views) {
                Some(__pyv_29) => __XlatePyVal::Int((*(__pyv_29)) as i128),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Int((42) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_missing_metrics_and_media(&mut self) {
        let mut item = self
            .items
            .get("3005")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "3005")))
            .clone();
        {
            let __v = match &(item.views) {
                Some(__pyv_31) => __XlatePyVal::Int((*(__pyv_31)) as i128),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        {
            let __v = match &(item.likes) {
                Some(__pyv_33) => __XlatePyVal::Int((*(__pyv_33)) as i128),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        {
            let __v = match &(item.reposts) {
                Some(__pyv_35) => __XlatePyVal::Int((*(__pyv_35)) as i128),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __xlate_assert_eq(
            __XlatePyVal::List(
                (item.media)
                    .iter()
                    .map(|__pyv_37| {
                        __XlatePyVal::Repr(format!("{:?}", (__pyv_37)), "SnsMedia".to_string())
                    })
                    .collect(),
            ),
            __XlatePyVal::Tuple(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_invalid_metric_and_media_types_ignored(&mut self) {
        let mut item = self
            .items
            .get("3006")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "3006")))
            .clone();
        {
            let __v = match &(item.views) {
                Some(__pyv_39) => __XlatePyVal::Int((*(__pyv_39)) as i128),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        {
            let __v = match &(item.likes) {
                Some(__pyv_41) => __XlatePyVal::Int((*(__pyv_41)) as i128),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        {
            let __v = match &(item.reposts) {
                Some(__pyv_43) => __XlatePyVal::Int((*(__pyv_43)) as i128),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __xlate_assert_eq(
            __XlatePyVal::List(
                (item.media)
                    .iter()
                    .map(|__pyv_45| {
                        __XlatePyVal::Repr(format!("{:?}", (__pyv_45)), "SnsMedia".to_string())
                    })
                    .collect(),
            ),
            __XlatePyVal::Tuple(vec![]),
            self.__base.long_message,
            None,
        );
    }
}

pub struct SnsMetricsTextTest {
    pub __base: __XlateTestCase,
}
impl SnsMetricsTextTest {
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
                        "test_full_metrics_line" => __xlate_catch(|| {
                            self.test_full_metrics_line();
                        }),
                        "test_partial_metrics_show_zeroes_of_known_values" => __xlate_catch(|| {
                            self.test_partial_metrics_show_zeroes_of_known_values();
                        }),
                        "test_missing_metric_is_omitted" => __xlate_catch(|| {
                            self.test_missing_metric_is_omitted();
                        }),
                        "test_no_metrics_no_line" => __xlate_catch(|| {
                            self.test_no_metrics_no_line();
                        }),
                        "test_all_zero_metrics_no_line" => __xlate_catch(|| {
                            self.test_all_zero_metrics_no_line();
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
    pub fn test_full_metrics_line(&mut self) {
        let mut item = SnsItem::new(
            "1".to_string(),
            "t".to_string(),
            "u".to_string(),
            "".to_string(),
            { None },
            { None },
            false,
            Some(131668),
            Some(333),
            Some(32),
            (),
        );
        __xlate_assert_eq(
            match &(sns_metrics_text(item)) {
                Some(__pyv_47) => __XlatePyVal::Str((__pyv_47).to_string()),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Str(("-# 👁 131,668 · ❤️ 333 · 🔁 32").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_partial_metrics_show_zeroes_of_known_values(&mut self) {
        let mut item = SnsItem::new(
            "1".to_string(),
            "t".to_string(),
            "u".to_string(),
            "".to_string(),
            { None },
            { None },
            false,
            Some(5),
            Some(0),
            Some(0),
            (),
        );
        __xlate_assert_eq(
            match &(sns_metrics_text(item)) {
                Some(__pyv_49) => __XlatePyVal::Str((__pyv_49).to_string()),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Str(("-# 👁 5 · ❤️ 0 · 🔁 0").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_missing_metric_is_omitted(&mut self) {
        let mut item = SnsItem::new(
            "1".to_string(),
            "t".to_string(),
            "u".to_string(),
            "".to_string(),
            { None },
            { None },
            false,
            Some(12),
            { None },
            { None },
            (),
        );
        __xlate_assert_eq(
            match &(sns_metrics_text(item)) {
                Some(__pyv_51) => __XlatePyVal::Str((__pyv_51).to_string()),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Str(("-# 👁 12").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_no_metrics_no_line(&mut self) {
        {
            let __v = match &(sns_metrics_text(SnsItem::new(
                "1".to_string(),
                "t".to_string(),
                "u".to_string(),
                "".to_string(),
                { None },
                { None },
                false,
                { None },
                { None },
                { None },
                (),
            ))) {
                Some(__pyv_53) => __XlatePyVal::Str((__pyv_53).to_string()),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
    }
    pub fn test_all_zero_metrics_no_line(&mut self) {
        let mut item = SnsItem::new(
            "1".to_string(),
            "t".to_string(),
            "u".to_string(),
            "".to_string(),
            { None },
            { None },
            false,
            Some(0),
            Some(0),
            Some(0),
            (),
        );
        {
            let __v = match &(sns_metrics_text(item)) {
                Some(__pyv_55) => __XlatePyVal::Str((__pyv_55).to_string()),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
    }
}

// UNIMPLEMENTED: function `_walk_items` has unannotated parameter(s): view (tests/test_sns_fxtwitter.py:243:0)

pub struct XNotifyMessageTest {
    pub __base: __XlateTestCase,
}
impl XNotifyMessageTest {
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
                        "_texts" => __xlate_catch(|| {
                            self._texts(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "_gallery_urls" => __xlate_catch(|| {
                            self._gallery_urls(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_message_with_photos_and_metrics" => __xlate_catch(|| {
                            self.test_message_with_photos_and_metrics();
                        }),
                        "test_message_with_video_uses_playable_url" => __xlate_catch(|| {
                            self.test_message_with_video_uses_playable_url();
                        }),
                        "test_plain_message_unchanged" => __xlate_catch(|| {
                            self.test_plain_message_unchanged();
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
    fn __classvar_SUB() -> Value {
        static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            serde_json::Value::Object(
                vec![
                    (
                        ("platform").to_string(),
                        serde_json::to_value(&("x")).unwrap(),
                    ),
                    (
                        ("name").to_string(),
                        serde_json::to_value(&("jack")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )
        })
        .clone()
    }
    pub fn _texts<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_texts` has unannotated parameter `view`")
    }
    pub fn _gallery_urls<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_gallery_urls` has unannotated parameter `view`")
    }
    pub fn test_message_with_photos_and_metrics(&mut self) {
        let mut item = SnsItem::new(
            "3001".to_string(),
            ("with photos").to_string(),
            "https://x.com/jack/status/3001".to_string(),
            "".to_string(),
            { None },
            { None },
            false,
            Some(131668),
            Some(333),
            Some(32),
            (
                SnsMedia::new(
                    "photo".to_string(),
                    FX_PHOTO1
                        .iter()
                        .find(|(__k, _)| *__k == "url")
                        .map(|(_, __v)| *__v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "url")))
                        .to_string(),
                    { None },
                ),
                SnsMedia::new(
                    "photo".to_string(),
                    FX_PHOTO2
                        .iter()
                        .find(|(__k, _)| *__k == "url")
                        .map(|(_, __v)| *__v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "url")))
                        .to_string(),
                    { None },
                ),
            ),
        );
        let mut view = SnsNotifyMessage(XNotifyMessageTest::__classvar_SUB(), item, ());
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self._gallery_urls(view))
                    .iter()
                    .map(|__pyv_57| __XlatePyVal::Str((__pyv_57).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Str(
                    (FX_PHOTO1
                        .iter()
                        .find(|(__k, _)| *__k == "url")
                        .map(|(_, __v)| *__v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "url"))))
                    .to_string(),
                ),
                __XlatePyVal::Str(
                    (FX_PHOTO2
                        .iter()
                        .find(|(__k, _)| *__k == "url")
                        .map(|(_, __v)| *__v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "url"))))
                    .to_string(),
                ),
            ]),
            self.__base.long_message,
            None,
        );
        let mut texts = self._texts(view);
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (texts.into_iter().any(|t| {
                    *t.contains(&"👁 131,668") && *t.contains(&"❤️ 333") && *t.contains(&"🔁 32")
                })),
            ),
            self.__base.long_message,
            Some(format!("{}", texts)),
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((texts.into_iter().any(|t| *t.contains(&"with photos")))),
            self.__base.long_message,
            Some(format!("{}", texts)),
        );
    }
    pub fn test_message_with_video_uses_playable_url(&mut self) {
        let mut item = SnsItem::new(
            "3002".to_string(),
            ("with video").to_string(),
            "https://x.com/jack/status/3002".to_string(),
            "".to_string(),
            { None },
            { None },
            false,
            Some(5),
            Some(0),
            Some(0),
            (SnsMedia::new(
                "video".to_string(),
                FX_VIDEO
                    .iter()
                    .find(|(__k, _)| *__k == "url")
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "url")))
                    .to_string(),
                Some(
                    FX_VIDEO
                        .iter()
                        .find(|(__k, _)| *__k == "thumbnail_url")
                        .map(|(_, __v)| *__v)
                        .unwrap_or_else(|| {
                            __xlate_raise("KeyError", format!("{:?}", "thumbnail_url"))
                        })
                        .to_string(),
                ),
            ),),
        );
        let mut view = SnsNotifyMessage(XNotifyMessageTest::__classvar_SUB(), item, ());
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self._gallery_urls(view))
                    .iter()
                    .map(|__pyv_59| __XlatePyVal::Str((__pyv_59).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Str(
                (FX_VIDEO
                    .iter()
                    .find(|(__k, _)| *__k == "url")
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "url"))))
                .to_string(),
            )]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_plain_message_unchanged(&mut self) {
        let mut item = SnsItem::new(
            "1".to_string(),
            ("plain post").to_string(),
            "https://x.com/jack/status/1".to_string(),
            "".to_string(),
            { None },
            { None },
            false,
            { None },
            { None },
            { None },
            (),
        );
        let mut view = SnsNotifyMessage(XNotifyMessageTest::__classvar_SUB(), item, ());
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self._gallery_urls(view))
                    .iter()
                    .map(|__pyv_61| __XlatePyVal::Str((__pyv_61).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        let mut texts = self._texts(view);
        __xlate_assert_true(
            __XlatePyVal::Bool((texts.into_iter().any(|t| *t.contains(&"plain post")))),
            self.__base.long_message,
            Some(format!("{}", texts)),
        );
        __xlate_assert_false(
            __XlatePyVal::Bool((texts.into_iter().any(|t| *t.contains(&"👁")))),
            self.__base.long_message,
            Some(format!("{}", texts)),
        );
    }
}

pub struct ParseFxProfileTest {
    pub __base: __XlateTestCase,
}
impl ParseFxProfileTest {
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
                        "test_profile" => __xlate_catch(|| {
                            self.test_profile();
                        }),
                        "test_protected_raises" => __xlate_catch(|| {
                            self.test_protected_raises();
                        }),
                        "test_not_found_raises" => __xlate_catch(|| {
                            self.test_not_found_raises();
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
    pub fn test_profile(&mut self) {
        let (mut uid, mut name) = parse_fx_profile(PROFILE_PAYLOAD, "jack");
        __xlate_assert_eq(
            __XlatePyVal::Str((uid).to_string()),
            __XlatePyVal::Str(("12").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((name).to_string()),
            __XlatePyVal::Str(("jack dorsey").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_protected_raises(&mut self) {
        let mut payload = serde_json::Value::Object(
            vec![
                (("code").to_string(), serde_json::to_value(&(200)).unwrap()),
                (
                    ("user").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (("id").to_string(), serde_json::to_value(&("1")).unwrap()),
                            (("name").to_string(), serde_json::to_value(&("x")).unwrap()),
                            (
                                ("protected").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let __ut_res_62 = __xlate_catch(|| {
            parse_fx_profile(payload, "jack");
        });
        let _ = __xlate_check_raises(
            __ut_res_62,
            "SnsError",
            "SnsError",
            None,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_not_found_raises(&mut self) {
        let __ut_res_63 = __xlate_catch(|| {
            parse_fx_profile(
                serde_json::Value::Object(
                    vec![
                        (("code").to_string(), serde_json::to_value(&(404)).unwrap()),
                        (
                            ("message").to_string(),
                            serde_json::to_value(&("User not found")).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
                "jack",
            );
        });
        let _ = __xlate_check_raises(
            __ut_res_63,
            "SnsError",
            "SnsError",
            None,
            self.__base.long_message,
            None,
        );
        let __ut_res_64 = __xlate_catch(|| {
            parse_fx_profile(
                serde_json::Value::Object(
                    vec![
                        (("code").to_string(), serde_json::to_value(&(200)).unwrap()),
                        (("user").to_string(), serde_json::to_value(&(())).unwrap()),
                    ]
                    .into_iter()
                    .collect(),
                ),
                "jack",
            );
        });
        let _ = __xlate_check_raises(
            __ut_res_64,
            "SnsError",
            "SnsError",
            None,
            self.__base.long_message,
            None,
        );
    }
}

#[derive(Debug)]
pub struct _FakeResp {
    pub status: Option<Value>,
    pub _body: Option<Value>,
}
impl _FakeResp {
    pub fn new(status: Value, body: Value) -> Self {
        let mut __this = Self {
            status: None,
            _body: None,
        };
        __this.status = Some(status);
        __this._body = Some(body);
        __this
    }
    pub async fn read(&mut self) -> Option<Value> {
        self._body.clone()
    }
    pub async fn __aenter__(&mut self) -> _FakeResp {
        self
    }
    pub async fn __aexit__(&mut self, args: Vec<Value>) -> bool {
        false
    }
}

#[derive(Debug)]
pub struct _FakeSession {
    pub routes: Option<Value>,
}
impl _FakeSession {
    pub fn new(routes: Value) -> Self {
        let mut __this = Self { routes: None };
        __this.routes = Some(routes);
        __this
    }
    pub fn get<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `get` has unannotated parameter `url`")
    }
}

pub struct FxFetcherTest {
    pub __base: __XlateTestCase,
}
impl FxFetcherTest {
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
                        "test_lookup_returns_key_uid_name_items" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_lookup_returns_key_uid_name_items()).await;
                            });
                        }),
                        "test_lookup_unknown_user_raises" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_lookup_unknown_user_raises()).await;
                            });
                        }),
                        "test_poll_uses_statuses" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_poll_uses_statuses()).await;
                            });
                        }),
                        "test_rate_limit_raises" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_rate_limit_raises()).await;
                            });
                        }),
                        "test_code_field_checked_even_on_http_200" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_code_field_checked_even_on_http_200()).await;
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
                        "test_lookup_returns_key_uid_name_items" => {
                            __xlate_catch_future(async {
                                (self.test_lookup_returns_key_uid_name_items()).await;
                            })
                            .await
                        }
                        "test_lookup_unknown_user_raises" => {
                            __xlate_catch_future(async {
                                (self.test_lookup_unknown_user_raises()).await;
                            })
                            .await
                        }
                        "test_poll_uses_statuses" => {
                            __xlate_catch_future(async {
                                (self.test_poll_uses_statuses()).await;
                            })
                            .await
                        }
                        "test_rate_limit_raises" => {
                            __xlate_catch_future(async {
                                (self.test_rate_limit_raises()).await;
                            })
                            .await
                        }
                        "test_code_field_checked_even_on_http_200" => {
                            __xlate_catch_future(async {
                                (self.test_code_field_checked_even_on_http_200()).await;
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
    pub async fn test_lookup_returns_key_uid_name_items(&mut self) {
        let mut fetcher = SnsFetcher::new(_FakeSession::new(
            serde_json::to_value(
                &(vec![
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("/statuses").to_string()),
                            serde_json::to_value(&(200)).unwrap(),
                            STATUSES_PAYLOAD,
                        )),
                    )
                    .unwrap(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("/2/profile/").to_string()),
                            serde_json::to_value(&(200)).unwrap(),
                            serde_json::to_value(&(PROFILE_PAYLOAD)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ]),
            )
            .unwrap(),
        ));
        let mut found = (fetcher.lookup("x".to_string(), "@Jack".to_string())).await;
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((found)
                    .get("key")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "key")))
                    .clone()),
            ),
            __XlatePyVal::Str(("jack").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((found)
                    .get("uid")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "uid")))
                    .clone()),
            ),
            __XlatePyVal::Str(("12").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((found)
                    .get("name")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                    .clone()),
            ),
            __XlatePyVal::Str(("jack dorsey").to_string()),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_lookup_unknown_user_raises(&mut self) {
        let mut fetcher =
            SnsFetcher::new(_FakeSession::new(serde_json::to_value(&(vec![])).unwrap()));
        let __ut_res_65 = __xlate_catch_future(async {
            (fetcher.lookup("x".to_string(), "@nope_nope".to_string())).await;
        })
        .await;
        let _ = __xlate_check_raises(
            __ut_res_65,
            "SnsError",
            "SnsError",
            None,
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_poll_uses_statuses(&mut self) {
        let mut fetcher = SnsFetcher::new(_FakeSession::new(
            serde_json::to_value(
                &(vec![serde_json::to_value(
                    &((
                        serde_json::Value::String(("/statuses").to_string()),
                        serde_json::to_value(&(200)).unwrap(),
                        STATUSES_PAYLOAD,
                    )),
                )
                .unwrap()]),
            )
            .unwrap(),
        ));
        let (mut items, mut uid) = (fetcher.poll(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("platform").to_string(),
                        serde_json::to_value(&("x")).unwrap(),
                    ),
                    (
                        ("key").to_string(),
                        serde_json::to_value(&("jack")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        ))
        .await;
        {
            let __v = match &(uid) {
                Some(__pyv_67) => __XlatePyVal::Str((__pyv_67).to_string()),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __xlate_assert_eq(
            __XlatePyVal::List(
                (items.iter().map(|i| (*i).id).collect::<Vec<_>>())
                    .iter()
                    .map(|__pyv_69| __XlatePyVal::Str((__pyv_69).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Str(("1001").to_string()),
                __XlatePyVal::Str(("1004").to_string()),
                __XlatePyVal::Str(("1005").to_string()),
                __XlatePyVal::Str(("1006").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_rate_limit_raises(&mut self) {
        let mut fetcher = SnsFetcher::new(_FakeSession::new(
            serde_json::to_value(
                &(vec![serde_json::to_value(
                    &((
                        serde_json::Value::String(("/statuses").to_string()),
                        serde_json::to_value(&(429)).unwrap(),
                        serde_json::Value::Object(
                            vec![
                                (("code").to_string(), serde_json::to_value(&(429)).unwrap()),
                                (
                                    ("message").to_string(),
                                    serde_json::to_value(&("Rate limited")).unwrap(),
                                ),
                            ]
                            .into_iter()
                            .collect(),
                        ),
                    )),
                )
                .unwrap()]),
            )
            .unwrap(),
        ));
        let __ut_res_70 = __xlate_catch_future(async {
            (fetcher.x_fx_posts("jack".to_string())).await;
        })
        .await;
        let ctx = __xlate_check_raises(
            __ut_res_70,
            "SnsError",
            "SnsError",
            None,
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("レート制限").to_string()),
            __XlatePyVal::Str((format!("{}", ctx.exception)).to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_code_field_checked_even_on_http_200(&mut self) {
        let mut fetcher = SnsFetcher::new(_FakeSession::new(
            serde_json::to_value(
                &(vec![serde_json::to_value(
                    &((
                        serde_json::Value::String(("/2/profile/").to_string()),
                        serde_json::to_value(&(200)).unwrap(),
                        serde_json::Value::Object(
                            vec![
                                (("code").to_string(), serde_json::to_value(&(404)).unwrap()),
                                (
                                    ("message").to_string(),
                                    serde_json::to_value(&("User not found")).unwrap(),
                                ),
                            ]
                            .into_iter()
                            .collect(),
                        ),
                    )),
                )
                .unwrap()]),
            )
            .unwrap(),
        ));
        let __ut_res_71 = __xlate_catch_future(async {
            (fetcher.x_fx_lookup_user("jack".to_string())).await;
        })
        .await;
        let _ = __xlate_check_raises(
            __ut_res_71,
            "SnsError",
            "SnsError",
            None,
            self.__base.long_message,
            None,
        );
    }
}

pub struct FxBaseTest {
    pub __base: __XlateTestCase,
}
impl FxBaseTest {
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
                        "test_default_base" => __xlate_catch(|| {
                            self.test_default_base();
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
    pub fn test_default_base(&mut self) {
        let mut old = {
            let __k = "FXTWITTER_API_BASE".to_string();
            match std::env::var(&__k) {
                Ok(__v) => {
                    std::env::remove_var(&__k);
                    Some(__v)
                }
                Err(_) => None,
            }
        };
        {
            __xlate_install_exc_hook();
            let mut __try_ret_73: Option<()> = None;
            let mut __try_pend_74: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_72 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    __xlate_assert_eq(
                        __XlatePyVal::Str((_sns_fx_base()).to_string()),
                        __XlatePyVal::Str(("https://api.fxtwitter.com").to_string()),
                        self.__base.long_message,
                        None,
                    );
                    std::env::set_var(&"FXTWITTER_API_BASE", &"http://localhost:8787/");
                    __xlate_assert_eq(
                        __XlatePyVal::Str((_sns_fx_base()).to_string()),
                        __XlatePyVal::Str(("http://localhost:8787").to_string()),
                        self.__base.long_message,
                        None,
                    );
                    None
                }));
            match __try_res_72 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_73 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    __try_pend_74 = Some(__payload);
                }
            }
            if old.is_none() {
                {
                    let __k = "FXTWITTER_API_BASE".to_string();
                    match std::env::var(&__k) {
                        Ok(__v) => {
                            std::env::remove_var(&__k);
                            Some(__v)
                        }
                        Err(_) => None,
                    }
                };
            } else {
                std::env::set_var(&"FXTWITTER_API_BASE", &old);
            }
            if let Some(__p) = __try_pend_74 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_73 {
                return;
            }
        }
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
        if !Vec::<String>::new().contains(&(ROOT)) {
            {
                let _ = 0;
                let _ = ROOT;
            };
        }
        let mut MEDIA_PAYLOAD = serde_json::Value::Object(
            vec![
                (("code").to_string(), serde_json::to_value(&(200)).unwrap()),
                (
                    ("results").to_string(),
                    serde_json::to_value(
                        &(vec![
                            _status(
                                3001,
                                OWNER,
                                ("with photos").to_string(),
                                Some(1794030109),
                                { None },
                                { None },
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("views").to_string(),
                                            serde_json::to_value(&(131668)).unwrap(),
                                        ),
                                        (
                                            ("likes").to_string(),
                                            serde_json::to_value(&(333)).unwrap(),
                                        ),
                                        (
                                            ("reposts").to_string(),
                                            serde_json::to_value(&(32)).unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("all").to_string(),
                                            serde_json::to_value(
                                                &(vec![
                                                    serde_json::to_value(&(FX_PHOTO1)).unwrap(),
                                                    serde_json::to_value(&(FX_PHOTO2)).unwrap(),
                                                ]),
                                            )
                                            .unwrap(),
                                        ),
                                        (
                                            ("photos").to_string(),
                                            serde_json::to_value(
                                                &(vec![
                                                    serde_json::to_value(&(FX_PHOTO1)).unwrap(),
                                                    serde_json::to_value(&(FX_PHOTO2)).unwrap(),
                                                ]),
                                            )
                                            .unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                            ),
                            _status(
                                3002,
                                OWNER,
                                ("with video").to_string(),
                                Some(1794030109),
                                { None },
                                { None },
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("views").to_string(),
                                            serde_json::to_value(&(5)).unwrap(),
                                        ),
                                        (
                                            ("likes").to_string(),
                                            serde_json::to_value(&(0)).unwrap(),
                                        ),
                                        (
                                            ("reposts").to_string(),
                                            serde_json::to_value(&(0)).unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("all").to_string(),
                                            serde_json::to_value(
                                                &(vec![serde_json::to_value(&(FX_VIDEO)).unwrap()]),
                                            )
                                            .unwrap(),
                                        ),
                                        (
                                            ("videos").to_string(),
                                            serde_json::to_value(
                                                &(vec![serde_json::to_value(&(FX_VIDEO)).unwrap()]),
                                            )
                                            .unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                            ),
                            _status(
                                3003,
                                OWNER,
                                ("with gif").to_string(),
                                Some(1794030109),
                                { None },
                                { None },
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("views").to_string(),
                                            serde_json::to_value(&(0)).unwrap(),
                                        ),
                                        (
                                            ("likes").to_string(),
                                            serde_json::to_value(&(0)).unwrap(),
                                        ),
                                        (
                                            ("reposts").to_string(),
                                            serde_json::to_value(&(0)).unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                                Some(serde_json::Value::Object(
                                    vec![(
                                        ("all").to_string(),
                                        serde_json::to_value(
                                            &(vec![serde_json::to_value(&(FX_GIF)).unwrap()]),
                                        )
                                        .unwrap(),
                                    )]
                                    .into_iter()
                                    .collect(),
                                )),
                            ),
                            _status(
                                3004,
                                OWNER,
                                "quoting".to_string(),
                                Some(1794030109),
                                { None },
                                { None },
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("id").to_string(),
                                            serde_json::to_value(&("999")).unwrap(),
                                        ),
                                        (
                                            ("text").to_string(),
                                            serde_json::to_value(&("quoted")).unwrap(),
                                        ),
                                        (
                                            ("media").to_string(),
                                            (serde_json::Value::Object(
                                                vec![(
                                                    ("all").to_string(),
                                                    serde_json::to_value(
                                                        &(vec![serde_json::to_value(&(FX_PHOTO1))
                                                            .unwrap()]),
                                                    )
                                                    .unwrap(),
                                                )]
                                                .into_iter()
                                                .collect(),
                                            ))
                                            .clone(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("views").to_string(),
                                            serde_json::to_value(&(42)).unwrap(),
                                        ),
                                        (
                                            ("likes").to_string(),
                                            serde_json::to_value(&(1)).unwrap(),
                                        ),
                                        (
                                            ("reposts").to_string(),
                                            serde_json::to_value(&(0)).unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                                { None },
                            ),
                            _status(
                                3005,
                                OWNER,
                                "plain".to_string(),
                                Some(1794030109),
                                { None },
                                { None },
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                { None },
                                Some(serde_json::Value::Object(vec![].into_iter().collect())),
                            ),
                            _status(
                                3006,
                                OWNER,
                                "weird".to_string(),
                                Some(1794030109),
                                { None },
                                { None },
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("views").to_string(),
                                            serde_json::to_value(&("123")).unwrap(),
                                        ),
                                        (
                                            ("likes").to_string(),
                                            serde_json::to_value(&(true)).unwrap(),
                                        ),
                                        (
                                            ("reposts").to_string(),
                                            serde_json::to_value(&(-5)).unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                                Some(serde_json::Value::Object(
                                    vec![(
                                        ("all").to_string(),
                                        serde_json::to_value(
                                            &(vec![
                                                serde_json::Value::Object(
                                                    vec![
                                                        (
                                                            ("type").to_string(),
                                                            serde_json::to_value(&("photo"))
                                                                .unwrap(),
                                                        ),
                                                        (
                                                            ("url").to_string(),
                                                            serde_json::to_value(&("not-a-url"))
                                                                .unwrap(),
                                                        ),
                                                    ]
                                                    .into_iter()
                                                    .collect(),
                                                ),
                                                serde_json::Value::Object(
                                                    vec![
                                                        (
                                                            ("type").to_string(),
                                                            serde_json::to_value(&("poll"))
                                                                .unwrap(),
                                                        ),
                                                        (
                                                            ("url").to_string(),
                                                            serde_json::to_value(
                                                                &("https://example.com/x"),
                                                            )
                                                            .unwrap(),
                                                        ),
                                                    ]
                                                    .into_iter()
                                                    .collect(),
                                                ),
                                                serde_json::Value::String(("junk").to_string()),
                                            ]),
                                        )
                                        .unwrap(),
                                    )]
                                    .into_iter()
                                    .collect(),
                                )),
                            ),
                        ]),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut STATUSES_PAYLOAD = serde_json::Value::Object(
            vec![
                (("code").to_string(), serde_json::to_value(&(200)).unwrap()),
                (
                    ("results").to_string(),
                    serde_json::to_value(
                        &(vec![
                            _status(
                                1001,
                                OWNER,
                                ("first post").to_string(),
                                Some(1794030109),
                                { None },
                                { None },
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                { None },
                                { None },
                            ),
                            _status(
                                1002,
                                OTHER,
                                "hello".to_string(),
                                Some(1794030109),
                                OWNER,
                                { None },
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                { None },
                                { None },
                            ),
                            _status(
                                1001,
                                OWNER,
                                "hello".to_string(),
                                Some(1794030109),
                                OWNER,
                                { None },
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                { None },
                                { None },
                            ),
                            _status(
                                1003,
                                OWNER,
                                "hello".to_string(),
                                Some(1794030109),
                                { None },
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("screen_name").to_string(),
                                            serde_json::to_value(&("willemaw")).unwrap(),
                                        ),
                                        (
                                            ("status").to_string(),
                                            serde_json::to_value(&("1000")).unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                { None },
                                { None },
                            ),
                            _status(
                                1004,
                                OWNER,
                                "hello".to_string(),
                                Some(1794030109),
                                { None },
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("screen_name").to_string(),
                                            serde_json::to_value(&("jack")).unwrap(),
                                        ),
                                        (
                                            ("status").to_string(),
                                            serde_json::to_value(&("1001")).unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                { None },
                                { None },
                            ),
                            _status(
                                1005,
                                OWNER,
                                "hello".to_string(),
                                Some(1794030109),
                                { None },
                                { None },
                                Some(serde_json::Value::Object(
                                    vec![
                                        (
                                            ("id").to_string(),
                                            serde_json::to_value(&("999")).unwrap(),
                                        ),
                                        (
                                            ("text").to_string(),
                                            serde_json::to_value(&("quoted")).unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )),
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                { None },
                                { None },
                            ),
                            _status(
                                1006,
                                OWNER,
                                "hello".to_string(),
                                { None },
                                { None },
                                { None },
                                { None },
                                ("Sat Nov 07 08:41:49 +0000 2026").to_string(),
                                { None },
                                { None },
                            ),
                        ]),
                    )
                    .unwrap(),
                ),
                (
                    ("cursor").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (("top").to_string(), serde_json::to_value(&("t")).unwrap()),
                            (
                                ("bottom").to_string(),
                                serde_json::to_value(&("b")).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(
                    &__ut_opts,
                    &__ut_name,
                    "tests.test_sns_fxtwitter",
                    &[
                        (
                            "ParseFxStatusesTest",
                            &[
                                "test_created_at_fallback",
                                "test_fields_and_timestamp_priority",
                                "test_keeps_only_own_posts",
                                "test_non_200_code_raises",
                                "test_screen_name_case_insensitive",
                            ],
                        ),
                        (
                            "ParseFxMetricsMediaTest",
                            &[
                                "test_gif_media_becomes_video",
                                "test_invalid_metric_and_media_types_ignored",
                                "test_metrics_parsed",
                                "test_missing_metrics_and_media",
                                "test_photo_media_parsed",
                                "test_quoted_media_not_included",
                                "test_video_media_uses_playable_url_and_thumbnail",
                            ],
                        ),
                        (
                            "SnsMetricsTextTest",
                            &[
                                "test_all_zero_metrics_no_line",
                                "test_full_metrics_line",
                                "test_missing_metric_is_omitted",
                                "test_no_metrics_no_line",
                                "test_partial_metrics_show_zeroes_of_known_values",
                            ],
                        ),
                        (
                            "XNotifyMessageTest",
                            &[
                                "test_message_with_photos_and_metrics",
                                "test_message_with_video_uses_playable_url",
                                "test_plain_message_unchanged",
                            ],
                        ),
                        (
                            "ParseFxProfileTest",
                            &[
                                "test_not_found_raises",
                                "test_profile",
                                "test_protected_raises",
                            ],
                        ),
                        (
                            "FxFetcherTest",
                            &[
                                "test_code_field_checked_even_on_http_200",
                                "test_lookup_returns_key_uid_name_items",
                                "test_lookup_unknown_user_raises",
                                "test_poll_uses_statuses",
                                "test_rate_limit_raises",
                            ],
                        ),
                        ("FxBaseTest", &["test_default_base"]),
                    ],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_sns_fxtwitter");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "FxBaseTest",
                "test_default_base",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "FxBaseTest",
                        "test_default_base",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test(
                        "test_default_base (tests.test_sns_fxtwitter.FxBaseTest.test_default_base)",
                    );
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_default_base (tests.test_sns_fxtwitter.FxBaseTest.test_default_base)", "tests.test_sns_fxtwitter.FxBaseTest.test_default_base", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FxBaseTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.FxBaseTest.test_default_base".to_string();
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
                                __ut_case.test_default_base();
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
                        __ut_result.finish_test("test_default_base (tests.test_sns_fxtwitter.FxBaseTest.test_default_base)", "tests.test_sns_fxtwitter.FxBaseTest.test_default_base", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "FxFetcherTest",
                "test_code_field_checked_even_on_http_200",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "FxFetcherTest",
                "test_lookup_returns_key_uid_name_items",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "FxFetcherTest",
                "test_lookup_unknown_user_raises",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "FxFetcherTest",
                "test_poll_uses_statuses",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "FxFetcherTest",
                "test_rate_limit_raises",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "FxFetcherTest",
                        "test_code_field_checked_even_on_http_200",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_code_field_checked_even_on_http_200 (tests.test_sns_fxtwitter.FxFetcherTest.test_code_field_checked_even_on_http_200)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_code_field_checked_even_on_http_200 (tests.test_sns_fxtwitter.FxFetcherTest.test_code_field_checked_even_on_http_200)", "tests.test_sns_fxtwitter.FxFetcherTest.test_code_field_checked_even_on_http_200", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FxFetcherTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.FxFetcherTest.test_code_field_checked_even_on_http_200".to_string();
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
                                __ut_case.test_code_field_checked_even_on_http_200(),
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
                        __ut_result.finish_test("test_code_field_checked_even_on_http_200 (tests.test_sns_fxtwitter.FxFetcherTest.test_code_field_checked_even_on_http_200)", "tests.test_sns_fxtwitter.FxFetcherTest.test_code_field_checked_even_on_http_200", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "FxFetcherTest",
                        "test_lookup_returns_key_uid_name_items",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_lookup_returns_key_uid_name_items (tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_returns_key_uid_name_items)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_lookup_returns_key_uid_name_items (tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_returns_key_uid_name_items)", "tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_returns_key_uid_name_items", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FxFetcherTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_returns_key_uid_name_items".to_string();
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
                                __ut_case.test_lookup_returns_key_uid_name_items(),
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
                        __ut_result.finish_test("test_lookup_returns_key_uid_name_items (tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_returns_key_uid_name_items)", "tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_returns_key_uid_name_items", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "FxFetcherTest",
                        "test_lookup_unknown_user_raises",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_lookup_unknown_user_raises (tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_unknown_user_raises)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_lookup_unknown_user_raises (tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_unknown_user_raises)", "tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_unknown_user_raises", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FxFetcherTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_unknown_user_raises".to_string();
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
                                __ut_case.test_lookup_unknown_user_raises(),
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
                        __ut_result.finish_test("test_lookup_unknown_user_raises (tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_unknown_user_raises)", "tests.test_sns_fxtwitter.FxFetcherTest.test_lookup_unknown_user_raises", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "FxFetcherTest",
                        "test_poll_uses_statuses",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_poll_uses_statuses (tests.test_sns_fxtwitter.FxFetcherTest.test_poll_uses_statuses)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_poll_uses_statuses (tests.test_sns_fxtwitter.FxFetcherTest.test_poll_uses_statuses)", "tests.test_sns_fxtwitter.FxFetcherTest.test_poll_uses_statuses", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FxFetcherTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.FxFetcherTest.test_poll_uses_statuses"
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
                                __ut_case.test_poll_uses_statuses(),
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
                        __ut_result.finish_test("test_poll_uses_statuses (tests.test_sns_fxtwitter.FxFetcherTest.test_poll_uses_statuses)", "tests.test_sns_fxtwitter.FxFetcherTest.test_poll_uses_statuses", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "FxFetcherTest",
                        "test_rate_limit_raises",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rate_limit_raises (tests.test_sns_fxtwitter.FxFetcherTest.test_rate_limit_raises)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rate_limit_raises (tests.test_sns_fxtwitter.FxFetcherTest.test_rate_limit_raises)", "tests.test_sns_fxtwitter.FxFetcherTest.test_rate_limit_raises", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FxFetcherTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.FxFetcherTest.test_rate_limit_raises"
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
                                __ut_case.test_rate_limit_raises(),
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
                        __ut_result.finish_test("test_rate_limit_raises (tests.test_sns_fxtwitter.FxFetcherTest.test_rate_limit_raises)", "tests.test_sns_fxtwitter.FxFetcherTest.test_rate_limit_raises", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxMetricsMediaTest",
                "test_gif_media_becomes_video",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxMetricsMediaTest",
                "test_invalid_metric_and_media_types_ignored",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxMetricsMediaTest",
                "test_metrics_parsed",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxMetricsMediaTest",
                "test_missing_metrics_and_media",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxMetricsMediaTest",
                "test_photo_media_parsed",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxMetricsMediaTest",
                "test_quoted_media_not_included",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxMetricsMediaTest",
                "test_video_media_uses_playable_url_and_thumbnail",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxMetricsMediaTest",
                        "test_gif_media_becomes_video",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gif_media_becomes_video (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_gif_media_becomes_video)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gif_media_becomes_video (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_gif_media_becomes_video)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_gif_media_becomes_video", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxMetricsMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_gif_media_becomes_video".to_string();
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
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_gif_media_becomes_video();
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
                        __ut_result.finish_test("test_gif_media_becomes_video (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_gif_media_becomes_video)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_gif_media_becomes_video", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxMetricsMediaTest",
                        "test_invalid_metric_and_media_types_ignored",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_invalid_metric_and_media_types_ignored (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_invalid_metric_and_media_types_ignored)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_invalid_metric_and_media_types_ignored (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_invalid_metric_and_media_types_ignored)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_invalid_metric_and_media_types_ignored", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxMetricsMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_invalid_metric_and_media_types_ignored".to_string();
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
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_invalid_metric_and_media_types_ignored();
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
                        __ut_result.finish_test("test_invalid_metric_and_media_types_ignored (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_invalid_metric_and_media_types_ignored)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_invalid_metric_and_media_types_ignored", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxMetricsMediaTest",
                        "test_metrics_parsed",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_metrics_parsed (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_metrics_parsed)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_metrics_parsed (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_metrics_parsed)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_metrics_parsed", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxMetricsMediaTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_metrics_parsed"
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
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_metrics_parsed();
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
                        __ut_result.finish_test("test_metrics_parsed (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_metrics_parsed)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_metrics_parsed", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxMetricsMediaTest",
                        "test_missing_metrics_and_media",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_missing_metrics_and_media (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_missing_metrics_and_media)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_missing_metrics_and_media (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_missing_metrics_and_media)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_missing_metrics_and_media", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxMetricsMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_missing_metrics_and_media".to_string();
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
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_missing_metrics_and_media();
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
                        __ut_result.finish_test("test_missing_metrics_and_media (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_missing_metrics_and_media)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_missing_metrics_and_media", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxMetricsMediaTest",
                        "test_photo_media_parsed",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_photo_media_parsed (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_photo_media_parsed)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_photo_media_parsed (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_photo_media_parsed)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_photo_media_parsed", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxMetricsMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_photo_media_parsed".to_string();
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
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_photo_media_parsed();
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
                        __ut_result.finish_test("test_photo_media_parsed (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_photo_media_parsed)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_photo_media_parsed", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxMetricsMediaTest",
                        "test_quoted_media_not_included",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_quoted_media_not_included (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_quoted_media_not_included)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_quoted_media_not_included (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_quoted_media_not_included)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_quoted_media_not_included", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxMetricsMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_quoted_media_not_included".to_string();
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
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_quoted_media_not_included();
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
                        __ut_result.finish_test("test_quoted_media_not_included (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_quoted_media_not_included)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_quoted_media_not_included", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxMetricsMediaTest",
                        "test_video_media_uses_playable_url_and_thumbnail",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_video_media_uses_playable_url_and_thumbnail (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_video_media_uses_playable_url_and_thumbnail)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_video_media_uses_playable_url_and_thumbnail (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_video_media_uses_playable_url_and_thumbnail)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_video_media_uses_playable_url_and_thumbnail", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxMetricsMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_video_media_uses_playable_url_and_thumbnail".to_string();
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
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_video_media_uses_playable_url_and_thumbnail();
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
                        __ut_result.finish_test("test_video_media_uses_playable_url_and_thumbnail (tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_video_media_uses_playable_url_and_thumbnail)", "tests.test_sns_fxtwitter.ParseFxMetricsMediaTest.test_video_media_uses_playable_url_and_thumbnail", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxProfileTest",
                "test_not_found_raises",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxProfileTest",
                "test_profile",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxProfileTest",
                "test_protected_raises",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxProfileTest",
                        "test_not_found_raises",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_not_found_raises (tests.test_sns_fxtwitter.ParseFxProfileTest.test_not_found_raises)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_not_found_raises (tests.test_sns_fxtwitter.ParseFxProfileTest.test_not_found_raises)", "tests.test_sns_fxtwitter.ParseFxProfileTest.test_not_found_raises", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxProfileTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.ParseFxProfileTest.test_not_found_raises"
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
                                __ut_case.test_not_found_raises();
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
                        __ut_result.finish_test("test_not_found_raises (tests.test_sns_fxtwitter.ParseFxProfileTest.test_not_found_raises)", "tests.test_sns_fxtwitter.ParseFxProfileTest.test_not_found_raises", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxProfileTest",
                        "test_profile",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test(
                        "test_profile (tests.test_sns_fxtwitter.ParseFxProfileTest.test_profile)",
                    );
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_profile (tests.test_sns_fxtwitter.ParseFxProfileTest.test_profile)", "tests.test_sns_fxtwitter.ParseFxProfileTest.test_profile", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxProfileTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.ParseFxProfileTest.test_profile".to_string();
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
                                __ut_case.test_profile();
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
                        __ut_result.finish_test("test_profile (tests.test_sns_fxtwitter.ParseFxProfileTest.test_profile)", "tests.test_sns_fxtwitter.ParseFxProfileTest.test_profile", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxProfileTest",
                        "test_protected_raises",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_protected_raises (tests.test_sns_fxtwitter.ParseFxProfileTest.test_protected_raises)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_protected_raises (tests.test_sns_fxtwitter.ParseFxProfileTest.test_protected_raises)", "tests.test_sns_fxtwitter.ParseFxProfileTest.test_protected_raises", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxProfileTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.ParseFxProfileTest.test_protected_raises"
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
                                __ut_case.test_protected_raises();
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
                        __ut_result.finish_test("test_protected_raises (tests.test_sns_fxtwitter.ParseFxProfileTest.test_protected_raises)", "tests.test_sns_fxtwitter.ParseFxProfileTest.test_protected_raises", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxStatusesTest",
                "test_created_at_fallback",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxStatusesTest",
                "test_fields_and_timestamp_priority",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxStatusesTest",
                "test_keeps_only_own_posts",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxStatusesTest",
                "test_non_200_code_raises",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "ParseFxStatusesTest",
                "test_screen_name_case_insensitive",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxStatusesTest",
                        "test_created_at_fallback",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_created_at_fallback (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_created_at_fallback)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_created_at_fallback (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_created_at_fallback)", "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_created_at_fallback", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxStatusesTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_created_at_fallback"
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
                                __ut_case.test_created_at_fallback();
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
                        __ut_result.finish_test("test_created_at_fallback (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_created_at_fallback)", "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_created_at_fallback", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxStatusesTest",
                        "test_fields_and_timestamp_priority",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_fields_and_timestamp_priority (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_fields_and_timestamp_priority)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_fields_and_timestamp_priority (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_fields_and_timestamp_priority)", "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_fields_and_timestamp_priority", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxStatusesTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_fields_and_timestamp_priority".to_string();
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
                                __ut_case.test_fields_and_timestamp_priority();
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
                        __ut_result.finish_test("test_fields_and_timestamp_priority (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_fields_and_timestamp_priority)", "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_fields_and_timestamp_priority", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxStatusesTest",
                        "test_keeps_only_own_posts",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_keeps_only_own_posts (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_keeps_only_own_posts)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_keeps_only_own_posts (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_keeps_only_own_posts)", "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_keeps_only_own_posts", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxStatusesTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_keeps_only_own_posts".to_string();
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
                                __ut_case.test_keeps_only_own_posts();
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
                        __ut_result.finish_test("test_keeps_only_own_posts (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_keeps_only_own_posts)", "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_keeps_only_own_posts", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxStatusesTest",
                        "test_non_200_code_raises",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_non_200_code_raises (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_non_200_code_raises)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_non_200_code_raises (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_non_200_code_raises)", "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_non_200_code_raises", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxStatusesTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_non_200_code_raises"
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
                                __ut_case.test_non_200_code_raises();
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
                        __ut_result.finish_test("test_non_200_code_raises (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_non_200_code_raises)", "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_non_200_code_raises", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "ParseFxStatusesTest",
                        "test_screen_name_case_insensitive",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_screen_name_case_insensitive (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_screen_name_case_insensitive)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_screen_name_case_insensitive (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_screen_name_case_insensitive)", "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_screen_name_case_insensitive", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseFxStatusesTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_screen_name_case_insensitive".to_string();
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
                                __ut_case.test_screen_name_case_insensitive();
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
                        __ut_result.finish_test("test_screen_name_case_insensitive (tests.test_sns_fxtwitter.ParseFxStatusesTest.test_screen_name_case_insensitive)", "tests.test_sns_fxtwitter.ParseFxStatusesTest.test_screen_name_case_insensitive", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "SnsMetricsTextTest",
                "test_all_zero_metrics_no_line",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "SnsMetricsTextTest",
                "test_full_metrics_line",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "SnsMetricsTextTest",
                "test_missing_metric_is_omitted",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "SnsMetricsTextTest",
                "test_no_metrics_no_line",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "SnsMetricsTextTest",
                "test_partial_metrics_show_zeroes_of_known_values",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "SnsMetricsTextTest",
                        "test_all_zero_metrics_no_line",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_all_zero_metrics_no_line (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_all_zero_metrics_no_line)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_all_zero_metrics_no_line (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_all_zero_metrics_no_line)", "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_all_zero_metrics_no_line", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SnsMetricsTextTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_all_zero_metrics_no_line".to_string();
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
                                __ut_case.test_all_zero_metrics_no_line();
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
                        __ut_result.finish_test("test_all_zero_metrics_no_line (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_all_zero_metrics_no_line)", "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_all_zero_metrics_no_line", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "SnsMetricsTextTest",
                        "test_full_metrics_line",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_full_metrics_line (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_full_metrics_line)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_full_metrics_line (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_full_metrics_line)", "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_full_metrics_line", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SnsMetricsTextTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_full_metrics_line"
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
                                __ut_case.test_full_metrics_line();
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
                        __ut_result.finish_test("test_full_metrics_line (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_full_metrics_line)", "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_full_metrics_line", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "SnsMetricsTextTest",
                        "test_missing_metric_is_omitted",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_missing_metric_is_omitted (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_missing_metric_is_omitted)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_missing_metric_is_omitted (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_missing_metric_is_omitted)", "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_missing_metric_is_omitted", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SnsMetricsTextTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_missing_metric_is_omitted".to_string();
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
                                __ut_case.test_missing_metric_is_omitted();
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
                        __ut_result.finish_test("test_missing_metric_is_omitted (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_missing_metric_is_omitted)", "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_missing_metric_is_omitted", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "SnsMetricsTextTest",
                        "test_no_metrics_no_line",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_no_metrics_no_line (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_no_metrics_no_line)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_no_metrics_no_line (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_no_metrics_no_line)", "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_no_metrics_no_line", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SnsMetricsTextTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_no_metrics_no_line"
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
                                __ut_case.test_no_metrics_no_line();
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
                        __ut_result.finish_test("test_no_metrics_no_line (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_no_metrics_no_line)", "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_no_metrics_no_line", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "SnsMetricsTextTest",
                        "test_partial_metrics_show_zeroes_of_known_values",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_partial_metrics_show_zeroes_of_known_values (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_partial_metrics_show_zeroes_of_known_values)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_partial_metrics_show_zeroes_of_known_values (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_partial_metrics_show_zeroes_of_known_values)", "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_partial_metrics_show_zeroes_of_known_values", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SnsMetricsTextTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_partial_metrics_show_zeroes_of_known_values".to_string();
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
                                __ut_case.test_partial_metrics_show_zeroes_of_known_values();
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
                        __ut_result.finish_test("test_partial_metrics_show_zeroes_of_known_values (tests.test_sns_fxtwitter.SnsMetricsTextTest.test_partial_metrics_show_zeroes_of_known_values)", "tests.test_sns_fxtwitter.SnsMetricsTextTest.test_partial_metrics_show_zeroes_of_known_values", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "XNotifyMessageTest",
                "test_message_with_photos_and_metrics",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "XNotifyMessageTest",
                "test_message_with_video_uses_playable_url",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_sns_fxtwitter",
                "XNotifyMessageTest",
                "test_plain_message_unchanged",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "XNotifyMessageTest",
                        "test_message_with_photos_and_metrics",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_message_with_photos_and_metrics (tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_photos_and_metrics)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_message_with_photos_and_metrics (tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_photos_and_metrics)", "tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_photos_and_metrics", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = XNotifyMessageTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_photos_and_metrics".to_string();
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
                                __ut_case.test_message_with_photos_and_metrics();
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
                        __ut_result.finish_test("test_message_with_photos_and_metrics (tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_photos_and_metrics)", "tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_photos_and_metrics", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "XNotifyMessageTest",
                        "test_message_with_video_uses_playable_url",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_message_with_video_uses_playable_url (tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_video_uses_playable_url)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_message_with_video_uses_playable_url (tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_video_uses_playable_url)", "tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_video_uses_playable_url", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = XNotifyMessageTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_video_uses_playable_url".to_string();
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
                                __ut_case.test_message_with_video_uses_playable_url();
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
                        __ut_result.finish_test("test_message_with_video_uses_playable_url (tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_video_uses_playable_url)", "tests.test_sns_fxtwitter.XNotifyMessageTest.test_message_with_video_uses_playable_url", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_sns_fxtwitter",
                        "XNotifyMessageTest",
                        "test_plain_message_unchanged",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_plain_message_unchanged (tests.test_sns_fxtwitter.XNotifyMessageTest.test_plain_message_unchanged)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_plain_message_unchanged (tests.test_sns_fxtwitter.XNotifyMessageTest.test_plain_message_unchanged)", "tests.test_sns_fxtwitter.XNotifyMessageTest.test_plain_message_unchanged", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = XNotifyMessageTest::new();
                        __ut_case.__base.test_id = "tests.test_sns_fxtwitter.XNotifyMessageTest.test_plain_message_unchanged".to_string();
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
                                __ut_case.test_plain_message_unchanged();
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
                        __ut_result.finish_test("test_plain_message_unchanged (tests.test_sns_fxtwitter.XNotifyMessageTest.test_plain_message_unchanged)", "tests.test_sns_fxtwitter.XNotifyMessageTest.test_plain_message_unchanged", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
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
