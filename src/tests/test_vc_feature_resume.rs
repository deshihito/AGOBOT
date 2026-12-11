//! VC 各機能（録音・カラオケ・文字起こし・ボイスチェンジャー）の再起動後自動再開のテスト。
//!
//! Discord には接続しない。
//!
//! - core/vc/vc_feature_restore.py: 再開用エントリの保存・読み出し・掃除
//! - 各 cog の restore_after_restart: 保存→復旧で再開に必要な情報が揃うこと、
//!   人がいない／チャンネルが消えた場合は再開せず掃除されること、
//!   壊れたスナップショットでも起動が止まらないこと
//!
//! 再開は「同設定の新規セッション」が上限で、録音データ・歌唱履歴などの
//! セッション途中データは復元されない（各 cog の docstring 参照）。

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

// import asyncio (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_vc_feature_resume.py:19:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_vc_feature_resume.py:21:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_vc_feature_resume.py:30:0)

// project import `core.general.ai` resolved via crate::

// project import `core.vc` resolved via crate::

// project import `core.vc.karaoke` resolved via crate::

// project import `core.vc.rec` resolved via crate::

// project import `core.vc.transcription` resolved via crate::

// project import `core.vc.voicechanger` resolved via crate::

// UNIMPLEMENTED: class FakeMember: field `guild_permissions` has no usable type annotation (from the __init__ parameter) (tests/test_vc_feature_resume.py:41:0)

// UNIMPLEMENTED: class FakeTextChannel: field `sent` has no usable type annotation (from the __init__ parameter) (tests/test_vc_feature_resume.py:49:0)

// UNIMPLEMENTED: class FakeVC: field `listening_sink` has no usable type annotation (from the __init__ parameter) (tests/test_vc_feature_resume.py:69:0)

// UNIMPLEMENTED: class FakeVoiceChannel: field `members` has no usable type annotation (from the __init__ parameter) (tests/test_vc_feature_resume.py:103:0)

// UNIMPLEMENTED: class FakeGuild: field `voice_client` has no usable type annotation (from the __init__ parameter) (tests/test_vc_feature_resume.py:116:0)

// UNIMPLEMENTED: function `make_bot` has unannotated parameter(s): guilds, channels (tests/test_vc_feature_resume.py:130:0)

// UNIMPLEMENTED: class StoreTestCase: inheritance from unittest.TestCase is not supported in v1 (tests/test_vc_feature_resume.py:140:0)

// UNIMPLEMENTED: function `make_world` has unannotated parameter(s): humans (tests/test_vc_feature_resume.py:151:0)

// UNIMPLEMENTED: function `entry` has unannotated parameter(s): settings, voice_channel_id, text_channel_id, user_id (tests/test_vc_feature_resume.py:164:0)

// UNIMPLEMENTED: class FeatureStoreTest: inheritance from StoreTestCase is not supported in v1 (tests/test_vc_feature_resume.py:175:0)

// UNIMPLEMENTED: class RecordResumeTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_feature_resume.py:208:0)

// UNIMPLEMENTED: function `_kwargs_text` has unannotated parameter(s): kwargs (tests/test_vc_feature_resume.py:293:0)

// UNIMPLEMENTED: class KaraokeResumeTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_feature_resume.py:309:0)

// UNIMPLEMENTED: class TranscriptionResumeTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_feature_resume.py:362:0)

// UNIMPLEMENTED: class ChangerResumeTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_feature_resume.py:425:0)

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
