//! 連携広告枠の共通部品。
//!
//! 連携クリエイティブ（パートナー／自社の告知）を1か所で管理し、
//! 表示面（いまは boardNotify RTA の記録表示）が順送りで1件ずつ出す。
//!
//! クリエイティブの供給元は2つ：
//! - ハウス枠：このファイルの定数 ``CREATIVES``（自社告知）。
//! - パートナー広告：Web の広告申請システムで承認された申請。
//!   bot_kv の ``partner_ads`` 名前空間（1申請＝1キー）に Web 側だけが書き、
//!   Bot は読むだけ。承認された広告は掲載期限なしで永続表示される
//!   （2026-11-10 のユーザー決定で、承認から30日の期限は撤廃）。
//!   Bot は読み取り時点の判定（承認済み・対象ギルドが guild_registry に
//!   現存）で配信対象を決めるため、Bot 退出による自動失効も、レコードを
//!   書き換えずに読み取りで効く。レコードの ``expires_at`` は旧仕様の
//!   名残で、Bot は無視する（互換のため残っていても構わない）。
//!
//! 配信の配分は、承認広告がある間はハウス枠を合算25%相当に間引き
//! （4回に1回）、残りを承認広告が均等に回す。承認広告が0件なら
//! ハウス枠だけの順送り（従来どおり）。
//!
//! 読み取りは60秒TTLのメモリキャッシュ。``pick_creative()`` は同期関数の
//! ため、キャッシュが古いときは裏で非同期に読み直しを予約する。
//! 読み込みに失敗したら手元のキャッシュ（初回は空＝ハウス枠のみ）で
//! 配信を続ける。広告の読み取り失敗で記録表示そのものが送れなくなる
//! ことは決してない。
//!
//! 広告枠は強制表示：ギルドごとの ON/OFF は無い。旧仕様で使っていた
//! guild_settings の "boardnotify" セクション（キー ads_enabled）は
//! もう読み書きしない（保存済みの値が残っていても無視される）。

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
fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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

#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateCount {
    cur: std::rc::Rc<std::cell::Cell<i64>>,
    step: i64,
}
impl __XlateCount {
    fn new(__start: i64, __step: i64) -> Self {
        Self {
            cur: std::rc::Rc::new(std::cell::Cell::new(__start)),
            step: __step,
        }
    }
    fn next_val(&self) -> i64 {
        let __v = self.cur.get();
        self.cur.set(__v + self.step);
        __v
    }
}
#[allow(dead_code)]
fn __xlate_permutations<T: Clone>(__pop: &[T], __r: i64) -> Vec<Vec<T>> {
    if __r < 0 {
        return Vec::new();
    }
    let __r = __r as usize;
    if __r > __pop.len() {
        return Vec::new();
    }
    // CPython itertools.permutations order: lexicographic by index.
    let __n = __pop.len();
    let mut __indices: Vec<usize> = (0..__n).collect();
    let mut __cycles: Vec<usize> = (__n - __r + 1..=__n).rev().collect();
    let mut __out = vec![__indices[..__r]
        .iter()
        .map(|__i| __pop[*__i].clone())
        .collect::<Vec<T>>()];
    if __r == 0 {
        return __out;
    }
    loop {
        let mut __advanced = false;
        for __i in (0..__r).rev() {
            __cycles[__i] -= 1;
            if __cycles[__i] == 0 {
                let __tmp = __indices[__i];
                __indices.remove(__i);
                __indices.push(__tmp);
                __cycles[__i] = __n - __i;
            } else {
                let __j = __cycles[__i];
                __indices.swap(__i, __n - __j);
                __out.push(
                    __indices[..__r]
                        .iter()
                        .map(|__x| __pop[*__x].clone())
                        .collect(),
                );
                __advanced = true;
                break;
            }
        }
        if !__advanced {
            break;
        }
    }
    __out
}
#[allow(dead_code)]
fn __xlate_combinations<T: Clone>(__pop: &[T], __r: i64) -> Vec<Vec<T>> {
    if __r < 0 {
        return Vec::new();
    }
    let __r = __r as usize;
    let __n = __pop.len();
    if __r > __n {
        return Vec::new();
    }
    if __r == 0 {
        return vec![Vec::new()];
    }
    let mut __indices: Vec<usize> = (0..__r).collect();
    let mut __out = vec![__indices
        .iter()
        .map(|__i| __pop[*__i].clone())
        .collect::<Vec<T>>()];
    loop {
        let mut __i = __r;
        loop {
            if __i == 0 {
                return __out;
            }
            __i -= 1;
            if __indices[__i] != __i + __n - __r {
                break;
            }
        }
        __indices[__i] += 1;
        for __j in __i + 1..__r {
            __indices[__j] = __indices[__j - 1] + 1;
        }
        __out.push(__indices.iter().map(|__x| __pop[*__x].clone()).collect());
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

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import itertools (mapped)

// import logging (mapped)

// import time (mapped)

// import dataclasses (mapped)

// typing import (Any, Callable, Mapping, Optional) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.ads"))
}

pub const FIELD_NAME: &str = "連携";

pub const PARTNER_NAMESPACE: &str = "partner_ads";

pub const REGISTRY_NAMESPACE: &str = "guild_registry";

pub const CACHE_TTL_SECONDS: f64 = 60.0;

pub const HOUSE_SLOT_INTERVAL: i64 = 4;

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Creative {
    pub name: String,
    pub text: String,
    pub url: String,
}
impl std::fmt::Display for Creative {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Creative(")?;
        write!(
            __f,
            "name='{}'",
            self.name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "text='{}'",
            self.text.replace('\\', "\\\\").replace('\'', "\\'")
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
impl Creative {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            text: String::new(),
            url: String::new(),
        }
    }
    pub fn new(name: String, text: String, url: String) -> Self {
        Self { name, text, url }
    }
}

pub fn __data__slot_counter() -> &'static __XlateCount {
    static DATA: std::sync::OnceLock<__XlateCount> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateCount::new(0, 1))
}

pub fn __data__house_counter() -> &'static __XlateCount {
    static DATA: std::sync::OnceLock<__XlateCount> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateCount::new(0, 1))
}

pub fn __data__partner_counter() -> &'static __XlateCount {
    static DATA: std::sync::OnceLock<__XlateCount> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateCount::new(0, 1))
}

pub fn __global__partner_creatives() -> &'static std::sync::Mutex<Vec<Creative>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Vec<Creative>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(Vec::<Creative>::new()))
}

pub fn __global__partner_loaded_at() -> &'static std::sync::Mutex<Option<f64>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<f64>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__partner_refresh_task() -> &'static std::sync::Mutex<Option<Task>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Task>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__kv_factory() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _get_kv(namespace: String) -> Value {
    if __global__kv_factory().lock().unwrap().clone().is_some() {
        return _kv_factory(namespace);
    }
    use crate::core::support::storage::KVStore;
    todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")
}

// UNIMPLEMENTED: function `set_kv_factory` has unannotated parameter(s): factory (core/ads.py:98:0)

pub fn partner_creatives_from_records(
    records: &Value,
    registry_guild_ids: HashSet<String>,
) -> Vec<Creative> {
    let mut result: Vec<Creative> = Vec::<Creative>::new();
    for key in {
        let mut __v = records.clone();
        __v.sort();
        if false {
            __v.reverse();
        }
        __v
    } {
        let mut record = (records)
            .get((key).as_str().unwrap_or(""))
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", key)))
            .clone();
        if !(record.is_object()) {
            continue;
        }
        if __get(&record, "status").as_str() != Some("approved") {
            continue;
        }
        let mut guild_id = __get(&record, "guild_id");
        guild_id = if guild_id.is_some() {
            __str_of(&guild_id)
        } else {
            "".to_string()
        };
        if !(__truthy(&(guild_id))) || !registry_guild_ids.contains(&guild_id) {
            continue;
        }
        let mut text = __get(&record, "text");
        let mut url = __get(&record, "url");
        if !(text.is_string())
            || !(!(text.as_str().unwrap().to_string().trim().to_string()).is_empty())
        {
            continue;
        }
        if !(url.is_string()) || !(url.as_str().unwrap().to_string().starts_with(&"https://")) {
            continue;
        }
        let mut name = __get(&record, "guild_name");
        result.push(Creative::new(
            if __truthy(
                &({
                    let __v = (name.is_string()).clone();
                    if __v {
                        (name.as_str().unwrap().to_string()).clone()
                    } else {
                        serde_json::to_value(&(__v)).unwrap()
                    }
                }),
            ) {
                format!("{}", name.as_str().unwrap().to_string())
            } else {
                "パートナー".to_string()
            },
            text.as_str().unwrap().to_string(),
            url.as_str().unwrap().to_string(),
        ));
    }
    result
}

pub async fn refresh_partner_ads(force: bool) -> Vec<Creative> {
    let mut now_mono = __xlate_monotonic();
    if !(force)
        && __global__partner_loaded_at()
            .lock()
            .unwrap()
            .clone()
            .is_some()
        && now_mono - __global__partner_loaded_at().lock().unwrap().clone() < CACHE_TTL_SECONDS
    {
        return __global__partner_creatives()
            .lock()
            .unwrap()
            .clone()
            .iter()
            .cloned()
            .collect::<Vec<_>>();
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_partner_loaded_at, creatives) escape into enclosing scope (core/ads.py:155:4)
    *__global__partner_creatives().lock().unwrap() = creatives;
    *__global__partner_loaded_at().lock().unwrap() = Some(now_mono);
    creatives.into_iter().collect::<Vec<_>>()
}

pub fn _schedule_refresh() {
    if __global__partner_loaded_at()
        .lock()
        .unwrap()
        .clone()
        .is_some()
        && __xlate_monotonic() - __global__partner_loaded_at().lock().unwrap().clone()
            < CACHE_TTL_SECONDS
    {
        return;
    }
    if __global__partner_refresh_task()
        .lock()
        .unwrap()
        .clone()
        .is_some()
        && !(__global__partner_refresh_task()
            .lock()
            .unwrap()
            .clone()
            .done())
    {
        return;
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (loop) escape into enclosing scope (core/ads.py:182:4)
    *__global__partner_refresh_task().lock().unwrap() =
        Some(r#loop.create_task(refresh_partner_ads(false)));
}

pub fn _pick_house() -> Option<Creative> {
    if !(!(CREATIVES).is_empty()) {
        return { None };
    }
    Some(__xlate_index(
        &CREATIVES,
        __pymod(
            __data__house_counter().next_val(),
            ((CREATIVES).len() as i64),
        ) as i64,
    ))
}

pub fn pick_creative() -> Option<Creative> {
    _schedule_refresh();
    let mut partners = __global__partner_creatives().lock().unwrap().clone();
    if !(partners).is_empty() {
        let mut slot = __data__slot_counter().next_val();
        if __pymod(slot, HOUSE_SLOT_INTERVAL) != 0 {
            return Some(__xlate_index(
                &partners,
                __pymod(
                    __data__partner_counter().next_val(),
                    ((partners).len() as i64),
                ) as i64,
            ));
        }
    }
    _pick_house()
}

pub fn ad_field(creative: Option<Creative>) -> Option<(String, String)> {
    if creative.is_none() {
        return { None };
    }
    Some((
        FIELD_NAME.to_string(),
        format!(
            "[{}]({})",
            creative.clone().unwrap().text,
            creative.clone().unwrap().url
        ),
    ))
}

pub fn next_ad_field() -> Option<(String, String)> {
    ad_field(pick_creative())
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut CREATIVES: Vec<Creative> = vec![
            Creative::new(
                ("サーバー連携 募集中").to_string(),
                ("サーバー連携 募集中 — あなたのサーバーもこの広告枠に掲載できます").to_string(),
                "https://agobot.app/dashboard/ads".to_string(),
            ),
            Creative::new(
                ("AGO BOT 公式サイト").to_string(),
                ("AGO BOT 公式サイト — 全機能の解説と導入はこちら").to_string(),
                "https://agobot.app".to_string(),
            ),
        ];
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
