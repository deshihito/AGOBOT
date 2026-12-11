//! PR overwrite guard: detect a PR silently cancelling other work.
//!
//! Failure mode this guards against (observed 2026-11-15, PR #881 vs #879):
//! a branch is committed from a stale whole-file snapshot. The resulting
//! commit *deletes* lines that another PR added minutes earlier, as if the
//! deletion were intentional, so git merges it cleanly and the earlier
//! PR's work disappears from main without any conflict.
//!
//! This script compares the PR head against the merge-base and looks at
//! the substantive lines the PR deletes. A deleted line is "protected"
//! when `git blame` on the merge-base attributes it to a recent commit.
//! Two rules flag a file:
//!
//!   R1 (foreign work): >= FOREIGN_MIN deleted protected lines in one
//!      file whose blame author is not one of the PR's commit authors,
//!      added within FOREIGN_DAYS days.
//!   R2 (bulk rewrite): >= BULK_MIN deleted protected lines in one file
//!      added within BULK_DAYS days, regardless of author. Whole-file
//!      rewrites of hot files are exactly how cancellations happen.
//!
//! Legitimate removals override the guard by adding the PR label
//! `confirm-removals` (the workflow passes --soft then); the report is
//! printed either way so the deletions stay visible in the CI log and in
//! the job summary.
//!
//! Lines that still exist elsewhere in the PR's version of the same file
//! (moved code) are not counted. Whole-file deletions are not counted
//! (they are obvious in the PR file list). Trivial lines (short or pure
//! punctuation) are not counted. Generated/lock files are exempt.
//!
//! Usage:
//!   pr_overwrite_guard.py --base <sha> --head <sha> [--soft]
//! Exit code 0 = pass, 1 = flagged (unless --soft), 2 = usage/git error.

use std::collections::HashMap;

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
    }
}
fn __xlate_splitlines(__s: &str) -> Vec<String> {
    let mut __out: Vec<String> = Vec::new();
    let mut __cur = String::new();
    let mut __chars = __s.chars().peekable();
    while let Some(__c) = __chars.next() {
        match __c {
            '\n' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}'
            | '\u{2029}' => {
                __out.push(std::mem::take(&mut __cur));
            }
            '\r' => {
                if __chars.peek() == Some(&'\n') {
                    __chars.next();
                }
                __out.push(std::mem::take(&mut __cur));
            }
            _ => __cur.push(__c),
        }
    }
    if !__cur.is_empty() {
        __out.push(__cur);
    }
    __out
}
fn __xlate_str_find(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return 0;
    }
    match __s.find(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_rfind(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64;
    }
    match __s.rfind(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_count(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64 + 1;
    }
    __s.matches(__sub).count() as i64
}
fn __xlate_str_pad(__s: &str, __width: i64, __fill: &str, __mode: &str) -> String {
    let __fill_c = __fill.chars().next().unwrap_or(' ');
    let __len = __s.chars().count() as i64;
    if __width <= __len {
        return __s.to_string();
    }
    let __pad = (__width - __len) as usize;
    match __mode {
        "ljust" => format!("{}{}", __s, __fill_c.to_string().repeat(__pad)),
        "rjust" => format!("{}{}", __fill_c.to_string().repeat(__pad), __s),
        "zfill" => {
            let __sign_len = if __s.starts_with('+') || __s.starts_with('-') {
                1
            } else {
                0
            };
            format!(
                "{}{}{}",
                &__s[..__sign_len],
                "0".repeat(__pad),
                &__s[__sign_len..]
            )
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let __right = __pad - __left;
            format!(
                "{}{}{}",
                __fill_c.to_string().repeat(__left),
                __s,
                __fill_c.to_string().repeat(__right)
            )
        }
    }
}
fn __xlate_partition(__s: &str, __sep: &str, __right: bool) -> (String, String, String) {
    if __sep.is_empty() {
        __xlate_raise("ValueError", "empty separator".to_string());
    }
    let __pos = if __right {
        __s.rfind(__sep)
    } else {
        __s.find(__sep)
    };
    match __pos {
        Some(__b) => (
            __s[..__b].to_string(),
            __sep.to_string(),
            __s[__b + __sep.len()..].to_string(),
        ),
        None => {
            if __right {
                (String::new(), String::new(), __s.to_string())
            } else {
                (__s.to_string(), String::new(), String::new())
            }
        }
    }
}
fn __xlate_casefold(__s: &str) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '\u{df}' | '\u{1e9e}' => __out.push_str("ss"),
            '\u{fb00}' => __out.push_str("ff"),
            '\u{fb01}' => __out.push_str("fi"),
            '\u{fb02}' => __out.push_str("fl"),
            '\u{fb03}' => __out.push_str("ffi"),
            '\u{fb04}' => __out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => __out.push_str("st"),
            _ => __out.extend(__c.to_lowercase()),
        }
    }
    __out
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

// UNIMPLEMENTED: import `argparse` has no Rust mapping (tools/pr_overwrite_guard.py:39:0)

// import re (mapped)

// import subprocess (mapped)

// import sys (mapped)

// import collections (mapped)

pub const FOREIGN_DAYS: i64 = 30;

pub const FOREIGN_MIN: i64 = 3;

pub const BULK_DAYS: i64 = 7;

pub const BULK_MIN: i64 = 20;

pub const MIN_LINE_LEN: i64 = 12;

pub fn __data_EXEMPT_PATTERNS() -> &'static Vec<__XlatePattern> {
    static DATA: std::sync::OnceLock<Vec<__XlatePattern>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        vec![
            __XlatePattern::new(&"(^|/)package-lock\\.json$"),
            __XlatePattern::new(&"\\.lock$"),
            __XlatePattern::new(&"^web/data/.*\\.json$"),
            __XlatePattern::new(&"^\\.github/"),
            __XlatePattern::new(&"^tools/pr_overwrite_guard\\.py$"),
        ]
    })
}

pub fn __data_TRIVIAL() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^[\\s\\{\\}\\(\\)\\[\\];,<>/]+$"))
}

pub fn git(args: Vec<String>) -> String {
    let mut proc = subprocess.run(vec![
        "git".to_string(),
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
    ]);
    if proc.returncode != 0 {
        __xlate_raise(
            "RuntimeError",
            format!(
                "{}",
                format!(
                    "git {} failed: {}",
                    args.join(" "),
                    proc.stderr.trim().to_string()
                )
            ),
        );
    }
    proc.stdout
}

pub fn is_exempt(path: String) -> bool {
    __data_EXEMPT_PATTERNS()
        .iter()
        .any(|p| (*p.search(&path)).is_some())
}

pub fn parse_deleted_lines(diff_text: String) -> Vec<(i64, String)> {
    let mut deleted: Vec<(i64, String)> = vec![];
    let mut base_lineno = ();
    for line in __xlate_splitlines(&diff_text) {
        if line.starts_with(&"@@") {
            let mut m = __XlatePattern::new(&"-(\\d+)(?:,(\\d+))?").search(&line);
            base_lineno = if (m).is_some() {
                __xlate_parse_int(&m.as_ref().unwrap().group(1))
            } else {
                ()
            };
            continue;
        }
        if base_lineno.is_none() {
            continue;
        }
        if line.starts_with(&"-") && !(line.starts_with(&"---")) {
            deleted.push((
                base_lineno,
                __xlate_slice_str(&line, Some(1 as i64), None, None),
            ));
            base_lineno += 1;
        } else if line.starts_with(&"+") && !(line.starts_with(&"+++")) {
            continue;
        } else if line.starts_with(&"\\") {
            continue;
        } else {
            base_lineno += 1;
        }
    }
    deleted
}

pub fn blame_map(rev: String, path: String) -> HashMap<i64, (String, String, i64)> {
    let mut out = git(vec![
        "blame".to_string(),
        "--porcelain".to_string(),
        rev,
        "--".to_string(),
        path,
    ]);
    let mut result: HashMap<i64, (String, String, i64)> = HashMap::new();
    // UNIMPLEMENTED: annotated assignment `info_by_sha` has an unsupported type annotation (tools/pr_overwrite_guard.py:105:4)
    let mut sha = "";
    let mut lineno = 0;
    for line in __xlate_splitlines(&out) {
        if (__XlatePattern::new(&"^[0-9a-f]{40} \\d+ \\d+").match_(&line)).is_some() {
            let mut parts = line
                .split_whitespace()
                .map(|__s| __s.to_string())
                .collect::<Vec<String>>();
            sha = __xlate_index(&parts, 0 as i64);
            lineno = __xlate_parse_int(&__xlate_index(&parts, 2 as i64));
            info_by_sha.setdefault(sha, vec!["".to_string(), 0]);
        } else if line.starts_with(&"author ") && !(line.starts_with(&"author-")) {
            // UNIMPLEMENTED: assignment target is unsupported (tools/pr_overwrite_guard.py:115:12)
        } else if line.starts_with(&"author-mail ") {
            let mut mail = __xlate_slice_str(
                &line,
                Some((("author-mail ").chars().count() as i64) as i64),
                None,
                None,
            );
            // UNIMPLEMENTED: assignment target is unsupported (tools/pr_overwrite_guard.py:118:12)
        } else if line.starts_with(&"author-time ") {
            // UNIMPLEMENTED: assignment target is unsupported (tools/pr_overwrite_guard.py:120:12)
        } else if line.starts_with(&"\t") {
            let (mut author, mut author_time) = info_by_sha.get(sha, vec!["".to_string(), 0]);
            result.insert(lineno, (sha, author.lower(), author_time));
        }
    }
    result
}

pub fn __py_main() -> i64 {
    let mut ap = argparse.ArgumentParser();
    ap.add_argument("--base");
    ap.add_argument("--head");
    ap.add_argument("--soft");
    let mut args = ap.parse_args();
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (head_time, merge_base, name_status, pr_authors) escape into enclosing scope (tools/pr_overwrite_guard.py:135:4)
    let mut changed: Vec<String> = vec![];
    for entry in name_status {
        let mut parts = entry.split("\t");
        let mut status = parts[0 as usize];
        if status.startswith("D") || status.startswith("A") {
            continue;
        }
        let mut path = parts[-1 as usize];
        if !(is_exempt(path)) {
            changed.push(path);
        }
    }
    let mut numstat = serde_json::json!({});
    for entry in __xlate_splitlines(&git(vec![
        "diff".to_string(),
        "--numstat".to_string(),
        merge_base,
        args.head,
    ])) {
        let mut parts = entry
            .split(&"\t")
            .map(|__s| __s.to_string())
            .collect::<Vec<String>>();
        if ((parts).len() as i64) == 3 {
            numstat[__xlate_index(&parts, 2 as i64)] = serde_json::json!((
                __xlate_index(&parts, 0 as i64),
                __xlate_index(&parts, 1 as i64)
            ));
        }
    }
    let mut flagged: Vec<String> = vec![];
    let mut report: Vec<String> = vec![];
    for path in changed {
        if __get_or(&numstat, path, serde_json::json!(("0", "0")))
            .get(0 as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone()
            .as_str()
            == Some("-")
        {
            continue;
        }
        let mut diff_text = git(vec![
            "diff".to_string(),
            "--unified=0".to_string(),
            "--no-color".to_string(),
            merge_base,
            args.head,
            "--".to_string(),
            path,
        ]);
        let mut deleted = parse_deleted_lines(diff_text);
        if !(!(deleted).is_empty()) {
            continue;
        }
        // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (tools/pr_overwrite_guard.py:181:8)
        let mut head_lines = Counter(
            head_content
                .splitlines()
                .into_iter()
                .filter(|ln| ln.strip())
                .map(|ln| ln.strip()),
        );
        // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (tools/pr_overwrite_guard.py:188:8)
        let mut foreign: Vec<(i64, String, String)> = vec![];
        let mut recent = 0;
        let mut subjects: HashMap<String, String> = HashMap::new();
        for (lineno, content) in deleted {
            let mut stripped = content.strip();
            if {
                let __v = (((stripped).len() as i64) < MIN_LINE_LEN).clone();
                if __v {
                    __v
                } else {
                    __data_TRIVIAL().match_(&stripped)
                }
            } {
                continue;
            }
            if head_lines.get(stripped, 0) > 0 {
                head_lines[stripped] -= 1;
                continue;
            }
            let mut info = blame.get(lineno);
            if info.is_none() {
                continue;
            }
            let (mut sha, mut author, mut atime) = info;
            let mut age_days = if atime {
                __truediv((head_time - atime as f64), 86400.0)
            } else {
                9999
            };
            let mut author_foreign = !(pr_authors
                .into_iter()
                .any(|token| *token && author.contains(&*token)));
            if age_days <= BULK_DAYS {
                recent += 1;
            }
            if age_days <= FOREIGN_DAYS && author_foreign {
                foreign.push((lineno, sha, stripped));
                if !subjects.contains_key(&sha) {
                    {
                        __xlate_install_exc_hook();
                        let mut __try_ret_1: Option<i64> = None;
                        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
                        let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<i64> {
                                subjects.insert(
                                    sha,
                                    git(vec![
                                        "log".to_string(),
                                        "-1".to_string(),
                                        "--format=%s".to_string(),
                                        sha,
                                    ])
                                    .trim()
                                    .to_string(),
                                );
                                None
                            },
                        ));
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
                                    if __xlate_exc_matches(&__exc, "RuntimeError") {
                                        let __h_res_3 = std::panic::catch_unwind(
                                            std::panic::AssertUnwindSafe(|| -> Option<i64> {
                                                subjects.insert(sha, "");
                                                None
                                            }),
                                        );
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
                }
            }
        }
        let mut reasons: Vec<String> = Vec::new();
        if ((foreign).len() as i64) >= FOREIGN_MIN {
            reasons.push(format!(
                "R1: {} lines added by others within {}d are deleted",
                ((foreign).len() as i64),
                FOREIGN_DAYS
            ));
        }
        if recent >= BULK_MIN {
            reasons.push(format!(
                "R2: {} lines added within {}d are deleted (bulk rewrite)",
                recent, BULK_DAYS
            ));
        }
        if !(reasons).is_empty() {
            flagged.push(path);
            report.push(format!("### {}", path));
            report.extend(reasons.iter().cloned().map(|r| format!("- {}", r)));
            let mut by_sha: HashMap<String, Vec<String>> = defaultdict(list);
            for (_, sha, content) in foreign {
                by_sha
                    .get(&sha)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", sha)))
                    .clone()
                    .push(content);
            }
            for (sha, lines) in by_sha.iter() {
                report.push(format!("- introduced by `{}` {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"), subjects.get(&sha).cloned().unwrap_or("")));
                for sample in todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported") {
                    report.push(format!("  - deleted: `{}`", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")));
                }
                if ((lines).len() as i64) > 5 {
                    report.push(format!("  - … and {} more", ((lines).len() as i64) - 5));
                }
            }
            report.push("".to_string());
        }
    }
    if !(flagged).is_empty() {
        println!("{}", "## Overwrite guard: suspicious deletions found\n");
        println!("{}", report.join("\n"));
        println!("{}", "These deletions can silently cancel another PR's work (stale whole-file snapshot). Restore the lines, or, if the removal is intentional, add the PR label `confirm-removals` and re-run.");
        return if args.soft { 0 } else { 1 };
    }
    println!("{}", "overwrite-guard: no suspicious deletions.");
    0
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        std::process::exit(__py_main() as i32);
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
