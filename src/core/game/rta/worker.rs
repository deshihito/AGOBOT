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

// import asyncio (mapped)

// import logging (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `socket` has no Rust mapping (core/game/rta/worker.py:4:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/game/rta/worker.py:5:0)

// import time (mapped)

// import collections (mapped)

// UNIMPLEMENTED: import `concurrent.futures` has no Rust mapping (core/game/rta/worker.py:8:0)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `statistics` has no Rust mapping (core/game/rta/worker.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/worker.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/worker.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/rta/worker.py:14:0)

pub use crate::core::support::api_client::is_connection_error;

// UNIMPLEMENTED: project import `core.support.api_retry` has unresolved symbol(s): run_with_retry (core/game/rta/worker.py:16:0)

// UNIMPLEMENTED: project import `core.game.rta.common` has unresolved symbol(s): * (core/game/rta/worker.py:18:0)

// UNIMPLEMENTED: project import `core.game.rta.clock` has unresolved symbol(s): _query_ntp_offset (core/game/rta/worker.py:19:0)

pub use crate::core::game::rta::common::NTP_REFRESH_SECONDS;
pub use crate::core::game::rta::common::RECONCILE_SECONDS;
// UNIMPLEMENTED: project import `core.game.rta.common` has unresolved symbol(s): COOLDOWN, STALE_SECONDS (core/game/rta/worker.py:20:0)

// UNIMPLEMENTED: project import `core.game.rta.helpers` has unresolved symbol(s): _parse_dt, _snowflake_datetime (core/game/rta/worker.py:21:0)

pub use crate::core::game::rta::types::_Reminder;

pub struct WorkerMixin {}
impl WorkerMixin {
    // UNIMPLEMENTED: decorator `@tasks.loop(seconds=RECONCILE_SECONDS)` is unsupported by default (core/game/rta/worker.py:29:4)
    pub async fn reminder_worker(&self) {
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/game/rta/worker.py:30:8)
    }
    // UNIMPLEMENTED: decorator `@reminder_worker.before_loop` is unsupported by default (core/game/rta/worker.py:46:4)
    pub async fn before_reminder_worker(&self) {
        (self.bot.wait_until_ready()).await;
    }
    pub async fn _reconcile(&self) {
        if self._unmarked {
            (self._mark_sent(self._unmarked.into_iter().collect::<Vec<_>>())).await;
        }
        if self.db.is_none() {
            return;
        }
        let mut now_ts = self.clock.now();
        let mut cutoff = datetime.fromtimestamp(now_ts - STALE_SECONDS).isoformat();
        (self._call(|| {
            self.db
                .table("bump_rta_reminders")
                .update(serde_json::json!({ "sent_at": discord.utils.utcnow().isoformat() }))
                .is_("sent_at", "null")
                .lt("due_at", cutoff)
                .execute()
        }))
        .await;
        let mut rows = (self._call(|| {
            self.db
                .table("bump_rta_reminders")
                .select("message_id,guild_id,channel_id,user_id,event_type,due_at")
                .is_("sent_at", "null")
                .order("due_at")
                .limit(500)
                .execute()
        }))
        .await;
        let (mut candidates, mut expire) = (vec![], vec![]);
        for row in rows.data || !vec![].is_empty().into_iter() {
            let mut mid = format!("{}", row["message_id"]);
            if self._done.contains(&mid) {
                continue;
            }
            // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/game/rta/worker.py:70:12)
            if now_ts - rem.due_ts > STALE_SECONDS {
                expire.push(mid);
                continue;
            }
            candidates.push(rem);
        }
        let mut newest = serde_json::json!({});
        for rem in candidates {
            let mut key = (rem.guild_id, rem.kind);
            if !newest.get(&key).is_some()
                || rem.due_ts
                    > newest
                        .get(key as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone()
                        .due_ts
            {
                newest[key] = serde_json::json!(rem);
            }
        }
        for rem in candidates {
            if newest
                .get((rem.guild_id, rem.kind) as usize)
                .unwrap_or_else(|| {
                    __xlate_raise("IndexError", "list index out of range".to_string())
                })
                .clone()
                == rem
            {
                self._register(rem);
            } else {
                self._cancel(rem.message_id);
                expire.push(rem.message_id);
            }
        }
        for mid in expire {
            self._done.add(mid);
        }
        if expire {
            (self._mark_sent(expire)).await;
        }
    }
    pub async fn _sync_ntp_if_due(&self) {
        let mut m = __xlate_monotonic();
        if m < self._next_ntp || (self._ntp_task.is_some() && !(self._ntp_task.done())) {
            return;
        }
        self._next_ntp = m + NTP_REFRESH_SECONDS;
        self._ntp_task = todo!("UNIMPLEMENTED: `asyncio.create_task()` requires an async runtime (tokio/async-std) and is unsupported");
    }
    pub async fn _refresh_ntp(&self) {
        let mut r#loop = todo!("UNIMPLEMENTED: `asyncio.get_running_loop()` requires an async runtime (tokio/async-std) and is unsupported");
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/game/rta/worker.py:113:8)
    }
    pub fn _log_clock_if_due(&self) {
        let mut m = __xlate_monotonic();
        if m < self._next_clock_log {
            return;
        }
        self._next_clock_log = m + 300.0;
        let mut snap = self.clock.snapshot();
        // UNIMPLEMENTED: function `fmt` has unannotated parameter(s): value (core/game/rta/worker.py:133:8)
        logger.info("Clock: source=%s local-minus-Discord=%s local-minus-NTP=%s gateway_samples=%s send_lead=%.3fs", snap["source"], fmt(snap["local_minus_discord"]), fmt(snap["ntp_local_minus_true"]), snap["samples"], self._send_lead());
        if snap["local_minus_discord"].is_some() && (snap["local_minus_discord"]).abs() > 1.0 {
            logger.warning("The host clock is off by %+.3fs relative to Discord. Reminders are unaffected (they use Discord's clock) but fix the host's time sync.", snap["local_minus_discord"]);
        }
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new(&format!("{}", "cogs.disboard_rta"));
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
