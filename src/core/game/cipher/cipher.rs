//! 「暗号バトル」（Decrypto 系のチーム対抗ワードゲーム）の純ロジックと単語バンク。
//!
//! ルール（AGO版）:
//! - 2チーム対抗。各チームは自分たちだけが知る4つの合言葉（番号1〜4）を持つ。
//! - 毎ラウンド、暗号担当が3つの数字のコード（1〜4から重複なし）を引き、
//!   各数字の合言葉を連想させるヒントを3つ出す。
//! - 相手チームはヒントの履歴からコードの傍受を試みる（初ラウンドは傍受なし）。
//! - 自チームの解読失敗が2回、または相手に2回傍受されると負け。
//! - 8ラウンドで決着しない場合は「傍受トークン−失敗トークン」の多い方の勝ち。
//!
//! 合言葉バンクは全て自作（商業作品の単語は使わない）。

use std::collections::HashMap;

use serde_json::Value;

fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
    }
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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}

// UNIMPLEMENTED: import `itertools` has no Rust mapping (core/game/cipher/cipher.py:14:0)

// import random (mapped)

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
    "パイナップル",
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
    "いるか",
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
    "ゆめ",
    "ピアノ",
    "ギター",
    "たいこ",
    "フルート",
    "バイオリン",
    "トランペット",
    "ハーモニカ",
    "タンバリン",
    "オルガン",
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
    "スープ",
    "みそ汁",
    "サラダ",
    "オムライス",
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
    "歌",
    "映画",
    "写真",
    "手紙",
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

pub const MAX_ROUNDS: i64 = 8;

pub const LOSE_TOKENS: i64 = 2;

// UNIMPLEMENTED: function `code_label` has unannotated parameter(s): code (core/game/cipher/cipher.py:42:0)

pub struct CipherGame {
    pub teams: Option<Value>,
    pub keywords: Option<Value>,
    pub rng: Option<Value>,
    pub round_index: i64,
    pub codes: Option<Value>,
    pub hints: HashMap<i64, Vec<String>>,
    pub intercepts: Value,
    pub decodes: Value,
    pub intercept_tokens: Vec<i64>,
    pub miscom_tokens: Vec<i64>,
    pub history: Value,
    pub winner: Option<i64>,
    pub phase: String,
}
impl CipherGame {
    pub fn new(teams: Vec<Vec<i64>>, keywords: HashMap<i64, Vec<String>>, rng: Value) -> Self {
        let mut __this = Self {
            teams: None,
            keywords: None,
            rng: None,
            round_index: 0i64,
            codes: None,
            hints: std::collections::HashMap::new(),
            intercepts: serde_json::Value::Null,
            decodes: serde_json::Value::Null,
            intercept_tokens: Vec::new(),
            miscom_tokens: Vec::new(),
            history: serde_json::Value::Null,
            winner: None,
            phase: String::new(),
        };
        if ((teams).len() as i64) != 2 || teams.iter().any(|t| ((*t).len() as i64) < 2) {
            __xlate_raise("ValueError", format!("{}", "2チーム・各2名以上が必要です"));
        }
        __this.teams = Some(serde_json::json!(teams
            .iter()
            .map(|t| *t.iter().cloned().collect::<Vec<_>>())
            .collect::<Vec<_>>()));
        __this.keywords = Some(serde_json::json!((0, 1)
            .into_iter()
            .map(|i| (
                i,
                keywords
                    .get(&i)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", i)))
                    .clone()
                    .into_iter()
                    .collect::<Vec<_>>()
            ))
            .collect::<std::collections::HashMap<_, _>>()));
        __this.rng = Some(serde_json::json!(if rng.is_some() { rng } else { random }));
        __this.round_index = -1;
        __this.codes = Some(serde_json::json!({}));
        __this.hints = HashMap::new();
        __this.intercepts = serde_json::json!({});
        __this.decodes = serde_json::json!({});
        __this.intercept_tokens = vec![0, 0];
        __this.miscom_tokens = vec![0, 0];
        __this.history = serde_json::json!({ 0: vec![], 1: vec![] });
        __this.winner = None;
        __this.phase = "hints".to_string();
        __this
    }
    pub fn team_of(&mut self, user_id: i64) -> Option<i64> {
        for (i, team) in self
            .teams
            .into_iter()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            if team.contains(&user_id) {
                return Some(i);
            }
        }
        None
    }
    pub fn finished(&mut self) -> bool {
        self.winner.is_some()
    }
    pub fn encryptor(&mut self, team: i64) -> i64 {
        self.teams[team as usize]
            [__pymod(self.round_index, ((self.teams[team as usize]).len() as i64)) as usize]
    }
    pub fn start_round(&mut self) -> bool {
        if self.finished() {
            return false;
        }
        self.round_index += 1;
        if self.round_index >= MAX_ROUNDS {
            self._finish_by_score();
            return false;
        }
        self.codes = Some(serde_json::json!((0, 1)
            .into_iter()
            .map(|t| (
                t,
                self.rng
                    .sample(vec![1, 2, 3, 4], 3)
                    .into_iter()
                    .collect::<Vec<_>>()
            ))
            .collect::<std::collections::HashMap<_, _>>()));
        self.hints = HashMap::new();
        self.intercepts = serde_json::json!({});
        self.decodes = serde_json::json!({});
        self.phase = "hints".to_string();
        true
    }
    pub fn submit_hints(&mut self, team: i64, user_id: i64, hints: Vec<String>) -> bool {
        if self.phase.as_str() != "hints" || self.hints.contains_key(&team) {
            return false;
        }
        if user_id != self.encryptor(team) {
            return false;
        }
        let mut cleaned = hints
            .iter()
            .map(|h| {
                format!("{}", {
                    let __v = (*h).clone();
                    if !__v.is_empty() {
                        __v
                    } else {
                        ""
                    }
                })
                .trim()
                .to_string()
            })
            .collect::<Vec<_>>();
        if ((cleaned).len() as i64) != 3 || cleaned.iter().any(|h| !(!(*h).is_empty())) {
            return false;
        }
        self.hints.insert(team, cleaned);
        if ((self.hints).len() as i64) == 2 {
            self.phase = "guesses".to_string();
        }
        true
    }
    pub fn all_hints_in(&mut self) -> bool {
        ((self.hints).len() as i64) == 2
    }
    pub fn submit_intercept<__T0, __T1, __T2>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
    ) -> bool {
        todo!("UNIMPLEMENTED: method `submit_intercept` has unannotated parameter `code`")
    }
    pub fn submit_decode<__T0, __T1, __T2>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
    ) -> bool {
        todo!("UNIMPLEMENTED: method `submit_decode` has unannotated parameter `code`")
    }
    pub fn guesses_complete(&mut self) -> bool {
        if __len(&self.decodes) < 2 {
            return false;
        }
        if self.round_index > 0 && __len(&self.intercepts) < 2 {
            return false;
        }
        true
    }
    pub fn resolve_round(&mut self) {
        todo!("UNIMPLEMENTED: method `resolve_round` return type annotation has no Rust equivalent")
    }
    pub fn _team_lost(&mut self, team: i64) -> bool {
        __xlate_index(&self.miscom_tokens, team as i64) >= LOSE_TOKENS
            || __xlate_index(&self.intercept_tokens, 1 - team as i64) >= LOSE_TOKENS
    }
    pub fn _check_end(&mut self) {
        let mut lost = (0, 1)
            .into_iter()
            .map(|t| self._team_lost(t))
            .collect::<Vec<_>>();
        if __xlate_index(&lost, 0 as i64) && __xlate_index(&lost, 1 as i64) {
            self.winner = Some(-1);
        } else if __xlate_index(&lost, 0 as i64) {
            self.winner = Some(1);
        } else if __xlate_index(&lost, 1 as i64) {
            self.winner = Some(0);
        } else if self.round_index >= MAX_ROUNDS - 1 {
            self._finish_by_score();
        }
    }
    pub fn _finish_by_score(&mut self) {
        let mut scores = (0, 1)
            .into_iter()
            .map(|t| {
                __xlate_index(&self.intercept_tokens, t as i64)
                    - __xlate_index(&self.miscom_tokens, t as i64)
            })
            .collect::<Vec<_>>();
        if __xlate_index(&scores, 0 as i64) == __xlate_index(&scores, 1 as i64) {
            self.winner = Some(-1);
        } else {
            self.winner = Some(
                if __xlate_index(&scores, 0 as i64) > __xlate_index(&scores, 1 as i64) {
                    0
                } else {
                    1
                },
            );
        }
        self.phase = "done".to_string();
    }
    pub fn hints_by_slot(&mut self, team: i64) -> HashMap<i64, Vec<String>> {
        let mut slots: HashMap<i64, Vec<String>> =
            HashMap::from([(1, vec![]), (2, vec![]), (3, vec![]), (4, vec![])]);
        for entry in self
            .history
            .get(team as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone()
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
        {
            for (digit, hint) in entry
                .get("code")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "code")))
                .clone()
                .as_array()
                .into_iter()
                .flat_map(|__a| __a.iter().cloned())
                .zip(
                    entry
                        .get("hints")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hints")))
                        .clone()
                        .as_array()
                        .into_iter()
                        .flat_map(|__a| __a.iter().cloned()),
                )
                .map(|(__a, __b)| (__a.clone(), __b.clone()))
                .collect::<Vec<_>>()
            {
                slots
                    .get(&digit)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", digit)))
                    .clone()
                    .push(hint);
            }
        }
        slots
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ALL_CODES = itertools
            .permutations((1, 2, 3, 4), 3)
            .into_iter()
            .collect::<Vec<_>>();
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
