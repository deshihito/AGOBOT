//! EXP・レベルの計算と永続化。元 cogs/general.py から分割。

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
fn __pypow_f64(__a: f64, __b: f64) -> f64 {
    if __a == 0.0 && __b < 0.0 {
        __xlate_raise(
            "ZeroDivisionError",
            "0.0 cannot be raised to a negative power".to_string(),
        );
    }
    __a.powf(__b)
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

pub use crate::core::paths::repo_root as _shared_repo_root;

pub use crate::core::general::common::*;

pub fn exp_for_next(mut level: i64, base: i64, ratio: f64) -> i64 {
    if level < 1 {
        level = 1;
    }
    std::cmp::max(
        1,
        __xlate_round_f64((base as f64) * __pypow_f64(ratio, (level - 1 as f64)), None) as i64,
    )
}

pub fn level_from_exp(total_exp: i64, base: i64, ratio: f64) -> (i64, i64, i64) {
    let mut level = 1;
    let mut remaining = std::cmp::max(0, ((total_exp) as i64));
    while true {
        let mut need = exp_for_next(level, base, ratio);
        if remaining < need {
            return (level, remaining, need);
        }
        remaining -= need;
        level += 1;
        if level > 9999 {
            return (level, remaining, need);
        }
    }
}

pub fn general_level(chat_exp: i64, vc_exp: i64) -> i64 {
    let (mut cl, _, _) = level_from_exp(chat_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO);
    let (mut vl, _, _) = level_from_exp(vc_exp, VC_EXP_BASE, VC_EXP_RATIO);
    std::cmp::max(1, __floordiv(cl + vl, 2))
}

pub fn _user_general_level(user: &Value) -> i64 {
    general_level(
        _as_int(__get(&user, "chat_exp"), 0),
        _as_int(__get(&user, "vc_exp"), 0),
    )
}

// UNIMPLEMENTED: function `_as_float` has unannotated parameter(s): value (core/general/exp/exp.py:42:0)

// UNIMPLEMENTED: function `_as_int` has unannotated parameter(s): value (core/general/exp/exp.py:50:0)

pub fn _repo_root() -> PathBuf {
    _shared_repo_root()
}

pub fn __data__EXP_STRAY_FILE() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __xlate_index(
            &(std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>()),
            2 as i64,
        )
        .join("data")
        .join("exp.json")
    })
}

pub fn __global__EXP_DATA() -> &'static std::sync::Mutex<Option<Value>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Value>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__EXP_LOCK() -> &'static std::sync::Mutex<Option<Lock>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Lock>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _exp_lock() -> Lock {
    if __global__EXP_LOCK().lock().unwrap().clone().is_none() {
        *__global__EXP_LOCK().lock().unwrap() = Some(todo!("UNIMPLEMENTED: `asyncio.Lock()` requires an async runtime (tokio/async-std) and is unsupported"));
    }
    (__global__EXP_LOCK().lock().unwrap().clone()).unwrap()
}

// UNIMPLEMENTED: function `_store_fetch` has unannotated parameter(s): store (core/general/exp/exp.py:91:0)

pub fn _read_exp_file() -> Value {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Value> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                let f = EXP_FILE.to_string();
                let mut data = json.load(f);
                return Some(if (data.is_object()) {
                    data
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                });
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
                    if __xlate_exc_matches(&__exc, "FileNotFoundError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Value> {
                                return Some(serde_json::Value::Object(
                                    vec![].into_iter().collect(),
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
                    } else if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Value> {
                                crate::core::general::common::__data_logger().exception(&format!("EXP: {} の読み込みに失敗しました。壊れたファイルを退避して続行します", EXP_FILE));
                                {
                                    __xlate_install_exc_hook();
                                    let mut __try_ret_6: Option<Value> = None;
                                    let mut __try_pend_7: Option<Box<dyn std::any::Any + Send>> =
                                        None;
                                    let __try_res_5 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                            std::fs::rename(
                                                &EXP_FILE,
                                                &EXP_FILE.with_file_name(&format!(
                                                    "{}{}",
                                                    EXP_FILE
                                                        .file_name()
                                                        .map(|__s| __s
                                                            .to_string_lossy()
                                                            .into_owned())
                                                        .unwrap_or_default(),
                                                    format!(
                                                        ".broken-{}",
                                                        ((std::time::SystemTime::now()
                                                            .duration_since(std::time::UNIX_EPOCH)
                                                            .unwrap()
                                                            .as_secs_f64())
                                                            as i64)
                                                    )
                                                )),
                                            )
                                            .unwrap();
                                            None
                                        }),
                                    );
                                    match __try_res_5 {
                                        Ok(__r) => {
                                            if __r.is_some() {
                                                __try_ret_6 = __r;
                                            } else {
                                            }
                                        }
                                        Err(__payload) => {
                                            if let Some(__exc) =
                                                __payload.downcast_ref::<__XlateExc>()
                                            {
                                                let __exc = __exc.clone();
                                                if __xlate_exc_matches(&__exc, "OSError") {
                                                    let __h_res_8 = std::panic::catch_unwind(
                                                        std::panic::AssertUnwindSafe(
                                                            || -> Option<Value> {
                                                                crate::core::general::common::__data_logger().debug(&format!("{}", "EXP: 壊れたファイルの退避に失敗しました"));
                                                                None
                                                            },
                                                        ),
                                                    );
                                                    match __h_res_8 {
                                                        Ok(__hr) => {
                                                            __try_ret_6 = __hr;
                                                        }
                                                        Err(__hp) => {
                                                            __try_pend_7 = Some(__hp);
                                                        }
                                                    }
                                                } else {
                                                    __try_pend_7 = Some(__payload);
                                                }
                                            } else {
                                                __try_pend_7 = Some(__payload);
                                            }
                                        }
                                    }
                                    if let Some(__p) = __try_pend_7 {
                                        std::panic::resume_unwind(__p);
                                    }
                                    if let Some(__v) = __try_ret_6 {
                                        return Some(__v);
                                    }
                                }
                                return Some(serde_json::Value::Object(
                                    vec![].into_iter().collect(),
                                ));
                                None
                            },
                        ));
                        match __h_res_4 {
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
    unreachable!();
}

pub fn _write_exp_file(payload: String) {
    {
        let __r = if true {
            std::fs::create_dir_all(
                &EXP_FILE
                    .parent()
                    .unwrap_or(std::path::Path::new(""))
                    .to_path_buf(),
            )
        } else {
            std::fs::create_dir(
                &EXP_FILE
                    .parent()
                    .unwrap_or(std::path::Path::new(""))
                    .to_path_buf(),
            )
        };
        match __r {
            Ok(()) => (),
            Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(__e) => __xlate_raise("OSError", __e.to_string()),
        }
    };
    let mut tmp = EXP_FILE.with_file_name(&format!(
        "{}{}",
        EXP_FILE
            .file_name()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        ".tmp"
    ));
    let mut f = std::fs::File::create(&tmp).unwrap();
    {
        use std::io::Write;
        write!(f, "{}", payload).unwrap();
    };
    f.flush();
    os.fsync(f.fileno());
    std::fs::rename(&tmp, &EXP_FILE).unwrap();
}

pub fn _exp_root() -> Value {
    if __global__EXP_DATA().lock().unwrap().clone().is_none() {
        let mut data = _read_exp_file();
        if (!((std::env::var(&"EXP_DATA_PATH").ok())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty()))
            && __data__EXP_STRAY_FILE().is_file())
        {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_10: Option<Value> = None;
                let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_9 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                        let f = __data__EXP_STRAY_FILE().to_string();
                        let mut stray = json.load(f);
                        if __truthy(
                            &({
                                let __v = (stray.is_object()).clone();
                                if __v {
                                    stray
                                } else {
                                    serde_json::to_value(&(__v)).unwrap()
                                }
                            }),
                        ) {
                            _merge_exp(&(data), &(stray));
                        }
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
                                    std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                        crate::core::general::common::__data_logger().debug(
                                            &format!("{}", "EXP: 旧保存先の読み込みに失敗しました"),
                                        );
                                        None
                                    }),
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
        {
            __xlate_install_exc_hook();
            let mut __try_ret_14: Option<Value> = None;
            let mut __try_pend_15: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_13 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                    let mut legacy = _store_fetch(
                        crate::core::support::guild_settings::get_store(),
                        EXP_STORE_KEY,
                    );
                    if (todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                        && legacy)
                    {
                        _merge_exp(&(data), legacy);
                    }
                    None
                }));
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
                                    crate::core::general::common::__data_logger().exception(
                                        &format!(
                                        "{}",
                                        "EXP: 旧ストアからの引き継ぎに失敗しました (無視して続行)"
                                    ),
                                    );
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
        *__global__EXP_DATA().lock().unwrap() = Some(data);
    }
    (__global__EXP_DATA().lock().unwrap().clone()).unwrap()
}

pub async fn _exp_load() -> Value {
    _exp_root()
}

pub async fn _exp_save() -> bool {
    let mut data = _exp_root();
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/exp/exp.py:188:4)
}

pub fn _merge_exp(dst: &Value, src: &Value) {
    let mut dst = dst.clone();
    for (gid, users) in src.as_object().unwrap().iter() {
        if !(users.is_object()) {
            continue;
        }
        let mut dusers = (__get(&dst, gid)).clone();
        if !(dusers.is_object()) {
            let __chain_17 = serde_json::Value::Object(vec![].into_iter().collect());
            let __chain_18 = __chain_17.clone();
            dusers = __chain_18;
            dst[gid] = serde_json::to_value(&(__chain_17)).unwrap();
        }
        for (uid, u) in users.as_object().unwrap().iter() {
            if !(u.is_object()) {
                continue;
            }
            let mut du = (__get(&dusers, uid)).clone();
            if !(du.is_object()) {
                dusers[uid] = serde_json::to_value(&(u)).unwrap();
                continue;
            }
            for (k, v) in u.as_object().unwrap().iter() {
                if {
                    let __in_lhs = k;
                    let __in_t = ("chat_exp".to_string(), "vc_exp".to_string());
                    __in_t.0.as_str() == __in_lhs || __in_t.1.as_str() == __in_lhs
                } {
                    du[k] = serde_json::to_value(
                        &(std::cmp::max(_as_int(__get(&du, k), 0), _as_int(v, 0))),
                    )
                    .unwrap();
                } else if {
                    let __in_lhs = k;
                    let __in_t = (
                        "last_chat_grant".to_string(),
                        "vc_last_tick".to_string(),
                        "vc_accum_sec".to_string(),
                    );
                    __in_t.0.as_str() == __in_lhs
                        || __in_t.1.as_str() == __in_lhs
                        || __in_t.2.as_str() == __in_lhs
                } {
                    du[k] = serde_json::to_value(
                        &((_as_float(__get(&du, k), 0.0)).max(_as_float(v, 0.0))),
                    )
                    .unwrap();
                }
            }
        }
    }
}

pub fn _exp_ensure(data: &Value, guild_id: i64, user_id: i64) -> Value {
    let mut data = data.clone();
    let mut g = (__get(&data, &format!("{}", guild_id))).clone();
    if !(g.is_object()) {
        let __chain_19 = serde_json::Value::Object(vec![].into_iter().collect());
        let __chain_20 = __chain_19.clone();
        g = __chain_20;
        data[format!("{}", guild_id)] = serde_json::to_value(&(__chain_19)).unwrap();
    }
    let mut u = (__get(&g, &format!("{}", user_id))).clone();
    if !(u.is_object()) {
        let __chain_21 = serde_json::Value::Object(vec![].into_iter().collect());
        let __chain_22 = __chain_21.clone();
        u = __chain_22;
        g[format!("{}", user_id)] = serde_json::to_value(&(__chain_21)).unwrap();
    }
    (u).as_object_mut()
        .unwrap()
        .entry(("chat_exp").to_string())
        .or_insert(serde_json::to_value(&(0)).unwrap())
        .clone();
    (u).as_object_mut()
        .unwrap()
        .entry(("vc_exp").to_string())
        .or_insert(serde_json::to_value(&(0)).unwrap())
        .clone();
    (u).as_object_mut()
        .unwrap()
        .entry(("last_chat_grant").to_string())
        .or_insert(serde_json::to_value(&(0.0)).unwrap())
        .clone();
    (u).as_object_mut()
        .unwrap()
        .entry(("vc_accum_sec").to_string())
        .or_insert(serde_json::to_value(&(0.0)).unwrap())
        .clone();
    (u).as_object_mut()
        .unwrap()
        .entry(("vc_last_tick").to_string())
        .or_insert(serde_json::to_value(&(0.0)).unwrap())
        .clone();
    u
}

pub fn _grant_chat_exp(user: &Value, now: f64) -> bool {
    let mut user = user.clone();
    let mut last = _as_float(__get(&user, "last_chat_grant"), 0.0);
    let mut has_history = {
        let __cmp_23 = last;
        (0.0 < __cmp_23) && (__cmp_23 <= now + (HISTORY_FUTURE_TOLERANCE as f64))
    };
    if (has_history
        && now - last < (crate::core::general::common::__data_CHAT_EXP_INTERVAL() as f64))
    {
        return false;
    }
    user["chat_exp"] =
        serde_json::to_value(&(_as_int(__get(&user, "chat_exp"), 0) + CHAT_EXP_PER_GRANT)).unwrap();
    user["last_chat_grant"] = serde_json::to_value(&(now)).unwrap();
    true
}

pub fn _grant_vc_exp(user: &Value, now: f64) -> bool {
    let mut user = user.clone();
    let mut last = _as_float(__get(&user, "vc_last_tick"), 0.0);
    if (last <= 0.0 || last > now + (HISTORY_FUTURE_TOLERANCE as f64)) {
        user["vc_last_tick"] = serde_json::to_value(&(now)).unwrap();
        return false;
    }
    let mut delta =
        ((0.0).max(now - last)).min(crate::core::general::common::__data_VC_MAX_GAP_SECONDS());
    let mut accum = _as_float(__get(&user, "vc_accum_sec"), 0.0) + delta;
    user["vc_last_tick"] = serde_json::to_value(&(now)).unwrap();
    let mut granted = false;
    while accum >= crate::core::general::common::__data_VC_EXP_INTERVAL() {
        accum -= crate::core::general::common::__data_VC_EXP_INTERVAL();
        user["vc_exp"] =
            serde_json::to_value(&(_as_int(__get(&user, "vc_exp"), 0) + VC_EXP_PER_GRANT)).unwrap();
        granted = true;
    }
    user["vc_accum_sec"] = serde_json::to_value(&(accum)).unwrap();
    granted
}

// UNIMPLEMENTED: function `_iter_voice_user_ids` has unannotated parameter(s): guild (core/general/exp/exp.py:264:0)

// UNIMPLEMENTED: function `_iter_voice_user_channels` has unannotated parameter(s): guild (core/general/exp/exp.py:278:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _REPO_ROOT = _repo_root();
        let mut EXP_FILE = std::path::PathBuf::from({
            let __v = (std::env::var(&"EXP_DATA_PATH").ok()).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                _REPO_ROOT.join("data").join("exp.json")
            }
        });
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
