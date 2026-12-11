//! GDELT DOC 2.0 API からのニュース取得と解析。
//!
//! 取得元は GDELT Project（世界のニュースメディアを収集したオープンデータ）。
//! 利用条件（https://www.gdeltproject.org/about.html#termsofuse）:
//! データは無償・無制限に利用でき、再配布・再公開も認められる。条件は
//! 出典（GDELT Project）の明記とサイトへのリンクのみで、API キーは不要。
//! 投稿メッセージには毎回この出典表記を入れる（cog.format_post）。
//!
//! NHK をはじめ国内メディア各社の RSS は「プログラムによる再配信」を
//! 認めていないため使わない（2026-11-13 に公式の利用条件で確認）。

use std::collections::HashMap;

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
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        if lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
}

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `xml.etree.ElementTree` has no Rust mapping (core/general/news/feeds.py:17:0)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `email.utils` has no Rust mapping (core/general/news/feeds.py:20:0)

// UNIMPLEMENTED: import `urllib.parse` has no Rust mapping (core/general/news/feeds.py:21:0)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/news/feeds.py:23:0)

pub const API_URL: &str = "https://api.gdeltproject.org/api/v2/doc/doc";

pub const SITE_URL: &str = "https://www.gdeltproject.org/";

pub fn __data_TOPICS() -> &'static HashMap<String, (String, String)> {
    static DATA: std::sync::OnceLock<HashMap<String, (String, String)>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::from([("top", ("日本のニュース", "sourcecountry:JA sourcelang:japanese")), ("politics", ("政治", "(politics OR government OR election OR parliament OR diplomacy) sourcelang:japanese")), ("business", ("経済", "(economy OR market OR stocks OR trade OR inflation) sourcelang:japanese")), ("world", ("国際", "(summit OR \"foreign minister\" OR ukraine OR \"middle east\" OR nato OR \"un security council\") sourcelang:japanese")), ("sports", ("スポーツ", "(baseball OR soccer OR olympics OR \"world cup\" OR tennis) sourcelang:japanese")), ("disaster", ("防災", "(earthquake OR typhoon OR tsunami OR flood OR evacuation) sourcecountry:JA sourcelang:japanese"))]))
}

// UNIMPLEMENTED: class RateLimited: inheritance from Exception is not supported in v1 (core/general/news/feeds.py:54:0)

pub const USER_AGENT: &str = "AGOBOT news notifier (+https://agobot.app)";

pub const MAX_RECORDS: i64 = 25;

pub const TIMESPAN: &str = "24h";

pub struct NewsItem {}
impl NewsItem {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/news/feeds.py:70:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/news/feeds.py:71:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/news/feeds.py:72:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/news/feeds.py:73:4)
}

pub fn build_url(topic_key: String) -> String {
    let (mut _label, mut query) = __data_TOPICS()
        .get(&topic_key)
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", topic_key)))
        .clone();
    let mut params = serde_json::json!({ "query": query, "mode": "ArtList", "format": "json", "maxrecords": format!("{}", MAX_RECORDS), "sort": "datedesc", "timespan": TIMESPAN });
    format!("{}?{}", API_URL, urlencode(params))
}

// UNIMPLEMENTED: function _parse_seendate: return type annotation has no Rust equivalent in v1 (core/general/news/feeds.py:89:0)

pub fn parse_doc(text: String, topic_key: String, limit: i64) -> Vec<NewsItem> {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (data) escape into enclosing scope (core/general/news/feeds.py:103:4)
    let mut articles = if data.is_object() {
        data.get("articles")
    } else {
        ()
    };
    if !(articles.is_array()) {
        return vec![];
    }
    let mut items: Vec<NewsItem> = vec![];
    // UNIMPLEMENTED: annotated assignment `seen_links` has an unsupported type annotation (core/general/news/feeds.py:113:4)
    for entry in articles {
        if !(entry.is_object()) {
            continue;
        }
        let mut title = (if entry.get("title") || !"".is_empty() {
            "True"
        } else {
            "False"
        })
        .to_string()
        .trim()
        .to_string();
        let mut link = (if entry.get("url") || !"".is_empty() {
            "True"
        } else {
            "False"
        })
        .to_string()
        .trim()
        .to_string();
        if !(!title.is_empty()) || !(!link.is_empty()) || seen_links.contains(&link) {
            continue;
        }
        seen_links.add(link);
        items.push(NewsItem::new());
        if (items.len() as i64) >= limit {
            break;
        }
    }
    items
}

// UNIMPLEMENTED: function `fetch_feed` has unannotated parameter(s): session (core/general/news/feeds.py:130:0)

pub fn select_new(
    items: Vec<NewsItem>,
    seen_links: Vec<String>,
    cap: i64,
) -> (Vec<NewsItem>, bool) {
    if !(!seen_links.is_empty()) {
        return (vec![], true);
    }
    let mut seen = set(seen_links);
    let mut fresh = items
        .iter()
        .filter(|item| !seen.contains(&(**item).link))
        .map(|item| *item)
        .collect();
    fresh.reverse();
    if (fresh.len() as i64) > cap {
        fresh = fresh[todo!("UNIMPLEMENTED: expression Slice is not supported in v1")];
    }
    (fresh, false)
}

pub const ATOM_NS: &str = "{http://www.w3.org/2005/Atom}";

pub const CUSTOM_FETCH_LIMIT: i64 = 25;

// UNIMPLEMENTED: function `_child_text` has unannotated parameter(s): elem (core/general/news/feeds.py:179:0)

// UNIMPLEMENTED: function _parse_rfc822_date: return type annotation has no Rust equivalent in v1 (core/general/news/feeds.py:186:0)

// UNIMPLEMENTED: function _parse_iso_date: return type annotation has no Rust equivalent in v1 (core/general/news/feeds.py:198:0)

pub fn parse_feed_xml(text: String, limit: i64) -> Vec<NewsItem> {
    // UNIMPLEMENTED: except handler for unmodeled exception `ET.ParseError` is unsupported (inheritance hierarchy cannot be verified statically) (core/general/news/feeds.py:219:4)
    let mut items: Vec<NewsItem> = vec![];
    if root.tag.endswith("}feed") || root.tag == "feed" {
        for entry in root.findall(format!("{}entry", ATOM_NS)) {
            let mut title = _child_text(entry, format!("{}title", ATOM_NS));
            let mut link = "";
            for link_elem in entry.findall(format!("{}link", ATOM_NS)) {
                let mut rel = link_elem.get("rel") || !"alternate".is_empty();
                if rel == "alternate" && link_elem.get("href") {
                    link = link_elem.get("href", "").strip();
                    break;
                }
            }
            if !(!link.is_empty()) {
                let mut first = entry.find(format!("{}link", ATOM_NS));
                if first.is_some() {
                    link = first.get("href") || !"".is_empty().strip();
                }
            }
            let mut published = !_child_text(entry, format!("{}published", ATOM_NS)).is_empty()
                || !_child_text(entry, format!("{}updated", ATOM_NS)).is_empty();
            if !title.is_empty() && !link.is_empty() {
                items.push(NewsItem::new());
            }
            if (items.len() as i64) >= limit {
                break;
            }
        }
        return items;
    }
    let mut channel = root.find("channel");
    if channel.is_none() {
        return vec![];
    }
    for entry in channel.findall("item") {
        let mut title = _child_text(entry, "title".to_string());
        let mut link = _child_text(entry, "link".to_string());
        if !(!link.is_empty()) {
            let mut guid = entry.find("guid");
            if guid.is_some() && guid.get("isPermaLink") != "false" {
                link = guid.text || !"".is_empty().strip();
            }
        }
        let mut published = _child_text(entry, "pubDate".to_string());
        if !title.is_empty() && !link.is_empty() {
            items.push(NewsItem::new());
        }
        if (items.len() as i64) >= limit {
            break;
        }
    }
    let mut dated = items
        .iter()
        .filter(|item| (**item).published.is_some())
        .map(|item| *item)
        .collect();
    let mut undated = items
        .iter()
        .filter(|item| (**item).published.is_none())
        .map(|item| *item)
        .collect();
    dated.sort();
    dated + undated
}

// UNIMPLEMENTED: function `fetch_custom_feed` has unannotated parameter(s): session (core/general/news/feeds.py:271:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new(&format!("{}", "cogs.news"));
        let mut FETCH_TIMEOUT = aiohttp.ClientTimeout();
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
