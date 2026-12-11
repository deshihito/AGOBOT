//! 表示モダン化 §4.2-7: 音楽パネルのネイティブ V2 化（Section＋Thumbnail）。
//!
//! サムネイルURLがある場合だけ Section＋Thumbnail＋Separator 構成になり、
//! 操作部品（ActionRow 群）は従来と同数・同種が保たれること。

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

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_music_panel_v2.py:7:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_music_panel_v2.py:8:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_music_panel_v2.py:10:0)

// project import `core.vc.music` resolved via crate::

// project import `core.vc.music` resolved via crate::

// project import `core.vc.music` resolved via crate::

pub use crate::core::vc::music::panel::PanelMixin;

pub use crate::core::vc::music::search::SearchMixin;

// UNIMPLEMENTED: project import `core.vc.music.spatial` has unresolved symbol(s): PythonSpatialAudioSource, SpatialControlView (tests/test_music_panel_v2.py:17:0)

// UNIMPLEMENTED: project import `core.vc.music.ui` has unresolved symbol(s): build_music_panel_layout (tests/test_music_panel_v2.py:18:0)

pub fn fake_cog() -> __XlateNamespace {
    let mut state = serde_json::json!({ "speed": 1.0, "volume": 0.5, "eq": "default", "custom_eq_filter": (), "loop_mode": "off", "shuffle_enabled": false, "is_paused": false, "current_track": (), "queue": () });
    __XlateNamespace::new(vec![(
        "get_state".to_string(),
        serde_json::json!(|guild_id| state),
    )])
}

// UNIMPLEMENTED: function `container_of` has unannotated parameter(s): layout (tests/test_music_panel_v2.py:30:0)

// UNIMPLEMENTED: function `structure_signature` has unannotated parameter(s): layout (tests/test_music_panel_v2.py:37:0)

// UNIMPLEMENTED: class MusicPanelNativeV2Test: inheritance from unittest.TestCase is not supported in v1 (tests/test_music_panel_v2.py:49:0)

// UNIMPLEMENTED: class MusicPanelNameResolutionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_music_panel_v2.py:82:0)

// UNIMPLEMENTED: return type of `_panel_state` cannot be determined uniquely from its return statements (tests/test_music_panel_v2.py:100:0)

// UNIMPLEMENTED: class _FakeResponder: field `source` has no usable type annotation (from the __init__ parameter) (tests/test_music_panel_v2.py:111:0)

// UNIMPLEMENTED: class MusicPanelImplDriveTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_music_panel_v2.py:126:0)

// UNIMPLEMENTED: class MusicPanelHeadingEmojiTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_music_panel_v2.py:188:0)

// UNIMPLEMENTED: class VoiceControlViewEmojiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_music_panel_v2.py:221:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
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
