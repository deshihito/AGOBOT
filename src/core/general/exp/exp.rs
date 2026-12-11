//! EXP・レベルの計算と永続化。元 cogs/general.py から分割。

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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
        std::panic::set_hook(Box::new(move |info| {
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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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

// from __future__ import annotations (compile-time only)

pub use crate::core::paths::repo_root as _shared_repo_root;

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/general/exp/exp.py:7:0)

pub fn exp_for_next(level: i64, base: i64, ratio: f64) -> i64 {
    if level < 1 {
        level = 1;
    }
    std::cmp::max(
        1,
        round((base as f64) * __pypow_f64(ratio, (level - 1 as f64))),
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

pub fn _repo_root() -> Path {
    _shared_repo_root()
}

// UNIMPLEMENTED: function _exp_lock: return type annotation has no Rust equivalent in v1 (core/general/exp/exp.py:83:0)

// UNIMPLEMENTED: function `_store_fetch` has unannotated parameter(s): store (core/general/exp/exp.py:91:0)

// UNIMPLEMENTED: function _read_exp_file: return type annotation has no Rust equivalent in v1 (core/general/exp/exp.py:129:0)

pub fn _write_exp_file(payload: String) {
    EXP_FILE.parent.mkdir();
    let mut tmp = EXP_FILE.with_name(EXP_FILE.name + ".tmp");
    // UNIMPLEMENTED: `with` context manager is unsupported (core/general/exp/exp.py:148:4)
    os.replace(tmp, EXP_FILE);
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
                __v
            } else {
                __truediv(
                    (__truediv((_REPO_ROOT as f64), ("data" as f64)) as f64),
                    ("exp.json" as f64),
                )
            }
        });
        let mut _EXP_STRAY_FILE = __truediv(
            (__truediv(
                (std::env::current_exe().unwrap().parents[2 as usize] as f64),
                ("data" as f64),
            ) as f64),
            ("exp.json" as f64),
        );
        // UNIMPLEMENTED: annotated assignment `_EXP_DATA` has an unsupported type annotation (core/general/exp/exp.py:79:0)
        // UNIMPLEMENTED: annotated assignment `_EXP_LOCK` has an unsupported type annotation (core/general/exp/exp.py:80:0)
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
