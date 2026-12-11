//! Fill missing locale keys using a local LibreTranslate instance.
//!
//! Usage:
//!   python scripts/sync_locales.py --targets en,zh,ko,id,th,ar,hi

use std::collections::HashMap;

use std::path::PathBuf;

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
fn __xlate_block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    unsafe fn clone(_: *const ()) -> RawWaker {
        raw()
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}
    fn raw() -> RawWaker {
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    let waker = unsafe { Waker::from_raw(raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `argparse` has no Rust mapping (scripts/sync_locales.py:9:0)

// import asyncio (mapped)

// import json (mapped)

// import os (mapped)

// import re (mapped)

// import subprocess (mapped)

// import sys (mapped)

// import pathlib (mapped)

pub fn __data_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            1 as i64,
        )
    })
}

pub use crate::core::general::libretranslate::LibreTranslateError;
// UNIMPLEMENTED: project import `core.general.libretranslate` has unresolved symbol(s): LibreTranslateClient (scripts/sync_locales.py:22:0)

pub fn __data_TOKEN_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"\\{[^{}]+\\}|`[^`]+`|https?://[^\\s)]+"))
}

pub fn protect(text: String) -> (String, HashMap<String, String>) {
    let mut tokens: HashMap<String, String> = HashMap::new();
    // UNIMPLEMENTED: function `replace` has unannotated parameter(s): match (scripts/sync_locales.py:29:4)
    (__data_TOKEN_RE().sub(&replace, &text), tokens)
}

pub fn restore(text: String, tokens: HashMap<String, String>) -> String {
    for (placeholder, original) in tokens.iter() {
        text = text.replace(&placeholder, &original);
    }
    text
}

pub fn load_json(path: &PathBuf) -> HashMap<String, String> {
    if !(path.exists()) {
        return HashMap::new();
    }
    let mut data = serde_json::from_str::<serde_json::Value>(&path.read_text()).unwrap();
    if !(data.is_object()) {
        __xlate_raise(
            "ValueError",
            format!("{}", format!("Expected an object: {}", path.display())),
        );
    }
    data.as_object()
        .unwrap()
        .iter()
        .into_iter()
        .filter_map(|__comp_item| {
            let (key, value) = __comp_item.clone();
            Some((format!("{}", key), format!("{}", value)))
        })
        .collect::<std::collections::HashMap<_, _>>()
}

pub fn save_json(path: &PathBuf, data: HashMap<String, String>) {
    path.parent.mkdir();
    let mut temporary = path.with_suffix(path.suffix + ".tmp");
    temporary.write_text(format!(
        "{}{}",
        serde_json::to_string(&dict({
            let mut __v = data
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<_>>()
                .clone();
            __v.sort();
            if false {
                __v.reverse();
            }
            __v
        }))
        .unwrap(),
        "\n"
    ));
    temporary.replace(path);
}

pub async fn sync_target(
    client: LibreTranslateClient,
    source: HashMap<String, String>,
    target: String,
    output_dir: &PathBuf,
    overwrite: bool,
) -> Option<PathBuf> {
    let mut path = __truediv((output_dir as f64), (format!("{}.json", target) as f64));
    let mut existing = load_json(path);
    let mut pending = source
        .into_iter()
        .filter(|key| overwrite || !existing.contains_key(&key))
        .map(|key| key)
        .collect::<Vec<_>>();
    if !(!(pending).is_empty()) {
        println!(
            "{}: up to date ({} keys)",
            target,
            ((existing).len() as i64)
        );
        return None;
    }
    println!(
        "{}: translating {} key(s)",
        target,
        ((pending).len() as i64)
    );
    for (index, key) in pending
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 1, __x))
    {
        let (mut protected, mut tokens) = protect(
            source
                .get(&key)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", key)))
                .clone(),
        );
        let mut translated = (client.translate(protected)).await;
        translated = restore(translated, tokens).trim().to_string();
        if !(!(translated).is_empty()) {
            __xlate_raise(
                "LibreTranslateError",
                format!("{}", format!("Empty translation for key {}", key)),
            );
        }
        existing.insert(key, translated);
        println!("  [{}/{}] {}", index, ((pending).len() as i64), key);
    }
    save_json(path, existing);
    Some(path)
}

// UNIMPLEMENTED: function git: return type annotation has no Rust equivalent in v1 (scripts/sync_locales.py:79:0)

pub fn commit_and_push(paths: Vec<PathBuf>, message: String, push: bool, remote: String) {
    if !(!(paths).is_empty()) {
        println!("{}", "No locale files changed; nothing to commit");
        return;
    }
    if git(
        vec![
            "diff".to_string(),
            "--cached".to_string(),
            "--quiet".to_string(),
        ],
        false,
    )
    .returncode
        != 0
    {
        __xlate_raise(
            "RuntimeError",
            format!(
                "{}",
                "Refusing to commit: the Git index already contains staged changes"
            ),
        );
    }
    let mut relative_paths: Vec<String> = vec![];
    for path in paths {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    relative_paths.push(format!(
                        "{}",
                        path.canonicalize()
                            .unwrap_or_else(|_| path.clone())
                            .relative_to(
                                __data_ROOT()
                                    .canonicalize()
                                    .unwrap_or_else(|_| __data_ROOT().clone())
                            )
                    ));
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
                        if __xlate_exc_matches(&__exc, "ValueError") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    let exc: String = __exc.msg.clone();
                                    __xlate_raise("RuntimeError", format!("{}", format!("Refusing to commit a file outside the repository: {}", path.display())));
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
                return;
            }
        }
    }
    git(
        "add",
        "--",
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
    );
    if git(
        vec![
            "diff".to_string(),
            "--cached".to_string(),
            "--quiet".to_string(),
        ],
        false,
    )
    .returncode
        == 0
    {
        println!("{}", "No locale changes detected; nothing to commit");
        return;
    }
    git(vec!["commit".to_string(), "-m".to_string(), message], true);
    println!("Committed {}", relative_paths.join(", "));
    if push {
        let mut branch = git(
            vec!["branch".to_string(), "--show-current".to_string()],
            true,
        )
        .stdout
        .strip();
        if !(branch) {
            __xlate_raise(
                "RuntimeError",
                format!("{}", "Refusing to push from a detached HEAD"),
            );
        }
        git(vec!["push".to_string(), remote, branch], true);
        println!("Pushed {}/{}", remote, branch);
    }
}

pub async fn __py_main() -> i64 {
    let mut parser = argparse.ArgumentParser();
    parser.add_argument("--source");
    parser.add_argument("--output-dir");
    parser.add_argument("--targets");
    parser.add_argument("--url");
    parser.add_argument("--api-key");
    parser.add_argument("--overwrite");
    parser.add_argument("--check-only");
    parser.add_argument("--git-commit");
    parser.add_argument("--git-push");
    parser.add_argument("--git-remote");
    parser.add_argument("--commit-message");
    let mut args = parser.parse_args();
    let mut source = load_json(&std::path::PathBuf::from(args.source));
    if !(!(source).is_empty()) {
        eprintln!("No source keys found in {}", args.source);
        return 2;
    }
    let mut targets = args
        .targets
        .split(",")
        .into_iter()
        .filter(|value| value.strip() && value.strip() != "ja")
        .map(|value| value.strip())
        .collect::<Vec<_>>();
    let mut missing: HashMap<String, Vec<String>> = HashMap::new();
    for target in targets {
        let mut existing =
            load_json(&std::path::PathBuf::from(args.output_dir).join(&format!("{}.json", target)));
        let mut keys = source
            .into_iter()
            .filter(|key| !existing.contains_key(&key))
            .map(|key| key)
            .collect::<Vec<_>>();
        if !(keys).is_empty() {
            missing.insert(target, keys);
        }
    }
    if args.check_only {
        if !(!(missing).is_empty()) {
            println!("{}", "Locale catalogs are complete");
            return 0;
        }
        for (target, keys) in missing.iter() {
            println!("{}: {} missing key(s)", target, ((keys).len() as i64));
            for key in keys {
                println!("  - {}", key);
            }
        }
        return 1;
    }
    if args.git_commit || args.git_push {
        if git(
            vec![
                "diff".to_string(),
                "--cached".to_string(),
                "--quiet".to_string(),
            ],
            false,
        )
        .returncode
            != 0
        {
            eprintln!(
                "{}",
                "Locale sync stopped: staged Git changes already exist"
            );
            return 2;
        }
    }
    let mut client = LibreTranslateClient(args.url, args.api_key);
    let mut changed_paths: Vec<PathBuf> = vec![];
    // UNIMPLEMENTED: except handler for unmodeled exception `json.JSONDecodeError` is unsupported (inheritance hierarchy cannot be verified statically) (scripts/sync_locales.py:152:4)
    0
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !Vec::<String>::new().contains(&__data_ROOT().to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = __data_ROOT().to_string_lossy().into_owned();
            };
        }
        __xlate_raise("SystemExit", format!("{}", __xlate_block_on(__py_main())));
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
