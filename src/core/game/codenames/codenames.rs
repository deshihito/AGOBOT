//! コードネーム型チーム連想ゲームの純粋ロジックと単語バンク。
//!
//! 25 単語の盤面に、赤9・青8（先手チームが1枚多い）・中立7・暗殺者1 を割り付ける。
//! リーダーは「ヒント単語＋個数」を出し、味方はその数＋1 回まで単語を選べる。
//! 自チームの単語を全部当てるか、相手チームが当て切ると勝利。暗殺者を選んだ
//! チームは即負け。単語バンクは一般名詞のみの自作リスト。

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}

// from __future__ import annotations (compile-time only)

// import random (mapped)

pub const WORD_BANK: &[&str] = &[
    "りんご",
    "みかん",
    "バナナ",
    "ぶどう",
    "もも",
    "すいか",
    "メロン",
    "レモン",
    "いちご",
    "さくらんぼ",
    "犬",
    "猫",
    "うさぎ",
    "馬",
    "牛",
    "豚",
    "鳥",
    "魚",
    "亀",
    "蛇",
    "象",
    "ライオン",
    "熊",
    "狐",
    "狸",
    "猿",
    "鹿",
    "狼",
    "蝶",
    "蜂",
    "海",
    "山",
    "川",
    "森",
    "島",
    "湖",
    "砂漠",
    "谷",
    "滝",
    "洞窟",
    "太陽",
    "月",
    "星",
    "雲",
    "雨",
    "雪",
    "雷",
    "虹",
    "風",
    "霧",
    "桜",
    "梅",
    "松",
    "竹",
    "菊",
    "紅葉",
    "薔薇",
    "向日葵",
    "朝顔",
    "たんぽぽ",
    "学校",
    "病院",
    "駅",
    "空港",
    "港",
    "城",
    "寺",
    "神社",
    "図書館",
    "美術館",
    "橋",
    "塔",
    "公園",
    "市場",
    "劇場",
    "ホテル",
    "レストラン",
    "パン屋",
    "温泉",
    "牧場",
    "電車",
    "バス",
    "飛行機",
    "船",
    "自転車",
    "バイク",
    "トラック",
    "タクシー",
    "ロケット",
    "気球",
    "傘",
    "眼鏡",
    "時計",
    "鍵",
    "椅子",
    "机",
    "ベッド",
    "鏡",
    "はさみ",
    "包丁",
    "本",
    "新聞",
    "手紙",
    "写真",
    "地図",
    "辞書",
    "ノート",
    "鉛筆",
    "消しゴム",
    "定規",
    "ギター",
    "ピアノ",
    "太鼓",
    "笛",
    "バイオリン",
    "トランペット",
    "鈴",
    "ハープ",
    "三味線",
    "琴",
    "剣",
    "盾",
    "槍",
    "弓",
    "冠",
    "指輪",
    "宝石",
    "金貨",
    "宝箱",
    "鍵穴",
    "王様",
    "女王",
    "騎士",
    "魔法使い",
    "勇者",
    "海賊",
    "忍者",
    "侍",
    "農民",
    "商人",
    "医師",
    "看護師",
    "先生",
    "警察官",
    "消防士",
    "大工",
    "漁師",
    "画家",
    "歌手",
    "選手",
    "春",
    "夏",
    "秋",
    "冬",
    "朝",
    "昼",
    "夜",
    "昨日",
    "今日",
    "明日",
    "水",
    "火",
    "土",
    "金",
    "木",
    "石",
    "鉄",
    "ガラス",
    "氷",
    "炎",
    "赤",
    "青",
    "黄",
    "緑",
    "紫",
    "黒",
    "白",
    "金色",
    "銀色",
    "桃色",
    "頭",
    "目",
    "耳",
    "鼻",
    "口",
    "手",
    "足",
    "心臓",
    "翼",
    "尻尾",
    "卵",
    "牛乳",
    "チーズ",
    "バター",
    "塩",
    "砂糖",
    "醤油",
    "味噌",
    "米",
    "麦",
    "寿司",
    "ラーメン",
    "カレー",
    "パン",
    "ケーキ",
    "クッキー",
    "飴",
    "餅",
    "蕎麦",
    "うどん",
    "東京",
    "大阪",
    "京都",
    "北海道",
    "沖縄",
    "富士山",
    "日本",
    "地球",
    "宇宙",
    "月面",
    "夢",
    "愛",
    "力",
    "光",
    "影",
    "声",
    "歌",
    "踊り",
    "涙",
    "笑顔",
    "時",
    "運命",
    "秘密",
    "約束",
    "希望",
    "勇気",
    "知恵",
    "真実",
    "嘘",
    "奇跡",
    "鐘",
    "太鼓橋",
    "旗",
    "船出",
    "収穫",
    "祭り",
    "花火",
    "雪だるま",
    "凧",
    "独楽",
];

pub const TEAMS: (&str, &str) = ("red", "blue");

pub const TEAM_LABEL: &[(&str, &str)] = &[("red", "🔴 赤チーム"), ("blue", "🔵 青チーム")];

pub const BOARD_SIZE: i64 = 25;

pub fn other_team(team: String) -> String {
    if team.as_str() == "red" {
        "blue"
    } else {
        "red"
    }
    .to_string()
}

pub struct CodenamesGame {
    pub rng: Option<Value>,
    pub words: Option<Value>,
    pub key: Option<Value>,
    pub revealed: Vec<bool>,
    pub turn: String,
    pub phase: String,
    pub guesses_left: i64,
    pub winner: Option<Value>,
    pub loser_reason: String,
    pub last_hint: (String, i64),
}
impl CodenamesGame {
    pub fn new(first_team: String, rng: Value) -> Self {
        let mut __this = Self {
            rng: None,
            words: None,
            key: None,
            revealed: Vec::new(),
            turn: String::new(),
            phase: String::new(),
            guesses_left: 0i64,
            winner: None,
            loser_reason: String::new(),
            last_hint: (String::new(), 0i64),
        };
        __this.rng = Some(serde_json::json!(__truthy(&rng) || random.Random()));
        __this.words = Some(serde_json::json!(__this.rng.sample(WORD_BANK, BOARD_SIZE)));
        let mut second = other_team(first_team);
        let mut key = vec![first_team] * 9
            + vec![second] * 8
            + vec!["neutral".to_string()] * 7
            + vec!["assassin".to_string()];
        __this.rng.shuffle(key);
        __this.key = Some(serde_json::json!(key));
        __this.revealed = vec![false] * BOARD_SIZE;
        __this.turn = first_team;
        __this.phase = "hint".to_string();
        __this.guesses_left = 0;
        __this.winner = None;
        __this.loser_reason = "".to_string();
        __this
    }
    pub fn remaining(&mut self, team: String) -> i64 {
        self.key
            .into_iter()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
            .collect::<Vec<_>>()
            .into_iter()
            .filter(|(i, k)| k == team && !(__xlate_index(&self.revealed, i as i64)))
            .count() as i64
    }
    pub fn give_hint(&mut self, team: String, word: String, count: i64) {
        if self.phase.as_str() != "hint" || team != self.turn {
            __xlate_raise(
                "ValueError",
                format!("{}", "今はヒントを出せる状態ではありません"),
            );
        }
        if !(!(word).is_empty()) || !(!(word.trim().to_string()).is_empty()) {
            __xlate_raise(
                "ValueError",
                format!("{}", "ヒントの単語を入力してください"),
            );
        }
        if self
            .words
            .into_iter()
            .any(|w| word.trim().to_string() == *w)
        {
            __xlate_raise(
                "ValueError",
                format!("{}", "盤面にある単語そのものはヒントにできません"),
            );
        }
        if count < 0 || count > 9 {
            __xlate_raise("ValueError", format!("{}", "個数は0〜9です"));
        }
        self.phase = "guess".to_string();
        self.guesses_left = count + 1;
        self.last_hint = (word.trim().to_string(), count);
    }
    pub fn guess<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `guess` return type annotation has no Rust equivalent")
    }
    pub fn pass_turn(&mut self, team: String) {
        if self.phase.as_str() != "guess" || team != self.turn {
            __xlate_raise("ValueError", format!("{}", "今はパスできません"));
        }
        self._end_turn(serde_json::json!({}));
    }
    pub fn _end_turn<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_end_turn` has unannotated parameter `event`")
    }
}

fn main() {}
