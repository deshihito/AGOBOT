//! 「潜入者」（Insider 系の正体隠匿・質問推理ゲーム）の純ロジックとお題バンク。
//!
//! ルール（AGO版）:
//! - マスター1人だけがお題を知り、質問への「はい/いいえ/関係ない」に答える。
//! - 参加者のうち1人（潜入者）も密かにお題を知っていて、バレないよう誘導する。
//! - 誰かがお題を当てたら投票フェーズ: 潜入者だと思う人に投票し、
//!   当てれば市民の勝ち、外せば（同票も）潜入者の勝ち。
//! - 制限は時間ではなく「マスターの回答回数」制（Discord向け適応。既定40回）。
//!   回答を使い切ってもお題が出なければ潜入者の勝ち。
//!
//! お題は全て自作バンク。

use std::collections::HashMap;

use serde_json::Value;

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

// import random (mapped)

// UNIMPLEMENTED: import `unicodedata` has no Rust mapping (core/game/insider/insider.py:15:0)

pub const TOPICS: &[&str] = &[
    "りんご",
    "自転車",
    "飛行機",
    "図書館",
    "花火大会",
    "雪だるま",
    "ラーメン",
    "サッカー",
    "ピアノ",
    "猫",
    "温泉",
    "キャンプ",
    "結婚式",
    "誕生日",
    "卒業式",
    "運動会",
    "映画館",
    "遊園地",
    "水族館",
    "動物園",
    "博物館",
    "駅",
    "空港",
    "港",
    "山",
    "海",
    "川",
    "森",
    "砂漠",
    "島",
    "星",
    "月",
    "傘",
    "眼鏡",
    "時計",
    "鍵",
    "椅子",
    "ベッド",
    "冷蔵庫",
    "洗濯機",
    "医者",
    "先生",
    "警察官",
    "消防士",
    "料理人",
    "歌手",
    "画家",
    "農家",
    "桜",
    "紅葉",
    "雪",
    "雨",
    "虹",
    "雷",
    "風",
    "雲",
    "寿司",
    "カレー",
    "パン",
    "ケーキ",
    "アイスクリーム",
    "チョコレート",
    "コーヒー",
    "お茶",
    "野球",
    "テニス",
    "水泳",
    "スキー",
    "ボードゲーム",
    "将棋",
    "ギター",
    "ダンス",
    "東京タワー",
    "富士山",
    "桜島",
    "沖縄",
    "北海道",
    "京都",
    "大阪",
    "名古屋",
    "電車",
    "バス",
    "船",
    "ロケット",
    "気球",
    "エレベーター",
    "階段",
    "橋",
];

pub const QUESTION_LIMIT: i64 = 40;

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

pub struct InsiderGame {
    pub players: Option<Value>,
    pub topic: Option<Value>,
    pub question_limit: i64,
    pub answers_used: i64,
    pub phase: String,
    pub guesser: Option<i64>,
    pub votes: HashMap<i64, i64>,
    pub result: Option<String>,
}
impl InsiderGame {
    pub fn new(players: Vec<i64>, topic: Option<String>, rng: Value, question_limit: i64) -> Self {
        let mut __this = Self {
            players: None,
            topic: None,
            question_limit: 0i64,
            answers_used: 0i64,
            phase: String::new(),
            guesser: None,
            votes: std::collections::HashMap::new(),
            result: None,
        };
        if ((players).len() as i64) < 4 {
            __xlate_raise("ValueError", format!("{}", "4人以上必要です"));
        }
        __this.players = Some(serde_json::json!(players
            .iter()
            .cloned()
            .collect::<Vec<_>>()));
        rng = __truthy(&rng) || random.Random();
        __this.topic = Some(serde_json::json!((topic).is_some() || rng.choice(TOPICS)));
        // UNIMPLEMENTED: assignment target is unsupported (core/game/insider/insider.py:46:8)
        __this.question_limit = question_limit;
        __this.answers_used = 0;
        __this.phase = "question".to_string();
        __this.guesser = None;
        __this.votes = HashMap::new();
        __this.result = None;
        __this
    }
    pub fn citizens(&mut self) -> Vec<i64> {
        self.players
            .into_iter()
            .filter(|p| p != self.insider)
            .map(|p| p)
            .collect::<Vec<_>>()
    }
    pub fn answer_question(&mut self) -> bool {
        if self.phase.as_str() != "question" {
            return false;
        }
        self.answers_used += 1;
        if self.answers_used >= self.question_limit {
            self.phase = "done".to_string();
            self.result = Some("insider".to_string());
        }
        true
    }
    pub fn guess_topic(&mut self, user_id: i64, text: String) -> bool {
        if self.phase.as_str() != "question"
            || user_id == self.master
            || !self.players.contains(&user_id)
        {
            return false;
        }
        if normalize(text) == normalize(self.topic) {
            self.guesser = Some(user_id);
            self.phase = "vote".to_string();
            return true;
        }
        false
    }
    pub fn vote(&mut self, user_id: i64, suspect: i64) -> bool {
        if self.phase.as_str() != "vote"
            || !self.players.contains(&user_id)
            || !self.players.contains(&suspect)
        {
            return false;
        }
        if suspect == self.master {
            return false;
        }
        self.votes.insert(user_id, suspect);
        true
    }
    pub fn all_voted(&mut self) -> bool {
        ((self.votes).len() as i64) >= ((self.players).len() as i64)
    }
    pub fn settle(&mut self) -> String {
        if self.phase.as_str() != "vote" {
            return {
                let __v = (self.result).clone();
                if __v.is_some() {
                    __v
                } else {
                    "insider"
                }
            };
        }
        let mut counts: HashMap<i64, i64> = HashMap::new();
        for suspect in self.votes.values().cloned().collect::<Vec<_>>() {
            counts.insert(suspect, counts.get(&suspect).cloned().unwrap_or(0) + 1);
        }
        self.phase = "done".to_string();
        if !(!(counts).is_empty()) {
            self.result = Some("insider".to_string());
            return self.result.unwrap();
        }
        let mut top = counts
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .cloned()
            .reduce(|__a: i64, __b: i64| {
                if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) {
                    __b
                } else {
                    __a
                }
            })
            .unwrap_or_else(|| {
                __xlate_raise("ValueError", "max() arg is an empty sequence".to_string())
            });
        let mut leaders = counts
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<_>>()
            .iter()
            .filter_map(|__comp_item| {
                let (uid, c) = __comp_item.clone();
                if c == top {
                    Some(uid)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        self.result = Some(
            if leaders == vec![self.insider] {
                "citizens"
            } else {
                "insider"
            }
            .to_string(),
        );
        self.result.unwrap()
    }
}

fn main() {}
