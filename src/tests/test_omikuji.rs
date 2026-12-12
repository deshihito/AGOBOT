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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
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

#[derive(Debug)]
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
            __XlatePyVal::Int((F.RANK_WEIGHTS.iter().cloned().sum::<i64>()) as i128),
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
            (1, "大吉".to_string()),
            (12, "大吉".to_string()),
            (13, "中吉".to_string()),
            (30, "中吉".to_string()),
            (31, "小吉".to_string()),
            (46, "小吉".to_string()),
            (47, "吉".to_string()),
            (66, "吉".to_string()),
            (67, "半吉".to_string()),
            (72, "半吉".to_string()),
            (73, "末吉".to_string()),
            (81, "末吉".to_string()),
            (82, "末小吉".to_string()),
            (84, "末小吉".to_string()),
            (85, "凶".to_string()),
            (92, "凶".to_string()),
            (93, "小凶".to_string()),
            (95, "小凶".to_string()),
            (96, "半凶".to_string()),
            (97, "半凶".to_string()),
            (98, "末凶".to_string()),
            (99, "末凶".to_string()),
            (100, "大凶".to_string()),
        ];
        for (roll, expected) in boundaries {
            let __ut_label_1 = vec![format!(
                "roll={}",
                __xlate_py_repr(&__XlatePyVal::Int((roll) as i128))
            )]
            .join(", ");
            let __ut_res_0 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::fortunes::pick_rank(
                            _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                            "normal".to_string(),
                        ))
                        .to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_0 {
                if __kind == "AssertionError" {
                    self.__base.sub_failures.push((__ut_label_1, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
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
            for (name, texts) in F
                .ITEM_FORTUNES
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone()
                .iter()
            {
                for text in texts {
                    __xlate_assert_cmp(
                        __XlatePyVal::Int(((text).chars().count() as i64) as i128),
                        __XlatePyVal::Int((15) as i128),
                        "less_equal",
                        self.__base.long_message,
                        Some(format!("{}", (rank, name, text))),
                    );
                }
            }
            for (kami, shimo) in F
                .WAKA
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone()
            {
                for part in {
                    let __t = ((kami, shimo));
                    vec![__t.0.clone(), __t.1.clone()].into_iter()
                } {
                    let mut visible = part.replace(&" ", &"").replace(&"　", &"");
                    __xlate_assert_cmp(
                        __XlatePyVal::Int(((visible).chars().count() as i64) as i128),
                        __XlatePyVal::Int((16) as i128),
                        "less_equal",
                        self.__base.long_message,
                        Some(format!("{}", (rank, part))),
                    );
                }
            }
            for summary in F
                .SUMMARIES
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone()
            {
                __xlate_assert_cmp(
                    __XlatePyVal::Int(((summary).chars().count() as i64) as i128),
                    __XlatePyVal::Int((45) as i128),
                    "less_equal",
                    self.__base.long_message,
                    Some(format!("{}", (rank, summary))),
                );
            }
        }
    }
    pub fn test_bad_ranks_have_no_contradictory_texts(&mut self) {
        let mut bad_ranks = (
            "凶".to_string(),
            "小凶".to_string(),
            "半凶".to_string(),
            "末凶".to_string(),
            "大凶".to_string(),
        );
        for rank in {
            let __t = (bad_ranks);
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
            ]
            .into_iter()
        } {
            for (name, texts) in F
                .ITEM_FORTUNES
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone()
                .iter()
            {
                for text in texts {
                    __xlate_assert_not_in(
                        __XlatePyVal::Str(("絶好").to_string()),
                        __XlatePyVal::Str((text).to_string()),
                        self.__base.long_message,
                        Some(format!("{}", (rank, name, text))),
                    );
                    __xlate_assert_not_in(
                        __XlatePyVal::Str(("大いに良し").to_string()),
                        __XlatePyVal::Str((text).to_string()),
                        self.__base.long_message,
                        Some(format!("{}", (rank, name, text))),
                    );
                    __xlate_assert_not_in(
                        __XlatePyVal::Str(("大いに利").to_string()),
                        __XlatePyVal::Str((text).to_string()),
                        self.__base.long_message,
                        Some(format!("{}", (rank, name, text))),
                    );
                }
            }
            __xlate_assert_not_in(
                __XlatePyVal::Str(("叶う").to_string()),
                __XlatePyVal::Str(
                    (__xlate_index(
                        &__xlate_index(
                            &F.ITEM_FORTUNES
                                .get(&rank)
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                                .clone()
                                .get("願望")
                                .unwrap_or_else(|| {
                                    __xlate_raise("KeyError", format!("{:?}", "願望"))
                                })
                                .clone(),
                            0 as i64,
                        )
                        .split(&"。")
                        .map(|__s| __s.to_string())
                        .collect::<Vec<String>>(),
                        0 as i64,
                    )
                    .replace(&"叶わない", &"")
                    .replace(&"叶い難い", &""))
                    .to_string(),
                ),
                self.__base.long_message,
                Some(format!("{}", (rank, "願望".to_string()))),
            );
        }
    }
    pub fn test_daikichi_has_no_negative_texts(&mut self) {
        let mut negatives = (
            "叶わない".to_string(),
            "来ない".to_string(),
            "出ない".to_string(),
            "控えよ".to_string(),
            "諦め".to_string(),
        );
        for (name, texts) in F
            .ITEM_FORTUNES
            .get("大吉")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "大吉")))
            .clone()
            .iter()
        {
            for text in texts {
                for word in {
                    let __t = (negatives);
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
                        __XlatePyVal::Str((word).to_string()),
                        __XlatePyVal::Str((text).to_string()),
                        self.__base.long_message,
                        Some(format!("{}", (name, text))),
                    );
                }
            }
        }
    }
}

pub struct DailyFixTest {
    pub __base: __XlateTestCase,
    pub _tmp: __XlateTempDir,
    pub store: OmikujiStore,
}
impl DailyFixTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            store: crate::core::general::omikuji::store::OmikujiStore::new(serde_json::Value::Null),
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
                        "test_same_day_same_result" => __xlate_catch(|| {
                            self.test_same_day_same_result();
                        }),
                        "test_next_day_redraws" => __xlate_catch(|| {
                            self.test_next_day_redraws();
                        }),
                        "test_users_are_independent" => __xlate_catch(|| {
                            self.test_users_are_independent();
                        }),
                        "test_seeded_draw_is_deterministic" => __xlate_catch(|| {
                            self.test_seeded_draw_is_deterministic();
                        }),
                        "test_store_survives_reload" => __xlate_catch(|| {
                            self.test_store_survives_reload();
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
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        self.store = OmikujiStore::new(
            serde_json::to_value(
                &(std::path::PathBuf::from(&self._tmp.name())
                    .join(&"omikuji.json")
                    .to_string_lossy()
                    .into_owned()),
            )
            .unwrap(),
        );
    }
    pub fn tearDown(&mut self) {
        self._tmp.cleanup();
    }
    pub fn test_same_day_same_result(&mut self) {
        let (mut first, mut created1) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let (mut second, mut created2) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        __xlate_assert_true(
            __XlatePyVal::Bool((created1)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Bool((created2)),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_next_day_redraws(&mut self) {
        let (mut _first, _) = self
            .store
            .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let (mut _second, mut created) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-10".to_string()));
        __xlate_assert_true(
            __XlatePyVal::Bool((created)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_users_are_independent(&mut self) {
        let (mut _a, mut created_a) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let (mut _b, mut created_b) =
            self.store
                .get_or_draw(111, 333, Some("2026-11-09".to_string()));
        let (mut _c, mut created_c) =
            self.store
                .get_or_draw(999, 222, Some("2026-11-09".to_string()));
        __xlate_assert_true(
            __XlatePyVal::Bool((created_a && created_b && created_c)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_seeded_draw_is_deterministic(&mut self) {
        let mut a = crate::core::general::omikuji::fortunes::draw_fortune(
            crate::core::general::omikuji::fortunes::seeded_rng(1, 2, "2026-11-09".to_string()),
        );
        let mut b = crate::core::general::omikuji::fortunes::draw_fortune(
            crate::core::general::omikuji::fortunes::seeded_rng(1, 2, "2026-11-09".to_string()),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        __xlate_assert_true(
            __XlatePyVal::Bool(
                ({
                    let __cmp_2 = a.number;
                    (1 <= __cmp_2) && (__cmp_2 <= 100)
                }),
            ),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_store_survives_reload(&mut self) {
        let (mut first, _) = self
            .store
            .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let mut reloaded = OmikujiStore::new(
            serde_json::to_value(
                &(std::path::PathBuf::from(&self._tmp.name())
                    .join(&"omikuji.json")
                    .to_string_lossy()
                    .into_owned()),
            )
            .unwrap(),
        );
        let (mut second, mut created) =
            reloaded.get_or_draw(111, 222, Some("2026-11-09".to_string()));
        __xlate_assert_false(
            __XlatePyVal::Bool((created)),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

pub struct UnlimitedUserTest {
    pub __base: __XlateTestCase,
    pub _tmp: __XlateTempDir,
    pub path: String,
    pub store: OmikujiStore,
}
impl UnlimitedUserTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            path: String::new(),
            store: crate::core::general::omikuji::store::OmikujiStore::new(serde_json::Value::Null),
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
                        "test_exempt_id_is_registered" => __xlate_catch(|| {
                            self.test_exempt_id_is_registered();
                        }),
                        "test_exempt_user_is_never_fixed_within_a_day" => __xlate_catch(|| {
                            self.test_exempt_user_is_never_fixed_within_a_day();
                        }),
                        "test_exempt_draws_vary" => __xlate_catch(|| {
                            self.test_exempt_draws_vary();
                        }),
                        "test_normal_user_stays_fixed_in_same_store" => __xlate_catch(|| {
                            self.test_normal_user_stays_fixed_in_same_store();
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
    pub const EXEMPT_ID: i64 = 1320705325686587408;
    pub fn setUp(&mut self) {
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        self.path = std::path::PathBuf::from(&self._tmp.name())
            .join(&"omikuji.json")
            .to_string_lossy()
            .into_owned();
        self.store = OmikujiStore::new(serde_json::to_value(&(self.path)).unwrap());
    }
    pub fn tearDown(&mut self) {
        self._tmp.cleanup();
    }
    pub fn test_exempt_id_is_registered(&mut self) {
        use crate::core::general::omikuji::store::is_unlimited_user;
        // UNIMPLEMENTED: project import `core.general.omikuji.store` has unresolved symbol(s): UNLIMITED_USER_IDS (tests/test_omikuji.py:162:8)
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        __xlate_assert_true(
            __XlatePyVal::Bool((is_unlimited_user(UnlimitedUserTest::EXEMPT_ID))),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Bool((is_unlimited_user(222))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_exempt_user_is_never_fixed_within_a_day(&mut self) {
        for _ in 0..3 {
            let (mut _fortune, mut created) = self.store.get_or_draw(
                111,
                UnlimitedUserTest::EXEMPT_ID,
                Some("2026-11-09".to_string()),
            );
            __xlate_assert_true(
                __XlatePyVal::Bool((created)),
                self.__base.long_message,
                None,
            );
        }
        let mut reloaded = OmikujiStore::new(serde_json::to_value(&(self.path)).unwrap());
        let (mut _fortune, mut created) = reloaded.get_or_draw(
            111,
            UnlimitedUserTest::EXEMPT_ID,
            Some("2026-11-09".to_string()),
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((created)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_exempt_draws_vary(&mut self) {
        let mut results = std::collections::HashSet::new();
        for _ in 0..30 {
            let (mut fortune, mut _created) = self.store.get_or_draw(
                111,
                UnlimitedUserTest::EXEMPT_ID,
                Some("2026-11-09".to_string()),
            );
            {
                results.insert((fortune.rank, fortune.number));
            };
        }
        __xlate_assert_cmp(
            __XlatePyVal::Int(((results).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            "greater",
            self.__base.long_message,
            None,
        );
    }
    pub fn test_normal_user_stays_fixed_in_same_store(&mut self) {
        let (mut first, mut created1) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let (mut second, mut created2) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        __xlate_assert_true(
            __XlatePyVal::Bool((created1)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Bool((created2)),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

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
            (1, ("一").to_string()),
            (7, ("七").to_string()),
            (10, ("十").to_string()),
            (11, ("十一").to_string()),
            (20, ("二十").to_string()),
            (23, ("二十三").to_string()),
            (99, ("九十九").to_string()),
            (100, ("百").to_string()),
        ]);
        for (number, expected) in cases.iter() {
            let __ut_label_4 = vec![format!(
                "number={}",
                __xlate_py_repr(&__XlatePyVal::Int((number) as i128))
            )]
            .join(", ");
            let __ut_res_3 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::render::kanji_number(number)).to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_3 {
                if __kind == "AssertionError" {
                    self.__base.sub_failures.push((__ut_label_4, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_render_every_rank(&mut self) {
        for rank in F.RANKS {
            let mut pools = F
                .ITEM_FORTUNES
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone();
            let mut fortune = crate::core::general::omikuji::fortunes::Fortune::new(
                100,
                rank,
                __xlate_index(
                    &F.WAKA
                        .get(&rank)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                        .clone(),
                    0 as i64,
                ),
                __xlate_index(
                    &F.SUMMARIES
                        .get(&rank)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                        .clone(),
                    0 as i64,
                ),
                F.ITEMS
                    .iter()
                    .cloned()
                    .map(|name| {
                        (
                            name.clone(),
                            __xlate_index(
                                &pools
                                    .get(&name)
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("{:?}", name))
                                    })
                                    .clone(),
                                0 as i64,
                            ),
                        )
                    })
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>(),
                "normal".to_string(),
            );
            let mut data = crate::core::general::omikuji::render::render_omikuji_png(fortune);
            // UNIMPLEMENTED: variable(s) assigned inside `with self.subTest` (img) escape into enclosing scope (tests/test_omikuji.py:212:12)
        }
    }
    pub fn test_longest_items_do_not_reach_footer(&mut self) {
        let mut pools = F
            .ITEM_FORTUNES
            .get("大凶")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "大凶")))
            .clone();
        let mut fortune = crate::core::general::omikuji::fortunes::Fortune::new(
            23,
            "大凶".to_string(),
            __xlate_index(
                &F.WAKA
                    .get("大凶")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "大凶")))
                    .clone(),
                0 as i64,
            ),
            __xlate_index(
                &F.SUMMARIES
                    .get("大凶")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "大凶")))
                    .clone(),
                0 as i64,
            ),
            F.ITEMS
                .iter()
                .cloned()
                .map(|name| {
                    (
                        name.clone(),
                        max(pools
                            .get(&name)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", name)))
                            .clone()),
                    )
                })
                .iter()
                .cloned()
                .collect::<Vec<_>>(),
            "normal".to_string(),
        );
        let mut img = Image
            .open(__XlateBytesIO::new(
                crate::core::general::omikuji::render::render_omikuji_png(fortune),
            ))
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
    pub _tmp: __XlateTempDir,
    pub now: Vec<f64>,
    pub cog: Option<Value>,
}
impl TriggerTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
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
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        // UNIMPLEMENTED: project import `core.general.omikuji.cog` has unresolved symbol(s): OmikujiCog (tests/test_omikuji.py:257:8)
        self.now = vec![1000.0];
        self.cog = Some(serde_json::to_value(&(OmikujiCog())).unwrap());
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
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((replies).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("file").to_string()),
            __XlatePyVal::Str((__xlate_index(&replies, 0 as i64)).to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_bot_fixer_blocked_guild_does_not_trigger(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", false, (), false);
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_omikuji.py:282:8)
        guard.assert_awaited_once();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_6| __XlatePyVal::Str((__pyv_6).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_non_ja_guild_does_not_trigger(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", false, (), false);
        (self._dispatch(message, "en".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_8| __XlatePyVal::Str((__pyv_8).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_bot_author_does_not_trigger(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", true, (), false);
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_10| __XlatePyVal::Str((__pyv_10).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_webhook_does_not_trigger(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", false, 999, false);
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_12| __XlatePyVal::Str((__pyv_12).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_dm_does_not_trigger(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "おみくじ引きたい", false, (), true);
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_14| __XlatePyVal::Str((__pyv_14).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_no_trigger_phrase_no_post(&mut self) {
        let (mut message, mut replies) = _fake_message(111, 222, "こんにちは", false, (), false);
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_16| __XlatePyVal::Str((__pyv_16).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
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
        (self._dispatch(message, "ja".to_string())).await;
        (self._dispatch(message, "ja".to_string())).await;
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
        (self._dispatch(message, "ja".to_string())).await;
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((replies).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_index(&self.now, 0 as i64) += ((31) as f64);
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((replies).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        let mut first_bytes = __xlate_str_index(&__xlate_index(&replies, 0 as i64), "file" as i64)
            .fp
            .getvalue();
        let mut second_bytes = __xlate_str_index(&__xlate_index(&replies, 1 as i64), "file" as i64)
            .fp
            .getvalue();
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
        let mut tmp = __XlateTempDir::new(None, None, None, false, true);
        todo!("UNIMPLEMENTED: addCleanup: addCleanup callable form is unsupported");
        let mut cog = OmikujiCog();
        let mut sent = vec![];
        #[derive(Clone, Debug)]
        pub struct _Response {}
        impl _Response {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub async fn send_message(&self, args: Vec<Value>, kwargs: HashMap<String, Value>) {
                if !(args).is_empty() {
                    kwargs.insert("content".to_string(), __xlate_index(&args, 0 as i64));
                }
                sent.push(kwargs.clone());
            }
        }
        let mut interaction = __XlateNamespace::new(vec![
            (
                "guild_id".to_string(),
                serde_json::to_value(&(111)).unwrap(),
            ),
            (
                "user".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![
                        ("id".to_string(), serde_json::to_value(&(222)).unwrap()),
                        (
                            "display_name".to_string(),
                            serde_json::to_value(&("テスト")).unwrap(),
                        ),
                    ])),
                )
                .unwrap(),
            ),
            (
                "response".to_string(),
                serde_json::to_value(&(_Response())).unwrap(),
            ),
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
        let mut tmp = __XlateTempDir::new(None, None, None, false, true);
        todo!("UNIMPLEMENTED: addCleanup: addCleanup callable form is unsupported");
        let mut cog = OmikujiCog();
        let mut sent = vec![];
        #[derive(Clone, Debug)]
        pub struct _Response {}
        impl _Response {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub async fn send_message(&self, args: Vec<Value>, kwargs: HashMap<String, Value>) {
                if !(args).is_empty() {
                    kwargs.insert("content".to_string(), __xlate_index(&args, 0 as i64));
                }
                sent.push(kwargs.clone());
            }
        }
        let mut interaction = __XlateNamespace::new(vec![
            (
                "guild_id".to_string(),
                serde_json::to_value(&(111)).unwrap(),
            ),
            (
                "user".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![
                        (
                            "id".to_string(),
                            serde_json::to_value(&(1320705325686587408)).unwrap(),
                        ),
                        (
                            "display_name".to_string(),
                            serde_json::to_value(&("本人")).unwrap(),
                        ),
                    ])),
                )
                .unwrap(),
            ),
            (
                "response".to_string(),
                serde_json::to_value(&(_Response())).unwrap(),
            ),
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
        __xlate_assert_eq(
            __XlatePyVal::List(
                (F.FORMATS)
                    .iter()
                    .map(|__pyv_18| __XlatePyVal::Str((__pyv_18).to_string()))
                    .collect(),
            ),
            __XlatePyVal::Tuple(vec![
                __XlatePyVal::Str(("normal").to_string()),
                __XlatePyVal::Str(("luxury").to_string()),
                __XlatePyVal::Str(("spicy").to_string()),
                __XlatePyVal::Str(("gaming").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((F.FORMAT_WEIGHTS).len() as i64) as i128),
            __XlatePyVal::Int(((F.FORMATS).len() as i64) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((F.FORMAT_WEIGHTS.iter().cloned().sum::<i64>()) as i128),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_format_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "normal".to_string()),
            (55, "normal".to_string()),
            (56, "luxury".to_string()),
            (70, "luxury".to_string()),
            (71, "spicy".to_string()),
            (95, "spicy".to_string()),
            (96, "gaming".to_string()),
            (100, "gaming".to_string()),
        ];
        for (roll, expected) in boundaries {
            let __ut_label_20 = vec![format!(
                "roll={}",
                __xlate_py_repr(&__XlatePyVal::Int((roll) as i128))
            )]
            .join(", ");
            let __ut_res_19 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::fortunes::pick_format(_FixedRoll::new(
                            serde_json::to_value(&(roll)).unwrap(),
                        )))
                        .to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_19 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_20, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_each_format_rank_table_sums_to_100(&mut self) {
        __xlate_assert_eq(
            __xlate_py_set_of(__XlatePyVal::Dict(
                (F.FORMAT_RANK_WEIGHTS)
                    .iter()
                    .map(|(__pyk_24, __pyv_25)| {
                        (
                            __XlatePyVal::Str((__pyk_24).to_string()),
                            __XlatePyVal::List(
                                (__pyv_25)
                                    .iter()
                                    .map(|__pyv_26| __XlatePyVal::Int((*(__pyv_26)) as i128))
                                    .collect(),
                            ),
                        )
                    })
                    .collect(),
            )),
            __xlate_py_set_of(__XlatePyVal::List(
                (F.FORMATS)
                    .iter()
                    .map(|__pyv_28| __XlatePyVal::Str((__pyv_28).to_string()))
                    .collect(),
            )),
            self.__base.long_message,
            None,
        );
        for fmt in F.FORMATS {
            let mut weights = F
                .FORMAT_RANK_WEIGHTS
                .get(&fmt)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", fmt)))
                .clone();
            __xlate_assert_eq(
                __XlatePyVal::Int(((weights).len() as i64) as i128),
                __XlatePyVal::Int(((F.RANKS).len() as i64) as i128),
                self.__base.long_message,
                Some(format!("{}", fmt)),
            );
            __xlate_assert_eq(
                __XlatePyVal::Int((weights.iter().cloned().sum::<i64>()) as i128),
                __XlatePyVal::Int((100) as i128),
                self.__base.long_message,
                Some(format!("{}", fmt)),
            );
        }
        __xlate_assert_eq(
            __XlatePyVal::List(
                (F.FORMAT_RANK_WEIGHTS
                    .get("normal")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "normal")))
                    .clone())
                .iter()
                .map(|__pyv_29| __XlatePyVal::Int((*(__pyv_29)) as i128))
                .collect(),
            ),
            __XlatePyVal::List(
                (F.RANK_WEIGHTS)
                    .iter()
                    .map(|__pyv_31| __XlatePyVal::Int((*(__pyv_31)) as i128))
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_luxury_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉".to_string()),
            (22, "大吉".to_string()),
            (23, "中吉".to_string()),
            (44, "中吉".to_string()),
            (45, "小吉".to_string()),
            (62, "小吉".to_string()),
            (63, "吉".to_string()),
            (84, "吉".to_string()),
            (85, "半吉".to_string()),
            (89, "半吉".to_string()),
            (90, "末吉".to_string()),
            (95, "末吉".to_string()),
            (96, "末小吉".to_string()),
            (97, "末小吉".to_string()),
            (98, "凶".to_string()),
            (99, "凶".to_string()),
            (100, "小凶".to_string()),
        ];
        for (roll, expected) in boundaries {
            let __ut_label_33 = vec![format!(
                "roll={}",
                __xlate_py_repr(&__XlatePyVal::Int((roll) as i128))
            )]
            .join(", ");
            let __ut_res_32 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::fortunes::pick_rank(
                            _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                            "luxury".to_string(),
                        ))
                        .to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_32 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_33, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_luxury_never_picks_zero_weight_ranks(&mut self) {
        for roll in 1..101 {
            __xlate_assert_not_in(
                __XlatePyVal::Str(
                    (crate::core::general::omikuji::fortunes::pick_rank(
                        _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                        "luxury".to_string(),
                    ))
                    .to_string(),
                ),
                __XlatePyVal::Tuple(vec![
                    __XlatePyVal::Str(("半凶").to_string()),
                    __XlatePyVal::Str(("末凶").to_string()),
                    __XlatePyVal::Str(("大凶").to_string()),
                ]),
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_gaming_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉".to_string()),
            (18, "大吉".to_string()),
            (19, "中吉".to_string()),
            (38, "中吉".to_string()),
            (39, "小吉".to_string()),
            (54, "小吉".to_string()),
            (55, "吉".to_string()),
            (76, "吉".to_string()),
            (77, "半吉".to_string()),
            (82, "半吉".to_string()),
            (83, "末吉".to_string()),
            (90, "末吉".to_string()),
            (91, "末小吉".to_string()),
            (93, "末小吉".to_string()),
            (94, "凶".to_string()),
            (97, "凶".to_string()),
            (98, "小凶".to_string()),
            (99, "半凶".to_string()),
            (100, "大凶".to_string()),
        ];
        for (roll, expected) in boundaries {
            let __ut_label_35 = vec![format!(
                "roll={}",
                __xlate_py_repr(&__XlatePyVal::Int((roll) as i128))
            )]
            .join(", ");
            let __ut_res_34 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::fortunes::pick_rank(
                            _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                            "gaming".to_string(),
                        ))
                        .to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_34 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_35, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_gaming_never_picks_suekyou(&mut self) {
        for roll in 1..101 {
            __xlate_assert_ne(
                __XlatePyVal::Str(
                    (crate::core::general::omikuji::fortunes::pick_rank(
                        _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                        "gaming".to_string(),
                    ))
                    .to_string(),
                ),
                __XlatePyVal::Str(("末凶").to_string()),
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_spicy_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉".to_string()),
            (4, "大吉".to_string()),
            (5, "中吉".to_string()),
            (12, "中吉".to_string()),
            (13, "小吉".to_string()),
            (22, "小吉".to_string()),
            (23, "吉".to_string()),
            (38, "吉".to_string()),
            (39, "半吉".to_string()),
            (46, "半吉".to_string()),
            (47, "末吉".to_string()),
            (58, "末吉".to_string()),
            (59, "末小吉".to_string()),
            (64, "末小吉".to_string()),
            (65, "凶".to_string()),
            (80, "凶".to_string()),
            (81, "小凶".to_string()),
            (87, "小凶".to_string()),
            (88, "半凶".to_string()),
            (92, "半凶".to_string()),
            (93, "末凶".to_string()),
            (96, "末凶".to_string()),
            (97, "大凶".to_string()),
            (100, "大凶".to_string()),
        ];
        for (roll, expected) in boundaries {
            let __ut_label_37 = vec![format!(
                "roll={}",
                __xlate_py_repr(&__XlatePyVal::Int((roll) as i128))
            )]
            .join(", ");
            let __ut_res_36 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::fortunes::pick_rank(
                            _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                            "spicy".to_string(),
                        ))
                        .to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_36 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_37, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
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
        let mut fortune = crate::core::general::omikuji::fortunes::draw_fortune(
            crate::core::general::omikuji::fortunes::seeded_rng(1, 2, "2026-11-09".to_string()),
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
    }
    pub fn test_seeded_draws_cover_all_formats(&mut self) {
        let mut seen = (0..300)
            .collect::<Vec<i64>>()
            .iter()
            .map(|user| {
                crate::core::general::omikuji::fortunes::draw_fortune(
                    crate::core::general::omikuji::fortunes::seeded_rng(
                        1,
                        *user,
                        "2026-11-09".to_string(),
                    ),
                )
                .format
            })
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

pub struct FormatDailyFixTest {
    pub __base: __XlateTestCase,
    pub _tmp: __XlateTempDir,
    pub path: String,
    pub store: OmikujiStore,
}
impl FormatDailyFixTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            path: String::new(),
            store: crate::core::general::omikuji::store::OmikujiStore::new(serde_json::Value::Null),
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
                        "test_format_is_fixed_within_a_day" => __xlate_catch(|| {
                            self.test_format_is_fixed_within_a_day();
                        }),
                        "test_unlimited_user_redraws_format_too" => __xlate_catch(|| {
                            self.test_unlimited_user_redraws_format_too();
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
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        self.path = std::path::PathBuf::from(&self._tmp.name())
            .join(&"omikuji.json")
            .to_string_lossy()
            .into_owned();
        self.store = OmikujiStore::new(serde_json::to_value(&(self.path)).unwrap());
    }
    pub fn tearDown(&mut self) {
        self._tmp.cleanup();
    }
    pub fn test_format_is_fixed_within_a_day(&mut self) {
        let (mut first, _) = self
            .store
            .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let (mut second, mut created) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        __xlate_assert_false(
            __XlatePyVal::Bool((created)),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        let mut reloaded = OmikujiStore::new(serde_json::to_value(&(self.path)).unwrap());
        let (mut third, mut created3) =
            reloaded.get_or_draw(111, 222, Some("2026-11-09".to_string()));
        __xlate_assert_false(
            __XlatePyVal::Bool((created3)),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_unlimited_user_redraws_format_too(&mut self) {
        let mut formats = std::collections::HashSet::new();
        for _ in 0..60 {
            let (mut fortune, mut _created) =
                self.store
                    .get_or_draw(111, 1320705325686587408, Some("2026-11-09".to_string()));
            {
                formats.insert(fortune.format);
            };
        }
        __xlate_assert_cmp(
            __XlatePyVal::Int(((formats).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            "greater",
            self.__base.long_message,
            None,
        );
    }
}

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
        let mut expected_paper = serde_json::Value::Object(
            vec![
                (
                    ("normal").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::to_value(&(247)).unwrap(),
                            serde_json::to_value(&(242)).unwrap(),
                            serde_json::to_value(&(231)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("luxury").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::to_value(&(36)).unwrap(),
                            serde_json::to_value(&(28)).unwrap(),
                            serde_json::to_value(&(20)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("spicy").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::to_value(&(252)).unwrap(),
                            serde_json::to_value(&(252)).unwrap(),
                            serde_json::to_value(&(250)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("gaming").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::to_value(&(247)).unwrap(),
                            serde_json::to_value(&(242)).unwrap(),
                            serde_json::to_value(&(231)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        for fmt in F.FORMATS {
            for rank in {
                let __t = (("大吉".to_string(), "大凶".to_string()));
                vec![__t.0.clone(), __t.1.clone()].into_iter()
            } {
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
        let (mut data, mut filename) = crate::core::general::omikuji::render::render_omikuji_image(
            self._fortune("gaming", "大吉".to_string()),
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((filename).to_string()),
            __XlatePyVal::Str(("omikuji.gif").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((data.starts_with(&vec![71u8, 73u8, 70u8, 56u8]))),
            self.__base.long_message,
            None,
        );
        let mut img = Image.open(__XlateBytesIO::new(data));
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
        for fmt in {
            let __t = ((
                "normal".to_string(),
                "luxury".to_string(),
                "spicy".to_string(),
            ));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        } {
            let (mut data, mut filename) =
                crate::core::general::omikuji::render::render_omikuji_image(
                    self._fortune(fmt, "大吉".to_string()),
                );
            let __ut_label_39 = vec![format!(
                "format={}",
                __xlate_py_repr(&__XlatePyVal::Str((fmt).to_string()))
            )]
            .join(", ");
            let __ut_res_38 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str((filename).to_string()),
                    __XlatePyVal::Str(("omikuji.png").to_string()),
                    self.__base.long_message,
                    None,
                );
                __xlate_assert_true(
                    __XlatePyVal::Bool((data.starts_with(&vec![137u8, 80u8, 78u8, 71u8]))),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_38 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_39, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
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
        __xlate_assert_eq(
            __XlatePyVal::Str(
                ((GENERAL_GENRES
                    .iter()
                    .find(|(__k, _)| *__k == "fortune")
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "fortune"))))
                .0)
                    .to_string(),
            ),
            __XlatePyVal::Str(("占い").to_string()),
            self.__base.long_message,
            None,
        );
        let mut spec = crate::core::general::action_registry::default_registry()
            .get("general:omikuji".to_string(), { None });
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
        if !Vec::<String>::new().contains(&(ROOT)) {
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
                            "DailyFixTest",
                            &[
                                "test_next_day_redraws",
                                "test_same_day_same_result",
                                "test_seeded_draw_is_deterministic",
                                "test_store_survives_reload",
                                "test_users_are_independent",
                            ],
                        ),
                        (
                            "UnlimitedUserTest",
                            &[
                                "test_exempt_draws_vary",
                                "test_exempt_id_is_registered",
                                "test_exempt_user_is_never_fixed_within_a_day",
                                "test_normal_user_stays_fixed_in_same_store",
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
                            "FormatDailyFixTest",
                            &[
                                "test_format_is_fixed_within_a_day",
                                "test_unlimited_user_redraws_format_too",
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
                "DailyFixTest",
                "test_next_day_redraws",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "DailyFixTest",
                "test_same_day_same_result",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "DailyFixTest",
                "test_seeded_draw_is_deterministic",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "DailyFixTest",
                "test_store_survives_reload",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "DailyFixTest",
                "test_users_are_independent",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "DailyFixTest",
                        "test_next_day_redraws",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_next_day_redraws (tests.test_omikuji.DailyFixTest.test_next_day_redraws)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_next_day_redraws (tests.test_omikuji.DailyFixTest.test_next_day_redraws)", "tests.test_omikuji.DailyFixTest.test_next_day_redraws", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = DailyFixTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.DailyFixTest.test_next_day_redraws".to_string();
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
                                __ut_case.test_next_day_redraws();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_next_day_redraws (tests.test_omikuji.DailyFixTest.test_next_day_redraws)", "tests.test_omikuji.DailyFixTest.test_next_day_redraws", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "DailyFixTest",
                        "test_same_day_same_result",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_same_day_same_result (tests.test_omikuji.DailyFixTest.test_same_day_same_result)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_same_day_same_result (tests.test_omikuji.DailyFixTest.test_same_day_same_result)", "tests.test_omikuji.DailyFixTest.test_same_day_same_result", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = DailyFixTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.DailyFixTest.test_same_day_same_result".to_string();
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
                                __ut_case.test_same_day_same_result();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_same_day_same_result (tests.test_omikuji.DailyFixTest.test_same_day_same_result)", "tests.test_omikuji.DailyFixTest.test_same_day_same_result", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "DailyFixTest",
                        "test_seeded_draw_is_deterministic",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_seeded_draw_is_deterministic (tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_seeded_draw_is_deterministic (tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic)", "tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = DailyFixTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic"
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
                                __ut_case.test_seeded_draw_is_deterministic();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_seeded_draw_is_deterministic (tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic)", "tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "DailyFixTest",
                        "test_store_survives_reload",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_store_survives_reload (tests.test_omikuji.DailyFixTest.test_store_survives_reload)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_store_survives_reload (tests.test_omikuji.DailyFixTest.test_store_survives_reload)", "tests.test_omikuji.DailyFixTest.test_store_survives_reload", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = DailyFixTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.DailyFixTest.test_store_survives_reload"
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
                                __ut_case.test_store_survives_reload();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_store_survives_reload (tests.test_omikuji.DailyFixTest.test_store_survives_reload)", "tests.test_omikuji.DailyFixTest.test_store_survives_reload", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "DailyFixTest",
                        "test_users_are_independent",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_users_are_independent (tests.test_omikuji.DailyFixTest.test_users_are_independent)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_users_are_independent (tests.test_omikuji.DailyFixTest.test_users_are_independent)", "tests.test_omikuji.DailyFixTest.test_users_are_independent", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = DailyFixTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.DailyFixTest.test_users_are_independent"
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
                                __ut_case.test_users_are_independent();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_users_are_independent (tests.test_omikuji.DailyFixTest.test_users_are_independent)", "tests.test_omikuji.DailyFixTest.test_users_are_independent", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatDailyFixTest",
                "test_format_is_fixed_within_a_day",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatDailyFixTest",
                "test_unlimited_user_redraws_format_too",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatDailyFixTest",
                        "test_format_is_fixed_within_a_day",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_is_fixed_within_a_day (tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_is_fixed_within_a_day (tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day)", "tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatDailyFixTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day".to_string();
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
                                __ut_case.test_format_is_fixed_within_a_day();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_is_fixed_within_a_day (tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day)", "tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatDailyFixTest",
                        "test_unlimited_user_redraws_format_too",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unlimited_user_redraws_format_too (tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unlimited_user_redraws_format_too (tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too)", "tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatDailyFixTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too".to_string();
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
                                __ut_case.test_unlimited_user_redraws_format_too();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_unlimited_user_redraws_format_too (tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too)", "tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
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
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "UnlimitedUserTest",
                "test_exempt_draws_vary",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "UnlimitedUserTest",
                "test_exempt_id_is_registered",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "UnlimitedUserTest",
                "test_exempt_user_is_never_fixed_within_a_day",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "UnlimitedUserTest",
                "test_normal_user_stays_fixed_in_same_store",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "UnlimitedUserTest",
                        "test_exempt_draws_vary",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_exempt_draws_vary (tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_exempt_draws_vary (tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = UnlimitedUserTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary"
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
                                __ut_case.test_exempt_draws_vary();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_exempt_draws_vary (tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "UnlimitedUserTest",
                        "test_exempt_id_is_registered",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_exempt_id_is_registered (tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_exempt_id_is_registered (tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = UnlimitedUserTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered"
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
                                __ut_case.test_exempt_id_is_registered();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_exempt_id_is_registered (tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "UnlimitedUserTest",
                        "test_exempt_user_is_never_fixed_within_a_day",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_exempt_user_is_never_fixed_within_a_day (tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_exempt_user_is_never_fixed_within_a_day (tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = UnlimitedUserTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day".to_string();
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
                                __ut_case.test_exempt_user_is_never_fixed_within_a_day();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_exempt_user_is_never_fixed_within_a_day (tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "UnlimitedUserTest",
                        "test_normal_user_stays_fixed_in_same_store",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_normal_user_stays_fixed_in_same_store (tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_normal_user_stays_fixed_in_same_store (tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store)", "tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = UnlimitedUserTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store".to_string();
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
                                __ut_case.test_normal_user_stays_fixed_in_same_store();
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
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_normal_user_stays_fixed_in_same_store (tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store)", "tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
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
