//! 「よつば合わせ」（So Clover! 系の協力ワードゲーム）の純ロジックと単語バンク。
//!
//! ルール（AGO版）:
//! - 各プレイヤーは単語カード1枚（単語4つが 上/右/下/左 に並んだもの）を受け取る。
//! - 隣り合う2語ずつ4ペア（右上/右下/左下/左上）について、共通ヒントを1語ずつ書く。
//! - 全員のカードを集めてシャッフルし、ダミーカード1枚を加える。
//! - ヒント盤ごとに、出題者以外の全員で「どのカードが・どの向きで」入るかを当てる。
//! - カードが合っていて向きも合っている単語の数がチームスコアになる。
//!
//! 単語バンクは全て自作（商業作品のキーワードは使わない）。

use std::collections::HashMap;

use serde_json::Value;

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
    "温泉",
    "神社",
    "城",
    "橋",
    "塔",
    "島",
    "砂浜",
    "洞窟",
    "滝",
    "湖",
    "漫画",
    "小説",
    "新聞",
    "辞書",
    "日記",
    "地図",
    "切手",
    "絵はがき",
    "カレンダー",
    "ノート",
    "冷蔵庫",
    "洗濯機",
    "掃除機",
    "テレビ",
    "電話",
    "パソコン",
    "カメラ",
    "エアコン",
    "扇風機",
    "ストーブ",
    "薔薇",
    "向日葵",
    "桜の花",
    "チューリップ",
    "タンポポ",
    "朝顔",
    "菊",
    "梅",
    "竹",
    "松",
];

pub const EDGES: (&str, &str, &str, &str) = ("上", "右", "下", "左");

pub const PAIRS: ((i64, i64), (i64, i64), (i64, i64), (i64, i64)) =
    ((0, 1), (1, 2), (2, 3), (3, 0));

pub const PAIR_NAMES: (&str, &str, &str, &str) = ("右上", "右下", "左下", "左上");

pub const ROTATION_LABELS: (&str, &str, &str, &str) = ("そのまま", "右へ90°", "180°", "左へ90°");

// UNIMPLEMENTED: function `placed_words` has unannotated parameter(s): card_words (core/game/yotsuba/yotsuba.py:44:0)

pub struct YotsubaGame {
    pub players: Option<Value>,
    pub boards: Option<Value>,
    pub rng: Option<Value>,
    pub hints: HashMap<i64, Vec<String>>,
    pub pool: Option<Value>,
    pub used: Option<Value>,
    pub placements: HashMap<i64, (i64, i64)>,
    pub solve_order: Option<Value>,
    pub solve_index: i64,
}
impl YotsubaGame {
    pub fn new(players: Vec<i64>, boards: Value, dummy_words: Value, rng: Value) -> Self {
        let mut __this = Self {
            players: None,
            boards: None,
            rng: None,
            hints: std::collections::HashMap::new(),
            pool: None,
            used: None,
            placements: std::collections::HashMap::new(),
            solve_order: None,
            solve_index: 0i64,
        };
        if ((players).len() as i64) < 3 {
            __xlate_raise("ValueError", format!("{}", "3人以上必要です"));
        }
        __this.players = Some(serde_json::json!(players
            .iter()
            .cloned()
            .collect::<Vec<_>>()));
        __this.boards = Some(serde_json::json!(__this
            .players
            .into_iter()
            .map(|uid| (
                uid,
                boards
                    .get(uid as usize)
                    .unwrap_or_else(|| __xlate_raise(
                        "IndexError",
                        "list index out of range".to_string()
                    ))
                    .clone()
                    .as_array()
                    .into_iter()
                    .flat_map(|__a| __a.iter().cloned())
                    .collect::<Vec<_>>()
            ))
            .collect::<std::collections::HashMap<_, _>>()));
        __this.rng = Some(serde_json::json!(if rng.is_some() { rng } else { random }));
        __this.hints = HashMap::new();
        let mut pool = __this
            .players
            .into_iter()
            .map(|uid| (uid, __this.boards[uid]))
            .collect::<Vec<_>>()
            + vec![(
                (),
                dummy_words
                    .as_array()
                    .into_iter()
                    .flat_map(|__a| __a.iter().cloned())
                    .collect::<Vec<_>>(),
            )];
        __this.rng.shuffle(pool);
        __this.pool = Some(serde_json::json!(pool));
        __this.used = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.placements = HashMap::new();
        __this.solve_order = Some(serde_json::json!(__this
            .players
            .into_iter()
            .collect::<Vec<_>>()));
        __this.rng.shuffle(__this.solve_order);
        __this.solve_index = 0;
        __this
    }
    pub fn submit_hints(&mut self, user_id: i64, hints: Vec<String>) -> bool {
        if !self.boards.contains(&user_id) || self.hints.contains_key(&user_id) {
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
        if ((cleaned).len() as i64) != 4 || cleaned.iter().any(|h| !(!(*h).is_empty())) {
            return false;
        }
        if cleaned.iter().any(|h| {
            *h.chars()
                .map(|__c| __c.to_string())
                .any(|ch| (!*ch.is_empty() && *ch.chars().all(|__c| __c.is_whitespace())))
        }) {
            return false;
        }
        self.hints.insert(user_id, cleaned);
        true
    }
    pub fn all_hints_in(&mut self) -> bool {
        ((self.hints).len() as i64) == ((self.players).len() as i64)
    }
    pub fn current_board_owner(&mut self) -> Option<i64> {
        if self.solve_index >= ((self.solve_order).len() as i64) {
            return None;
        }
        Some(self.solve_order[self.solve_index as usize])
    }
    pub fn finished(&mut self) -> bool {
        self.current_board_owner().is_none()
    }
    pub fn available_cards(&mut self) -> Vec<i64> {
        (0..((self.pool).len() as i64))
            .collect::<Vec<i64>>()
            .into_iter()
            .filter(|i| !self.used.contains(&i))
            .map(|i| i)
            .collect::<Vec<_>>()
    }
    pub fn place<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `place` return type annotation has no Rust equivalent")
    }
    pub fn skip_board(&mut self) {
        if self.current_board_owner().is_some() {
            self.solve_index += 1;
        }
    }
    pub fn score_board(&mut self, owner: i64) -> i64 {
        if !self.placements.contains_key(&owner) {
            return 0;
        }
        let (mut card_index, mut rotation) = self
            .placements
            .get(&owner)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", owner)))
            .clone();
        let (mut card_owner, mut card_words) = self.pool[card_index];
        if card_owner != owner {
            return 0;
        }
        let mut placed = placed_words(card_words, rotation);
        (0..4)
            .collect::<Vec<i64>>()
            .into_iter()
            .filter(|i| placed[i] == self.boards[owner as usize][i])
            .count() as i64
    }
    pub fn total_score(&mut self) -> i64 {
        self.players
            .into_iter()
            .map(|uid| self.score_board(uid))
            .sum::<i64>()
    }
    pub fn max_score(&mut self) -> i64 {
        4 * ((self.players).len() as i64)
    }
}

fn main() {}
