//! /voice グループ: ボイスチャンネルを使う機能（参加・退出・録音・やまびこ・文字起こし・カラオケ・
//! ボイスチェンジャー・ランダム通話・グローバルVC・VOICEVOX読み上げ・音声トリガー）の入口。
//!
//! それぞれの処理は各機能の cog にある実装関数（``_xxx_impl``）を呼ぶだけ。
//! VC を誰が使っているかは core/vc/voice_session.py が持つ。

use std::collections::HashSet;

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
#[derive(Clone, Debug, PartialEq)]
pub struct __XlateChoice {
    pub name: String,
    pub value: serde_json::Value,
}
impl __XlateChoice {
    pub fn new(name: String, value: serde_json::Value) -> Self {
        Self { name, value }
    }
    pub fn to_dict(&self) -> serde_json::Value {
        serde_json::json!({ "name": self.name, "value": self.value })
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
type __XlateTempFileText = __XlateTempFile;
#[allow(dead_code)]
type __XlateTempFileBin = __XlateTempFile;
#[allow(dead_code)]
fn __xlate_temp_candidate(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
) -> std::path::PathBuf {
    static __SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let __base = match __dir {
        Some(__d) => std::path::PathBuf::from(__d),
        None => std::env::temp_dir(),
    };
    let __prefix = __prefix.unwrap_or("tmp");
    let __suffix = __suffix.unwrap_or("");
    // CPython draws 8 chars from "abcdefghijklmnopqrstuvwxyz0123456789_"
    // via Random; the exact sequence is not part of the contract.
    let __n = __SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let __ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|__d| __d.as_nanos())
        .unwrap_or(0);
    let mut __x =
        (__ns as u64) ^ ((std::process::id() as u64) << 32) ^ __n.wrapping_mul(0x9e3779b97f4a7c15);
    const __CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789_";
    let mut __rand = String::with_capacity(8);
    for _ in 0..8 {
        // xorshift64*
        __x ^= __x >> 12;
        __x ^= __x << 25;
        __x ^= __x >> 27;
        let __v = __x.wrapping_mul(0x2545f4914f6cdd1d);
        __rand.push(__CHARS[((__v >> 59) as usize) % __CHARS.len()] as char);
    }
    __base.join(format!("{}{}{}", __prefix, __rand, __suffix))
}
#[allow(dead_code)]
fn __xlate_os_error(__e: &std::io::Error, __path: &std::path::Path) -> ! {
    let __kind = match __e.kind() {
        std::io::ErrorKind::NotFound => "FileNotFoundError",
        std::io::ErrorKind::PermissionDenied => "PermissionError",
        std::io::ErrorKind::AlreadyExists => "FileExistsError",
        _ => "OSError",
    };
    let __errno = __e.raw_os_error().unwrap_or(0);
    __xlate_raise(
        __kind,
        format!(
            "[Errno {}] {}: '{}'",
            __errno,
            __e.to_string().split(" (os error").next().unwrap_or(""),
            __path.display()
        ),
    )
}
#[allow(dead_code)]
fn __xlate_mkdtemp_args(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
) -> String {
    for _ in 0..128 {
        let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
        match std::fs::create_dir(&__p) {
            Ok(()) => return __p.to_string_lossy().into_owned(),
            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    __xlate_raise(
        "FileExistsError",
        "No usable temporary directory name found".to_string(),
    )
}
#[allow(dead_code)]
fn __xlate_mkdtemp() -> String {
    __xlate_mkdtemp_args(None, None, None)
}
#[allow(dead_code)]
fn __xlate_mkstemp(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
    __text: bool,
) -> (i64, String) {
    let _ = __text;
    for _ in 0..128 {
        let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
        let mut __opts = std::fs::OpenOptions::new();
        __opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            __opts.mode(0o600);
        }
        match __opts.open(&__p) {
            Ok(__f) => {
                #[cfg(unix)]
                {
                    use std::os::unix::io::IntoRawFd;
                    return (__f.into_raw_fd() as i64, __p.to_string_lossy().into_owned());
                }
                #[cfg(not(unix))]
                {
                    let _ = __f;
                    return (0, __p.to_string_lossy().into_owned());
                }
            }
            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    __xlate_raise(
        "FileExistsError",
        "No usable temporary file name found".to_string(),
    )
}
#[allow(dead_code)]
struct __XlateTempDirInner {
    name: String,
    ignore_cleanup_errors: bool,
    delete: bool,
    cleaned: bool,
}
impl __XlateTempDirInner {
    fn cleanup(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        match std::fs::remove_dir_all(&self.name) {
            Ok(()) => {}
            Err(__e) if __e.kind() == std::io::ErrorKind::NotFound => {}
            Err(__e) => {
                if !self.ignore_cleanup_errors {
                    let __p = std::path::PathBuf::from(&self.name);
                    __xlate_os_error(&__e, &__p);
                }
            }
        }
    }
}
impl Drop for __XlateTempDirInner {
    fn drop(&mut self) {
        if self.delete {
            // Finalizer: CPython warns on failure; never raise here.
            let __ignore = self.ignore_cleanup_errors;
            self.ignore_cleanup_errors = true;
            let _ = __ignore;
            self.cleanup();
        }
    }
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateTempDir {
    inner: std::rc::Rc<std::cell::RefCell<__XlateTempDirInner>>,
}
impl std::fmt::Debug for __XlateTempDir {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<TemporaryDirectory '{}'>", self.inner.borrow().name)
    }
}
impl __XlateTempDir {
    fn new(
        __suffix: Option<&str>,
        __prefix: Option<&str>,
        __dir: Option<&str>,
        __ignore_cleanup_errors: bool,
        __delete: bool,
    ) -> Self {
        let __name = __xlate_mkdtemp_args(__suffix, __prefix, __dir);
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempDirInner {
                name: __name,
                ignore_cleanup_errors: __ignore_cleanup_errors,
                delete: __delete,
                cleaned: false,
            })),
        }
    }
    fn name(&self) -> String {
        self.inner.borrow().name.clone()
    }
    fn cleanup(&self) {
        self.inner.borrow_mut().cleanup();
    }
    fn enter(&self) -> String {
        self.name()
    }
    fn exit(&self) {
        if self.inner.borrow().delete {
            self.cleanup();
        }
    }
}
#[allow(dead_code)]
struct __XlateTempFileInner {
    name: String,
    file: Option<std::fs::File>,
    delete: bool,
    delete_on_close: bool,
    closed: bool,
    text: bool,
}
impl __XlateTempFileInner {
    fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.file = None;
        if self.delete && self.delete_on_close && !self.name.is_empty() {
            let _ = std::fs::remove_file(&self.name);
        }
    }
    fn check_open(&self) {
        if self.closed {
            __xlate_raise("ValueError", "I/O operation on closed file.".to_string());
        }
    }
}
impl Drop for __XlateTempFileInner {
    fn drop(&mut self) {
        let __was_closed = self.closed;
        self.file = None;
        if self.delete && !self.name.is_empty() {
            // delete=True unlinks at finalization even when
            // delete_on_close=False kept it past close().
            let _ = __was_closed;
            let _ = std::fs::remove_file(&self.name);
        }
    }
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateTempFile {
    inner: std::rc::Rc<std::cell::RefCell<__XlateTempFileInner>>,
}
impl std::fmt::Debug for __XlateTempFile {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __b = self.inner.borrow();
        if __b.name.is_empty() {
            write!(__f, "<_io.BufferedRandom>")
        } else {
            write!(__f, "<_io.TextIOWrapper name='{}'>", __b.name)
        }
    }
}
impl __XlateTempFile {
    fn named(
        __mode: &str,
        __suffix: Option<&str>,
        __prefix: Option<&str>,
        __dir: Option<&str>,
        __delete: bool,
        __delete_on_close: bool,
    ) -> Self {
        let __text = !__mode.contains('b');
        for _ in 0..128 {
            let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
            let mut __opts = std::fs::OpenOptions::new();
            __opts.read(true).write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                __opts.mode(0o600);
            }
            match __opts.open(&__p) {
                Ok(__f) => {
                    return Self {
                        inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempFileInner {
                            name: __p.to_string_lossy().into_owned(),
                            file: Some(__f),
                            delete: __delete,
                            delete_on_close: __delete_on_close,
                            closed: false,
                            text: __text,
                        })),
                    };
                }
                Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(__e) => __xlate_os_error(&__e, &__p),
            }
        }
        __xlate_raise(
            "FileExistsError",
            "No usable temporary file name found".to_string(),
        )
    }
    fn anonymous(__mode: &str) -> Self {
        // TemporaryFile: unlinked immediately on POSIX.
        let __text = !__mode.contains('b');
        let __p = __xlate_temp_candidate(None, None, None);
        let mut __opts = std::fs::OpenOptions::new();
        __opts.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            __opts.mode(0o600);
        }
        match __opts.open(&__p) {
            Ok(__f) => {
                let _ = std::fs::remove_file(&__p);
                Self {
                    inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempFileInner {
                        name: String::new(),
                        file: Some(__f),
                        delete: false,
                        delete_on_close: true,
                        closed: false,
                        text: __text,
                    })),
                }
            }
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    fn name(&self) -> String {
        self.inner.borrow().name.clone()
    }
    fn closed(&self) -> bool {
        self.inner.borrow().closed
    }
    fn close(&self) {
        self.inner.borrow_mut().close();
    }
    fn write_text(&self, __s: &str) -> i64 {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        match __f.write_all(__s.as_bytes()) {
            Ok(()) => __s.chars().count() as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn write_bytes(&self, __data: &[u8]) -> i64 {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        match __f.write_all(__data) {
            Ok(()) => __data.len() as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn read_bytes(&self, __n: i64) -> Vec<u8> {
        use std::io::Read;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        let mut __buf = Vec::new();
        let __res = if __n < 0 {
            __f.read_to_end(&mut __buf)
        } else {
            __f.take(__n as u64).read_to_end(&mut __buf)
        };
        match __res {
            Ok(_) => __buf,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn read_text(&self, __n: i64) -> String {
        // Character-count read for text mode; partial for
        // newline translation (universal newlines not modelled).
        let __bytes = if __n < 0 {
            self.read_bytes(-1)
        } else {
            let __pos = self.tell();
            let __all = self.read_bytes(-1);
            let __s = String::from_utf8_lossy(&__all).into_owned();
            let __taken: String = __s.chars().take(__n as usize).collect();
            let __adv = __taken.len() as i64;
            self.seek(__pos + __adv, 0);
            return __taken;
        };
        String::from_utf8_lossy(&__bytes).into_owned()
    }
    fn seek(&self, __pos: i64, __whence: i64) -> i64 {
        use std::io::{Seek, SeekFrom};
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        let __from = match __whence {
            0 => SeekFrom::Start(if __pos < 0 {
                __xlate_raise("ValueError", "negative seek position".to_string())
            } else {
                __pos as u64
            }),
            1 => SeekFrom::Current(__pos),
            2 => SeekFrom::End(__pos),
            _ => __xlate_raise("ValueError", "invalid whence".to_string()),
        };
        match __f.seek(__from) {
            Ok(__p) => __p as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn tell(&self) -> i64 {
        use std::io::{Seek, SeekFrom};
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        match __b.file.as_mut().unwrap().seek(SeekFrom::Current(0)) {
            Ok(__p) => __p as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn flush(&self) {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let _ = __b.file.as_mut().unwrap().flush();
    }
    fn fileno(&self) -> i64 {
        let __b = self.inner.borrow();
        __b.check_open();
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            __b.file.as_ref().unwrap().as_raw_fd() as i64
        }
        #[cfg(not(unix))]
        {
            0
        }
    }
    fn truncate(&self, __size: Option<i64>) -> i64 {
        let __target = match __size {
            Some(__s) => {
                if __s < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                __s
            }
            None => self.tell(),
        };
        let __b = self.inner.borrow();
        __b.check_open();
        match __b.file.as_ref().unwrap().set_len(__target as u64) {
            Ok(()) => __target,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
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

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import re (mapped)

// import shlex (unused stdlib erased)

// import subprocess (mapped)

// import tempfile (mapped)

// import time (mapped)

// import dataclasses (mapped)

// import pathlib (mapped)

// import aiohttp (subset mapped)

// import discord (subset mapped)

// import discord (subset mapped)

// import discord.ext (subset mapped)

// project import `core.general` resolved via crate::

// project import `core.support.usage_stats` resolved via crate::

pub use crate::core::support::legacy::Responder;

pub use crate::core::vc::voice_session::feature_label;
pub use crate::core::vc::voice_session::stop_hint;
pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/common.py:53:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, remove_audio_source (core/vc/common.py:54:0)

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2 (core/vc/common.py:55:0)

pub fn __data_CONNECTION_ACTIONS() -> &'static Vec<__XlateChoice> {
    static DATA: std::sync::OnceLock<Vec<__XlateChoice>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        vec![
            __XlateChoice::new("参加".to_string(), serde_json::to_value(&("join")).unwrap()),
            __XlateChoice::new(
                "退出".to_string(),
                serde_json::to_value(&("leave")).unwrap(),
            ),
            __XlateChoice::new(
                "状態".to_string(),
                serde_json::to_value(&("status")).unwrap(),
            ),
        ]
    })
}

pub fn __data_STUDIO_FEATURES() -> &'static Vec<__XlateChoice> {
    static DATA: std::sync::OnceLock<Vec<__XlateChoice>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        vec![
            __XlateChoice::new(
                "録音".to_string(),
                serde_json::to_value(&("record")).unwrap(),
            ),
            __XlateChoice::new(
                "やまびこ".to_string(),
                serde_json::to_value(&("echo")).unwrap(),
            ),
            __XlateChoice::new(
                "文字起こし".to_string(),
                serde_json::to_value(&("transcribe")).unwrap(),
            ),
            __XlateChoice::new(
                "カラオケ".to_string(),
                serde_json::to_value(&("karaoke")).unwrap(),
            ),
        ]
    })
}

pub fn __data_STUDIO_ACTIONS() -> &'static Vec<__XlateChoice> {
    static DATA: std::sync::OnceLock<Vec<__XlateChoice>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        vec![
            __XlateChoice::new(
                "開始".to_string(),
                serde_json::to_value(&("start")).unwrap(),
            ),
            __XlateChoice::new(
                "停止/終了".to_string(),
                serde_json::to_value(&("stop")).unwrap(),
            ),
            __XlateChoice::new(
                "状態".to_string(),
                serde_json::to_value(&("status")).unwrap(),
            ),
            __XlateChoice::new(
                "音程解析".to_string(),
                serde_json::to_value(&("pitch")).unwrap(),
            ),
            __XlateChoice::new(
                "遅延変更".to_string(),
                serde_json::to_value(&("delay")).unwrap(),
            ),
            __XlateChoice::new(
                "採点".to_string(),
                serde_json::to_value(&("score")).unwrap(),
            ),
        ]
    })
}

pub fn __data_EFFECT_ACTIONS() -> &'static Vec<__XlateChoice> {
    static DATA: std::sync::OnceLock<Vec<__XlateChoice>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        vec![
            __XlateChoice::new(
                "開始".to_string(),
                serde_json::to_value(&("start")).unwrap(),
            ),
            __XlateChoice::new("停止".to_string(), serde_json::to_value(&("stop")).unwrap()),
            __XlateChoice::new(
                "状態/設定変更".to_string(),
                serde_json::to_value(&("status")).unwrap(),
            ),
        ]
    })
}

pub fn __data_COMMUNITY_NETWORKS() -> &'static Vec<__XlateChoice> {
    static DATA: std::sync::OnceLock<Vec<__XlateChoice>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        vec![
            __XlateChoice::new(
                "ランダム通話".to_string(),
                serde_json::to_value(&("match")).unwrap(),
            ),
            __XlateChoice::new(
                "グローバルVC".to_string(),
                serde_json::to_value(&("global")).unwrap(),
            ),
        ]
    })
}

pub fn __data_COMMUNITY_ACTIONS() -> &'static Vec<__XlateChoice> {
    static DATA: std::sync::OnceLock<Vec<__XlateChoice>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        vec![
            __XlateChoice::new(
                "開始/参加".to_string(),
                serde_json::to_value(&("start")).unwrap(),
            ),
            __XlateChoice::new(
                "終了/退出".to_string(),
                serde_json::to_value(&("stop")).unwrap(),
            ),
        ]
    })
}

pub const VOICE_GENRES: &[(&str, (&str, &str))] = &[
    ("connection", ("VC接続", "")),
    ("music", ("音楽", "")),
    ("tts", ("読み上げ", "VOICEVOXによるテキスト読み上げ")),
    ("studio", ("録音・音声制作", "")),
    ("effects", ("音声加工", "ボイスチェンジャー")),
    ("trigger", ("音声トリガー", "")),
    ("gvc_rooms", ("グローバルVC", "")),
];

pub fn __data_VOICE_ACTIONS_BY_GENRE() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("connection").to_string(),
                    serde_json::to_value(
                        &(vec![
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("参加").to_string()),
                                    serde_json::Value::String(("join").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("退出").to_string()),
                                    serde_json::Value::String(("leave").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("状態").to_string()),
                                    serde_json::Value::String(("status").to_string()),
                                )),
                            )
                            .unwrap(),
                        ]),
                    )
                    .unwrap(),
                ),
                (
                    ("music").to_string(),
                    serde_json::to_value(
                        &(vec![
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("音楽操作パネル").to_string()),
                                    serde_json::Value::String(("music_panel").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("プレイリスト管理").to_string()),
                                    serde_json::Value::String(("music_playlist").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("立体音響設定").to_string()),
                                    serde_json::Value::String(("music_spatial").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("自動再生・再生履歴管理").to_string(),
                                    ),
                                    serde_json::Value::String(("music_autoplay").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("キュー表示").to_string()),
                                    serde_json::Value::String(("music_queue").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("楽曲検索・追加").to_string()),
                                    serde_json::Value::String(("music_search").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("音声ファイルID一覧").to_string()),
                                    serde_json::Value::String(("music_files").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("ラジオ").to_string()),
                                    serde_json::Value::String(("radio_panel").to_string()),
                                )),
                            )
                            .unwrap(),
                        ]),
                    )
                    .unwrap(),
                ),
                (
                    ("studio").to_string(),
                    serde_json::to_value(
                        &((({
                            let __t = ((
                                ("開始".to_string(), "start".to_string()),
                                ("停止".to_string(), "stop".to_string()),
                                ("状態".to_string(), "status".to_string()),
                                ("音程解析".to_string(), "pitch".to_string()),
                            ));
                            vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()]
                                .into_iter()
                        }
                        .filter_map(|__comp_item| {
                            let (label, value) = __comp_item.clone();
                            Some((format!("録音: {}", label), format!("record_{}", value)))
                        })
                        .collect::<Vec<_>>())
                        .iter()
                        .cloned()
                        .chain(
                            ({
                                let __t = ((
                                    ("開始".to_string(), "start".to_string()),
                                    ("停止".to_string(), "stop".to_string()),
                                    ("状態".to_string(), "status".to_string()),
                                    ("遅延変更".to_string(), "delay".to_string()),
                                ));
                                vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()]
                                    .into_iter()
                            }
                            .filter_map(|__comp_item| {
                                let (label, value) = __comp_item.clone();
                                Some((format!("やまびこ: {}", label), format!("echo_{}", value)))
                            })
                            .collect::<Vec<_>>())
                            .iter()
                            .cloned(),
                        )
                        .collect::<Vec<_>>())
                        .iter()
                        .cloned()
                        .chain(
                            (vec![
                                (
                                    ("文字起こし: 開始").to_string(),
                                    "transcribe_start".to_string(),
                                ),
                                (
                                    ("文字起こし: 停止").to_string(),
                                    "transcribe_stop".to_string(),
                                ),
                                (("カラオケ: 開始").to_string(), "karaoke_start".to_string()),
                                (("カラオケ: 停止").to_string(), "karaoke_stop".to_string()),
                                (("カラオケ: 採点").to_string(), "karaoke_score".to_string()),
                            ])
                            .iter()
                            .cloned(),
                        )
                        .collect::<Vec<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("effects").to_string(),
                    serde_json::to_value(
                        &(vec![
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("開始").to_string()),
                                    serde_json::Value::String(("changer_start").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("停止").to_string()),
                                    serde_json::Value::String(("changer_stop").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("状態/設定").to_string()),
                                    serde_json::Value::String(("changer_status").to_string()),
                                )),
                            )
                            .unwrap(),
                        ]),
                    )
                    .unwrap(),
                ),
                (
                    ("gvc_rooms").to_string(),
                    serde_json::to_value(
                        &(vec![
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("グローバルVC: 開始/参加").to_string(),
                                    ),
                                    serde_json::Value::String(("global_start").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("グローバルVC: 終了/退出").to_string(),
                                    ),
                                    serde_json::Value::String(("global_stop").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("ルーム一覧（参加ボタン付き）").to_string(),
                                    ),
                                    serde_json::Value::String(("gvc_room_list").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("メンバー確認").to_string()),
                                    serde_json::Value::String(("gvc_members").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("ルーム作成").to_string()),
                                    serde_json::Value::String(("gvc_room_create").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("常設ルームのテーマ変更").to_string(),
                                    ),
                                    serde_json::Value::String(("gvc_room_theme").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("ルーム情報").to_string()),
                                    serde_json::Value::String(("gvc_room_info").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("ルーム削除").to_string()),
                                    serde_json::Value::String(("gvc_room_delete").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("言語設定").to_string()),
                                    serde_json::Value::String(("gvc_lang_setting").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("グロチャ: 接続（このチャンネル）").to_string(),
                                    ),
                                    serde_json::Value::String(("gvc_chat_connect").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("グロチャ: 接続解除（このチャンネル）").to_string(),
                                    ),
                                    serde_json::Value::String(("gvc_chat_disconnect").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("グロチャ自動接続設定").to_string()),
                                    serde_json::Value::String(("gvc_auto_connect").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("ランダム通話: 開始/参加").to_string(),
                                    ),
                                    serde_json::Value::String(("match_start").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("ランダム通話: 終了/退出").to_string(),
                                    ),
                                    serde_json::Value::String(("match_stop").to_string()),
                                )),
                            )
                            .unwrap(),
                        ]),
                    )
                    .unwrap(),
                ),
                (
                    ("tts").to_string(),
                    serde_json::to_value(
                        &(vec![
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("読み上げ: 開始（このチャンネルを読む）").to_string(),
                                    ),
                                    serde_json::Value::String(("tts_start").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("読み上げ: 停止").to_string()),
                                    serde_json::Value::String(("tts_stop").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("読み上げ: 話者・ピッチ・話速の設定").to_string(),
                                    ),
                                    serde_json::Value::String(("tts_config").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("読み上げ: 1回だけ読む").to_string(),
                                    ),
                                    serde_json::Value::String(("tts_say").to_string()),
                                )),
                            )
                            .unwrap(),
                        ]),
                    )
                    .unwrap(),
                ),
                (
                    ("trigger").to_string(),
                    serde_json::to_value(
                        &(vec![
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(
                                        ("トリガー登録（このチャンネルの音声から選ぶ）")
                                            .to_string(),
                                    ),
                                    serde_json::Value::String(("trigger_register").to_string()),
                                )),
                            )
                            .unwrap(),
                            serde_json::to_value(
                                &((
                                    serde_json::Value::String(("トリガー一覧・削除").to_string()),
                                    serde_json::Value::String(("trigger_panel").to_string()),
                                )),
                            )
                            .unwrap(),
                        ]),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub const VC_GENRE_ALIASES: &[(&str, &str)] = &[("community", "gvc_rooms")];

pub fn vc_genre_for_action(value: String) -> Option<String> {
    for (genre, items) in __data_VOICE_ACTIONS_BY_GENRE().as_object().unwrap().iter() {
        if {
            let __v = (items);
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
        .any(|(_label, item_value)| item_value == value)
        {
            return Some(genre.to_string());
        }
    }
    {
        None
    }
}

pub const GVC_ROOM_FORMS: &[(&str, (&str, &[(&str, &str, i64, bool, &str)]))] = &[
    (
        "gvc_room_create",
        (
            "グローバルVCルームを作成",
            &[
                ("name", "ルーム名", 100, true, ""),
                ("max", "最大参加サーバー数（0=無制限）", 4, false, "0"),
                ("password", "パスワード（入力すると非公開）", 100, false, ""),
                ("desc", "説明（任意）", 200, false, ""),
                ("theme", "テーマ（任意・空欄でテーマなし）", 100, false, ""),
            ],
        ),
    ),
    (
        "gvc_room_theme",
        (
            "常設ルームのテーマ変更（Bot管理者用）",
            &[
                ("name", "ルーム名", 100, true, ""),
                (
                    "theme",
                    "テーマ（「自動」で日替わり・「なし」でテーマなし）",
                    100,
                    true,
                    "",
                ),
            ],
        ),
    ),
    (
        "gvc_room_info",
        ("ルーム情報を表示", &[("name", "ルーム名", 100, true, "")]),
    ),
    (
        "gvc_room_delete",
        ("ルームを削除", &[("name", "ルーム名", 100, true, "")]),
    ),
    (
        "gvc_lang_setting",
        ("GVCの表示言語", &[("lang", "表示言語", 10, false, "")]),
    ),
    (
        "gvc_chat_connect",
        (
            "グロチャに接続（このチャンネル）",
            &[
                ("name", "ルーム名", 100, true, ""),
                ("password", "パスワード（非公開ルームのみ）", 100, false, ""),
            ],
        ),
    ),
    (
        "gvc_auto_connect",
        (
            "グロチャ自動接続設定",
            &[("name", "ルーム名", 100, true, "")],
        ),
    ),
];

pub const LAZY_EXTENSIONS: &[(&str, &str)] = &[("transcribe", "vc"), ("radio", "vc")];

pub const COGS: &[(&str, &str)] = &[
    ("music", "VoiceCog"),
    ("record", "RecordingCog"),
    ("transcribe", "TranscriptionCog"),
    ("karaoke", "KaraokeCog"),
    ("changer", "VoiceChangerCog"),
    ("match", "SaitoRelay"),
    ("global", "GlobalVCCog"),
    ("tts", "TTSCog"),
    ("radio", "RadioCog"),
];

pub fn format_elapsed(mut seconds: f64) -> String {
    seconds = ((std::cmp::max(0, ((seconds) as i64))) as f64);
    let (mut hours, mut rest) = __xlate_divmod_i64(seconds, 3600);
    let (mut minutes, mut secs) = __xlate_divmod_i64(rest, 60);
    if (hours != 0) {
        return format!("{}時間{}分", hours, minutes);
    }
    if (minutes != 0) {
        return format!("{}分{}秒", minutes, secs);
    }
    format!("{}秒", secs)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    // UNIMPLEMENTED: import `encodec` has no Rust mapping (core/vc/common.py:31:4)
                    // UNIMPLEMENTED: import `soundfile` has no Rust mapping (core/vc/common.py:32:4)
                    // UNIMPLEMENTED: import `torch` has no Rust mapping (core/vc/common.py:33:4)
                    torch.set_num_threads(std::cmp::min(4, os.cpu_count() || (4 != 0)));
                    let mut VOICE_TRIGGER_AVAILABLE = true;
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
                                || -> Option<()> {
                                    let mut encodec = ();
                                    let mut sf = ();
                                    let mut torch = ();
                                    let mut VOICE_TRIGGER_AVAILABLE = false;
                                    __XlateLogger::new("core.vc.common").warning(&format!("{}", "EnCodec/torch/soundfile を読み込めなかったため、音声トリガー機能は無効になります"));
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
                return;
            }
        }
        let mut GVC_ROOM_ACTIONS = {
            let mut __star_4: std::collections::HashSet<serde_json::Value> =
                std::collections::HashSet::new();
            __star_4.insert(serde_json::Value::String(("gvc_room_list").to_string()));
            __star_4.insert(serde_json::Value::String(("gvc_members").to_string()));
            __star_4.insert(serde_json::Value::String(
                ("gvc_chat_disconnect").to_string(),
            ));
            __star_4.extend(
                (GVC_ROOM_FORMS)
                    .iter()
                    .cloned()
                    .map(|__se| serde_json::to_value(&(__se)).unwrap()),
            );
            __star_4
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
