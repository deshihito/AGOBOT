//! OmniRush CLIを限定的なチャット経路として呼び出す。

use std::collections::HashMap;

use std::path::PathBuf;

use serde_json::Value;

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

// import asyncio (mapped)

// import os (mapped)

// import pathlib (mapped)

// import re (mapped)

// import shutil (mapped)

// import tempfile (mapped)

pub const DEFAULT_CLI_TIMEOUT_SECONDS: i64 = 300;

pub const MIN_CLI_TIMEOUT_SECONDS: i64 = 30;

pub const MAX_CLI_TIMEOUT_SECONDS: i64 = 600;

pub const MAX_PROMPT_CHARS: i64 = 32000;

pub const MODEL_CHOICES: (&[(&str, &str)], &[(&str, &str)], &[(&str, &str)]) = (
    &[
        ("id", "omnirush::gpt-6-astra"),
        ("name", "OmniRush · GPT 6 Astra"),
    ],
    &[
        ("id", "omnirush::gpt-6.1-sol"),
        ("name", "OmniRush · GPT 6.1 Sol"),
    ],
    &[
        ("id", "omnirush::gpt-6-sol"),
        ("name", "OmniRush · GPT 6 Sol"),
    ],
);

pub fn __data_MODEL_IDS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("omnirush::gpt-6-astra").to_string(),
                    serde_json::to_value(&(())).unwrap(),
                ),
                (
                    ("omnirush::gpt-6.1-sol").to_string(),
                    serde_json::to_value(&("gpt-6.1-sol")).unwrap(),
                ),
                (
                    ("omnirush::gpt-6-sol").to_string(),
                    serde_json::to_value(&("gpt-6-sol")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub const REASONING_EFFORTS: &[&str] = &["minimal", "low", "medium", "high", "xhigh", "max"];

pub const _SYSTEM_INSTRUCTION: &str = "あなたはDiscord上の質問に答える日本語アシスタントです。簡潔かつ正確に回答してください。これは通常のチャットです。ファイルを読んだり変更したりせず、コマンドやツールを実行せず、質問文に直接回答してください。";

#[derive(Clone, Debug, serde::Serialize)]
pub struct OmniRushError {
    pub message: String,
}
impl OmniRushError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for OmniRushError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct OmniRushUnavailable {
    pub message: String,
}
impl OmniRushUnavailable {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for OmniRushUnavailable {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct OmniRushLoginRequired {
    pub message: String,
}
impl OmniRushLoginRequired {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for OmniRushLoginRequired {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct OmniRushBusy {
    pub message: String,
}
impl OmniRushBusy {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for OmniRushBusy {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub fn cli_path() -> Option<String> {
    let mut configured = std::env::var(&"OMNIRUSH_CLI_PATH")
        .unwrap_or_else(|_| "".to_string())
        .trim()
        .to_string();
    if !(configured).is_empty() {
        let mut expanded = __xlate_abspath(&__xlate_expanduser(&configured));
        if std::path::Path::new(&expanded).is_file() && os.access(expanded, os.X_OK) {
            return expanded;
        }
        let mut found = {
            let __name = (configured).to_string();
            let __direct = std::path::PathBuf::from(&__name);
            if __name.contains('/') {
                if __direct.is_file() {
                    Some(__name.clone())
                } else {
                    None
                }
            } else {
                std::env::var_os("PATH")
                    .and_then(|__p| {
                        std::env::split_paths(&__p)
                            .map(|__d| __d.join(&__name))
                            .find(|__c| __c.is_file())
                    })
                    .map(|__c| __c.display().to_string())
            }
        };
        if (found).as_ref().is_some_and(|__x| !__x.is_empty()) {
            return Some(found.clone().unwrap());
        }
        return { None };
    }
    let mut found = {
        let __name = ("omnirush").to_string();
        let __direct = std::path::PathBuf::from(&__name);
        if __name.contains('/') {
            if __direct.is_file() {
                Some(__name.clone())
            } else {
                None
            }
        } else {
            std::env::var_os("PATH")
                .and_then(|__p| {
                    std::env::split_paths(&__p)
                        .map(|__d| __d.join(&__name))
                        .find(|__c| __c.is_file())
                })
                .map(|__c| __c.display().to_string())
        }
    };
    if (found).as_ref().is_some_and(|__x| !__x.is_empty()) {
        return Some(found.clone().unwrap());
    }
    let mut home = Path.home();
    let mut candidates: Vec<PathBuf> = Vec::<PathBuf>::new();
    let mut npm_prefix = {
        let __v = (std::env::var(&"NPM_CONFIG_PREFIX").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            {
                let __v = (std::env::var(&"npm_config_prefix").ok()).clone();
                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    __v.unwrap()
                } else {
                    format!("{}", __truediv((home as f64), (".npm-global" as f64)))
                }
            }
        }
    }
    .trim()
    .to_string();
    if !(npm_prefix).is_empty() {
        candidates.push(__truediv(
            (__truediv(
                (std::path::PathBuf::from(npm_prefix).expanduser() as f64),
                ("bin" as f64),
            ) as f64),
            ("omnirush" as f64),
        ));
    }
    candidates.extend((
        std::path::PathBuf::from("/usr/local/bin/omnirush"),
        std::path::PathBuf::from("/usr/bin/omnirush"),
    ));
    let mut nvm_root = __truediv(
        (__truediv(
            (__truediv((home as f64), (".nvm" as f64)) as f64),
            ("versions" as f64),
        ) as f64),
        ("node" as f64),
    );
    candidates.extend(nvm_root.glob("*/bin/omnirush"));
    for candidate in candidates {
        if candidate.is_file() && os.access(candidate, os.X_OK) {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    {
        None
    }
}

pub fn model_choices() -> Vec<HashMap<String, String>> {
    if (cli_path()).as_ref().is_some_and(|__x| !__x.is_empty()) {
        {
            let __t = (MODEL_CHOICES);
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        }
        .map(|item| {
            item.iter()
                .map(|(__k, __v)| (__k.to_string(), __v.to_string()))
                .collect::<std::collections::HashMap<String, String>>()
        })
        .collect::<Vec<_>>()
    } else {
        vec![]
    }
}

pub fn supports_reasoning_efforts(model_id: String) -> Vec<String> {
    if __data_MODEL_IDS().get(&model_id).is_some() {
        REASONING_EFFORTS.copy()
    } else {
        vec![]
    }
}

pub fn model_name(model_id: Option<String>) -> String {
    MODEL_NAMES.get(
        {
            let __v = (model_id).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                "".to_string()
            }
        },
        "OmniRush",
    )
}

pub fn cli_timeout_seconds() -> i64 {
    let mut configured: i64 = 0i64;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<i64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                configured = __xlate_parse_int(
                    &std::env::var(&"OMNIRUSH_TIMEOUT_SECONDS").unwrap_or_else(|_| "".to_string()),
                );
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
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<i64> {
                                return Some(DEFAULT_CLI_TIMEOUT_SECONDS);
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
    std::cmp::max(
        MIN_CLI_TIMEOUT_SECONDS,
        std::cmp::min(MAX_CLI_TIMEOUT_SECONDS, configured),
    )
}

pub async fn chat(
    model_id: String,
    mut prompt: String,
    reasoning_effort: Option<String>,
) -> String {
    if !__data_MODEL_IDS().get(&model_id).is_some() {
        __xlate_raise(
            "OmniRushError|RuntimeError|Exception",
            format!("{}", "選択されたOmniRushモデルは許可リストにありません。"),
        );
    }
    prompt = prompt.replace(&"\0", &" ");
    if !(!(prompt.trim().to_string()).is_empty()) {
        __xlate_raise(
            "OmniRushError|RuntimeError|Exception",
            format!("{}", "質問内容が空です。"),
        );
    }
    if ((prompt).chars().count() as i64) > MAX_PROMPT_CHARS {
        __xlate_raise(
            "OmniRushError|RuntimeError|Exception",
            format!("{}", "OmniRushへ送る質問は32,000文字までです。"),
        );
    }
    let mut executable = cli_path();
    if !((executable).as_ref().is_some_and(|__x| !__x.is_empty())) {
        __xlate_raise("OmniRushUnavailable|OmniRushError|RuntimeError|Exception", format!("{}", "OmniRush CLIが見つかりません。Bot実行ユーザーのPATH、または OMNIRUSH_CLI_PATH=/home/luna/.npm-global/bin/omnirush を確認してください。"));
    }
    if _request_lock.locked() {
        __xlate_raise(
            "OmniRushBusy|OmniRushError|RuntimeError|Exception",
            format!(
                "{}",
                "OmniRushの別リクエストを処理中です。少し待ってから再試行してください。"
            ),
        );
    }
    let mut cli_model = (__data_MODEL_IDS())
        .get(model_id.as_str())
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", model_id.as_str())))
        .clone();
    let mut args = vec![
        executable.clone().unwrap(),
        "--permissions".to_string(),
        "careful".to_string(),
    ];
    if __truthy(&(cli_model)) {
        args.extend(vec![
            serde_json::Value::String(("--model").to_string()),
            cli_model,
        ]);
    }
    if REASONING_EFFORTS.contains(&reasoning_effort) {
        args.extend(vec![Some("--thinking".to_string()), reasoning_effort]);
    }
    args.extend(vec![
        "--print".to_string(),
        format!("{}\n\nユーザーの質問:\n{}", _SYSTEM_INSTRUCTION, prompt),
    ]);
    let mut home = format!("{}", Path.home());
    let mut path_entries = vec![std::path::PathBuf::from(executable.clone().unwrap())
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .to_path_buf()
        .to_string_lossy()
        .into_owned()];
    let mut node_executable = {
        let __name = ("node").to_string();
        let __direct = std::path::PathBuf::from(&__name);
        if __name.contains('/') {
            if __direct.is_file() {
                Some(__name.clone())
            } else {
                None
            }
        } else {
            std::env::var_os("PATH")
                .and_then(|__p| {
                    std::env::split_paths(&__p)
                        .map(|__d| __d.join(&__name))
                        .find(|__c| __c.is_file())
                })
                .map(|__c| __c.display().to_string())
        }
    };
    if (node_executable)
        .as_ref()
        .is_some_and(|__x| !__x.is_empty())
    {
        path_entries.push(
            std::path::PathBuf::from(node_executable.clone().unwrap())
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .to_string_lossy()
                .into_owned(),
        );
    } else {
        let mut nvm_node_root = __truediv(
            (__truediv(
                (__truediv((Path.home() as f64), (".nvm" as f64)) as f64),
                ("versions" as f64),
            ) as f64),
            ("node" as f64),
        );
        let mut nvm_nodes = nvm_node_root
            .glob("*/bin/node")
            .into_iter()
            .filter(|path| path.is_file() && os.access(path, os.X_OK))
            .map(|path| path)
            .collect::<Vec<_>>();
        if nvm_nodes {
            let mut newest_node = max(nvm_nodes);
            path_entries.push(format!("{}", newest_node.parent));
        }
    }
    path_entries.extend((
        "/usr/local/bin".to_string(),
        "/usr/bin".to_string(),
        "/bin".to_string(),
    ));
    let mut safe_path = os.pathsep.join(
        path_entries
            .iter()
            .cloned()
            .map(|__k| (__k.clone(), (serde_json::Value::Null).clone()))
            .collect::<std::collections::HashMap<String, Value>>(),
    );
    let mut child_env = serde_json::Value::Object(
        vec![
            (("HOME").to_string(), serde_json::to_value(&(home)).unwrap()),
            (
                ("PATH").to_string(),
                serde_json::to_value(&(safe_path)).unwrap(),
            ),
            (
                ("LANG").to_string(),
                serde_json::to_value(&("C.UTF-8")).unwrap(),
            ),
            (
                ("LC_ALL").to_string(),
                serde_json::to_value(&("C.UTF-8")).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let mut timeout_seconds = cli_timeout_seconds();
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/ai/ai_omnirush.py:172:4)
    let mut answer = stdout.decode("utf-8").strip();
    let mut stderr_text = stderr.decode("utf-8").strip();
    let mut stdout_text = stdout.decode("utf-8").strip();
    let mut error_text = format!("{}\n{}", stderr_text, stdout_text).to_lowercase();
    if process.returncode != 0 {
        if {
            let __t = ((
                "login".to_string(),
                ("log in").to_string(),
                ("sign in").to_string(),
                "unauthoriz".to_string(),
                "authenticat".to_string(),
            ));
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
            ]
            .into_iter()
        }
        .any(|token| error_text.contains(&(*token)))
        {
            __xlate_raise("OmniRushLoginRequired|OmniRushError|RuntimeError|Exception", format!("{}", format!("OmniRush CLIのログインが必要です。CLI出力: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"))));
        }
        if {
            let __t = ((
                ("unknown model").to_string(),
                ("invalid model").to_string(),
                ("model not found").to_string(),
                ("model unavailable").to_string(),
            ));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
        }
        .any(|token| error_text.contains(&(*token)))
        {
            __xlate_raise("OmniRushError|RuntimeError|Exception", format!("{}", format!("選択したOmniRushモデルを利用できません。モデル一覧を開き直してください。詳細: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"))));
        }
        let mut detail = stderr_text || stdout_text || !("stderr/stdout が空です").is_empty();
        detail = __XlatePattern::new(&"\\x1b\\[[0-?]*[ -/]*[@-~]").sub(&"", &detail);
        detail = __XlatePattern::new(&"[\\x00-\\x08\\x0b\\x0c\\x0e-\\x1f]").sub(&"", &detail);
        detail = __xlate_slice_str(&detail, Some(-1800 as i64), None, None);
        __xlate_raise(
            "OmniRushError|RuntimeError|Exception",
            format!(
                "{}",
                format!(
                    "OmniRush CLIがエラーを返しました (exit {})\n{}",
                    process.returncode, detail
                )
            ),
        );
    }
    if !(answer) {
        let mut detail = if stderr_text {
            todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")
        } else {
            "CLIの標準出力が空です"
        };
        __xlate_raise(
            "OmniRushError|RuntimeError|Exception",
            format!(
                "{}",
                format!("OmniRush CLIから空の回答が返りました。\n{}", detail)
            ),
        );
    }
    answer
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut MODEL_NAMES = {
            let __t = (MODEL_CHOICES);
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        }
        .map(|item| {
            (
                item.iter()
                    .find(|(__k, _)| *__k == "id")
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "id"))),
                item.iter()
                    .find(|(__k, _)| *__k == "name")
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "name")))
                    .split(" · ", 1)[1 as usize],
            )
        })
        .collect::<std::collections::HashMap<_, _>>();
        let mut _request_lock = todo!("UNIMPLEMENTED: `asyncio.Lock()` requires an async runtime (tokio/async-std) and is unsupported");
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
