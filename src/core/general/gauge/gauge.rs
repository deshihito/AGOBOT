//! 「価値観ゲージ」（Wavelength 系）の純ロジックと軸ペアバンク。
//!
//! ルール（AGO版）:
//! - 軸は 0〜10 の11目盛りに離散化する（レポートの指摘どおり、連続スライダーは
//!   ボタン式の離散目盛りに置換。設計判断は実装ログに明記）。
//! - サイキック（出題者）がターゲットの中心位置を本人限定で見て、軸に沿った
//!   ヒントを1つ出す。味方チームは目盛りボタンで位置を予想する。
//! - 得点: 中心一致=4点 / ±1=3点 / ±2=2点 / それ以外=0点。
//! - 相手チームは「正解は予想より左寄りか右寄りか」を当てると+1点
//!   （予想が中心一致のときは相手に得点機会なし）。
//! - チーム交互にサイキックを回し、先に目標点数に届いたチームの勝ち
//!   （同ラウンドで両方届いたら高得点側、それも同点なら引き分け）。
//!
//! 軸ペアは全て自作。

use std::collections::HashMap;

use serde_json::Value;

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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
fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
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

// import random (mapped)

pub const AXES: &[(&str, &str)] = &[
    ("冷たい", "熱い"),
    ("まずい", "おいしい"),
    ("安い", "高い"),
    ("小さい", "大きい"),
    ("軽い", "重い"),
    ("遅い", "速い"),
    ("静か", "うるさい"),
    ("暗い", "明るい"),
    ("弱い", "強い"),
    ("やさしい", "厳しい"),
    ("単純", "複雑"),
    ("古い", "新しい"),
    ("地味", "派手"),
    ("地味な能力", "派手な能力"),
    ("マイナー", "メジャー"),
    ("マニアック", "大衆的"),
    ("短い", "長い"),
    ("狭い", "広い"),
    ("浅い", "深い"),
    ("低い", "高い"),
    ("柔らかい", "硬い"),
    ("甘い", "辛い"),
    ("爽やか", "濃厚"),
    ("素朴", "豪華"),
    ("地味な服", "目立つ服"),
    ("穏やか", "激しい"),
    ("慎重", "大胆"),
    ("真面目", "ふざけている"),
    ("日常的", "非日常的"),
    ("現実的", "幻想的"),
    ("古典的", "未来的"),
    ("和風", "洋風"),
    ("子供向け", "大人向け"),
    ("初心者向け", "上級者向け"),
    ("家庭的", "プロ的"),
    ("手作り感", "工業的"),
    ("自然", "人工"),
    ("田舎", "都会"),
    ("過去", "未来"),
    ("朝型", "夜型"),
    ("インドア", "アウトドア"),
    ("一人用", "大人数用"),
    ("短時間", "長時間"),
    ("低カロリー", "高カロリー"),
    ("安眠できる", "眠れない"),
    ("忘れやすい", "忘れられない"),
    ("ありふれた", "珍しい"),
    ("地味な色", "鮮やかな色"),
    ("丸い", "尖っている"),
    ("滑らか", "ざらざら"),
    ("温かい人", "冷たい人"),
    ("話しやすい", "話しにくい"),
    ("読みやすい本", "読みにくい本"),
    ("覚えやすい名前", "覚えにくい名前"),
    ("地味な音", "派手な音"),
    ("弱い匂い", "強い匂い"),
    ("軽い話題", "重い話題"),
    ("安全", "危険"),
    ("地味な仕事", "華やかな仕事"),
    ("静かな場所", "賑やかな場所"),
];

pub const SCALE: i64 = 10;

pub const TARGET_SCORE: i64 = 10;

pub const MAX_ROUNDS: i64 = 12;

pub fn points_for(center: i64, guess: i64) -> i64 {
    let mut d = (center - guess).abs();
    __get_or(
        &HashMap::from([(0, 4), (1, 3), (2, 2)]),
        d,
        serde_json::json!(0),
    )
}

pub struct GaugeGame {
    pub teams: Value,
    pub rng: Option<Value>,
    pub scores: Value,
    pub round_index: i64,
    pub axis: Option<Value>,
    pub center: Option<Value>,
    pub hint: Option<String>,
    pub guess: Option<i64>,
    pub finished: bool,
    pub winner: Option<String>,
}
impl GaugeGame {
    pub fn new(team_a: Vec<i64>, team_b: Vec<i64>, rng: Value) -> Self {
        let mut __this = Self {
            teams: serde_json::Value::Null,
            rng: None,
            scores: serde_json::Value::Null,
            round_index: 0i64,
            axis: None,
            center: None,
            hint: None,
            guess: None,
            finished: false,
            winner: None,
        };
        if ((team_a).len() as i64) < 1
            || ((team_b).len() as i64) < 1
            || ((team_a).len() as i64) + ((team_b).len() as i64) < 4
        {
            __xlate_raise(
                "ValueError",
                format!("{}", "4人以上・両チーム1人以上必要です"),
            );
        }
        __this.teams = serde_json::json!({ "A": team_a.iter().cloned().collect::<Vec<_>>(), "B": team_b.iter().cloned().collect::<Vec<_>>() });
        __this.rng = Some(serde_json::json!(__truthy(&rng) || random.Random()));
        __this.scores = serde_json::json!({ "A": 0, "B": 0 });
        __this.round_index = -1;
        __this.axis = None;
        __this.center = None;
        __this.hint = None;
        __this.guess = None;
        __this.finished = false;
        __this.winner = None;
        __this
    }
    pub fn turn_team(&mut self) -> String {
        if __pymod(self.round_index, 2) == 0 {
            "A"
        } else {
            "B"
        }
        .to_string()
    }
    pub fn other_team(&mut self) -> String {
        if self.turn_team() == "A" { "B" } else { "A" }.to_string()
    }
    pub fn psychic(&mut self) -> i64 {
        let mut members = self
            .teams
            .get(self.turn_team() as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone();
        members
            .get(__pymod(__floordiv(self.round_index, 2), __len(&members)) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone()
    }
    pub fn team_of(&mut self, user_id: i64) -> Option<String> {
        for (name, members) in self.teams.as_object().unwrap().iter() {
            if members.get(&user_id).is_some() {
                return Some(name.to_string());
            }
        }
        None
    }
    pub fn next_round(&mut self) -> bool {
        if self.finished {
            return false;
        }
        self.round_index += 1;
        if self.round_index >= MAX_ROUNDS {
            self._finish_by_score();
            return false;
        }
        self.axis = Some(serde_json::json!(self.rng.choice(AXES)));
        self.center = Some(serde_json::json!(self.rng.randint(2, SCALE - 2)));
        self.hint = None;
        self.guess = None;
        true
    }
    pub fn set_hint(&mut self, user_id: i64, text: String) -> bool {
        if self.finished
            || user_id != self.psychic()
            || !(!(format!("{}", {
                let __v = (text).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    ""
                }
            })
            .trim()
            .to_string())
            .is_empty())
        {
            return false;
        }
        self.hint = Some(format!("{}", text).trim().to_string());
        true
    }
    pub fn set_guess(&mut self, position: i64) -> bool {
        if self.finished || self.hint.is_none() || self.guess.is_some() {
            return false;
        }
        if !({
            let __cmp_0 = position;
            (0 <= __cmp_0) && (__cmp_0 <= SCALE)
        }) {
            return false;
        }
        self.guess = Some(position);
        true
    }
    pub fn settle<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `settle` return type annotation has no Rust equivalent")
    }
    pub fn _finish_by_score(&mut self) {
        self.finished = true;
        let (mut a, mut b) = (
            self.scores
                .get("A")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "A")))
                .clone(),
            self.scores
                .get("B")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "B")))
                .clone(),
        );
        self.winner = Some(
            if a > b {
                "A"
            } else {
                if b > a {
                    "B"
                } else {
                    "draw"
                }
            }
            .to_string(),
        );
    }
}

fn main() {}
