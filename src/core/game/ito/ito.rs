//! 「たとえナンバー」（ito 系の協力ゲーム）の純ロジックとテーマバンク。
//!
//! ルール（AGO版・v1簡略化）:
//! - 各自が 1〜100 の数字を1枚だけ本人限定で受け取る。
//! - テーマに沿って数字の大きさを言葉で例え合い、話し合って小さいと思う人から
//!   「出す」ボタンでカードを出す。全員が昇順に出せたら成功。
//! - 原典の複数枚配布・ライフ制は v1 では入れず、1人1枚・テーマ3本の成績制にした
//!   （判断理由は実装ログ参照）。
//!
//! テーマは全て自作。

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

pub const THEMES: &[&str] = &[
    "強い武器",
    "弱い武器",
    "人気のある食べ物",
    "人気のない食べ物",
    "高い建物",
    "小さい生き物",
    "大きい生き物",
    "速い乗り物",
    "遅い乗り物",
    "怖いもの",
    "かわいいもの",
    "重いもの",
    "軽いもの",
    "暑い場所",
    "寒い場所",
    "うるさい音",
    "静かな場所",
    "甘い食べ物",
    "辛い食べ物",
    "苦い食べ物",
    "すっぱい食べ物",
    "やわらかいもの",
    "かたいもの",
    "長いもの",
    "短いもの",
    "遠い場所",
    "近い場所",
    "明るいもの",
    "暗いもの",
    "新しいもの",
    "古いもの",
    "便利な道具",
    "役に立たない道具",
    "かっこいい職業",
    "大変な職業",
    "楽しい行事",
    "眠くなる場面",
    "うれしい言葉",
    "悲しい言葉",
    "強い動物",
    "弱い動物",
    "賢い行動",
    "危ない行動",
    "冷たい飲み物",
    "温かい飲み物",
    "丸いもの",
    "四角いもの",
    "鋭いもの",
    "なめらかなもの",
    "重そうな荷物",
    "高そうな宝石",
    "安そうな日用品",
    "人気のスポーツ",
    "過酷なスポーツ",
    "静かなスポーツ",
    "大きな音の楽器",
    "小さな音の楽器",
    "難しい勉強",
    "簡単な作業",
    "長い映画",
    "短い動画",
    "強い匂い",
    "弱い匂い",
    "滑りやすい場所",
    "歩きにくい道",
    "高い山",
    "深い海",
    "広い場所",
    "狭い場所",
    "賑やかな場所",
    "寂しい場所",
    "重い責任",
    "軽い約束",
    "速い動物",
    "遅い動物",
    "強いキャラクター",
    "弱いキャラクター",
    "人気の色",
    "渋い色",
    "熱い食べ物",
    "冷たい食べ物",
    "大きな買い物",
    "小さな買い物",
    "難しいゲーム",
    "簡単なゲーム",
    "強い風",
    "弱い風",
    "大きな波",
    "小さな波",
    "重い扉",
    "軽い扉",
    "長い髪",
    "短い髪",
    "高い声",
    "低い声",
    "強い光",
    "弱い光",
    "人気の観光地",
    "穴場の観光地",
    "重い本",
    "軽い本",
    "難しい言葉",
    "簡単な言葉",
    "強いチーム",
    "弱いチーム",
    "大きな家",
    "小さな家",
    "速い電車",
    "遅い電車",
];

pub const ROUNDS_DEFAULT: i64 = 3;

pub struct ItoSession {
    pub players: Option<Value>,
    pub themes: Option<Value>,
    pub rng: Option<Value>,
    pub round_index: i64,
    pub numbers: Option<Value>,
    pub played: Vec<i64>,
    pub successes: i64,
}
impl ItoSession {
    pub fn new(players: Vec<i64>, themes: Vec<String>, rng: Value) -> Self {
        let mut __this = Self {
            players: None,
            themes: None,
            rng: None,
            round_index: 0i64,
            numbers: None,
            played: Vec::new(),
            successes: 0i64,
        };
        if ((players).len() as i64) < 2 {
            __xlate_raise("ValueError", format!("{}", "2人以上必要です"));
        }
        __this.players = Some(serde_json::json!(players
            .iter()
            .cloned()
            .collect::<Vec<_>>()));
        __this.themes = Some(serde_json::json!(themes
            .iter()
            .cloned()
            .collect::<Vec<_>>()));
        __this.rng = Some(serde_json::json!(__truthy(&rng) || random.Random()));
        __this.round_index = -1;
        __this.numbers = Some(serde_json::json!({}));
        __this.played = vec![];
        __this.successes = 0;
        __this
    }
    pub fn theme(&mut self) -> String {
        self.themes[self.round_index as usize]
    }
    pub fn finished(&mut self) -> bool {
        self.round_index >= ((self.themes).len() as i64)
    }
    pub fn round_done(&mut self) -> bool {
        ((self.played).len() as i64) >= ((self.players).len() as i64)
    }
    pub fn round_success(&mut self) -> bool {
        let mut seq = self
            .played
            .iter()
            .map(|uid| self.numbers[*uid as usize])
            .collect::<Vec<_>>();
        self.round_done()
            && seq == {
                let mut __v = seq.clone();
                __v.sort();
                if false {
                    __v.reverse();
                }
                __v
            }
    }
    pub fn next_round(&mut self) -> Option<String> {
        self.round_index += 1;
        self.played = vec![];
        if self.finished() {
            return None;
        }
        let mut values = self.rng.sample(
            (1..101).collect::<Vec<i64>>(),
            ((self.players).len() as i64),
        );
        self.numbers = Some(serde_json::json!(dict(
            self.players
                .into_iter()
                .zip(values.into_iter())
                .map(|(__a, __b)| (__a.clone(), __b.clone()))
                .collect::<Vec<_>>()
        )));
        Some(self.theme())
    }
    pub fn play(&mut self, user_id: i64) -> bool {
        if self.finished() || self.round_done() {
            return false;
        }
        if !self.numbers.contains(&user_id) || self.played.contains(&user_id) {
            return false;
        }
        self.played.push(user_id);
        if self.round_done() && self.round_success() {
            self.successes += 1;
        }
        true
    }
    pub fn revealed(&mut self) -> Vec<(i64, i64)> {
        self.played
            .iter()
            .map(|uid| (*uid, self.numbers[*uid as usize]))
            .collect::<Vec<_>>()
    }
}

fn main() {}
