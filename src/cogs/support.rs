//! サポート系の集約入口（cogs/ 6ファイル化）。
//!
//! このファイルは「目次＋登録表」に徹し、実装はすべて core/support/ 配下にある。
//! 旧入口ファイル（cogs/auth.py など19本）はこのファイルに統合された。
//!
//! 対応表（機能 → 実装モジュール → Cog）:
//!     support本体    core/support/entry.py                        SupportCog
//!     allstats       core/support/allstats/cog.py                 SystemStatsCog
//!     auth           core/support/auth/cog.py                     VerificationCog
//!     clear          core/support/clear/cog.py                    ClearCog
//!     daily_report   core/support/daily_report/cog.py             DailyReportCog
//!     earthquake     core/support/earthquake/cog.py               EarthquakeCog
//!     errorhandler   core/support/errorhandler/cog.py             ErrorHandler
//!     globalchat     core/support/globalchat/cog.py               GlobalChatCog
//!     localization   core/support/localization/cog.py             LocalizationCog
//!     log_viewer     core/support/log_viewer/cog.py               LogViewer
//!     muted          core/support/muted/cog.py                    Muted
//!     ngword         core/support/ngword/cog.py                   NGWord
//!     panel_recovery core/support/panel_recovery/cog.py           PanelRecoveryCog
//!     person_analysis core/support/person_analysis/cog.py         PersonAnalysisCog
//!     server_analytics core/support/server_analytics/cog.py       ServerAnalyticsCog
//!     server_assist  core/support/server_assist/cog.py            ServerAssistCog
//!     server_setup   core/support/server_setup/cog.py             ServerSetup
//!     stat           core/support/stat/cog.py                     SystemInfoCog
//!     status_updater core/support/status_updater/cog.py           StatusUpdater
//!     terminal       core/support/terminal/cog.py                 TerminalCog
//!     ticket         core/support/ticket/cog.py                   TicketCog
//!     usage_stats    core/support/usage_stats/cog.py              UsageStatsCog
//!
//! 互換メモ:
//! - 旧 cogs.support / 旧各入口から import できた名前は、このファイルから
//!   再エクスポートする（テストのパッチ先・他モジュールからの参照を維持）。
//! - RECOVERY_WAIT_SECONDS はこのファイルで定義する。実装
//!   （core/support/panel_recovery/cog.py）は実行時にここから読み直す。
//! - ALLOWED_USER_IDS は terminal のものを代表として再エクスポートする
//!   （log_viewer にも同値の別リストがあるが、そちらは実装モジュール側に残る）。
//! - 並び順の制約: core/support/common.py など実装モジュールの一部は
//!   モジュール読み込み時に `from cogs.support import ...` で定数を引くため、
//!   それらの名前（auth / clear / terminal 由来）は SupportCog 本体
//!   （core/support/entry.py）を取り込む前にここで確定させる。

use std::collections::HashMap;

use std::collections::HashSet;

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
fn __xlate_repr_str(__s: &str) -> String {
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
fn __xlate_repr_vec_str(__xs: &[String]) -> String {
    let __parts: Vec<String> = __xs.iter().map(|__s| __xlate_repr_str(__s)).collect();
    format!("[{}]", __parts.join(", "))
}
fn __xlate_py_repr_debug(__s: &str) -> String {
    // Rust Debug of a container -> Python repr shape: single
    // quotes, True/False/None. Partial for strings containing
    // escaped quotes.
    let mut __out = String::new();
    let mut __chars = __s.chars().peekable();
    let mut __in_str = false;
    while let Some(__c) = __chars.next() {
        if __in_str {
            if __c == '\\' {
                if let Some(__n) = __chars.next() {
                    if __n == '"' {
                        __out.push('"');
                    } else {
                        __out.push('\\');
                        __out.push(__n);
                    }
                }
            } else if __c == '"' {
                __out.push('\'');
                __in_str = false;
            } else if __c == '\'' {
                __out.push_str("\\'");
            } else {
                __out.push(__c);
            }
        } else if __c == '"' {
            __out.push('\'');
            __in_str = true;
        } else if __c.is_alphabetic() {
            let mut __word = String::new();
            __word.push(__c);
            while let Some(&__n) = __chars.peek() {
                if __n.is_alphanumeric() || __n == '_' {
                    __word.push(__chars.next().unwrap());
                } else {
                    break;
                }
            }
            match __word.as_str() {
                "true" => __out.push_str("True"),
                "false" => __out.push_str("False"),
                "None" => __out.push_str("None"),
                "Some" => {}
                _ => __out.push_str(&__word),
            }
        } else {
            __out.push(__c);
        }
    }
    __out
}
fn __xlate_repr_vec_bool(__xs: &[bool]) -> String {
    let __parts: Vec<&str> = __xs
        .iter()
        .map(|__b| if *__b { "True" } else { "False" })
        .collect();
    format!("[{}]", __parts.join(", "))
}

// ===== discord.py Cog/Bot registration runtime (2.7.1 metadata) =====
#[derive(Clone, Debug)]
#[allow(dead_code)]
struct __XlateCog {
    meta: serde_json::Value,
}
#[allow(dead_code)]
impl __XlateCog {
    fn new(meta: serde_json::Value) -> Self {
        Self { meta }
    }
    fn placeholder() -> Self {
        Self {
            meta: serde_json::Value::Null,
        }
    }
    fn get_qualified_name(&self) -> String {
        self.meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
    fn get_description(&self) -> String {
        self.meta
            .get("description")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
}
impl PartialEq for __XlateCog {
    fn eq(&self, __other: &Self) -> bool {
        self.meta == __other.meta
    }
}
impl std::fmt::Display for __XlateCog {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Cog {}>", self.get_qualified_name())
    }
}
// Merge a base Cog's registration metadata with a subclass's own:
// qualified_name/description come from the subclass; prefix and
// app commands are inherited and overridden by name (keeping the
// base position, as discord.py collects them through the MRO);
// listeners accumulate base-first.
#[allow(dead_code)]
fn __xlate_cog_meta_merge(
    __base: serde_json::Value,
    __own: serde_json::Value,
) -> serde_json::Value {
    if __base.is_null() {
        return __own;
    }
    let __merge_named = |__key: &str| -> serde_json::Value {
        let mut __out: Vec<serde_json::Value> = Vec::new();
        if let Some(__arr) = __base.get(__key).and_then(|__v| __v.as_array()) {
            __out.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __own.get(__key).and_then(|__v| __v.as_array()) {
            for __item in __arr {
                let __name = __item
                    .get("name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default();
                if let Some(__pos) = __out.iter().position(|__e| {
                    __e.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        == __name
                }) {
                    __out[__pos] = __item.clone();
                } else {
                    __out.push(__item.clone());
                }
            }
        }
        serde_json::Value::Array(__out)
    };
    let mut __listeners: Vec<serde_json::Value> = Vec::new();
    if let Some(__arr) = __base.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    if let Some(__arr) = __own.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    let mut __m = serde_json::Map::new();
    __m.insert(
        "qualified_name".to_string(),
        __own
            .get("qualified_name")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert(
        "description".to_string(),
        __own
            .get("description")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert("commands".to_string(), __merge_named("commands"));
    __m.insert("app_commands".to_string(), __merge_named("app_commands"));
    __m.insert(
        "listeners".to_string(),
        serde_json::Value::Array(__listeners),
    );
    serde_json::Value::Object(__m)
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateCommandTree(std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>);
#[allow(dead_code)]
impl __XlateCommandTree {
    fn add_command(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __cmds = self.0.borrow_mut();
        if __cmds.iter().any(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__cmds);
            __xlate_raise(
                "CommandAlreadyRegistered",
                format!("Command '{}' already registered.", __name),
            );
        }
        __cmds.push(__meta);
    }
    fn remove_command(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __cmds = self.0.borrow_mut();
        if let Some(__pos) = __cmds.iter().position(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            Some(__cmds.remove(__pos))
        } else {
            None
        }
    }
    fn get_commands(&self) -> Vec<serde_json::Value> {
        self.0.borrow().clone()
    }
}
impl PartialEq for __XlateCommandTree {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<CommandTree commands={}>", self.0.borrow().len())
    }
}
#[allow(dead_code)]
struct __XlateBotInner {
    command_prefix: serde_json::Value,
    cogs: Vec<serde_json::Value>,
    commands: Vec<serde_json::Value>,
    app_commands: std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>,
    listeners: Vec<serde_json::Value>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateBot(std::rc::Rc<std::cell::RefCell<__XlateBotInner>>);
#[allow(dead_code)]
impl __XlateBot {
    fn new(command_prefix: serde_json::Value, help_command: bool) -> Self {
        let mut __commands: Vec<serde_json::Value> = Vec::new();
        if help_command {
            // discord.py's default help command, registered before
            // any cog command (oracle-measured metadata).
            let mut __m = serde_json::Map::new();
            __m.insert("name".to_string(), serde_json::json!("help"));
            __m.insert("aliases".to_string(), serde_json::json!([]));
            __m.insert("help".to_string(), serde_json::json!("Shows this message"));
            __m.insert("brief".to_string(), serde_json::Value::Null);
            __m.insert("description".to_string(), serde_json::json!(""));
            __m.insert("usage".to_string(), serde_json::Value::Null);
            __m.insert("hidden".to_string(), serde_json::json!(false));
            __m.insert("enabled".to_string(), serde_json::json!(true));
            __m.insert(
                "params".to_string(),
                serde_json::json!([{
                    "name": "command",
                    "annotation": "Optional[str]",
                    "required": false,
                    "has_default": true,
                    "default": null,
                }]),
            );
            __commands.push(serde_json::Value::Object(__m));
        }
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateBotInner {
            command_prefix,
            cogs: Vec::new(),
            commands: __commands,
            app_commands: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            listeners: Vec::new(),
        })))
    }
    fn placeholder() -> Self {
        Self::new(serde_json::Value::Null, false)
    }
    fn add_cog(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __b = self.0.borrow_mut();
        if __b.cogs.iter().any(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__b);
            __xlate_raise(
                "ClientException",
                format!("Cog named '{}' already loaded", __name),
            );
        }
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            __b.commands.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            __b.app_commands.borrow_mut().extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("listeners").and_then(|__v| __v.as_array()) {
            for __l in __arr {
                let mut __m = serde_json::Map::new();
                __m.insert("cog".to_string(), serde_json::Value::String(__name.clone()));
                __m.insert("event".to_string(), __l.clone());
                __b.listeners.push(serde_json::Value::Object(__m));
            }
        }
        __b.cogs.push(__meta);
    }
    fn remove_cog(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __b = self.0.borrow_mut();
        let __pos = __b.cogs.iter().position(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        })?;
        let __meta = __b.cogs.remove(__pos);
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.commands.retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.app_commands.borrow_mut().retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        __b.listeners.retain(|__l| {
            __l.get("cog")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                != __name
        });
        Some(__meta)
    }
    fn get_cog_meta(&self, __name: &str) -> Option<serde_json::Value> {
        self.0
            .borrow()
            .cogs
            .iter()
            .find(|__c| {
                __c.get("qualified_name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default()
                    == __name
            })
            .cloned()
    }
    fn get_cogs(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        for __c in &__b.cogs {
            let __name = __c
                .get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                .to_string();
            __m.insert(__name, __c.clone());
        }
        serde_json::Value::Object(__m)
    }
    fn get_command_prefix(&self) -> serde_json::Value {
        self.0.borrow().command_prefix.clone()
    }
    fn get_tree(&self) -> __XlateCommandTree {
        __XlateCommandTree(self.0.borrow().app_commands.clone())
    }
    fn registration_snapshot(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("command_prefix".to_string(), __b.command_prefix.clone());
        __m.insert(
            "cogs".to_string(),
            serde_json::Value::Array(
                __b.cogs
                    .iter()
                    .map(|__c| {
                        __c.get("qualified_name")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null)
                    })
                    .collect(),
            ),
        );
        __m.insert(
            "commands".to_string(),
            serde_json::Value::Array(__b.commands.clone()),
        );
        __m.insert(
            "app_commands".to_string(),
            serde_json::Value::Array(__b.app_commands.borrow().clone()),
        );
        __m.insert(
            "listeners".to_string(),
            serde_json::Value::Array(__b.listeners.clone()),
        );
        serde_json::Value::Object(__m)
    }
}
impl PartialEq for __XlateBot {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Bot cogs={}>", self.0.borrow().cogs.len())
    }
}
// Opaque transport values: only their identity as command
// callback parameters is modelled.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateContext;
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateInteraction;
impl std::fmt::Display for __XlateContext {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Context>")
    }
}
impl std::fmt::Display for __XlateInteraction {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Interaction>")
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `importlib` has no Rust mapping (cogs/support.py:45:0)

// import logging (mapped)

// import discord.ext (subset mapped)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.support")))
}

pub fn __global_FAILED_FEATURES() -> &'static std::sync::Mutex<HashMap<String, String>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, String>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

// project import `core.support` resolved via crate::

pub use crate::core::support::guild_settings::get_store;

pub use crate::core::support::auth::cog::auth_settings;
pub use crate::core::support::auth::cog::sanitize_webhook_name;
pub use crate::core::support::auth::cog::QuestionModal;
pub use crate::core::support::auth::cog::VerificationCog;
pub use crate::core::support::auth::cog::VerifyView;
pub use crate::core::support::auth::cog::INTRO_CHANNEL_ID;
pub use crate::core::support::auth::cog::PANEL_SETTINGS_ID;
pub use crate::core::support::auth::cog::WEBHOOK_NAME;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::SUCCESS;
// UNIMPLEMENTED: project import `core.support.auth.cog` has unresolved symbol(s): get_intro_webhook, role_failure_reason, sync_category_perms (cogs/support.py:63:0)

pub use crate::core::support::clear::cog::ClearCog;
pub use crate::core::support::clear::cog::MAX_CLEAR;

pub use crate::core::support::terminal::cog::TerminalCog;
pub use crate::core::support::terminal::cog::TerminalModal;
pub use crate::core::support::terminal::cog::TerminalView;
// UNIMPLEMENTED: project import `core.support.terminal.cog` has unresolved symbol(s): TARGET_DIR, run_interactive_terminal, guild_list_messages (cogs/support.py:83:0)

pub const RECOVERY_WAIT_SECONDS: f64 = 1.5;

pub use crate::core::support::entry::*;

// UNIMPLEMENTED: project import `core.support.daily_report.cog` has unresolved symbol(s): DailyReportCog (cogs/support.py:114:0)

pub use crate::core::support::earthquake::cog::EarthquakeCog;

pub use crate::core::help::help::command_catalog::permission_label;
pub use crate::core::support::errorhandler::cog::_cog_overrides;
pub use crate::core::support::errorhandler::cog::_with_usage;
pub use crate::core::support::errorhandler::cog::classify;
pub use crate::core::support::errorhandler::cog::new_error_id;
pub use crate::core::support::errorhandler::cog::prefix_has_local_handler;
pub use crate::core::support::errorhandler::cog::prefix_usage;
pub use crate::core::support::errorhandler::cog::unexpected_message;
pub use crate::core::support::errorhandler::cog::ErrorHandler;
// UNIMPLEMENTED: project import `core.support.errorhandler.cog` has unresolved symbol(s): _permissions_text, app_has_local_handler (cogs/support.py:124:0)

pub use crate::core::support::emojis::CROCK;
// UNIMPLEMENTED: project import `core.support.globalchat.cog` has unresolved symbol(s): GlobalChatCog (cogs/support.py:141:0)

pub use crate::core::support::localization::cog::install_discord_localization;
pub use crate::core::support::localization::cog::LanguageSelect;
pub use crate::core::support::localization::cog::LanguageView;
pub use crate::core::support::localization::cog::LocalizationCog;
pub use crate::core::support::localization::cog::_PATCHED;

pub use crate::core::support::log_viewer::cog::is_log_allowed;
pub use crate::core::support::log_viewer::cog::LogViewer;

pub use crate::core::support::muted::cog::Muted;
pub use crate::core::support::muted::cog::NAMESPACE;
// UNIMPLEMENTED: project import `core.support.muted.cog` has unresolved symbol(s): parse_guild (cogs/support.py:167:0)

pub use crate::core::support::ngword::cog::contains_ng;
pub use crate::core::support::ngword::cog::contains_ng_char;
pub use crate::core::support::ngword::cog::normalize_kana;
pub use crate::core::support::ngword::cog::NGGame;
pub use crate::core::support::ngword::cog::NGWord;
pub use crate::core::support::ngword::cog::PlayPanel;
pub use crate::core::support::ngword::cog::COLOR;
pub use crate::core::support::ngword::cog::DEFAULT_MINUTES;
pub use crate::core::support::ngword::cog::GAME_SECONDS;
pub use crate::core::support::ngword::cog::MAX_PLAYERS;
pub use crate::core::support::ngword::cog::MIN_PLAYERS;
pub use crate::core::support::ngword::cog::MODES;
pub use crate::core::support::ngword::cog::NG_WORDS;
pub use crate::core::support::ngword::cog::RECRUIT_SECONDS;
pub use crate::core::support::ngword::cog::TIME_CHOICES;
// UNIMPLEMENTED: project import `core.support.ngword.cog` has unresolved symbol(s): _SMALL, PlayView (cogs/support.py:172:0)

pub use crate::core::support::panel_recovery::cog::PanelRecoveryCog;
pub use crate::core::support::panel_recovery::cog::CUSTOM_ID_PREFIX;
pub use crate::core::support::panel_recovery::cog::FALLBACK_MESSAGE;
// UNIMPLEMENTED: project import `core.support.panel_recovery.cog` has unresolved symbol(s): build_panel (cogs/support.py:197:0)

pub use crate::core::support::person_analysis::cog::PersonAnalysisCog;
pub use crate::core::support::person_analysis::cog::PersonAnalysisView;
// UNIMPLEMENTED: project import `core.support.person_analysis.cog` has unresolved symbol(s): message_targets (cogs/support.py:208:0)

pub use crate::core::support::server_analytics::cog::ServerAnalyticsCog;
pub use crate::core::support::server_analytics::cog::ServerAnalyticsView;

pub use crate::core::support::server_assist::cog::ServerAssistCog;
pub use crate::core::support::server_assist::discover_features;
pub use crate::core::support::server_assist::has_manage_permission;

pub use crate::core::support::server_setup::cog::build_welcome_view;
pub use crate::core::support::server_setup::cog::can_post;
pub use crate::core::support::server_setup::cog::can_post_v2;
pub use crate::core::support::server_setup::cog::format_onboarding_report;
pub use crate::core::support::server_setup::cog::format_permission_report;
pub use crate::core::support::server_setup::cog::has_missing_permissions;
pub use crate::core::support::server_setup::cog::welcome_stats;
pub use crate::core::support::server_setup::cog::ServerSetup;
pub use crate::core::support::server_setup::cog::WelcomeView;
pub use crate::core::support::server_setup::cog::EMBED_COLOR;
pub use crate::core::support::server_setup::cog::ONBOARDING_SECTION;
pub use crate::core::support::server_setup::cog::SITE_URL;
pub use crate::core::support::server_setup::cog::SUPPORT_SERVER_URL;
pub use crate::core::support::server_setup::cog::WELCOME_VERSION;
// UNIMPLEMENTED: project import `core.support.server_setup.cog` has unresolved symbol(s): pick_welcome_channel, pick_welcome_channel_v2, _missing, check_permissions, check_onboarding_permissions (cogs/support.py:234:0)

pub use crate::core::support::stat::cog::SystemInfoCog;

pub use crate::core::support::status_updater::cog::_ensure_log_output;
pub use crate::core::support::status_updater::cog::truncate_text;
pub use crate::core::support::status_updater::cog::STATUS_MODE;
pub use crate::core::support::status_updater::cog::STATUS_SOURCE;
pub use crate::core::support::status_updater::cog::TEXT_TEMPLATE;
pub use crate::core::support::status_updater::cog::UPDATE_MINUTES;
// UNIMPLEMENTED: project import `core.support.status_updater.cog` has unresolved symbol(s): StatusUpdater (cogs/support.py:265:0)

pub use crate::core::support::ticket::cog::_int_list;
pub use crate::core::support::ticket::cog::_normalize_assignments;
pub use crate::core::support::ticket::cog::_normalize_types;
pub use crate::core::support::ticket::cog::_ticket_embed;
pub use crate::core::support::ticket::cog::build_transcript;
pub use crate::core::support::ticket::cog::format_ticket_types;
pub use crate::core::support::ticket::cog::get_ticket_settings;
pub use crate::core::support::ticket::cog::parse_ticket_types;
pub use crate::core::support::ticket::cog::TicketCog;
pub use crate::core::support::ticket::cog::TicketPanelView;
pub use crate::core::support::ticket::cog::TicketRoomView;
pub use crate::core::support::ticket::cog::MAX_TICKET_TYPES;
pub use crate::core::support::ticket::cog::TICKET_MODE_CHANNEL;
pub use crate::core::support::ticket::cog::TICKET_MODE_THREAD;
pub use crate::core::support::ticket::cog::TICKET_SECTION;
pub use crate::core::support::ticket::cog::TRANSCRIPT_LIMIT;
// UNIMPLEMENTED: project import `core.support.ticket.cog` has unresolved symbol(s): TicketModeSelect, TicketChannelSelect, TicketCategorySelect, TicketViewerRoleSelect, TicketAdvancedButton, TicketSettingsView, TicketIdsModal, TicketTypesModal, TicketTranscriptChannelSelect, TicketAdvancedSettingsView, TicketAssignView (cogs/support.py:280:0)

pub use crate::core::support::usage_stats::cog::_action_label;
pub use crate::core::support::usage_stats::cog::_started_date;
pub use crate::core::support::usage_stats::cog::UsageStatsCog;

pub const _FEATURE_MODULES: (
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
) = (
    ("allstats", "core.support.allstats.cog"),
    ("auth", "core.support.auth.cog"),
    ("bot_status", "core.support.bot_status.cog"),
    ("clear", "core.support.clear.cog"),
    ("daily_report", "core.support.daily_report.cog"),
    ("earthquake", "core.support.earthquake.cog"),
    ("errorhandler", "core.support.errorhandler.cog"),
    ("globalchat", "core.support.globalchat.cog"),
    ("localization", "core.support.localization.cog"),
    ("log_viewer", "core.support.log_viewer.cog"),
    ("muted", "core.support.muted.cog"),
    ("ngword", "core.support.ngword.cog"),
    ("panel_recovery", "core.support.panel_recovery.cog"),
    ("person_analysis", "core.support.person_analysis.cog"),
    ("server_analytics", "core.support.server_analytics.cog"),
    ("public_ranking", "core.support.public_ranking.cog"),
    ("server_assist", "core.support.server_assist.cog"),
    ("server_setup", "core.support.server_setup.cog"),
    ("stat", "core.support.stat.cog"),
    ("status_updater", "core.support.status_updater.cog"),
    ("support", "core.support.entry"),
    ("terminal", "core.support.terminal.cog"),
    ("ticket", "core.support.ticket.cog"),
    ("usage_stats", "core.support.usage_stats.cog"),
    ("worldbox", "core.support.worldbox.cog"),
);

pub async fn setup(bot: __XlateBot) {
    for (_label, _module_path) in {
        let __t = (_FEATURE_MODULES);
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
            __t.15.clone(),
            __t.16.clone(),
            __t.17.clone(),
            __t.18.clone(),
            __t.19.clone(),
            __t.20.clone(),
            __t.21.clone(),
            __t.22.clone(),
            __t.23.clone(),
            __t.24.clone(),
        ]
        .into_iter()
    } {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 = __xlate_catch_future((async || -> Option<()> {
                let mut _module = importlib.import_module(_module_path);
                (_module.setup(bot)).await;
                None
            })())
            .await;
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
                                    let _exc: String = __exc.msg.clone();
                                    {
                                        let __k = _label.to_string();
                                        let __v = format!("{}: {}", "str".to_string(), _exc);
                                        __global_FAILED_FEATURES().lock().unwrap().insert(__k, __v);
                                    }
                                    __data_logger().exception(&format!(
                                        "support 機能の読み込みに失敗しました: {}",
                                        _label
                                    ));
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
    }
}

pub fn __data__ALLSTATS_NAMES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "FIELD_VALUE_LIMIT".to_string(),
            "_limit_field_value".to_string(),
            "SystemStatsCog".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __getattr__(name: String) -> Value {
    if __data__ALLSTATS_NAMES().contains(&name) {
        let mut _module = importlib.import_module("core.support.allstats.cog");
        return getattr(_module, name);
    }
    __xlate_raise(
        "AttributeError",
        format!(
            "{}",
            format!(
                "module {} has no attribute {}",
                __xlate_repr_str(&"cogs.support".to_string()),
                __xlate_repr_str(&name)
            )
        ),
    );
}

fn main() {}
