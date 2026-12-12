//! 「ひとことヒント」（Just One 系の協力ワードゲーム）の純ロジックとお題バンク。
//!
//! ルール（AGO版）:
//! - 回答者1人以外がお題を見て、1単語だけのヒントを出す。
//! - 完全に一致したヒント（正規化後に同値）は回答者に見せる前に消える。
//! - 残ったヒントだけで回答者が当てれば成功。ラウンド数ぶん繰り返し成功数を競う。
//!
//! お題・ヒントのデータは全て自作バンク（商業作品のお題は使わない）。

use std::collections::HashMap;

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

// UNIMPLEMENTED: import `unicodedata` has no Rust mapping (core/game/justone/justone.py:11:0)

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
    unicodedata
        .normalize(
            "NFKC",
            format!("{}", {
                let __v = (text).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    ""
                }
            }),
        )
        .replace(" ", "")
        .replace("　", "")
        .strip()
        .lower()
}

// UNIMPLEMENTED: function `eliminate_duplicates` has unannotated parameter(s): hints (core/game/justone/justone.py:40:0)

#[derive(Debug)]
pub struct JustOneSession {
    pub players: Vec<i64>,
    pub words: Vec<String>,
    pub round_index: i64,
    pub successes: i64,
    pub hints: HashMap<i64, String>,
    pub guess: Option<String>,
}
impl JustOneSession {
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
            return None;
        }
        Some(self.word())
    }
    pub fn submit_hint(&mut self, user_id: i64, hint: String) -> bool {
        if self.finished() || user_id == self.guesser() || !self.players.contains(&user_id) {
            return false;
        }
        hint = format!("{}", {
            let __v = (hint).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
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
            .any(|ch| (!*ch.is_empty() && *ch.chars().all(|__c| __c.is_whitespace())))
        {
            return false;
        }
        self.hints.insert(user_id, hint);
        true
    }
    pub fn all_hints_in(&mut self) -> bool {
        ((self.hints).len() as i64) >= ((self.players).len() as i64) - 1
    }
    pub fn kept_hints(&mut self) {
        todo!("UNIMPLEMENTED: method `kept_hints` return type annotation has no Rust equivalent")
    }
    pub fn answer(&mut self, text: String) -> bool {
        self.guess = Some(format!("{}", {
            let __v = (text).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        }));
        let mut ok = normalize(self.guess) == normalize(self.word());
        if ok {
            self.successes += 1;
        }
        ok
    }
}

fn main() {}
