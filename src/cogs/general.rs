//! 汎用系の集約入口（cogs/ 6ファイル化）。
//!
//! このファイルは「目次＋登録表」に徹し、実装はすべて core/general/ 配下にある。
//! 旧入口ファイル（cogs/ai.py など18本）はこのファイルに統合された。
//! （quick だけは独立の入口 cogs/quick.py を持つ。）
//!
//! 対応表（機能 → 実装モジュール → Cog）:
//!     general本体   core/general/entry.py                    GeneralCog
//!     ai            core/general/ai/cog.py                   AICog
//!     circulation   core/general/circulation/cog.py          CirculationCog
//!     commentgacha  core/general/commentgacha/cog.py         CommentGachaCog
//!     d1_test       core/general/d1_test/cog.py              D1TestCog
//!     gauge         core/general/gauge/cog.py                Gauge
//!     garden        core/general/garden/cog.py               GardenCog
//!     ggrks         core/general/ggrks/cog.py                GoogleSearch
//!     imakita       core/general/imakita/cog.py              ImakitaSummaryCog
//!     items         core/general/items/cog.py                ItemsCog
//!     judge_comment core/general/judge_comment/cog.py        JudgeCommentCog
//!     judgement     core/general/judgement/cog.py            JudgeCog
//!     market        core/general/market/cog.py               MarketCog
//!     money_panel   core/general/money_panel/cog.py          MoneyPanelCog
//!     mood          core/general/mood/cog.py                 MoodAnalysis
//!     news          core/general/news/cog.py                 NewsCog
//!     omikuji       core/general/omikuji/cog.py              OmikujiCog
//!     role_shop     core/general/role_shop/cog.py            RoleShopCog
//!     wallet        core/general/wallet/cog.py               WalletCog
//!     weather       core/general/weather/cog.py              WeatherCog
//!     whisper       core/general/whisper/cog.py              WhisperCog
//!     workshop      core/general/workshop/cog.py             WorkshopCog
//!
//! 互換メモ:
//! - 旧 cogs.general / 旧各入口から import できた名前は、このファイルから
//!   再エクスポートする（テストのパッチ先・他モジュールからの参照を維持）。
//!   機能間で同名の私的ヘルパー（_wrap 等）は代表の1つだけを出し、残りは
//!   実装モジュール側に残る。
//! - CHART_PATH / CHART_FONT_PATH の定義は market の実装モジュール
//!   （core/general/market/cog.py）が持つ。集約後は discord.py の拡張ローダが
//!   集約モジュールのインスタンスを二重化し、入口で定義して入口へパッチする
//!   旧来の配置では実装に届かない場合があるため、実装側の所有に統一した
//!   （このファイルからは遅延再エクスポートする）。
//! - 各機能の名前は遅延解決（モジュール __getattr__）。理由は2つ:
//!   (1) ai / imakita / judgement / mood の実装は bs4 / groq / pydantic 等の
//!       任意依存を import するため、未導入環境でも他の機能の名前解決が
//!       巻き添えにならない（旧入口でも未導入環境ではその機能だけが落ちていた）。
//!   (2) カテゴリをまたぐ循環の回避。実装モジュール同士は cogs.general /
//!       cogs.support を経由して参照し合うため、集約入口のトップレベルで
//!       機能モジュールを一括 import すると循環 import になる。
//! - setup() は機能ごとに import して登録する。失敗した機能は FAILED_FEATURES
//!   に記録し、ログに残して次へ進む（main.py が入口ファイルごとに握っていた
//!   障害分離の再現。tests/test_cog_loading.py が FAILED_FEATURES を検査する）。
//! - 並び順の制約: market の実装が読み込み時に `from cogs.general import
//!   INSUFFICIENT` と引くため、wallet の名前は本体取り込みより前に確定させる。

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

// UNIMPLEMENTED: import `importlib` has no Rust mapping (cogs/general.py:57:0)

// import logging (mapped)

// import discord.ext (subset mapped)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.general")))
}

pub fn __global_FAILED_FEATURES() -> &'static std::sync::Mutex<HashMap<String, String>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, String>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub use crate::core::general::wallet::cog::coin_embed;
pub use crate::core::general::wallet::cog::WalletCog;
pub use crate::core::general::wallet::cog::BALANCE_UPDATE_ATTEMPTS;
pub use crate::core::general::wallet::cog::COIN_COLOR;
pub use crate::core::general::wallet::cog::COIN_FILENAME;
pub use crate::core::general::wallet::cog::COIN_SETTER_USER_ID;
pub use crate::core::general::wallet::cog::NEW_USER_BALANCE;
// UNIMPLEMENTED: project import `core.general.wallet.cog` has unresolved symbol(s): read_user_balance, COIN_PATH (cogs/general.py:72:0)

pub use crate::core::general::entry::*;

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
) = (
    ("ai", "core.general.ai.cog"),
    ("circulation", "core.general.circulation.cog"),
    ("commentgacha", "core.general.commentgacha.cog"),
    ("d1_test", "core.general.d1_test.cog"),
    ("gauge", "core.general.gauge.cog"),
    ("garden", "core.general.garden.cog"),
    ("general", "core.general.entry"),
    ("ggrks", "core.general.ggrks.cog"),
    ("imakita", "core.general.imakita.cog"),
    ("items", "core.general.items.cog"),
    ("judge_comment", "core.general.judge_comment.cog"),
    ("judgement", "core.general.judgement.cog"),
    ("market", "core.general.market.cog"),
    ("money_panel", "core.general.money_panel.cog"),
    ("mood", "core.general.mood.cog"),
    ("news", "core.general.news.cog"),
    ("omikuji", "core.general.omikuji.cog"),
    ("role_shop", "core.general.role_shop.cog"),
    ("wallet", "core.general.wallet.cog"),
    ("weather", "core.general.weather.cog"),
    ("whisper", "core.general.whisper.cog"),
    ("workshop", "core.general.workshop.cog"),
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
                                        "general 機能の読み込みに失敗しました: {}",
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

pub const _LAZY_FEATURE_MODULES: &[(&str, &str)] = &[
    ("AICog", "core.general.ai.cog"),
    ("BALANCE_UPDATE_ATTEMPTS", "core.general.wallet.cog"),
    ("BOX_ID", "core.general.items.cog"),
    ("BuyLotteryView", "core.general.circulation.cog"),
    ("BuyMachineView", "core.general.workshop.cog"),
    ("CATEGORIES", "core.general.money_panel.cog"),
    ("CHART_FONT_PATH", "core.general.market.cog"),
    ("CHART_PATH", "core.general.market.cog"),
    ("CATEGORY_LABELS", "core.general.money_panel.cog"),
    ("CHART_FILENAME", "core.general.market.cog"),
    ("CIRCULATION_COLOR", "core.general.circulation.cog"),
    ("COIN_COLOR", "core.general.wallet.cog"),
    ("COIN_FILENAME", "core.general.wallet.cog"),
    ("COIN_PATH", "core.general.wallet.cog"),
    ("COIN_SETTER_USER_ID", "core.general.wallet.cog"),
    ("COOLDOWN_SECONDS", "core.general.imakita.cog"),
    ("COUNTER_SECONDS", "core.general.gauge.cog"),
    ("CirculationCog", "core.general.circulation.cog"),
    ("CommentGachaCog", "core.general.commentgacha.cog"),
    ("CraftView", "core.general.workshop.cog"),
    ("D1TestCog", "core.general.d1_test.cog"),
    ("DEFAULT_D1_ENDPOINT", "core.general.d1_test.cog"),
    ("DeleteProductView", "core.general.role_shop.cog"),
    ("FAILURE_MESSAGE", "core.general.imakita.cog"),
    ("GAME_ID", "core.general.gauge.cog"),
    ("GUESS_SECONDS", "core.general.gauge.cog"),
    ("GamePanelView", "core.general.gauge.cog"),
    ("GardenCog", "core.general.garden.cog"),
    ("GeneralCog", "core.general.entry"),
    ("GeneralGenreSelect", "core.general.panel"),
    ("GeneralHistorySelect", "core.general.panel"),
    ("GeneralPanel", "core.general.panel"),
    ("Gauge", "core.general.gauge.cog"),
    ("GaugeGame", "core.general.gauge.cog"),
    ("GoogleSearch", "core.general.ggrks.cog"),
    ("HINT_SECONDS", "core.general.gauge.cog"),
    ("HISTORY_AUTO_DEFAULT", "core.general.ai.cog"),
    ("HISTORY_AUTO_MAX", "core.general.ai.cog"),
    ("HISTORY_JUDGE_PROMPT", "core.general.ai.cog"),
    ("HISTORY_LIMIT", "core.general.imakita.cog"),
    ("HintModal", "core.general.gauge.cog"),
    ("INSUFFICIENT", "core.general.wallet.cog"),
    ("ITEMS_COLOR", "core.general.items.cog"),
    ("ITEM_INVALID_INPUT", "core.general.items.cog"),
    ("ITEM_NOT_FOUND", "core.general.items.cog"),
    ("ImakitaSummaryCog", "core.general.imakita.cog"),
    ("ItemAmountModal", "core.general.items.cog"),
    ("ItemPickView", "core.general.items.cog"),
    ("ItemQuantityModal", "core.general.items.cog"),
    ("ItemsCog", "core.general.items.cog"),
    ("ItemsView", "core.general.items.cog"),
    ("JUDGE_TYPES", "core.general.judgement.cog"),
    ("JudgeCog", "core.general.judgement.cog"),
    ("JudgeCommentCog", "core.general.judge_comment.cog"),
    ("LEVELS", "core.general.judgement.cog"),
    ("LEVEL_SCORES", "core.general.judgement.cog"),
    ("LOTTERY_ID", "core.general.circulation.cog"),
    ("LotteryView", "core.general.circulation.cog"),
    ("MARKET_COLOR", "core.general.market.cog"),
    ("MARKET_INVALID_AMOUNT", "core.general.market.cog"),
    ("MAX_HISTORY_CHARS", "core.general.imakita.cog"),
    ("MAX_HISTORY_MESSAGES", "core.general.imakita.cog"),
    ("MAX_PLAYERS", "core.general.gauge.cog"),
    ("MINING_ID", "core.general.circulation.cog"),
    ("MIN_PLAYERS", "core.general.gauge.cog"),
    ("MODEL", "core.general.imakita.cog"),
    ("MONEY_PANEL_COLOR", "core.general.money_panel.cog"),
    ("MarketCog", "core.general.market.cog"),
    ("MarketView", "core.general.market.cog"),
    ("MiningView", "core.general.circulation.cog"),
    ("MoneyPanelCog", "core.general.money_panel.cog"),
    ("MoneyPanelView", "core.general.money_panel.cog"),
    ("MoodAnalysis", "core.general.mood.cog"),
    ("OmikujiCog", "core.general.omikuji.cog"),
    ("NEW_USER_BALANCE", "core.general.wallet.cog"),
    ("RECRUIT_SECONDS", "core.general.gauge.cog"),
    ("RankingsView", "core.general.entry"),
    ("RegisterModal", "core.general.role_shop.cog"),
    ("RegisterRoleView", "core.general.role_shop.cog"),
    ("RoleShopCog", "core.general.role_shop.cog"),
    ("RoleShopView", "core.general.role_shop.cog"),
    ("SCALE", "core.general.gauge.cog"),
    ("SHORTCUT_ROOTS", "core.general.entry"),
    ("SHOP_COLOR", "core.general.role_shop.cog"),
    ("ShortcutManagerView", "core.general.shortcuts"),
    ("ShortcutMessageInteraction", "core.general.shortcuts"),
    ("ShortcutRootPanel", "core.general.shortcuts"),
    ("SHOP_ID", "core.general.items.cog"),
    ("StealTargetSelect", "core.general.circulation.cog"),
    ("StealView", "core.general.circulation.cog"),
    ("TARGET_SCORE", "core.general.gauge.cog"),
    ("TRIGGER_PHRASE", "core.general.imakita.cog"),
    ("TradeModal", "core.general.market.cog"),
    ("WORKSHOP_COLOR", "core.general.workshop.cog"),
    ("WORKSHOP_ID", "core.general.workshop.cog"),
    ("WeatherCog", "core.general.weather.cog"),
    ("WhisperCog", "core.general.whisper.cog"),
    ("WhisperModal", "core.general.whisper.cog"),
    ("WhisperView", "core.general.whisper.cog"),
    ("WorkshopCog", "core.general.workshop.cog"),
    ("WorkshopView", "core.general.workshop.cog"),
    ("_SESSION_LABELS", "core.general.money_panel.cog"),
    ("_build_rating_model", "core.general.judgement.cog"),
    ("_craft_embed", "core.general.workshop.cog"),
    ("_fmt_minutes", "core.general.circulation.cog"),
    ("_fmt_tokens", "core.general.market.cog"),
    ("_item_name", "core.general.circulation.cog"),
    ("_item_pick_options", "core.general.items.cog"),
    ("_items_embed", "core.general.items.cog"),
    ("_judge_history", "core.general.ai.cog"),
    ("_lottery_embed", "core.general.circulation.cog"),
    ("_market_embed", "core.general.market.cog"),
    ("_mining_embed", "core.general.circulation.cog"),
    ("_parse_history_decision", "core.general.ai.cog"),
    ("_render_chart", "core.general.market.cog"),
    ("_reply_without_localization", "core.general.ai.cog"),
    ("_send_item_pick", "core.general.items.cog"),
    ("_shop_lines", "core.general.items.cog"),
    ("_steal_embed", "core.general.circulation.cog"),
    ("_tier_lines", "core.general.workshop.cog"),
    ("_with_history", "core.general.ai.cog"),
    ("_workshop_embed", "core.general.workshop.cog"),
    ("as_panel_v2", "core.general.circulation.cog"),
    ("circulation_action_failed", "core.general.circulation.cog"),
    ("coin_embed", "core.general.wallet.cog"),
    ("craft_action_failed", "core.general.workshop.cog"),
    ("edit_message_v2", "core.general.money_panel.cog"),
    ("edit_panel_v2", "core.general.circulation.cog"),
    ("gauge_panel", "core.general.gauge.cog"),
    ("guild_locale", "core.general.imakita.cog"),
    ("item_action_failed", "core.general.items.cog"),
    ("market_trade_failed", "core.general.market.cog"),
    ("render_gauge", "core.general.gauge.cog"),
    ("shop_embed", "core.general.role_shop.cog"),
    ("status_embed", "core.general.money_panel.cog"),
    ("text_panel", "core.general.gauge.cog"),
    ("workshop_action_failed", "core.general.workshop.cog"),
];

pub fn __getattr__(name: String) -> Value {
    let mut _module_path = _LAZY_FEATURE_MODULES
        .iter()
        .find(|(__k, _)| *__k == name)
        .map(|(_, __v)| *__v);
    if _module_path.is_some() {
        let mut _module = importlib.import_module(_module_path);
        return getattr(_module, name);
    }
    __xlate_raise(
        "AttributeError",
        format!(
            "{}",
            format!(
                "module {} has no attribute {}",
                __xlate_repr_str(&"cogs.general".to_string()),
                __xlate_repr_str(&name)
            )
        ),
    );
}

fn main() {}
