//! 即抜けRTA改善のテスト（2026-11-08／設定パネル統合 2026-11-13）。Discord には接続しない。
//!
//! - 記録時の embed 通知（名前・記録・順位、プレーン名、システムチャンネル宛）
//! - 状態確認から VC自動参加 の項目が消えていること
//! - ボードの最速/最遅切替（build_board / SokunukeBoardView）
//! - 設定パネル（オン/オフ統合・送信先チャンネル選択）と送信先の解決

use std::collections::HashMap;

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
#[derive(Clone, Debug, PartialEq)]
struct __XlateNamespace {
    attrs: Vec<(String, serde_json::Value)>,
}
impl __XlateNamespace {
    fn new(attrs: Vec<(String, serde_json::Value)>) -> Self {
        Self { attrs }
    }
    fn get_attr(&self, name: &str) -> serde_json::Value {
        match self.attrs.iter().find(|(k, _)| k == name) {
            Some((_, v)) => v.clone(),
            None => __xlate_raise(
                "AttributeError",
                format!("'types.SimpleNamespace' object has no attribute '{}'", name),
            ),
        }
    }
    fn set_attr(&mut self, name: &str, value: serde_json::Value) {
        if let Some(e) = self.attrs.iter_mut().find(|(k, _)| k == name) {
            e.1 = value;
        } else {
            self.attrs.push((name.to_string(), value));
        }
    }
    fn py_repr(&self) -> String {
        fn val_repr(v: &serde_json::Value) -> String {
            match v {
                serde_json::Value::Null => "None".to_string(),
                serde_json::Value::Bool(b) => {
                    if *b {
                        "True".to_string()
                    } else {
                        "False".to_string()
                    }
                }
                serde_json::Value::String(s) => format!("'{}'", s),
                serde_json::Value::Array(a) => format!(
                    "[{}]",
                    a.iter().map(val_repr).collect::<Vec<_>>().join(", ")
                ),
                serde_json::Value::Object(o) => format!(
                    "{{{}}}",
                    o.iter()
                        .map(|(k, v)| format!("'{}': {}", k, val_repr(v)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                other => other.to_string(),
            }
        }
        let parts: Vec<String> = self
            .attrs
            .iter()
            .map(|(k, v)| format!("{}={}", k, val_repr(v)))
            .collect();
        format!("namespace({})", parts.join(", "))
    }
}
impl std::fmt::Display for __XlateNamespace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.py_repr())
    }
}

// import os (mapped)

// import sys (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_sokunuke_rta_improvements.py:13:0)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_sokunuke_rta_improvements.py:16:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_sokunuke_rta_improvements.py:25:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_sokunuke_rta_improvements.py:26:0)

// project import `core.game.sokunuke_rta` resolved via crate::

// UNIMPLEMENTED: project import `core.game.sokunuke_rta.cog` has unresolved symbol(s): SokuNukeRta, SokunukeBoardView, SokunukeNotifyChannelSelect, SokunukeSettingsView, _global_worst_records, _rank_of, _resolve_notify_channel (tests/test_sokunuke_rta_improvements.py:29:0)

// UNIMPLEMENTED: class FakeStore: field `_by_guild` has no usable type annotation (from the __init__ parameter) (tests/test_sokunuke_rta_improvements.py:38:0)

// UNIMPLEMENTED: function `use_store` has unannotated parameter(s): case, store (tests/test_sokunuke_rta_improvements.py:65:0)

// UNIMPLEMENTED: class RankHelpersTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sokunuke_rta_improvements.py:72:0)

// UNIMPLEMENTED: class AnnounceRecordTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sokunuke_rta_improvements.py:114:0)

// UNIMPLEMENTED: class StatusPanelTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sokunuke_rta_improvements.py:170:0)

// UNIMPLEMENTED: class SlowestBoardTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sokunuke_rta_improvements.py:185:0)

// UNIMPLEMENTED: class BoardViewTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sokunuke_rta_improvements.py:231:0)

// UNIMPLEMENTED: class SokunukeBoardDispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sokunuke_rta_improvements.py:273:0)

// UNIMPLEMENTED: class ResolveNotifyChannelTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sokunuke_rta_improvements.py:315:0)

// UNIMPLEMENTED: class AnnounceChannelTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sokunuke_rta_improvements.py:356:0)

pub fn fake_panel_interaction() -> __XlateNamespace {
    __XlateNamespace::new(vec![
        ("guild_id".to_string(), serde_json::json!(1)),
        (
            "user".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![
                ("id".to_string(), serde_json::json!(7)),
                (
                    "guild_permissions".to_string(),
                    serde_json::json!(__XlateNamespace::new(vec![
                        ("administrator".to_string(), serde_json::json!(false)),
                        ("manage_guild".to_string(), serde_json::json!(true))
                    ]))
                )
            ])),
        ),
        (
            "response".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![
                ("is_done".to_string(), serde_json::json!(|| true)),
                ("defer".to_string(), serde_json::json!(AsyncMock())),
                ("send_message".to_string(), serde_json::json!(AsyncMock()))
            ])),
        ),
        (
            "edit_original_response".to_string(),
            serde_json::json!(AsyncMock()),
        ),
    ])
}

// UNIMPLEMENTED: class SettingsPanelTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sokunuke_rta_improvements.py:402:0)

// UNIMPLEMENTED: class VoiceAutoJoinTimeoutTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sokunuke_rta_improvements.py:505:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            1 as i64,
        );
        if !Vec::<String>::new().contains(&ROOT.to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = ROOT.to_string_lossy().into_owned();
            };
        }
        for (_name, _value) in HashMap::from([
            ("BOT_API_BASE_URL".to_string(), "http://127.0.0.1:8787"),
            ("BOT_API_KEY".to_string(), "dummy-key"),
        ])
        .as_object()
        .unwrap()
        .iter()
        {
            {
                let __k = _name.to_string();
                let __d = _value.to_string();
                match std::env::var(&__k) {
                    Ok(__v) => __v,
                    Err(_) => {
                        std::env::set_var(&__k, &__d);
                        __d
                    }
                }
            };
        }
        let mut SECTION = crate::core::game::sokunuke_rta::cog::SECTION;
        unittest.main();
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
