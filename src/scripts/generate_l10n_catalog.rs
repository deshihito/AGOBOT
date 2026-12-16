//! Extract Japanese string literals and translate them into an English catalog.

use std::path::PathBuf;

use serde_json::Value;

fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
    }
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
        std::panic::set_hook(std::boxed::Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc { kind: kind.to_string(), msg })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => Some("UnicodeError"),
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded" | "LoginFailure" | "ConnectionClosed" | "PrivilegedIntentsRequired" | "InvalidData" => Some("ClientException"),
        "ExtensionFailed" | "ExtensionNotFound" | "NoEntryPointError" | "ExtensionAlreadyLoaded" | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => Some("ClientError"),
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError" | "ConnectionAbortedError" | "ConnectionRefusedError" | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning"
        | "Error" => Some("Exception"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" { "OSError" } else { target };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" { "OSError" } else { cur };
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
fn __xlate_glob_match(__pat: &str, __name: &str) -> bool {
    let __p: Vec<char> = __pat.chars().collect();
    let __n: Vec<char> = __name.chars().collect();
    fn __m(__p: &[char], __n: &[char]) -> bool {
        if __p.is_empty() {
            return __n.is_empty();
        }
        match __p[0] {
            '*' => {
                for __i in 0..=__n.len() {
                    if __m(&__p[1..], &__n[__i..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__n.is_empty() && __m(&__p[1..], &__n[1..]),
            '[' => {
                if __n.is_empty() {
                    return false;
                }
                let mut __i = 1usize;
                let __neg = __i < __p.len() && (__p[__i] == '!' || __p[__i] == '^');
                if __neg {
                    __i += 1;
                }
                let mut __matched = false;
                let mut __first = true;
                while __i < __p.len() && (__p[__i] != ']' || __first) {
                    __first = false;
                    if __i + 2 < __p.len() && __p[__i + 1] == '-' && __p[__i + 2] != ']' {
                        if __p[__i] <= __n[0] && __n[0] <= __p[__i + 2] {
                            __matched = true;
                        }
                        __i += 3;
                    } else {
                        if __p[__i] == __n[0] {
                            __matched = true;
                        }
                        __i += 1;
                    }
                }
                if __i >= __p.len() {
                    return __n[0] == '[' && __m(&__p[1..], &__n[1..]);
                }
                (__matched != __neg) && __m(&__p[__i + 1..], &__n[1..])
            }
            __c => !__n.is_empty() && __n[0] == __c && __m(&__p[1..], &__n[1..]),
        }
    }
    __m(&__p, &__n)
}
fn __xlate_glob(__base: &std::path::Path, __pat: &str, __recursive: bool) -> Vec<std::path::PathBuf> {
    fn __walk(
        __dir: &std::path::Path,
        __parts: &[&str],
        __out: &mut Vec<std::path::PathBuf>,
    ) {
        if __parts.is_empty() {
            return;
        }
        let __head = __parts[0];
        if __head == "**" {
            __walk(__dir, &__parts[1..], __out);
            if let Ok(__rd) = std::fs::read_dir(__dir) {
                for __e in __rd.flatten() {
                    if __e.path().is_dir() {
                        __walk(&__e.path(), __parts, __out);
                    }
                }
            }
            return;
        }
        if let Ok(__rd) = std::fs::read_dir(__dir) {
            for __e in __rd.flatten() {
                let __name = __e.file_name().to_string_lossy().into_owned();
                if __xlate_glob_match(__head, &__name) {
                    if __parts.len() == 1 {
                        __out.push(__e.path());
                    } else if __e.path().is_dir() {
                        __walk(&__e.path(), &__parts[1..], __out);
                    }
                }
            }
        }
    }
    let mut __out = Vec::new();
    if __recursive {
        let mut __parts: Vec<&str> = vec!["**"];
        __parts.extend(__pat.split('/'));
        __walk(__base, &__parts, &mut __out);
    } else {
        let __parts: Vec<&str> = __pat.split('/').collect();
        __walk(__base, &__parts, &mut __out);
    }
    __out
}
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    named: std::collections::HashMap<String, String>,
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
    fn group_name(&self, __name: &str) -> Option<String> {
        self.named.get(__name).cloned()
    }
    fn groupdict(&self) -> std::collections::HashMap<String, String> {
        self.named.clone()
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
            re: regex::Regex::new(&__translated)
                .unwrap_or_else(|__e| panic!("re.error: {}", __e)),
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
        Some(self.__build_match(__text, &__caps))
    }
    fn __build_match(&self, __text: &str, __caps: &regex::Captures) -> __XlateMatch {
        let __whole = __caps.get(0).unwrap();
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        let mut __named = std::collections::HashMap::new();
        for __opt_name in self.re.capture_names() {
            if let Some(__name) = __opt_name {
                if let Some(__m) = __caps.name(__name) {
                    __named.insert(__name.to_string(), __m.as_str().to_string());
                }
            }
        }
        __XlateMatch {
            groups: __groups,
            named: __named,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        }
    }
    fn finditer(&self, __text: &str) -> Vec<__XlateMatch> {
        self.re
            .captures_iter(__text)
            .map(|__c| self.__build_match(__text, &__c))
            .collect()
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
        self.re.replace_all(__text, __translated.as_str()).into_owned()
    }
    fn sub_n(&self, __repl: &str, __text: &str, __count: i64) -> String {
        if __count <= 0 {
            return self.sub(__repl, __text);
        }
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
        self.re.replacen(__text, __count as usize, __translated.as_str()).into_owned()
    }
    fn sub_fn<F: FnMut(&__XlateMatch) -> String>(&self, mut __f: F, __text: &str) -> String {
        self.re
            .replace_all(__text, |__caps: &regex::Captures| {
                let __m = self.__build_match(__text, __caps);
                __f(&__m)
            })
            .into_owned()
    }
    fn sub_fn_n<F: FnMut(&__XlateMatch) -> String>(&self, mut __f: F, __text: &str, __count: i64) -> String {
        if __count <= 0 {
            return self.sub_fn(__f, __text);
        }
        self.re
            .replacen(__text, __count as usize, |__caps: &regex::Captures| {
                let __m = self.__build_match(__text, __caps);
                __f(&__m)
            })
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `ast` has no Rust mapping (scripts/generate_l10n_catalog.py:4:0)

pub fn __data_OUT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| ROOT.join("core").join("locales").join("ja_to_en_source.json"))
}

pub fn __global_values() -> &'static std::sync::Mutex<Value> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(serde_json::Value::Object(vec![].into_iter().collect())))
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = __xlate_index(&(pathlib.Path(std::path::PathBuf::from(file!())).canonicalize().unwrap_or_else(|_| pathlib.Path(std::path::PathBuf::from(file!())).to_path_buf()).ancestors().skip(1).map(|__p| __p.to_path_buf()).collect::<Vec<std::path::PathBuf>>()), 1 as i64);
        for folder in { let __t = ((ROOT.join("cogs"), ROOT.join("core"))); vec![__t.0.clone(), __t.1.clone()].into_iter() } {
            for path in __xlate_glob(&folder, &"*.py", true).iter().cloned() {
                // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (tree) escape into enclosing scope (scripts/generate_l10n_catalog.py:12:8)
                for node in ast.walk(tree) {
                    if (!(todo!("UNIMPLEMENTED: isinstance target/class is not statically known")) || !(todo!("UNIMPLEMENTED: isinstance target/class is not statically known"))) {
                        continue;
                    }
                    let mut value = node.value;
                    if (!((__XlatePattern::new(&"[ぁ-んァ-ン一-龥]").search(&value)).as_ref().is_some_and(|__x| true)) || !(value.strip())) {
                        continue;
                    }
                    if (((value).len() as i64) > 500 || value.startswith(("http://".to_string(), "https://".to_string(), ("SELECT ").to_string(), ("INSERT ").to_string(), ("UPDATE ").to_string(), ("CREATE ").to_string(), ("ALTER ").to_string()))) {
                        continue;
                    }
                    let mut entry = (__global_values().lock().unwrap().clone()).as_object_mut().unwrap().entry(value).or_insert(serde_json::Value::Object(vec![(("text").to_string(), serde_json::to_value(&(value)).unwrap()), (("locations").to_string(), serde_json::to_value(&(serde_json::Value::Array(Vec::new()))).unwrap())].into_iter().collect())).clone();
                    let mut locations = (entry).get("locations").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "locations"))).clone();
                    if !((locations.is_array())) { __xlate_raise("AssertionError", String::new()); }
                    if ((locations.as_array().unwrap().clone()).len() as i64) < 5 {
                        locations.as_array_mut().unwrap().push(serde_json::to_value(&(format!("{}:{}", path.relative_to(ROOT), node.lineno))).unwrap());
                    }
                }
            }
        }
        { let __r = if true { std::fs::create_dir_all(&__data_OUT().parent().unwrap_or(std::path::Path::new("")).to_path_buf()) } else { std::fs::create_dir(&__data_OUT().parent().unwrap_or(std::path::Path::new("")).to_path_buf()) }; match __r { Ok(()) => (), Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (), Err(__e) => __xlate_raise("OSError", __e.to_string()) } };
        { let __s = &format!("{}{}", serde_json::to_string(&__global_values().lock().unwrap().clone().as_object().unwrap().values().cloned().collect::<Vec<serde_json::Value>>().iter().cloned().collect::<Vec<_>>()).unwrap(), "\n"); std::fs::write(&__data_OUT(), __s).unwrap(); __s.chars().count() as i64 };
        println!("wrote {} source strings to {}", __len(&__global_values().lock().unwrap().clone()), __data_OUT().display());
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
