//! Safely reconcile a local bot_kv.json snapshot with the local botdb.
//!
//! Default mode is read-only. Normal JSON entries are inserted only when their
//! (namespace, key) is absent in PostgreSQL. The durable __pending__ journal is
//! then applied last: pending values overwrite their key and pending deletes remove
//! it, matching KVStore's latest intended local state. Values are never printed.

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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `argparse` has no Rust mapping (tools/import_bot_kv_json.py:11:0)

// import json (mapped)

// import os (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `psycopg` has no Rust mapping (tools/import_bot_kv_json.py:17:0)

// UNIMPLEMENTED: import `psycopg.conninfo` has no Rust mapping (tools/import_bot_kv_json.py:18:0)

// UNIMPLEMENTED: import `psycopg.types.json` has no Rust mapping (tools/import_bot_kv_json.py:19:0)

pub const INSERT_MISSING: &str = "INSERT INTO public.bot_kv (namespace, key, value, updated_at) VALUES (%s, %s, %s, now()) ON CONFLICT (namespace, key) DO NOTHING";

pub const UPSERT_PENDING: &str = "INSERT INTO public.bot_kv (namespace, key, value, updated_at) VALUES (%s, %s, %s, now()) ON CONFLICT (namespace, key) DO UPDATE SET value = EXCLUDED.value, updated_at = EXCLUDED.updated_at";

// UNIMPLEMENTED: function read_snapshot: return type annotation has no Rust equivalent in v1 (tools/import_bot_kv_json.py:35:0)

pub fn local_dsn() -> String {
    let mut dsn = {
        let __d = "".to_string();
        std::env::var(&"DATABASE_URL").unwrap_or(__d)
    }
    .trim()
    .to_string();
    if !(!(dsn).is_empty()) {
        // UNIMPLEMENTED: import `dotenv` has no Rust mapping (tools/import_bot_kv_json.py:73:8)
        let mut env_file = std::path::PathBuf::from({
            let __d = "/etc/bot-postgres-api.env".to_string();
            std::env::var(&"BOT_API_ENV_FILE").unwrap_or(__d)
        });
        dsn = format!(
            "{}",
            dotenv_values(env_file).get("DATABASE_URL") || !("").is_empty()
        )
        .trim()
        .to_string();
    }
    if !(!(dsn).is_empty()) {
        __xlate_raise("SystemExit", format!("{}", "Set DATABASE_URL to the local PostgreSQL botdb connection; the value is never printed"));
    }
    let mut info = conninfo_to_dict(dsn);
    let mut database = info.get("dbname") || info.get("database");
    let mut host = info.get("host", "");
    if database != "botdb"
        || !std::collections::HashSet::from([
            "127.0.0.1".to_string(),
            "localhost".to_string(),
            "::1".to_string(),
        ])
        .contains(&host)
    {
        __xlate_raise(
            "SystemExit",
            format!(
                "{}",
                "Refusing non-local target: DATABASE_URL must point to botdb on localhost"
            ),
        );
    }
    dsn
}

pub fn reconcile(path: &PathBuf, apply: bool) {
    let (mut normal, mut pending) = read_snapshot(path);
    let mut dsn = local_dsn();
    let mut missing = 0;
    let mut divergent = 0;
    let mut inserted = 0;
    let mut overwritten = 0;
    let mut deleted = 0;
    // UNIMPLEMENTED: `with` context manager is unsupported (tools/import_bot_kv_json.py:95:4)
    let mut mode = if apply {
        "APPLIED"
    } else {
        "DRY RUN (no database changes)"
    };
    println!(
        "{}: local entries={}, missing from DB={}, differing existing values={}",
        mode,
        ((normal).len() as i64),
        missing,
        divergent
    );
    println!(
        "Pending journal: value upserts={}, deletes={}",
        pending_values, pending_deletes
    );
    if apply {
        println!("Changed rows: inserted missing={}, pending values upserted={}, pending deletes applied={}", inserted, overwritten, deleted);
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut parser = argparse.ArgumentParser();
        parser.add_argument("--file");
        parser.add_argument("--apply");
        let mut args = parser.parse_args();
        reconcile(args.file, args.apply);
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
