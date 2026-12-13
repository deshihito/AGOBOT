//! ゲーム系の集約入口（cogs/ 6ファイル化・最終弾）。
//!
//! このファイルは「目次＋登録表」に徹し、実装はすべて core/game/ 配下にある。
//! 旧入口ファイル57本（cogs/babanuki.py など）はこのファイルに統合された。
//! 入口に本体コードが残っていた3機能（disboard_rta / jinrou /
//! zetamodoki）は、本体を core/game/<機能>/entry.py へ verbatim 移植した
//! （ロガー名 "cogs.dangeon" 等は各 entry.py 内で固定済み）。
//!
//! 対応表（旧入口 → 実装モジュール）:
//!     babanuki           core.game.babanuki.cog
//!     bingo              core.game.bingo.cog
//!     chess              core.game.chess.cog
//!     cipher             core.game.cipher.cog
//!     clan               core.game.clan.cog
//!     codenames          core.game.codenames.cog
//!     connect4           core.game.connect4.cog
//!     daifugo            core.game.daifugo.cog
//!     dice               core.game.dice.cog
//!     disboard_rta       core.game.rta.entry
//!     doubt              core.game.doubt.cog
//!     flash              core.game.flash.cog
//!     gacha              core.game.gacha.cog
//!     gambling           core.game.gambling.cog
//!     game               core.game.hub.cog
//!     game2048           core.game.game2048.cog
//!     giveaway           core.game.giveaway.cog
//!     gomoku             core.game.gomoku.cog
//!     guess              core.game.guess.cog
//!     hanabi             core.game.hanabi.cog
//!     highlow            core.game.highlow.cog
//!     hoshi              core.game.hoshi.cog
//!     insider            core.game.insider.cog
//!     ito                core.game.ito.cog
//!     janken             core.game.janken.cog
//!     jinrou             core.game.jinrou.entry
//!     justone            core.game.justone.cog
//!     koikoi             core.game.koikoi.cog
//!     liardice           core.game.liardice.cog
//!     liequiz            core.game.liequiz.cog
//!     loveletter         core.game.loveletter.cog
//!     majority           core.game.majority.cog
//!     mendou             core.game.mendou.cog
//!     minesweeper        core.game.minesweeper.cog
//!     nonogram           core.game.nonogram.cog
//!     nurupo_rta         core.game.nurupo_rta.cog
//!     nyokki             core.game.nyokki.cog
//!     onenight           core.game.onenight.cog
//!     othello            core.game.othello.cog
//!     poker              core.game.poker.cog
//!     quiz               core.game.quiz.cog
//!     ruins              core.game.ruins.cog
//!     seizon             core.game.seizon.cog
//!     shinkei            core.game.shinkei.cog
//!     shiritori          core.game.shiritori.cog
//!     shogi              core.game.shogi.cog
//!     sokunuke_rta       core.game.sokunuke_rta.cog
//!     sudoku             core.game.sudoku.cog
//!     thirtyone          core.game.thirtyone.cog
//!     trpg               core.game.trpg.cog
//!     twochoice          core.game.twochoice.cog
//!     uno                core.game.uno.cog
//!     wirecut            core.game.wirecut.cog
//!     wordle             core.game.wordle.cog
//!     wordwolf           core.game.wordwolf.cog
//!     yotsuba            core.game.yotsuba.cog
//!     zetamodoki         core.game.zeta.entry
//!
//! 互換メモ:
//! - 旧各入口から import できた名前のうち、機能間で重ならないものは
//!   このファイルから遅延解決（モジュール __getattr__）で再エクスポートする。
//!   機能間で同名の名前（GAME_ID 等の機能別定数や discord 等の共通 import）は
//!   代表を置かず、各実装モジュール側に残る（旧構造でも単一の置き場所は
//!   無かった）。ハブ（旧 cogs/game.py）の名前は core.game.hub.cog を正とする。
//! - setup() は機能ごとに import して登録する。失敗した機能は FAILED_FEATURES
//!   に記録し、ログに残して次へ進む（main.py が入口ファイルごとに握っていた
//!   障害分離の再現。tests/test_cog_loading.py が FAILED_FEATURES を検査する）。

use std::collections::HashMap;

type Counter = Vec<(String, i64)>;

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

// UNIMPLEMENTED: import `importlib` has no Rust mapping (cogs/game.py:81:0)

// import logging (mapped)

// import discord.ext (subset mapped)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.game")))
}

pub fn __global_FAILED_FEATURES() -> &'static std::sync::Mutex<HashMap<String, String>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, String>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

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
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
) = (
    ("babanuki", "core.game.babanuki.cog"),
    ("bingo", "core.game.bingo.cog"),
    ("chess", "core.game.chess.cog"),
    ("cipher", "core.game.cipher.cog"),
    ("clan", "core.game.clan.cog"),
    ("codenames", "core.game.codenames.cog"),
    ("connect4", "core.game.connect4.cog"),
    ("daifugo", "core.game.daifugo.cog"),
    ("dice", "core.game.dice.cog"),
    ("disboard_rta", "core.game.rta.entry"),
    ("doubt", "core.game.doubt.cog"),
    ("flash", "core.game.flash.cog"),
    ("gacha", "core.game.gacha.cog"),
    ("gambling", "core.game.gambling.cog"),
    ("game", "core.game.hub.cog"),
    ("game2048", "core.game.game2048.cog"),
    ("giveaway", "core.game.giveaway.cog"),
    ("gomoku", "core.game.gomoku.cog"),
    ("guess", "core.game.guess.cog"),
    ("hanabi", "core.game.hanabi.cog"),
    ("highlow", "core.game.highlow.cog"),
    ("hoshi", "core.game.hoshi.cog"),
    ("insider", "core.game.insider.cog"),
    ("ito", "core.game.ito.cog"),
    ("janken", "core.game.janken.cog"),
    ("jinrou", "core.game.jinrou.entry"),
    ("justone", "core.game.justone.cog"),
    ("koikoi", "core.game.koikoi.cog"),
    ("liardice", "core.game.liardice.cog"),
    ("liequiz", "core.game.liequiz.cog"),
    ("loveletter", "core.game.loveletter.cog"),
    ("majority", "core.game.majority.cog"),
    ("mendou", "core.game.mendou.cog"),
    ("minesweeper", "core.game.minesweeper.cog"),
    ("nonogram", "core.game.nonogram.cog"),
    ("nurupo_rta", "core.game.nurupo_rta.cog"),
    ("nyokki", "core.game.nyokki.cog"),
    ("onenight", "core.game.onenight.cog"),
    ("othello", "core.game.othello.cog"),
    ("poker", "core.game.poker.cog"),
    ("quiz", "core.game.quiz.cog"),
    ("ruins", "core.game.ruins.cog"),
    ("seizon", "core.game.seizon.cog"),
    ("shinkei", "core.game.shinkei.cog"),
    ("shiritori", "core.game.shiritori.cog"),
    ("shogi", "core.game.shogi.cog"),
    ("sokunuke_rta", "core.game.sokunuke_rta.cog"),
    ("sudoku", "core.game.sudoku.cog"),
    ("thirtyone", "core.game.thirtyone.cog"),
    ("trpg", "core.game.trpg.cog"),
    ("twochoice", "core.game.twochoice.cog"),
    ("uno", "core.game.uno.cog"),
    ("wirecut", "core.game.wirecut.cog"),
    ("wordle", "core.game.wordle.cog"),
    ("wordwolf", "core.game.wordwolf.cog"),
    ("yotsuba", "core.game.yotsuba.cog"),
    ("zetamodoki", "core.game.zeta.entry"),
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
            __t.25.clone(),
            __t.26.clone(),
            __t.27.clone(),
            __t.28.clone(),
            __t.29.clone(),
            __t.30.clone(),
            __t.31.clone(),
            __t.32.clone(),
            __t.33.clone(),
            __t.34.clone(),
            __t.35.clone(),
            __t.36.clone(),
            __t.37.clone(),
            __t.38.clone(),
            __t.39.clone(),
            __t.40.clone(),
            __t.41.clone(),
            __t.42.clone(),
            __t.43.clone(),
            __t.44.clone(),
            __t.45.clone(),
            __t.46.clone(),
            __t.47.clone(),
            __t.48.clone(),
            __t.49.clone(),
            __t.50.clone(),
            __t.51.clone(),
            __t.52.clone(),
            __t.53.clone(),
            __t.54.clone(),
            __t.55.clone(),
            __t.56.clone(),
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
                                        "game 機能の読み込みに失敗しました: {}",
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
    ("ACTION_CHOICES", "core.game.rta.entry"),
    ("AHO_FAKE_CANDIDATES", "core.game.jinrou.entry"),
    ("ALLOWED_CHANNEL_TYPES", "core.game.rta.entry"),
    ("ALTITUDE_BANDS", "core.game.seizon.cog"),
    ("ALTITUDE_BOOSTS", "core.game.seizon.cog"),
    ("ALTITUDE_CRASH_FLOOR", "core.game.seizon.cog"),
    ("ALTITUDE_DEFAULT_BOOST", "core.game.seizon.cog"),
    ("ALTITUDE_HALF_LIFE_HOURS", "core.game.seizon.cog"),
    ("ALTITUDE_WINDOW_DAYS", "core.game.seizon.cog"),
    ("ANSWERS", "core.game.wordle.cog"),
    ("ANSWER_SECONDS", "core.game.majority.cog"),
    ("ANTE", "core.game.poker.cog"),
    ("ASSET", "core.game.chess.cog"),
    ("AdvancedSetupView", "core.game.jinrou.entry"),
    ("AnswerModal", "core.game.majority.cog"),
    ("Any", "core.game.giveaway.cog"),
    ("AutoplayMixin", "core.game.jinrou.entry"),
    ("BACK", "core.game.hub.cog"),
    ("BACK_RANK", "core.game.chess.cog"),
    ("BEATS", "core.game.janken.cog"),
    ("BET_SECONDS", "core.game.poker.cog"),
    ("BLACK", "core.game.othello.cog"),
    ("BLACK_ROLES_REIBAI", "core.game.jinrou.entry"),
    ("BLACK_ROLES_URANAI", "core.game.jinrou.entry"),
    ("BOMB", "core.game.hoshi.cog"),
    ("BOT_IDS", "core.game.daifugo.cog"),
    ("BUYIN_OPTIONS", "core.game.poker.cog"),
    ("BUYIN_SECONDS", "core.game.poker.cog"),
    ("B_", "core.game.wordle.cog"),
    ("Babanuki", "core.game.babanuki.cog"),
    ("BabanukiGame", "core.game.babanuki.cog"),
    ("BetModal", "core.game.gambling.cog"),
    ("BettingPanel", "core.game.poker.cog"),
    ("BettingRound", "core.game.poker.cog"),
    ("BettingView", "core.game.poker.cog"),
    ("Bingo", "core.game.bingo.cog"),
    ("BingoSession", "core.game.bingo.cog"),
    ("BlackjackView", "core.game.gambling.cog"),
    ("Board2048View", "core.game.game2048.cog"),
    ("BoardGameModeSelect", "core.game.hub.cog"),
    ("BoardPanel", "core.game.minesweeper.cog"),
    ("BotPersona", "core.game.zeta.entry"),
    ("BumpRta", "core.game.rta.entry"),
    ("BumpRtaRoleView", "core.game.rta.entry"),
    ("BuyInPanel", "core.game.poker.cog"),
    ("BuyInSelect", "core.game.poker.cog"),
    ("BuyInView", "core.game.poker.cog"),
    ("CANCELLED", "core.game.giveaway.cog"),
    ("CARDS", "core.game.koikoi.cog"),
    ("CARD_INFO", "core.game.loveletter.cog"),
    ("CELL", "core.game.connect4.cog"),
    ("CELL_LABEL", "core.game.nonogram.cog"),
    ("CHAT_MINUTES", "core.game.wordwolf.cog"),
    ("CLAN_COLOR", "core.game.clan.cog"),
    ("CLOCK_MIN_SAMPLES", "core.game.rta.entry"),
    ("CLOCK_STALE_AFTER", "core.game.rta.entry"),
    ("CLOCK_WINDOW", "core.game.rta.entry"),
    ("COLOR_EMOJI", "core.game.hanabi.cog"),
    ("COLOR_TIMEOUT", "core.game.uno.cog"),
    ("CONTINUE_SECONDS", "core.game.poker.cog"),
    ("COOLDOWN", "core.game.rta.entry"),
    ("CPU_ID", "core.game.koikoi.cog"),
    ("CUSTOM_FILE", "core.game.zeta.entry"),
    ("Callable", "core.game.gambling.cog"),
    ("CaptureSelectView", "core.game.koikoi.cog"),
    ("CardButton", "core.game.shinkei.cog"),
    ("CardCheckPanel", "core.game.bingo.cog"),
    ("CardCheckView", "core.game.bingo.cog"),
    ("CardSelectView", "core.game.doubt.cog"),
    ("ChairmanVoteView", "core.game.jinrou.entry"),
    ("CharacterSelect", "core.game.zeta.entry"),
    ("CharacterSelectView", "core.game.zeta.entry"),
    ("ChatButtonView", "core.game.zeta.entry"),
    ("CheckWordPanel", "core.game.wordwolf.cog"),
    ("CheckWordView", "core.game.wordwolf.cog"),
    ("Chess", "core.game.chess.cog"),
    ("ChessDifficultySelect", "core.game.hub.cog"),
    ("ChessGame", "core.game.chess.cog"),
    ("ChessModeSelect", "core.game.hub.cog"),
    ("ChessMovePanel", "core.game.chess.cog"),
    ("ChessMoveSelect", "core.game.chess.cog"),
    ("ChessMoveView", "core.game.chess.cog"),
    ("ChipCustodyStore", "core.game.poker.cog"),
    ("Cipher", "core.game.cipher.cog"),
    ("ClanCog", "core.game.clan.cog"),
    ("ClanView", "core.game.clan.cog"),
    ("CodeJoinModal", "core.game.clan.cog"),
    ("Codenames", "core.game.codenames.cog"),
    ("CodenamesGame", "core.game.codenames.cog"),
    ("Color", "core.game.shogi.cog"),
    ("Connect4", "core.game.connect4.cog"),
    ("Connect4Game", "core.game.connect4.cog"),
    ("ContinuePanel", "core.game.poker.cog"),
    ("ContinueView", "core.game.poker.cog"),
    ("ControlPanel", "core.game.codenames.cog"),
    ("ControlView", "core.game.codenames.cog"),
    ("CountPanel", "core.game.thirtyone.cog"),
    ("CountView", "core.game.thirtyone.cog"),
    ("Counter", "core.game.poker.cog"),
    ("CreateClanModal", "core.game.clan.cog"),
    ("CustomDeleteConfirmView", "core.game.zeta.entry"),
    ("CustomEntrySelect", "core.game.zeta.entry"),
    ("CustomManageView", "core.game.zeta.entry"),
    ("CustomPersonaModal", "core.game.zeta.entry"),
    ("CustomSituationStore", "core.game.zeta.entry"),
    ("CustomWordWolf", "core.game.wordwolf.cog"),
    ("DATA_DIR", "core.game.wordle.cog"),
    ("DECIDE_SECONDS", "core.game.ruins.cog"),
    ("DEFAULT_ICON_URL", "core.game.zeta.entry"),
    ("DEFAULT_SEND_LEAD", "core.game.rta.entry"),
    ("DCAFE_BOT_ID", "core.game.rta.entry"),
    ("DSIO_BOT_ID", "core.game.rta.entry"),
    ("DISCOM_BOT_ID", "core.game.rta.entry"),
    ("DICOALL_BOT_ID", "core.game.rta.entry"),
    ("DISBOARD_BOT_ID", "core.game.rta.entry"),
    ("DISCORD_EPOCH_MS", "core.game.rta.entry"),
    ("DISCUSS_SECONDS", "core.game.onenight.cog"),
    ("DISOKU_BOT_ID", "core.game.rta.entry"),
    ("DRAW_INTERVAL", "core.game.bingo.cog"),
    ("DRAW_SECONDS", "core.game.poker.cog"),
    ("Daifugo", "core.game.daifugo.cog"),
    ("DaifugoGame", "core.game.daifugo.cog"),
    ("DaifugoRuleSelect", "core.game.hub.cog"),
    ("DeleteThreadConfirmView", "core.game.zeta.entry"),
    ("DiceCog", "core.game.dice.cog"),
    ("DiceModal", "core.game.gambling.cog"),
    ("DiceView", "core.game.gambling.cog"),
    ("DifficultyPanel", "core.game.minesweeper.cog"),
    ("DiscardSelect", "core.game.poker.cog"),
    ("DiscordClock", "core.game.rta.entry"),
    ("DoubleView", "core.game.gambling.cog"),
    ("Doubt", "core.game.doubt.cog"),
    ("DoubtEngine", "core.game.doubt.cog"),
    ("DoubtJoinView", "core.game.doubt.cog"),
    ("DrawPanel", "core.game.poker.cog"),
    ("DrawView", "core.game.poker.cog"),
    ("ELO_BASE_K", "core.game.jinrou.entry"),
    ("ELO_STARTING_RATING", "core.game.jinrou.entry"),
    ("ELO_WOLF_WIN_K", "core.game.jinrou.entry"),
    ("ENDABLE_GAMES", "core.game.hub.cog"),
    ("ENDED", "core.game.giveaway.cog"),
    ("EVENT_TYPE_CHOICES", "core.game.rta.entry"),
    ("EventsMixin", "core.game.rta.entry"),
    ("FLOWER", "core.game.hoshi.cog"),
    ("FOOTER", "core.game.seizon.cog"),
    ("FlashMentalArithmetic", "core.game.flash.cog"),
    ("FlashModal", "core.game.flash.cog"),
    ("FujoSurvival", "core.game.seizon.cog"),
    ("GACHA_COLOR", "core.game.gacha.cog"),
    ("GAMBLING_COLOR", "core.game.gambling.cog"),
    ("GAMBLING_ID", "core.game.gambling.cog"),
    ("GAMBLING_INVALID_AMOUNT", "core.game.gambling.cog"),
    ("GAMBLING_RULES", "core.game.gambling.cog"),
    ("GAME_COGS", "core.game.hub.cog"),
    ("GAME_GENRES", "core.game.hub.cog"),
    ("GAME_GENRE_BY_GAME", "core.game.hub.cog"),
    ("GAME_GUIDES", "core.game.hub.cog"),
    ("GAME_ORDER", "core.game.hub.cog"),
    ("GAME_SECONDS", "core.game.wordle.cog"),
    ("GRAY", "core.game.wordle.cog"),
    ("GREEN", "core.game.wordle.cog"),
    ("GUESS_SECONDS", "core.game.justone.cog"),
    ("G_", "core.game.wordle.cog"),
    ("GachaCog", "core.game.gacha.cog"),
    ("GachaView", "core.game.gacha.cog"),
    ("GamblingCog", "core.game.gambling.cog"),
    ("Game2048", "core.game.game2048.cog"),
    ("Game2048Cog", "core.game.game2048.cog"),
    ("GameDetailView", "core.game.hub.cog"),
    ("GameGenreSelect", "core.game.hub.cog"),
    ("GameHistorySelect", "core.game.hub.cog"),
    ("GameHub", "core.game.hub.cog"),
    ("GameHubView", "core.game.hub.cog"),
    ("GameLoopMixin", "core.game.jinrou.entry"),
    ("GamePageButton", "core.game.hub.cog"),
    ("GameSelect", "core.game.hub.cog"),
    ("GiveawayCog", "core.game.giveaway.cog"),
    ("GlobalChannelProxy", "core.game.jinrou.entry"),
    ("GlobalJoinView", "core.game.jinrou.entry"),
    ("Gomoku", "core.game.gomoku.cog"),
    ("GomokuGame", "core.game.gomoku.cog"),
    ("Guess", "core.game.guess.cog"),
    ("GuessSelect", "core.game.codenames.cog"),
    ("HANDS", "core.game.janken.cog"),
    ("HAND_LABELS", "core.game.janken.cog"),
    ("HAND_SECONDS", "core.game.janken.cog"),
    ("HAZARD_TILE", "core.game.ruins.cog"),
    ("HEIGHT", "core.game.connect4.cog"),
    ("HELP_ROLES", "core.game.jinrou.entry"),
    ("HINT_SECONDS", "core.game.justone.cog"),
    ("HUB_COLOR", "core.game.hub.cog"),
    ("Hanabi", "core.game.hanabi.cog"),
    ("HanabiGame", "core.game.hanabi.cog"),
    ("HandButton", "core.game.babanuki.cog"),
    ("HandPanel", "core.game.janken.cog"),
    ("HighLow", "core.game.highlow.cog"),
    ("HighLowGame", "core.game.highlow.cog"),
    ("HighLowPanel", "core.game.highlow.cog"),
    ("HighLowView", "core.game.highlow.cog"),
    ("HintView", "core.game.hanabi.cog"),
    ("Hoshi", "core.game.hoshi.cog"),
    ("HoshiGame", "core.game.hoshi.cog"),
    ("IMG_H", "core.game.shogi.cog"),
    ("IMG_SIZE", "core.game.gomoku.cog"),
    ("IMG_W", "core.game.shogi.cog"),
    ("Insider", "core.game.insider.cog"),
    ("InsiderGame", "core.game.insider.cog"),
    ("InviteCodeView", "core.game.clan.cog"),
    ("Ito", "core.game.ito.cog"),
    ("ItoSession", "core.game.ito.cog"),
    ("JANKEN_WAGER_CHOICES", "core.game.hub.cog"),
    ("JINROU_MODES", "core.game.hub.cog"),
    ("JOIN_PREFIX", "core.game.giveaway.cog"),
    ("JOKER", "core.game.daifugo.cog"),
    ("Janken", "core.game.janken.cog"),
    ("JankenGame", "core.game.janken.cog"),
    ("JankenWagerSelect", "core.game.hub.cog"),
    ("JinrouCog", "core.game.jinrou.entry"),
    ("JinrouGame", "core.game.jinrou.entry"),
    ("JinrouModeSelect", "core.game.hub.cog"),
    ("JoinClanView", "core.game.clan.cog"),
    ("JustOne", "core.game.justone.cog"),
    ("JustOneSession", "core.game.justone.cog"),
    ("KEEP_FINISHED_SECONDS", "core.game.giveaway.cog"),
    ("KIND_MARK", "core.game.codenames.cog"),
    ("KickMemberView", "core.game.clan.cog"),
    ("Koikoi", "core.game.koikoi.cog"),
    ("KoikoiMatch", "core.game.koikoi.cog"),
    ("KoikoiPanel", "core.game.koikoi.cog"),
    ("LEADERBOARD_SCOPE_CHOICES", "core.game.rta.entry"),
    ("LIE_SECONDS", "core.game.liequiz.cog"),
    ("LIMIT", "core.game.sokunuke_rta.cog"),
    ("LIST_NAMES", "core.game.wordwolf.cog"),
    ("LOSS_MULTIPLIER", "core.game.guess.cog"),
    ("LiarDice", "core.game.liardice.cog"),
    ("LieModal", "core.game.liequiz.cog"),
    ("LieQuiz", "core.game.liequiz.cog"),
    ("LieQuizSession", "core.game.liequiz.cog"),
    ("LifecycleMixin", "core.game.jinrou.entry"),
    ("LoveLetter", "core.game.loveletter.cog"),
    ("LoveLetterGame", "core.game.loveletter.cog"),
    ("MANAGE_PREFIX", "core.game.giveaway.cog"),
    ("MAX_COST", "core.game.giveaway.cog"),
    ("MAX_CUSTOM_PER_USER", "core.game.zeta.entry"),
    ("MAX_DICE_COUNT", "core.game.dice.cog"),
    ("MAX_GUESSES", "core.game.wordle.cog"),
    ("MAX_MINUTES", "core.game.giveaway.cog"),
    ("MAX_RAISES", "core.game.poker.cog"),
    ("MAX_ROUNDS", "core.game.janken.cog"),
    ("MAX_SEND_ATTEMPTS", "core.game.rta.entry"),
    ("MAX_SIDES", "core.game.dice.cog"),
    ("MAX_SIDES_DIGITS", "core.game.dice.cog"),
    ("MAX_WINNERS", "core.game.giveaway.cog"),
    ("MODES", "core.game.wordle.cog"),
    ("Majority", "core.game.majority.cog"),
    ("MajoritySession", "core.game.majority.cog"),
    ("ManageView", "core.game.giveaway.cog"),
    ("Mendou", "core.game.mendou.cog"),
    ("Minesweeper", "core.game.minesweeper.cog"),
    ("MinesweeperBoard", "core.game.minesweeper.cog"),
    ("ModeBackButton", "core.game.zeta.entry"),
    ("ModeButton", "core.game.zeta.entry"),
    ("ModeView", "core.game.sudoku.cog"),
    ("NEEDS_TARGET", "core.game.loveletter.cog"),
    ("NEW_USER_BALANCE", "core.game.poker.cog"),
    ("NGModeSelect", "core.game.hub.cog"),
    ("NGTimeSelect", "core.game.hub.cog"),
    ("NG_MODES", "core.game.hub.cog"),
    ("NG_TIME_CHOICES", "core.game.hub.cog"),
    ("NIGHT_SECONDS", "core.game.onenight.cog"),
    ("NTP_FRESH_SECONDS", "core.game.rta.entry"),
    ("NTP_REFRESH_SECONDS", "core.game.rta.entry"),
    ("NightActionView", "core.game.jinrou.entry"),
    ("NightPanel", "core.game.onenight.cog"),
    ("NightView", "core.game.onenight.cog"),
    ("Nonogram", "core.game.nonogram.cog"),
    ("NonogramBoard", "core.game.nonogram.cog"),
    ("NonogramPuzzle", "core.game.nonogram.cog"),
    ("NonogramView", "core.game.nonogram.cog"),
    ("ORDER", "core.game.daifugo.cog"),
    ("OdaiShiritori", "core.game.shiritori.cog"),
    ("OneNight", "core.game.onenight.cog"),
    ("OneNightSession", "core.game.onenight.cog"),
    ("Optional", "core.game.giveaway.cog"),
    ("Othello", "core.game.othello.cog"),
    ("OthelloGame", "core.game.othello.cog"),
    ("OthelloMovePanel", "core.game.othello.cog"),
    ("OthelloMoveSelect", "core.game.othello.cog"),
    ("OthelloMoveView", "core.game.othello.cog"),
    ("PAGE_SIZE", "core.game.seizon.cog"),
    ("PAIRS", "core.game.shinkei.cog"),
    ("PASS", "core.game.daifugo.cog"),
    ("PERMANENT_HTTP_STATUS", "core.game.rta.entry"),
    ("PHASE_SECONDS", "core.game.hoshi.cog"),
    ("PIECE_VALUES", "core.game.chess.cog"),
    ("POKER_HOUSE_ID", "core.game.poker.cog"),
    ("PREP_LEAD", "core.game.rta.entry"),
    ("PRESETS", "core.game.zeta.entry"),
    ("PanelView", "core.game.koikoi.cog"),
    ("PartyView", "core.game.gacha.cog"),
    ("PickButton", "core.game.babanuki.cog"),
    ("Piece", "core.game.shogi.cog"),
    ("PieceType", "core.game.shogi.cog"),
    ("PlayConfirmView", "core.game.loveletter.cog"),
    ("PlaySelect", "core.game.daifugo.cog"),
    ("PlayView", "core.game.daifugo.cog"),
    ("Poker", "core.game.poker.cog"),
    ("PokerTable", "core.game.poker.cog"),
    ("PublicShareView", "core.game.hub.cog"),
    ("PublicVoteView", "core.game.jinrou.entry"),
    ("QUESTIONS", "core.game.liequiz.cog"),
    ("QUESTIONS_PER_SESSION", "core.game.twochoice.cog"),
    ("QUESTION_COUNT", "core.game.quiz.cog"),
    ("QUESTION_LIMIT", "core.game.insider.cog"),
    ("QUESTION_SECONDS", "core.game.quiz.cog"),
    ("Quiz", "core.game.quiz.cog"),
    ("QuizSession", "core.game.quiz.cog"),
    ("RAISE_UNIT", "core.game.poker.cog"),
    ("RAKE_PERCENT", "core.game.poker.cog"),
    ("RANKED_GAMES", "core.game.hub.cog"),
    ("RATINGS_TABLE", "core.game.jinrou.entry"),
    ("REBUY_MAX_STACK", "core.game.poker.cog"),
    ("RECONCILE_SECONDS", "core.game.rta.entry"),
    ("RECORD_INTERVAL", "core.game.seizon.cog"),
    ("RED", "core.game.connect4.cog"),
    ("REMINDER_ANCHOR", "core.game.rta.entry"),
    ("RESTART", "core.game.giveaway.cog"),
    ("REVEAL_SECONDS", "core.game.shinkei.cog"),
    ("ROBBER", "core.game.onenight.cog"),
    ("ROLE_INFO", "core.game.onenight.cog"),
    ("ROUNDS", "core.game.majority.cog"),
    ("ROUND_SECONDS", "core.game.ito.cog"),
    ("ROW_SIZES", "core.game.shinkei.cog"),
    ("RUNNING", "core.game.giveaway.cog"),
    ("RecruitView", "core.game.jinrou.entry"),
    ("ReminderMixin", "core.game.rta.entry"),
    ("RenameClanModal", "core.game.clan.cog"),
    ("ReplayView", "core.game.jinrou.entry"),
    ("ResponseModal", "core.game.zeta.entry"),
    ("ResultsMixin", "core.game.jinrou.entry"),
    ("RobberSelect", "core.game.onenight.cog"),
    ("RoleCheckView", "core.game.jinrou.entry"),
    ("Ruins", "core.game.ruins.cog"),
    ("RuinsGame", "core.game.ruins.cog"),
    ("Runtime", "core.game.onenight.cog"),
    ("SABACHA_BOT_ID", "core.game.rta.entry"),
    ("SHARKBOT_BOT_ID", "core.game.rta.entry"),
    ("SECTION", "core.game.sokunuke_rta.cog"),
    ("SEER", "core.game.onenight.cog"),
    ("SELECT_PAGE_SIZE", "core.game.hub.cog"),
    ("SEND_MARGIN", "core.game.rta.entry"),
    ("SHOGI_VALUES", "core.game.shogi.cog"),
    ("SIZE", "core.game.gomoku.cog"),
    ("SIZES", "core.game.nonogram.cog"),
    ("SLOT_BULK_SPINS", "core.game.gambling.cog"),
    ("SMALL", "core.game.shiritori.cog"),
    ("SQUARE_SIZE", "core.game.shogi.cog"),
    ("STALE_SECONDS", "core.game.rta.entry"),
    ("START_BOARD", "core.game.chess.cog"),
    ("SUIT_MARKS", "core.game.daifugo.cog"),
    ("SUIT_ORDER", "core.game.doubt.cog"),
    ("SYMBOLS", "core.game.shinkei.cog"),
    ("SeerSelect", "core.game.onenight.cog"),
    ("SettingsMixin", "core.game.rta.entry"),
    ("SetupView", "core.game.jinrou.entry"),
    ("Shinkei", "core.game.shinkei.cog"),
    ("ShinkeiGame", "core.game.shinkei.cog"),
    ("ShiritoriGame", "core.game.shiritori.cog"),
    ("Shogi", "core.game.shogi.cog"),
    ("ShogiCancelButton", "core.game.shogi.cog"),
    ("ShogiCoordinateButton", "core.game.shogi.cog"),
    ("ShogiCoordinateModal", "core.game.shogi.cog"),
    ("ShogiGame", "core.game.shogi.cog"),
    ("ShogiHandButton", "core.game.shogi.cog"),
    ("ShogiMovePanel", "core.game.shogi.cog"),
    ("ShogiMoveSelect", "core.game.shogi.cog"),
    ("ShogiMoveView", "core.game.shogi.cog"),
    ("ShogiPromotePanel", "core.game.shogi.cog"),
    ("ShogiPromoteView", "core.game.shogi.cog"),
    ("ShogiRenderer", "core.game.shogi.cog"),
    ("ShogiSession", "core.game.shogi.cog"),
    ("SizeView", "core.game.nonogram.cog"),
    ("SkipPanel", "core.game.onenight.cog"),
    ("SkipView", "core.game.onenight.cog"),
    ("SlotStartModal", "core.game.gambling.cog"),
    ("SlotView", "core.game.gambling.cog"),
    ("SokuNukeRta", "core.game.sokunuke_rta.cog"),
    ("Sudoku", "core.game.sudoku.cog"),
    ("SudokuView", "core.game.sudoku.cog"),
    ("TAKASUMI_BOT_ID", "core.game.rta.entry"),
    ("TEAM_LABEL", "core.game.codenames.cog"),
    ("THEMES", "core.game.ito.cog"),
    ("TICKET", "core.game.giveaway.cog"),
    ("TOTAL_ROUNDS", "core.game.ruins.cog"),
    ("TURN_TIMEOUT", "core.game.uno.cog"),
    ("TeamJoinPanel", "core.game.codenames.cog"),
    ("TeamJoinView", "core.game.codenames.cog"),
    ("ThirtyOne", "core.game.thirtyone.cog"),
    ("ThirtyOneGame", "core.game.thirtyone.cog"),
    ("TwoChoice", "core.game.twochoice.cog"),
    ("UPDATE_ATTEMPTS", "core.game.guess.cog"),
    ("URA_YAKUSHOKU", "core.game.jinrou.entry"),
    ("USER_COLUMNS", "core.game.seizon.cog"),
    ("Uno", "core.game.uno.cog"),
    ("UnoDeclareView", "core.game.uno.cog"),
    ("UnoGame", "core.game.uno.cog"),
    ("VALID", "core.game.wordle.cog"),
    ("VILLAGER", "core.game.onenight.cog"),
    ("VOWELS", "core.game.shiritori.cog"),
    ("VotePanel", "core.game.onenight.cog"),
    ("VoteSelect", "core.game.onenight.cog"),
    ("WHITE", "core.game.othello.cog"),
    ("WIDTH", "core.game.connect4.cog"),
    ("WIN_MULTIPLIER", "core.game.guess.cog"),
    ("WOLF", "core.game.onenight.cog"),
    ("WORDLE_MODES", "core.game.hub.cog"),
    ("WORDS", "core.game.justone.cog"),
    ("WORDWOLF_LISTS", "core.game.hub.cog"),
    ("WORD_LEN", "core.game.wordle.cog"),
    ("WildColorView", "core.game.uno.cog"),
    ("WireCut", "core.game.wirecut.cog"),
    ("WordWolfSession", "core.game.wordwolf.cog"),
    ("Wordle", "core.game.wordle.cog"),
    ("WordleGame", "core.game.wordle.cog"),
    ("WordleModeSelect", "core.game.hub.cog"),
    ("WordlistSelect", "core.game.hub.cog"),
    ("WorkerMixin", "core.game.rta.entry"),
    ("Y_", "core.game.wordle.cog"),
    ("Yotsuba", "core.game.yotsuba.cog"),
    ("ZetaInfoView", "core.game.zeta.entry"),
    ("ZetaModoki", "core.game.zeta.entry"),
    ("_ACTIVITY_INSERT_BASE_DELAY", "core.game.seizon.cog"),
    ("_ACTIVITY_INSERT_JITTER", "core.game.seizon.cog"),
    ("_ACTIVITY_INSERT_MAX_ATTEMPTS", "core.game.seizon.cog"),
    ("_ACTIVITY_INSERT_MAX_DELAY", "core.game.seizon.cog"),
    ("_ACTIVITY_INSERT_SEM", "core.game.seizon.cog"),
    ("_BoundedSet", "core.game.rta.entry"),
    ("_DEFAULT_CHIPS_PATH", "core.game.poker.cog"),
    ("_DICE_PATTERN", "core.game.dice.cog"),
    ("_FORBIDDEN_NAME_WORDS", "core.game.zeta.entry"),
    ("_GONE", "core.game.rta.entry"),
    ("_JST", "core.game.rta.entry"),
    ("_KING_RIGHTS", "core.game.chess.cog"),
    ("_NTP_EPOCH_OFFSET", "core.game.rta.entry"),
    ("_ROOK_HOME", "core.game.chess.cog"),
    ("_Reminder", "core.game.rta.entry"),
    ("_SHOGI_BG_CACHE", "core.game.shogi.cog"),
    ("_SLOT_EVENT_LINES", "core.game.gambling.cog"),
    ("_SLOT_RISK_LINE", "core.game.gambling.cog"),
    ("_SessionPanel", "core.game.gambling.cog"),
    ("_TRANSIENT_EXCEPTION_NAMES", "core.game.seizon.cog"),
    ("_ai_minimax", "core.game.othello.cog"),
    ("_ai_score", "core.game.othello.cog"),
    ("_apply_move_copy", "core.game.othello.cog"),
    ("_blackjack_embed", "core.game.gambling.cog"),
    ("_cards_text", "core.game.koikoi.cog"),
    ("_castling_moves", "core.game.chess.cog"),
    ("_check_and_reveal_ura_yakushoku", "core.game.jinrou.entry"),
    ("_clip", "core.game.zeta.entry"),
    ("_collect_embed_text", "core.game.rta.entry"),
    ("_copy_board", "core.game.othello.cog"),
    ("_dice_embed", "core.game.gambling.cog"),
    ("_double_embed", "core.game.gambling.cog"),
    ("_double_status_text", "core.game.gambling.cog"),
    ("_duration", "core.game.sokunuke_rta.cog"),
    ("_enabled", "core.game.sokunuke_rta.cog"),
    ("_event_time", "core.game.rta.entry"),
    ("_fetch_balance", "core.game.gambling.cog"),
    ("_fit", "core.game.gambling.cog"),
    ("_get_display_role", "core.game.jinrou.entry"),
    ("_get_insert_sem", "core.game.seizon.cog"),
    ("_guide_role_lookup", "core.game.jinrou.entry"),
    ("_human_voice_states", "core.game.sokunuke_rta.cog"),
    ("_interaction_id", "core.game.rta.entry"),
    ("_is_forced_promotion", "core.game.shogi.cog"),
    ("_is_gateway_html_error", "core.game.seizon.cog"),
    ("_is_transient_error", "core.game.seizon.cog"),
    ("_is_wolf_side", "core.game.jinrou.entry"),
    ("_load", "core.game.wordle.cog"),
    ("_minimax", "core.game.chess.cog"),
    ("_name", "core.game.onenight.cog"),
    ("_ntp_bytes_to_unix", "core.game.rta.entry"),
    ("_ntp_offset_and_delay", "core.game.rta.entry"),
    ("_parse_dt", "core.game.rta.entry"),
    ("_parse_ts", "core.game.seizon.cog"),
    ("_query_ntp_offset", "core.game.rta.entry"),
    ("_query_ntp_once", "core.game.rta.entry"),
    ("_rank_line", "core.game.rta.entry"),
    ("_round_signature", "core.game.poker.cog"),
    ("_rules_embed", "core.game.gambling.cog"),
    ("_named_field_next_time", "core.game.rta.entry"),
    ("_sabacha_next_time", "core.game.rta.entry"),
    ("_settings", "core.game.sokunuke_rta.cog"),
    ("_shogi_background", "core.game.shogi.cog"),
    ("_shogi_candidates", "core.game.shogi.cog"),
    ("_shogi_eval", "core.game.shogi.cog"),
    ("_slot_embed", "core.game.gambling.cog"),
    ("_snowflake_datetime", "core.game.rta.entry"),
    ("_snowflake_ts", "core.game.rta.entry"),
    ("_timing_summary", "core.game.rta.entry"),
    ("_today", "core.game.seizon.cog"),
    ("_unix_to_ntp_bytes", "core.game.rta.entry"),
    ("_white_embed", "core.game.rta.entry"),
    ("action_label", "core.game.poker.cog"),
    ("action_usage", "core.game.hub.cog"),
    ("ai_deepai_code", "core.game.zeta.entry"),
    ("altitude_band", "core.game.seizon.cog"),
    ("altitude_boost", "core.game.seizon.cog"),
    ("app_commands", "core.game.hub.cog"),
    ("apply_move", "core.game.chess.cog"),
    ("as_panel_v2", "core.game.hub.cog"),
    ("attacked", "core.game.chess.cog"),
    ("auto_hand", "core.game.janken.cog"),
    ("board_embed", "core.game.nonogram.cog"),
    ("board_states", "core.game.minesweeper.cog"),
    ("build_embed", "core.game.giveaway.cog"),
    ("build_sprites", "core.game.chess.cog"),
    ("build_view", "core.game.giveaway.cog"),
    ("cached_display_name", "core.game.clan.cog"),
    ("calculate_elo_change", "core.game.jinrou.entry"),
    ("can_end_game", "core.game.jinrou.entry"),
    ("captures", "core.game.othello.cog"),
    ("card_label", "core.game.daifugo.cog"),
    ("card_name", "core.game.loveletter.cog"),
    ("card_sort_key", "core.game.doubt.cog"),
    ("card_spec_of", "core.game.highlow.cog"),
    ("card_value", "core.game.poker.cog"),
    ("check_answer", "core.game.shiritori.cog"),
    ("check_guess", "core.game.wordle.cog"),
    ("chips_path", "core.game.poker.cog"),
    ("choose_ai_move", "core.game.othello.cog"),
    ("clan_embed", "core.game.clan.cog"),
    ("clone_board", "core.game.chess.cog"),
    ("coin_embed", "core.game.giveaway.cog"),
    ("collection_embed", "core.game.gacha.cog"),
    ("color_of", "core.game.chess.cog"),
    ("commands", "core.game.hub.cog"),
    ("compute_altitude", "core.game.seizon.cog"),
    ("coord", "core.game.minesweeper.cog"),
    ("cpu_choose_capture", "core.game.koikoi.cog"),
    ("cpu_choose_play", "core.game.koikoi.cog"),
    ("cpu_decide", "core.game.koikoi.cog"),
    ("daily_answer", "core.game.wordle.cog"),
    ("daily_key", "core.game.wordle.cog"),
    ("daily_puzzle", "core.game.sudoku.cog"),
    ("date", "core.game.seizon.cog"),
    ("db_api", "core.game.jinrou.entry"),
    ("deck", "core.game.poker.cog"),
    ("deepcopy", "core.game.shogi.cog"),
    ("default_source", "core.game.quiz.cog"),
    ("derive_castling", "core.game.chess.cog"),
    ("deserialize_shogi_game", "core.game.shogi.cog"),
    ("detail_embed", "core.game.hub.cog"),
    ("detect_event", "core.game.rta.entry"),
    ("discard_pairs", "core.game.babanuki.cog"),
    ("discord", "core.game.hub.cog"),
    ("distribute_pot", "core.game.poker.cog"),
    ("draw", "core.game.giveaway.cog"),
    ("drop", "core.game.connect4.cog"),
    ("economy_core", "core.game.gambling.cog"),
    ("edit_panel_v2", "core.game.hub.cog"),
    ("elo", "core.game.hub.cog"),
    ("evaluate", "core.game.poker.cog"),
    ("event_text", "core.game.ruins.cog"),
    ("first_kana", "core.game.shiritori.cog"),
    ("format_card", "core.game.bingo.cog"),
    ("gacha_core", "core.game.gacha.cog"),
    ("gambling_action_failed", "core.game.gambling.cog"),
    ("gambling_core", "core.game.gambling.cog"),
    ("game_embed", "core.game.game2048.cog"),
    ("game_select_pages", "core.game.hub.cog"),
    ("game_text", "core.game.highlow.cog"),
    ("generate", "core.game.sudoku.cog"),
    ("get_player_rating", "core.game.jinrou.entry"),
    ("get_top_ratings", "core.game.jinrou.entry"),
    ("guide_for_discord", "core.game.hub.cog"),
    ("guild_settings", "core.game.sokunuke_rta.cog"),
    ("hours_until_crash", "core.game.seizon.cog"),
    ("hub_embed", "core.game.hub.cog"),
    ("in_check", "core.game.chess.cog"),
    ("inside", "core.game.chess.cog"),
    ("is_complete_and_valid", "core.game.sudoku.cog"),
    ("is_kana_word", "core.game.shiritori.cog"),
    ("is_win_at", "core.game.gomoku.cog"),
    ("items_core", "core.game.gambling.cog"),
    ("jinrou_guide", "core.game.jinrou.entry"),
    ("jinrou_review", "core.game.jinrou.entry"),
    ("json", "core.game.poker.cog"),
    ("judge", "core.game.janken.cog"),
    ("king_pos", "core.game.chess.cog"),
    ("label", "core.game.daifugo.cog"),
    ("label_card", "core.game.poker.cog"),
    ("labelled_moves", "core.game.othello.cog"),
    ("last_kana", "core.game.shiritori.cog"),
    ("legal_moves", "core.game.othello.cog"),
    ("legal_plays", "core.game.daifugo.cog"),
    ("loose", "core.game.shiritori.cog"),
    ("make_labels", "core.game.shogi.cog"),
    ("math", "core.game.guess.cog"),
    ("max_bet", "core.game.guess.cog"),
    ("max_loss", "core.game.guess.cog"),
    ("minority_side", "core.game.twochoice.cog"),
    ("monthly_embed", "core.game.hub.cog"),
    ("move_label", "core.game.chess.cog"),
    ("new_board", "core.game.othello.cog"),
    ("next_ep_square", "core.game.chess.cog"),
    ("normalize", "core.game.shiritori.cog"),
    ("other_team", "core.game.codenames.cog"),
    ("page_options", "core.game.chess.cog"),
    ("parse_dice_message", "core.game.dice.cog"),
    ("party_ranking", "core.game.hub.cog"),
    ("path_png", "core.game.ruins.cog"),
    ("pick_questions", "core.game.twochoice.cog"),
    ("play_move", "core.game.othello.cog"),
    ("pseudo_moves", "core.game.chess.cog"),
    ("ranking_embed", "core.game.hub.cog"),
    ("re", "core.game.dice.cog"),
    ("record_draw", "core.game.chess.cog"),
    ("reibai_color", "core.game.jinrou.entry"),
    ("render", "core.game.othello.cog"),
    ("render_board", "core.game.chess.cog"),
    ("render_cached", "core.game.sudoku.cog"),
    ("render_sudoku", "core.game.sudoku.cog"),
    ("resolve_display_names", "core.game.clan.cog"),
    ("resolve_guess", "core.game.guess.cog"),
    ("restore_jinrou_sessions", "core.game.jinrou.entry"),
    ("roll_dice", "core.game.dice.cog"),
    ("row_of", "core.game.shinkei.cog"),
    ("rules_embed", "core.game.hub.cog"),
    ("score", "core.game.wordle.cog"),
    ("serialize_shogi_game", "core.game.shogi.cog"),
    ("settle_hand", "core.game.poker.cog"),
    ("standings_text", "core.game.quiz.cog"),
    ("state_file", "core.game.highlow.cog"),
    ("state_text", "core.game.thirtyone.cog"),
    ("strength", "core.game.daifugo.cog"),
    ("sudoku_embed", "core.game.sudoku.cog"),
    ("summary_embed", "core.game.gacha.cog"),
    ("table_text", "core.game.daifugo.cog"),
    ("tally", "core.game.twochoice.cog"),
    ("tile_for", "core.game.minesweeper.cog"),
    ("titles", "core.game.daifugo.cog"),
    ("to_hiragana", "core.game.shiritori.cog"),
    ("topic_verdict", "core.game.shiritori.cog"),
    ("turn_description", "core.game.chess.cog"),
    ("unicodedata", "core.game.shiritori.cog"),
    ("update_player_rating", "core.game.jinrou.entry"),
    ("updated_castling", "core.game.chess.cog"),
    ("uranai_color", "core.game.jinrou.entry"),
    ("usage_stats", "core.game.hub.cog"),
    ("validate_custom_fields", "core.game.zeta.entry"),
    ("we", "core.game.doubt.cog"),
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
                __xlate_repr_str(&"cogs.game".to_string()),
                __xlate_repr_str(&name)
            )
        ),
    );
}

fn main() {}
