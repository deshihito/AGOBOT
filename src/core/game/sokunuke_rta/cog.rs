//! 即抜けRTAと、開始時のVC自動参加。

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

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import datetime (mapped)

// import io (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/sokunuke_rta/cog.py:9:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/sokunuke_rta/cog.py:10:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/sokunuke_rta/cog.py:11:0)

// project import `core` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;

// project import `core.support` resolved via crate::

pub use crate::core::support::messages::MANAGE_GUILD_REQUIRED;

// UNIMPLEMENTED: project import `core.support.auto_defer` has unresolved symbol(s): defer_if_not_done (core/game/sokunuke_rta/cog.py:17:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2, edit_panel_v2 (core/game/sokunuke_rta/cog.py:18:0)

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): resolve_display_names (core/game/sokunuke_rta/cog.py:19:0)

pub use crate::core::leaderboard_image::BoardRow;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): fetch_avatar_bytes, render_leaderboard_png (core/game/sokunuke_rta/cog.py:20:0)

pub const SOKUNUKE_BOARD_FILENAME: &str = "sokunuke_leaderboard.png";

pub const SOKUNUKE_ACCENT: (i64, i64, i64) = (234, 88, 12);

pub const SECTION: &str = "sokunuke_rta";

// UNIMPLEMENTED: function `_settings` has unannotated parameter(s): store (core/game/sokunuke_rta/cog.py:32:0)

// UNIMPLEMENTED: function `_enabled` has unannotated parameter(s): settings (core/game/sokunuke_rta/cog.py:37:0)

// UNIMPLEMENTED: function `_notify_channel_id` has unannotated parameter(s): settings (core/game/sokunuke_rta/cog.py:42:0)

// UNIMPLEMENTED: function `_resolve_notify_channel` has unannotated parameter(s): guild, settings (core/game/sokunuke_rta/cog.py:50:0)

pub fn _duration(seconds: f64) -> String {
    let mut total = std::cmp::max(0, (seconds as i64));
    format!(
        "{}時間{}分{}秒",
        __floordiv(total, 3600),
        __floordiv(__pymod(total, 3600), 60),
        __pymod(total, 60)
    )
}

// UNIMPLEMENTED: function `_global_best_records` has unannotated parameter(s): all_settings (core/game/sokunuke_rta/cog.py:81:0)

// UNIMPLEMENTED: function `_global_worst_records` has unannotated parameter(s): all_settings (core/game/sokunuke_rta/cog.py:108:0)

// UNIMPLEMENTED: function `_elapsed_or_none` has unannotated parameter(s): row (core/game/sokunuke_rta/cog.py:135:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/sokunuke_rta/cog.py:144:0)

// UNIMPLEMENTED: function `_human_voice_states` has unannotated parameter(s): guild (core/game/sokunuke_rta/cog.py:157:0)

// UNIMPLEMENTED: class SokuNukeRta: inheritance from commands.Cog is not supported in v1 (core/game/sokunuke_rta/cog.py:178:0)

// UNIMPLEMENTED: class SokunukeNotifyChannelSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (core/game/sokunuke_rta/cog.py:405:0)

// UNIMPLEMENTED: class SokunukeSettingsView: inheritance from discord.ui.View is not supported in v1 (core/game/sokunuke_rta/cog.py:427:0)

// UNIMPLEMENTED: class SokunukeBoardView: inheritance from discord.ui.View is not supported in v1 (core/game/sokunuke_rta/cog.py:543:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/sokunuke_rta/cog.py:625:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.game.sokunuke_rta.cog");
        let mut LIMIT = timedelta();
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
