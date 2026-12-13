//! AGO CODE HARNESS Web app (DESIGN.md §1.6).
//!
//! - Discord login is required. GitHub is connected per user (connector
//!   style): the harness only ever acts with the user's own connection.
//! - Jobs run in worker subprocesses whose environment holds no DeepAI key,
//!   no GitHub token and no Discord secret. Model calls go through the
//!   model gateway (per-run token, free-only enforced server-side).
//! - Shipping (branch push + PR) happens in the gate, server-side, only
//!   when the user approves from the run page.
//!
//! Configuration via environment:
//!   AGO_WEB_DATA            data directory (default ./web-data)
//!   AGO_WEB_BASE_URL        public base URL for OAuth callbacks
//!   DISCORD_CLIENT_ID / DISCORD_CLIENT_SECRET
//!   GITHUB_CLIENT_ID / GITHUB_CLIENT_SECRET
//!   AGO_HARNESS_DEV_LOGIN=1 enable /auth/dev (testing only, never in prod)
//!   AGO_WEB_MAX_CONCURRENT  global running jobs (default 10)
//!   AGO_WEB_PER_USER        running jobs per user (default 3)
//!   AGO_WEB_DAILY_TASKS     jobs per user per day (default 20)
//!   AGO_HARNESS_FAKE_MODEL=1 scripted fake model (tests)

use std::collections::HashMap;

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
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
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
    }
}
fn __xlate_monotonic() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}
fn __xlate_time_sleep(secs: f64) {
    if secs < 0.0 {
        __xlate_raise(
            "ValueError",
            "sleep length must be non-negative".to_string(),
        );
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
}
struct __XlateLock {
    state: std::sync::Mutex<bool>,
    cv: std::sync::Condvar,
}
impl __XlateLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new(false),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let mut g = self.state.lock().unwrap();
        while *g {
            g = self.cv.wait(g).unwrap();
        }
        *g = true;
        true
    }
    fn release(&self) {
        let mut g = self.state.lock().unwrap();
        if !*g {
            __xlate_raise("RuntimeError", "release unlocked lock".to_string());
        }
        *g = false;
        self.cv.notify_one();
    }
    fn locked(&self) -> bool {
        *self.state.lock().unwrap()
    }
}
struct __XlateRLock {
    state: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    cv: std::sync::Condvar,
}
impl __XlateRLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new((None, 0)),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        loop {
            match g.0 {
                None => {
                    *g = (Some(me), 1);
                    return true;
                }
                Some(owner) if owner == me => {
                    g.1 += 1;
                    return true;
                }
                _ => {
                    g = self.cv.wait(g).unwrap();
                }
            }
        }
    }
    fn release(&self) {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        if g.0 != Some(me) {
            __xlate_raise(
                "RuntimeError",
                "cannot release un-acquired lock".to_string(),
            );
        }
        g.1 -= 1;
        if g.1 == 0 {
            g.0 = None;
            self.cv.notify_one();
        }
    }
    fn locked(&self) -> bool {
        self.state.lock().unwrap().0.is_some()
    }
    fn _is_owned(&self) -> bool {
        self.state.lock().unwrap().0 == Some(std::thread::current().id())
    }
}
struct __XlateLockGuard {
    lock: std::sync::Arc<__XlateLock>,
}
impl Drop for __XlateLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}
struct __XlateRLockGuard {
    lock: std::sync::Arc<__XlateRLock>,
}
impl Drop for __XlateRLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}

#[derive(Clone, Debug)]
struct __XlateCompletedProcess {
    returncode: i64,
    stdout: String,
    stderr: String,
}
#[derive(Clone, Debug)]
struct __XlateCompletedProcessNone {
    returncode: i64,
    stdout: Option<String>,
    stderr: Option<String>,
}
fn __xlate_subprocess_io_err(__e: std::io::Error) -> ! {
    match __e.kind() {
        std::io::ErrorKind::NotFound => __xlate_raise("FileNotFoundError", __e.to_string()),
        std::io::ErrorKind::PermissionDenied => __xlate_raise("PermissionError", __e.to_string()),
        _ => __xlate_raise("OSError", __e.to_string()),
    }
}
#[allow(dead_code)]
fn __xlate_subprocess_run(
    __args: &[String],
    __capture: bool,
    __check: bool,
    __cwd: Option<&str>,
    __timeout: Option<f64>,
    __env: Option<&std::collections::HashMap<String, String>>,
    __input: Option<String>,
) -> __XlateCompletedProcess {
    use std::io::{Read, Write};
    if __args.is_empty() {
        __xlate_raise("ValueError", "empty command".to_string());
    }
    let mut __cmd = std::process::Command::new(&__args[0]);
    __cmd.args(&__args[1..]);
    if let Some(__d) = __cwd {
        __cmd.current_dir(__d);
    }
    if let Some(__env) = __env {
        __cmd.env_clear();
        __cmd.envs(__env.iter());
    }
    if __input.is_some() {
        __cmd.stdin(std::process::Stdio::piped());
    }
    if __capture {
        __cmd.stdout(std::process::Stdio::piped());
        __cmd.stderr(std::process::Stdio::piped());
    }
    let mut __child = __cmd
        .spawn()
        .unwrap_or_else(|__e| __xlate_subprocess_io_err(__e));
    if let Some(__data) = __input {
        if let Some(mut __stdin) = __child.stdin.take() {
            let _ = __stdin.write_all(__data.as_bytes());
        }
    }
    // Drain pipes concurrently: waiting first would deadlock
    // once output exceeds the pipe buffer.
    let __out_thread = __child.stdout.take().map(|mut __so| {
        std::thread::spawn(move || {
            let mut __buf = Vec::new();
            let _ = __so.read_to_end(&mut __buf);
            __buf
        })
    });
    let __err_thread = __child.stderr.take().map(|mut __se| {
        std::thread::spawn(move || {
            let mut __buf = Vec::new();
            let _ = __se.read_to_end(&mut __buf);
            __buf
        })
    });
    let __deadline = __timeout
        .map(|__t| std::time::Instant::now() + std::time::Duration::from_secs_f64(__t.max(0.0)));
    let __status = loop {
        match __child.try_wait() {
            Ok(Some(__s)) => break __s,
            Ok(None) => {
                if let Some(__dl) = __deadline {
                    if std::time::Instant::now() >= __dl {
                        let _ = __child.kill();
                        let _ = __child.wait();
                        __xlate_raise(
                            "TimeoutExpired",
                            format!(
                                "Command '{}' timed out after {} seconds",
                                __args.join(" "),
                                __timeout.unwrap_or(0.0)
                            ),
                        );
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            Err(__e) => __xlate_subprocess_io_err(__e),
        }
    };
    let __rc = __status.code().unwrap_or(-1) as i64;
    let __out = __out_thread
        .and_then(|__t| __t.join().ok())
        .map(|__buf| String::from_utf8_lossy(&__buf).into_owned())
        .unwrap_or_default();
    let __err = __err_thread
        .and_then(|__t| __t.join().ok())
        .map(|__buf| String::from_utf8_lossy(&__buf).into_owned())
        .unwrap_or_default();
    if __check && __rc != 0 {
        __xlate_raise(
            "CalledProcessError",
            format!("Command returned non-zero exit status {}", __rc),
        );
    }
    __XlateCompletedProcess {
        returncode: __rc,
        stdout: __out,
        stderr: __err,
    }
}
#[allow(dead_code)]
fn __xlate_subprocess_run_uncaptured(
    __args: &[String],
    __check: bool,
    __cwd: Option<&str>,
    __timeout: Option<f64>,
    __env: Option<&std::collections::HashMap<String, String>>,
    __input: Option<String>,
) -> __XlateCompletedProcessNone {
    let __r = __xlate_subprocess_run(__args, false, __check, __cwd, __timeout, __env, __input);
    __XlateCompletedProcessNone {
        returncode: __r.returncode,
        stdout: None,
        stderr: None,
    }
}

fn __xlate_splitlines(__s: &str) -> Vec<String> {
    let mut __out: Vec<String> = Vec::new();
    let mut __cur = String::new();
    let mut __chars = __s.chars().peekable();
    while let Some(__c) = __chars.next() {
        match __c {
            '\n' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}'
            | '\u{2029}' => {
                __out.push(std::mem::take(&mut __cur));
            }
            '\r' => {
                if __chars.peek() == Some(&'\n') {
                    __chars.next();
                }
                __out.push(std::mem::take(&mut __cur));
            }
            _ => __cur.push(__c),
        }
    }
    if !__cur.is_empty() {
        __out.push(__cur);
    }
    __out
}
fn __xlate_str_find(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return 0;
    }
    match __s.find(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_rfind(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64;
    }
    match __s.rfind(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_count(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64 + 1;
    }
    __s.matches(__sub).count() as i64
}
fn __xlate_str_pad(__s: &str, __width: i64, __fill: &str, __mode: &str) -> String {
    let __fill_c = __fill.chars().next().unwrap_or(' ');
    let __len = __s.chars().count() as i64;
    if __width <= __len {
        return __s.to_string();
    }
    let __pad = (__width - __len) as usize;
    match __mode {
        "ljust" => format!("{}{}", __s, __fill_c.to_string().repeat(__pad)),
        "rjust" => format!("{}{}", __fill_c.to_string().repeat(__pad), __s),
        "zfill" => {
            let __sign_len = if __s.starts_with('+') || __s.starts_with('-') {
                1
            } else {
                0
            };
            format!(
                "{}{}{}",
                &__s[..__sign_len],
                "0".repeat(__pad),
                &__s[__sign_len..]
            )
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let __right = __pad - __left;
            format!(
                "{}{}{}",
                __fill_c.to_string().repeat(__left),
                __s,
                __fill_c.to_string().repeat(__right)
            )
        }
    }
}
fn __xlate_partition(__s: &str, __sep: &str, __right: bool) -> (String, String, String) {
    if __sep.is_empty() {
        __xlate_raise("ValueError", "empty separator".to_string());
    }
    let __pos = if __right {
        __s.rfind(__sep)
    } else {
        __s.find(__sep)
    };
    match __pos {
        Some(__b) => (
            __s[..__b].to_string(),
            __sep.to_string(),
            __s[__b + __sep.len()..].to_string(),
        ),
        None => {
            if __right {
                (String::new(), String::new(), __s.to_string())
            } else {
                (__s.to_string(), String::new(), String::new())
            }
        }
    }
}
fn __xlate_casefold(__s: &str) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '\u{df}' | '\u{1e9e}' => __out.push_str("ss"),
            '\u{fb00}' => __out.push_str("ff"),
            '\u{fb01}' => __out.push_str("fi"),
            '\u{fb02}' => __out.push_str("fl"),
            '\u{fb03}' => __out.push_str("ffi"),
            '\u{fb04}' => __out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => __out.push_str("st"),
            _ => __out.extend(__c.to_lowercase()),
        }
    }
    __out
}
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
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
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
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
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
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
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import re (mapped)

// import secrets (mapped)

// import shutil (mapped)

// import subprocess (mapped)

// import sys (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `urllib.parse` has no Rust mapping (code-harness/harness/web/app.py:33:0)

// UNIMPLEMENTED: import `urllib.request` has no Rust mapping (code-harness/harness/web/app.py:34:0)

// import datetime (mapped)

// UNIMPLEMENTED: import `http.server` has no Rust mapping (code-harness/harness/web/app.py:36:0)

// import pathlib (mapped)

pub use crate::code_harness::harness::agent::child_repos;

pub use crate::code_harness::harness::config::load_config;
pub use crate::code_harness::harness::config::save_config;
pub use crate::code_harness::harness::config::HarnessConfig;

pub use crate::code_harness::harness::deepai::DeepAIError;

pub use crate::code_harness::harness::web::gateway::ModelGateway;

pub use crate::code_harness::harness::web::pages::app_html;

pub use crate::code_harness::harness::web::store::Store;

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
            2 as i64,
        )
    })
}

pub fn __data_SECRET_PATTERNS() -> &'static Vec<__XlatePattern> {
    static DATA: std::sync::OnceLock<Vec<__XlatePattern>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| vec![__XlatePattern::new(&format!("(?i){}", "(api[_-]?key|secret|password|access[_-]?token)\\s*[:=]\\s*['\\\"][A-Za-z0-9_\\-]{16,}['\\\"]")), __XlatePattern::new(&"-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----"), __XlatePattern::new(&"\\bgh[pousr]_[A-Za-z0-9]{30,}\\b"), __XlatePattern::new(&"\\bsk-[A-Za-z0-9]{20,}\\b")])
}

// UNIMPLEMENTED: function `project_repos` has unannotated parameter(s): project (code-harness/harness/web/app.py:55:0)

// UNIMPLEMENTED: function `project_json` has unannotated parameter(s): project (code-harness/harness/web/app.py:68:0)

pub fn _env_int(name: String, default: i64) -> i64 {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<i64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                return Some(__xlate_parse_int(&{
                    let __d = default.to_string();
                    std::env::var(&name).unwrap_or(__d)
                }));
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
                    if __xlate_exc_matches(&__exc, "ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<i64> {
                                return Some(default);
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
    unreachable!();
}

pub fn _http_json(
    url: String,
    method: String,
    token: Option<String>,
    data: Option<Value>,
    form: Option<Value>,
    accept: String,
) -> (i64, Value) {
    let mut headers = serde_json::Value::Object(
        vec![
            (
                ("Accept").to_string(),
                serde_json::to_value(&(accept)).unwrap(),
            ),
            (
                ("User-Agent").to_string(),
                serde_json::to_value(&("AGO-CODE-HARNESS")).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let mut body = ();
    if (token).as_ref().is_some_and(|__x| !__x.is_empty()) {
        headers["Authorization"] =
            serde_json::to_value(&(format!("Bearer {}", token.clone().unwrap()))).unwrap();
    }
    if data.is_some() {
        body = serde_json::to_string(&data.clone().unwrap())
            .unwrap()
            .as_bytes()
            .to_vec();
        headers["Content-Type"] = serde_json::to_value(&("application/json")).unwrap();
    } else if form.is_some() {
        body = urllib.parse.urlencode(form.clone().unwrap()).encode();
        headers["Content-Type"] =
            serde_json::to_value(&("application/x-www-form-urlencoded")).unwrap();
    }
    let mut req = urllib.request.Request(url);
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<(i64, Value)> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<(i64, Value)> {
                // UNIMPLEMENTED: `with` context manager is unsupported (code-harness/harness/web/app.py:96:8)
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
                    if __xlate_exc_matches(&__exc, "urllib.error.HTTPError") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<(i64, Value)> {
                                let exc: String = __exc.msg.clone();
                                let mut raw = exc.read().decode("utf-8");
                                {
                                    __xlate_install_exc_hook();
                                    let mut __try_ret_9: Option<(i64, Value)> = None;
                                    let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> =
                                        None;
                                    let __try_res_8 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<(i64, Value)> {
                                            return Some((
                                                exc.code,
                                                serde_json::from_str::<serde_json::Value>(
                                                    &raw || !("{}").is_empty(),
                                                )
                                                .unwrap(),
                                            ));
                                            None
                                        }),
                                    );
                                    match __try_res_8 {
                                        Ok(__r) => {
                                            if __r.is_some() {
                                                __try_ret_9 = __r;
                                            } else {
                                            }
                                        }
                                        Err(__payload) => {
                                            if let Some(__exc) =
                                                __payload.downcast_ref::<__XlateExc>()
                                            {
                                                let __exc = __exc.clone();
                                                if __xlate_exc_matches(
                                                    &__exc,
                                                    "json.JSONDecodeError",
                                                ) {
                                                    let __h_res_11 = std::panic::catch_unwind(
                                                        std::panic::AssertUnwindSafe(
                                                            || -> Option<(i64, Value)> {
                                                                return Some((exc.code, serde_json::Value::Object(vec![(("raw").to_string(), { let _ = (todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")); serde_json::Value::Null })].into_iter().collect())));
                                                                None
                                                            },
                                                        ),
                                                    );
                                                    match __h_res_11 {
                                                        Ok(__hr) => {
                                                            __try_ret_9 = __hr;
                                                        }
                                                        Err(__hp) => {
                                                            __try_pend_10 = Some(__hp);
                                                        }
                                                    }
                                                } else {
                                                    __try_pend_10 = Some(__payload);
                                                }
                                            } else {
                                                __try_pend_10 = Some(__payload);
                                            }
                                        }
                                    }
                                    if let Some(__p) = __try_pend_10 {
                                        std::panic::resume_unwind(__p);
                                    }
                                    if let Some(__v) = __try_ret_9 {
                                        return Some(__v);
                                    }
                                }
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

pub fn _git(cwd: &PathBuf, args: Vec<String>, timeout: i64) -> (i64, String) {
    let mut proc = __xlate_subprocess_run(
        &vec![
            "git",
            "-C",
            cwd.to_string_lossy().into_owned(),
            todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        ],
        true,
        false,
        None,
        Some((timeout) as f64),
        None,
        None,
    );
    (
        proc.returncode,
        format!(
            "{}{}",
            {
                let __v = (proc.stdout).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "".to_string()
                }
            },
            {
                let __v = (proc.stderr).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "".to_string()
                }
            }
        ),
    )
}

pub struct WebApp {
    pub port: i64,
    pub data: PathBuf,
    pub store: crate::code_harness::harness::web::store::Store,
    pub gateway: crate::code_harness::harness::web::gateway::ModelGateway,
    pub base_url: String,
    pub base_path: String,
    pub dev_login: bool,
    pub max_concurrent: i64,
    pub per_user: i64,
    pub daily_tasks: i64,
    pub config_file: String,
    pub _procs: HashMap<String, Popen>,
    pub _tokens: HashMap<String, String>,
    pub _oauth_states: HashMap<String, f64>,
    pub _lock: std::sync::Arc<__XlateLock>,
    pub _stop: bool,
}
impl WebApp {
    pub fn __xlate_placeholder() -> Self {
        Self {
            port: 0i64,
            data: std::path::PathBuf::new(),
            store: Store::__xlate_placeholder(),
            gateway: ModelGateway::__xlate_placeholder(),
            base_url: String::new(),
            base_path: String::new(),
            dev_login: false,
            max_concurrent: 0i64,
            per_user: 0i64,
            daily_tasks: 0i64,
            config_file: String::new(),
            _procs: std::collections::HashMap::new(),
            _tokens: std::collections::HashMap::new(),
            _oauth_states: std::collections::HashMap::new(),
            _lock: __XlateLock::new(),
            _stop: false,
        }
    }
    pub fn new(port: i64) -> Self {
        let mut __this = Self {
            port: 0i64,
            data: std::path::PathBuf::new(),
            store: Store::__xlate_placeholder(),
            gateway: ModelGateway::__xlate_placeholder(),
            base_url: String::new(),
            base_path: String::new(),
            dev_login: false,
            max_concurrent: 0i64,
            per_user: 0i64,
            daily_tasks: 0i64,
            config_file: String::new(),
            _procs: std::collections::HashMap::new(),
            _tokens: std::collections::HashMap::new(),
            _oauth_states: std::collections::HashMap::new(),
            _lock: __XlateLock::new(),
            _stop: false,
        };
        __this.port = port;
        __this.data = std::path::PathBuf::from({
            let __d = "./web-data".to_string();
            std::env::var(&"AGO_WEB_DATA").unwrap_or(__d)
        })
        .canonicalize()
        .unwrap_or_else(|_| {
            std::path::PathBuf::from({
                let __d = "./web-data".to_string();
                std::env::var(&"AGO_WEB_DATA").unwrap_or(__d)
            })
            .to_path_buf()
        });
        {
            let __r = if true {
                std::fs::create_dir_all(&__this.data)
            } else {
                std::fs::create_dir(&__this.data)
            };
            match __r {
                Ok(()) => (),
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        {
            let __r = if false {
                std::fs::create_dir_all(&__this.data.join("jobs"))
            } else {
                std::fs::create_dir(&__this.data.join("jobs"))
            };
            match __r {
                Ok(()) => (),
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        {
            let __r = if false {
                std::fs::create_dir_all(&__this.data.join("projects"))
            } else {
                std::fs::create_dir(&__this.data.join("projects"))
            };
            match __r {
                Ok(()) => (),
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        __this.store = Store::new(__this.data.join("app.db"));
        __this.gateway = ModelGateway::new();
        __this.base_url = {
            let __d = format!("http://127.0.0.1:{}", port).to_string();
            std::env::var(&"AGO_WEB_BASE_URL").unwrap_or(__d)
        };
        let mut bp = {
            let __d = "".to_string();
            std::env::var(&"AGO_WEB_BASE_PATH").unwrap_or(__d)
        }
        .trim()
        .to_string();
        __this.base_path = if !({
            let __chars = "/";
            bp.trim_matches(|__c: char| __chars.contains(__c))
                .to_string()
        })
        .is_empty()
        {
            format!("{}{}", "/", {
                let __chars = "/";
                bp.trim_matches(|__c: char| __chars.contains(__c))
                    .to_string()
            })
        } else {
            "".to_string()
        };
        __this.dev_login = (std::env::var(&"AGO_HARNESS_DEV_LOGIN").ok())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty());
        __this.max_concurrent = _env_int("AGO_WEB_MAX_CONCURRENT".to_string(), 10);
        __this.per_user = _env_int("AGO_WEB_PER_USER".to_string(), 3);
        __this.daily_tasks = _env_int("AGO_WEB_DAILY_TASKS".to_string(), 20);
        __this.config_file = __this
            .data
            .join("harness-config.json")
            .to_string_lossy()
            .into_owned();
        __this._procs = HashMap::new();
        __this._tokens = HashMap::new();
        __this._oauth_states = HashMap::new();
        __this._lock = __XlateLock::new();
        __this._stop = false;
        __this
    }
    pub fn public_url(&mut self, path: String) -> String {
        format!("{}{}{}", self.base_url, self.base_path, path)
    }
    pub fn harness_config(&mut self) -> crate::code_harness::harness::config::HarnessConfig {
        let (mut cfg, _) = load_config(Some(self.config_file));
        cfg
    }
    pub fn repo_units<__T0>(&mut self, __arg0: __T0) -> Vec<Value> {
        todo!("UNIMPLEMENTED: method `repo_units` has unannotated parameter `project`")
    }
    pub fn submit_job<__T0, __T1, __T2, __T3, __T4>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
        __arg4: __T4,
    ) {
        todo!("UNIMPLEMENTED: method `submit_job` has unannotated parameter `user`")
    }
    pub fn _start_job<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_start_job` has unannotated parameter `job`")
    }
    pub fn _poll_jobs(&mut self) {
        for (jid, proc) in self
            ._procs
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<_>>()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
        {
            if proc.poll().is_none() {
                continue;
            }
            // UNIMPLEMENTED: statement Delete is not supported in v1 (code-harness/harness/web/app.py:257:12)
            let mut token = self._tokens.remove(&jid).map(|__v| Some(__v)).unwrap_or({
                let _ = (());
                None
            });
            if (token).as_ref().is_some_and(|__x| !__x.is_empty()) {
                self.gateway.revoke(token.clone().unwrap());
            }
            let mut result_path = self.data.join("jobs").join(&jid).join("result.json");
            let mut result = serde_json::Value::Object(vec![].into_iter().collect());
            if result_path.exists() {
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_13: Option<()> = None;
                    let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_12 =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                            result = serde_json::from_str::<serde_json::Value>(
                                &std::fs::read_to_string(&result_path).unwrap(),
                            )
                            .unwrap();
                            None
                        }));
                    match __try_res_12 {
                        Ok(__r) => {
                            if __r.is_some() {
                                __try_ret_13 = __r;
                            } else {
                            }
                        }
                        Err(__payload) => {
                            if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                let __exc = __exc.clone();
                                if __xlate_exc_matches(&__exc, "json.JSONDecodeError") {
                                    let __h_res_15 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<()> {
                                            result = serde_json::Value::Object(
                                                vec![].into_iter().collect(),
                                            );
                                            None
                                        }),
                                    );
                                    match __h_res_15 {
                                        Ok(__hr) => {
                                            __try_ret_13 = __hr;
                                        }
                                        Err(__hp) => {
                                            __try_pend_14 = Some(__hp);
                                        }
                                    }
                                } else {
                                    __try_pend_14 = Some(__payload);
                                }
                            } else {
                                __try_pend_14 = Some(__payload);
                            }
                        }
                    }
                    if let Some(__p) = __try_pend_14 {
                        std::panic::resume_unwind(__p);
                    }
                    if let Some(__v) = __try_ret_13 {
                        return;
                    }
                }
            }
            if __get(&result, "status").as_str() == Some("completed") {
                self.store.update_job(
                    jid,
                    HashMap::from([
                        (
                            "status".to_string(),
                            serde_json::Value::String(("done").to_string()),
                        ),
                        ("run_dir".to_string(), (__get(&result, "run_dir")).clone()),
                        (
                            "diff_stat".to_string(),
                            (__get(&result, "diff_stat")).clone(),
                        ),
                        (
                            "final_text".to_string(),
                            (__get(&result, "final_text")).clone(),
                        ),
                    ]),
                );
            } else if __truthy(&(result)) {
                let mut note = {
                    let __v = (__get(&result, "error")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::to_value(
                            &(format!("runner status: {}", __str_of(&__get(&result, "status")))),
                        )
                        .unwrap()
                    }
                };
                self.store.update_job(
                    jid,
                    HashMap::from([
                        (
                            "status".to_string(),
                            serde_json::Value::String(
                                (if __truthy(&(__get(&result, "final_text"))) {
                                    serde_json::Value::String(("done").to_string())
                                } else {
                                    serde_json::Value::String(("failed").to_string())
                                })
                                .to_string(),
                            ),
                        ),
                        ("run_dir".to_string(), (__get(&result, "run_dir")).clone()),
                        (
                            "diff_stat".to_string(),
                            (__get(&result, "diff_stat")).clone(),
                        ),
                        (
                            "final_text".to_string(),
                            (__get(&result, "final_text")).clone(),
                        ),
                        ("error".to_string(), note),
                    ]),
                );
            } else {
                self.store.update_job(
                    jid,
                    HashMap::from([
                        (
                            "status".to_string(),
                            serde_json::Value::String(("failed").to_string()),
                        ),
                        (
                            "error".to_string(),
                            serde_json::Value::String(
                                ("worker exited without a result (see worker.out)").to_string(),
                            ),
                        ),
                    ]),
                );
            }
        }
    }
    pub fn dispatcher(&mut self) {
        while !(self._stop) {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (active, busy_projects, j, job, par_cache, user_counts) escape into enclosing scope (code-harness/harness/web/app.py:284:12)
            __xlate_time_sleep(1.0);
        }
    }
    pub fn _project_parallel_ok(&mut self, project_id: String) -> bool {
        let mut project = self.store.project(project_id);
        if !((project).as_ref().is_some_and(|__x| __truthy(__x))) {
            return false;
        }
        self.repo_units(project.clone().unwrap()).iter().any(|u| {
            __truediv(
                ((*u)
                    .get("dir")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "dir")))
                    .clone() as f64),
                (".git" as f64),
            )
            .exists()
        })
    }
    pub fn _job_units<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> Vec<Value> {
        todo!("UNIMPLEMENTED: method `_job_units` has unannotated parameter `job`")
    }
    pub fn _unit_changes(&mut self, d: &PathBuf) -> Vec<String> {
        let (_, mut status_out) = _git(
            d,
            vec!["status".to_string(), "--porcelain".to_string()],
            300,
        );
        __xlate_splitlines(&status_out)
            .iter()
            .filter(|ln| {
                __truthy(
                    &({
                        let __v = ((**ln).trim().to_string()).clone();
                        if !(__v).is_empty() {
                            serde_json::to_value(&(!(**ln).contains(".ago-harness"))).unwrap()
                        } else {
                            serde_json::to_value(&(__v)).unwrap()
                        }
                    }),
                )
            })
            .map(|ln| {
                __xlate_slice_str(&(*ln), Some(3 as i64), None, None)
                    .trim()
                    .to_string()
            })
            .collect::<Vec<_>>()
    }
    pub fn _guard_push(&mut self, d: &PathBuf, changed: Vec<String>) {
        for path in changed {
            if path.starts_with(&".github/workflows/") {
                __xlate_raise(
                    "ValueError",
                    format!(
                        "{}",
                        format!("refused: {} is under .github/workflows/ (gate rule)", path)
                    ),
                );
            }
        }
        let (_, mut default) = _git(
            d,
            vec![
                "symbolic-ref".to_string(),
                "--short".to_string(),
                "refs/remotes/origin/HEAD".to_string(),
            ],
            300,
        );
        let mut base = {
            let __s = &default.trim().to_string();
            __s.strip_prefix(&"origin/").unwrap_or(__s).to_string()
        };
        let mut diffs = vec![(_git(d, vec!["diff".to_string(), "HEAD".to_string()], 300)).1];
        if !(base).is_empty() {
            diffs.push(
                (_git(
                    d,
                    vec!["diff".to_string(), format!("origin/{}...HEAD", base)],
                    300,
                ))
                .1,
            );
        }
        for diff in diffs {
            for ln in __xlate_splitlines(&diff) {
                if ln.starts_with(&"+") && !(ln.starts_with(&"+++")) {
                    for pat in __data_SECRET_PATTERNS() {
                        if (pat.search(&ln)).as_ref().is_some_and(|__x| true) {
                            __xlate_raise(
                                "ValueError",
                                format!(
                                    "{}",
                                    "refused: the diff looks like it contains a secret (gate rule)"
                                ),
                            );
                        }
                    }
                }
            }
        }
    }
    pub fn _push_unit<__T0, __T1, __T2, __T3>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
    ) -> bool {
        todo!("UNIMPLEMENTED: method `_push_unit` has unannotated parameter `unit`")
    }
    pub fn _create_pr<__T0, __T1, __T2, __T3, __T4, __T5>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
        __arg4: __T4,
        __arg5: __T5,
    ) -> String {
        todo!("UNIMPLEMENTED: method `_create_pr` has unannotated parameter `conn`")
    }
    pub fn ship<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `ship` has unannotated parameter `user`")
    }
    pub fn agent_git<__T0, __T1, __T2>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
    ) -> (i64, Value) {
        todo!("UNIMPLEMENTED: method `agent_git` has unannotated parameter `payload`")
    }
}

// UNIMPLEMENTED: return type of `make_handler` cannot be determined uniquely from its return statements (code-harness/harness/web/app.py:486:0)

pub fn serve(port: i64) {
    let mut app = WebApp::new(port);
    threading.Thread().start();
    let mut server = ThreadingHTTPServer(("127.0.0.1".to_string(), port), make_handler(app));
    println!(
        "AGO CODE HARNESS Web: http://127.0.0.1:{}{}/  (data: {})",
        port,
        app.base_path,
        app.data.display()
    );
    println!(
        "Discord login: {} / GitHub: {} / dev login: {} / fake model: {}",
        if (std::env::var(&"DISCORD_CLIENT_ID").ok())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty())
        {
            "configured"
        } else {
            "NOT configured"
        },
        if (std::env::var(&"GITHUB_CLIENT_ID").ok())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty())
        {
            "configured"
        } else {
            "NOT configured"
        },
        if app.dev_login { "ON" } else { "off" },
        if (std::env::var(&"AGO_HARNESS_FAKE_MODEL").ok())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty())
        {
            "ON"
        } else {
            "off"
        }
    );
    {
        __xlate_install_exc_hook();
        let mut __try_ret_17: Option<()> = None;
        let mut __try_pend_18: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_16 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                server.serve_forever();
                None
            }));
        match __try_res_16 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_17 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "KeyboardInterrupt") {
                        let __h_res_19 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                app._stop = true;
                                None
                            },
                        ));
                        match __h_res_19 {
                            Ok(__hr) => {
                                __try_ret_17 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_18 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_18 = Some(__payload);
                    }
                } else {
                    __try_pend_18 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_18 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_17 {
            return;
        }
    }
}

// UNIMPLEMENTED: function `_create_project_impl` has unannotated parameter(s): user, body (code-harness/harness/web/app.py:817:0)

fn main() {}
