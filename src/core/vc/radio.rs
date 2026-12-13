//! 24/7 ラジオ（/vc のアクション ``radio_panel``）。
//!
//! - 流すのは、各局が公式に公開しているストリーム URL の再生だけ。再配信・録音・
//!   ダウンロードはしない。収録局は、外部プレイヤーでの再生を公式に案内している
//!   SomaFM と Nightride FM のみ（YouTube 等、外部再生が規約で禁じられている
//!   音源は扱わない）。
//! - 接続は core/vc/voice_session の共有リース ``radio`` として持ち、再生は
//!   voice_media のミキサー経由（音楽・読み上げと併用できる）。
//! - 24/7 モード（サーバー設定 guild_settings の ``radio`` セクションに保存）:
//!   ON の間は誰もいなくても自動退出せず（idle_exempt）、切断・Bot 再起動の
//!   あともスーパーバイザーが同じチャンネル・同じ局で復帰させる。
//!   24/7 の切替はサーバー管理権限（manage_guild）がある人だけ。

use std::collections::HashMap;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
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
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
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

// import asyncio (mapped)

// import dataclasses (mapped)

// import logging (mapped)

// typing import (Any, Optional) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/radio.py:21:0)

// import discord.ext (subset mapped)

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::SUCCESS;

pub use crate::core::support::guild_settings::get_store;

pub use crate::core::support::legacy::Responder;

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/radio.py:27:0)

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/radio.py:28:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.vc.radio"))
}

pub const FEATURE: &str = "radio";

pub const SOURCE_KEY: &str = "radio";

pub const SECTION: &str = "radio";

pub const RESTART_BACKOFF_START: f64 = 5.0;

pub const RESTART_BACKOFF_MAX: f64 = 60.0;

pub const FFMPEG_BEFORE_OPTIONS: &str = "-reconnect 1 -reconnect_streamed 1 -reconnect_delay_max 5";

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Station {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub url: String,
}
impl std::fmt::Display for Station {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Station(")?;
        write!(
            __f,
            "id='{}'",
            self.id.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "name='{}'",
            self.name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "desc='{}'",
            self.desc.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "url='{}'",
            self.url.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl Station {
    pub fn __xlate_placeholder() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            desc: String::new(),
            url: String::new(),
        }
    }
    pub fn new(id: String, name: String, desc: String, url: String) -> Self {
        Self {
            id,
            name,
            desc,
            url,
        }
    }
}

pub const DEFAULT_STATION: &str = "groovesalad";

pub fn clean_radio_settings(mut raw: &Value) -> Value {
    raw = if (raw.is_object()) {
        (raw).clone()
    } else {
        serde_json::Value::Object(vec![].into_iter().collect())
    };
    let mut station = __get(&raw, "station");
    if !STATION_BY_ID.contains_key(&station) {
        station = DEFAULT_STATION;
    }
    let mut channel_id = __get(&raw, "channel_id");
    if !(channel_id.is_boolean() || channel_id.is_i64() || channel_id.is_u64())
        || ({
            let _ = &{
                let __v = &(channel_id);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            };
            false
        })
        || {
            let __v = &(channel_id);
            if let Some(__b) = __v.as_bool() {
                __b as i64
            } else {
                __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
            }
        } <= 0
    {
        channel_id = {
            let _ = (());
            &serde_json::Value::Null
        };
    }
    serde_json::Value::Object(
        vec![
            (("station").to_string(), (station).clone()),
            (("channel_id").to_string(), (channel_id).clone()),
            (
                ("always_on").to_string(),
                serde_json::to_value(
                    &(__truthy(
                        &(__get_or(&raw, "always_on", serde_json::to_value(&(false)).unwrap())),
                    )),
                )
                .unwrap(),
            ),
            (
                ("playing").to_string(),
                serde_json::to_value(
                    &(__truthy(
                        &(__get_or(&raw, "playing", serde_json::to_value(&(false)).unwrap())),
                    )),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn radio_settings(guild_id: i64) -> Value {
    clean_radio_settings(&(get_store().get(guild_id, SECTION.to_string())))
}

pub async fn save_radio_settings(guild_id: i64, values: HashMap<String, Value>) -> Value {
    (todo!("UNIMPLEMENTED: keyword arguments are not supported")).await
}

// UNIMPLEMENTED: function make_stream_source: return type annotation has no Rust equivalent in v1 (core/vc/radio.py:95:0)

#[derive(Clone, Debug, PartialEq)]
pub struct RadioState {
    pub guild_id: i64,
    pub station_id: String,
    pub channel_id: Option<i64>,
    pub desired: bool,
    pub backoff: f64,
    pub restart_task: Option<Task>,
}
impl std::fmt::Display for RadioState {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "RadioState(")?;
        write!(__f, "guild_id={}", self.guild_id)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "station_id='{}'",
            self.station_id.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "channel_id={:?}", self.channel_id)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "desired={}",
            if self.desired { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "backoff={}", __xlate_fmt_f64(self.backoff))?;
        write!(__f, ", ")?;
        write!(__f, "restart_task={:?}", self.restart_task)?;
        write!(__f, ")")
    }
}
impl RadioState {
    pub fn __xlate_placeholder() -> Self {
        Self {
            guild_id: 0i64,
            station_id: String::new(),
            channel_id: None,
            desired: false,
            backoff: 0.0f64,
            restart_task: None,
        }
    }
    pub fn new(
        guild_id: i64,
        station_id: String,
        channel_id: Option<i64>,
        desired: bool,
        backoff: f64,
        restart_task: Option<Task>,
    ) -> Self {
        Self {
            guild_id,
            station_id,
            channel_id,
            desired,
            backoff,
            restart_task,
        }
    }
}

pub struct RadioCog {
    pub __base: __XlateCog,
    pub bot: __XlateBot,
    pub manager: crate::core::vc::voice_session::VoiceSessionManager,
    pub _states: HashMap<i64, RadioState>,
}
impl RadioCog {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateCog::new({
                let mut __m = serde_json::Map::new();
                __m.insert(
                    "qualified_name".to_string(),
                    serde_json::Value::String("RadioCog".to_string()),
                );
                __m.insert(
                    "description".to_string(),
                    serde_json::Value::String("".to_string()),
                );
                __m.insert("commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert("app_commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert("listeners".to_string(), serde_json::Value::Array(vec![]));
                serde_json::Value::Object(__m)
            }),
            bot: __XlateBot::placeholder(),
            manager: VoiceSessionManager::__xlate_placeholder(),
            _states: std::collections::HashMap::new(),
        }
    }
    pub fn new(bot: __XlateBot) -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.bot = bot.clone();
        __this.manager = get_manager(bot);
        __this._states = serde_json::Value::Object(vec![].into_iter().collect());
        __this
    }
    pub fn __xlate_cog_meta(&self) -> serde_json::Value {
        self.__base.meta.clone()
    }
    pub fn get_qualified_name(&self) -> String {
        "RadioCog".to_string()
    }
    pub fn get_description(&self) -> String {
        "".to_string()
    }
    pub async fn cog_load(&self) {
        self._supervisor.start();
    }
    pub async fn cog_unload(&self) {
        self._supervisor.cancel();
        for state in self._states.values().cloned().collect::<Vec<_>>() {
            if state.restart_task.is_some() && !(state.restart_task.done()) {
                state.restart_task.cancel();
            }
        }
    }
    pub fn _state(&self, guild_id: i64) -> RadioState {
        let mut state = self._states.get(&guild_id).cloned();
        if state.is_none() {
            // UNIMPLEMENTED: chained assignment (`a = b = ...`) is unsupported (core/vc/radio.py:133:12)
        }
        (state).unwrap()
    }
    pub fn session_has_radio(&self, guild_id: i64) -> bool {
        let mut session = self.manager.get(guild_id);
        session.is_some()
            && (session.feature == FEATURE || session.shared_leases.contains(&FEATURE))
    }
    // UNIMPLEMENTED: function `start_radio` has unannotated parameter(s): text_channel (core/vc/radio.py:143:4)
    // UNIMPLEMENTED: function `_play` has unannotated parameter(s): vc (core/vc/radio.py:168:4)
    pub fn _schedule_restart(&self, guild_id: i64) {
        let mut state = self._state(guild_id);
        if state.restart_task.is_some() && !(state.restart_task.done()) {
            return;
        }
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (loop) escape into enclosing scope (core/vc/radio.py:185:8)
        state.restart_task = r#loop.create_task(self._restart_job(guild_id));
    }
    pub async fn _restart_job(&self, guild_id: i64) {
        let mut state = self._state(guild_id);
        // UNIMPLEMENTED: `await` inside `try`/`except` with a cancellation-catching handler, a `finally`, or outside an async function is unsupported (Rust cancellation drops the future instead of raising CancelledError) (core/vc/radio.py:193:8)
        state.backoff = (RESTART_BACKOFF_MAX).min(state.backoff * 2.0);
        if !(state.desired) {
            return;
        }
        let mut guild =
            todo!("UNIMPLEMENTED: discord transport method .get_guild() is unsupported");
        let mut vc = if guild.is_some() {
            getattr(guild, "voice_client", ())
        } else {
            ()
        };
        if !(self.session_has_radio(guild_id)) || vc.is_none() || !(vc.is_connected()) {
            return;
        }
        if has_audio_source(vc, SOURCE_KEY) {
            return;
        }
        self._play(
            guild_id,
            vc,
            STATION_BY_ID
                .get(&state.station_id)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", state.station_id)))
                .clone(),
        );
    }
    pub async fn stop_radio(&self, guild_id: i64) -> bool {
        let mut state = self._states.get(&guild_id).cloned();
        if state.is_some() {
            state.desired = false;
            if state.restart_task.is_some() && !(state.restart_task.done()) {
                state.restart_task.cancel();
            }
        }
        let mut released = (self.manager.release(
            Some(guild_id),
            Some(FEATURE.to_string()),
            "stop",
            (),
            (),
            true,
        ))
        .await;
        (save_radio_settings(
            guild_id,
            HashMap::from([
                (
                    "playing".to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (
                    "always_on".to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
            ]),
        ))
        .await;
        released
    }
    pub fn _on_session_cleanup(&self, guild_id: i64, reason: String) {
        let mut guild =
            todo!("UNIMPLEMENTED: discord transport method .get_guild() is unsupported");
        let mut vc = if guild.is_some() {
            getattr(guild, "voice_client", ())
        } else {
            ()
        };
        if vc.is_some() {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_1: Option<()> = None;
                let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_0 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        remove_audio_source(vc, SOURCE_KEY, (), false);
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
                                let __h_res_3 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().debug(&format!(
                                            "guild {}: ラジオ音源の除去に失敗しました",
                                            guild_id
                                        ));
                                        None
                                    }),
                                );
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
        let mut state = self._states.get(&guild_id).cloned();
        if state.is_some() {
            if state.restart_task.is_some() && !(state.restart_task.done()) {
                state.restart_task.cancel();
            }
            if !(__truthy(
                &((radio_settings(guild_id))
                    .get("always_on")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "always_on")))
                    .clone()),
            )) {
                state.desired = false;
            }
        }
    }
    // UNIMPLEMENTED: decorator `@tasks.loop(seconds=60)` is unsupported by default (core/vc/radio.py:240:4)
    pub async fn _supervisor(&self) {
        let mut store = get_store();
        {
            __xlate_install_exc_hook();
            let mut __try_ret_5: Option<()> = None;
            let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_4 = __xlate_catch_future((async || -> Option<()> {
                (store.ensure_loaded()).await;
                None
            })())
            .await;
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
                            let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "ラジオの監視に失敗しました（設定の読み込み）"
                                    ));
                                    return Some(());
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
                return;
            }
        }
        for (guild_key, raw) in store
            .all_sections(SECTION.to_string())
            .as_object()
            .unwrap()
            .iter()
        {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_9: Option<()> = None;
                let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_8 = __xlate_catch_future((async || -> Option<()> {
                    (self._supervise_guild(
                        &(serde_json::Value::String((guild_key).to_string())),
                        raw,
                    ))
                    .await;
                    None
                })())
                .await;
                match __try_res_8 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_9 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_11 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().exception(&format!(
                                            "guild {}: ラジオの監視に失敗しました",
                                            guild_key
                                        ));
                                        None
                                    }),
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
                    return;
                }
            }
        }
    }
    pub async fn _supervise_guild(&self, guild_key: &Value, raw: &Value) {
        let mut cfg = clean_radio_settings(raw);
        if !(__truthy(
            &({
                let __v = ((cfg)
                    .get("always_on")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "always_on")))
                    .clone())
                .clone();
                if __truthy(&(__v)) {
                    (cfg)
                        .get("playing")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "playing")))
                        .clone()
                } else {
                    __v
                }
            }),
        )) {
            return;
        }
        let mut guild_id: i64 = 0i64;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_13: Option<()> = None;
            let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_12 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    guild_id = (guild_key as i64);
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
                        if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                            let __h_res_15 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    return Some(());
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
        let mut guild =
            todo!("UNIMPLEMENTED: discord transport method .get_guild() is unsupported");
        if guild.is_none()
            || (cfg)
                .get("channel_id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channel_id")))
                .clone()
                .is_none()
        {
            return;
        }
        let mut vc = getattr(guild, "voice_client", ());
        if self.session_has_radio(guild_id) && vc.is_some() && vc.is_connected() {
            if !(has_audio_source(vc, SOURCE_KEY)) {
                self._play(
                    guild_id,
                    vc,
                    STATION_BY_ID
                        .get(
                            &(cfg)
                                .get("station")
                                .unwrap_or_else(|| {
                                    __xlate_raise("KeyError", format!("'{}'", "station"))
                                })
                                .clone(),
                        )
                        .unwrap_or_else(|| {
                            __xlate_raise(
                                "KeyError",
                                format!(
                                    "{:?}",
                                    (cfg)
                                        .get("station")
                                        .unwrap_or_else(|| __xlate_raise(
                                            "KeyError",
                                            format!("'{}'", "station")
                                        ))
                                        .clone()
                                ),
                            )
                        })
                        .clone(),
                );
            }
            return;
        }
        let mut channel = guild.get_channel(
            (cfg)
                .get("channel_id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channel_id")))
                .clone(),
        );
        if channel.is_none() {
            return;
        }
        // UNIMPLEMENTED: except handler for unmodeled exception `VoiceBusy` is unsupported (inheritance hierarchy cannot be verified statically) (core/vc/radio.py:279:8)
    }
    // UNIMPLEMENTED: decorator `@_supervisor.before_loop` is unsupported by default (core/vc/radio.py:287:4)
    pub async fn _supervisor_before(&self) {
        (todo!("UNIMPLEMENTED: discord transport method .wait_until_ready() is unsupported")).await;
    }
    // UNIMPLEMENTED: function `build_panel_embed` has unannotated parameter(s): guild (core/vc/radio.py:291:4)
    pub async fn _radio_panel_impl(&self, r: crate::core::support::legacy::Responder) {
        let mut guild = r.guild();
        if guild.is_none() {
            (r.send(
                &(serde_json::to_value(&(format!("{} サーバー内でのみ使えます。", FAILED)))
                    .unwrap()),
                (),
                (),
                (),
                true,
                false,
                false,
                (),
            ))
            .await;
            return;
        }
        let mut cfg = radio_settings(guild.id);
        let mut view = RadioPanelView::new(
            self,
            guild.id,
            __str_of(
                &((cfg)
                    .get("station")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "station")))
                    .clone()),
            ),
        );
        (r.send(
            {
                let _ = (());
                &serde_json::Value::Null
            },
            self.build_panel_embed(guild, &(cfg)),
            view,
            (),
            true,
            false,
            false,
            (),
        ))
        .await;
    }
}

// UNIMPLEMENTED: class RadioPanelView: inheritance from discord.ui.View is not supported in v1 (core/vc/radio.py:332:0)

pub async fn setup(bot: __XlateBot) {
    {
        let __bot = bot.clone();
        __bot.add_cog(RadioCog::new(bot).__xlate_cog_meta())
    };
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut STATIONS: Vec<Station> = (
            Station::new(
                "groovesalad".to_string(),
                ("SomaFM Groove Salad").to_string(),
                "アンビエント".to_string(),
                "https://ice1.somafm.com/groovesalad-128-mp3".to_string(),
            ),
            Station::new(
                "lush".to_string(),
                ("SomaFM Lush").to_string(),
                "チルアウト".to_string(),
                "https://ice1.somafm.com/lush-128-mp3".to_string(),
            ),
            Station::new(
                "dronezone".to_string(),
                ("SomaFM Drone Zone").to_string(),
                "ドローン／作業用".to_string(),
                "https://ice1.somafm.com/dronezone-128-mp3".to_string(),
            ),
            Station::new(
                "poptron".to_string(),
                ("SomaFM PopTron").to_string(),
                "エレクトロポップ".to_string(),
                "https://ice1.somafm.com/poptron-128-mp3".to_string(),
            ),
            Station::new(
                "secretagent".to_string(),
                ("SomaFM Secret Agent").to_string(),
                "ラウンジ／スパイジャズ".to_string(),
                "https://ice1.somafm.com/secretagent-128-mp3".to_string(),
            ),
            Station::new(
                "nightride".to_string(),
                ("Nightride FM").to_string(),
                "シンセウェーブ".to_string(),
                "https://stream.nightride.fm/nightride.mp3".to_string(),
            ),
        );
        let mut STATION_BY_ID: HashMap<String, Station> = STATIONS
            .iter()
            .map(|s| (((*s).id).clone(), (*s)))
            .collect::<std::collections::HashMap<_, _>>();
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
