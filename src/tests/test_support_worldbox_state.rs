//! WORLD BOX Python 側サポート状態表示とバックアップ対象名前空間のテスト。

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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

// UNIMPLEMENTED: import `ast` has no Rust mapping (tests/test_support_worldbox_state.py:5:0)

// UNIMPLEMENTED: import `importlib.util` has no Rust mapping (tests/test_support_worldbox_state.py:6:0)

// import re (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: return type of `_load_state_module` cannot be determined uniquely from its return statements (tests/test_support_worldbox_state.py:13:0)

pub fn _backup_namespaces() -> Vec<String> {
    let mut tree = ast.parse(
        __truediv(
            (__truediv((ROOT as f64), ("tools" as f64)) as f64),
            ("worldbox_backup.py" as f64),
        )
        .read_text(),
    );
    for node in tree.body {
        if isinstance(node, ast.Assign) {
            for target in node.targets {
                if isinstance(target, ast.Name) && target.id == "NAMESPACES" {
                    return ast.literal_eval(node.value);
                }
            }
        }
    }
    __xlate_raise(
        "AssertionError",
        format!("{}", "NAMESPACES not found in tools/worldbox_backup.py"),
    );
}

pub fn test_role_names_includes_teleporter() {
    let mut st = _load_state_module();
    if !(st.ROLE_NAMES["teleporter"] == "テレポーター") {
        __xlate_raise("AssertionError", String::new());
    }
    let mut lines = st.build_state_lines();
    let mut text = lines.join("\n");
    if !(text.contains("残高: 1,500 コイン")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("役職 テレポーター（熟練ランク 3）")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("現在地: world (10.5, -4.5)")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("所属ユニオン: AGO国（国民）")) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_build_state_lines_fallbacks() {
    let mut st = _load_state_module();
    let mut no_prof = st.build_state_lines();
    if !(no_prof
        .into_iter()
        .any(|line| *line.contains(&"取得できませんでした")))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(no_prof.into_iter().any(|line| *line.contains(&"未プレイ"))) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut with_save = st.build_state_lines();
    let mut joined = with_save.join("\n");
    if !(joined.contains("最終位置: lobby (28.5, 32.5)")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(joined.contains("所属ユニオン: なし")) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_backup_namespaces_cover_all_live_stores() {
    let mut namespaces = _backup_namespaces();
    if !(!namespaces.contains(&"worldbox_war")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(((namespaces).len() as i64) == ((set(namespaces)).len() as i64)) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(namespaces == {
        let mut __v = namespaces.clone();
        __v.sort();
        __v
    }) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut ns_def_re = re.compile("(?:NAMESPACE|NS)\\s*=\\s*\"(worldbox_[a-z0-9_]+)\"");
    let mut expected = set();
    for p in __truediv(
        (__truediv(
            (__truediv((ROOT as f64), ("web" as f64)) as f64),
            ("lib" as f64),
        ) as f64),
        ("worldbox" as f64),
    )
    .glob("*.ts")
    {
        expected.update(ns_def_re.findall(p.read_text()));
    }
    expected.update(
        ns_def_re.findall(
            __truediv(
                (__truediv(
                    (__truediv(
                        (__truediv(
                            (__truediv(
                                (__truediv((ROOT as f64), ("web" as f64)) as f64),
                                ("app" as f64),
                            ) as f64),
                            ("api" as f64),
                        ) as f64),
                        ("worldbox" as f64),
                    ) as f64),
                    ("plaza" as f64),
                ) as f64),
                ("route.ts" as f64),
            )
            .read_text(),
        ),
    );
    let mut missing = {
        let mut __v = expected - set(namespaces).clone();
        __v.sort();
        __v
    };
    if !(!(missing)) {
        __xlate_raise(
            "AssertionError",
            format!(
                "{}",
                format!("missing namespaces in worldbox_backup.py: {}", missing)
            ),
        );
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf();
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
