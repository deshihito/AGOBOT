//! Deterministic project map, computed by the harness before a run.
//!
//! Measured failure (2026-11-30): on an open-ended "review this repo" task
//! the model spent most of its step budget and context re-deriving basic
//! facts — the file tree, which files are big, where the entry points are,
//! how tests run — and reached the step limit with zero findings. Those
//! facts are deterministic, so the harness measures them itself (zero
//! model steps) and injects the map into the system prompt. The model's
//! budget is then spent reading code, not surveying.
//!
//! The map is bounded and never raises: on any failure it returns "".

use std::collections::HashMap;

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
}

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import subprocess (mapped)

// import pathlib (mapped)

pub use crate::code_harness::harness::tools::is_denied;
// UNIMPLEMENTED: project import `tools` has unresolved symbol(s): SKIP_DIRS (code-harness/harness/prepass.py:20:0)

pub const MAX_MAP_CHARS: i64 = 6000;

pub const _MAX_COUNT_BYTES: i64 = 2000000;

pub fn _git_files(root: Path) -> Option<Vec<String>> {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (proc) escape into enclosing scope (code-harness/harness/prepass.py:27:4)
    if proc.returncode != 0 {
        return None;
    }
    Some(
        proc.stdout
            .splitlines()
            .into_iter()
            .filter(|line| line.strip())
            .map(|line| line)
            .collect::<Vec<_>>(),
    )
}

pub fn _walk_files(root: Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (dirpath, dirnames, filenames) in os.walk(root) {
        // UNIMPLEMENTED: assignment target is unsupported (code-harness/harness/prepass.py:40:8)
        for name in {
            let mut __v = filenames.clone();
            __v.sort();
            __v
        } {
            out.push(format!(
                "{}",
                std::path::PathBuf::from(dirpath)
                    .join(name)
                    .relative_to(root)
            ));
        }
    }
    out
}

pub fn _child_repos(root: Path) -> Vec<Path> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Vec<Path>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<Path>> {
                return Some({
                    let mut __v = root
                        .iterdir()
                        .into_iter()
                        .filter(|p| p.is_dir() && __truediv((p as f64), (".git" as f64)).exists())
                        .map(|p| p)
                        .clone();
                    __v.sort();
                    __v
                });
                None
            }));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "OSError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<Path>> {
                                return Some(vec![]);
                                None
                            },
                        ));
                        match __h_res_3 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                } else {
                    __try_pend_2 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return __v;
        }
    }
    unreachable!();
}

pub fn _count_lines(path: Path) -> Option<i64> {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (data) escape into enclosing scope (code-harness/harness/prepass.py:56:4)
    if todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported").contains(&vec![0u8]) {
        return None;
    }
    if !(data) {
        return Some(0);
    }
    Some(data.count(vec![10u8]) + (if data.endswith(vec![10u8]) { 0 } else { 1 }))
}

pub fn _repo_map(root: Path, prefix: String) -> String {
    let mut files = _git_files(root);
    if files.is_none() {
        files = _walk_files(root);
    }
    files = files
        .into_iter()
        .filter(|f| !(is_denied(std::path::PathBuf::from(f))) && !(f.startswith(".ago-harness/")))
        .map(|f| f)
        .collect::<Vec<_>>();
    let mut lines_by_file: HashMap<String, i64> = HashMap::new();
    let mut binary = 0;
    for rel in files.into_iter() {
        let mut n = _count_lines(__truediv((root as f64), (rel as f64)));
        if n.is_none() {
            binary += 1;
        } else {
            lines_by_file.insert(rel, n);
        }
    }
    let mut total_lines = lines_by_file
        .values()
        .cloned()
        .collect::<Vec<_>>()
        .iter()
        .cloned()
        .sum::<i64>();
    let mut out = vec![format!(
        "{}files: {} ({} text, {} binary/other), total lines: {}",
        prefix,
        ((files).len() as i64),
        ((lines_by_file).len() as i64),
        binary,
        total_lines
    )];
    let mut dirs: HashMap<String, Vec<i64>> = HashMap::new();
    for rel in files.into_iter() {
        let mut top = if rel.contains(&"/") {
            rel.split("/")[0 as usize]
        } else {
            "(root)"
        };
        let mut d = dirs.entry(top).or_insert(vec![0, 0]).clone();
        __xlate_index(&d, 0 as i64) += 1;
        __xlate_index(&d, 1 as i64) += lines_by_file.get(&rel).cloned().unwrap_or(0);
    }
    if !(dirs).is_empty() {
        out.push("by directory (files / lines):".to_string());
        for (name, (fc, lc)) in __xlate_slice_vec(
            &{
                let mut __v = dirs
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<_>>()
                    .clone();
                __v.sort();
                __v
            },
            None,
            Some(12 as i64),
            None,
        ) {
            out.push(format!("  {}: {} / {}", name, fc, lc));
        }
    }
    let mut largest = __xlate_slice_vec(
        &{
            let mut __v = lines_by_file
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<_>>()
                .clone();
            __v.sort();
            __v
        },
        None,
        Some(12 as i64),
        None,
    );
    if !(largest).is_empty() {
        out.push("largest files (lines):".to_string());
        for (rel, n) in largest {
            out.push(todo!(
                "UNIMPLEMENTED: f-string format specifiers are not supported in v1"
            ));
        }
    }
    let mut detected = _detect_commands(root, set(files));
    if !(detected).is_empty() {
        out.push("detected commands / entry points:".to_string());
        out.extend(detected.iter().cloned().map(|d| format!("  {}", d)));
    }
    out.join("\n")
}

// UNIMPLEMENTED: function `_detect_commands` has unannotated parameter(s): files (code-harness/harness/prepass.py:113:0)

// UNIMPLEMENTED: function `build_project_map` has unannotated parameter(s): root (code-harness/harness/prepass.py:149:0)

fn main() {}
