//! 小さなキー・バリューの保存先（自前API のテーブル ``bot_kv``、使えなければローカルの JSON ファイル）。
//!
//! ラズパイは git から自動で更新されるため、ローカルのファイルは消えることがある。そこで本命は 自前API に置き、
//! 自前API が未設定・テーブルがまだ無い・通信エラーのときはローカルの JSON ファイルに切り替える（落ちない）。
//! ローカルのファイルには常に同じ内容を書いておく（自前API が一時的に使えないときの控え）。
//!
//! まだ 自前API に送れていない変更は、同じファイルの ``__pending__`` に残す。起動時に読み直しても
//! 未送信の値を古いリモート値で上書きせず、再接続後に送り直す。同じキーへの set / delete は 1 本の順序で送るので、
//! 遅い古い保存が新しい保存や削除を打ち消すことはない。
//!
//! テーブルは docs/sql/bot_kv.sql で作る。
//!
//!     store = KVStore("muted")
//!     data = await store.load_all()        # {key: value}
//!     await store.set("123", {"a": 1})
//!     await store.delete("123")

use std::collections::HashMap;

use std::collections::HashSet;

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
async fn __xlate_catch_future<T, F: std::future::Future<Output = T>>(
    __f: F,
) -> Result<T, Box<dyn std::any::Any + Send>> {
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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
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
impl serde::Serialize for __XlateObject {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // A bare object() has no JSON representation; absorbed
        // into a Value slot it becomes an empty object (identity
        // is lost, as with any object -> JSON absorption).
        use serde::ser::SerializeMap;
        serializer.serialize_map(Some(0))?.end()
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

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import datetime (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import tempfile (mapped)

// import threading (mapped)

// UNIMPLEMENTED: import `weakref` has no Rust mapping (core/support/storage.py:27:0)

// typing import (Any, Callable) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.storage"))
}

pub const TABLE: &str = "bot_kv";

pub const DEFAULT_PATH: &str = "bot_kv.json";

pub const REMOTE_TIMEOUT: f64 = 10.0;

pub const PAGE_SIZE: i64 = 1000;

pub const RETRY_DELAY: f64 = 5.0;

pub const MAX_RETRY_DELAY: f64 = 60.0;

pub const FLUSH_TIMEOUT: f64 = 5.0;

pub const PENDING_SECTION: &str = "__pending__";

pub fn __data__MISSING() -> &'static __XlateObject {
    static DATA: std::sync::OnceLock<__XlateObject> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateObject::new())
}

pub fn __global__file_locks(
) -> &'static std::sync::Mutex<HashMap<String, std::sync::Arc<__XlateLock>>> {
    static DATA: std::sync::OnceLock<
        std::sync::Mutex<HashMap<String, std::sync::Arc<__XlateLock>>>,
    > = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn _lock_for(path: String) -> std::sync::Arc<__XlateLock> {
    {
        let __ga0 = __xlate_abspath(&path);
        let __ga1 = __XlateLock::new();
        let mut __g = __global__file_locks().lock().unwrap();
        __g.entry(__ga0).or_insert(__ga1).clone()
    }
}

pub fn _value_matches(mut value: &Value, r#match: &Value) -> bool {
    if (value.is_string()) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<bool> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                    value = serde_json::from_str::<serde_json::Value>(
                        &value.as_str().unwrap().to_string(),
                    )
                    .unwrap();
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
                        if __xlate_exc_matches(&__exc, "ValueError|TypeError") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<bool> {
                                    return Some(false);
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
    }
    if !(value.is_object()) {
        return false;
    }
    r#match
        .as_object()
        .unwrap()
        .iter()
        .map(|(__k, __v)| (__k.clone(), __v.clone()))
        .collect::<Vec<(String, serde_json::Value)>>()
        .iter()
        .all(|(key, expected)| __get(&value, key) == expected)
}

pub fn is_missing_table(error: Exception) -> bool {
    let mut text = format!(
        "{} {} {}",
        getattr(error, "code", ""),
        getattr(error, "message", ""),
        error
    );
    {
        let __t = ((
            "TABLE_NOT_FOUND".to_string(),
            "TABLE_NOT_ALLOWED".to_string(),
            "PGRST205".to_string(),
            "42P01".to_string(),
            ("does not exist").to_string(),
            ("Could not find the table").to_string(),
        ));
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
            __t.5.clone(),
        ]
        .into_iter()
    }
    .any(|s| text.contains(&(*s)))
}

pub struct KVStore {
    pub namespace: String,
    pub client: Value,
    pub path: String,
    pub timeout: f64,
    pub retry_delay: f64,
    pub max_retry_delay: f64,
    pub _remote_only: bool,
    pub _remote_disabled: bool,
    pub _warned: bool,
    pub _remote_down: bool,
    pub _pending: Value,
    pub _locks: HashMap<String, Lock>,
    pub _tasks: HashSet<Task>,
    pub _retry_task: Option<Task>,
    pub _local_versions: HashMap<String, i64>,
}
impl KVStore {
    pub fn __xlate_placeholder() -> Self {
        Self {
            namespace: String::new(),
            client: serde_json::Value::Null,
            path: String::new(),
            timeout: 0.0f64,
            retry_delay: 0.0f64,
            max_retry_delay: 0.0f64,
            _remote_only: false,
            _remote_disabled: false,
            _warned: false,
            _remote_down: false,
            _pending: serde_json::Value::Null,
            _locks: std::collections::HashMap::new(),
            _tasks: std::collections::HashSet::new(),
            _retry_task: None,
            _local_versions: std::collections::HashMap::new(),
        }
    }
    pub fn new(
        namespace: String,
        mut client: &Value,
        path: Option<String>,
        timeout: f64,
        retry_delay: f64,
        max_retry_delay: f64,
        remote_only: bool,
    ) -> Self {
        if client == __data__MISSING() {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_5: Option<Self> = None;
                let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_4 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Self> {
                        // project import `config` resolved via crate::
                        client = {
                            let _ = (getattr(config, "db_api", ()));
                            &serde_json::Value::Null
                        };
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
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_7 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Self> {
                                        client = {
                                            let _ = (());
                                            &serde_json::Value::Null
                                        };
                                        None
                                    }),
                                );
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
        }
        _instances.add(self);
        Self {
            namespace,
            client,
            path: {
                let __v = (path).clone();
                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    __v.unwrap()
                } else {
                    {
                        let __v = (std::env::var(&"BOT_KV_FILE").ok()).clone();
                        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                            __v.unwrap()
                        } else {
                            DEFAULT_PATH.to_string()
                        }
                    }
                }
            },
            timeout,
            retry_delay,
            max_retry_delay,
            _remote_only: remote_only,
            _remote_disabled: false,
            _warned: false,
            _remote_down: false,
            _pending: if remote_only {
                serde_json::Value::Object(vec![].into_iter().collect())
            } else {
                self._load_pending()
            },
            _locks: HashMap::new(),
            _tasks: std::collections::HashSet::new(),
            _retry_task: None,
            _local_versions: HashMap::new(),
        }
    }
    pub fn remote_enabled(&self) -> bool {
        self.client.is_some() && !(self._remote_disabled)
    }
    pub fn has_pending(&self) -> bool {
        __truthy(&(self._pending))
    }
    pub fn _remote_failed(&self, action: String, error: Exception) {
        if is_missing_table(error) {
            self._remote_disabled = true;
        }
        if !(self._remote_down) {
            self._remote_down = true;
            self._warned = true;
            __data_logger().warning(&format!(
                "自前API の {} を {} できませんでした。ローカルのファイル（{}）を使います{}: {}",
                TABLE,
                action,
                self.path,
                if self._remote_disabled {
                    "（テーブルがありません。docs/sql/bot_kv.sql を実行してください）"
                } else {
                    ""
                },
                error
            ));
        } else {
            __data_logger().debug(&format!(
                "自前API の {} を {} できませんでした: {}",
                TABLE, action, error
            ));
        }
    }
    pub fn _remote_recovered(&self, action: String) {
        if self._remote_down {
            self._remote_down = false;
            __data_logger().info(&format!(
                "自前API の {} への接続が復旧しました（{}）",
                TABLE, action
            ));
        }
    }
    pub async fn _wait_for_thread(&self, future: Future) -> bool {
        let mut cancelled = false;
        while true {
            if future.done() {
                break;
            }
            // UNIMPLEMENTED: `await` inside `try`/`except` with a cancellation-catching handler, a `finally`, or outside an async function is unsupported (Rust cancellation drops the future instead of raising CancelledError) (core/support/storage.py:148:12)
        }
        if !(future.cancelled()) {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_10: Option<bool> = None;
                let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_9 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                        future.exception();
                        None
                    }));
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
                                let __h_res_12 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<bool> { None }),
                                );
                                match __h_res_12 {
                                    Ok(__hr) => {
                                        __try_ret_10 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_11 = Some(__hp);
                                    }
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
        }
        cancelled
    }
    // UNIMPLEMENTED: function `_run` has unannotated parameter(s): build (core/support/storage.py:162:4)
    pub fn _row(&self, key: String, value: &Value) -> Value {
        serde_json::Value::Object(
            vec![
                (
                    ("namespace").to_string(),
                    serde_json::to_value(&(self.namespace)).unwrap(),
                ),
                (("key").to_string(), serde_json::to_value(&(key)).unwrap()),
                (("value").to_string(), (value).clone()),
                (
                    ("updated_at").to_string(),
                    serde_json::to_value(
                        &(datetime.datetime.now(datetime.timezone.utc).isoformat()),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub async fn _upsert_remote(&self, key: String, value: &Value) {
        let mut row = self._row(key, value);
        (self._run(|| self.client.table(TABLE).upsert(row))).await;
    }
    pub async fn _fetch_remote(&self, r#match: Option<Value>) -> Value {
        let mut result: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut start = 0;
        while true {
            // UNIMPLEMENTED: return type of `build` cannot be determined uniquely from its return statements (core/support/storage.py:193:12)
            let mut response = (self._run(build)).await;
            let mut rows = {
                let __v = (getattr(response, "data", ())).clone();
                if {
                    let _ = (__v);
                    false
                } {
                    __v
                } else {
                    vec![]
                }
            }
            .iter()
            .cloned()
            .collect::<Vec<_>>();
            for row in rows {
                result[format!("{}", __xlate_str_index(&row, "key" as i64))] =
                    serde_json::to_value(&(row.get("value"))).unwrap();
            }
            if ((rows).len() as i64) < PAGE_SIZE {
                break;
            }
            start += PAGE_SIZE;
        }
        result
    }
    pub async fn _load_remote_only(&self, r#match: Option<Value>) -> Value {
        if !(self.remote_enabled()) {
            __xlate_raise(
                "RuntimeError",
                format!("{}", "remote_only の KVStore は自前APIが使えません"),
            );
        }
        let mut result: Value = serde_json::Value::Null;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_14: Option<Value> = None;
            let mut __try_pend_15: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_13 = __xlate_catch_future((async || -> Option<Value> {
                result = (self._fetch_remote(r#match)).await;
                None
            })())
            .await;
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
                            let __h_res_16 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                    let error: String = __exc.msg.clone();
                                    self._remote_failed("読み込み".to_string(), error);
                                    __xlate_raise(&__exc.kind, __exc.msg.clone());
                                    None
                                }),
                            );
                            match __h_res_16 {
                                Ok(__hr) => {
                                    __try_ret_14 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_15 = Some(__hp);
                                }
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
        self._remote_recovered("読み込み".to_string());
        result
    }
    pub async fn _delete_remote(&self, key: String) {
        (self._run(|| {
            self.client
                .table(TABLE)
                .delete()
                .eq("namespace", self.namespace)
                .eq("key", key)
        }))
        .await;
    }
    pub fn _lock_for_key(&self, key: String) -> Lock {
        let mut lock = self._locks.get(&key).cloned();
        if lock.is_none() {
            // UNIMPLEMENTED: chained assignment (`a = b = ...`) is unsupported (core/support/storage.py:229:12)
        }
        (lock).unwrap()
    }
    // UNIMPLEMENTED: function `_spawn` has unannotated parameter(s): coro (core/support/storage.py:232:4)
    pub async fn _write_key(&self, key: String) -> bool {
        while true {
            // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/support/storage.py:245:12)
        }
    }
    pub async fn _write_in_background(&self, key: String) {
        if !((self._write_key(key)).await) {
            self._schedule_retry();
        }
    }
    pub fn _schedule_retry(&self) {
        if !(__truthy(&(self._pending))) || !(self.remote_enabled()) {
            return;
        }
        if self._retry_task.is_some() && !(self._retry_task.done()) {
            return;
        }
        self._retry_task = Some(self._spawn(self._retry_loop()));
    }
    pub async fn _retry_loop(&self) {
        let mut delay = self.retry_delay;
        while __truthy(
            &({
                let __v = (self._pending).clone();
                if __truthy(&(__v)) {
                    serde_json::to_value(&(self.remote_enabled())).unwrap()
                } else {
                    __v
                }
            }),
        ) {
            (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
            delay = (delay * 2.0).min(self.max_retry_delay);
            for key in {
                let __v = (self._pending);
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
            .collect::<Vec<_>>()
            {
                if !(self.remote_enabled()) {
                    return;
                }
                if !((self._write_key(__str_of(&(key)))).await) {
                    break;
                }
            }
        }
    }
    pub async fn flush(&self, timeout: f64) -> bool {
        if !(__truthy(&(self._pending))) {
            return true;
        }
        if !(self.remote_enabled()) {
            return false;
        }
        let mut tasks = {
            let __v = (self._pending);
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
        .collect::<Vec<_>>()
        .iter()
        .map(|key| self._spawn(self._write_key(__str_of(&(*key)))))
        .collect::<Vec<_>>();
        let (mut done, mut pending) = (todo!("UNIMPLEMENTED: `asyncio.wait()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        if pending {
            return false;
        }
        !(__truthy(&(self._pending)))
            && done.into_iter().all(|task| {
                (*task).cancelled() == false
                    && (*task).exception().is_none()
                    && (*task).result() == true
            })
    }
    pub async fn aclose(&self) {
        let mut tasks = self._tasks.iter().cloned().collect::<Vec<_>>();
        for task in tasks {
            task.cancel();
        }
        if !(tasks).is_empty() {
            (todo!("UNIMPLEMENTED: `asyncio.gather()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        }
    }
    pub fn _read_file(&self) -> Value {
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (data) escape into enclosing scope (core/support/storage.py:319:8)
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            data
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    }
    pub fn _write_file(&self, data: &Value) {
        let mut folder = std::path::Path::new(&__xlate_abspath(&self.path))
            .parent()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default();
        {
            __xlate_install_exc_hook();
            let mut __try_ret_18: Option<()> = None;
            let mut __try_pend_19: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_17 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    let (mut fd, mut tmp) =
                        __xlate_mkstemp(Some(".json"), Some(".bot_kv_"), Some(&*folder), false);
                    // UNIMPLEMENTED: `with` context manager is unsupported (core/support/storage.py:333:12)
                    std::fs::rename(&tmp, &self.path).unwrap();
                    None
                }));
            match __try_res_17 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_18 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "OSError") {
                            let __h_res_20 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "保存ファイルに書けませんでした: {}",
                                        self.path
                                    ));
                                    None
                                }),
                            );
                            match __h_res_20 {
                                Ok(__hr) => {
                                    __try_ret_18 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_19 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_19 = Some(__payload);
                        }
                    } else {
                        __try_pend_19 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_19 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_18 {
                return;
            }
        }
    }
    pub fn load_local(&self) -> Value {
        let __lock_21 = {
            let __l = (_lock_for(self.path)).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut section = __get(&self._read_file(), &self.namespace);
        drop(__lock_21);
        if (section.is_object()) {
            serde_json::to_value(&(section)).unwrap_or(serde_json::Value::Null)
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    }
    // UNIMPLEMENTED: function `_update_local` has unannotated parameter(s): change (core/support/storage.py:344:4)
    pub fn _load_pending(&self) -> Value {
        let __lock_22 = {
            let __l = (_lock_for(self.path)).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut data = self._read_file();
        drop(__lock_22);
        let mut group = __get(&data, PENDING_SECTION);
        let mut raw = if (group.is_object()) {
            Some((__get(&group, &self.namespace)).clone())
        } else {
            {
                let _ = (());
                None
            }
        };
        let mut pending: Value = serde_json::Value::Object(vec![].into_iter().collect());
        if (raw).as_ref().map_or(false, |__v| (__v.is_object())) {
            for (key, item) in raw.iter() {
                if !(todo!("UNIMPLEMENTED: isinstance target/class is not statically known")) {
                    continue;
                }
                if item.get("deleted") == true {
                    pending[format!("{}", key)] = serde_json::to_value(
                        &(serde_json::Value::Object(
                            vec![(
                                ("deleted").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            )]
                            .into_iter()
                            .collect(),
                        )),
                    )
                    .unwrap();
                } else if item.contains(&"value") {
                    pending[format!("{}", key)] = serde_json::to_value(
                        &(serde_json::Value::Object(
                            vec![(
                                ("value").to_string(),
                                serde_json::to_value(&(item["value"])).unwrap(),
                            )]
                            .into_iter()
                            .collect(),
                        )),
                    )
                    .unwrap();
                }
            }
        }
        pending
    }
    pub fn _persist_pending(&self) {
        let __lock_23 = {
            let __l = (_lock_for(self.path)).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut data = self._read_file();
        let mut group = __get(&data, PENDING_SECTION);
        if !(group.is_object()) {
            group = serde_json::Value::Object(vec![].into_iter().collect());
        }
        if __truthy(&(self._pending)) {
            group[self.namespace] = serde_json::to_value(&(self._pending)).unwrap();
        } else {
            group.pop(self.namespace, ());
        }
        if __truthy(&(group)) {
            data[PENDING_SECTION] = serde_json::to_value(&(group)).unwrap();
        } else {
            (data)
                .as_object_mut()
                .unwrap()
                .shift_remove(&(PENDING_SECTION).to_string())
                .unwrap_or(serde_json::to_value(&(())).unwrap());
        }
        self._write_file(&(data));
        drop(__lock_23);
    }
    pub fn _record_pending(&self, key: String, item: &Value) -> bool {
        if self.client.is_none() && !(__truthy(&(self._pending))) {
            return false;
        }
        self._pending[key] = serde_json::to_value(&(item)).unwrap();
        true
    }
    pub async fn _persist_pending_async(&self) {
        (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    }
    // UNIMPLEMENTED: function `_update_local_async` has unannotated parameter(s): change (core/support/storage.py:409:4)
    // UNIMPLEMENTED: function `_write_local_state` has unannotated parameter(s): change (core/support/storage.py:412:4)
    pub fn _bump(&self, key: String) {
        self._local_versions.insert(
            key,
            self._local_versions.get(&key).cloned().unwrap_or(0) + 1,
        );
    }
    pub async fn load_all(&self) -> Value {
        if self._remote_only {
            return (self._load_remote_only({ None })).await;
        }
        if self.remote_enabled() {
            let mut snapshot =
                serde_json::to_value(&(self._pending)).unwrap_or(serde_json::Value::Null);
            let mut versions = self._local_versions.clone();
            {
                __xlate_install_exc_hook();
                let mut __try_ret_25: Option<Value> = None;
                let mut __try_pend_26: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_24 = __xlate_catch_future((async || -> Option<Value> {
                    let mut result: Value = serde_json::Value::Object(vec![].into_iter().collect());
                    let mut start = 0;
                    while true {
                        let mut response = (self._run(|s| {
                            self.client
                                .table(TABLE)
                                .select("key,value")
                                .eq("namespace", self.namespace)
                                .range(s, s + PAGE_SIZE - 1)
                        }))
                        .await;
                        let mut rows = {
                            let __v = (getattr(response, "data", ())).clone();
                            if {
                                let _ = (__v);
                                false
                            } {
                                __v
                            } else {
                                vec![]
                            }
                        }
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>();
                        for row in rows {
                            result[format!("{}", __xlate_str_index(&row, "key" as i64))] =
                                serde_json::to_value(&(row.get("value"))).unwrap();
                        }
                        if ((rows).len() as i64) < PAGE_SIZE {
                            break;
                        }
                        start += PAGE_SIZE;
                    }
                    None
                })())
                .await;
                match __try_res_24 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_25 = __r;
                        } else {
                            let __else_res_27 = __xlate_catch_future((async || -> Option<Value> {
                                let mut merged = dict(result);
                                for pending in { let __t = ((snapshot, self._pending)); vec![__t.0.clone(), __t.1.clone()].into_iter() } {
                                    for (key, item) in pending.as_object().unwrap().iter() {
                                        if __truthy(&(__get(&item, "deleted"))) {
                                            merged.pop(key, ());
                                        } else {
                                            // UNIMPLEMENTED: assignment target is unsupported (core/support/storage.py:454:28)
                                        }
                                    }
                                }
                                let mut local_now = (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
                                for (key, version) in self._local_versions.iter() {
                                    if versions.get(&key).cloned().unwrap_or(0) == version {
                                        continue;
                                    }
                                    if local_now.contains(&key) {
                                        // UNIMPLEMENTED: assignment target is unsupported (core/support/storage.py:461:24)
                                    } else {
                                        merged.pop(key, ());
                                    }
                                }
                                if merged != local_now {
                                    (self._update_local_async(|section| (section.clear(), section.update(merged)))).await;
                                }
                                self._remote_recovered("読み込み".to_string());
                                if __truthy(&(self._pending)) {
                                    self._schedule_retry();
                                }
                                return Some(merged);
                                None
                            })()).await;
                            match __else_res_27 {
                                Ok(__er) => {
                                    __try_ret_25 = __er;
                                }
                                Err(__ep) => {
                                    __try_pend_26 = Some(__ep);
                                }
                            }
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_28 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                        let error: String = __exc.msg.clone();
                                        self._remote_failed("読み込み".to_string(), error);
                                        None
                                    }),
                                );
                                match __h_res_28 {
                                    Ok(__hr) => {
                                        __try_ret_25 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_26 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_26 = Some(__payload);
                            }
                        } else {
                            __try_pend_26 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_26 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_25 {
                    return __v;
                }
            }
        }
        if __truthy(&(self._pending)) {
            self._schedule_retry();
        }
        (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await
    }
    pub async fn load_matching(&self, r#match: &Value) -> Value {
        if self._remote_only {
            return (self._load_remote_only(Some((r#match).clone()))).await;
        }
        let mut records = (self.load_all()).await;
        serde_json::Value::Object(
            records
                .as_object()
                .unwrap()
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<(String, serde_json::Value)>>()
                .iter()
                .filter_map(|__comp_item| {
                    let (k, v) = __comp_item.clone();
                    if _value_matches(&(v), r#match) {
                        Some((k, (v).clone()))
                    } else {
                        None
                    }
                })
                .collect::<serde_json::Map<_, _>>(),
        )
    }
    pub async fn load_one(&self, mut key: String) -> Value {
        key = format!("{}", key);
        if self._remote_only {
            if !(self.remote_enabled()) {
                __xlate_raise(
                    "RuntimeError",
                    format!("{}", "remote_only の KVStore は自前APIが使えません"),
                );
            }
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (response) escape into enclosing scope (core/support/storage.py:497:12)
            self._remote_recovered("読み込み".to_string());
            let mut rows = {
                let __v = (getattr(response, "data", ())).clone();
                if {
                    let _ = (__v);
                    false
                } {
                    __v
                } else {
                    vec![]
                }
            }
            .iter()
            .cloned()
            .collect::<Vec<_>>();
            return if !(rows).is_empty() {
                __xlate_index(&rows, 0 as i64).get("value")
            } else {
                ()
            };
        }
        if self.remote_enabled() {
            let mut snapshot = __get(&self._pending, &key);
            let mut version = self._local_versions.get(&key).cloned().unwrap_or(0);
            {
                __xlate_install_exc_hook();
                let mut __try_ret_30: Option<Value> = None;
                let mut __try_pend_31: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_29 = __xlate_catch_future((async || -> Option<Value> {
                    let mut response = (self._run(|| {
                        self.client
                            .table(TABLE)
                            .select("key,value")
                            .eq("namespace", self.namespace)
                            .eq("key", key)
                            .range(0, 0)
                    }))
                    .await;
                    let mut rows = {
                        let __v = (getattr(response, "data", ())).clone();
                        if {
                            let _ = (__v);
                            false
                        } {
                            __v
                        } else {
                            vec![]
                        }
                    }
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>();
                    None
                })())
                .await;
                match __try_res_29 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_30 = __r;
                        } else {
                            let __else_res_32 = __xlate_catch_future((async || -> Option<Value> {
                                self._remote_recovered("読み込み".to_string());
                                let mut found = rows;
                                let mut value = if found { todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type").get("value") } else { () };
                                for item in { let __t = ((snapshot, __get(&self._pending, &key))); vec![__t.0.clone(), __t.1.clone()].into_iter() } {
                                    if item.is_none() {
                                        continue;
                                    }
                                    if __truthy(&(__get(&item, "deleted"))) {
                                        let (mut found, mut value) = (false, ());
                                    } else {
                                        let (mut found, mut value) = (true, __get(&item, "value"));
                                    }
                                }
                                if self._local_versions.get(&key).cloned().unwrap_or(0) != version {
                                    let mut local_now = (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
                                    if local_now.contains(&key) {
                                        let (mut found, mut value) = (true, todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type"));
                                    } else {
                                        let (mut found, mut value) = (false, ());
                                    }
                                }
                                return Some(if found { value } else { () });
                                None
                            })()).await;
                            match __else_res_32 {
                                Ok(__er) => {
                                    __try_ret_30 = __er;
                                }
                                Err(__ep) => {
                                    __try_pend_31 = Some(__ep);
                                }
                            }
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_33 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                        let error: String = __exc.msg.clone();
                                        self._remote_failed("読み込み".to_string(), error);
                                        None
                                    }),
                                );
                                match __h_res_33 {
                                    Ok(__hr) => {
                                        __try_ret_30 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_31 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_31 = Some(__payload);
                            }
                        } else {
                            __try_pend_31 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_31 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_30 {
                    return __v;
                }
            }
        }
        if __truthy(&(self._pending)) {
            self._schedule_retry();
        }
        let mut local = (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        local.get(key)
    }
    pub async fn set(&self, mut key: String, value: &Value, wait: bool) {
        key = format!("{}", key);
        if self._remote_only {
            if !(self.remote_enabled()) {
                __xlate_raise(
                    "RuntimeError",
                    format!("{}", "remote_only の KVStore は自前APIが使えません"),
                );
            }
            {
                __xlate_install_exc_hook();
                let mut __try_ret_35: Option<()> = None;
                let mut __try_pend_36: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_34 = __xlate_catch_future((async || -> Option<()> {
                    (self._upsert_remote(key, value)).await;
                    None
                })())
                .await;
                match __try_res_34 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_35 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_37 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        let error: String = __exc.msg.clone();
                                        self._remote_failed("保存".to_string(), error);
                                        __xlate_raise(&__exc.kind, __exc.msg.clone());
                                        None
                                    }),
                                );
                                match __h_res_37 {
                                    Ok(__hr) => {
                                        __try_ret_35 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_36 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_36 = Some(__payload);
                            }
                        } else {
                            __try_pend_36 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_36 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_35 {
                    return;
                }
            }
            self._remote_recovered("保存".to_string());
            return;
        }
        self._bump(key);
        let mut recorded = self._record_pending(
            key,
            &(serde_json::Value::Object(
                vec![(("value").to_string(), (value).clone())]
                    .into_iter()
                    .collect(),
            )),
        );
        (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        if !(self.remote_enabled()) {
            return;
        }
        if wait {
            if !((self._write_key(key)).await) {
                self._schedule_retry();
            }
        } else {
            self._spawn(self._write_in_background(key));
        }
    }
    pub async fn delete(&self, mut key: String, wait: bool) {
        key = format!("{}", key);
        if self._remote_only {
            if !(self.remote_enabled()) {
                __xlate_raise(
                    "RuntimeError",
                    format!("{}", "remote_only の KVStore は自前APIが使えません"),
                );
            }
            {
                __xlate_install_exc_hook();
                let mut __try_ret_39: Option<()> = None;
                let mut __try_pend_40: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_38 = __xlate_catch_future((async || -> Option<()> {
                    (self._delete_remote(key)).await;
                    None
                })())
                .await;
                match __try_res_38 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_39 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_41 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        let error: String = __exc.msg.clone();
                                        self._remote_failed("削除".to_string(), error);
                                        __xlate_raise(&__exc.kind, __exc.msg.clone());
                                        None
                                    }),
                                );
                                match __h_res_41 {
                                    Ok(__hr) => {
                                        __try_ret_39 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_40 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_40 = Some(__payload);
                            }
                        } else {
                            __try_pend_40 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_40 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_39 {
                    return;
                }
            }
            self._remote_recovered("削除".to_string());
            return;
        }
        self._bump(key);
        let mut recorded = self._record_pending(
            key,
            &(serde_json::Value::Object(
                vec![(
                    ("deleted").to_string(),
                    serde_json::to_value(&(true)).unwrap(),
                )]
                .into_iter()
                .collect(),
            )),
        );
        (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        if !(self.remote_enabled()) {
            return;
        }
        if wait {
            if !((self._write_key(key)).await) {
                self._schedule_retry();
            }
        } else {
            self._spawn(self._write_in_background(key));
        }
    }
}

pub async fn flush_all(timeout: f64) -> bool {
    let mut stores = _instances
        .into_iter()
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|store| store._pending)
        .map(|store| store)
        .collect::<Vec<_>>();
    if !(stores) {
        return true;
    }
    let mut results = (todo!("UNIMPLEMENTED: `asyncio.gather()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    results.into_iter().all(|result| (*result) == true)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _instances: WeakSet = weakref.WeakSet();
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
