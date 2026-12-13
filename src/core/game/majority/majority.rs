//! マジョリティ連想ゲームのお題バンクと集計ロジック（Discord 非依存）。
//!
//! お題に対して全員が答えを出し、同じ答えを書いた人数が多いほど得点。
//! 表記ゆれの吸収は v1 では「前後の空白を取り、英字を小文字にそろえる」
//! まで（曖昧なマッチはしない）。得点は同じ答えの人数（自分を含む）で、
//! 1人だけの答えは 0 点。

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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
fn __xlate_unicode_normalize(__form: &str, __s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    match __form {
        "NFC" => __s.nfc().collect(),
        "NFD" => __s.nfd().collect(),
        "NFKC" => __s.nfkc().collect(),
        "NFKD" => __s.nfkd().collect(),
        _ => __xlate_raise(
            "ValueError",
            format!("invalid normalization form {:?}", __form),
        ),
    }
}
fn __xlate_html_unescape(__s: &str) -> String {
    fn named(__name: &str) -> Option<&'static str> {
        Some(match __name {
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "quot" => "\"",
            "apos" => "'",
            "nbsp" => "\u{a0}",
            "copy" => "\u{a9}",
            "reg" => "\u{ae}",
            "trade" => "\u{2122}",
            "hellip" => "\u{2026}",
            "mdash" => "\u{2014}",
            "ndash" => "\u{2013}",
            "lsquo" => "\u{2018}",
            "rsquo" => "\u{2019}",
            "ldquo" => "\u{201c}",
            "rdquo" => "\u{201d}",
            "laquo" => "\u{ab}",
            "raquo" => "\u{bb}",
            "times" => "\u{d7}",
            "divide" => "\u{f7}",
            "plusmn" => "\u{b1}",
            "deg" => "\u{b0}",
            "micro" => "\u{b5}",
            "para" => "\u{b6}",
            "middot" => "\u{b7}",
            "bull" => "\u{2022}",
            "dagger" => "\u{2020}",
            "Dagger" => "\u{2021}",
            "permil" => "\u{2030}",
            "prime" => "\u{2032}",
            "Prime" => "\u{2033}",
            "euro" => "\u{20ac}",
            "pound" => "\u{a3}",
            "yen" => "\u{a5}",
            "cent" => "\u{a2}",
            "curren" => "\u{a4}",
            "sect" => "\u{a7}",
            "uml" => "\u{a8}",
            "ordf" => "\u{aa}",
            "ordm" => "\u{ba}",
            "iexcl" => "\u{a1}",
            "iquest" => "\u{bf}",
            "szlig" => "\u{df}",
            "agrave" => "\u{e0}",
            "aacute" => "\u{e1}",
            "acirc" => "\u{e2}",
            "atilde" => "\u{e3}",
            "auml" => "\u{e4}",
            "aring" => "\u{e5}",
            "aelig" => "\u{e6}",
            "ccedil" => "\u{e7}",
            "egrave" => "\u{e8}",
            "eacute" => "\u{e9}",
            "ecirc" => "\u{ea}",
            "euml" => "\u{eb}",
            "igrave" => "\u{ec}",
            "iacute" => "\u{ed}",
            "icirc" => "\u{ee}",
            "iuml" => "\u{ef}",
            "ntilde" => "\u{f1}",
            "ograve" => "\u{f2}",
            "oacute" => "\u{f3}",
            "ocirc" => "\u{f4}",
            "otilde" => "\u{f5}",
            "ouml" => "\u{f6}",
            "oslash" => "\u{f8}",
            "ugrave" => "\u{f9}",
            "uacute" => "\u{fa}",
            "ucirc" => "\u{fb}",
            "uuml" => "\u{fc}",
            "yacute" => "\u{fd}",
            "yuml" => "\u{ff}",
            "alpha" => "\u{3b1}",
            "beta" => "\u{3b2}",
            "gamma" => "\u{3b3}",
            "delta" => "\u{3b4}",
            "epsilon" => "\u{3b5}",
            "lambda" => "\u{3bb}",
            "mu" => "\u{3bc}",
            "pi" => "\u{3c0}",
            "sigma" => "\u{3c3}",
            "omega" => "\u{3c9}",
            "infin" => "\u{221e}",
            "ne" => "\u{2260}",
            "le" => "\u{2264}",
            "ge" => "\u{2265}",
            "minus" => "\u{2212}",
            "lowast" => "\u{2217}",
            "radic" => "\u{221a}",
            "prop" => "\u{221d}",
            "part" => "\u{2202}",
            "int" => "\u{222b}",
            "asymp" => "\u{2248}",
            "equiv" => "\u{2261}",
            "isin" => "\u{2208}",
            "notin" => "\u{2209}",
            "prod" => "\u{220f}",
            "sum" => "\u{2211}",
            "larr" => "\u{2190}",
            "uarr" => "\u{2191}",
            "rarr" => "\u{2192}",
            "darr" => "\u{2193}",
            "harr" => "\u{2194}",
            "spades" => "\u{2660}",
            "clubs" => "\u{2663}",
            "hearts" => "\u{2665}",
            "diams" => "\u{2666}",
            "check" => "\u{2713}",
            "cross" => "\u{2717}",
            "star" => "\u{2605}",
            "phone" => "\u{260e}",
            "female" => "\u{2640}",
            "male" => "\u{2642}",
            "music" => "\u{266b}",
            _ => return None,
        })
    }
    let mut __out = String::new();
    let mut __rest = __s;
    while let Some(__amp) = __rest.find('&') {
        __out.push_str(&__rest[..__amp]);
        let __tail = &__rest[__amp + 1..];
        let __semi = __tail.find(';').filter(|__i| *__i <= 32);
        match __semi {
            Some(__i) => {
                let __ent = &__tail[..__i];
                let __decoded: Option<String> = if let Some(__num) = __ent.strip_prefix('#') {
                    let __cp = if let Some(__hex) = __num.strip_prefix(['x', 'X']) {
                        u32::from_str_radix(__hex, 16).ok()
                    } else {
                        __num.parse::<u32>().ok()
                    };
                    __cp.and_then(char::from_u32).map(|__c| __c.to_string())
                } else {
                    named(__ent).map(|__v| __v.to_string())
                };
                match __decoded {
                    Some(__d) => {
                        __out.push_str(&__d);
                        __rest = &__tail[__i + 1..];
                    }
                    None => {
                        __out.push('&');
                        __rest = __tail;
                    }
                }
            }
            None => {
                __out.push('&');
                __rest = __tail;
            }
        }
    }
    __out.push_str(__rest);
    __out
}
fn __xlate_html_escape(__s: &str, __quote: bool) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '&' => __out.push_str("&amp;"),
            '<' => __out.push_str("&lt;"),
            '>' => __out.push_str("&gt;"),
            '"' if __quote => __out.push_str("&quot;"),
            '\'' if __quote => __out.push_str("&#x27;"),
            _ => __out.push(__c),
        }
    }
    __out
}

// import unicodedata (mapped)

pub const TOPICS: &[&str] = &[
    "赤い食べ物といえば？",
    "コンビニで買う飲み物といえば？",
    "動物園で一番人気の動物といえば？",
    "冬に食べたい鍋の具材といえば？",
    "学校の教科といえば？",
    "丸いものといえば？",
    "日本の都道府県といえば？",
    "誕生日ケーキに乗っているものといえば？",
    "雨の日に必要なものといえば？",
    "楽器といえば？",
    "スポーツといえば？",
    "黄色い果物といえば？",
    "朝ごはんの定番といえば？",
    "海の生き物といえば？",
    "四季の中で一番人気の季節は？",
    "カレーの辛さの好みは？",
    "文房具といえば？",
    "乗り物といえば？",
    "花といえば？",
    "甘いお菓子といえば？",
    "休みの日にすることといえば？",
    "色といえば？",
    "犬の名前で多そうなのは？",
    "魔法で使ってみたい能力といえば？",
    "寿司のネタといえば？",
];

pub fn normalize_answer(text: String) -> String {
    __xlate_unicode_normalize(&"NFKC", &format!("{}", text))
        .trim()
        .to_string()
        .to_lowercase()
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct MajoritySession {
    pub topics: Vec<Value>,
    pub players: Value,
    pub index: i64,
    pub answers: Value,
    pub finished: bool,
}
impl MajoritySession {
    pub fn __xlate_placeholder() -> Self {
        Self {
            topics: Vec::new(),
            players: serde_json::Value::Null,
            index: 0i64,
            answers: serde_json::Value::Null,
            finished: false,
        }
    }
    pub fn new(topics: Vec<Value>) -> Self {
        let mut __this = Self {
            topics: Vec::new(),
            players: serde_json::Value::Null,
            index: 0i64,
            answers: serde_json::Value::Null,
            finished: false,
        };
        __this.topics = topics.iter().cloned().collect::<Vec<_>>();
        __this.players = serde_json::Value::Object(vec![].into_iter().collect());
        __this.index = -1;
        __this.answers = serde_json::Value::Object(vec![].into_iter().collect());
        __this.finished = false;
        __this
    }
    pub fn add_player(&mut self, user_id: i64) -> bool {
        if self.players.get(&user_id).is_some() {
            return false;
        }
        self.players[user_id] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![(("score").to_string(), serde_json::to_value(&(0)).unwrap())]
                    .into_iter()
                    .collect(),
            )),
        )
        .unwrap();
        true
    }
    pub fn current_topic(&mut self) -> Option<Value> {
        if {
            let __cmp_0 = self.index;
            (0 <= __cmp_0) && (__cmp_0 < ((self.topics).len() as i64))
        } {
            return Some(__xlate_index(&self.topics, self.index as i64));
        }
        {
            None
        }
    }
    pub fn next_round(&mut self) -> Option<Value> {
        self.index += 1;
        self.answers = serde_json::Value::Object(vec![].into_iter().collect());
        if self.index >= ((self.topics).len() as i64) {
            self.finished = true;
            return { None };
        }
        self.current_topic().clone()
    }
    pub fn submit(&mut self, user_id: i64, answer: String) -> bool {
        if self.finished || self.current_topic().is_none() {
            return false;
        }
        if !(!(normalize_answer(answer)).is_empty()) {
            return false;
        }
        if self.answers.get(&user_id).is_some() {
            return false;
        }
        self.add_player(user_id);
        self.answers[user_id] = serde_json::to_value(&(format!("{}", answer))).unwrap();
        true
    }
    pub fn all_answered(&mut self) -> bool {
        __truthy(&(self.players)) && {
            let __v = (self.players);
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        }
        .all(|uid| self.answers.get(&(*uid)).is_some())
    }
    pub fn tally(&mut self) -> Value {
        let mut groups: Value = serde_json::Value::Object(vec![].into_iter().collect());
        for (uid, raw) in self.answers.as_object().unwrap().iter() {
            (groups)
                .as_object_mut()
                .unwrap()
                .entry(normalize_answer(raw))
                .or_insert(serde_json::Value::Array(vec![]))
                .clone()
                .push(uid);
        }
        let mut gained = serde_json::Value::Object(vec![].into_iter().collect());
        for uid in {
            let __v = (self.players);
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        } {
            let mut raw = __get(&self.answers, uid);
            if raw.is_none() {
                gained[uid] = serde_json::to_value(&(0)).unwrap();
                continue;
            }
            let mut count = __len(
                &(groups)
                    .get(normalize_answer(raw).as_str())
                    .unwrap_or_else(|| {
                        __xlate_raise("KeyError", format!("'{}'", normalize_answer(raw).as_str()))
                    })
                    .clone(),
            );
            let mut pts = if count >= 2 { count } else { 0 };
            ((self.players)
                .get((uid).as_str().unwrap_or(""))
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", uid)))
                .clone())
            .get("score")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "score")))
            .clone() += pts;
            gained[uid] = serde_json::to_value(&(pts)).unwrap();
        }
        serde_json::Value::Object(
            vec![
                (("groups").to_string(), (groups).clone()),
                (("gained").to_string(), (gained).clone()),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn standings(&mut self) -> Vec<Value> {
        let mut rows = self
            .players
            .as_object()
            .unwrap()
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<(String, serde_json::Value)>>()
            .iter()
            .filter_map(|__comp_item| {
                let (uid, e) = __comp_item.clone();
                Some((
                    uid,
                    (e).get("score")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "score")))
                        .clone(),
                ))
            })
            .collect::<Vec<_>>();
        {
            let mut __v = rows.clone();
            let __kf = |r| (-r[1 as usize], r[0 as usize]);
            __v.sort_by(|__a, __b| {
                __kf(__a)
                    .partial_cmp(&__kf(__b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if false {
                __v.reverse();
            }
            __v
        }
    }
    pub fn winners(&mut self) -> Vec<Value> {
        let mut rows = self.standings();
        if !(!(rows).is_empty())
            || (__xlate_index(&rows, 0 as i64))
                .get((1) as usize)
                .unwrap_or_else(|| {
                    __xlate_raise("IndexError", "list index out of range".to_string())
                })
                .clone()
                <= 0
        {
            return Vec::<serde_json::Value>::new();
        }
        let mut top = (__xlate_index(&rows, 0 as i64))
            .get((1) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone();
        rows.iter()
            .filter_map(|__comp_item| {
                let (uid, score) = __comp_item.clone();
                if score == top {
                    Some(uid)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    }
}

fn main() {}
