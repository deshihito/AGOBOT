//! アクションレジストリ（core/action_registry）の整合性テスト。
//!
//! - 全アクション id が一意で、既存の正リスト（GENERAL_ACTIONS / SUPPORT_ACTIONS /
//!   GAME_ORDER）と一致すること
//! - SHORTCUT_ROOTS がレジストリから生成され、従来 SHORTCUT_ROOTS に欠落していた
//!   /support の15件がショートカット候補に含まれること
//! - AI tools 候補で BLOCKED 相当が除外され、従来許可分が残ること
//! - ParamSpec / ActionSpec の整合性検証が効くこと
//! を確かめる。

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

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

// import sys (mapped)

// import unittest (mapped)

// import pathlib (mapped)

pub fn __data_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            1 as i64,
        )
    })
}

// project import `core.general` resolved via crate::

pub use crate::core::general::action_registry::ActionRegistry;
pub use crate::core::general::action_registry::ActionSpec;
pub use crate::core::general::action_registry::ParamSpec;

pub fn __data_MISSING_SUPPORT_VALUES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "sticky".to_string(),
            "giveaway".to_string(),
            "auth_panel".to_string(),
            "role_panel".to_string(),
            "language".to_string(),
            "auto_react".to_string(),
            "sns_youtube".to_string(),
            "quest_notify".to_string(),
            "levelup_notify".to_string(),
            "voice_trigger".to_string(),
            "sokunuke_settings".to_string(),
        ])
    })
}

pub struct RegistryConsistencyTest {
    pub __base: __XlateTestCase,
}
impl RegistryConsistencyTest {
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
                        "test_ids_are_unique_and_well_formed" => __xlate_catch(|| {
                            self.test_ids_are_unique_and_well_formed();
                        }),
                        "test_support_registration_matches_support_actions" => {
                            __xlate_catch(|| {
                                self.test_support_registration_matches_support_actions();
                            })
                        }
                        "test_general_registration_matches_general_actions" => {
                            __xlate_catch(|| {
                                self.test_general_registration_matches_general_actions();
                            })
                        }
                        "test_game_registration_matches_game_order" => __xlate_catch(|| {
                            self.test_game_registration_matches_game_order();
                        }),
                        "test_vc_includes_changer_start" => __xlate_catch(|| {
                            self.test_vc_includes_changer_start();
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
    pub fn __classvar_registry() -> &'static std::sync::Mutex<ActionRegistry> {
        static DATA: std::sync::OnceLock<std::sync::Mutex<ActionRegistry>> =
            std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            std::sync::Mutex::new(crate::core::general::action_registry::ActionRegistry::new(
                Vec::new(),
            ))
        })
    }
    pub fn setUpClass() {
        *RegistryConsistencyTest::__classvar_registry()
            .lock()
            .unwrap() = crate::core::general::action_registry::default_registry();
    }
    pub fn test_ids_are_unique_and_well_formed(&mut self) {
        let mut specs = RegistryConsistencyTest::__classvar_registry()
            .lock()
            .unwrap()
            .clone()
            .all();
        let mut ids = specs.iter().map(|spec| (*spec).id).collect::<Vec<_>>();
        __xlate_assert_eq(
            __XlatePyVal::Int(((ids).len() as i64) as i128),
            __XlatePyVal::Int(
                ((ids
                    .iter()
                    .cloned()
                    .collect::<std::collections::HashSet<_>>())
                .len() as i64) as i128,
            ),
            self.__base.long_message,
            None,
        );
        for spec in specs {
            __xlate_assert_eq(
                __XlatePyVal::Str((spec.id).to_string()),
                __XlatePyVal::Str((format!("{}:{}", spec.root, spec.value)).to_string()),
                self.__base.long_message,
                None,
            );
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
        }
    }
    pub fn test_support_registration_matches_support_actions(&mut self) {
        // project import `cogs.support` resolved via crate::
        use crate::core::support::server_assist::discover_features;
        let mut registered = RegistryConsistencyTest::__classvar_registry()
            .lock()
            .unwrap()
            .clone()
            .by_root("support".to_string())
            .iter()
            .map(|spec| (*spec).value)
            .collect::<std::collections::HashSet<_>>();
        let mut expected = crate::core::support::common::__data_SUPPORT_ACTIONS()
            .iter()
            .map(|choice| (*choice).value)
            .collect::<std::collections::HashSet<_>>();
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (discover_features(false)
                    .iter()
                    .map(|feature| format!("assist_{}", (*feature).key))
                    .collect::<std::collections::HashSet<_>>()
                    <= expected),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str(("server_assist").to_string()),
            __XlatePyVal::Set(
                (expected)
                    .iter()
                    .map(|__pyv_1| __xlate_py_from_json((__pyv_1)))
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Set(
                (registered)
                    .iter()
                    .map(|__pyv_3| __XlatePyVal::Str((__pyv_3).to_string()))
                    .collect(),
            ),
            __XlatePyVal::Set(
                (expected)
                    .iter()
                    .map(|__pyv_5| __xlate_py_from_json((__pyv_5)))
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((registered).len() as i64) as i128),
            __XlatePyVal::Int(
                ((crate::core::support::common::__data_SUPPORT_ACTIONS()).len() as i64) as i128,
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_general_registration_matches_general_actions(&mut self) {
        use crate::core::general::common::GENERAL_ACTIONS;
        let mut registered = RegistryConsistencyTest::__classvar_registry()
            .lock()
            .unwrap()
            .clone()
            .by_root("general".to_string())
            .iter()
            .map(|spec| (*spec).value)
            .collect::<std::collections::HashSet<_>>();
        let mut expected =
            todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_game_registration_matches_game_order(&mut self) {
        use crate::core::game::hub::game_guides::GAME_ORDER;
        let mut registered = RegistryConsistencyTest::__classvar_registry()
            .lock()
            .unwrap()
            .clone()
            .by_root("game".to_string())
            .iter()
            .map(|spec| (*spec).value)
            .collect::<std::collections::HashSet<_>>();
        __xlate_assert_eq(
            __XlatePyVal::Set(
                (registered)
                    .iter()
                    .map(|__pyv_9| __XlatePyVal::Str((__pyv_9).to_string()))
                    .collect(),
            ),
            __XlatePyVal::Set(
                (((GAME_ORDER)
                    .iter()
                    .cloned()
                    .map(|game| format!("game:{}", game))
                    .collect::<std::collections::HashSet<_>>())
                .union(&(std::collections::HashSet::from(["game:monthly_king".to_string()])))
                .cloned()
                .collect::<std::collections::HashSet<_>>())
                .iter()
                .map(|__pyv_11| __XlatePyVal::Str((__pyv_11).to_string()))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_vc_includes_changer_start(&mut self) {
        let mut vc_values = RegistryConsistencyTest::__classvar_registry()
            .lock()
            .unwrap()
            .clone()
            .by_root("vc".to_string())
            .iter()
            .map(|spec| (*spec).value)
            .collect::<std::collections::HashSet<_>>();
        __xlate_assert_in(
            __XlatePyVal::Str(("changer_start").to_string()),
            __XlatePyVal::Set(
                (vc_values)
                    .iter()
                    .map(|__pyv_13| __XlatePyVal::Str((__pyv_13).to_string()))
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((vc_values).len() as i64) as i128),
            __XlatePyVal::Int((47) as i128),
            self.__base.long_message,
            None,
        );
    }
}

pub struct ShortcutRootsGenerationTest {
    pub __base: __XlateTestCase,
}
impl ShortcutRootsGenerationTest {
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
                        "test_shape_and_root_order" => __xlate_catch(|| {
                            self.test_shape_and_root_order();
                        }),
                        "test_support_candidates_cover_all_actions_including_missing_15" => {
                            __xlate_catch(|| {
                                self.test_support_candidates_cover_all_actions_including_missing_15();
                            })
                        }
                        "test_general_candidates_match_legacy_derivation" => __xlate_catch(|| {
                            self.test_general_candidates_match_legacy_derivation();
                        }),
                        "test_game_and_help_candidates_unchanged" => __xlate_catch(|| {
                            self.test_game_and_help_candidates_unchanged();
                        }),
                        "test_generated_roots_equal_registry_generation" => __xlate_catch(|| {
                            self.test_generated_roots_equal_registry_generation();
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
    pub fn __classvar_roots() -> &'static std::sync::Mutex<Option<Value>> {
        static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Value>>> =
            std::sync::OnceLock::new();
        DATA.get_or_init(|| std::sync::Mutex::new(None))
    }
    pub fn setUpClass() {
        // UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): SHORTCUT_ROOTS (tests/test_action_registry.py:99:8)
        *ShortcutRootsGenerationTest::__classvar_roots()
            .lock()
            .unwrap() = Some(serde_json::to_value(&(SHORTCUT_ROOTS)).unwrap());
    }
    pub fn test_shape_and_root_order(&mut self) {
        __xlate_assert_eq(
            __xlate_py_list_of(
                match &(ShortcutRootsGenerationTest::__classvar_roots()
                    .lock()
                    .unwrap()
                    .clone())
                {
                    Some(__pyv_15) => __xlate_py_from_json((__pyv_15)),
                    None => __XlatePyVal::Null,
                },
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Str(("general").to_string()),
                __XlatePyVal::Str(("vc").to_string()),
                __XlatePyVal::Str(("game").to_string()),
                __XlatePyVal::Str(("support").to_string()),
                __XlatePyVal::Str(("help").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
        for (root, (label, items)) in ShortcutRootsGenerationTest::__classvar_roots()
            .lock()
            .unwrap()
            .clone()
            .iter()
        {
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
            for (item_label, value) in items {
                todo!("UNIMPLEMENTED: assertIsInstance: argument type cannot be proven for assertion comparison");
                todo!("UNIMPLEMENTED: assertIsInstance: argument type cannot be proven for assertion comparison");
            }
        }
    }
    pub fn test_support_candidates_cover_all_actions_including_missing_15(&mut self) {
        // project import `cogs.support` resolved via crate::
        use crate::core::support::server_assist::discover_features;
        let mut values = {
            let __v = ((ShortcutRootsGenerationTest::__classvar_roots()
                .lock()
                .unwrap()
                .clone()["support"])
                .get((1) as usize)
                .unwrap_or_else(|| {
                    __xlate_raise("IndexError", "list index out of range".to_string())
                })
                .clone());
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        }
        .filter_map(|__comp_item| {
            let (_label, value) = __comp_item.clone();
            Some(value)
        })
        .collect::<std::collections::HashSet<_>>();
        __xlate_assert_eq(
            __XlatePyVal::Int(((values).len() as i64) as i128),
            __XlatePyVal::Int(
                ((crate::core::support::common::__data_SUPPORT_ACTIONS()).len() as i64) as i128,
            ),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((__data_MISSING_SUPPORT_VALUES() <= values)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (discover_features(false)
                    .iter()
                    .map(|feature| format!("assist_{}", (*feature).key))
                    .collect::<std::collections::HashSet<_>>()
                    <= values),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_general_candidates_match_legacy_derivation(&mut self) {
        use crate::core::general::common::GENERAL_ACTIONS;
        let mut blocked_values =
            crate::core::general::action_registry::__data_MESSAGE_SHORTCUT_BLOCKED_IDS()
                .iter()
                .filter(|action_id| **action_id.starts_with(&"general:"))
                .map(|action_id| {
                    __xlate_index(
                        &{
                            let __m = 1;
                            if __m < 0 {
                                *action_id
                                    .split(&":")
                                    .map(|__s| __s.to_string())
                                    .collect::<Vec<String>>()
                            } else {
                                *action_id
                                    .splitn((__m + 1) as usize, &":")
                                    .map(|__s| __s.to_string())
                                    .collect::<Vec<String>>()
                            }
                        },
                        1 as i64,
                    )
                })
                .collect::<std::collections::HashSet<_>>();
        let mut expected =
            todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
        let mut values = {
            let __v = ((ShortcutRootsGenerationTest::__classvar_roots()
                .lock()
                .unwrap()
                .clone()["general"])
                .get((1) as usize)
                .unwrap_or_else(|| {
                    __xlate_raise("IndexError", "list index out of range".to_string())
                })
                .clone());
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        }
        .filter_map(|__comp_item| {
            let (_label, value) = __comp_item.clone();
            Some(value)
        })
        .collect::<std::collections::HashSet<_>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_game_and_help_candidates_unchanged(&mut self) {
        use crate::core::game::hub::game_guides::GAME_ORDER;
        let mut game_values = {
            let __v = ((ShortcutRootsGenerationTest::__classvar_roots()
                .lock()
                .unwrap()
                .clone()["game"])
                .get((1) as usize)
                .unwrap_or_else(|| {
                    __xlate_raise("IndexError", "list index out of range".to_string())
                })
                .clone());
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        }
        .filter_map(|__comp_item| {
            let (_label, value) = __comp_item.clone();
            Some(value)
        })
        .collect::<Vec<_>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((ShortcutRootsGenerationTest::__classvar_roots()
                    .lock()
                    .unwrap()
                    .clone()["help"])
                    .get((1) as usize)
                    .unwrap_or_else(|| {
                        __xlate_raise("IndexError", "list index out of range".to_string())
                    })
                    .clone()),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Tuple(vec![
                __XlatePyVal::Str(("ヘルプを表示").to_string()),
                __XlatePyVal::Str(("overview").to_string()),
            ])]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_generated_roots_equal_registry_generation(&mut self) {
        let mut generated = crate::core::general::action_registry::build_shortcut_roots({ None });
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

// UNIMPLEMENTED: function `_action_candidates` has unannotated parameter(s): registry (tests/test_action_registry.py:159:0)

pub struct AICandidatesTest {
    pub __base: __XlateTestCase,
}
impl AICandidatesTest {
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
                        "test_blocked_actions_are_excluded" => __xlate_catch(|| {
                            self.test_blocked_actions_are_excluded();
                        }),
                        "test_previously_allowed_actions_remain" => __xlate_catch(|| {
                            self.test_previously_allowed_actions_remain();
                        }),
                        "test_new_support_candidates_exclude_sokunuke_settings" => {
                            __xlate_catch(|| {
                                self.test_new_support_candidates_exclude_sokunuke_settings();
                            })
                        }
                        "test_candidate_shape" => __xlate_catch(|| {
                            self.test_candidate_shape();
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
    pub fn __classvar_candidates() -> &'static std::sync::Mutex<Option<Value>> {
        static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Value>>> =
            std::sync::OnceLock::new();
        DATA.get_or_init(|| std::sync::Mutex::new(None))
    }
    pub fn setUpClass() {
        *AICandidatesTest::__classvar_candidates().lock().unwrap() = Some(_action_candidates(()));
    }
    pub fn test_blocked_actions_are_excluded(&mut self) {
        for key in crate::core::general::action_registry::__data_AI_BLOCKED_IDS()
            .iter()
            .cloned()
        {
            __xlate_assert_not_in(
                __XlatePyVal::Str((key).to_string()),
                match &(AICandidatesTest::__classvar_candidates()
                    .lock()
                    .unwrap()
                    .clone())
                {
                    Some(__pyv_17) => __xlate_py_from_json((__pyv_17)),
                    None => __XlatePyVal::Null,
                },
                self.__base.long_message,
                None,
            );
        }
        for key in {
            let __t = ((
                "support:clear".to_string(),
                "general:pay".to_string(),
                "vc:record_start".to_string(),
                "vc:transcribe_start".to_string(),
                "general:miq_settings".to_string(),
            ));
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
            ]
            .into_iter()
        } {
            __xlate_assert_not_in(
                __XlatePyVal::Str((key).to_string()),
                match &(AICandidatesTest::__classvar_candidates()
                    .lock()
                    .unwrap()
                    .clone())
                {
                    Some(__pyv_19) => __xlate_py_from_json((__pyv_19)),
                    None => __XlatePyVal::Null,
                },
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_previously_allowed_actions_remain(&mut self) {
        for key in {
            let __t = ((
                "vc:join".to_string(),
                "vc:leave".to_string(),
                "support:bumprta_bump".to_string(),
                "support:vc_log".to_string(),
                "vc:record_status".to_string(),
                "vc:record_pitch".to_string(),
                "vc:echo_status".to_string(),
                "vc:karaoke_score".to_string(),
                "vc:changer_stop".to_string(),
                "vc:changer_status".to_string(),
                "vc:gvc_room_list".to_string(),
                "vc:gvc_chat_disconnect".to_string(),
                "vc:tts_stop".to_string(),
                "vc:trigger_panel".to_string(),
                "help:overview".to_string(),
            ));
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
            ]
            .into_iter()
        } {
            __xlate_assert_in(
                __XlatePyVal::Str((key).to_string()),
                match &(AICandidatesTest::__classvar_candidates()
                    .lock()
                    .unwrap()
                    .clone())
                {
                    Some(__pyv_21) => __xlate_py_from_json((__pyv_21)),
                    None => __XlatePyVal::Null,
                },
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_new_support_candidates_exclude_sokunuke_settings(&mut self) {
        __xlate_assert_not_in(
            __XlatePyVal::Str(("support:sokunuke_settings").to_string()),
            match &(AICandidatesTest::__classvar_candidates()
                .lock()
                .unwrap()
                .clone())
            {
                Some(__pyv_23) => __xlate_py_from_json((__pyv_23)),
                None => __XlatePyVal::Null,
            },
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str(("support:sokunuke_status").to_string()),
            match &(AICandidatesTest::__classvar_candidates()
                .lock()
                .unwrap()
                .clone())
            {
                Some(__pyv_25) => __xlate_py_from_json((__pyv_25)),
                None => __XlatePyVal::Null,
            },
            self.__base.long_message,
            None,
        );
        for value in (__data_MISSING_SUPPORT_VALUES())
            .difference(&(std::collections::HashSet::from(["sokunuke_settings".to_string()])))
            .cloned()
            .collect::<std::collections::HashSet<_>>()
            .iter()
            .cloned()
        {
            __xlate_assert_not_in(
                __XlatePyVal::Str((format!("support:{}", value)).to_string()),
                match &(AICandidatesTest::__classvar_candidates()
                    .lock()
                    .unwrap()
                    .clone())
                {
                    Some(__pyv_27) => __xlate_py_from_json((__pyv_27)),
                    None => __XlatePyVal::Null,
                },
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_candidate_shape(&mut self) {
        for (key, item) in AICandidatesTest::__classvar_candidates()
            .lock()
            .unwrap()
            .clone()
            .iter()
        {
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        }
    }
}

pub struct ConfirmTierTest {
    pub __base: __XlateTestCase,
}
impl ConfirmTierTest {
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
                        "test_id_sets_match_the_decision" => __xlate_catch(|| {
                            self.test_id_sets_match_the_decision();
                        }),
                        "test_confirm_specs_keep_aitools_surface" => __xlate_catch(|| {
                            self.test_confirm_specs_keep_aitools_surface();
                        }),
                        "test_blocked_specs_stay_blocked" => __xlate_catch(|| {
                            self.test_blocked_specs_stay_blocked();
                        }),
                        "test_candidates_include_confirm_and_exclude_blocked" => {
                            __xlate_catch(|| {
                                self.test_candidates_include_confirm_and_exclude_blocked();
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
    pub fn __classvar_registry() -> &'static std::sync::Mutex<ActionRegistry> {
        static DATA: std::sync::OnceLock<std::sync::Mutex<ActionRegistry>> =
            std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            std::sync::Mutex::new(crate::core::general::action_registry::ActionRegistry::new(
                Vec::new(),
            ))
        })
    }
    pub fn __classvar_candidates() -> &'static std::sync::Mutex<Option<Value>> {
        static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Value>>> =
            std::sync::OnceLock::new();
        DATA.get_or_init(|| std::sync::Mutex::new(None))
    }
    fn __classvar_CONFIRM_IDS() -> HashSet<String> {
        static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            std::collections::HashSet::from([
                "vc:echo_start".to_string(),
                "vc:karaoke_start".to_string(),
                "vc:global_start".to_string(),
                "vc:match_start".to_string(),
                "vc:changer_start".to_string(),
            ])
        })
        .clone()
    }
    fn __classvar_BLOCKED_IDS() -> HashSet<String> {
        static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            std::collections::HashSet::from([
                "general:pay".to_string(),
                "general:fujo_register".to_string(),
                "general:fujo_freeze".to_string(),
                "general:fujo_panic_disable".to_string(),
                "general:shortcut_manage".to_string(),
                "general:ai_default".to_string(),
                "general:reasoning_default".to_string(),
                "general:miq_settings".to_string(),
                "general:meme_create".to_string(),
                "general:story54".to_string(),
                "general:fast_html".to_string(),
                "general:bg_cutout".to_string(),
                "general:token_buy".to_string(),
                "general:token_sell".to_string(),
                "general:item_buy".to_string(),
                "general:item_use".to_string(),
                "general:box_open".to_string(),
                "general:machine_buy".to_string(),
                "general:workshop_claim".to_string(),
                "general:craft".to_string(),
                "general:mining".to_string(),
                "general:lottery_buy".to_string(),
                "general:steal".to_string(),
                "general:slot".to_string(),
                "general:double".to_string(),
                "general:blackjack".to_string(),
                "general:dice".to_string(),
                "general:bj_duel".to_string(),
                "general:daily_report".to_string(),
                "general:gacha".to_string(),
                "general:item_sell".to_string(),
                "general:starter_claim".to_string(),
                "general:daily_bonus_claim".to_string(),
                "general:craft_commission".to_string(),
                "general:miq_refuse".to_string(),
                "general:miq_create".to_string(),
                "general:ai_chat".to_string(),
                "general:role_shop_manage".to_string(),
                "general:gacha_party".to_string(),
                "general:translation_settings".to_string(),
                "general:optout_settings".to_string(),
                "general:zeta_reset".to_string(),
                "general:status".to_string(),
                "support:clear".to_string(),
                "support:role_bulk".to_string(),
                "support:muted".to_string(),
                "support:ticket".to_string(),
                "support:honeypot".to_string(),
                "support:whisper".to_string(),
                "support:binjou".to_string(),
                "support:message_log".to_string(),
                "support:moderation_log".to_string(),
                "vc:record_start".to_string(),
                "vc:transcribe_start".to_string(),
            ])
        })
        .clone()
    }
    pub fn setUpClass() {
        *ConfirmTierTest::__classvar_registry().lock().unwrap() =
            crate::core::general::action_registry::default_registry();
        *ConfirmTierTest::__classvar_candidates().lock().unwrap() = Some(_action_candidates(
            ConfirmTierTest::__classvar_registry()
                .lock()
                .unwrap()
                .clone(),
        ));
    }
    pub fn test_id_sets_match_the_decision(&mut self) {
        __xlate_assert_eq(
            __xlate_py_set_of(__XlatePyVal::Set(
                (crate::core::general::action_registry::__data_AI_CONFIRM_IDS())
                    .iter()
                    .map(|__pyv_29| __XlatePyVal::Str((__pyv_29).to_string()))
                    .collect(),
            )),
            __XlatePyVal::Set(
                (ConfirmTierTest::__classvar_CONFIRM_IDS())
                    .iter()
                    .map(|__pyv_31| __XlatePyVal::Str((__pyv_31).to_string()))
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_set_of(__XlatePyVal::Set(
                (crate::core::general::action_registry::__data_AI_BLOCKED_IDS())
                    .iter()
                    .map(|__pyv_33| __XlatePyVal::Str((__pyv_33).to_string()))
                    .collect(),
            )),
            __XlatePyVal::Set(
                (ConfirmTierTest::__classvar_BLOCKED_IDS())
                    .iter()
                    .map(|__pyv_35| __XlatePyVal::Str((__pyv_35).to_string()))
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Set(
                ((crate::core::general::action_registry::__data_AI_CONFIRM_IDS())
                    .intersection(&(crate::core::general::action_registry::__data_AI_BLOCKED_IDS()))
                    .cloned()
                    .collect::<std::collections::HashSet<_>>())
                .iter()
                .map(|__pyv_37| __XlatePyVal::Str((__pyv_37).to_string()))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_confirm_specs_keep_aitools_surface(&mut self) {
        for action_id in ConfirmTierTest::__classvar_CONFIRM_IDS().iter().cloned() {
            let mut spec = ConfirmTierTest::__classvar_registry()
                .lock()
                .unwrap()
                .clone()
                .by_id(action_id);
            __xlate_assert_eq(
                __XlatePyVal::Str((spec.risk).to_string()),
                __XlatePyVal::Str(("confirm").to_string()),
                self.__base.long_message,
                Some(format!("{}", action_id)),
            );
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
        }
    }
    pub fn test_blocked_specs_stay_blocked(&mut self) {
        for action_id in ConfirmTierTest::__classvar_BLOCKED_IDS().iter().cloned() {
            let mut spec = ConfirmTierTest::__classvar_registry()
                .lock()
                .unwrap()
                .clone()
                .by_id(action_id);
            __xlate_assert_eq(
                __XlatePyVal::Str((spec.risk).to_string()),
                __XlatePyVal::Str(("blocked").to_string()),
                self.__base.long_message,
                Some(format!("{}", action_id)),
            );
            todo!("UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_candidates_include_confirm_and_exclude_blocked(&mut self) {
        for action_id in ConfirmTierTest::__classvar_CONFIRM_IDS().iter().cloned() {
            __xlate_assert_in(
                __XlatePyVal::Str((action_id).to_string()),
                match &(ConfirmTierTest::__classvar_candidates()
                    .lock()
                    .unwrap()
                    .clone())
                {
                    Some(__pyv_39) => __xlate_py_from_json((__pyv_39)),
                    None => __XlatePyVal::Null,
                },
                self.__base.long_message,
                None,
            );
            __xlate_assert_eq(
                __xlate_py_from_json(
                    &((ConfirmTierTest::__classvar_candidates()
                        .lock()
                        .unwrap()
                        .clone()[action_id])
                        .get("risk")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "risk")))
                        .clone()),
                ),
                __XlatePyVal::Str(("confirm").to_string()),
                self.__base.long_message,
                None,
            );
        }
        for action_id in ConfirmTierTest::__classvar_BLOCKED_IDS().iter().cloned() {
            __xlate_assert_not_in(
                __XlatePyVal::Str((action_id).to_string()),
                match &(ConfirmTierTest::__classvar_candidates()
                    .lock()
                    .unwrap()
                    .clone())
                {
                    Some(__pyv_41) => __xlate_py_from_json((__pyv_41)),
                    None => __XlatePyVal::Null,
                },
                self.__base.long_message,
                None,
            );
        }
    }
}

pub struct SpecValidationTest {
    pub __base: __XlateTestCase,
}
impl SpecValidationTest {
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
                        "test_duplicate_registration_is_an_error" => __xlate_catch(|| {
                            self.test_duplicate_registration_is_an_error();
                        }),
                        "test_action_id_must_match_root_and_value" => __xlate_catch(|| {
                            self.test_action_id_must_match_root_and_value();
                        }),
                        "test_unknown_risk_and_surface_are_errors" => __xlate_catch(|| {
                            self.test_unknown_risk_and_surface_are_errors();
                        }),
                        "test_param_choice_default_must_be_a_choice" => __xlate_catch(|| {
                            self.test_param_choice_default_must_be_a_choice();
                        }),
                        "test_param_duplicate_choices_are_an_error" => __xlate_catch(|| {
                            self.test_param_duplicate_choices_are_an_error();
                        }),
                        "test_param_range_contradiction_is_an_error" => __xlate_catch(|| {
                            self.test_param_range_contradiction_is_an_error();
                        }),
                        "test_param_unknown_type_is_an_error" => __xlate_catch(|| {
                            self.test_param_unknown_type_is_an_error();
                        }),
                        "test_valid_param_and_action_pass" => __xlate_catch(|| {
                            self.test_valid_param_and_action_pass();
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
    pub fn test_duplicate_registration_is_an_error(&mut self) {
        let mut registry = ActionRegistry::new(());
        let mut spec = crate::core::general::action_registry::make_action(
            "general".to_string(),
            "status".to_string(),
            "状態".to_string(),
            "economy".to_string(),
            "経済".to_string(),
            HashMap::new(),
        );
        registry.register(spec);
        let __ut_res_42 = __xlate_catch(|| {
            registry.register(spec);
        });
        let _ = __xlate_check_raises(
            __ut_res_42,
            "ValueError",
            "ValueError",
            None,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_action_id_must_match_root_and_value(&mut self) {
        let __ut_res_43 = __xlate_catch(|| {
            ActionSpec::new(
                "general:wrong".to_string(),
                "general".to_string(),
                "status".to_string(),
                "状態".to_string(),
                "economy".to_string(),
                "経済".to_string(),
                "".to_string(),
                { None },
                "safe".to_string(),
                "".to_string(),
            );
        });
        let _ = __xlate_check_raises(
            __ut_res_43,
            "ValueError",
            "ValueError",
            None,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_unknown_risk_and_surface_are_errors(&mut self) {
        let mut base = serde_json::Value::Object(
            vec![
                (
                    "id".to_string(),
                    serde_json::to_value(&("general:status")).unwrap(),
                ),
                (
                    "root".to_string(),
                    serde_json::to_value(&("general")).unwrap(),
                ),
                (
                    "value".to_string(),
                    serde_json::to_value(&("status")).unwrap(),
                ),
                (
                    "label".to_string(),
                    serde_json::to_value(&("状態")).unwrap(),
                ),
                (
                    "genre".to_string(),
                    serde_json::to_value(&("economy")).unwrap(),
                ),
                (
                    "genre_label".to_string(),
                    serde_json::to_value(&("経済")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let __ut_res_44 = __xlate_catch(|| {
            todo!("UNIMPLEMENTED: keyword arguments are not supported");
        });
        let _ = __xlate_check_raises(
            __ut_res_44,
            "ValueError",
            "ValueError",
            None,
            self.__base.long_message,
            None,
        );
        let __ut_res_45 = __xlate_catch(|| {
            todo!("UNIMPLEMENTED: keyword arguments are not supported");
        });
        let _ = __xlate_check_raises(
            __ut_res_45,
            "ValueError",
            "ValueError",
            None,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_param_choice_default_must_be_a_choice(&mut self) {
        let __ut_res_46 = __xlate_catch(|| {
            ParamSpec::new();
        });
        let _ = __xlate_check_raises(
            __ut_res_46,
            "ValueError",
            "ValueError",
            None,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_param_duplicate_choices_are_an_error(&mut self) {
        let __ut_res_47 = __xlate_catch(|| {
            ParamSpec::new();
        });
        let _ = __xlate_check_raises(
            __ut_res_47,
            "ValueError",
            "ValueError",
            None,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_param_range_contradiction_is_an_error(&mut self) {
        let __ut_res_48 = __xlate_catch(|| {
            ParamSpec::new(
                "delay".to_string(),
                "遅延".to_string(),
                "number".to_string(),
                false,
                {
                    let _ = (());
                    serde_json::Value::Null
                },
                Some(((10) as f64)),
                Some(((1) as f64)),
                "".to_string(),
            );
        });
        let _ = __xlate_check_raises(
            __ut_res_48,
            "ValueError",
            "ValueError",
            None,
            self.__base.long_message,
            None,
        );
        let __ut_res_49 = __xlate_catch(|| {
            ParamSpec::new(
                "delay".to_string(),
                "遅延".to_string(),
                "int".to_string(),
                false,
                serde_json::to_value(&(99)).unwrap(),
                Some(((1) as f64)),
                Some(((10) as f64)),
                "".to_string(),
            );
        });
        let _ = __xlate_check_raises(
            __ut_res_49,
            "ValueError",
            "ValueError",
            None,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_param_unknown_type_is_an_error(&mut self) {
        let __ut_res_50 = __xlate_catch(|| {
            ParamSpec::new(
                "x".to_string(),
                "x".to_string(),
                "unknown".to_string(),
                false,
                {
                    let _ = (());
                    serde_json::Value::Null
                },
                { None },
                { None },
                "".to_string(),
            );
        });
        let _ = __xlate_check_raises(
            __ut_res_50,
            "ValueError",
            "ValueError",
            None,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_valid_param_and_action_pass(&mut self) {
        let mut param = ParamSpec::new(
            "delay".to_string(),
            "遅延".to_string(),
            "number".to_string(),
            false,
            serde_json::to_value(&(1.0)).unwrap(),
            Some(0.1),
            Some(30.0),
            "".to_string(),
        );
        let mut spec = crate::core::general::action_registry::make_action(
            "vc".to_string(),
            "echo_delay".to_string(),
            "やまびこ遅延".to_string(),
            "vc".to_string(),
            "/vc".to_string(),
            HashMap::from([("params".to_string(), (param,))]),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !Vec::<String>::new().contains(&(__data_ROOT().to_string_lossy().into_owned())) {
            {
                let _ = 0;
                let _ = __data_ROOT().to_string_lossy().into_owned();
            };
        }
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(
                    &__ut_opts,
                    &__ut_name,
                    "tests.test_action_registry",
                    &[
                        (
                            "RegistryConsistencyTest",
                            &[
                                "test_game_registration_matches_game_order",
                                "test_general_registration_matches_general_actions",
                                "test_ids_are_unique_and_well_formed",
                                "test_support_registration_matches_support_actions",
                                "test_vc_includes_changer_start",
                            ],
                        ),
                        (
                            "ShortcutRootsGenerationTest",
                            &[
                                "test_game_and_help_candidates_unchanged",
                                "test_general_candidates_match_legacy_derivation",
                                "test_generated_roots_equal_registry_generation",
                                "test_shape_and_root_order",
                                "test_support_candidates_cover_all_actions_including_missing_15",
                            ],
                        ),
                        (
                            "AICandidatesTest",
                            &[
                                "test_blocked_actions_are_excluded",
                                "test_candidate_shape",
                                "test_new_support_candidates_exclude_sokunuke_settings",
                                "test_previously_allowed_actions_remain",
                            ],
                        ),
                        (
                            "ConfirmTierTest",
                            &[
                                "test_blocked_specs_stay_blocked",
                                "test_candidates_include_confirm_and_exclude_blocked",
                                "test_confirm_specs_keep_aitools_surface",
                                "test_id_sets_match_the_decision",
                            ],
                        ),
                        (
                            "SpecValidationTest",
                            &[
                                "test_action_id_must_match_root_and_value",
                                "test_duplicate_registration_is_an_error",
                                "test_param_choice_default_must_be_a_choice",
                                "test_param_duplicate_choices_are_an_error",
                                "test_param_range_contradiction_is_an_error",
                                "test_param_unknown_type_is_an_error",
                                "test_unknown_risk_and_surface_are_errors",
                                "test_valid_param_and_action_pass",
                            ],
                        ),
                    ],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_action_registry");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "AICandidatesTest",
                "test_blocked_actions_are_excluded",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "AICandidatesTest",
                "test_candidate_shape",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "AICandidatesTest",
                "test_new_support_candidates_exclude_sokunuke_settings",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "AICandidatesTest",
                "test_previously_allowed_actions_remain",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_skip.is_none() {
                    let __ut_res = __xlate_catch(|| {
                        AICandidatesTest::setUpClass();
                    });
                    if let Err((__kind, __msg)) = __ut_res {
                        __ut_result.class_error(
                            "setUpClass (tests.test_action_registry.AICandidatesTest)",
                            &__kind,
                            &__msg,
                        );
                        __ut_class_ok = false;
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "AICandidatesTest",
                        "test_blocked_actions_are_excluded",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_blocked_actions_are_excluded (tests.test_action_registry.AICandidatesTest.test_blocked_actions_are_excluded)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_blocked_actions_are_excluded (tests.test_action_registry.AICandidatesTest.test_blocked_actions_are_excluded)", "tests.test_action_registry.AICandidatesTest.test_blocked_actions_are_excluded", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AICandidatesTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.AICandidatesTest.test_blocked_actions_are_excluded".to_string();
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
                                __ut_case.test_blocked_actions_are_excluded();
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
                        __ut_result.finish_test("test_blocked_actions_are_excluded (tests.test_action_registry.AICandidatesTest.test_blocked_actions_are_excluded)", "tests.test_action_registry.AICandidatesTest.test_blocked_actions_are_excluded", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "AICandidatesTest",
                        "test_candidate_shape",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_candidate_shape (tests.test_action_registry.AICandidatesTest.test_candidate_shape)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_candidate_shape (tests.test_action_registry.AICandidatesTest.test_candidate_shape)", "tests.test_action_registry.AICandidatesTest.test_candidate_shape", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AICandidatesTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_action_registry.AICandidatesTest.test_candidate_shape"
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
                                __ut_case.test_candidate_shape();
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
                        __ut_result.finish_test("test_candidate_shape (tests.test_action_registry.AICandidatesTest.test_candidate_shape)", "tests.test_action_registry.AICandidatesTest.test_candidate_shape", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "AICandidatesTest",
                        "test_new_support_candidates_exclude_sokunuke_settings",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_new_support_candidates_exclude_sokunuke_settings (tests.test_action_registry.AICandidatesTest.test_new_support_candidates_exclude_sokunuke_settings)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_new_support_candidates_exclude_sokunuke_settings (tests.test_action_registry.AICandidatesTest.test_new_support_candidates_exclude_sokunuke_settings)", "tests.test_action_registry.AICandidatesTest.test_new_support_candidates_exclude_sokunuke_settings", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AICandidatesTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.AICandidatesTest.test_new_support_candidates_exclude_sokunuke_settings".to_string();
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
                                __ut_case.test_new_support_candidates_exclude_sokunuke_settings();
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
                        __ut_result.finish_test("test_new_support_candidates_exclude_sokunuke_settings (tests.test_action_registry.AICandidatesTest.test_new_support_candidates_exclude_sokunuke_settings)", "tests.test_action_registry.AICandidatesTest.test_new_support_candidates_exclude_sokunuke_settings", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "AICandidatesTest",
                        "test_previously_allowed_actions_remain",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_previously_allowed_actions_remain (tests.test_action_registry.AICandidatesTest.test_previously_allowed_actions_remain)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_previously_allowed_actions_remain (tests.test_action_registry.AICandidatesTest.test_previously_allowed_actions_remain)", "tests.test_action_registry.AICandidatesTest.test_previously_allowed_actions_remain", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AICandidatesTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.AICandidatesTest.test_previously_allowed_actions_remain".to_string();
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
                                __ut_case.test_previously_allowed_actions_remain();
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
                        __ut_result.finish_test("test_previously_allowed_actions_remain (tests.test_action_registry.AICandidatesTest.test_previously_allowed_actions_remain)", "tests.test_action_registry.AICandidatesTest.test_previously_allowed_actions_remain", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "ConfirmTierTest",
                "test_blocked_specs_stay_blocked",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "ConfirmTierTest",
                "test_candidates_include_confirm_and_exclude_blocked",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "ConfirmTierTest",
                "test_confirm_specs_keep_aitools_surface",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "ConfirmTierTest",
                "test_id_sets_match_the_decision",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_skip.is_none() {
                    let __ut_res = __xlate_catch(|| {
                        ConfirmTierTest::setUpClass();
                    });
                    if let Err((__kind, __msg)) = __ut_res {
                        __ut_result.class_error(
                            "setUpClass (tests.test_action_registry.ConfirmTierTest)",
                            &__kind,
                            &__msg,
                        );
                        __ut_class_ok = false;
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "ConfirmTierTest",
                        "test_blocked_specs_stay_blocked",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_blocked_specs_stay_blocked (tests.test_action_registry.ConfirmTierTest.test_blocked_specs_stay_blocked)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_blocked_specs_stay_blocked (tests.test_action_registry.ConfirmTierTest.test_blocked_specs_stay_blocked)", "tests.test_action_registry.ConfirmTierTest.test_blocked_specs_stay_blocked", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ConfirmTierTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.ConfirmTierTest.test_blocked_specs_stay_blocked".to_string();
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
                                __ut_case.test_blocked_specs_stay_blocked();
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
                        __ut_result.finish_test("test_blocked_specs_stay_blocked (tests.test_action_registry.ConfirmTierTest.test_blocked_specs_stay_blocked)", "tests.test_action_registry.ConfirmTierTest.test_blocked_specs_stay_blocked", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "ConfirmTierTest",
                        "test_candidates_include_confirm_and_exclude_blocked",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_candidates_include_confirm_and_exclude_blocked (tests.test_action_registry.ConfirmTierTest.test_candidates_include_confirm_and_exclude_blocked)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_candidates_include_confirm_and_exclude_blocked (tests.test_action_registry.ConfirmTierTest.test_candidates_include_confirm_and_exclude_blocked)", "tests.test_action_registry.ConfirmTierTest.test_candidates_include_confirm_and_exclude_blocked", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ConfirmTierTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.ConfirmTierTest.test_candidates_include_confirm_and_exclude_blocked".to_string();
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
                                __ut_case.test_candidates_include_confirm_and_exclude_blocked();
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
                        __ut_result.finish_test("test_candidates_include_confirm_and_exclude_blocked (tests.test_action_registry.ConfirmTierTest.test_candidates_include_confirm_and_exclude_blocked)", "tests.test_action_registry.ConfirmTierTest.test_candidates_include_confirm_and_exclude_blocked", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "ConfirmTierTest",
                        "test_confirm_specs_keep_aitools_surface",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_confirm_specs_keep_aitools_surface (tests.test_action_registry.ConfirmTierTest.test_confirm_specs_keep_aitools_surface)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_confirm_specs_keep_aitools_surface (tests.test_action_registry.ConfirmTierTest.test_confirm_specs_keep_aitools_surface)", "tests.test_action_registry.ConfirmTierTest.test_confirm_specs_keep_aitools_surface", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ConfirmTierTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.ConfirmTierTest.test_confirm_specs_keep_aitools_surface".to_string();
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
                                __ut_case.test_confirm_specs_keep_aitools_surface();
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
                        __ut_result.finish_test("test_confirm_specs_keep_aitools_surface (tests.test_action_registry.ConfirmTierTest.test_confirm_specs_keep_aitools_surface)", "tests.test_action_registry.ConfirmTierTest.test_confirm_specs_keep_aitools_surface", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "ConfirmTierTest",
                        "test_id_sets_match_the_decision",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_id_sets_match_the_decision (tests.test_action_registry.ConfirmTierTest.test_id_sets_match_the_decision)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_id_sets_match_the_decision (tests.test_action_registry.ConfirmTierTest.test_id_sets_match_the_decision)", "tests.test_action_registry.ConfirmTierTest.test_id_sets_match_the_decision", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ConfirmTierTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.ConfirmTierTest.test_id_sets_match_the_decision".to_string();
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
                                __ut_case.test_id_sets_match_the_decision();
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
                        __ut_result.finish_test("test_id_sets_match_the_decision (tests.test_action_registry.ConfirmTierTest.test_id_sets_match_the_decision)", "tests.test_action_registry.ConfirmTierTest.test_id_sets_match_the_decision", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "RegistryConsistencyTest",
                "test_game_registration_matches_game_order",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "RegistryConsistencyTest",
                "test_general_registration_matches_general_actions",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "RegistryConsistencyTest",
                "test_ids_are_unique_and_well_formed",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "RegistryConsistencyTest",
                "test_support_registration_matches_support_actions",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "RegistryConsistencyTest",
                "test_vc_includes_changer_start",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_skip.is_none() {
                    let __ut_res = __xlate_catch(|| {
                        RegistryConsistencyTest::setUpClass();
                    });
                    if let Err((__kind, __msg)) = __ut_res {
                        __ut_result.class_error(
                            "setUpClass (tests.test_action_registry.RegistryConsistencyTest)",
                            &__kind,
                            &__msg,
                        );
                        __ut_class_ok = false;
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "RegistryConsistencyTest",
                        "test_game_registration_matches_game_order",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_game_registration_matches_game_order (tests.test_action_registry.RegistryConsistencyTest.test_game_registration_matches_game_order)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_game_registration_matches_game_order (tests.test_action_registry.RegistryConsistencyTest.test_game_registration_matches_game_order)", "tests.test_action_registry.RegistryConsistencyTest.test_game_registration_matches_game_order", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RegistryConsistencyTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.RegistryConsistencyTest.test_game_registration_matches_game_order".to_string();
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
                                __ut_case.test_game_registration_matches_game_order();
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
                        __ut_result.finish_test("test_game_registration_matches_game_order (tests.test_action_registry.RegistryConsistencyTest.test_game_registration_matches_game_order)", "tests.test_action_registry.RegistryConsistencyTest.test_game_registration_matches_game_order", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "RegistryConsistencyTest",
                        "test_general_registration_matches_general_actions",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_general_registration_matches_general_actions (tests.test_action_registry.RegistryConsistencyTest.test_general_registration_matches_general_actions)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_general_registration_matches_general_actions (tests.test_action_registry.RegistryConsistencyTest.test_general_registration_matches_general_actions)", "tests.test_action_registry.RegistryConsistencyTest.test_general_registration_matches_general_actions", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RegistryConsistencyTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.RegistryConsistencyTest.test_general_registration_matches_general_actions".to_string();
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
                                __ut_case.test_general_registration_matches_general_actions();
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
                        __ut_result.finish_test("test_general_registration_matches_general_actions (tests.test_action_registry.RegistryConsistencyTest.test_general_registration_matches_general_actions)", "tests.test_action_registry.RegistryConsistencyTest.test_general_registration_matches_general_actions", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "RegistryConsistencyTest",
                        "test_ids_are_unique_and_well_formed",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ids_are_unique_and_well_formed (tests.test_action_registry.RegistryConsistencyTest.test_ids_are_unique_and_well_formed)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ids_are_unique_and_well_formed (tests.test_action_registry.RegistryConsistencyTest.test_ids_are_unique_and_well_formed)", "tests.test_action_registry.RegistryConsistencyTest.test_ids_are_unique_and_well_formed", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RegistryConsistencyTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.RegistryConsistencyTest.test_ids_are_unique_and_well_formed".to_string();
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
                                __ut_case.test_ids_are_unique_and_well_formed();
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
                        __ut_result.finish_test("test_ids_are_unique_and_well_formed (tests.test_action_registry.RegistryConsistencyTest.test_ids_are_unique_and_well_formed)", "tests.test_action_registry.RegistryConsistencyTest.test_ids_are_unique_and_well_formed", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "RegistryConsistencyTest",
                        "test_support_registration_matches_support_actions",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_support_registration_matches_support_actions (tests.test_action_registry.RegistryConsistencyTest.test_support_registration_matches_support_actions)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_support_registration_matches_support_actions (tests.test_action_registry.RegistryConsistencyTest.test_support_registration_matches_support_actions)", "tests.test_action_registry.RegistryConsistencyTest.test_support_registration_matches_support_actions", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RegistryConsistencyTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.RegistryConsistencyTest.test_support_registration_matches_support_actions".to_string();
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
                                __ut_case.test_support_registration_matches_support_actions();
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
                        __ut_result.finish_test("test_support_registration_matches_support_actions (tests.test_action_registry.RegistryConsistencyTest.test_support_registration_matches_support_actions)", "tests.test_action_registry.RegistryConsistencyTest.test_support_registration_matches_support_actions", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "RegistryConsistencyTest",
                        "test_vc_includes_changer_start",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_vc_includes_changer_start (tests.test_action_registry.RegistryConsistencyTest.test_vc_includes_changer_start)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_vc_includes_changer_start (tests.test_action_registry.RegistryConsistencyTest.test_vc_includes_changer_start)", "tests.test_action_registry.RegistryConsistencyTest.test_vc_includes_changer_start", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RegistryConsistencyTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.RegistryConsistencyTest.test_vc_includes_changer_start".to_string();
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
                                __ut_case.test_vc_includes_changer_start();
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
                        __ut_result.finish_test("test_vc_includes_changer_start (tests.test_action_registry.RegistryConsistencyTest.test_vc_includes_changer_start)", "tests.test_action_registry.RegistryConsistencyTest.test_vc_includes_changer_start", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "ShortcutRootsGenerationTest",
                "test_game_and_help_candidates_unchanged",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "ShortcutRootsGenerationTest",
                "test_general_candidates_match_legacy_derivation",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "ShortcutRootsGenerationTest",
                "test_generated_roots_equal_registry_generation",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "ShortcutRootsGenerationTest",
                "test_shape_and_root_order",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "ShortcutRootsGenerationTest",
                "test_support_candidates_cover_all_actions_including_missing_15",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_skip.is_none() {
                    let __ut_res = __xlate_catch(|| {
                        ShortcutRootsGenerationTest::setUpClass();
                    });
                    if let Err((__kind, __msg)) = __ut_res {
                        __ut_result.class_error(
                            "setUpClass (tests.test_action_registry.ShortcutRootsGenerationTest)",
                            &__kind,
                            &__msg,
                        );
                        __ut_class_ok = false;
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "ShortcutRootsGenerationTest",
                        "test_game_and_help_candidates_unchanged",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_game_and_help_candidates_unchanged (tests.test_action_registry.ShortcutRootsGenerationTest.test_game_and_help_candidates_unchanged)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_game_and_help_candidates_unchanged (tests.test_action_registry.ShortcutRootsGenerationTest.test_game_and_help_candidates_unchanged)", "tests.test_action_registry.ShortcutRootsGenerationTest.test_game_and_help_candidates_unchanged", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ShortcutRootsGenerationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.ShortcutRootsGenerationTest.test_game_and_help_candidates_unchanged".to_string();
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
                                __ut_case.test_game_and_help_candidates_unchanged();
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
                        __ut_result.finish_test("test_game_and_help_candidates_unchanged (tests.test_action_registry.ShortcutRootsGenerationTest.test_game_and_help_candidates_unchanged)", "tests.test_action_registry.ShortcutRootsGenerationTest.test_game_and_help_candidates_unchanged", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "ShortcutRootsGenerationTest",
                        "test_general_candidates_match_legacy_derivation",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_general_candidates_match_legacy_derivation (tests.test_action_registry.ShortcutRootsGenerationTest.test_general_candidates_match_legacy_derivation)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_general_candidates_match_legacy_derivation (tests.test_action_registry.ShortcutRootsGenerationTest.test_general_candidates_match_legacy_derivation)", "tests.test_action_registry.ShortcutRootsGenerationTest.test_general_candidates_match_legacy_derivation", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ShortcutRootsGenerationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.ShortcutRootsGenerationTest.test_general_candidates_match_legacy_derivation".to_string();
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
                                __ut_case.test_general_candidates_match_legacy_derivation();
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
                        __ut_result.finish_test("test_general_candidates_match_legacy_derivation (tests.test_action_registry.ShortcutRootsGenerationTest.test_general_candidates_match_legacy_derivation)", "tests.test_action_registry.ShortcutRootsGenerationTest.test_general_candidates_match_legacy_derivation", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "ShortcutRootsGenerationTest",
                        "test_generated_roots_equal_registry_generation",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_generated_roots_equal_registry_generation (tests.test_action_registry.ShortcutRootsGenerationTest.test_generated_roots_equal_registry_generation)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_generated_roots_equal_registry_generation (tests.test_action_registry.ShortcutRootsGenerationTest.test_generated_roots_equal_registry_generation)", "tests.test_action_registry.ShortcutRootsGenerationTest.test_generated_roots_equal_registry_generation", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ShortcutRootsGenerationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.ShortcutRootsGenerationTest.test_generated_roots_equal_registry_generation".to_string();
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
                                __ut_case.test_generated_roots_equal_registry_generation();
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
                        __ut_result.finish_test("test_generated_roots_equal_registry_generation (tests.test_action_registry.ShortcutRootsGenerationTest.test_generated_roots_equal_registry_generation)", "tests.test_action_registry.ShortcutRootsGenerationTest.test_generated_roots_equal_registry_generation", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "ShortcutRootsGenerationTest",
                        "test_shape_and_root_order",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_shape_and_root_order (tests.test_action_registry.ShortcutRootsGenerationTest.test_shape_and_root_order)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_shape_and_root_order (tests.test_action_registry.ShortcutRootsGenerationTest.test_shape_and_root_order)", "tests.test_action_registry.ShortcutRootsGenerationTest.test_shape_and_root_order", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ShortcutRootsGenerationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.ShortcutRootsGenerationTest.test_shape_and_root_order".to_string();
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
                                __ut_case.test_shape_and_root_order();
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
                        __ut_result.finish_test("test_shape_and_root_order (tests.test_action_registry.ShortcutRootsGenerationTest.test_shape_and_root_order)", "tests.test_action_registry.ShortcutRootsGenerationTest.test_shape_and_root_order", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "ShortcutRootsGenerationTest",
                        "test_support_candidates_cover_all_actions_including_missing_15",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_support_candidates_cover_all_actions_including_missing_15 (tests.test_action_registry.ShortcutRootsGenerationTest.test_support_candidates_cover_all_actions_including_missing_15)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_support_candidates_cover_all_actions_including_missing_15 (tests.test_action_registry.ShortcutRootsGenerationTest.test_support_candidates_cover_all_actions_including_missing_15)", "tests.test_action_registry.ShortcutRootsGenerationTest.test_support_candidates_cover_all_actions_including_missing_15", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ShortcutRootsGenerationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.ShortcutRootsGenerationTest.test_support_candidates_cover_all_actions_including_missing_15".to_string();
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
                                __ut_case
                                    .test_support_candidates_cover_all_actions_including_missing_15(
                                    );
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
                        __ut_result.finish_test("test_support_candidates_cover_all_actions_including_missing_15 (tests.test_action_registry.ShortcutRootsGenerationTest.test_support_candidates_cover_all_actions_including_missing_15)", "tests.test_action_registry.ShortcutRootsGenerationTest.test_support_candidates_cover_all_actions_including_missing_15", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "SpecValidationTest",
                "test_action_id_must_match_root_and_value",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "SpecValidationTest",
                "test_duplicate_registration_is_an_error",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "SpecValidationTest",
                "test_param_choice_default_must_be_a_choice",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "SpecValidationTest",
                "test_param_duplicate_choices_are_an_error",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "SpecValidationTest",
                "test_param_range_contradiction_is_an_error",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "SpecValidationTest",
                "test_param_unknown_type_is_an_error",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "SpecValidationTest",
                "test_unknown_risk_and_surface_are_errors",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_action_registry",
                "SpecValidationTest",
                "test_valid_param_and_action_pass",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "SpecValidationTest",
                        "test_action_id_must_match_root_and_value",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_action_id_must_match_root_and_value (tests.test_action_registry.SpecValidationTest.test_action_id_must_match_root_and_value)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_action_id_must_match_root_and_value (tests.test_action_registry.SpecValidationTest.test_action_id_must_match_root_and_value)", "tests.test_action_registry.SpecValidationTest.test_action_id_must_match_root_and_value", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SpecValidationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.SpecValidationTest.test_action_id_must_match_root_and_value".to_string();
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
                                __ut_case.test_action_id_must_match_root_and_value();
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
                        __ut_result.finish_test("test_action_id_must_match_root_and_value (tests.test_action_registry.SpecValidationTest.test_action_id_must_match_root_and_value)", "tests.test_action_registry.SpecValidationTest.test_action_id_must_match_root_and_value", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "SpecValidationTest",
                        "test_duplicate_registration_is_an_error",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_duplicate_registration_is_an_error (tests.test_action_registry.SpecValidationTest.test_duplicate_registration_is_an_error)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_duplicate_registration_is_an_error (tests.test_action_registry.SpecValidationTest.test_duplicate_registration_is_an_error)", "tests.test_action_registry.SpecValidationTest.test_duplicate_registration_is_an_error", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SpecValidationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.SpecValidationTest.test_duplicate_registration_is_an_error".to_string();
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
                                __ut_case.test_duplicate_registration_is_an_error();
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
                        __ut_result.finish_test("test_duplicate_registration_is_an_error (tests.test_action_registry.SpecValidationTest.test_duplicate_registration_is_an_error)", "tests.test_action_registry.SpecValidationTest.test_duplicate_registration_is_an_error", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "SpecValidationTest",
                        "test_param_choice_default_must_be_a_choice",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_param_choice_default_must_be_a_choice (tests.test_action_registry.SpecValidationTest.test_param_choice_default_must_be_a_choice)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_param_choice_default_must_be_a_choice (tests.test_action_registry.SpecValidationTest.test_param_choice_default_must_be_a_choice)", "tests.test_action_registry.SpecValidationTest.test_param_choice_default_must_be_a_choice", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SpecValidationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.SpecValidationTest.test_param_choice_default_must_be_a_choice".to_string();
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
                                __ut_case.test_param_choice_default_must_be_a_choice();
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
                        __ut_result.finish_test("test_param_choice_default_must_be_a_choice (tests.test_action_registry.SpecValidationTest.test_param_choice_default_must_be_a_choice)", "tests.test_action_registry.SpecValidationTest.test_param_choice_default_must_be_a_choice", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "SpecValidationTest",
                        "test_param_duplicate_choices_are_an_error",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_param_duplicate_choices_are_an_error (tests.test_action_registry.SpecValidationTest.test_param_duplicate_choices_are_an_error)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_param_duplicate_choices_are_an_error (tests.test_action_registry.SpecValidationTest.test_param_duplicate_choices_are_an_error)", "tests.test_action_registry.SpecValidationTest.test_param_duplicate_choices_are_an_error", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SpecValidationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.SpecValidationTest.test_param_duplicate_choices_are_an_error".to_string();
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
                                __ut_case.test_param_duplicate_choices_are_an_error();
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
                        __ut_result.finish_test("test_param_duplicate_choices_are_an_error (tests.test_action_registry.SpecValidationTest.test_param_duplicate_choices_are_an_error)", "tests.test_action_registry.SpecValidationTest.test_param_duplicate_choices_are_an_error", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "SpecValidationTest",
                        "test_param_range_contradiction_is_an_error",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_param_range_contradiction_is_an_error (tests.test_action_registry.SpecValidationTest.test_param_range_contradiction_is_an_error)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_param_range_contradiction_is_an_error (tests.test_action_registry.SpecValidationTest.test_param_range_contradiction_is_an_error)", "tests.test_action_registry.SpecValidationTest.test_param_range_contradiction_is_an_error", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SpecValidationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.SpecValidationTest.test_param_range_contradiction_is_an_error".to_string();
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
                                __ut_case.test_param_range_contradiction_is_an_error();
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
                        __ut_result.finish_test("test_param_range_contradiction_is_an_error (tests.test_action_registry.SpecValidationTest.test_param_range_contradiction_is_an_error)", "tests.test_action_registry.SpecValidationTest.test_param_range_contradiction_is_an_error", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "SpecValidationTest",
                        "test_param_unknown_type_is_an_error",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_param_unknown_type_is_an_error (tests.test_action_registry.SpecValidationTest.test_param_unknown_type_is_an_error)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_param_unknown_type_is_an_error (tests.test_action_registry.SpecValidationTest.test_param_unknown_type_is_an_error)", "tests.test_action_registry.SpecValidationTest.test_param_unknown_type_is_an_error", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SpecValidationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.SpecValidationTest.test_param_unknown_type_is_an_error".to_string();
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
                                __ut_case.test_param_unknown_type_is_an_error();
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
                        __ut_result.finish_test("test_param_unknown_type_is_an_error (tests.test_action_registry.SpecValidationTest.test_param_unknown_type_is_an_error)", "tests.test_action_registry.SpecValidationTest.test_param_unknown_type_is_an_error", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "SpecValidationTest",
                        "test_unknown_risk_and_surface_are_errors",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unknown_risk_and_surface_are_errors (tests.test_action_registry.SpecValidationTest.test_unknown_risk_and_surface_are_errors)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unknown_risk_and_surface_are_errors (tests.test_action_registry.SpecValidationTest.test_unknown_risk_and_surface_are_errors)", "tests.test_action_registry.SpecValidationTest.test_unknown_risk_and_surface_are_errors", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SpecValidationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.SpecValidationTest.test_unknown_risk_and_surface_are_errors".to_string();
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
                                __ut_case.test_unknown_risk_and_surface_are_errors();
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
                        __ut_result.finish_test("test_unknown_risk_and_surface_are_errors (tests.test_action_registry.SpecValidationTest.test_unknown_risk_and_surface_are_errors)", "tests.test_action_registry.SpecValidationTest.test_unknown_risk_and_surface_are_errors", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_action_registry",
                        "SpecValidationTest",
                        "test_valid_param_and_action_pass",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_valid_param_and_action_pass (tests.test_action_registry.SpecValidationTest.test_valid_param_and_action_pass)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_valid_param_and_action_pass (tests.test_action_registry.SpecValidationTest.test_valid_param_and_action_pass)", "tests.test_action_registry.SpecValidationTest.test_valid_param_and_action_pass", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SpecValidationTest::new();
                        __ut_case.__base.test_id = "tests.test_action_registry.SpecValidationTest.test_valid_param_and_action_pass".to_string();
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
                                __ut_case.test_valid_param_and_action_pass();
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
                        __ut_result.finish_test("test_valid_param_and_action_pass (tests.test_action_registry.SpecValidationTest.test_valid_param_and_action_pass)", "tests.test_action_registry.SpecValidationTest.test_valid_param_and_action_pass", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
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
