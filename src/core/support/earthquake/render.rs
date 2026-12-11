//! 地震情報の投稿文面（Components V2）の組み立て。
//!
//! 文面の組み立て（post_lines）は Discord 非依存の純粋関数にしてあり、
//! EarthquakePostView がそれを TextDisplay 群へ流し込む。最大震度は
//! 震度バッジ画像（badge.py）で大きく見せ、文面側にも必ず震度を書く
//! （画像が読めない環境でも情報が欠けないように）。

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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/earthquake/render.py:11:0)

// project import `core.support.earthquake` resolved via crate::

// project import `core.support.earthquake` resolved via crate::

// project import `core.support.earthquake` resolved via crate::

pub use crate::core::support::earthquake::feed::QuakeEvent;

pub const AREAS_TEXT_LIMIT: i64 = 2000;

pub fn _occurred_text(event: QuakeEvent) -> String {
    if event.occurred_at.is_none() {
        return event.key;
    }
    let mut at = event.occurred_at;
    todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1")
}

pub fn post_lines(event: QuakeEvent) -> Vec<String> {
    let mut lines = vec![
        "## 地震情報".to_string(),
        format!(
            "最大震度 **{}** の地震がありました。",
            crate::core::support::earthquake::feed::scale_label(event.max_scale)
        ),
        format!("発生時刻: {}", _occurred_text(event)),
    ];
    if event.hypocenter_name {
        lines.push(format!("震源: {}", event.hypocenter_name));
    }
    lines.push(format!(
        "規模: {} ／ 深さ: {}",
        crate::core::support::earthquake::feed::format_magnitude(event.magnitude),
        crate::core::support::earthquake::feed::format_depth(event.depth_km)
    ));
    let mut tsunami = crate::core::support::earthquake::feed::tsunami_text(event.domestic_tsunami);
    if !tsunami.is_empty() {
        lines.push(tsunami);
    }
    lines
}

pub fn areas_text(event: QuakeEvent) -> String {
    let mut groups = feed.group_points(event.points);
    if !(groups) {
        return "".to_string();
    }
    let mut parts: Vec<String> = vec![];
    for (scale, names, total) in groups {
        let mut text = format!(
            "{}{}",
            format!(
                "**震度{}** ",
                crate::core::support::earthquake::feed::scale_label(scale)
            ),
            names.join("、")
        );
        let mut rest = total - (names.len() as i64);
        if rest > 0 {
            text.push_str(&format!(" ほか{}件", rest));
        }
        parts.push(text);
    }
    let mut text = parts.join("\n");
    if (text.chars().count() as i64) > AREAS_TEXT_LIMIT {
        text = format!(
            "{}{}",
            __xlate_str_index(
                &text,
                todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64
            ),
            "…"
        );
    }
    text
}

// UNIMPLEMENTED: class EarthquakePostView: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/earthquake/render.py:66:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/earthquake/render.py:104:0)

fn main() {}
