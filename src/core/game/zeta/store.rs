use std::path::PathBuf;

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
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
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
        if lvl >= self.eff_level() {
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
}

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/zeta/store.py:1:0)

// import asyncio (mapped)

// import json (mapped)

// import logging (mapped)

// import time (mapped)

// import uuid (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/zeta/store.py:8:0)

// typing import (Dict, List, Optional) (erased)

// import re (mapped)

// import os (mapped)

// project import `core.support` resolved via crate::

// project import `core.general.ai` resolved via crate::

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2, edit_panel_v2 (core/game/zeta/store.py:14:0)

// UNIMPLEMENTED: project import `core.game.zeta.common` has unresolved symbol(s): * (core/game/zeta/store.py:16:0)

pub use crate::core::game::zeta::common::BotPersona;
pub use crate::core::game::zeta::common::DEFAULT_ICON_URL;
pub use crate::core::game::zeta::common::MAX_CUSTOM_PER_USER;
// UNIMPLEMENTED: project import `core.game.zeta.common` has unresolved symbol(s): CUSTOM_FILE, STRAY_CUSTOM_FILE (core/game/zeta/store.py:17:0)

pub struct CustomSituationStore {
    pub path: PathBuf,
}
impl CustomSituationStore {
    pub fn new(path: &PathBuf) -> Self {
        // UNIMPLEMENTED: annotated assignment target is unsupported (core/game/zeta/store.py:27:8)
        // UNIMPLEMENTED: annotated assignment target is unsupported (core/game/zeta/store.py:28:8)
        Self { path }
    }
    // UNIMPLEMENTED: function _get_lock: return type annotation has no Rust equivalent in v1 (core/game/zeta/store.py:30:4)
    // UNIMPLEMENTED: function _root: return type annotation has no Rust equivalent in v1 (core/game/zeta/store.py:35:4)
    // UNIMPLEMENTED: function _load: return type annotation has no Rust equivalent in v1 (core/game/zeta/store.py:40:4)
    pub fn _write(&self, payload: String) {
        {
            match std::fs::create_dir_all(
                &self
                    .path
                    .parent()
                    .unwrap_or(std::path::Path::new(""))
                    .to_path_buf(),
            ) {
                Ok(()) => (),
                Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        let mut tmp = self.path.with_file_name(&format!(
            "{}{}",
            self.path
                .file_name()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            ".tmp"
        ));
        // UNIMPLEMENTED: `with` context manager is unsupported (core/game/zeta/store.py:71:8)
        os.replace(tmp, self.path);
    }
    pub async fn _save(&self) -> bool {
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/game/zeta/store.py:78:8)
        unreachable!();
    }
    // UNIMPLEMENTED: function list: return type annotation has no Rust equivalent in v1 (core/game/zeta/store.py:86:4)
    // UNIMPLEMENTED: function get: return type annotation has no Rust equivalent in v1 (core/game/zeta/store.py:90:4)
    // UNIMPLEMENTED: function `to_persona` has unannotated parameter(s): entry (core/game/zeta/store.py:93:4)
    // UNIMPLEMENTED: function `_mutate` has unannotated parameter(s): fn (core/game/zeta/store.py:102:4)
    // UNIMPLEMENTED: function `add` has unannotated parameter(s): fields (core/game/zeta/store.py:117:4)
    // UNIMPLEMENTED: function `update` has unannotated parameter(s): fields (core/game/zeta/store.py:126:4)
    // UNIMPLEMENTED: return type of `delete` cannot be determined uniquely from its return statements (core/game/zeta/store.py:135:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new(&format!("{}", "cogs.zetamodoki"));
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
