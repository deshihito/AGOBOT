//! チーム／クラン基盤の単一の置き場。
//!
//! 範囲:
//! - クランの作成（作成コストあり、名前の重複チェック）、参加・脱退・
//!   解散（解散はリーダーのみ）。所属は1人1クランまで
//! - 貢献ポイント: 所属中の経済活動（採掘・合成・ガチャ）で貯まる、
//!   コインとは別の換金不可ポイント。クラン内ランキングの元になる
//! - クランレベル（次期仕様 S2）: レベルは累計貢献ポイント（脱退・解散で
//!   減らない単調増加の累計）から導出し、定員拡張と実績表示を解放する
//! - 原典チーム機能の残り（次期仕様 S6-5）: 招待コード参加、改名、
//!   追放／脱退の再参加クールダウン、クランボーナス（日次・宝箱）
//!
//! 入れないもの: 国庫との接続、クラン対抗戦、共有倉庫、月次1位チーム
//! への専用ロール付与（設計のみ）。WORLD BOX の国（ユニオン）とは混ぜない。
//!
//! 保存は data/clans.json（環境変数 CLAN_DATA_PATH で変更可）に
//! メモリ主体＋バッチフラッシュ＋原子差し替え。コインの支払いは
//! cogs/clan.py が wallet の CAS 経路で行う。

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
fn __xlate_unicode_normalize(__form: &str, __s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    match __form {
        "NFC" => __s.nfc().collect(),
        "NFD" => __s.nfd().collect(),
        "NFKC" => __s.nfkc().collect(),
        "NFKD" => __s.nfkd().collect(),
        _ => __xlate_raise(
            "ValueError",
            format!("invalid normalization form {:?}", __form),
        ),
    }
}
fn __xlate_html_unescape(__s: &str) -> String {
    fn named(__name: &str) -> Option<&'static str> {
        Some(match __name {
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "quot" => "\"",
            "apos" => "'",
            "nbsp" => "\u{a0}",
            "copy" => "\u{a9}",
            "reg" => "\u{ae}",
            "trade" => "\u{2122}",
            "hellip" => "\u{2026}",
            "mdash" => "\u{2014}",
            "ndash" => "\u{2013}",
            "lsquo" => "\u{2018}",
            "rsquo" => "\u{2019}",
            "ldquo" => "\u{201c}",
            "rdquo" => "\u{201d}",
            "laquo" => "\u{ab}",
            "raquo" => "\u{bb}",
            "times" => "\u{d7}",
            "divide" => "\u{f7}",
            "plusmn" => "\u{b1}",
            "deg" => "\u{b0}",
            "micro" => "\u{b5}",
            "para" => "\u{b6}",
            "middot" => "\u{b7}",
            "bull" => "\u{2022}",
            "dagger" => "\u{2020}",
            "Dagger" => "\u{2021}",
            "permil" => "\u{2030}",
            "prime" => "\u{2032}",
            "Prime" => "\u{2033}",
            "euro" => "\u{20ac}",
            "pound" => "\u{a3}",
            "yen" => "\u{a5}",
            "cent" => "\u{a2}",
            "curren" => "\u{a4}",
            "sect" => "\u{a7}",
            "uml" => "\u{a8}",
            "ordf" => "\u{aa}",
            "ordm" => "\u{ba}",
            "iexcl" => "\u{a1}",
            "iquest" => "\u{bf}",
            "szlig" => "\u{df}",
            "agrave" => "\u{e0}",
            "aacute" => "\u{e1}",
            "acirc" => "\u{e2}",
            "atilde" => "\u{e3}",
            "auml" => "\u{e4}",
            "aring" => "\u{e5}",
            "aelig" => "\u{e6}",
            "ccedil" => "\u{e7}",
            "egrave" => "\u{e8}",
            "eacute" => "\u{e9}",
            "ecirc" => "\u{ea}",
            "euml" => "\u{eb}",
            "igrave" => "\u{ec}",
            "iacute" => "\u{ed}",
            "icirc" => "\u{ee}",
            "iuml" => "\u{ef}",
            "ntilde" => "\u{f1}",
            "ograve" => "\u{f2}",
            "oacute" => "\u{f3}",
            "ocirc" => "\u{f4}",
            "otilde" => "\u{f5}",
            "ouml" => "\u{f6}",
            "oslash" => "\u{f8}",
            "ugrave" => "\u{f9}",
            "uacute" => "\u{fa}",
            "ucirc" => "\u{fb}",
            "uuml" => "\u{fc}",
            "yacute" => "\u{fd}",
            "yuml" => "\u{ff}",
            "alpha" => "\u{3b1}",
            "beta" => "\u{3b2}",
            "gamma" => "\u{3b3}",
            "delta" => "\u{3b4}",
            "epsilon" => "\u{3b5}",
            "lambda" => "\u{3bb}",
            "mu" => "\u{3bc}",
            "pi" => "\u{3c0}",
            "sigma" => "\u{3c3}",
            "omega" => "\u{3c9}",
            "infin" => "\u{221e}",
            "ne" => "\u{2260}",
            "le" => "\u{2264}",
            "ge" => "\u{2265}",
            "minus" => "\u{2212}",
            "lowast" => "\u{2217}",
            "radic" => "\u{221a}",
            "prop" => "\u{221d}",
            "part" => "\u{2202}",
            "int" => "\u{222b}",
            "asymp" => "\u{2248}",
            "equiv" => "\u{2261}",
            "isin" => "\u{2208}",
            "notin" => "\u{2209}",
            "prod" => "\u{220f}",
            "sum" => "\u{2211}",
            "larr" => "\u{2190}",
            "uarr" => "\u{2191}",
            "rarr" => "\u{2192}",
            "darr" => "\u{2193}",
            "harr" => "\u{2194}",
            "spades" => "\u{2660}",
            "clubs" => "\u{2663}",
            "hearts" => "\u{2665}",
            "diams" => "\u{2666}",
            "check" => "\u{2713}",
            "cross" => "\u{2717}",
            "star" => "\u{2605}",
            "phone" => "\u{260e}",
            "female" => "\u{2640}",
            "male" => "\u{2642}",
            "music" => "\u{266b}",
            _ => return None,
        })
    }
    let mut __out = String::new();
    let mut __rest = __s;
    while let Some(__amp) = __rest.find('&') {
        __out.push_str(&__rest[..__amp]);
        let __tail = &__rest[__amp + 1..];
        let __semi = __tail.find(';').filter(|__i| *__i <= 32);
        match __semi {
            Some(__i) => {
                let __ent = &__tail[..__i];
                let __decoded: Option<String> = if let Some(__num) = __ent.strip_prefix('#') {
                    let __cp = if let Some(__hex) = __num.strip_prefix(['x', 'X']) {
                        u32::from_str_radix(__hex, 16).ok()
                    } else {
                        __num.parse::<u32>().ok()
                    };
                    __cp.and_then(char::from_u32).map(|__c| __c.to_string())
                } else {
                    named(__ent).map(|__v| __v.to_string())
                };
                match __decoded {
                    Some(__d) => {
                        __out.push_str(&__d);
                        __rest = &__tail[__i + 1..];
                    }
                    None => {
                        __out.push('&');
                        __rest = __tail;
                    }
                }
            }
            None => {
                __out.push('&');
                __rest = __tail;
            }
        }
    }
    __out.push_str(__rest);
    __out
}
fn __xlate_html_escape(__s: &str, __quote: bool) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '&' => __out.push_str("&amp;"),
            '<' => __out.push_str("&lt;"),
            '>' => __out.push_str("&gt;"),
            '"' if __quote => __out.push_str("&quot;"),
            '\'' if __quote => __out.push_str("&#x27;"),
            _ => __out.push(__c),
        }
    }
    __out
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
fn __xlate_sha256(__data: &[u8]) -> Vec<u8> {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha512(__data: &[u8]) -> Vec<u8> {
    const K: [u64; 80] = [
        0x428a2f98d728ae22,
        0x7137449123ef65cd,
        0xb5c0fbcfec4d3b2f,
        0xe9b5dba58189dbbc,
        0x3956c25bf348b538,
        0x59f111f1b605d019,
        0x923f82a4af194f9b,
        0xab1c5ed5da6d8118,
        0xd807aa98a3030242,
        0x12835b0145706fbe,
        0x243185be4ee4b28c,
        0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f,
        0x80deb1fe3b1696b1,
        0x9bdc06a725c71235,
        0xc19bf174cf692694,
        0xe49b69c19ef14ad2,
        0xefbe4786384f25e3,
        0x0fc19dc68b8cd5b5,
        0x240ca1cc77ac9c65,
        0x2de92c6f592b0275,
        0x4a7484aa6ea6e483,
        0x5cb0a9dcbd41fbd4,
        0x76f988da831153b5,
        0x983e5152ee66dfab,
        0xa831c66d2db43210,
        0xb00327c898fb213f,
        0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2,
        0xd5a79147930aa725,
        0x06ca6351e003826f,
        0x142929670a0e6e70,
        0x27b70a8546d22ffc,
        0x2e1b21385c26c926,
        0x4d2c6dfc5ac42aed,
        0x53380d139d95b3df,
        0x650a73548baf63de,
        0x766a0abb3c77b2a8,
        0x81c2c92e47edaee6,
        0x92722c851482353b,
        0xa2bfe8a14cf10364,
        0xa81a664bbc423001,
        0xc24b8b70d0f89791,
        0xc76c51a30654be30,
        0xd192e819d6ef5218,
        0xd69906245565a910,
        0xf40e35855771202a,
        0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8,
        0x1e376c085141ab53,
        0x2748774cdf8eeb99,
        0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63,
        0x4ed8aa4ae3418acb,
        0x5b9cca4f7763e373,
        0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc,
        0x78a5636f43172f60,
        0x84c87814a1f0ab72,
        0x8cc702081a6439ec,
        0x90befffa23631e28,
        0xa4506cebde82bde9,
        0xbef9a3f7b2c67915,
        0xc67178f2e372532b,
        0xca273eceea26619c,
        0xd186b8c721c0c207,
        0xeada7dd6cde0eb1e,
        0xf57d4f7fee6ed178,
        0x06f067aa72176fba,
        0x0a637dc5a2c898a6,
        0x113f9804bef90dae,
        0x1b710b35131c471b,
        0x28db77f523047d84,
        0x32caab7b40c72493,
        0x3c9ebe0a15c9bebc,
        0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6,
        0x597f299cfc657e2a,
        0x5fcb6fab3ad6faec,
        0x6c44198c4a475817,
    ];
    let mut h: [u64; 8] = [
        0x6a09e667f3bcc908,
        0xbb67ae8584caa73b,
        0x3c6ef372fe94f82b,
        0xa54ff53a5f1d36f1,
        0x510e527fade682d1,
        0x9b05688c2b3e6c1f,
        0x1f83d9abfb41bd6b,
        0x5be0cd19137e2179,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u128) * 8;
    msg.push(0x80);
    while msg.len() % 128 != 112 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(128) {
        let mut w = [0u64; 80];
        for i in 0..16 {
            let mut b = [0u8; 8];
            b.copy_from_slice(&chunk[i * 8..i * 8 + 8]);
            w[i] = u64::from_be_bytes(b);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha1(__data: &[u8]) -> Vec<u8> {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5a827999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_md5(__data: &[u8]) -> Vec<u8> {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let (mut a0, mut b0, mut c0, mut d0) =
        (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(K[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    [a0, b0, c0, d0]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect()
}
fn __xlate_hash_digest(__algo: &str, __data: &[u8]) -> Vec<u8> {
    match __algo {
        "sha256" => __xlate_sha256(__data),
        "sha512" => __xlate_sha512(__data),
        "sha1" => __xlate_sha1(__data),
        "md5" => __xlate_md5(__data),
        _ => panic!("unsupported hash algorithm: {}", __algo),
    }
}
#[derive(Clone, Debug)]
struct __XlateHash {
    algo: String,
    data: Vec<u8>,
    precomputed: Option<Vec<u8>>,
}
impl __XlateHash {
    fn new(__algo: &str, __data: &[u8]) -> Self {
        Self {
            algo: __algo.to_string(),
            data: __data.to_vec(),
            precomputed: None,
        }
    }
    fn update(&mut self, __data: &[u8]) {
        self.data.extend_from_slice(__data);
    }
    fn digest(&self) -> Vec<u8> {
        if let Some(__d) = &self.precomputed {
            return __d.clone();
        }
        __xlate_hash_digest(&self.algo, &self.data)
    }
    fn hexdigest(&self) -> String {
        self.digest().iter().map(|b| format!("{:02x}", b)).collect()
    }
}
fn __xlate_hmac_digest(__algo: &str, __key: &[u8], __msg: &[u8]) -> Vec<u8> {
    let __block = if __algo == "sha512" { 128 } else { 64 };
    let mut __k = if __key.len() > __block {
        __xlate_hash_digest(__algo, __key)
    } else {
        __key.to_vec()
    };
    __k.resize(__block, 0);
    let __ipad: Vec<u8> = __k.iter().map(|b| b ^ 0x36).collect();
    let __opad: Vec<u8> = __k.iter().map(|b| b ^ 0x5c).collect();
    let mut __inner = __ipad;
    __inner.extend_from_slice(__msg);
    let __inner_hash = __xlate_hash_digest(__algo, &__inner);
    let mut __outer = __opad;
    __outer.extend_from_slice(&__inner_hash);
    __xlate_hash_digest(__algo, &__outer)
}
fn __xlate_b64encode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    const STD: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const URL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let __table = if __urlsafe { URL } else { STD };
    let mut __out = Vec::new();
    for __chunk in __data.chunks(3) {
        let __b = [
            __chunk[0] as u32,
            *__chunk.get(1).unwrap_or(&0) as u32,
            *__chunk.get(2).unwrap_or(&0) as u32,
        ];
        let __n = (__b[0] << 16) | (__b[1] << 8) | __b[2];
        __out.push(__table[(__n >> 18) as usize & 63]);
        __out.push(__table[(__n >> 12) as usize & 63]);
        __out.push(if __chunk.len() > 1 {
            __table[(__n >> 6) as usize & 63]
        } else {
            b'='
        });
        __out.push(if __chunk.len() > 2 {
            __table[__n as usize & 63]
        } else {
            b'='
        });
    }
    __out
}
fn __xlate_b64decode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    let __val = |__c: u8| -> Option<u32> {
        match __c {
            b'A'..=b'Z' => Some((__c - b'A') as u32),
            b'a'..=b'z' => Some((__c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((__c - b'0' + 52) as u32),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    };
    let _ = __urlsafe;
    let __clean: Vec<u8> = __data
        .iter()
        .copied()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    let mut __out = Vec::new();
    for __chunk in __clean.chunks(4) {
        let mut __vals = [0u32; 4];
        let mut __pad = 0usize;
        for (i, c) in __chunk.iter().enumerate() {
            if *c == b'=' {
                __pad += 1;
            } else {
                __vals[i] = __val(*c).unwrap_or(0);
            }
        }
        let __n = (__vals[0] << 18) | (__vals[1] << 12) | (__vals[2] << 6) | __vals[3];
        __out.push((__n >> 16) as u8);
        if __pad < 2 {
            __out.push((__n >> 8) as u8);
        }
        if __pad < 1 {
            __out.push(__n as u8);
        }
    }
    __out
}
fn __xlate_random_bytes(__n: usize) -> Vec<u8> {
    use std::io::Read;
    let mut __buf = vec![0u8; __n];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut __buf))
        .expect("failed to read /dev/urandom");
    __buf
}
fn __xlate_uuid4() -> String {
    let mut __b = __xlate_random_bytes(16);
    __b[6] = (__b[6] & 0x0f) | 0x40;
    __b[8] = (__b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        __b[0], __b[1], __b[2], __b[3], __b[4], __b[5], __b[6], __b[7], __b[8], __b[9], __b[10],
        __b[11], __b[12], __b[13], __b[14], __b[15]
    )
}

// from __future__ import annotations (compile-time only)

// import copy (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import secrets (mapped)

// import threading (mapped)

// import time (mapped)

// import unicodedata (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// project import `core.general.items.items` resolved via crate::

pub use crate::core::store_flush::DirtyFlushMixin;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.clan.clan"))
}

pub const CREATE_COST: i64 = 10000;

pub const RENAME_COST: i64 = 1000;

pub const MAX_NAME_LENGTH: i64 = 20;

pub const HISTORY_REASON: &str = "clan_create";

pub const HISTORY_REASON_RENAME: &str = "clan_rename";

pub const POINTS_MINING: i64 = 5;

pub const POINTS_CRAFT: i64 = 5;

pub const POINTS_GACHA_PER_PULL: i64 = 1;

pub const ACTIVITIES: (&str, &str, &str) = ("mining", "craft", "gacha");

pub fn __data_LEVEL_TABLE() -> &'static Vec<(i64, i64, i64)> {
    static DATA: std::sync::OnceLock<Vec<(i64, i64, i64)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            (1, 0, 10),
            (2, 500, 15),
            (3, 2000, 20),
            (4, 5000, 30),
            (5, 12000, 50),
        )
    })
}

pub const STATS_LEVEL: i64 = 3;

pub const KICK_COOLDOWN_DAYS: i64 = 3;

pub const LEAVE_COOLDOWN_DAYS: i64 = 5;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub fn level_for(mut points: i64) -> i64 {
    points = (points as i64);
    let mut level = (__xlate_index(&__data_LEVEL_TABLE(), 0 as i64)).0;
    for (lv, required, _cap) in __data_LEVEL_TABLE() {
        if points >= required {
            level = lv;
        }
    }
    level
}

pub fn member_cap_for(points: i64) -> i64 {
    let mut level = level_for(points);
    for (lv, _required, cap) in __data_LEVEL_TABLE() {
        if lv == level {
            return cap;
        }
    }
    (__xlate_index(&__data_LEVEL_TABLE(), 0 as i64)).2
}

pub fn next_level_requirement(points: i64) -> Option<i64> {
    let mut level = level_for(points);
    for (lv, required, _cap) in __data_LEVEL_TABLE() {
        if lv == level + 1 {
            return Some(required);
        }
    }
    {
        None
    }
}

pub fn _new_invite_code(clan_id: String) -> String {
    format!(
        "{}-{}",
        clan_id,
        __xlate_random_bytes(3 as usize)
            .iter()
            .map(|__b| format!("{:02x}", __b))
            .collect::<String>()
            .to_uppercase()
    )
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ClanError {
    pub message: String,
}
impl ClanError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for ClanError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub fn normalize_name(name: String) -> String {
    let mut normalized = __xlate_casefold(
        &__xlate_unicode_normalize(&"NFKC", &format!("{}", name))
            .trim()
            .to_string(),
    );
    normalized
        .split_whitespace()
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>()
        .join(" ")
}

pub fn _empty_state() -> Value {
    serde_json::Value::Object(
        vec![
            (
                ("clans").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
            (
                ("user_clan").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
            (("next_id").to_string(), serde_json::to_value(&(1)).unwrap()),
            (
                ("cooldowns").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
            (
                ("bonus_claims").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn _clean_stats(raw: &Value) -> HashMap<String, i64> {
    let mut stats = {
        let __t = (ACTIVITIES);
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
    }
    .map(|activity| (activity.to_string(), 0))
    .collect::<std::collections::HashMap<_, _>>();
    if (raw.is_object()) {
        for activity in {
            let __t = (ACTIVITIES);
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        } {
            let mut value = __get(&raw, activity);
            if (value.is_boolean() || value.is_i64() || value.is_u64()) && {
                let __v = &(value);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            } > 0
            {
                stats.insert(activity.to_string(), {
                    let __v = &(value);
                    if let Some(__b) = __v.as_bool() {
                        __b as i64
                    } else {
                        __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                    }
                });
            }
        }
    }
    stats
}

pub fn _clean_state(raw: &Value) -> Value {
    let mut state = _empty_state();
    if !(raw.is_object()) {
        return state;
    }
    let mut clans = __get(&raw, "clans");
    if (clans.is_object()) {
        for (clan_id, entry) in clans.as_object().unwrap().iter() {
            if !(entry.is_object()) {
                continue;
            }
            let mut members_raw = __get(&entry, "members");
            let mut members: Value = serde_json::Value::Object(vec![].into_iter().collect());
            if (members_raw.is_object()) {
                for (uid, member) in members_raw.as_object().unwrap().iter() {
                    if !(member.is_object()) {
                        continue;
                    }
                    let mut points = __get(&member, "points");
                    members[format!("{}", uid)] = serde_json::to_value(
                        &(serde_json::Value::Object(
                            vec![
                                (
                                    ("joined_at").to_string(),
                                    serde_json::to_value(
                                        &(__str_of(&{
                                            let __v = (__get(&member, "joined_at")).clone();
                                            if __truthy(&(__v)) {
                                                (__v).clone()
                                            } else {
                                                serde_json::Value::String(("").to_string())
                                            }
                                        })),
                                    )
                                    .unwrap(),
                                ),
                                (
                                    ("points").to_string(),
                                    serde_json::to_value(
                                        &(if (points.is_boolean()
                                            || points.is_i64()
                                            || points.is_u64())
                                            && {
                                                let __v = &(points);
                                                if let Some(__b) = __v.as_bool() {
                                                    __b as i64
                                                } else {
                                                    __v.as_i64().unwrap_or_else(|| {
                                                        __v.as_u64().unwrap() as i64
                                                    })
                                                }
                                            } > 0
                                        {
                                            serde_json::to_value(
                                                &({
                                                    let __v = &(points);
                                                    if let Some(__b) = __v.as_bool() {
                                                        __b as i64
                                                    } else {
                                                        __v.as_i64().unwrap_or_else(|| {
                                                            __v.as_u64().unwrap() as i64
                                                        })
                                                    }
                                                }
                                                    as i64),
                                            )
                                            .unwrap()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }),
                                    )
                                    .unwrap(),
                                ),
                            ]
                            .into_iter()
                            .collect(),
                        )),
                    )
                    .unwrap();
                }
            }
            if __truthy(
                &({
                    let __v = (__get(&entry, "leader").is_some()).clone();
                    if __v {
                        members
                    } else {
                        serde_json::to_value(&(__v)).unwrap()
                    }
                }),
            ) {
                let mut total = __get(&entry, "total_points");
                let mut announced = __get(&entry, "level_announced");
                (state)
                    .get("clans")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "clans")))
                    .clone()[format!("{}", clan_id)] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("name").to_string(),
                                serde_json::to_value(
                                    &(__str_of(&{
                                        let __v = (__get(&entry, "name")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::Value::String(("").to_string())
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("leader").to_string(),
                                serde_json::to_value(
                                    &(__str_of(
                                        &(entry)
                                            .get("leader")
                                            .unwrap_or_else(|| {
                                                __xlate_raise("KeyError", format!("'{}'", "leader"))
                                            })
                                            .clone(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("created_at").to_string(),
                                serde_json::to_value(
                                    &(__str_of(&{
                                        let __v = (__get(&entry, "created_at")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::Value::String(("").to_string())
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (("members").to_string(), (members).clone()),
                            (
                                ("total_points").to_string(),
                                serde_json::to_value(
                                    &(if (total.is_boolean() || total.is_i64() || total.is_u64())
                                        && {
                                            let __v = &(total);
                                            if let Some(__b) = __v.as_bool() {
                                                __b as i64
                                            } else {
                                                __v.as_i64()
                                                    .unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                            }
                                        } > 0
                                    {
                                        ({
                                            let __v = &(total);
                                            if let Some(__b) = __v.as_bool() {
                                                __b as i64
                                            } else {
                                                __v.as_i64()
                                                    .unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                            }
                                        } as i64)
                                    } else {
                                        members
                                            .as_object()
                                            .unwrap()
                                            .values()
                                            .map(|m| {
                                                (m).get("points")
                                                    .unwrap_or_else(|| {
                                                        __xlate_raise(
                                                            "KeyError",
                                                            format!("'{}'", "points"),
                                                        )
                                                    })
                                                    .clone()
                                            })
                                            .sum::<i64>()
                                    }),
                                )
                                .unwrap(),
                            ),
                            (
                                ("stats").to_string(),
                                serde_json::to_value(&(_clean_stats(__get(&entry, "stats"))))
                                    .unwrap(),
                            ),
                            (
                                ("invite_code").to_string(),
                                serde_json::to_value(
                                    &(__str_of(&{
                                        let __v = (__get(&entry, "invite_code")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::Value::String(("").to_string())
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("level_announced").to_string(),
                                serde_json::to_value(
                                    &(if (announced.is_boolean()
                                        || announced.is_i64()
                                        || announced.is_u64())
                                        && {
                                            let __v = &(announced);
                                            if let Some(__b) = __v.as_bool() {
                                                __b as i64
                                            } else {
                                                __v.as_i64()
                                                    .unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                            }
                                        } > 0
                                    {
                                        serde_json::to_value(
                                            &({
                                                let __v = &(announced);
                                                if let Some(__b) = __v.as_bool() {
                                                    __b as i64
                                                } else {
                                                    __v.as_i64().unwrap_or_else(|| {
                                                        __v.as_u64().unwrap() as i64
                                                    })
                                                }
                                            } as i64),
                                        )
                                        .unwrap()
                                    } else {
                                        serde_json::to_value(&(1)).unwrap()
                                    }),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
        }
    }
    let mut user_clan = __get(&raw, "user_clan");
    if (user_clan.is_object()) {
        for (uid, clan_id) in user_clan.as_object().unwrap().iter() {
            if (state)
                .get("clans")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "clans")))
                .clone()
                .get(&__str_of(&clan_id))
                .is_some()
                && (((state)
                    .get("clans")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "clans")))
                    .clone())
                .get(__str_of(&clan_id).as_str())
                .unwrap_or_else(|| {
                    __xlate_raise("KeyError", format!("'{}'", __str_of(&clan_id).as_str()))
                })
                .clone())
                .get("members")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "members")))
                .clone()
                .get(&format!("{}", uid))
                .is_some()
            {
                (state)
                    .get("user_clan")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "user_clan")))
                    .clone()[format!("{}", uid)] =
                    serde_json::to_value(&(__str_of(&clan_id))).unwrap();
            }
        }
    }
    let mut next_id = __get(&raw, "next_id");
    if (next_id.is_boolean() || next_id.is_i64() || next_id.is_u64()) && {
        let __v = &(next_id);
        if let Some(__b) = __v.as_bool() {
            __b as i64
        } else {
            __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
        }
    } > 0
    {
        state["next_id"] = serde_json::to_value(
            &({
                let __v = &(next_id);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            }),
        )
        .unwrap();
    }
    let mut cooldowns = __get(&raw, "cooldowns");
    if (cooldowns.is_object()) {
        for (uid, entry) in cooldowns.as_object().unwrap().iter() {
            if (entry.is_object())
                && ({
                    let __v = &(__get(&entry, "until"));
                    (__v.is_string())
                })
            {
                (state)
                    .get("cooldowns")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "cooldowns")))
                    .clone()[format!("{}", uid)] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("until").to_string(),
                                ((entry)
                                    .get("until")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "until"))
                                    })
                                    .clone())
                                .clone(),
                            ),
                            (
                                ("kind").to_string(),
                                serde_json::to_value(
                                    &(__str_of(&{
                                        let __v = (__get(&entry, "kind")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::Value::String(("").to_string())
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
        }
    }
    let mut bonus_claims = __get(&raw, "bonus_claims");
    if (bonus_claims.is_object()) {
        for (uid, day) in bonus_claims.as_object().unwrap().iter() {
            if (day.is_string()) {
                (state)
                    .get("bonus_claims")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "bonus_claims")))
                    .clone()[format!("{}", uid)] =
                    serde_json::to_value(&(day.as_str().unwrap().to_string())).unwrap();
            }
        }
    }
    state
}

pub fn __data__DEFAULT_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .join("data")
            .join("clans.json")
    })
}

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"CLAN_DATA_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            __data__DEFAULT_PATH()
        }
    })
}

// UNIMPLEMENTED: class ClanStore: inheritance from DirtyFlushMixin is not supported in v1 (core/game/clan/clan.py:212:0)

pub fn __global__shared_store() -> &'static std::sync::Mutex<Option<ClanStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<ClanStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __data__shared_lock() -> &'static std::sync::Arc<__XlateLock> {
    static DATA: std::sync::OnceLock<std::sync::Arc<__XlateLock>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLock::new())
}

pub fn shared_store() -> ClanStore {
    if __global__shared_store().lock().unwrap().clone().is_none() {
        let __lock_0 = {
            let __l = (__data__shared_lock()).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        if __global__shared_store().lock().unwrap().clone().is_none() {
            *__global__shared_store().lock().unwrap() = Some(ClanStore::new((), 20, 60.0));
        }
        drop(__lock_0);
    }
    (__global__shared_store().lock().unwrap().clone()).unwrap()
}

pub fn award_points(user_id: String, points: i64, activity: Option<String>) {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_2: Option<()> = None;
        let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_1 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                if (points != 0) {
                    shared_store().add_points(format!("{}", user_id), (points as i64), activity);
                }
                None
            }));
        match __try_res_1 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_2 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                __data_logger().exception(&format!(
                                    "clan: 貢献ポイントの加算に失敗 user={}",
                                    user_id
                                ));
                                None
                            },
                        ));
                        match __h_res_4 {
                            Ok(__hr) => {
                                __try_ret_2 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_3 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_3 = Some(__payload);
                    }
                } else {
                    __try_pend_3 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_3 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_2 {
            return;
        }
    }
}

fn main() {}
