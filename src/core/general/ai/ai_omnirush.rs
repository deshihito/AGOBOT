//! OmniRush CLIを限定的なチャット経路として呼び出す。

use std::collections::HashMap;

use std::path::PathBuf;

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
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
fn __xlate_normpath(__p: &str) -> String {
    if __p.is_empty() {
        return ".".to_string();
    }
    let __absolute = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__x| *__x != "..") {
                    __parts.pop();
                } else if !__absolute {
                    __parts.push("..");
                }
            }
            _ => __parts.push(__part),
        }
    }
    let mut __out = if __absolute {
        format!("/{}", __parts.join("/"))
    } else if __parts.is_empty() {
        ".".to_string()
    } else {
        __parts.join("/")
    };
    if __out.is_empty() {
        __out = "/".to_string();
    }
    __out
}
fn __xlate_abspath(__p: &str) -> String {
    if __p.starts_with('/') {
        return __xlate_normpath(__p);
    }
    let __cwd = std::env::current_dir()
        .map(|__d| __d.to_string_lossy().into_owned())
        .unwrap_or_default();
    __xlate_normpath(&format!("{}/{}", __cwd.trim_end_matches('/'), __p))
}
fn __xlate_expanduser(__p: &str) -> String {
    if __p == "~" || __p.starts_with("~/") {
        if let Ok(__home) = std::env::var("HOME") {
            if !__home.is_empty() {
                return format!("{}{}", __home.trim_end_matches('/'), &__p[1..]);
            }
        }
    }
    __p.to_string()
}
fn __xlate_expandvars(__p: &str) -> String {
    let mut __out = String::new();
    let __bytes: Vec<char> = __p.chars().collect();
    let mut __i = 0usize;
    while __i < __bytes.len() {
        if __bytes[__i] == '$' && __i + 1 < __bytes.len() {
            if __bytes[__i + 1] == '{' {
                if let Some(__end) = __bytes[__i + 2..].iter().position(|__c| *__c == '}') {
                    let __name: String = __bytes[__i + 2..__i + 2 + __end].iter().collect();
                    match std::env::var(&__name) {
                        Ok(__v) => __out.push_str(&__v),
                        Err(_) => {
                            __out.push_str("${");
                            __out.push_str(&__name);
                            __out.push('}');
                        }
                    }
                    __i += 2 + __end + 1;
                    continue;
                }
            } else if __bytes[__i + 1].is_ascii_alphabetic() || __bytes[__i + 1] == '_' {
                let mut __j = __i + 1;
                while __j < __bytes.len()
                    && (__bytes[__j].is_ascii_alphanumeric() || __bytes[__j] == '_')
                {
                    __j += 1;
                }
                let __name: String = __bytes[__i + 1..__j].iter().collect();
                match std::env::var(&__name) {
                    Ok(__v) => __out.push_str(&__v),
                    Err(_) => {
                        __out.push('$');
                        __out.push_str(&__name);
                    }
                }
                __i = __j;
                continue;
            }
        }
        __out.push(__bytes[__i]);
        __i += 1;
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

// import asyncio (mapped)

// import os (mapped)

// import pathlib (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `shutil` has no Rust mapping (core/general/ai/ai_omnirush.py:8:0)

// import tempfile (mapped)

pub const DEFAULT_CLI_TIMEOUT_SECONDS: i64 = 300;

pub const MIN_CLI_TIMEOUT_SECONDS: i64 = 30;

pub const MAX_CLI_TIMEOUT_SECONDS: i64 = 600;

pub const MAX_PROMPT_CHARS: i64 = 32000;

pub const MODEL_CHOICES: (&[(&str, &str)], &[(&str, &str)], &[(&str, &str)]) = (
    &[
        ("id", "omnirush::gpt-6-astra"),
        ("name", "OmniRush · GPT 6 Astra"),
    ],
    &[
        ("id", "omnirush::gpt-6.1-sol"),
        ("name", "OmniRush · GPT 6.1 Sol"),
    ],
    &[
        ("id", "omnirush::gpt-6-sol"),
        ("name", "OmniRush · GPT 6 Sol"),
    ],
);

pub fn __data_MODEL_IDS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ "omnirush::gpt-6-astra": (), "omnirush::gpt-6.1-sol": "gpt-6.1-sol", "omnirush::gpt-6-sol": "gpt-6-sol" }))
}

pub const REASONING_EFFORTS: &[&str] = &["minimal", "low", "medium", "high", "xhigh", "max"];

pub const _SYSTEM_INSTRUCTION: &str = "あなたはDiscord上の質問に答える日本語アシスタントです。簡潔かつ正確に回答してください。これは通常のチャットです。ファイルを読んだり変更したりせず、コマンドやツールを実行せず、質問文に直接回答してください。";

#[derive(Clone, Debug)]
pub struct OmniRushError {
    pub message: String,
}
impl OmniRushError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl std::fmt::Display for OmniRushError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug)]
pub struct OmniRushUnavailable {
    pub message: String,
}
impl OmniRushUnavailable {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl std::fmt::Display for OmniRushUnavailable {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug)]
pub struct OmniRushLoginRequired {
    pub message: String,
}
impl OmniRushLoginRequired {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl std::fmt::Display for OmniRushLoginRequired {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug)]
pub struct OmniRushBusy {
    pub message: String,
}
impl OmniRushBusy {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl std::fmt::Display for OmniRushBusy {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub fn cli_path() -> Option<String> {
    let mut configured = std::env::var(&"OMNIRUSH_CLI_PATH")
        .unwrap_or_else(|_| "".to_string())
        .trim()
        .to_string();
    if !(configured).is_empty() {
        let mut expanded = __xlate_abspath(&__xlate_expanduser(&configured));
        if std::path::Path::new(&expanded).is_file() && os.access(expanded, os.X_OK) {
            return Some(expanded);
        }
        let mut found = shutil.which(configured);
        if found {
            return Some(found);
        }
        return None;
    }
    let mut found = shutil.which("omnirush");
    if found {
        return Some(found);
    }
    let mut home = Path.home();
    let mut candidates: Vec<PathBuf> = vec![];
    let mut npm_prefix = {
        let __v = (std::env::var(&"NPM_CONFIG_PREFIX").ok()).clone();
        if __v.is_some() {
            __v
        } else {
            {
                let __v = (std::env::var(&"npm_config_prefix").ok()).clone();
                if __v.is_some() {
                    __v
                } else {
                    format!("{}", __truediv((home as f64), (".npm-global" as f64)))
                }
            }
        }
    }
    .strip();
    if npm_prefix {
        candidates.push(__truediv(
            (__truediv(
                (std::path::PathBuf::from(npm_prefix).expanduser() as f64),
                ("bin" as f64),
            ) as f64),
            ("omnirush" as f64),
        ));
    }
    candidates.extend((
        std::path::PathBuf::from("/usr/local/bin/omnirush"),
        std::path::PathBuf::from("/usr/bin/omnirush"),
    ));
    let mut nvm_root = __truediv(
        (__truediv(
            (__truediv((home as f64), (".nvm" as f64)) as f64),
            ("versions" as f64),
        ) as f64),
        ("node" as f64),
    );
    candidates.extend(nvm_root.glob("*/bin/omnirush"));
    for candidate in candidates {
        if candidate.is_file() && os.access(candidate, os.X_OK) {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    None
}

pub fn model_choices() -> Vec<HashMap<String, String>> {
    if (cli_path()).is_some() {
        MODEL_CHOICES
            .into_iter()
            .map(|item| dict(item))
            .collect::<Vec<_>>()
    } else {
        vec![]
    }
}

pub fn supports_reasoning_efforts(model_id: String) -> Vec<String> {
    if __data_MODEL_IDS().get(&model_id).is_some() {
        REASONING_EFFORTS.copy()
    } else {
        vec![]
    }
}

pub fn model_name(model_id: Option<String>) -> String {
    MODEL_NAMES.get(
        {
            let __v = (model_id).clone();
            if __v.is_some() {
                __v
            } else {
                ""
            }
        },
        "OmniRush",
    )
}

pub fn cli_timeout_seconds() -> i64 {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (configured) escape into enclosing scope (core/general/ai/ai_omnirush.py:112:4)
    std::cmp::max(
        MIN_CLI_TIMEOUT_SECONDS,
        std::cmp::min(MAX_CLI_TIMEOUT_SECONDS, configured),
    )
}

pub async fn chat(model_id: String, prompt: String, reasoning_effort: Option<String>) -> String {
    if !__data_MODEL_IDS().get(&model_id).is_some() {
        __xlate_raise(
            "OmniRushError|RuntimeError|Exception",
            format!("{}", "選択されたOmniRushモデルは許可リストにありません。"),
        );
    }
    prompt = prompt.replace(&"\0", &" ");
    if !(!(prompt.trim().to_string()).is_empty()) {
        __xlate_raise(
            "OmniRushError|RuntimeError|Exception",
            format!("{}", "質問内容が空です。"),
        );
    }
    if ((prompt).chars().count() as i64) > MAX_PROMPT_CHARS {
        __xlate_raise(
            "OmniRushError|RuntimeError|Exception",
            format!("{}", "OmniRushへ送る質問は32,000文字までです。"),
        );
    }
    let mut executable = cli_path();
    if !((executable).is_some()) {
        __xlate_raise("OmniRushUnavailable|OmniRushError|RuntimeError|Exception", format!("{}", "OmniRush CLIが見つかりません。Bot実行ユーザーのPATH、または OMNIRUSH_CLI_PATH=/home/luna/.npm-global/bin/omnirush を確認してください。"));
    }
    if _request_lock.locked() {
        __xlate_raise(
            "OmniRushBusy|OmniRushError|RuntimeError|Exception",
            format!(
                "{}",
                "OmniRushの別リクエストを処理中です。少し待ってから再試行してください。"
            ),
        );
    }
    let mut cli_model = __data_MODEL_IDS()
        .get(model_id.as_str())
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", model_id.as_str())))
        .clone();
    let mut args = vec![
        executable,
        "--permissions".to_string(),
        "careful".to_string(),
    ];
    if __truthy(&cli_model) {
        args.extend(vec!["--model".to_string(), cli_model]);
    }
    if REASONING_EFFORTS.contains(&reasoning_effort) {
        args.extend(vec!["--thinking".to_string(), reasoning_effort]);
    }
    args.extend(vec![
        "--print".to_string(),
        format!("{}\n\nユーザーの質問:\n{}", _SYSTEM_INSTRUCTION, prompt),
    ]);
    let mut home = format!("{}", Path.home());
    let mut path_entries = vec![std::path::PathBuf::from(executable)
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .to_path_buf()
        .to_string_lossy()
        .into_owned()];
    let mut node_executable = shutil.which("node");
    if node_executable {
        path_entries.push(
            std::path::PathBuf::from(node_executable)
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .to_string_lossy()
                .into_owned(),
        );
    } else {
        let mut nvm_node_root = __truediv(
            (__truediv(
                (__truediv((Path.home() as f64), (".nvm" as f64)) as f64),
                ("versions" as f64),
            ) as f64),
            ("node" as f64),
        );
        let mut nvm_nodes = nvm_node_root
            .glob("*/bin/node")
            .into_iter()
            .filter(|path| path.is_file() && os.access(path, os.X_OK))
            .map(|path| path)
            .collect::<Vec<_>>();
        if nvm_nodes {
            let mut newest_node = max(nvm_nodes);
            path_entries.push(format!("{}", newest_node.parent));
        }
    }
    path_entries.extend(("/usr/local/bin", "/usr/bin", "/bin"));
    let mut safe_path = os.pathsep.join(dict.fromkeys(path_entries));
    let mut child_env = serde_json::json!({ "HOME": home, "PATH": safe_path, "LANG": "C.UTF-8", "LC_ALL": "C.UTF-8" });
    let mut timeout_seconds = cli_timeout_seconds();
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/ai/ai_omnirush.py:172:4)
    let mut answer = stdout.decode("utf-8").strip();
    let mut stderr_text = stderr.decode("utf-8").strip();
    let mut stdout_text = stdout.decode("utf-8").strip();
    let mut error_text = format!("{}\n{}", stderr_text, stdout_text).to_lowercase();
    if process.returncode != 0 {
        if ("login", "log in", "sign in", "unauthoriz", "authenticat")
            .into_iter()
            .any(|token| error_text.contains(&*token))
        {
            __xlate_raise("OmniRushLoginRequired|OmniRushError|RuntimeError|Exception", format!("{}", format!("OmniRush CLIのログインが必要です。CLI出力: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"))));
        }
        if (
            "unknown model",
            "invalid model",
            "model not found",
            "model unavailable",
        )
            .into_iter()
            .any(|token| error_text.contains(&*token))
        {
            __xlate_raise("OmniRushError|RuntimeError|Exception", format!("{}", format!("選択したOmniRushモデルを利用できません。モデル一覧を開き直してください。詳細: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"))));
        }
        let mut detail = stderr_text || stdout_text || !("stderr/stdout が空です").is_empty();
        detail = __XlatePattern::new(&"\\x1b\\[[0-?]*[ -/]*[@-~]").sub(&"", &detail);
        detail = __XlatePattern::new(&"[\\x00-\\x08\\x0b\\x0c\\x0e-\\x1f]").sub(&"", &detail);
        detail = __xlate_slice_str(&detail, Some(-1800 as i64), None, None);
        __xlate_raise(
            "OmniRushError|RuntimeError|Exception",
            format!(
                "{}",
                format!(
                    "OmniRush CLIがエラーを返しました (exit {})\n{}",
                    process.returncode, detail
                )
            ),
        );
    }
    if !(answer) {
        let mut detail = if stderr_text {
            todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")
        } else {
            "CLIの標準出力が空です"
        };
        __xlate_raise(
            "OmniRushError|RuntimeError|Exception",
            format!(
                "{}",
                format!("OmniRush CLIから空の回答が返りました。\n{}", detail)
            ),
        );
    }
    answer
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut MODEL_NAMES = MODEL_CHOICES
            .into_iter()
            .map(|item| (item["id"], item["name"].split(" · ", 1)[1 as usize]))
            .collect::<std::collections::HashMap<_, _>>();
        let mut _request_lock = todo!("UNIMPLEMENTED: `asyncio.Lock()` requires an async runtime (tokio/async-std) and is unsupported");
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
