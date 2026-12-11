//! 「花火大会」（Hanabi 系の協力カードゲーム）の純ロジック。
//!
//! - 5色×数字1〜5。枚数構成は 1×3, 2×2, 3×2, 4×2, 5×1（色ごとに10枚、計50枚）。
//! - 自分の手札は自分だけ見えない。各カードについて「ヒントで判明した色/数字」だけを
//!   knowledge として保持する（v1: 否定情報＝「この色ではない」等は保持しない簡略化。
//!   判断は実装ログに明記）。
//! - アクション: 出す / 捨てる（ヒント+1） / ヒント（対象者の全該当カードに色か数字を伝える、ヒント-1）。
//! - ミス3回で終了。山札が尽きたら全員あと1手ずつで終了。スコアは完成した花火の合計。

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

pub const COLORS: &[&str] = &["赤", "青", "黄", "緑", "白"];

pub const COLOR_EMOJI: &[(&str, &str)] = &[
    ("赤", "🟥"),
    ("青", "🟦"),
    ("黄", "🟨"),
    ("緑", "🟩"),
    ("白", "⬜"),
];

pub const COUNTS: &[(i64, i64)] = &[(1, 3), (2, 2), (3, 2), (4, 2), (5, 1)];

pub const MAX_HINTS: i64 = 8;

pub const MAX_FUSE: i64 = 3;

// UNIMPLEMENTED: function `build_deck` has unannotated parameter(s): rng (core/game/hanabi/hanabi.py:20:0)

pub fn hand_size(player_count: i64) -> i64 {
    if player_count <= 3 {
        5
    } else {
        4
    }
}

pub struct HanabiGame {
    pub players: Option<Value>,
    pub deck: Vec<(String, i64)>,
    pub hands: Option<Value>,
    pub knowledge: Option<Value>,
    pub piles: Option<Value>,
    pub discards: Vec<(String, i64)>,
    pub hints: Option<Value>,
    pub fuse: Option<Value>,
    pub turn: i64,
    pub final_turns_left: Option<i64>,
    pub finished: bool,
    pub fail_reason: Option<String>,
}
impl HanabiGame {
    pub fn new(players: Vec<i64>, rng: Value) -> Self {
        let mut __this = Self {
            players: None,
            deck: Vec::new(),
            hands: None,
            knowledge: None,
            piles: None,
            discards: Vec::new(),
            hints: None,
            fuse: None,
            turn: 0i64,
            final_turns_left: None,
            finished: false,
            fail_reason: None,
        };
        if !({
            let __cmp_0 = ((players).len() as i64);
            (2 <= __cmp_0) && (__cmp_0 <= 5)
        }) {
            __xlate_raise("ValueError", format!("{}", "2〜5人必要です"));
        }
        __this.players = Some(serde_json::json!(players
            .iter()
            .cloned()
            .collect::<Vec<_>>()));
        rng = __truthy(&rng) || random.Random();
        __this.deck = build_deck(rng);
        let mut size = hand_size(((players).len() as i64));
        __this.hands = Some(serde_json::json!(__this
            .players
            .into_iter()
            .map(|uid| (
                uid,
                (0..size)
                    .collect::<Vec<i64>>()
                    .into_iter()
                    .map(|_| __this.deck.pop().unwrap())
                    .collect::<Vec<_>>()
            ))
            .collect::<std::collections::HashMap<_, _>>()));
        __this.knowledge = Some(serde_json::json!(__this
            .players
            .into_iter()
            .map(|uid| (
                uid,
                __this.hands[uid]
                    .into_iter()
                    .map(|_| HashMap::from([("color".to_string(), ()), ("number".to_string(), ())]))
                    .collect::<Vec<_>>()
            ))
            .collect::<std::collections::HashMap<_, _>>()));
        __this.piles = Some(serde_json::json!(COLORS
            .into_iter()
            .map(|color| (color, 0))
            .collect::<std::collections::HashMap<_, _>>()));
        __this.discards = vec![];
        __this.hints = Some(serde_json::json!(MAX_HINTS));
        __this.fuse = Some(serde_json::json!(MAX_FUSE));
        __this.turn = 0;
        __this.final_turns_left = None;
        __this.finished = false;
        __this.fail_reason = None;
        __this
    }
    pub fn current(&mut self) -> i64 {
        self.players[__pymod(self.turn, ((self.players).len() as i64)) as usize]
    }
    pub fn score(&mut self) -> i64 {
        self.piles.values().into_iter().sum::<i64>()
    }
    pub fn _after_action(&mut self, actor: i64) {
        if self.fuse <= 0 {
            self.finished = true;
            self.fail_reason = Some("導火線が尽きました（ミス3回）".to_string());
            return;
        }
        if self.score() >= 25 {
            self.finished = true;
            return;
        }
        if !(self.deck).is_empty() {
            let mut card = self.deck.pop().unwrap();
            self.hands[actor as usize].push(card);
            self.knowledge[actor as usize].push(HashMap::from([
                ("color".to_string(), ()),
                ("number".to_string(), ()),
            ]));
            if !(!(self.deck).is_empty()) && self.final_turns_left.is_none() {
                self.final_turns_left = Some(((self.players).len() as i64));
            }
        } else if self.final_turns_left.is_some() {
            self.final_turns_left -= 1;
            if self.final_turns_left <= 0 {
                self.finished = true;
                return;
            }
        }
        self.turn += 1;
    }
    pub fn _take(&mut self, user_id: i64, index: i64) -> (String, i64) {
        let mut card = self.hands[user_id as usize].pop(index);
        self.knowledge[user_id as usize].pop(index);
        card
    }
    pub fn play<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `play` return type annotation has no Rust equivalent")
    }
    pub fn discard<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `discard` return type annotation has no Rust equivalent")
    }
    pub fn hint<__T0, __T1, __T2, __T3>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
    ) {
        todo!("UNIMPLEMENTED: method `hint` has unannotated parameter `value`")
    }
}

fn main() {}
