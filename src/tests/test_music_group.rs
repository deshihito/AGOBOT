//! /music グループ（PR-B）のテスト。Discord・Supabase には接続しない。
//!
//! 現行構造（メソッド＋パネル方式）への対応メモ:
//! - 旧 /music グループ（app_commands.Group）は廃止され、入口は /vc パネル
//!   （VoiceHub.dispatch_voice_action）と音楽パネル／モーダルに移った。
//!   そのため「サブコマンドが実装関数を正しい引数で呼ぶ」検証は、現行の
//!   振り分け層（dispatch_voice_action・MusicSearchModal・PlaylistNameModal・
//!   PlaylistLibraryView）が各 _xxx_impl を正しい引数で呼ぶことで確認する。
//! - 一時停止・スキップ・ループ・シャッフル・停止は、現行では音楽パネルの
//!   ボタンが状態を直接操作し、impl への引数変換層が存在しない。変換層の
//!   検証は意味を失ったため削除し、停止の実挙動は PlayAutoJoinTest で、
//!   立体音響の値設定は _spatial_impl の実挙動で確認する。
//! - _play_impl / _seek_impl / _eq_impl / _volume_impl / _speed_impl は
//!   現行の振り分け層からは呼ばれない（impl 自体の挙動は _play_impl の
//!   自動参加テストで確認する）。
//!
//! - 削除した旧コマンド（/play・!panel・/spotify_* など）が登録されていないこと
//! - プレイリストの scope（自分 / サーバー）が別々の保存先を使うこと
//! - 再生が VC に自動で参加し、別の機能が使用中なら断ること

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

// UNIMPLEMENTED: import `inspect` has no Rust mapping (tests/test_music_group.py:22:0)

// import json (mapped)

// import os (mapped)

// import sys (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_music_group.py:27:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_music_group.py:29:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_music_group.py:38:0)

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (tests/test_music_group.py:41:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): embed_text (tests/test_music_group.py:42:0)

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.vc.common` has unresolved symbol(s): VOICE_ACTIONS_BY_GENRE (tests/test_music_group.py:44:0)

// project import `core.vc.music` resolved via crate::

pub use crate::tests::test_all_commands::FakeDBAPI;

// UNIMPLEMENTED: project import `tests.test_voice_session` has unresolved symbol(s): make_bot, make_world (tests/test_music_group.py:47:0)

// UNIMPLEMENTED: function `_view_text` has unannotated parameter(s): view (tests/test_music_group.py:50:0)

// UNIMPLEMENTED: function `sent_text` has unannotated parameter(s): content, kwargs (tests/test_music_group.py:66:0)

// UNIMPLEMENTED: class FakeResponse: field `interaction` has no usable type annotation (from the __init__ parameter) (tests/test_music_group.py:80:0)

// UNIMPLEMENTED: class FakeInteraction: field `sent` has no usable type annotation (from the __init__ parameter) (tests/test_music_group.py:100:0)

// UNIMPLEMENTED: class FakeCtx: field `sent` has no usable type annotation (from the __init__ parameter) (tests/test_music_group.py:120:0)

// UNIMPLEMENTED: function `choice` has unannotated parameter(s): value (tests/test_music_group.py:138:0)

// UNIMPLEMENTED: class Base: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_music_group.py:142:0)

// UNIMPLEMENTED: class SubcommandImplementationTest: inheritance from Base is not supported in v1 (tests/test_music_group.py:169:0)

pub const REMOVED_SLASH: &[&str] = &[
    "join",
    "leave",
    "play",
    "pause",
    "skip",
    "seek",
    "loop",
    "shuffle",
    "queue",
    "playlist",
    "eq",
    "spatial",
    "speak",
    "spotify_link",
    "spotify_unlink",
    "spotify_playlists",
];

pub const REMOVED_PREFIX: &[&str] = &[
    "panel",
    "search",
    "list",
    "plist",
    "save_current",
    "plsave",
    "pllist",
    "plplay",
    "volume",
    "speed",
    "stop_all",
    "rval",
    "rres",
];

// UNIMPLEMENTED: class LegacyRemovedTest: inheritance from Base is not supported in v1 (tests/test_music_group.py:271:0)

// UNIMPLEMENTED: class PlaylistScopeTest: inheritance from Base is not supported in v1 (tests/test_music_group.py:290:0)

// UNIMPLEMENTED: class PlayAutoJoinTest: inheritance from Base is not supported in v1 (tests/test_music_group.py:391:0)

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
