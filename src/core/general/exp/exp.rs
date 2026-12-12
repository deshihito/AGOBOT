//! EXP・レベルの計算と永続化。元 cogs/general.py から分割。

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

pub fn exp_for_next(level: i64, base: i64, ratio: f64) -> i64 {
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
    let mut remaining = std::cmp::max(0, (total_exp as i64));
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

// UNIMPLEMENTED: function `_user_general_level` has unannotated parameter(s): user (core/general/exp/exp.py:34:0)

// UNIMPLEMENTED: function `_as_float` has unannotated parameter(s): value (core/general/exp/exp.py:42:0)

// UNIMPLEMENTED: function `_as_int` has unannotated parameter(s): value (core/general/exp/exp.py:50:0)

pub fn _repo_root() -> PathBuf {
    _shared_repo_root()
}

pub fn __data__EXP_STRAY_FILE() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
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

pub fn __global__EXP_LOCK() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

// UNIMPLEMENTED: function _exp_lock: return type annotation has no Rust equivalent in v1 (core/general/exp/exp.py:83:0)

// UNIMPLEMENTED: return type of `_store_fetch` cannot be determined uniquely from its return statements (core/general/exp/exp.py:91:0)

// UNIMPLEMENTED: function _read_exp_file: return type annotation has no Rust equivalent in v1 (core/general/exp/exp.py:129:0)

pub fn _write_exp_file(payload: String) {
    {
        match std::fs::create_dir_all(
            &EXP_FILE
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf(),
        ) {
            Ok(()) => (),
            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => (),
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

// UNIMPLEMENTED: function _exp_root: return type annotation has no Rust equivalent in v1 (core/general/exp/exp.py:155:0)

// UNIMPLEMENTED: function _exp_load: return type annotation has no Rust equivalent in v1 (core/general/exp/exp.py:182:0)

pub async fn _exp_save() -> bool {
    let mut data = _exp_root();
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/exp/exp.py:188:4)
}

// UNIMPLEMENTED: function `_merge_exp` has unannotated parameter(s): dst, src (core/general/exp/exp.py:201:0)

// UNIMPLEMENTED: function `_exp_ensure` has unannotated parameter(s): data (core/general/exp/exp.py:222:0)

// UNIMPLEMENTED: function `_grant_chat_exp` has unannotated parameter(s): user (core/general/exp/exp.py:237:0)

// UNIMPLEMENTED: function `_grant_vc_exp` has unannotated parameter(s): user (core/general/exp/exp.py:247:0)

// UNIMPLEMENTED: function `_iter_voice_user_ids` has unannotated parameter(s): guild (core/general/exp/exp.py:264:0)

// UNIMPLEMENTED: function `_iter_voice_user_channels` has unannotated parameter(s): guild (core/general/exp/exp.py:278:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _REPO_ROOT = _repo_root();
        let mut EXP_FILE = std::path::PathBuf::from({
            let __v = (std::env::var(&"EXP_DATA_PATH").ok()).clone();
            if __v.is_some() {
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
