//! 「ひとことヒント」（Just One 系の協力ワードゲーム）の純ロジックとお題バンク。
//!
//! ルール（AGO版）:
//! - 回答者1人以外がお題を見て、1単語だけのヒントを出す。
//! - 完全に一致したヒント（正規化後に同値）は回答者に見せる前に消える。
//! - 残ったヒントだけで回答者が当てれば成功。ラウンド数ぶん繰り返し成功数を競う。
//!
//! お題・ヒントのデータは全て自作バンク（商業作品のお題は使わない）。

use std::collections::HashMap;

use serde_json::Value;

fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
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

pub const WORDS: &[&str] = &[
    "りんご",
    "バナナ",
    "みかん",
    "ぶどう",
    "もも",
    "すいか",
    "メロン",
    "いちご",
    "レモン",
    "さくらんぼ",
    "ねこ",
    "いぬ",
    "うさぎ",
    "パンダ",
    "ペンギン",
    "ライオン",
    "ぞう",
    "きりん",
    "さる",
    "くま",
    "とり",
    "さかな",
    "かめ",
    "へび",
    "かえる",
    "ちょう",
    "とんぼ",
    "あり",
    "はち",
    "くも",
    "がっこう",
    "びょういん",
    "えき",
    "くうこう",
    "としょかん",
    "こうえん",
    "うみ",
    "やま",
    "かわ",
    "もり",
    "たいよう",
    "つき",
    "ほし",
    "ゆき",
    "あめ",
    "そら",
    "かぜ",
    "なみ",
    "ひかり",
    "かげ",
    "ピアノ",
    "ギター",
    "たいこ",
    "フルート",
    "バイオリン",
    "トランペット",
    "ハーモニカ",
    "タンバリン",
    "カスタネット",
    "木琴",
    "サッカー",
    "野球",
    "テニス",
    "水泳",
    "スキー",
    "ボクシング",
    "柔道",
    "剣道",
    "マラソン",
    "卓球",
    "カレー",
    "ラーメン",
    "すし",
    "ピザ",
    "ハンバーガー",
    "パンケーキ",
    "プリン",
    "アイス",
    "チョコ",
    "クッキー",
    "コーヒー",
    "お茶",
    "ジュース",
    "ミルク",
    "ワイン",
    "ビール",
    "水",
    "ソーダ",
    "スープ",
    "みそ汁",
    "傘",
    "時計",
    "眼鏡",
    "帽子",
    "靴",
    "鞄",
    "鍵",
    "本",
    "鉛筆",
    "消しゴム",
    "車",
    "電車",
    "飛行機",
    "船",
    "自転車",
    "バス",
    "バイク",
    "ロケット",
    "気球",
    "ヘリコプター",
    "春",
    "夏",
    "秋",
    "冬",
    "朝",
    "夜",
    "夢",
    "歌",
    "映画",
    "写真",
    "医者",
    "先生",
    "警察",
    "消防士",
    "料理人",
    "歌手",
    "画家",
    "農家",
    "漁師",
    "大工",
    "東京",
    "大阪",
    "京都",
    "北海道",
    "沖縄",
    "富士山",
    "桜",
    "紅葉",
    "雪だるま",
    "花火",
    "誕生日",
    "結婚",
    "卒業",
    "旅行",
    "祭り",
    "運動会",
    "試験",
    "仕事",
    "休日",
    "約束",
    "笑顔",
    "涙",
    "怒り",
    "驚き",
    "眠気",
    "空腹",
    "勇気",
    "優しさ",
    "秘密",
    "宝物",
];

pub const ROUNDS_DEFAULT: i64 = 5;

pub fn normalize(text: String) -> String {
    __xlate_unicode_normalize(
        &"NFKC",
        &format!("{}", {
            let __v = (text).clone();
            if !(__v).is_empty() {
                __v
            } else {
                "".to_string()
            }
        }),
    )
    .replace(&" ", &"")
    .replace(&"　", &"")
    .trim()
    .to_string()
    .to_lowercase()
}

pub fn eliminate_duplicates(hints: &Value) -> (Value, Vec<Value>) {
    let mut groups: HashMap<String, Vec<Value>> = HashMap::new();
    for (uid, hint) in hints.as_object().unwrap().iter() {
        groups
            .entry(normalize(hint))
            .or_insert({
                let __src: Vec<String> = (vec![]);
                __src
                    .into_iter()
                    .map(|__x| serde_json::to_value(&(__x)).unwrap())
                    .collect::<Vec<Value>>()
            })
            .clone()
            .push(serde_json::Value::String((uid).to_string()));
    }
    let mut kept = serde_json::Value::Object(
        hints
            .as_object()
            .unwrap()
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<(String, serde_json::Value)>>()
            .iter()
            .filter_map(|__comp_item| {
                let (uid, hint) = __comp_item.clone();
                if ((groups
                    .get(&normalize(__str_of(&(hint))))
                    .unwrap_or_else(|| {
                        __xlate_raise("KeyError", format!("{:?}", normalize(__str_of(&(hint)))))
                    })
                    .clone())
                .len() as i64)
                    == 1
                {
                    Some((uid, (hint).clone()))
                } else {
                    None
                }
            })
            .collect::<serde_json::Map<_, _>>(),
    );
    let mut removed =
        todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
    (kept, removed)
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct JustOneSession {
    pub players: Vec<i64>,
    pub words: Vec<String>,
    pub round_index: i64,
    pub successes: i64,
    pub hints: HashMap<i64, String>,
    pub guess: Option<String>,
}
impl JustOneSession {
    pub fn __xlate_placeholder() -> Self {
        Self {
            players: Vec::new(),
            words: Vec::new(),
            round_index: 0i64,
            successes: 0i64,
            hints: std::collections::HashMap::new(),
            guess: None,
        }
    }
    pub fn new(players: Vec<i64>, words: Vec<String>) -> Self {
        let mut __this = Self {
            players: Vec::new(),
            words: Vec::new(),
            round_index: 0i64,
            successes: 0i64,
            hints: std::collections::HashMap::new(),
            guess: None,
        };
        if ((players).len() as i64) < 3 {
            __xlate_raise("ValueError", format!("{}", "3人以上必要です"));
        }
        __this.players = players.iter().cloned().collect::<Vec<_>>();
        __this.words = words.iter().cloned().collect::<Vec<_>>();
        __this.round_index = -1;
        __this.successes = 0;
        __this.hints = HashMap::new();
        __this.guess = None;
        __this
    }
    pub fn guesser(&mut self) -> i64 {
        __xlate_index(
            &self.players,
            __pymod(self.round_index, ((self.players).len() as i64)) as i64,
        )
    }
    pub fn word(&mut self) -> String {
        __xlate_index(&self.words, self.round_index as i64)
    }
    pub fn finished(&mut self) -> bool {
        self.round_index >= ((self.words).len() as i64)
    }
    pub fn next_round(&mut self) -> Option<String> {
        self.round_index += 1;
        self.hints = HashMap::new();
        self.guess = None;
        if self.finished() {
            return { None };
        }
        Some(self.word())
    }
    pub fn submit_hint(&mut self, user_id: i64, mut hint: String) -> bool {
        if self.finished() || user_id == self.guesser() || !self.players.contains(&(user_id)) {
            return false;
        }
        hint = format!("{}", {
            let __v = (hint).clone();
            if !(__v).is_empty() {
                __v
            } else {
                "".to_string()
            }
        })
        .trim()
        .to_string();
        if !(!(hint).is_empty()) || self.hints.contains_key(&user_id) {
            return false;
        }
        if hint
            .chars()
            .map(|__c| __c.to_string())
            .any(|ch| (!(*ch).is_empty() && (*ch).chars().all(|__c| __c.is_whitespace())))
        {
            return false;
        }
        self.hints.insert(user_id, hint);
        true
    }
    pub fn all_hints_in(&mut self) -> bool {
        ((self.hints).len() as i64) >= ((self.players).len() as i64) - 1
    }
    pub fn kept_hints(&mut self) -> (Value, Vec<Value>) {
        eliminate_duplicates(self.hints)
    }
    pub fn answer(&mut self, text: String) -> bool {
        self.guess = Some(format!("{}", {
            let __v = (text).clone();
            if !(__v).is_empty() {
                __v
            } else {
                "".to_string()
            }
        }));
        let mut ok = normalize((self.guess).unwrap()) == normalize(self.word());
        if ok {
            self.successes += 1;
        }
        ok
    }
}

fn main() {}
