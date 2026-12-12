use std::collections::HashMap;

use serde_json::Value;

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

// import types (SimpleNamespace mapped)

// import unittest (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: unittest.mock is unsupported (mock patching requires indirection the converter does not model) (tests/test_support.py:4:0)

pub use crate::core::support::common::AUTO_REACT_SECTION;
pub use crate::core::support::common::BINJOU_SECTION;
pub use crate::core::support::common::MESSAGE_LOG_SECTION;
pub use crate::core::support::common::MODERATION_LOG_SECTION;
pub use crate::core::support::common::THINKING_SECTION;
pub use crate::core::support::common::VC_LOG_SECTION;
// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): ActivityLogSettingsView, AutoReactSettingsView, EmojiBinjouView, RoleBulkView, RoleTargetSelect, SupportCog, SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, THINKING_EMOJI, get_activity_log_settings, get_binjou_settings, get_vc_log_settings (tests/test_support.py:6:0)

#[derive(Clone, Debug)]
pub struct FakeRole {
    pub id: i64,
    pub mention: String,
}
impl FakeRole {
    pub fn __xlate_placeholder() -> Self {
        Self {
            id: 0i64,
            mention: String::new(),
        }
    }
    pub fn new(role_id: i64) -> Self {
        Self {
            id: role_id,
            mention: format!("<@&{}>", role_id),
        }
    }
    // UNIMPLEMENTED: function `__eq__` has unannotated parameter(s): other (tests/test_support.py:19:4)
    // UNIMPLEMENTED: function `__ge__` has unannotated parameter(s): other (tests/test_support.py:21:4)
    pub fn is_default(&self) -> bool {
        self.id == 0
    }
    pub const managed: bool = false;
}

// UNIMPLEMENTED: function `role_guild` has unannotated parameter(s): members (tests/test_support.py:28:0)

// UNIMPLEMENTED: class FakeMember: field `roles` has no usable type annotation (from the __init__ parameter) (tests/test_support.py:38:0)

pub struct SupportRoleBulkTest {
    pub __base: __XlateTestCase,
}
impl SupportRoleBulkTest {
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
                        "test_language_has_its_own_support_genre" => __xlate_catch(|| {
                            self.test_language_has_its_own_support_genre();
                        }),
                        "test_adds_only_members_without_role" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_adds_only_members_without_role()).await;
                            });
                        }),
                        "test_removes_only_members_with_role" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_removes_only_members_with_role()).await;
                            });
                        }),
                        "test_bots_are_excluded_by_default" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_bots_are_excluded_by_default()).await;
                            });
                        }),
                        "test_bots_can_be_included_with_all_mode" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_bots_can_be_included_with_all_mode()).await;
                            });
                        }),
                        "test_bots_only_mode_excludes_human_members" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_bots_only_mode_excludes_human_members()).await;
                            });
                        }),
                        "test_support_has_role_bulk_action_and_panel" => __xlate_catch(|| {
                            self.test_support_has_role_bulk_action_and_panel();
                        }),
                        "test_selected_role_is_checked_against_bot_hierarchy" => {
                            __xlate_catch(|| {
                                self.test_selected_role_is_checked_against_bot_hierarchy();
                            })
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
    pub async fn __xlate_run_cleanups_async(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_language_has_its_own_support_genre" => __xlate_catch(|| {
                            self.test_language_has_its_own_support_genre();
                        }),
                        "test_adds_only_members_without_role" => {
                            __xlate_catch_future(async {
                                (self.test_adds_only_members_without_role()).await;
                            })
                            .await
                        }
                        "test_removes_only_members_with_role" => {
                            __xlate_catch_future(async {
                                (self.test_removes_only_members_with_role()).await;
                            })
                            .await
                        }
                        "test_bots_are_excluded_by_default" => {
                            __xlate_catch_future(async {
                                (self.test_bots_are_excluded_by_default()).await;
                            })
                            .await
                        }
                        "test_bots_can_be_included_with_all_mode" => {
                            __xlate_catch_future(async {
                                (self.test_bots_can_be_included_with_all_mode()).await;
                            })
                            .await
                        }
                        "test_bots_only_mode_excludes_human_members" => {
                            __xlate_catch_future(async {
                                (self.test_bots_only_mode_excludes_human_members()).await;
                            })
                            .await
                        }
                        "test_support_has_role_bulk_action_and_panel" => __xlate_catch(|| {
                            self.test_support_has_role_bulk_action_and_panel();
                        }),
                        "test_selected_role_is_checked_against_bot_hierarchy" => {
                            __xlate_catch(|| {
                                self.test_selected_role_is_checked_against_bot_hierarchy();
                            })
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
    pub fn test_language_has_its_own_support_genre(&mut self) {
        __xlate_assert_not_in(
            __XlatePyVal::Str(("language").to_string()),
            __xlate_py_from_json(&(SUPPORT_ACTIONS_BY_GENRE)),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_adds_only_members_without_role(&mut self) {
        let mut cog = SupportCog(());
        let mut role = FakeRole::new(10);
        let mut members = vec![
            FakeMember::new(1, (), false),
            FakeMember::new(2, vec![role], false),
            FakeMember::new(3, (), false),
        ];
        let mut guild = role_guild(members);
        let (mut affected, mut skipped, mut failed) =
            (cog.bulk_role_update(guild, role, true, "humans")).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        __xlate_index(&members, 1 as i64)
            .add_roles
            .assert_not_awaited();
    }
    pub async fn test_removes_only_members_with_role(&mut self) {
        let mut cog = SupportCog(());
        let mut role = FakeRole::new(10);
        let mut members = vec![
            FakeMember::new(1, vec![role], false),
            FakeMember::new(2, (), false),
            FakeMember::new(3, vec![role], false),
        ];
        let mut guild = role_guild(members);
        let (mut affected, mut skipped, mut failed) =
            (cog.bulk_role_update(guild, role, false, "humans")).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        __xlate_index(&members, 1 as i64)
            .remove_roles
            .assert_not_awaited();
    }
    pub async fn test_bots_are_excluded_by_default(&mut self) {
        let mut cog = SupportCog(());
        let mut role = FakeRole::new(10);
        let mut human = FakeMember::new(1, (), false);
        let mut bot = FakeMember::new(2, (), true);
        let mut guild = role_guild(vec![human, bot]);
        let (mut affected, mut skipped, mut failed) =
            (cog.bulk_role_update(guild, role, true, "humans")).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        human.add_roles.assert_awaited_once();
        bot.add_roles.assert_not_awaited();
    }
    pub async fn test_bots_can_be_included_with_all_mode(&mut self) {
        let mut cog = SupportCog(());
        let mut role = FakeRole::new(10);
        let mut bot = FakeMember::new(2, (), true);
        let mut guild = role_guild(vec![bot]);
        let (mut affected, mut skipped, mut failed) =
            (cog.bulk_role_update(guild, role, true, "all")).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        bot.add_roles.assert_awaited_once();
    }
    pub async fn test_bots_only_mode_excludes_human_members(&mut self) {
        let mut cog = SupportCog(());
        let mut role = FakeRole::new(10);
        let mut human = FakeMember::new(1, (), false);
        let mut bot = FakeMember::new(2, (), true);
        let mut guild = role_guild(vec![human, bot]);
        let (mut affected, mut skipped, mut failed) =
            (cog.bulk_role_update(guild, role, true, "bots")).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        human.add_roles.assert_not_awaited();
        bot.add_roles.assert_awaited_once();
    }
    pub fn test_support_has_role_bulk_action_and_panel(&mut self) {
        __xlate_assert_in(
            __XlatePyVal::Str(("role_bulk").to_string()),
            __XlatePyVal::List(
                (SUPPORT_ACTIONS
                    .iter()
                    .map(|choice| (*choice).value)
                    .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_1| __xlate_py_from_json((__pyv_1)))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("binjou").to_string()),
            __XlatePyVal::List(
                (SUPPORT_ACTIONS
                    .iter()
                    .map(|choice| (*choice).value)
                    .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_3| __xlate_py_from_json((__pyv_3)))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
        let mut view = RoleBulkView(
            SupportCog(()),
            __XlateNamespace::new(vec![]),
            FakeRole::new(10),
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((view.children).len() as i64) as i128),
            __XlatePyVal::Int((4) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        let mut target_select = view
            .children
            .into_iter()
            .filter(|item| todo!("UNIMPLEMENTED: isinstance target/class is not statically known"))
            .map(|item| item)
            .into_iter()
            .next()
            .unwrap_or_else(|| __xlate_raise("StopIteration", String::new()));
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
    }
    pub fn test_selected_role_is_checked_against_bot_hierarchy(&mut self) {
        let mut role = FakeRole::new(20);
        let mut guild = role_guild(vec![]);
        guild.get_attr("me").top_role = FakeRole::new(10);
        let mut view = RoleBulkView(SupportCog(()), guild, role);
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
    }
}

pub struct SupportThinkingReactionTest {
    pub __base: __XlateTestCase,
}
impl SupportThinkingReactionTest {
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
                        "test_raw_reaction_listener_is_registered_on_the_cog" => __xlate_catch(|| { self.test_raw_reaction_listener_is_registered_on_the_cog(); }),
                        "make_cog" => __xlate_catch(|| { self.make_cog(todo!("UNIMPLEMENTED: cleanup method argument")); }),
                        "test_adds_thinking_reaction_when_enabled" => __xlate_catch(|| { __xlate_block_on(async { (self.test_adds_thinking_reaction_when_enabled()).await; }); }),
                        "test_agomuni_thinking_emoji_no_longer_triggers" => __xlate_catch(|| { __xlate_block_on(async { (self.test_agomuni_thinking_emoji_no_longer_triggers()).await; }); }),
                        "test_setting_defaults_to_enabled_for_unconfigured_guild" => __xlate_catch(|| { __xlate_block_on(async { (self.test_setting_defaults_to_enabled_for_unconfigured_guild()).await; }); }),
                        "test_thumbsup_reaction_is_mirrored_with_same_emoji" => __xlate_catch(|| { __xlate_block_on(async { (self.test_thumbsup_reaction_is_mirrored_with_same_emoji()).await; }); }),
                        "test_explicitly_disabled_thumbsup_setting_does_not_mirror" => __xlate_catch(|| { __xlate_block_on(async { (self.test_explicitly_disabled_thumbsup_setting_does_not_mirror()).await; }); }),
                        "test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on" => __xlate_catch(|| { self.test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on(); }),
                        "test_binjou_controls_are_separately_configurable" => __xlate_catch(|| { self.test_binjou_controls_are_separately_configurable(); }),
                        "test_custom_rule_adds_configured_reaction" => __xlate_catch(|| { __xlate_block_on(async { (self.test_custom_rule_adds_configured_reaction()).await; }); }),
                        "test_explicitly_disabled_setting_does_not_mirror" => __xlate_catch(|| { __xlate_block_on(async { (self.test_explicitly_disabled_setting_does_not_mirror()).await; }); }),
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
                        "test_raw_reaction_listener_is_registered_on_the_cog" => __xlate_catch(|| { self.test_raw_reaction_listener_is_registered_on_the_cog(); }),
                        "make_cog" => __xlate_catch(|| { self.make_cog(todo!("UNIMPLEMENTED: cleanup method argument")); }),
                        "test_adds_thinking_reaction_when_enabled" => __xlate_catch_future(async { (self.test_adds_thinking_reaction_when_enabled()).await; }).await,
                        "test_agomuni_thinking_emoji_no_longer_triggers" => __xlate_catch_future(async { (self.test_agomuni_thinking_emoji_no_longer_triggers()).await; }).await,
                        "test_setting_defaults_to_enabled_for_unconfigured_guild" => __xlate_catch_future(async { (self.test_setting_defaults_to_enabled_for_unconfigured_guild()).await; }).await,
                        "test_thumbsup_reaction_is_mirrored_with_same_emoji" => __xlate_catch_future(async { (self.test_thumbsup_reaction_is_mirrored_with_same_emoji()).await; }).await,
                        "test_explicitly_disabled_thumbsup_setting_does_not_mirror" => __xlate_catch_future(async { (self.test_explicitly_disabled_thumbsup_setting_does_not_mirror()).await; }).await,
                        "test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on" => __xlate_catch(|| { self.test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on(); }),
                        "test_binjou_controls_are_separately_configurable" => __xlate_catch(|| { self.test_binjou_controls_are_separately_configurable(); }),
                        "test_custom_rule_adds_configured_reaction" => __xlate_catch_future(async { (self.test_custom_rule_adds_configured_reaction()).await; }).await,
                        "test_explicitly_disabled_setting_does_not_mirror" => __xlate_catch_future(async { (self.test_explicitly_disabled_setting_does_not_mirror()).await; }).await,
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
    pub fn test_raw_reaction_listener_is_registered_on_the_cog(&mut self) {
        let mut listeners = dict(SupportCog.__cog_listeners__);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn make_cog<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `make_cog` has unannotated parameter `enabled`")
    }
    pub async fn test_adds_thinking_reaction_when_enabled(&mut self) {
        let (mut cog, mut store, mut channel, mut message) = self.make_cog(true);
        let mut payload = __XlateNamespace::new(vec![
            ("guild_id".to_string(), serde_json::to_value(&(1)).unwrap()),
            ("user_id".to_string(), serde_json::to_value(&(2)).unwrap()),
            ("emoji".to_string(), serde_json::to_value(&("🤔")).unwrap()),
            (
                "member".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "bot".to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
            (
                "channel_id".to_string(),
                serde_json::to_value(&(3)).unwrap(),
            ),
            (
                "message_id".to_string(),
                serde_json::to_value(&(4)).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:162:8)
        message
            .get_attr("add_reaction")
            .assert_awaited_once_with(THINKING_EMOJI);
        channel
            .get_attr("fetch_message")
            .assert_awaited_once_with(4);
    }
    pub async fn test_agomuni_thinking_emoji_no_longer_triggers(&mut self) {
        let (mut cog, mut store, mut channel, mut message) = self.make_cog(true);
        let mut payload = __XlateNamespace::new(vec![
            ("guild_id".to_string(), serde_json::to_value(&(1)).unwrap()),
            ("user_id".to_string(), serde_json::to_value(&(2)).unwrap()),
            (
                "emoji".to_string(),
                serde_json::to_value(&("<:thinking:1561695212814995596>")).unwrap(),
            ),
            (
                "member".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "bot".to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
            (
                "channel_id".to_string(),
                serde_json::to_value(&(3)).unwrap(),
            ),
            (
                "message_id".to_string(),
                serde_json::to_value(&(4)).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:174:8)
        channel.get_attr("fetch_message").assert_not_awaited();
        message.get_attr("add_reaction").assert_not_awaited();
    }
    pub async fn test_setting_defaults_to_enabled_for_unconfigured_guild(&mut self) {
        let (mut cog, mut store, mut channel, mut message) = self.make_cog(());
        store.set_attr(
            "get",
            serde_json::to_value(
                &(|guild_id, section| serde_json::Value::Object(vec![].into_iter().collect())),
            )
            .unwrap(),
        );
        let mut payload = __XlateNamespace::new(vec![
            ("guild_id".to_string(), serde_json::to_value(&(1)).unwrap()),
            ("user_id".to_string(), serde_json::to_value(&(2)).unwrap()),
            ("emoji".to_string(), serde_json::to_value(&("🤔")).unwrap()),
            (
                "member".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "bot".to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
            (
                "channel_id".to_string(),
                serde_json::to_value(&(3)).unwrap(),
            ),
            (
                "message_id".to_string(),
                serde_json::to_value(&(4)).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:186:8)
        message
            .get_attr("add_reaction")
            .assert_awaited_once_with(THINKING_EMOJI);
    }
    pub async fn test_thumbsup_reaction_is_mirrored_with_same_emoji(&mut self) {
        let (mut cog, mut store, mut channel, mut message) = self.make_cog(());
        let mut payload = __XlateNamespace::new(vec![
            ("guild_id".to_string(), serde_json::to_value(&(1)).unwrap()),
            ("user_id".to_string(), serde_json::to_value(&(2)).unwrap()),
            ("emoji".to_string(), serde_json::to_value(&("👍")).unwrap()),
            (
                "member".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "bot".to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
            (
                "channel_id".to_string(),
                serde_json::to_value(&(3)).unwrap(),
            ),
            (
                "message_id".to_string(),
                serde_json::to_value(&(4)).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:196:8)
        message
            .get_attr("add_reaction")
            .assert_awaited_once_with("👍");
    }
    pub async fn test_explicitly_disabled_thumbsup_setting_does_not_mirror(&mut self) {
        let (mut cog, mut store, mut channel, mut message) = self.make_cog(());
        store.set_attr(
            "get",
            serde_json::to_value(
                &(|guild_id, section| {
                    if section == BINJOU_SECTION {
                        serde_json::Value::Object(
                            vec![(
                                ("thumbsup").to_string(),
                                serde_json::to_value(&(false)).unwrap(),
                            )]
                            .into_iter()
                            .collect(),
                        )
                    } else {
                        serde_json::Value::Object(vec![].into_iter().collect())
                    }
                }),
            )
            .unwrap(),
        );
        let mut payload = __XlateNamespace::new(vec![
            ("guild_id".to_string(), serde_json::to_value(&(1)).unwrap()),
            ("user_id".to_string(), serde_json::to_value(&(2)).unwrap()),
            ("emoji".to_string(), serde_json::to_value(&("👍")).unwrap()),
            (
                "member".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "bot".to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
            (
                "channel_id".to_string(),
                serde_json::to_value(&(3)).unwrap(),
            ),
            (
                "message_id".to_string(),
                serde_json::to_value(&(4)).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:209:8)
        channel.get_attr("fetch_message").assert_not_awaited();
        message.get_attr("add_reaction").assert_not_awaited();
    }
    pub fn test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on(&mut self) {
        let mut store = __XlateNamespace::new(vec![(
            "get".to_string(),
            serde_json::to_value(
                &(|guild_id, section| {
                    if section == THINKING_SECTION {
                        serde_json::Value::Object(
                            vec![(
                                ("enabled").to_string(),
                                serde_json::to_value(&(false)).unwrap(),
                            )]
                            .into_iter()
                            .collect(),
                        )
                    } else {
                        serde_json::Value::Object(vec![].into_iter().collect())
                    }
                }),
            )
            .unwrap(),
        )]);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_binjou_controls_are_separately_configurable(&mut self) {
        let mut view = EmojiBinjouView(
            SupportCog(()),
            serde_json::Value::Object(
                vec![
                    (
                        ("thinking").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("thumbsup").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((view.children).len() as i64) as i128),
            __XlatePyVal::Int((6) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((BINJOU_SECTION).to_string()),
            __XlatePyVal::Str(("binjou").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_custom_rule_adds_configured_reaction(&mut self) {
        let (mut cog, mut store, mut channel, mut message) = self.make_cog(());
        store.set_attr(
            "get",
            serde_json::to_value(
                &(|guild_id, section| {
                    if section == BINJOU_SECTION {
                        serde_json::Value::Object(
                            vec![(
                                ("custom").to_string(),
                                serde_json::to_value(
                                    &(vec![serde_json::Value::Object(
                                        vec![
                                            (
                                                ("source").to_string(),
                                                serde_json::to_value(&("✨")).unwrap(),
                                            ),
                                            (
                                                ("target").to_string(),
                                                serde_json::to_value(&("🎉")).unwrap(),
                                            ),
                                        ]
                                        .into_iter()
                                        .collect(),
                                    )]),
                                )
                                .unwrap(),
                            )]
                            .into_iter()
                            .collect(),
                        )
                    } else {
                        serde_json::Value::Object(vec![].into_iter().collect())
                    }
                }),
            )
            .unwrap(),
        );
        let mut payload = __XlateNamespace::new(vec![
            ("guild_id".to_string(), serde_json::to_value(&(1)).unwrap()),
            ("user_id".to_string(), serde_json::to_value(&(2)).unwrap()),
            ("emoji".to_string(), serde_json::to_value(&("✨")).unwrap()),
            (
                "member".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "bot".to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
            (
                "channel_id".to_string(),
                serde_json::to_value(&(3)).unwrap(),
            ),
            (
                "message_id".to_string(),
                serde_json::to_value(&(4)).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:240:8)
        message
            .get_attr("add_reaction")
            .assert_awaited_once_with("🎉");
    }
    pub async fn test_explicitly_disabled_setting_does_not_mirror(&mut self) {
        let (mut cog, mut store, mut channel, mut message) = self.make_cog(false);
        let mut payload = __XlateNamespace::new(vec![
            ("guild_id".to_string(), serde_json::to_value(&(1)).unwrap()),
            ("user_id".to_string(), serde_json::to_value(&(2)).unwrap()),
            ("emoji".to_string(), serde_json::to_value(&("🤔")).unwrap()),
            (
                "member".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "bot".to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
            (
                "channel_id".to_string(),
                serde_json::to_value(&(3)).unwrap(),
            ),
            (
                "message_id".to_string(),
                serde_json::to_value(&(4)).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:250:8)
        channel.get_attr("fetch_message").assert_not_awaited();
        message.get_attr("add_reaction").assert_not_awaited();
    }
}

pub struct SupportAutoReactTest {
    pub __base: __XlateTestCase,
}
impl SupportAutoReactTest {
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
                        "test_adds_multiple_reactions_for_configured_channel" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_adds_multiple_reactions_for_configured_channel())
                                        .await;
                                });
                            })
                        }
                        "test_auto_react_is_a_server_support_action" => __xlate_catch(|| {
                            self.test_auto_react_is_a_server_support_action();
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
                        "test_adds_multiple_reactions_for_configured_channel" => {
                            __xlate_catch_future(async {
                                (self.test_adds_multiple_reactions_for_configured_channel()).await;
                            })
                            .await
                        }
                        "test_auto_react_is_a_server_support_action" => __xlate_catch(|| {
                            self.test_auto_react_is_a_server_support_action();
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
    pub async fn test_adds_multiple_reactions_for_configured_channel(&mut self) {
        let mut cog = SupportCog(());
        let mut message = __XlateNamespace::new(vec![("guild".to_string(), serde_json::to_value(&(__XlateNamespace::new(vec![("id".to_string(), serde_json::to_value(&(7)).unwrap())]))).unwrap()), ("channel".to_string(), serde_json::to_value(&(__XlateNamespace::new(vec![("id".to_string(), serde_json::to_value(&(8)).unwrap())]))).unwrap()), ("author".to_string(), serde_json::to_value(&(__XlateNamespace::new(vec![("bot".to_string(), serde_json::to_value(&(false)).unwrap())]))).unwrap()), ("add_reaction".to_string(), serde_json::to_value(&(todo!("UNIMPLEMENTED: unittest.mock.AsyncMock is unsupported (mock patching requires indirection the converter does not model)"))).unwrap())]);
        let mut store = __XlateNamespace::new(vec![("ensure_loaded".to_string(), serde_json::to_value(&(todo!("UNIMPLEMENTED: unittest.mock.AsyncMock is unsupported (mock patching requires indirection the converter does not model)"))).unwrap()), ("get".to_string(), serde_json::to_value(&(|guild_id, section| if section == AUTO_REACT_SECTION { serde_json::Value::Object(vec![(("channels").to_string(), (serde_json::Value::Object(vec![(("8").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("🎉").to_string()), serde_json::Value::String(("✨").to_string())])).unwrap())].into_iter().collect())).clone())].into_iter().collect()) } else { serde_json::Value::Object(vec![].into_iter().collect()) })).unwrap())]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:271:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_auto_react_is_a_server_support_action(&mut self) {
        __xlate_assert_in(
            __XlatePyVal::Str(("auto_react").to_string()),
            __XlatePyVal::List(
                (SUPPORT_ACTIONS
                    .iter()
                    .map(|choice| (*choice).value)
                    .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_5| __xlate_py_from_json((__pyv_5)))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        let mut view = AutoReactSettingsView(serde_json::Value::Object(
            vec![(
                ("channels").to_string(),
                (serde_json::Value::Object(
                    vec![(
                        ("8").to_string(),
                        serde_json::to_value(
                            &(vec![serde_json::Value::String(("🎉").to_string())]),
                        )
                        .unwrap(),
                    )]
                    .into_iter()
                    .collect(),
                ))
                .clone(),
            )]
            .into_iter()
            .collect(),
        ));
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
    }
}

pub struct SupportVCLogTest {
    pub __base: __XlateTestCase,
}
impl SupportVCLogTest {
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
                        "make_event" => __xlate_catch(|| {
                            self.make_event(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_vc_log_defaults_to_off_without_destination" => __xlate_catch(|| {
                            self.test_vc_log_defaults_to_off_without_destination();
                        }),
                        "test_join_and_leave_send_embeds_when_enabled" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_join_and_leave_send_embeds_when_enabled()).await;
                            });
                        }),
                        "test_switching_voice_channels_sends_exit_then_join" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_switching_voice_channels_sends_exit_then_join())
                                        .await;
                                });
                            })
                        }
                        "test_disabled_vc_log_sends_nothing" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_disabled_vc_log_sends_nothing()).await;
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
                        "make_event" => __xlate_catch(|| {
                            self.make_event(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_vc_log_defaults_to_off_without_destination" => __xlate_catch(|| {
                            self.test_vc_log_defaults_to_off_without_destination();
                        }),
                        "test_join_and_leave_send_embeds_when_enabled" => {
                            __xlate_catch_future(async {
                                (self.test_join_and_leave_send_embeds_when_enabled()).await;
                            })
                            .await
                        }
                        "test_switching_voice_channels_sends_exit_then_join" => {
                            __xlate_catch_future(async {
                                (self.test_switching_voice_channels_sends_exit_then_join()).await;
                            })
                            .await
                        }
                        "test_disabled_vc_log_sends_nothing" => {
                            __xlate_catch_future(async {
                                (self.test_disabled_vc_log_sends_nothing()).await;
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
    pub fn make_event(
        &mut self,
        enabled: bool,
        channel_id: i64,
    ) -> (
        SupportCog,
        __XlateNamespace,
        __XlateNamespace,
        __XlateNamespace,
    ) {
        let mut guild = __XlateNamespace::new(vec![(
            "id".to_string(),
            serde_json::to_value(&(1)).unwrap(),
        )]);
        let mut target = __XlateNamespace::new(vec![("guild".to_string(), serde_json::to_value(&(guild)).unwrap()), ("send".to_string(), serde_json::to_value(&(todo!("UNIMPLEMENTED: unittest.mock.AsyncMock is unsupported (mock patching requires indirection the converter does not model)"))).unwrap())]);
        let mut bot = __XlateNamespace::new(vec![("get_channel".to_string(), serde_json::to_value(&(|_channel_id| if _channel_id == channel_id { Some(target) } else { { let _ = (()); None } })).unwrap()), ("fetch_channel".to_string(), serde_json::to_value(&(todo!("UNIMPLEMENTED: unittest.mock.AsyncMock is unsupported (mock patching requires indirection the converter does not model)"))).unwrap())]);
        let mut cog = SupportCog(bot);
        let mut store = __XlateNamespace::new(vec![("ensure_loaded".to_string(), serde_json::to_value(&(todo!("UNIMPLEMENTED: unittest.mock.AsyncMock is unsupported (mock patching requires indirection the converter does not model)"))).unwrap()), ("get".to_string(), serde_json::to_value(&(|_guild_id, section| if section == VC_LOG_SECTION { serde_json::Value::Object(vec![(("enabled").to_string(), serde_json::to_value(&(enabled)).unwrap()), (("channel_id").to_string(), serde_json::to_value(&(channel_id)).unwrap())].into_iter().collect()) } else { serde_json::Value::Object(vec![].into_iter().collect()) })).unwrap())]);
        let mut member = __XlateNamespace::new(vec![
            ("bot".to_string(), serde_json::to_value(&(false)).unwrap()),
            ("guild".to_string(), serde_json::to_value(&(guild)).unwrap()),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@5>")).unwrap(),
            ),
        ]);
        (cog, store, member, target)
    }
    pub fn test_vc_log_defaults_to_off_without_destination(&mut self) {
        let mut store = __XlateNamespace::new(vec![(
            "get".to_string(),
            serde_json::to_value(
                &(|_guild_id, _section| serde_json::Value::Object(vec![].into_iter().collect())),
            )
            .unwrap(),
        )]);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("vc_log").to_string()),
            __XlatePyVal::List(
                (SUPPORT_ACTIONS
                    .iter()
                    .map(|choice| (*choice).value)
                    .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_7| __xlate_py_from_json((__pyv_7)))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_join_and_leave_send_embeds_when_enabled(&mut self) {
        let (mut cog, mut store, mut member, mut target) = self.make_event(true, 90);
        let mut voice = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(20)).unwrap()),
            (
                "name".to_string(),
                serde_json::to_value(&("ゲームVC")).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:309:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        let mut sent = target
            .get_attr("send")
            .await_args_list
            .into_iter()
            .map(|call| call.kwargs["embed"])
            .collect::<Vec<_>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
    }
    pub async fn test_switching_voice_channels_sends_exit_then_join(&mut self) {
        let (mut cog, mut store, mut member, mut target) = self.make_event(true, 90);
        let mut before = __XlateNamespace::new(vec![(
            "channel".to_string(),
            serde_json::to_value(
                &(__XlateNamespace::new(vec![
                    ("id".to_string(), serde_json::to_value(&(20)).unwrap()),
                    ("name".to_string(), serde_json::to_value(&("旧VC")).unwrap()),
                ])),
            )
            .unwrap(),
        )]);
        let mut after = __XlateNamespace::new(vec![(
            "channel".to_string(),
            serde_json::to_value(
                &(__XlateNamespace::new(vec![
                    ("id".to_string(), serde_json::to_value(&(21)).unwrap()),
                    ("name".to_string(), serde_json::to_value(&("新VC")).unwrap()),
                ])),
            )
            .unwrap(),
        )]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:324:8)
        let mut sent = target
            .get_attr("send")
            .await_args_list
            .into_iter()
            .map(|call| call.kwargs["embed"])
            .collect::<Vec<_>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_disabled_vc_log_sends_nothing(&mut self) {
        let (mut cog, mut store, mut member, mut target) = self.make_event(false, 90);
        let mut voice = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(20)).unwrap()),
            (
                "name".to_string(),
                serde_json::to_value(&("ゲームVC")).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:332:8)
        target.get_attr("send").assert_not_awaited();
    }
}

pub struct SupportActivityLogTest {
    pub __base: __XlateTestCase,
}
impl SupportActivityLogTest {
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
                        "make_cog" => __xlate_catch(|| {
                            self.make_cog(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_activity_log_defaults_to_off" => __xlate_catch(|| {
                            self.test_activity_log_defaults_to_off();
                        }),
                        "test_moderation_view_has_individual_toggles" => __xlate_catch(|| {
                            self.test_moderation_view_has_individual_toggles();
                        }),
                        "test_message_edit_sends_before_and_after_in_embed" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_message_edit_sends_before_and_after_in_embed())
                                        .await;
                                });
                            })
                        }
                        "test_timeout_sends_executor_target_and_reason" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_timeout_sends_executor_target_and_reason()).await;
                            });
                        }),
                        "test_timeout_uses_discord_py_timed_out_until_and_logs_release" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_timeout_uses_discord_py_timed_out_until_and_logs_release()).await;
                                });
                            })
                        }
                        "test_kick_and_ban_are_logged" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_kick_and_ban_are_logged()).await;
                            });
                        }),
                        "test_disabled_kick_is_not_sent" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_disabled_kick_is_not_sent()).await;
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
                        "make_cog" => __xlate_catch(|| {
                            self.make_cog(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_activity_log_defaults_to_off" => __xlate_catch(|| {
                            self.test_activity_log_defaults_to_off();
                        }),
                        "test_moderation_view_has_individual_toggles" => __xlate_catch(|| {
                            self.test_moderation_view_has_individual_toggles();
                        }),
                        "test_message_edit_sends_before_and_after_in_embed" => {
                            __xlate_catch_future(async {
                                (self.test_message_edit_sends_before_and_after_in_embed()).await;
                            })
                            .await
                        }
                        "test_timeout_sends_executor_target_and_reason" => {
                            __xlate_catch_future(async {
                                (self.test_timeout_sends_executor_target_and_reason()).await;
                            })
                            .await
                        }
                        "test_timeout_uses_discord_py_timed_out_until_and_logs_release" => {
                            __xlate_catch_future(async {
                                (self
                                    .test_timeout_uses_discord_py_timed_out_until_and_logs_release(
                                    ))
                                .await;
                            })
                            .await
                        }
                        "test_kick_and_ban_are_logged" => {
                            __xlate_catch_future(async {
                                (self.test_kick_and_ban_are_logged()).await;
                            })
                            .await
                        }
                        "test_disabled_kick_is_not_sent" => {
                            __xlate_catch_future(async {
                                (self.test_disabled_kick_is_not_sent()).await;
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
    pub fn make_cog<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `make_cog` has unannotated parameter `section`")
    }
    pub fn test_activity_log_defaults_to_off(&mut self) {
        let mut store = __XlateNamespace::new(vec![(
            "get".to_string(),
            serde_json::to_value(
                &(|_guild_id, _section| serde_json::Value::Object(vec![].into_iter().collect())),
            )
            .unwrap(),
        )]);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        let mut moderation = get_activity_log_settings(store, 1, MODERATION_LOG_SECTION);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("message_log").to_string()),
            __XlatePyVal::List(
                (SUPPORT_ACTIONS
                    .iter()
                    .map(|choice| (*choice).value)
                    .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_9| __xlate_py_from_json((__pyv_9)))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("moderation_log").to_string()),
            __XlatePyVal::List(
                (SUPPORT_ACTIONS
                    .iter()
                    .map(|choice| (*choice).value)
                    .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_11| __xlate_py_from_json((__pyv_11)))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_moderation_view_has_individual_toggles(&mut self) {
        let mut view = ActivityLogSettingsView(
            SupportCog(()),
            MODERATION_LOG_SECTION,
            "モデレート",
            "説明",
            serde_json::Value::Object(
                vec![
                    (
                        ("enabled").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("channel_id").to_string(),
                        serde_json::to_value(&(90)).unwrap(),
                    ),
                    (
                        ("timeout_enabled").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("kick_enabled").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("ban_enabled").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
        );
        let mut labels = view
            .children
            .into_iter()
            .filter(|item| hasattr(item, "label"))
            .map(|item| item.label)
            .collect::<Vec<_>>();
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
    }
    pub async fn test_message_edit_sends_before_and_after_in_embed(&mut self) {
        let (mut cog, mut store, mut guild, mut target) = self.make_cog(MESSAGE_LOG_SECTION, true);
        let mut author = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(5)).unwrap()),
            ("bot".to_string(), serde_json::to_value(&(false)).unwrap()),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@5>")).unwrap(),
            ),
            (
                "display_name".to_string(),
                serde_json::to_value(&("編集者")).unwrap(),
            ),
            (
                "display_avatar".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "url".to_string(),
                        serde_json::to_value(&("https://avatar")).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
        ]);
        let mut channel = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(20)).unwrap()),
            (
                "mention".to_string(),
                serde_json::to_value(&("<#20>")).unwrap(),
            ),
        ]);
        let mut before = __XlateNamespace::new(vec![
            ("guild".to_string(), serde_json::to_value(&(guild)).unwrap()),
            (
                "author".to_string(),
                serde_json::to_value(&(author)).unwrap(),
            ),
            (
                "channel".to_string(),
                serde_json::to_value(&(channel)).unwrap(),
            ),
            (
                "content".to_string(),
                serde_json::to_value(&("編集前")).unwrap(),
            ),
        ]);
        let mut after = __XlateNamespace::new(vec![
            ("guild".to_string(), serde_json::to_value(&(guild)).unwrap()),
            (
                "author".to_string(),
                serde_json::to_value(&(author)).unwrap(),
            ),
            (
                "channel".to_string(),
                serde_json::to_value(&(channel)).unwrap(),
            ),
            (
                "content".to_string(),
                serde_json::to_value(&("編集後")).unwrap(),
            ),
            (
                "jump_url".to_string(),
                serde_json::to_value(&("https://message")).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:389:8)
        let mut embed = target.get_attr("send").await_args.kwargs["embed"];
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
    pub async fn test_timeout_sends_executor_target_and_reason(&mut self) {
        let (mut cog, mut store, mut guild, mut target) =
            self.make_cog(MODERATION_LOG_SECTION, true);
        let mut target_member = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(5)).unwrap()),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@5>")).unwrap(),
            ),
        ]);
        let mut executor = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(7)).unwrap()),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@7>")).unwrap(),
            ),
            (
                "display_name".to_string(),
                serde_json::to_value(&("管理者")).unwrap(),
            ),
            (
                "display_avatar".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "url".to_string(),
                        serde_json::to_value(&("https://avatar")).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
        ]);
        let mut entry = __XlateNamespace::new(vec![
            (
                "target".to_string(),
                serde_json::to_value(&(target_member)).unwrap(),
            ),
            (
                "user".to_string(),
                serde_json::to_value(&(executor)).unwrap(),
            ),
            (
                "reason".to_string(),
                serde_json::to_value(&("迷惑行為")).unwrap(),
            ),
            (
                "created_at".to_string(),
                serde_json::to_value(&(__import__("discord").utils.utcnow())).unwrap(),
            ),
        ]);
        async fn audit_logs(kwargs: HashMap<String, Value>) {
            // UNIMPLEMENTED: expression Yield is not supported in v1 (tests/test_support.py:402:12)
        }
        guild.set_attr("audit_logs", serde_json::to_value(&(audit_logs)).unwrap());
        let mut before = __XlateNamespace::new(vec![
            ("guild".to_string(), serde_json::to_value(&(guild)).unwrap()),
            ("id".to_string(), serde_json::to_value(&(5)).unwrap()),
            (
                "communication_disabled_until".to_string(),
                serde_json::to_value(&(())).unwrap(),
            ),
        ]);
        let mut after = __XlateNamespace::new(vec![("guild".to_string(), serde_json::to_value(&(guild)).unwrap()), ("id".to_string(), serde_json::to_value(&(5)).unwrap()), ("mention".to_string(), serde_json::to_value(&("<@5>")).unwrap()), ("communication_disabled_until".to_string(), serde_json::to_value(&(todo!("UNIMPLEMENTED: binary operator `+` on datetime types (None, Some(\"__XlateTimedelta\")) is unsupported"))).unwrap())]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:406:8)
        let mut embed = target.get_attr("send").await_args.kwargs["embed"];
        let mut values = embed
            .fields
            .into_iter()
            .map(|field| (field.name, field.value))
            .collect::<std::collections::HashMap<_, _>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_timeout_uses_discord_py_timed_out_until_and_logs_release(&mut self) {
        let (mut cog, mut store, mut guild, mut target) =
            self.make_cog(MODERATION_LOG_SECTION, true);
        let mut executor = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(7)).unwrap()),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@7>")).unwrap(),
            ),
            (
                "display_name".to_string(),
                serde_json::to_value(&("管理者")).unwrap(),
            ),
        ]);
        guild.set_attr(
            "audit_logs",
            serde_json::to_value(
                &(|| {
                    let _ = &self;
                    SupportActivityLogTest::_audit_entry(executor)
                }),
            )
            .unwrap(),
        );
        let mut before = __XlateNamespace::new(vec![
            ("guild".to_string(), serde_json::to_value(&(guild)).unwrap()),
            ("id".to_string(), serde_json::to_value(&(5)).unwrap()),
            (
                "timed_out_until".to_string(),
                serde_json::to_value(&(__import__("discord").utils.utcnow())).unwrap(),
            ),
        ]);
        let mut after = __XlateNamespace::new(vec![
            ("guild".to_string(), serde_json::to_value(&(guild)).unwrap()),
            ("id".to_string(), serde_json::to_value(&(5)).unwrap()),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@5>")).unwrap(),
            ),
            (
                "timed_out_until".to_string(),
                serde_json::to_value(&(())).unwrap(),
            ),
        ]);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:421:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    // UNIMPLEMENTED: function `_audit_entry` has unannotated parameter(s): executor (tests/test_support.py:426:4)
    pub async fn test_kick_and_ban_are_logged(&mut self) {
        let (mut cog, mut store, mut guild, mut target) =
            self.make_cog(MODERATION_LOG_SECTION, true);
        let mut user = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(5)).unwrap()),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@5>")).unwrap(),
            ),
            ("bot".to_string(), serde_json::to_value(&(false)).unwrap()),
        ]);
        let mut executor = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(7)).unwrap()),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@7>")).unwrap(),
            ),
            (
                "display_name".to_string(),
                serde_json::to_value(&("管理者")).unwrap(),
            ),
        ]);
        async fn audit_logs(kwargs: HashMap<String, Value>) {
            let mut action = kwargs
                .get("action")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "action")))
                .clone();
            if action == __import__("discord").AuditLogAction.kick {
                // UNIMPLEMENTED: expression Yield is not supported in v1 (tests/test_support.py:437:16)
            }
        }
        guild.set_attr("audit_logs", serde_json::to_value(&(audit_logs)).unwrap());
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:439:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        target.get_attr("send").reset_mock();
        guild.set_attr(
            "audit_logs",
            serde_json::to_value(&(|| todo!("UNIMPLEMENTED: keyword arguments are not supported")))
                .unwrap(),
        );
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:445:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_disabled_kick_is_not_sent(&mut self) {
        let (mut cog, mut store, mut guild, mut target) =
            self.make_cog(MODERATION_LOG_SECTION, true);
        store.set_attr(
            "get",
            serde_json::to_value(
                &(|_guild_id, section| {
                    if section == MODERATION_LOG_SECTION {
                        serde_json::Value::Object(
                            vec![
                                (
                                    ("enabled").to_string(),
                                    serde_json::to_value(&(true)).unwrap(),
                                ),
                                (
                                    ("channel_id").to_string(),
                                    serde_json::to_value(&(90)).unwrap(),
                                ),
                                (
                                    ("kick_enabled").to_string(),
                                    serde_json::to_value(&(false)).unwrap(),
                                ),
                            ]
                            .into_iter()
                            .collect(),
                        )
                    } else {
                        serde_json::Value::Object(vec![].into_iter().collect())
                    }
                }),
            )
            .unwrap(),
        );
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_support.py:454:8)
        target.get_attr("send").assert_not_awaited();
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(&__ut_opts, &__ut_name, "tests.test_support", &[("SupportRoleBulkTest", &["test_adds_only_members_without_role", "test_bots_are_excluded_by_default", "test_bots_can_be_included_with_all_mode", "test_bots_only_mode_excludes_human_members", "test_language_has_its_own_support_genre", "test_removes_only_members_with_role", "test_selected_role_is_checked_against_bot_hierarchy", "test_support_has_role_bulk_action_and_panel"]), ("SupportThinkingReactionTest", &["test_adds_thinking_reaction_when_enabled", "test_agomuni_thinking_emoji_no_longer_triggers", "test_binjou_controls_are_separately_configurable", "test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on", "test_custom_rule_adds_configured_reaction", "test_explicitly_disabled_setting_does_not_mirror", "test_explicitly_disabled_thumbsup_setting_does_not_mirror", "test_raw_reaction_listener_is_registered_on_the_cog", "test_setting_defaults_to_enabled_for_unconfigured_guild", "test_thumbsup_reaction_is_mirrored_with_same_emoji"]), ("SupportAutoReactTest", &["test_adds_multiple_reactions_for_configured_channel", "test_auto_react_is_a_server_support_action"]), ("SupportVCLogTest", &["test_disabled_vc_log_sends_nothing", "test_join_and_leave_send_embeds_when_enabled", "test_switching_voice_channels_sends_exit_then_join", "test_vc_log_defaults_to_off_without_destination"]), ("SupportActivityLogTest", &["test_activity_log_defaults_to_off", "test_disabled_kick_is_not_sent", "test_kick_and_ban_are_logged", "test_message_edit_sends_before_and_after_in_embed", "test_moderation_view_has_individual_toggles", "test_timeout_sends_executor_target_and_reason", "test_timeout_uses_discord_py_timed_out_until_and_logs_release"])]) { __ut_result.failed_test(&__ut_name, "tests.test_support"); }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportActivityLogTest",
                "test_activity_log_defaults_to_off",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportActivityLogTest",
                "test_disabled_kick_is_not_sent",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportActivityLogTest",
                "test_kick_and_ban_are_logged",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportActivityLogTest",
                "test_message_edit_sends_before_and_after_in_embed",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportActivityLogTest",
                "test_moderation_view_has_individual_toggles",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportActivityLogTest",
                "test_timeout_sends_executor_target_and_reason",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportActivityLogTest",
                "test_timeout_uses_discord_py_timed_out_until_and_logs_release",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportActivityLogTest",
                        "test_activity_log_defaults_to_off",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_activity_log_defaults_to_off (tests.test_support.SupportActivityLogTest.test_activity_log_defaults_to_off)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_activity_log_defaults_to_off (tests.test_support.SupportActivityLogTest.test_activity_log_defaults_to_off)", "tests.test_support.SupportActivityLogTest.test_activity_log_defaults_to_off", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportActivityLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportActivityLogTest.test_activity_log_defaults_to_off".to_string();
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
                                __ut_case.test_activity_log_defaults_to_off();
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
                        __ut_result.finish_test("test_activity_log_defaults_to_off (tests.test_support.SupportActivityLogTest.test_activity_log_defaults_to_off)", "tests.test_support.SupportActivityLogTest.test_activity_log_defaults_to_off", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportActivityLogTest",
                        "test_disabled_kick_is_not_sent",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_disabled_kick_is_not_sent (tests.test_support.SupportActivityLogTest.test_disabled_kick_is_not_sent)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_disabled_kick_is_not_sent (tests.test_support.SupportActivityLogTest.test_disabled_kick_is_not_sent)", "tests.test_support.SupportActivityLogTest.test_disabled_kick_is_not_sent", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportActivityLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportActivityLogTest.test_disabled_kick_is_not_sent".to_string();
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
                                __ut_case.test_disabled_kick_is_not_sent(),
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
                        __ut_result.finish_test("test_disabled_kick_is_not_sent (tests.test_support.SupportActivityLogTest.test_disabled_kick_is_not_sent)", "tests.test_support.SupportActivityLogTest.test_disabled_kick_is_not_sent", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportActivityLogTest",
                        "test_kick_and_ban_are_logged",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_kick_and_ban_are_logged (tests.test_support.SupportActivityLogTest.test_kick_and_ban_are_logged)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_kick_and_ban_are_logged (tests.test_support.SupportActivityLogTest.test_kick_and_ban_are_logged)", "tests.test_support.SupportActivityLogTest.test_kick_and_ban_are_logged", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportActivityLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportActivityLogTest.test_kick_and_ban_are_logged".to_string();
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
                                __ut_case.test_kick_and_ban_are_logged(),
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
                        __ut_result.finish_test("test_kick_and_ban_are_logged (tests.test_support.SupportActivityLogTest.test_kick_and_ban_are_logged)", "tests.test_support.SupportActivityLogTest.test_kick_and_ban_are_logged", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportActivityLogTest",
                        "test_message_edit_sends_before_and_after_in_embed",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_message_edit_sends_before_and_after_in_embed (tests.test_support.SupportActivityLogTest.test_message_edit_sends_before_and_after_in_embed)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_message_edit_sends_before_and_after_in_embed (tests.test_support.SupportActivityLogTest.test_message_edit_sends_before_and_after_in_embed)", "tests.test_support.SupportActivityLogTest.test_message_edit_sends_before_and_after_in_embed", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportActivityLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportActivityLogTest.test_message_edit_sends_before_and_after_in_embed".to_string();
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
                                __ut_case.test_message_edit_sends_before_and_after_in_embed(),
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
                        __ut_result.finish_test("test_message_edit_sends_before_and_after_in_embed (tests.test_support.SupportActivityLogTest.test_message_edit_sends_before_and_after_in_embed)", "tests.test_support.SupportActivityLogTest.test_message_edit_sends_before_and_after_in_embed", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportActivityLogTest",
                        "test_moderation_view_has_individual_toggles",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_moderation_view_has_individual_toggles (tests.test_support.SupportActivityLogTest.test_moderation_view_has_individual_toggles)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_moderation_view_has_individual_toggles (tests.test_support.SupportActivityLogTest.test_moderation_view_has_individual_toggles)", "tests.test_support.SupportActivityLogTest.test_moderation_view_has_individual_toggles", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportActivityLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportActivityLogTest.test_moderation_view_has_individual_toggles".to_string();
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
                                __ut_case.test_moderation_view_has_individual_toggles();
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
                        __ut_result.finish_test("test_moderation_view_has_individual_toggles (tests.test_support.SupportActivityLogTest.test_moderation_view_has_individual_toggles)", "tests.test_support.SupportActivityLogTest.test_moderation_view_has_individual_toggles", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportActivityLogTest",
                        "test_timeout_sends_executor_target_and_reason",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_timeout_sends_executor_target_and_reason (tests.test_support.SupportActivityLogTest.test_timeout_sends_executor_target_and_reason)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_timeout_sends_executor_target_and_reason (tests.test_support.SupportActivityLogTest.test_timeout_sends_executor_target_and_reason)", "tests.test_support.SupportActivityLogTest.test_timeout_sends_executor_target_and_reason", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportActivityLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportActivityLogTest.test_timeout_sends_executor_target_and_reason".to_string();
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
                                __ut_case.test_timeout_sends_executor_target_and_reason(),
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
                        __ut_result.finish_test("test_timeout_sends_executor_target_and_reason (tests.test_support.SupportActivityLogTest.test_timeout_sends_executor_target_and_reason)", "tests.test_support.SupportActivityLogTest.test_timeout_sends_executor_target_and_reason", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportActivityLogTest",
                        "test_timeout_uses_discord_py_timed_out_until_and_logs_release",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_timeout_uses_discord_py_timed_out_until_and_logs_release (tests.test_support.SupportActivityLogTest.test_timeout_uses_discord_py_timed_out_until_and_logs_release)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_timeout_uses_discord_py_timed_out_until_and_logs_release (tests.test_support.SupportActivityLogTest.test_timeout_uses_discord_py_timed_out_until_and_logs_release)", "tests.test_support.SupportActivityLogTest.test_timeout_uses_discord_py_timed_out_until_and_logs_release", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportActivityLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportActivityLogTest.test_timeout_uses_discord_py_timed_out_until_and_logs_release".to_string();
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
                                __ut_case
                                    .test_timeout_uses_discord_py_timed_out_until_and_logs_release(
                                    ),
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
                        __ut_result.finish_test("test_timeout_uses_discord_py_timed_out_until_and_logs_release (tests.test_support.SupportActivityLogTest.test_timeout_uses_discord_py_timed_out_until_and_logs_release)", "tests.test_support.SupportActivityLogTest.test_timeout_uses_discord_py_timed_out_until_and_logs_release", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportAutoReactTest",
                "test_adds_multiple_reactions_for_configured_channel",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportAutoReactTest",
                "test_auto_react_is_a_server_support_action",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportAutoReactTest",
                        "test_adds_multiple_reactions_for_configured_channel",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_adds_multiple_reactions_for_configured_channel (tests.test_support.SupportAutoReactTest.test_adds_multiple_reactions_for_configured_channel)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_adds_multiple_reactions_for_configured_channel (tests.test_support.SupportAutoReactTest.test_adds_multiple_reactions_for_configured_channel)", "tests.test_support.SupportAutoReactTest.test_adds_multiple_reactions_for_configured_channel", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportAutoReactTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportAutoReactTest.test_adds_multiple_reactions_for_configured_channel".to_string();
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
                                __ut_case.test_adds_multiple_reactions_for_configured_channel(),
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
                        __ut_result.finish_test("test_adds_multiple_reactions_for_configured_channel (tests.test_support.SupportAutoReactTest.test_adds_multiple_reactions_for_configured_channel)", "tests.test_support.SupportAutoReactTest.test_adds_multiple_reactions_for_configured_channel", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportAutoReactTest",
                        "test_auto_react_is_a_server_support_action",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_auto_react_is_a_server_support_action (tests.test_support.SupportAutoReactTest.test_auto_react_is_a_server_support_action)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_auto_react_is_a_server_support_action (tests.test_support.SupportAutoReactTest.test_auto_react_is_a_server_support_action)", "tests.test_support.SupportAutoReactTest.test_auto_react_is_a_server_support_action", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportAutoReactTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportAutoReactTest.test_auto_react_is_a_server_support_action".to_string();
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
                                __ut_case.test_auto_react_is_a_server_support_action();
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
                        __ut_result.finish_test("test_auto_react_is_a_server_support_action (tests.test_support.SupportAutoReactTest.test_auto_react_is_a_server_support_action)", "tests.test_support.SupportAutoReactTest.test_auto_react_is_a_server_support_action", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportRoleBulkTest",
                "test_adds_only_members_without_role",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportRoleBulkTest",
                "test_bots_are_excluded_by_default",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportRoleBulkTest",
                "test_bots_can_be_included_with_all_mode",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportRoleBulkTest",
                "test_bots_only_mode_excludes_human_members",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportRoleBulkTest",
                "test_language_has_its_own_support_genre",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportRoleBulkTest",
                "test_removes_only_members_with_role",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportRoleBulkTest",
                "test_selected_role_is_checked_against_bot_hierarchy",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportRoleBulkTest",
                "test_support_has_role_bulk_action_and_panel",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportRoleBulkTest",
                        "test_adds_only_members_without_role",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_adds_only_members_without_role (tests.test_support.SupportRoleBulkTest.test_adds_only_members_without_role)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_adds_only_members_without_role (tests.test_support.SupportRoleBulkTest.test_adds_only_members_without_role)", "tests.test_support.SupportRoleBulkTest.test_adds_only_members_without_role", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportRoleBulkTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportRoleBulkTest.test_adds_only_members_without_role".to_string();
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
                                __ut_case.test_adds_only_members_without_role(),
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
                        __ut_result.finish_test("test_adds_only_members_without_role (tests.test_support.SupportRoleBulkTest.test_adds_only_members_without_role)", "tests.test_support.SupportRoleBulkTest.test_adds_only_members_without_role", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportRoleBulkTest",
                        "test_bots_are_excluded_by_default",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_bots_are_excluded_by_default (tests.test_support.SupportRoleBulkTest.test_bots_are_excluded_by_default)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_bots_are_excluded_by_default (tests.test_support.SupportRoleBulkTest.test_bots_are_excluded_by_default)", "tests.test_support.SupportRoleBulkTest.test_bots_are_excluded_by_default", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportRoleBulkTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportRoleBulkTest.test_bots_are_excluded_by_default".to_string();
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
                                __ut_case.test_bots_are_excluded_by_default(),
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
                        __ut_result.finish_test("test_bots_are_excluded_by_default (tests.test_support.SupportRoleBulkTest.test_bots_are_excluded_by_default)", "tests.test_support.SupportRoleBulkTest.test_bots_are_excluded_by_default", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportRoleBulkTest",
                        "test_bots_can_be_included_with_all_mode",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_bots_can_be_included_with_all_mode (tests.test_support.SupportRoleBulkTest.test_bots_can_be_included_with_all_mode)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_bots_can_be_included_with_all_mode (tests.test_support.SupportRoleBulkTest.test_bots_can_be_included_with_all_mode)", "tests.test_support.SupportRoleBulkTest.test_bots_can_be_included_with_all_mode", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportRoleBulkTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportRoleBulkTest.test_bots_can_be_included_with_all_mode".to_string();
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
                                __ut_case.test_bots_can_be_included_with_all_mode(),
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
                        __ut_result.finish_test("test_bots_can_be_included_with_all_mode (tests.test_support.SupportRoleBulkTest.test_bots_can_be_included_with_all_mode)", "tests.test_support.SupportRoleBulkTest.test_bots_can_be_included_with_all_mode", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportRoleBulkTest",
                        "test_bots_only_mode_excludes_human_members",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_bots_only_mode_excludes_human_members (tests.test_support.SupportRoleBulkTest.test_bots_only_mode_excludes_human_members)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_bots_only_mode_excludes_human_members (tests.test_support.SupportRoleBulkTest.test_bots_only_mode_excludes_human_members)", "tests.test_support.SupportRoleBulkTest.test_bots_only_mode_excludes_human_members", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportRoleBulkTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportRoleBulkTest.test_bots_only_mode_excludes_human_members".to_string();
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
                                __ut_case.test_bots_only_mode_excludes_human_members(),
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
                        __ut_result.finish_test("test_bots_only_mode_excludes_human_members (tests.test_support.SupportRoleBulkTest.test_bots_only_mode_excludes_human_members)", "tests.test_support.SupportRoleBulkTest.test_bots_only_mode_excludes_human_members", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportRoleBulkTest",
                        "test_language_has_its_own_support_genre",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_language_has_its_own_support_genre (tests.test_support.SupportRoleBulkTest.test_language_has_its_own_support_genre)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_language_has_its_own_support_genre (tests.test_support.SupportRoleBulkTest.test_language_has_its_own_support_genre)", "tests.test_support.SupportRoleBulkTest.test_language_has_its_own_support_genre", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportRoleBulkTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportRoleBulkTest.test_language_has_its_own_support_genre".to_string();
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
                                __ut_case.test_language_has_its_own_support_genre();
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
                        __ut_result.finish_test("test_language_has_its_own_support_genre (tests.test_support.SupportRoleBulkTest.test_language_has_its_own_support_genre)", "tests.test_support.SupportRoleBulkTest.test_language_has_its_own_support_genre", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportRoleBulkTest",
                        "test_removes_only_members_with_role",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_removes_only_members_with_role (tests.test_support.SupportRoleBulkTest.test_removes_only_members_with_role)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_removes_only_members_with_role (tests.test_support.SupportRoleBulkTest.test_removes_only_members_with_role)", "tests.test_support.SupportRoleBulkTest.test_removes_only_members_with_role", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportRoleBulkTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportRoleBulkTest.test_removes_only_members_with_role".to_string();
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
                                __ut_case.test_removes_only_members_with_role(),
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
                        __ut_result.finish_test("test_removes_only_members_with_role (tests.test_support.SupportRoleBulkTest.test_removes_only_members_with_role)", "tests.test_support.SupportRoleBulkTest.test_removes_only_members_with_role", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportRoleBulkTest",
                        "test_selected_role_is_checked_against_bot_hierarchy",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_selected_role_is_checked_against_bot_hierarchy (tests.test_support.SupportRoleBulkTest.test_selected_role_is_checked_against_bot_hierarchy)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_selected_role_is_checked_against_bot_hierarchy (tests.test_support.SupportRoleBulkTest.test_selected_role_is_checked_against_bot_hierarchy)", "tests.test_support.SupportRoleBulkTest.test_selected_role_is_checked_against_bot_hierarchy", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportRoleBulkTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportRoleBulkTest.test_selected_role_is_checked_against_bot_hierarchy".to_string();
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
                                __ut_case.test_selected_role_is_checked_against_bot_hierarchy();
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
                        __ut_result.finish_test("test_selected_role_is_checked_against_bot_hierarchy (tests.test_support.SupportRoleBulkTest.test_selected_role_is_checked_against_bot_hierarchy)", "tests.test_support.SupportRoleBulkTest.test_selected_role_is_checked_against_bot_hierarchy", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportRoleBulkTest",
                        "test_support_has_role_bulk_action_and_panel",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_support_has_role_bulk_action_and_panel (tests.test_support.SupportRoleBulkTest.test_support_has_role_bulk_action_and_panel)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_support_has_role_bulk_action_and_panel (tests.test_support.SupportRoleBulkTest.test_support_has_role_bulk_action_and_panel)", "tests.test_support.SupportRoleBulkTest.test_support_has_role_bulk_action_and_panel", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportRoleBulkTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportRoleBulkTest.test_support_has_role_bulk_action_and_panel".to_string();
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
                                __ut_case.test_support_has_role_bulk_action_and_panel();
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
                        __ut_result.finish_test("test_support_has_role_bulk_action_and_panel (tests.test_support.SupportRoleBulkTest.test_support_has_role_bulk_action_and_panel)", "tests.test_support.SupportRoleBulkTest.test_support_has_role_bulk_action_and_panel", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportThinkingReactionTest",
                "test_adds_thinking_reaction_when_enabled",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportThinkingReactionTest",
                "test_agomuni_thinking_emoji_no_longer_triggers",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportThinkingReactionTest",
                "test_binjou_controls_are_separately_configurable",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportThinkingReactionTest",
                "test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportThinkingReactionTest",
                "test_custom_rule_adds_configured_reaction",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportThinkingReactionTest",
                "test_explicitly_disabled_setting_does_not_mirror",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportThinkingReactionTest",
                "test_explicitly_disabled_thumbsup_setting_does_not_mirror",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportThinkingReactionTest",
                "test_raw_reaction_listener_is_registered_on_the_cog",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportThinkingReactionTest",
                "test_setting_defaults_to_enabled_for_unconfigured_guild",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportThinkingReactionTest",
                "test_thumbsup_reaction_is_mirrored_with_same_emoji",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportThinkingReactionTest",
                        "test_adds_thinking_reaction_when_enabled",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_adds_thinking_reaction_when_enabled (tests.test_support.SupportThinkingReactionTest.test_adds_thinking_reaction_when_enabled)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_adds_thinking_reaction_when_enabled (tests.test_support.SupportThinkingReactionTest.test_adds_thinking_reaction_when_enabled)", "tests.test_support.SupportThinkingReactionTest.test_adds_thinking_reaction_when_enabled", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportThinkingReactionTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportThinkingReactionTest.test_adds_thinking_reaction_when_enabled".to_string();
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
                                __ut_case.test_adds_thinking_reaction_when_enabled(),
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
                        __ut_result.finish_test("test_adds_thinking_reaction_when_enabled (tests.test_support.SupportThinkingReactionTest.test_adds_thinking_reaction_when_enabled)", "tests.test_support.SupportThinkingReactionTest.test_adds_thinking_reaction_when_enabled", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportThinkingReactionTest",
                        "test_agomuni_thinking_emoji_no_longer_triggers",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_agomuni_thinking_emoji_no_longer_triggers (tests.test_support.SupportThinkingReactionTest.test_agomuni_thinking_emoji_no_longer_triggers)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_agomuni_thinking_emoji_no_longer_triggers (tests.test_support.SupportThinkingReactionTest.test_agomuni_thinking_emoji_no_longer_triggers)", "tests.test_support.SupportThinkingReactionTest.test_agomuni_thinking_emoji_no_longer_triggers", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportThinkingReactionTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportThinkingReactionTest.test_agomuni_thinking_emoji_no_longer_triggers".to_string();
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
                                __ut_case.test_agomuni_thinking_emoji_no_longer_triggers(),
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
                        __ut_result.finish_test("test_agomuni_thinking_emoji_no_longer_triggers (tests.test_support.SupportThinkingReactionTest.test_agomuni_thinking_emoji_no_longer_triggers)", "tests.test_support.SupportThinkingReactionTest.test_agomuni_thinking_emoji_no_longer_triggers", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportThinkingReactionTest",
                        "test_binjou_controls_are_separately_configurable",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_binjou_controls_are_separately_configurable (tests.test_support.SupportThinkingReactionTest.test_binjou_controls_are_separately_configurable)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_binjou_controls_are_separately_configurable (tests.test_support.SupportThinkingReactionTest.test_binjou_controls_are_separately_configurable)", "tests.test_support.SupportThinkingReactionTest.test_binjou_controls_are_separately_configurable", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportThinkingReactionTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportThinkingReactionTest.test_binjou_controls_are_separately_configurable".to_string();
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
                                __ut_case.test_binjou_controls_are_separately_configurable();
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
                        __ut_result.finish_test("test_binjou_controls_are_separately_configurable (tests.test_support.SupportThinkingReactionTest.test_binjou_controls_are_separately_configurable)", "tests.test_support.SupportThinkingReactionTest.test_binjou_controls_are_separately_configurable", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_support", "SupportThinkingReactionTest", "test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on (tests.test_support.SupportThinkingReactionTest.test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on (tests.test_support.SupportThinkingReactionTest.test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on)", "tests.test_support.SupportThinkingReactionTest.test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = SupportThinkingReactionTest::new();
__ut_case.__base.test_id = "tests.test_support.SupportThinkingReactionTest.test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on (tests.test_support.SupportThinkingReactionTest.test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on)", "tests.test_support.SupportThinkingReactionTest.test_binjou_settings_preserve_legacy_thinking_choice_and_default_thumbsup_on", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportThinkingReactionTest",
                        "test_custom_rule_adds_configured_reaction",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_custom_rule_adds_configured_reaction (tests.test_support.SupportThinkingReactionTest.test_custom_rule_adds_configured_reaction)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_custom_rule_adds_configured_reaction (tests.test_support.SupportThinkingReactionTest.test_custom_rule_adds_configured_reaction)", "tests.test_support.SupportThinkingReactionTest.test_custom_rule_adds_configured_reaction", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportThinkingReactionTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportThinkingReactionTest.test_custom_rule_adds_configured_reaction".to_string();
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
                                __ut_case.test_custom_rule_adds_configured_reaction(),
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
                        __ut_result.finish_test("test_custom_rule_adds_configured_reaction (tests.test_support.SupportThinkingReactionTest.test_custom_rule_adds_configured_reaction)", "tests.test_support.SupportThinkingReactionTest.test_custom_rule_adds_configured_reaction", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportThinkingReactionTest",
                        "test_explicitly_disabled_setting_does_not_mirror",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_explicitly_disabled_setting_does_not_mirror (tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_setting_does_not_mirror)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_explicitly_disabled_setting_does_not_mirror (tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_setting_does_not_mirror)", "tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_setting_does_not_mirror", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportThinkingReactionTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_setting_does_not_mirror".to_string();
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
                                __ut_case.test_explicitly_disabled_setting_does_not_mirror(),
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
                        __ut_result.finish_test("test_explicitly_disabled_setting_does_not_mirror (tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_setting_does_not_mirror)", "tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_setting_does_not_mirror", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportThinkingReactionTest",
                        "test_explicitly_disabled_thumbsup_setting_does_not_mirror",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_explicitly_disabled_thumbsup_setting_does_not_mirror (tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_thumbsup_setting_does_not_mirror)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_explicitly_disabled_thumbsup_setting_does_not_mirror (tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_thumbsup_setting_does_not_mirror)", "tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_thumbsup_setting_does_not_mirror", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportThinkingReactionTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_thumbsup_setting_does_not_mirror".to_string();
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
                                __ut_case
                                    .test_explicitly_disabled_thumbsup_setting_does_not_mirror(),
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
                        __ut_result.finish_test("test_explicitly_disabled_thumbsup_setting_does_not_mirror (tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_thumbsup_setting_does_not_mirror)", "tests.test_support.SupportThinkingReactionTest.test_explicitly_disabled_thumbsup_setting_does_not_mirror", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportThinkingReactionTest",
                        "test_raw_reaction_listener_is_registered_on_the_cog",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_raw_reaction_listener_is_registered_on_the_cog (tests.test_support.SupportThinkingReactionTest.test_raw_reaction_listener_is_registered_on_the_cog)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_raw_reaction_listener_is_registered_on_the_cog (tests.test_support.SupportThinkingReactionTest.test_raw_reaction_listener_is_registered_on_the_cog)", "tests.test_support.SupportThinkingReactionTest.test_raw_reaction_listener_is_registered_on_the_cog", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportThinkingReactionTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportThinkingReactionTest.test_raw_reaction_listener_is_registered_on_the_cog".to_string();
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
                                __ut_case.test_raw_reaction_listener_is_registered_on_the_cog();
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
                        __ut_result.finish_test("test_raw_reaction_listener_is_registered_on_the_cog (tests.test_support.SupportThinkingReactionTest.test_raw_reaction_listener_is_registered_on_the_cog)", "tests.test_support.SupportThinkingReactionTest.test_raw_reaction_listener_is_registered_on_the_cog", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportThinkingReactionTest",
                        "test_setting_defaults_to_enabled_for_unconfigured_guild",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_setting_defaults_to_enabled_for_unconfigured_guild (tests.test_support.SupportThinkingReactionTest.test_setting_defaults_to_enabled_for_unconfigured_guild)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_setting_defaults_to_enabled_for_unconfigured_guild (tests.test_support.SupportThinkingReactionTest.test_setting_defaults_to_enabled_for_unconfigured_guild)", "tests.test_support.SupportThinkingReactionTest.test_setting_defaults_to_enabled_for_unconfigured_guild", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportThinkingReactionTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportThinkingReactionTest.test_setting_defaults_to_enabled_for_unconfigured_guild".to_string();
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
                                __ut_case.test_setting_defaults_to_enabled_for_unconfigured_guild(),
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
                        __ut_result.finish_test("test_setting_defaults_to_enabled_for_unconfigured_guild (tests.test_support.SupportThinkingReactionTest.test_setting_defaults_to_enabled_for_unconfigured_guild)", "tests.test_support.SupportThinkingReactionTest.test_setting_defaults_to_enabled_for_unconfigured_guild", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportThinkingReactionTest",
                        "test_thumbsup_reaction_is_mirrored_with_same_emoji",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_thumbsup_reaction_is_mirrored_with_same_emoji (tests.test_support.SupportThinkingReactionTest.test_thumbsup_reaction_is_mirrored_with_same_emoji)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_thumbsup_reaction_is_mirrored_with_same_emoji (tests.test_support.SupportThinkingReactionTest.test_thumbsup_reaction_is_mirrored_with_same_emoji)", "tests.test_support.SupportThinkingReactionTest.test_thumbsup_reaction_is_mirrored_with_same_emoji", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportThinkingReactionTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportThinkingReactionTest.test_thumbsup_reaction_is_mirrored_with_same_emoji".to_string();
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
                                __ut_case.test_thumbsup_reaction_is_mirrored_with_same_emoji(),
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
                        __ut_result.finish_test("test_thumbsup_reaction_is_mirrored_with_same_emoji (tests.test_support.SupportThinkingReactionTest.test_thumbsup_reaction_is_mirrored_with_same_emoji)", "tests.test_support.SupportThinkingReactionTest.test_thumbsup_reaction_is_mirrored_with_same_emoji", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportVCLogTest",
                "test_disabled_vc_log_sends_nothing",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportVCLogTest",
                "test_join_and_leave_send_embeds_when_enabled",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportVCLogTest",
                "test_switching_voice_channels_sends_exit_then_join",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_support",
                "SupportVCLogTest",
                "test_vc_log_defaults_to_off_without_destination",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportVCLogTest",
                        "test_disabled_vc_log_sends_nothing",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_disabled_vc_log_sends_nothing (tests.test_support.SupportVCLogTest.test_disabled_vc_log_sends_nothing)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_disabled_vc_log_sends_nothing (tests.test_support.SupportVCLogTest.test_disabled_vc_log_sends_nothing)", "tests.test_support.SupportVCLogTest.test_disabled_vc_log_sends_nothing", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportVCLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportVCLogTest.test_disabled_vc_log_sends_nothing".to_string();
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
                                __ut_case.test_disabled_vc_log_sends_nothing(),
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
                        __ut_result.finish_test("test_disabled_vc_log_sends_nothing (tests.test_support.SupportVCLogTest.test_disabled_vc_log_sends_nothing)", "tests.test_support.SupportVCLogTest.test_disabled_vc_log_sends_nothing", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportVCLogTest",
                        "test_join_and_leave_send_embeds_when_enabled",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_join_and_leave_send_embeds_when_enabled (tests.test_support.SupportVCLogTest.test_join_and_leave_send_embeds_when_enabled)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_join_and_leave_send_embeds_when_enabled (tests.test_support.SupportVCLogTest.test_join_and_leave_send_embeds_when_enabled)", "tests.test_support.SupportVCLogTest.test_join_and_leave_send_embeds_when_enabled", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportVCLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportVCLogTest.test_join_and_leave_send_embeds_when_enabled".to_string();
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
                                __ut_case.test_join_and_leave_send_embeds_when_enabled(),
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
                        __ut_result.finish_test("test_join_and_leave_send_embeds_when_enabled (tests.test_support.SupportVCLogTest.test_join_and_leave_send_embeds_when_enabled)", "tests.test_support.SupportVCLogTest.test_join_and_leave_send_embeds_when_enabled", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportVCLogTest",
                        "test_switching_voice_channels_sends_exit_then_join",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_switching_voice_channels_sends_exit_then_join (tests.test_support.SupportVCLogTest.test_switching_voice_channels_sends_exit_then_join)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_switching_voice_channels_sends_exit_then_join (tests.test_support.SupportVCLogTest.test_switching_voice_channels_sends_exit_then_join)", "tests.test_support.SupportVCLogTest.test_switching_voice_channels_sends_exit_then_join", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportVCLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportVCLogTest.test_switching_voice_channels_sends_exit_then_join".to_string();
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
                                __ut_case.test_switching_voice_channels_sends_exit_then_join(),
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
                        __ut_result.finish_test("test_switching_voice_channels_sends_exit_then_join (tests.test_support.SupportVCLogTest.test_switching_voice_channels_sends_exit_then_join)", "tests.test_support.SupportVCLogTest.test_switching_voice_channels_sends_exit_then_join", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_support",
                        "SupportVCLogTest",
                        "test_vc_log_defaults_to_off_without_destination",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_vc_log_defaults_to_off_without_destination (tests.test_support.SupportVCLogTest.test_vc_log_defaults_to_off_without_destination)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_vc_log_defaults_to_off_without_destination (tests.test_support.SupportVCLogTest.test_vc_log_defaults_to_off_without_destination)", "tests.test_support.SupportVCLogTest.test_vc_log_defaults_to_off_without_destination", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SupportVCLogTest::new();
                        __ut_case.__base.test_id = "tests.test_support.SupportVCLogTest.test_vc_log_defaults_to_off_without_destination".to_string();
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
                                __ut_case.test_vc_log_defaults_to_off_without_destination();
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
                        __ut_result.finish_test("test_vc_log_defaults_to_off_without_destination (tests.test_support.SupportVCLogTest.test_vc_log_defaults_to_off_without_destination)", "tests.test_support.SupportVCLogTest.test_vc_log_defaults_to_off_without_destination", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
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
