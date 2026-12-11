//! 機能数再編（support 55→81）の dispatch・preset・互換の固定テスト。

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_support_split_dispatch.py:4:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_support_split_dispatch.py:5:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_support_split_dispatch.py:7:0)

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, SUPPORT_GENRES, SupportCog (tests/test_support_split_dispatch.py:13:0)

// UNIMPLEMENTED: return type of `make_interaction` cannot be determined uniquely from its return statements (tests/test_support_split_dispatch.py:30:0)

// UNIMPLEMENTED: function `make_cog` has unannotated parameter(s): cogs (tests/test_support_split_dispatch.py:46:0)

// UNIMPLEMENTED: class RegistryShapeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_split_dispatch.py:51:0)

// UNIMPLEMENTED: class DispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support_split_dispatch.py:81:0)

// UNIMPLEMENTED: class PresetUnitTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_split_dispatch.py:200:0)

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
        if !sys.path.contains(&ROOT.to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = ROOT.to_string_lossy().into_owned();
            };
        }
        let mut NEW_VALUES = std::collections::HashSet::from([
            "bumprta_bump".to_string(),
            "bumprta_up".to_string(),
            "bumprta_vote".to_string(),
            "bumprta_takasumi".to_string(),
            "bumprta_dicoall".to_string(),
            "bumprta_dcafe".to_string(),
            "bumprta_sharkbot".to_string(),
            "bumprta_settings".to_string(),
            "sns_youtube".to_string(),
            "sns_x".to_string(),
            "sns_github".to_string(),
            "sns_rss".to_string(),
            "sns_youtube_live".to_string(),
            "bot_fixer_bots".to_string(),
            "bot_fixer_rates".to_string(),
            "muted_settings".to_string(),
            "ticket_types".to_string(),
            "ticket_transcript".to_string(),
            "ticket_assign".to_string(),
            "auth_questions".to_string(),
            "assist_reminder".to_string(),
            "assist_goodbye".to_string(),
            "globalchat_mod".to_string(),
            "tempvoice_panel".to_string(),
            "assist_embed_templates".to_string(),
            "assist_warning_escalation".to_string(),
            "assist_application_review".to_string(),
            "assist_events_link".to_string(),
            "levelup_card_theme".to_string(),
            "binjou_custom".to_string(),
            "quest_manual".to_string(),
            "news_notify".to_string(),
            "sokunuke_settings".to_string(),
            "worldbox_link".to_string(),
            "commentgacha".to_string(),
        ]);
        let mut REMOVED_VALUES = std::collections::HashSet::from([
            "bumprta_status".to_string(),
            "bumprta_on".to_string(),
            "bumprta_off".to_string(),
            "bumprta_role".to_string(),
            "sns_notify".to_string(),
            "sokunuke_status".to_string(),
            "sokunuke_on".to_string(),
            "sokunuke_off".to_string(),
            "sokunuke_vc_on".to_string(),
            "sokunuke_vc_off".to_string(),
        ]);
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
