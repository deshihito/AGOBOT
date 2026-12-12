//! AGO WORLD BOX 経済ブリッジ（Bot 側ワーカー）のテスト。
//!
//! kv / wallet / 原資ストア / 履歴記録は CirculationCog への注入と同じ
//! シームでフェイクに差し替える（実モジュールは discord / config を
//! import しないため、この環境でもそのまま検証できる）。

use std::collections::HashMap;

use std::collections::HashSet;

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

#[allow(dead_code)]
#[derive(Clone)]
struct __XlateObject(std::rc::Rc<()>);
impl __XlateObject {
    fn new() -> Self {
        Self(std::rc::Rc::new(()))
    }
}
impl PartialEq for __XlateObject {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl Eq for __XlateObject {}
impl std::hash::Hash for __XlateObject {
    fn hash<H: std::hash::Hasher>(&self, __state: &mut H) {
        (std::rc::Rc::as_ptr(&self.0) as usize).hash(__state);
    }
}
impl std::fmt::Debug for __XlateObject {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "<object object at {:#x}>",
            std::rc::Rc::as_ptr(&self.0) as usize
        )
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

// import time (mapped)

// import unittest (mapped)

// project import `core.general.circulation` resolved via crate::

pub const ME: &str = "611111111111111111";

pub const OTHER: &str = "622222222222222222";

pub const NEW_USER_BALANCE: i64 = 10000;

#[derive(Debug)]
pub struct FakeKV {
    pub store: Value,
    pub fail_load: bool,
    pub set_calls: i64,
    pub fail_set_call_numbers: HashSet<i64>,
    pub deleted: Vec<String>,
}
impl FakeKV {
    pub fn new() -> Self {
        let mut __this = Self {
            store: serde_json::Value::Null,
            fail_load: false,
            set_calls: 0i64,
            fail_set_call_numbers: std::collections::HashSet::new(),
            deleted: Vec::new(),
        };
        __this.store = serde_json::Value::Object(vec![].into_iter().collect());
        __this.fail_load = false;
        __this.set_calls = 0;
        __this.fail_set_call_numbers = std::collections::HashSet::new();
        __this.deleted = vec![];
        __this
    }
    pub async fn load_all(&mut self) -> Value {
        if self.fail_load {
            __xlate_raise("ConnectionError", format!("{}", "down"));
        }
        serde_json::to_value(&(self.store)).unwrap_or(serde_json::Value::Null)
    }
    pub async fn load_one<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `load_one` has unannotated parameter `key`")
    }
    pub async fn set<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `set` has unannotated parameter `key`")
    }
    pub async fn delete<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `delete` has unannotated parameter `key`")
    }
}

#[derive(Clone, Debug)]
pub struct FakeRPCError {
    pub message: String,
}
impl FakeRPCError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl std::fmt::Display for FakeRPCError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug)]
pub struct FakeWallet {
    pub balances: HashMap<String, i64>,
    pub change_calls: Vec<(String, i64)>,
    pub none_on_positive: bool,
    pub none_on_positive_once: bool,
    pub transfer_mode: String,
}
impl FakeWallet {
    pub fn __xlate_placeholder() -> Self {
        Self {
            balances: std::collections::HashMap::new(),
            change_calls: Vec::new(),
            none_on_positive: false,
            none_on_positive_once: false,
            transfer_mode: String::new(),
        }
    }
    fn __classvar_INSUFFICIENT() -> __XlateObject {
        static DATA: std::sync::OnceLock<__XlateObject> = std::sync::OnceLock::new();
        DATA.get_or_init(|| __XlateObject::new()).clone()
    }
    pub fn new() -> Self {
        Self {
            balances: HashMap::new(),
            change_calls: vec![],
            none_on_positive: false,
            none_on_positive_once: false,
            transfer_mode: "ok".to_string(),
        }
    }
    // UNIMPLEMENTED: function `_change_balance` has unannotated parameter(s): user_id, delta, require_funds, create_with (tests/test_worldbox_economy.py:63:4)
    // UNIMPLEMENTED: function `_transfer_atomic` has unannotated parameter(s): sender_id, receiver_id, amount (tests/test_worldbox_economy.py:82:4)
}

#[derive(Clone, Debug)]
pub struct FakeEconomyStore {
    pub pool: i64,
    pub treasury: i64,
    pub pay_calls: i64,
}
impl FakeEconomyStore {
    pub fn __xlate_placeholder() -> Self {
        Self {
            pool: 0i64,
            treasury: 0i64,
            pay_calls: 0i64,
        }
    }
    pub fn new(pool: i64, treasury: i64) -> Self {
        Self {
            pool,
            treasury,
            pay_calls: 0,
        }
    }
    pub fn pay_house(&self, amount: i64) -> Value {
        self.pay_calls += 1;
        let mut paid = std::cmp::min(amount, self.pool + self.treasury);
        let mut from_pool = std::cmp::min(self.pool, paid);
        self.pool -= from_pool;
        self.treasury -= paid - from_pool;
        serde_json::Value::Object(
            vec![
                (("paid").to_string(), serde_json::to_value(&(paid)).unwrap()),
                (
                    ("pool").to_string(),
                    serde_json::to_value(&(from_pool)).unwrap(),
                ),
                (
                    ("treasury").to_string(),
                    serde_json::to_value(&(paid - from_pool)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    // UNIMPLEMENTED: function `refund_house` has unannotated parameter(s): breakdown (tests/test_worldbox_economy.py:110:4)
    pub fn add_loss(&self, amount: i64) -> Value {
        let mut pool_part = ((amount as f64) * 0.7 as i64);
        self.pool += pool_part;
        self.treasury += amount - pool_part;
        serde_json::Value::Object(
            vec![
                (
                    ("pool").to_string(),
                    serde_json::to_value(&(pool_part)).unwrap(),
                ),
                (
                    ("treasury").to_string(),
                    serde_json::to_value(&(amount - pool_part)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
}

pub struct WorkerCase {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub wallet_available: bool,
    pub worker: Option<Value>,
    pub _seq: i64,
}
impl WorkerCase {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            kv: FakeKV::new(),
            applied: FakeKV::new(),
            metrics: FakeKV::new(),
            wallet: FakeWallet::new(),
            store: FakeEconomyStore::new(0i64, 0i64),
            history: Vec::new(),
            wallet_available: false,
            worker: None,
            _seq: 0i64,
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
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = vec![];
        self.wallet_available = true;
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:131:8)
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:134:8)
        self.worker = Some(serde_json::to_value(&(wb.WorldBoxEconomyWorker())).unwrap());
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-test", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn record(&mut self, op_id: String) -> Value {
        (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone()
    }
}

pub struct TestParseOp {
    pub __base: __XlateTestCase,
}
impl TestParseOp {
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
                        "test_accepts_dict_and_json_string" => __xlate_catch(|| {
                            self.test_accepts_dict_and_json_string();
                        }),
                        "test_rejects_broken_values" => __xlate_catch(|| {
                            self.test_rejects_broken_values();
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
    pub fn test_accepts_dict_and_json_string(&mut self) {
        let mut raw = serde_json::Value::Object(
            vec![
                (("id").to_string(), serde_json::to_value(&("op-1")).unwrap()),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("earn")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (("amount").to_string(), serde_json::to_value(&(10)).unwrap()),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("harvest")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(5)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(crate::core::general::circulation::worldbox_economy::parse_op(&(raw))["kind"]),
            ),
            __XlatePyVal::Str(("earn").to_string()),
            self.__base.long_message,
            None,
        );
        // import json (mapped)
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(crate::core::general::circulation::worldbox_economy::parse_op(
                    &(serde_json::to_value(&(serde_json::to_string(&raw).unwrap())).unwrap()),
                )["amount"]),
            ),
            __XlatePyVal::Int((10) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_rejects_broken_values(&mut self) {
        let mut base = serde_json::Value::Object(
            vec![
                (("id").to_string(), serde_json::to_value(&("op-1")).unwrap()),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&("x")).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (("amount").to_string(), serde_json::to_value(&(10)).unwrap()),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("r")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(5)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        for patch in vec![
            serde_json::Value::Object(
                vec![(
                    ("amount").to_string(),
                    serde_json::to_value(&(true)).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(("amount").to_string(), serde_json::to_value(&(0)).unwrap())]
                    .into_iter()
                    .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("amount").to_string(),
                    serde_json::to_value(&(1000001)).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("amount").to_string(),
                    serde_json::to_value(&(1.5)).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("kind").to_string(),
                    serde_json::to_value(&("gift")).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("discordId").to_string(),
                    serde_json::to_value(&("abc")).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(("reason").to_string(), serde_json::to_value(&("")).unwrap())]
                    .into_iter()
                    .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("reason").to_string(),
                    serde_json::to_value(&(("x").repeat((41).max(0) as usize))).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("createdAt").to_string(),
                    serde_json::to_value(&("now")).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
        ] {
            {
                let __v = match &(crate::core::general::circulation::worldbox_economy::parse_op(
                    &(todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust")),
                )) {
                    Some(__pyv_1) => __xlate_py_from_json((__pyv_1)),
                    None => __XlatePyVal::Null,
                };
                if !matches!(__v, __XlatePyVal::Null) {
                    __xlate_assert_fail(
                        self.__base.long_message,
                        format!("{} is not None", __xlate_py_repr(&__v)),
                        Some(__str_of(&patch)),
                    );
                }
            };
        }
        {
            let __v =
                match &(crate::core::general::circulation::worldbox_economy::parse_op("壊れた"))
                {
                    Some(__pyv_3) => __xlate_py_from_json((__pyv_3)),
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
            let __v = match &(crate::core::general::circulation::worldbox_economy::parse_op(())) {
                Some(__pyv_5) => __xlate_py_from_json((__pyv_5)),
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
        let mut transfer =
            todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
        {
            let __v =
                match &(crate::core::general::circulation::worldbox_economy::parse_op(&(transfer)))
                {
                    Some(__pyv_7) => __xlate_py_from_json((__pyv_7)),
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
            let __v = match &(crate::core::general::circulation::worldbox_economy::parse_op(
                &(todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust")),
            )) {
                Some(__pyv_9) => __xlate_py_from_json((__pyv_9)),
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
            let __v = match &(crate::core::general::circulation::worldbox_economy::parse_op(
                &(todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust")),
            )) {
                Some(__pyv_11) => __xlate_py_from_json((__pyv_11)),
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
        let mut steal = crate::core::general::circulation::worldbox_economy::parse_op(
            &(todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust")),
        );
        __xlate_assert_eq(
            __xlate_py_from_json(&(steal["fromDiscordId"])),
            __XlatePyVal::Str((OTHER).to_string()),
            self.__base.long_message,
            None,
        );
    }
}

// UNIMPLEMENTED: class TestSpend: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:206:0)

// UNIMPLEMENTED: class TestEarn: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:238:0)

// UNIMPLEMENTED: class TestTransfer: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:374:0)

// UNIMPLEMENTED: class TestSteal: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:423:0)

// UNIMPLEMENTED: class TestGamble: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:470:0)

// UNIMPLEMENTED: class TestGamblePrepaid: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:555:0)

// UNIMPLEMENTED: class TestQueueBehavior: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:621:0)

pub struct TestAppliedLedger {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub _record: Option<Value>,
    pub worker: Option<Value>,
    pub _seq: i64,
}
impl TestAppliedLedger {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            kv: FakeKV::new(),
            applied: FakeKV::new(),
            metrics: FakeKV::new(),
            wallet: FakeWallet::new(),
            store: FakeEconomyStore::new(0i64, 0i64),
            history: Vec::new(),
            _record: None,
            worker: None,
            _seq: 0i64,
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
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "_age_claim" => __xlate_catch(|| {
                            self._age_claim(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_result_write_failure_does_not_double_apply" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_result_write_failure_does_not_double_apply()).await;
                            });
                        }),
                        "test_applied_ledger_restores_done_without_reapplying" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_applied_ledger_restores_done_without_reapplying())
                                        .await;
                                });
                            })
                        }
                        "test_applied_ledger_with_metric_recorded_skips_metric" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_applied_ledger_with_metric_recorded_skips_metric())
                                        .await;
                                });
                            })
                        }
                        "test_applying_only_becomes_apply_uncertain" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_applying_only_becomes_apply_uncertain()).await;
                            });
                        }),
                        "test_failed_ledger_rewrites_failed_without_reapplying" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_failed_ledger_rewrites_failed_without_reapplying())
                                        .await;
                                });
                            })
                        }
                        "test_normal_flow_writes_applied_ledger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_normal_flow_writes_applied_ledger()).await;
                            });
                        }),
                        "test_failed_op_writes_failed_ledger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_failed_op_writes_failed_ledger()).await;
                            });
                        }),
                        "test_applying_write_failure_blocks_apply" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_applying_write_failure_blocks_apply()).await;
                            });
                        }),
                        "test_terminal_ops_prune_their_ledger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_terminal_ops_prune_their_ledger()).await;
                            });
                        }),
                        "test_worker_without_applied_kv_keeps_old_behavior" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_worker_without_applied_kv_keeps_old_behavior())
                                        .await;
                                });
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
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "_age_claim" => __xlate_catch(|| {
                            self._age_claim(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_result_write_failure_does_not_double_apply" => {
                            __xlate_catch_future(async {
                                (self.test_result_write_failure_does_not_double_apply()).await;
                            })
                            .await
                        }
                        "test_applied_ledger_restores_done_without_reapplying" => {
                            __xlate_catch_future(async {
                                (self.test_applied_ledger_restores_done_without_reapplying()).await;
                            })
                            .await
                        }
                        "test_applied_ledger_with_metric_recorded_skips_metric" => {
                            __xlate_catch_future(async {
                                (self.test_applied_ledger_with_metric_recorded_skips_metric())
                                    .await;
                            })
                            .await
                        }
                        "test_applying_only_becomes_apply_uncertain" => {
                            __xlate_catch_future(async {
                                (self.test_applying_only_becomes_apply_uncertain()).await;
                            })
                            .await
                        }
                        "test_failed_ledger_rewrites_failed_without_reapplying" => {
                            __xlate_catch_future(async {
                                (self.test_failed_ledger_rewrites_failed_without_reapplying())
                                    .await;
                            })
                            .await
                        }
                        "test_normal_flow_writes_applied_ledger" => {
                            __xlate_catch_future(async {
                                (self.test_normal_flow_writes_applied_ledger()).await;
                            })
                            .await
                        }
                        "test_failed_op_writes_failed_ledger" => {
                            __xlate_catch_future(async {
                                (self.test_failed_op_writes_failed_ledger()).await;
                            })
                            .await
                        }
                        "test_applying_write_failure_blocks_apply" => {
                            __xlate_catch_future(async {
                                (self.test_applying_write_failure_blocks_apply()).await;
                            })
                            .await
                        }
                        "test_terminal_ops_prune_their_ledger" => {
                            __xlate_catch_future(async {
                                (self.test_terminal_ops_prune_their_ledger()).await;
                            })
                            .await
                        }
                        "test_worker_without_applied_kv_keeps_old_behavior" => {
                            __xlate_catch_future(async {
                                (self.test_worker_without_applied_kv_keeps_old_behavior()).await;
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
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = vec![];
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:708:8)
        self._record = Some(serde_json::to_value(&(record)).unwrap());
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:713:8)
        self.worker = Some(serde_json::to_value(&(wb.WorldBoxEconomyWorker())).unwrap());
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-ledger", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(300)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn _age_claim(&mut self, op_id: String) {
        let mut record = (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone();
        ((record)
            .get("claim")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "claim")))
            .clone())
        .get("at")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "at")))
        .clone() -= (crate::core::general::circulation::worldbox_economy::CLAIM_STALE_SECONDS
            * 1000.0 as i64)
            + 1000;
    }
    pub async fn test_result_write_failure_does_not_double_apply(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(serde_json::Value::Object(
            vec![(
                ("amount").to_string(),
                serde_json::to_value(&(300)).unwrap(),
            )]
            .into_iter()
            .collect(),
        ));
        self.kv.fail_set_call_numbers = std::collections::HashSet::from([2]);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(((self.kv.store)
                    .get(
                        ((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (op).get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone())
                .get("status")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                .clone()),
            ),
            __XlatePyVal::Str(("pending").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(((self.applied.store)
                    .get(
                        ((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (op).get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone())
                .get("status")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                .clone()),
            ),
            __XlatePyVal::Str(("applied").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(((self.applied.store)
                    .get(
                        ((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (op).get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone())
                .get("appliedAmount")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "appliedAmount")))
                .clone()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
        self.kv.fail_set_call_numbers = std::collections::HashSet::new();
        self._age_claim(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            Some(format!("{}", "二重適用してはいけない")),
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.wallet.change_calls).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((record)
                    .get("status")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                    .clone()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((record)
                    .get("appliedAmount")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "appliedAmount")))
                    .clone()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker._metric_buffer).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            Some(format!("{}", "計測も二重加算しない")),
        );
    }
    pub async fn test_applied_ledger_restores_done_without_reapplying(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(serde_json::Value::Object(
            vec![(
                ("amount").to_string(),
                serde_json::to_value(&(300)).unwrap(),
            )]
            .into_iter()
            .collect(),
        ));
        self.applied.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("applied")).unwrap(),
                    ),
                    (
                        ("appliedAmount").to_string(),
                        serde_json::to_value(&(300)).unwrap(),
                    ),
                    (
                        ("metricRecorded").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_14| {
                        let __pyt_15 = (__pyv_14);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_15.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_15.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        let mut record = (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((record)
                    .get("status")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                    .clone()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((record)
                    .get("appliedAmount")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "appliedAmount")))
                    .clone()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker._metric_buffer).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __a = __xlate_py_from_json(
                &(((self.applied.store)
                    .get(
                        ((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (op).get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone())
                .get("metricRecorded")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "metricRecorded")))
                .clone()),
            );
            let __b = __XlatePyVal::Bool((true));
            if !(matches!(__a, __XlatePyVal::Bool(true))) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not {}", __xlate_py_repr(&__a), __xlate_py_repr(&__b)),
                    None,
                );
            }
        };
    }
    pub async fn test_applied_ledger_with_metric_recorded_skips_metric(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(serde_json::Value::Object(
            vec![(
                ("amount").to_string(),
                serde_json::to_value(&(300)).unwrap(),
            )]
            .into_iter()
            .collect(),
        ));
        self.applied.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("applied")).unwrap(),
                    ),
                    (
                        ("appliedAmount").to_string(),
                        serde_json::to_value(&(300)).unwrap(),
                    ),
                    (
                        ("metricRecorded").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_18| {
                        let __pyt_19 = (__pyv_18);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_19.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_19.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(((self.kv.store)
                    .get(
                        ((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (op).get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone())
                .get("status")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                .clone()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker._metric_buffer).len() as i64) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_applying_only_becomes_apply_uncertain(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(serde_json::Value::Object(
            vec![(
                ("amount").to_string(),
                serde_json::to_value(&(300)).unwrap(),
            )]
            .into_iter()
            .collect(),
        ));
        self.applied.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("applying")).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_22| {
                        let __pyt_23 = (__pyv_22);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_23.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_23.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        let mut record = (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((record)
                    .get("status")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                    .clone()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((record)
                    .get("error")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "error")))
                    .clone()),
            ),
            __XlatePyVal::Str(("apply_uncertain").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_failed_ledger_rewrites_failed_without_reapplying(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 100);
        let mut op = self.add_op(serde_json::Value::Object(
            vec![(
                ("amount").to_string(),
                serde_json::to_value(&(300)).unwrap(),
            )]
            .into_iter()
            .collect(),
        ));
        self.applied.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("failed")).unwrap(),
                    ),
                    (
                        ("error").to_string(),
                        serde_json::to_value(&("insufficient_funds")).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_26| {
                        let __pyt_27 = (__pyv_26);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_27.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_27.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        let mut record = (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((record)
                    .get("status")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                    .clone()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((record)
                    .get("error")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "error")))
                    .clone()),
            ),
            __XlatePyVal::Str(("insufficient_funds").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_normal_flow_writes_applied_ledger(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(serde_json::Value::Object(
            vec![(
                ("amount").to_string(),
                serde_json::to_value(&(300)).unwrap(),
            )]
            .into_iter()
            .collect(),
        ));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        let mut entry = (self.applied.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((entry)
                    .get("status")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                    .clone()),
            ),
            __XlatePyVal::Str(("applied").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((entry)
                    .get("appliedAmount")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "appliedAmount")))
                    .clone()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __a = __xlate_py_from_json(
                &((entry)
                    .get("metricRecorded")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "metricRecorded")))
                    .clone()),
            );
            let __b = __XlatePyVal::Bool((true));
            if !(matches!(__a, __XlatePyVal::Bool(true))) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not {}", __xlate_py_repr(&__a), __xlate_py_repr(&__b)),
                    None,
                );
            }
        };
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.wallet.change_calls).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_failed_op_writes_failed_ledger(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 100);
        let mut op = self.add_op(serde_json::Value::Object(
            vec![(
                ("amount").to_string(),
                serde_json::to_value(&(300)).unwrap(),
            )]
            .into_iter()
            .collect(),
        ));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        let mut entry = (self.applied.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((entry)
                    .get("status")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                    .clone()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((entry)
                    .get("error")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "error")))
                    .clone()),
            ),
            __XlatePyVal::Str(("insufficient_funds").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.wallet.change_calls).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone()["status"] = serde_json::to_value(&("pending")).unwrap();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        let mut record = (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((record)
                    .get("status")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                    .clone()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((record)
                    .get("error")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "error")))
                    .clone()),
            ),
            __XlatePyVal::Str(("insufficient_funds").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.wallet.change_calls).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            Some(format!("{}", "再処理で財布に触ってはいけない")),
        );
    }
    pub async fn test_applying_write_failure_blocks_apply(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(serde_json::Value::Object(
            vec![(
                ("amount").to_string(),
                serde_json::to_value(&(300)).unwrap(),
            )]
            .into_iter()
            .collect(),
        ));
        self.applied.fail_set_call_numbers = std::collections::HashSet::from([1]);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_30| {
                        let __pyt_31 = (__pyv_30);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_31.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_31.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(((self.kv.store)
                    .get(
                        ((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (op).get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone())
                .get("status")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                .clone()),
            ),
            __XlatePyVal::Str(("pending").to_string()),
            self.__base.long_message,
            None,
        );
        self.applied.fail_set_call_numbers = std::collections::HashSet::new();
        self._age_claim(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(((self.kv.store)
                    .get(
                        ((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (op).get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone())
                .get("status")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                .clone()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_terminal_ops_prune_their_ledger(&mut self) {
        let mut op_id = "op-done-ledger";
        self.kv.store[op_id] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (("id").to_string(), serde_json::to_value(&(op_id)).unwrap()),
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("done")).unwrap(),
                    ),
                    (
                        ("appliedAt").to_string(),
                        serde_json::to_value(&(100)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        self.applied.store[op_id] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("applied")).unwrap(),
                    ),
                    (
                        ("appliedAmount").to_string(),
                        serde_json::to_value(&(300)).unwrap(),
                    ),
                    (
                        ("metricRecorded").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        self.worker._last_full_scan_ms = 0;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str((op_id).to_string()),
            __xlate_py_from_json(&(self.applied.store)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str((op_id).to_string()),
            __xlate_py_from_json(&(self.kv.store)),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_worker_without_applied_kv_keeps_old_behavior(&mut self) {
        let mut worker = wb.WorldBoxEconomyWorker();
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(serde_json::Value::Object(
            vec![(
                ("amount").to_string(),
                serde_json::to_value(&(300)).unwrap(),
            )]
            .into_iter()
            .collect(),
        ));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(((self.kv.store)
                    .get(
                        ((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (op).get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone())
                .get("status")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                .clone()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(&(self.applied.store)),
            __XlatePyVal::Dict(vec![]),
            self.__base.long_message,
            None,
        );
    }
}

pub struct TestParseApplied {
    pub __base: __XlateTestCase,
}
impl TestParseApplied {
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
                        "test_none_is_absent" => __xlate_catch(|| {
                            self.test_none_is_absent();
                        }),
                        "test_applied_entry_is_normalized" => __xlate_catch(|| {
                            self.test_applied_entry_is_normalized();
                        }),
                        "test_broken_entry_is_applying" => __xlate_catch(|| {
                            self.test_broken_entry_is_applying();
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
    pub fn test_none_is_absent(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_applied_entry_is_normalized(&mut self) {
        let mut entry = wb
            .WorldBoxEconomyWorker
            ._parse_applied(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("applied")).unwrap(),
                    ),
                    (
                        ("appliedAmount").to_string(),
                        serde_json::to_value(&(300)).unwrap(),
                    ),
                    (
                        ("metricRecorded").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_broken_entry_is_applying(&mut self) {
        let mut parse = wb.WorldBoxEconomyWorker._parse_applied;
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

pub struct TestNextPollDelay {
    pub __base: __XlateTestCase,
}
impl TestNextPollDelay {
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
                        "test_full_batch_repolls_immediately" => __xlate_catch(|| {
                            self.test_full_batch_repolls_immediately();
                        }),
                        "test_busy_when_anything_handled" => __xlate_catch(|| {
                            self.test_busy_when_anything_handled();
                        }),
                        "test_idle_backs_off_exponentially_to_cap" => __xlate_catch(|| {
                            self.test_idle_backs_off_exponentially_to_cap();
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
    pub fn test_full_batch_repolls_immediately(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::next_poll_delay(
                    crate::core::general::circulation::worldbox_economy::MAX_BATCH,
                    5.0,
                )),
            ),
            __XlatePyVal::Float((0.0)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::next_poll_delay(
                    crate::core::general::circulation::worldbox_economy::MAX_BATCH + 1,
                    0.4,
                )),
            ),
            __XlatePyVal::Float((0.0)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_busy_when_anything_handled(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::next_poll_delay(1, 5.0)),
            ),
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::POLL_BUSY_SECONDS),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::next_poll_delay(3, 0.1)),
            ),
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::POLL_BUSY_SECONDS),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_idle_backs_off_exponentially_to_cap(&mut self) {
        let mut delay = crate::core::general::circulation::worldbox_economy::POLL_BUSY_SECONDS;
        let mut seen = vec![];
        for _ in 0..6 {
            delay = crate::core::general::circulation::worldbox_economy::next_poll_delay(0, delay);
            seen.push(delay);
        }
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (seen
                    .iter()
                    .zip(__xlate_slice_vec(&seen, Some(1 as i64), None, None).iter())
                    .map(|(__a, __b)| (__a.clone(), __b.clone()))
                    .collect::<Vec<_>>()
                    .iter()
                    .all(|(a, b)| b >= a)),
            ),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::next_poll_delay(
                    0,
                    crate::core::general::circulation::worldbox_economy::POLL_SECONDS,
                )),
            ),
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::POLL_SECONDS),
            ),
            self.__base.long_message,
            None,
        );
    }
}

pub struct TestAdaptiveEconomyLoop {
    pub __base: __XlateTestCase,
}
impl TestAdaptiveEconomyLoop {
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
                        "test_loop_survives_poll_exceptions_and_cancels" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_loop_survives_poll_exceptions_and_cancels()).await;
                            });
                        }),
                        "test_loop_waits_for_before_callback" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_loop_waits_for_before_callback()).await;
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
                        "test_loop_survives_poll_exceptions_and_cancels" => {
                            __xlate_catch_future(async {
                                (self.test_loop_survives_poll_exceptions_and_cancels()).await;
                            })
                            .await
                        }
                        "test_loop_waits_for_before_callback" => {
                            __xlate_catch_future(async {
                                (self.test_loop_waits_for_before_callback()).await;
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
    pub async fn test_loop_survives_poll_exceptions_and_cancels(&mut self) {
        // import asyncio (mapped)
        let mut calls = serde_json::Value::Object(
            vec![(("n").to_string(), serde_json::to_value(&(0)).unwrap())]
                .into_iter()
                .collect(),
        );
        #[derive(Clone, Debug)]
        pub struct FlakyWorker {}
        impl FlakyWorker {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub async fn poll_once(&self) -> i64 {
                (calls)
                    .get("n")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "n")))
                    .clone() += 1;
                if (calls)
                    .get("n")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "n")))
                    .clone()
                    == 1
                {
                    __xlate_raise("RuntimeError", format!("{}", "boom"));
                }
                0
            }
        }
        let mut r#loop = wb.AdaptiveEconomyLoop(FlakyWorker());
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        r#loop.start();
        r#loop.start();
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        for _ in 0..100 {
            if (calls)
                .get("n")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "n")))
                .clone()
                >= 3
            {
                break;
            }
            (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        }
        __xlate_assert_cmp(
            __xlate_py_from_json(
                &((calls)
                    .get("n")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "n")))
                    .clone()),
            ),
            __XlatePyVal::Int((3) as i128),
            "greater_equal",
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        r#loop.cancel();
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    }
    pub async fn test_loop_waits_for_before_callback(&mut self) {
        // import asyncio (mapped)
        let mut ready = todo!("UNIMPLEMENTED: `asyncio.Event()` requires an async runtime (tokio/async-std) and is unsupported");
        let mut polled = todo!("UNIMPLEMENTED: `asyncio.Event()` requires an async runtime (tokio/async-std) and is unsupported");
        #[derive(Clone, Debug)]
        pub struct Worker {}
        impl Worker {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub async fn poll_once(&self) -> i64 {
                polled.set();
                0
            }
        }
        async fn before() {
            (ready.wait()).await;
        }
        let mut r#loop = wb.AdaptiveEconomyLoop(Worker());
        r#loop.start();
        (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        ready.set();
        (todo!("UNIMPLEMENTED: `asyncio.wait_for()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        r#loop.cancel();
    }
}

pub fn test_apply_metric_aggregates_by_reason() {
    use crate::core::general::circulation::worldbox_economy::apply_metric;
    let mut rec = apply_metric(
        (),
        &(serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("earn")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("shop_sale")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        120,
        Some(5000),
    );
    if !(rec
        == serde_json::Value::Object(
            vec![
                (
                    ("earn").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("shop_sale").to_string(),
                            serde_json::to_value(&(120)).unwrap(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("spend").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("bankroll").to_string(),
                    serde_json::to_value(&(5000)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ))
    {
        __xlate_raise("AssertionError", String::new());
    }
    rec = apply_metric(
        &(rec),
        &(serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("earn")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("shop_sale")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        30,
        Some(4800),
    );
    rec = apply_metric(
        &(rec),
        &(serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("arena_entry")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        50,
        Some(4800),
    );
    rec = apply_metric(
        &(rec),
        &(serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("gamble")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("casino_slot")).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(200)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        450,
        { None },
    );
    rec = apply_metric(
        &(rec),
        &(serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("transfer")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("gift")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        999,
        { None },
    );
    if !(((rec)
        .get("earn")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
        .clone())
    .get("shop_sale")
    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "shop_sale")))
    .clone()
        == 150)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(((rec)
        .get("spend")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
        .clone())
    .get("arena_entry")
    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "arena_entry")))
    .clone()
        == 50)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(((rec)
        .get("spend")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
        .clone())
    .get("casino_bet")
    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "casino_bet")))
    .clone()
        == 200)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(((rec)
        .get("earn")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
        .clone())
    .get("casino_payout")
    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "casino_payout")))
    .clone()
        == 450)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(!(rec)
        .get("earn")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
        .clone()
        .get("gift")
        .is_some()
        && !(rec)
            .get("spend")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
            .clone()
            .get("gift")
            .is_some())
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !((rec)
        .get("bankroll")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "bankroll")))
        .clone()
        == 4800)
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_wbstate_lines_format() {
    use crate::core::support::worldbox::state::build_state_lines;
    let mut lines = build_state_lines(
        "123".to_string(),
        Some(1500),
        Some(serde_json::Value::Object(
            vec![
                (("hp").to_string(), serde_json::to_value(&(80)).unwrap()),
                (("hunger").to_string(), serde_json::to_value(&(55)).unwrap()),
                (
                    ("role").to_string(),
                    serde_json::to_value(&("blade")).unwrap(),
                ),
                (
                    ("mastery").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("blade").to_string(),
                            (serde_json::Value::Object(
                                vec![(("xp").to_string(), serde_json::to_value(&(90)).unwrap())]
                                    .into_iter()
                                    .collect(),
                            ))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("items").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (("wood").to_string(), serde_json::to_value(&(5)).unwrap()),
                            (
                                ("iron_sword").to_string(),
                                serde_json::to_value(&(1)).unwrap(),
                            ),
                            (("stone").to_string(), serde_json::to_value(&(3)).unwrap()),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        Some(serde_json::Value::Object(
            vec![
                (
                    ("space").to_string(),
                    serde_json::to_value(&("world")).unwrap(),
                ),
                (("x").to_string(), serde_json::to_value(&(10.5)).unwrap()),
                (("y").to_string(), serde_json::to_value(&(-3.2)).unwrap()),
            ]
            .into_iter()
            .collect(),
        )),
        { None },
        Some("テスト国".to_string()),
        Some("king".to_string()),
    );
    let mut text = lines.join("\n");
    if !(text.contains("1,500")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("HP 80") && text.contains("剣士") && text.contains("ランク 3")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("計 9 個")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("world")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("テスト国")) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut empty = build_state_lines(
        "999".to_string(),
        { None },
        { None },
        { None },
        { None },
        { None },
        { None },
    );
    if !(empty.join("\n").contains("未プレイ")) {
        __xlate_raise("AssertionError", String::new());
    }
}

#[derive(Clone)]
pub struct MatchingKV {
    pub __base: FakeKV,
    pub matching_calls: i64,
    pub load_all_calls: i64,
    pub deleted: Vec<String>,
}
impl MatchingKV {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: FakeKV::__xlate_placeholder(),
            matching_calls: 0i64,
            load_all_calls: 0i64,
            deleted: Vec::new(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.__base = FakeKV::new();
        __this.matching_calls = 0;
        __this.load_all_calls = 0;
        __this.deleted = vec![];
        __this
    }
    // UNIMPLEMENTED: return type of `load_all` cannot be determined uniquely from its return statements (tests/test_worldbox_economy.py:1046:4)
    // UNIMPLEMENTED: function `load_matching` has unannotated parameter(s): match (tests/test_worldbox_economy.py:1050:4)
    // UNIMPLEMENTED: function `delete` has unannotated parameter(s): key (tests/test_worldbox_economy.py:1057:4)
}

#[derive(Clone)]
pub struct CountingMetricsKV {
    pub __base: FakeKV,
    pub set_calls: i64,
}
impl CountingMetricsKV {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: FakeKV::__xlate_placeholder(),
            set_calls: 0i64,
        }
    }
    pub fn new() -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.__base = FakeKV::new();
        __this.set_calls = 0;
        __this
    }
    // UNIMPLEMENTED: function `set` has unannotated parameter(s): key, value (tests/test_worldbox_economy.py:1067:4)
}

pub struct TestPendingFastPath {
    pub __base: __XlateTestCase,
    pub kv: MatchingKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<Value>,
    pub metrics: CountingMetricsKV,
    pub worker: Option<Value>,
    pub _seq: i64,
}
impl TestPendingFastPath {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            kv: MatchingKV::new(),
            wallet: FakeWallet::new(),
            store: FakeEconomyStore::new(0i64, 0i64),
            history: Vec::new(),
            metrics: CountingMetricsKV::new(),
            worker: None,
            _seq: 0i64,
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
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_poll_uses_matching_not_full_scan" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_poll_uses_matching_not_full_scan()).await;
                            });
                        }),
                        "test_full_scan_prunes_terminal_ops" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_full_scan_prunes_terminal_ops()).await;
                            });
                        }),
                        "test_metrics_are_batched_until_flush" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_metrics_are_batched_until_flush()).await;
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
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_poll_uses_matching_not_full_scan" => {
                            __xlate_catch_future(async {
                                (self.test_poll_uses_matching_not_full_scan()).await;
                            })
                            .await
                        }
                        "test_full_scan_prunes_terminal_ops" => {
                            __xlate_catch_future(async {
                                (self.test_full_scan_prunes_terminal_ops()).await;
                            })
                            .await
                        }
                        "test_metrics_are_batched_until_flush" => {
                            __xlate_catch_future(async {
                                (self.test_metrics_are_batched_until_flush()).await;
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
        self.kv = MatchingKV::new();
        self.wallet = FakeWallet::new();
        self.wallet.balances.insert(ME.to_string(), 100000);
        self.store = FakeEconomyStore::new(100000, 0);
        self.history = vec![];
        self.metrics = CountingMetricsKV::new();
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:1083:8)
        self.worker = Some(serde_json::to_value(&(wb.WorldBoxEconomyWorker())).unwrap());
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-fast", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.__base.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub async fn test_poll_uses_matching_not_full_scan(&mut self) {
        let mut op = self.add_op(serde_json::Value::Object(vec![].into_iter().collect()));
        for i in 0..50 {
            self.kv.__base.store[format!("old-{}", i)] = serde_json::to_value(
                &(serde_json::Value::Object(
                    vec![
                        (
                            ("id").to_string(),
                            serde_json::to_value(&(format!("old-{}", i))).unwrap(),
                        ),
                        (
                            ("status").to_string(),
                            serde_json::to_value(&("done")).unwrap(),
                        ),
                        (
                            ("appliedAt").to_string(),
                            serde_json::to_value(&(i)).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                )),
            )
            .unwrap();
        }
        self.worker._last_full_scan_ms =
            crate::core::general::circulation::worldbox_economy::_now_ms();
        let mut handled = (self.worker.poll_once()).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.kv.matching_calls) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.kv.load_all_calls) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(((self.kv.__base.store)
                    .get(
                        ((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (op).get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone())
                .get("status")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                .clone()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((100000 - 100) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_full_scan_prunes_terminal_ops(&mut self) {
        let mut keep = crate::core::general::circulation::worldbox_economy::PRUNE_KEEP_TERMINAL;
        wb.PRUNE_KEEP_TERMINAL = 2;
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (tests/test_worldbox_economy.py:1131:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __xlate_py_sorted_of(__XlatePyVal::List(
                (self.kv.deleted)
                    .iter()
                    .map(|__pyv_33| __XlatePyVal::Str((__pyv_33).to_string()))
                    .collect(),
            )),
            __XlatePyVal::List(vec![
                __XlatePyVal::Str(("term-0").to_string()),
                __XlatePyVal::Str(("term-1").to_string()),
                __XlatePyVal::Str(("term-2").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("term-3").to_string()),
            __xlate_py_from_json(&(self.kv.__base.store)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("term-4").to_string()),
            __xlate_py_from_json(&(self.kv.__base.store)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(((self.kv.__base.store)
                    .get((op["id"]) as usize)
                    .unwrap_or_else(|| {
                        __xlate_raise("IndexError", "list index out of range".to_string())
                    })
                    .clone())
                .get("status")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
                .clone()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_metrics_are_batched_until_flush(&mut self) {
        for _ in 0..3 {
            self.add_op(serde_json::Value::Object(vec![].into_iter().collect()));
        }
        self.worker._last_full_scan_ms =
            crate::core::general::circulation::worldbox_economy::_now_ms();
        let mut handled = (self.worker.poll_once()).await;
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.metrics.set_calls) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        (self.worker._flush_metrics()).await;
        __xlate_assert_eq(
            __XlatePyVal::Int((self.metrics.set_calls) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let (mut record) = self
            .metrics
            .__base
            .store
            .as_object()
            .unwrap()
            .values()
            .cloned()
            .collect::<Vec<serde_json::Value>>()
            .iter()
            .cloned()
            .collect::<Vec<_>>();
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(((record)
                    .get("spend")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
                    .clone())
                .get("build_house")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "build_house")))
                .clone()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(
                    &__ut_opts,
                    &__ut_name,
                    "tests.test_worldbox_economy",
                    &[
                        ("WorkerCase", &[]),
                        (
                            "TestParseOp",
                            &[
                                "test_accepts_dict_and_json_string",
                                "test_rejects_broken_values",
                            ],
                        ),
                        (
                            "TestAppliedLedger",
                            &[
                                "test_applied_ledger_restores_done_without_reapplying",
                                "test_applied_ledger_with_metric_recorded_skips_metric",
                                "test_applying_only_becomes_apply_uncertain",
                                "test_applying_write_failure_blocks_apply",
                                "test_failed_ledger_rewrites_failed_without_reapplying",
                                "test_failed_op_writes_failed_ledger",
                                "test_normal_flow_writes_applied_ledger",
                                "test_result_write_failure_does_not_double_apply",
                                "test_terminal_ops_prune_their_ledger",
                                "test_worker_without_applied_kv_keeps_old_behavior",
                            ],
                        ),
                        (
                            "TestParseApplied",
                            &[
                                "test_applied_entry_is_normalized",
                                "test_broken_entry_is_applying",
                                "test_none_is_absent",
                            ],
                        ),
                        (
                            "TestNextPollDelay",
                            &[
                                "test_busy_when_anything_handled",
                                "test_full_batch_repolls_immediately",
                                "test_idle_backs_off_exponentially_to_cap",
                            ],
                        ),
                        (
                            "TestAdaptiveEconomyLoop",
                            &[
                                "test_loop_survives_poll_exceptions_and_cancels",
                                "test_loop_waits_for_before_callback",
                            ],
                        ),
                        (
                            "TestPendingFastPath",
                            &[
                                "test_full_scan_prunes_terminal_ops",
                                "test_metrics_are_batched_until_flush",
                                "test_poll_uses_matching_not_full_scan",
                            ],
                        ),
                    ],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_worldbox_economy");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAdaptiveEconomyLoop",
                "test_loop_survives_poll_exceptions_and_cancels",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAdaptiveEconomyLoop",
                "test_loop_waits_for_before_callback",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAdaptiveEconomyLoop",
                        "test_loop_survives_poll_exceptions_and_cancels",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_loop_survives_poll_exceptions_and_cancels (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_loop_survives_poll_exceptions_and_cancels (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels)", "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAdaptiveEconomyLoop::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels".to_string();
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
                                __ut_case.test_loop_survives_poll_exceptions_and_cancels(),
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
                        __ut_result.finish_test("test_loop_survives_poll_exceptions_and_cancels (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels)", "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAdaptiveEconomyLoop",
                        "test_loop_waits_for_before_callback",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_loop_waits_for_before_callback (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_loop_waits_for_before_callback (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback)", "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAdaptiveEconomyLoop::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback".to_string();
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
                                __ut_case.test_loop_waits_for_before_callback(),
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
                        __ut_result.finish_test("test_loop_waits_for_before_callback (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback)", "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_applied_ledger_restores_done_without_reapplying",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_applied_ledger_with_metric_recorded_skips_metric",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_applying_only_becomes_apply_uncertain",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_applying_write_failure_blocks_apply",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_failed_ledger_rewrites_failed_without_reapplying",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_failed_op_writes_failed_ledger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_normal_flow_writes_applied_ledger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_result_write_failure_does_not_double_apply",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_terminal_ops_prune_their_ledger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_worker_without_applied_kv_keeps_old_behavior",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_applied_ledger_restores_done_without_reapplying",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_applied_ledger_restores_done_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_applied_ledger_restores_done_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying)", "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying".to_string();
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
                                __ut_case.test_applied_ledger_restores_done_without_reapplying(),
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
                        __ut_result.finish_test("test_applied_ledger_restores_done_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying)", "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_applied_ledger_with_metric_recorded_skips_metric",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_applied_ledger_with_metric_recorded_skips_metric (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_applied_ledger_with_metric_recorded_skips_metric (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric)", "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric".to_string();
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
                                __ut_case.test_applied_ledger_with_metric_recorded_skips_metric(),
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
                        __ut_result.finish_test("test_applied_ledger_with_metric_recorded_skips_metric (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric)", "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_applying_only_becomes_apply_uncertain",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_applying_only_becomes_apply_uncertain (tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_applying_only_becomes_apply_uncertain (tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain)", "tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain".to_string();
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
                                __ut_case.test_applying_only_becomes_apply_uncertain(),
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
                        __ut_result.finish_test("test_applying_only_becomes_apply_uncertain (tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain)", "tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_applying_write_failure_blocks_apply",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_applying_write_failure_blocks_apply (tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_applying_write_failure_blocks_apply (tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply)", "tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply".to_string();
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
                                __ut_case.test_applying_write_failure_blocks_apply(),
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
                        __ut_result.finish_test("test_applying_write_failure_blocks_apply (tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply)", "tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_failed_ledger_rewrites_failed_without_reapplying",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_failed_ledger_rewrites_failed_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_failed_ledger_rewrites_failed_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying)", "tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying".to_string();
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
                                __ut_case.test_failed_ledger_rewrites_failed_without_reapplying(),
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
                        __ut_result.finish_test("test_failed_ledger_rewrites_failed_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying)", "tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_failed_op_writes_failed_ledger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_failed_op_writes_failed_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_failed_op_writes_failed_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger".to_string();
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
                                __ut_case.test_failed_op_writes_failed_ledger(),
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
                        __ut_result.finish_test("test_failed_op_writes_failed_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_normal_flow_writes_applied_ledger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_normal_flow_writes_applied_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_normal_flow_writes_applied_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger".to_string();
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
                                __ut_case.test_normal_flow_writes_applied_ledger(),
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
                        __ut_result.finish_test("test_normal_flow_writes_applied_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_result_write_failure_does_not_double_apply",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_result_write_failure_does_not_double_apply (tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_result_write_failure_does_not_double_apply (tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply)", "tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply".to_string();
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
                                __ut_case.test_result_write_failure_does_not_double_apply(),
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
                        __ut_result.finish_test("test_result_write_failure_does_not_double_apply (tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply)", "tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_terminal_ops_prune_their_ledger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_terminal_ops_prune_their_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_terminal_ops_prune_their_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger".to_string();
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
                                __ut_case.test_terminal_ops_prune_their_ledger(),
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
                        __ut_result.finish_test("test_terminal_ops_prune_their_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_worker_without_applied_kv_keeps_old_behavior",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_worker_without_applied_kv_keeps_old_behavior (tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_worker_without_applied_kv_keeps_old_behavior (tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior)", "tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior".to_string();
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
                                __ut_case.test_worker_without_applied_kv_keeps_old_behavior(),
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
                        __ut_result.finish_test("test_worker_without_applied_kv_keeps_old_behavior (tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior)", "tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestNextPollDelay",
                "test_busy_when_anything_handled",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestNextPollDelay",
                "test_full_batch_repolls_immediately",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestNextPollDelay",
                "test_idle_backs_off_exponentially_to_cap",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestNextPollDelay",
                        "test_busy_when_anything_handled",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_busy_when_anything_handled (tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_busy_when_anything_handled (tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled)", "tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestNextPollDelay::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled".to_string();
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
                                __ut_case.test_busy_when_anything_handled();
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
                        __ut_result.finish_test("test_busy_when_anything_handled (tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled)", "tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestNextPollDelay",
                        "test_full_batch_repolls_immediately",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_full_batch_repolls_immediately (tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_full_batch_repolls_immediately (tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately)", "tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestNextPollDelay::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately".to_string();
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
                                __ut_case.test_full_batch_repolls_immediately();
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
                        __ut_result.finish_test("test_full_batch_repolls_immediately (tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately)", "tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestNextPollDelay",
                        "test_idle_backs_off_exponentially_to_cap",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_idle_backs_off_exponentially_to_cap (tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_idle_backs_off_exponentially_to_cap (tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap)", "tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestNextPollDelay::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap".to_string();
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
                                __ut_case.test_idle_backs_off_exponentially_to_cap();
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
                        __ut_result.finish_test("test_idle_backs_off_exponentially_to_cap (tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap)", "tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestParseApplied",
                "test_applied_entry_is_normalized",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestParseApplied",
                "test_broken_entry_is_applying",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestParseApplied",
                "test_none_is_absent",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestParseApplied",
                        "test_applied_entry_is_normalized",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_applied_entry_is_normalized (tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_applied_entry_is_normalized (tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized)", "tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestParseApplied::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized".to_string();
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
                                __ut_case.test_applied_entry_is_normalized();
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
                        __ut_result.finish_test("test_applied_entry_is_normalized (tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized)", "tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestParseApplied",
                        "test_broken_entry_is_applying",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_broken_entry_is_applying (tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_broken_entry_is_applying (tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying)", "tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestParseApplied::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying".to_string();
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
                                __ut_case.test_broken_entry_is_applying();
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
                        __ut_result.finish_test("test_broken_entry_is_applying (tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying)", "tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestParseApplied",
                        "test_none_is_absent",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_none_is_absent (tests.test_worldbox_economy.TestParseApplied.test_none_is_absent)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_none_is_absent (tests.test_worldbox_economy.TestParseApplied.test_none_is_absent)", "tests.test_worldbox_economy.TestParseApplied.test_none_is_absent", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestParseApplied::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestParseApplied.test_none_is_absent"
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
                                __ut_case.test_none_is_absent();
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
                        __ut_result.finish_test("test_none_is_absent (tests.test_worldbox_economy.TestParseApplied.test_none_is_absent)", "tests.test_worldbox_economy.TestParseApplied.test_none_is_absent", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestParseOp",
                "test_accepts_dict_and_json_string",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestParseOp",
                "test_rejects_broken_values",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestParseOp",
                        "test_accepts_dict_and_json_string",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_accepts_dict_and_json_string (tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_accepts_dict_and_json_string (tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string)", "tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestParseOp::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string".to_string();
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
                                __ut_case.test_accepts_dict_and_json_string();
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
                        __ut_result.finish_test("test_accepts_dict_and_json_string (tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string)", "tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestParseOp",
                        "test_rejects_broken_values",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rejects_broken_values (tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rejects_broken_values (tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values)", "tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestParseOp::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values"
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
                                __ut_case.test_rejects_broken_values();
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
                        __ut_result.finish_test("test_rejects_broken_values (tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values)", "tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestPendingFastPath",
                "test_full_scan_prunes_terminal_ops",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestPendingFastPath",
                "test_metrics_are_batched_until_flush",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestPendingFastPath",
                "test_poll_uses_matching_not_full_scan",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestPendingFastPath",
                        "test_full_scan_prunes_terminal_ops",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_full_scan_prunes_terminal_ops (tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_full_scan_prunes_terminal_ops (tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops)", "tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestPendingFastPath::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops".to_string();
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
                                __ut_case.test_full_scan_prunes_terminal_ops(),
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
                        __ut_result.finish_test("test_full_scan_prunes_terminal_ops (tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops)", "tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestPendingFastPath",
                        "test_metrics_are_batched_until_flush",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_metrics_are_batched_until_flush (tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_metrics_are_batched_until_flush (tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush)", "tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestPendingFastPath::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush".to_string();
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
                                __ut_case.test_metrics_are_batched_until_flush(),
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
                        __ut_result.finish_test("test_metrics_are_batched_until_flush (tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush)", "tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestPendingFastPath",
                        "test_poll_uses_matching_not_full_scan",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_poll_uses_matching_not_full_scan (tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_poll_uses_matching_not_full_scan (tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan)", "tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestPendingFastPath::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan".to_string();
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
                                __ut_case.test_poll_uses_matching_not_full_scan(),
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
                        __ut_result.finish_test("test_poll_uses_matching_not_full_scan (tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan)", "tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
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
