//! WORLD BOX Python 側サポート状態表示とバックアップ対象名前空間のテスト。

use std::collections::HashSet;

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

// UNIMPLEMENTED: import `ast` has no Rust mapping (tests/test_support_worldbox_state.py:5:0)

// UNIMPLEMENTED: import `importlib.util` has no Rust mapping (tests/test_support_worldbox_state.py:6:0)

// import re (mapped)

// import pathlib (mapped)

pub fn __data_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::env::current_exe().unwrap().parent().unwrap_or(std::path::Path::new("")).to_path_buf().parent().unwrap_or(std::path::Path::new("")).to_path_buf())
}

// UNIMPLEMENTED: return type of `_load_state_module` cannot be determined uniquely from its return statements (tests/test_support_worldbox_state.py:13:0)

pub fn _backup_namespaces() -> Vec<String> {
    let mut tree = ast.parse(std::fs::read_to_string(&__data_ROOT().join("tools").join("worldbox_backup.py")).unwrap());
    for node in tree.body {
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            for target in node.targets {
                if (todo!("UNIMPLEMENTED: isinstance target/class is not statically known") && target.id == "NAMESPACES") {
                    return ast.literal_eval(node.value);
                }
            }
        }
    }
    __xlate_raise("AssertionError", format!("{}", "NAMESPACES not found in tools/worldbox_backup.py"));
}

pub fn test_role_names_includes_teleporter() {
    let mut st = _load_state_module();
    if !(st.ROLE_NAMES["teleporter"] == "テレポーター") { __xlate_raise("AssertionError", String::new()); }
    let mut lines = st.build_state_lines();
    let mut text = lines.join("\n");
    if !(text.contains("残高: 1,500 コイン")) { __xlate_raise("AssertionError", String::new()); }
    if !(text.contains("役職 テレポーター（熟練ランク 3）")) { __xlate_raise("AssertionError", String::new()); }
    if !(text.contains("現在地: world (10.5, -4.5)")) { __xlate_raise("AssertionError", String::new()); }
    if !(text.contains("所属ユニオン: AGO国（国民）")) { __xlate_raise("AssertionError", String::new()); }
}

pub fn test_build_state_lines_fallbacks() {
    let mut st = _load_state_module();
    let mut no_prof = st.build_state_lines();
    if !(no_prof.into_iter().any(|line| line.contains(&"取得できませんでした"))) { __xlate_raise("AssertionError", String::new()); }
    if !(no_prof.into_iter().any(|line| line.contains(&"未プレイ"))) { __xlate_raise("AssertionError", String::new()); }
    let mut with_save = st.build_state_lines();
    let mut joined = with_save.join("\n");
    if !(joined.contains("最終位置: lobby (28.5, 32.5)")) { __xlate_raise("AssertionError", String::new()); }
    if !(joined.contains("所属ユニオン: なし")) { __xlate_raise("AssertionError", String::new()); }
}

pub fn test_backup_namespaces_cover_all_live_stores() {
    let mut namespaces = _backup_namespaces();
    if !(!namespaces.contains(&("worldbox_war".to_string()))) { __xlate_raise("AssertionError", String::new()); }
    if !(((namespaces).len() as i64) == ((namespaces.iter().cloned().collect::<std::collections::HashSet<_>>()).len() as i64)) { __xlate_raise("AssertionError", String::new()); }
    if !(namespaces == { let mut __v = namespaces.clone(); let __rev = false; __v.sort_by(|__a, __b| { let __o = __a.cmp(__b); if __rev { __o.reverse() } else { __o } }); __v }) { __xlate_raise("AssertionError", String::new()); }
    let mut ns_def_re = __XlatePattern::new(&"(?:NAMESPACE|NS)\\s*=\\s*\"(worldbox_[a-z0-9_]+)\"");
    let mut expected = std::collections::HashSet::new();
    for p in __xlate_glob(&__data_ROOT().join("web").join("lib").join("worldbox"), &"*.ts", false).iter().cloned() {
        expected.extend(ns_def_re.findall(&std::fs::read_to_string(&p).unwrap()).iter().cloned());
    }
    expected.extend(ns_def_re.findall(&std::fs::read_to_string(&__data_ROOT().join("web").join("app").join("api").join("worldbox").join("plaza").join("route.ts")).unwrap()).iter().cloned());
    let mut missing = { let mut __v = (expected).difference(&(namespaces.iter().cloned().collect::<std::collections::HashSet<_>>())).cloned().collect::<std::collections::HashSet<_>>().iter().cloned().collect::<Vec<_>>(); let __rev = false; __v.sort_by(|__a, __b| { let __o = __a.cmp(__b); if __rev { __o.reverse() } else { __o } }); __v };
    if !(!(!(missing).is_empty())) { __xlate_raise("AssertionError", format!("{}", format!("missing namespaces in worldbox_backup.py: {}", missing))); }
}

fn main() {}
