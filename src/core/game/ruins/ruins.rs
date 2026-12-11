//! 「アゴ遺跡の秘宝」（Incan Gold / Diamant 系チキンレース）の純ロジック。
//!
//! 構成は原典準拠を目安にした自作デッキ:
//! - 宝石カード15枚: 1,2,3,4,5,5,7,7,9,11,11,13,14,15,17（合計124）
//! - 危険カード5種×3枚=15枚: 落石/毒蛇/大蜘蛛/炎/ミイラ（テーマは汎用の遺跡表現）
//! - 秘宝（アーティファクト）: ラウンドごとに1枚だけデッキに入る（値 5,5,8,10,12）
//!
//! 進行:
//! - カードを1枚めくる。宝石なら中にいる全員で等分し、端数は道に残る。
//! - 危険は同種2枚目でバースト: 中にいる全員、そのラウンドの所持宝石を全て失い、
//!   その危険カードはゲームから除かれる。
//! - 秘宝は道に置かれる。各ステップの公開後に全員が「進む/帰る」を同時選択:
//!   帰る人は所持宝石を確定し、道の端数を帰る人で等分。1人だけ帰った場合は
//!   道の秘宝も全て獲得する。
//! - 5ラウンド行い、確定宝石の合計が多い人の勝ち。

use std::collections::HashMap;

use std::collections::HashSet;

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

pub const TREASURES: &[i64] = &[1, 2, 3, 4, 5, 5, 7, 7, 9, 11, 11, 13, 14, 15, 17];

pub const HAZARDS: &[&str] = &["落石", "毒蛇", "大蜘蛛", "炎", "ミイラ"];

pub const HAZARD_COPIES: i64 = 3;

pub const ARTIFACT_VALUES: &[i64] = &[5, 5, 8, 10, 12];

pub const TOTAL_ROUNDS: i64 = 5;

// UNIMPLEMENTED: function `build_deck` has unannotated parameter(s): rng (core/game/ruins/ruins.py:27:0)

pub struct RuinsGame {
    pub players: Option<Value>,
    pub rng: Option<Value>,
    pub banked: HashMap<i64, i64>,
    pub removed_hazards: Option<Value>,
    pub round_index: i64,
    pub deck: Option<Value>,
    pub in_ruin: Option<Value>,
    pub carrying: Option<Value>,
    pub path_gems: Option<Value>,
    pub path_artifacts: Vec<i64>,
    pub seen_hazards: HashMap<String, i64>,
    pub path: Vec<Value>,
    pub decisions: HashMap<i64, bool>,
    pub phase: String,
    pub last_event: Option<Value>,
}
impl RuinsGame {
    pub fn new(players: Vec<i64>, rng: Value) -> Self {
        let mut __this = Self {
            players: None,
            rng: None,
            banked: std::collections::HashMap::new(),
            removed_hazards: None,
            round_index: 0i64,
            deck: None,
            in_ruin: None,
            carrying: None,
            path_gems: None,
            path_artifacts: Vec::new(),
            seen_hazards: std::collections::HashMap::new(),
            path: Vec::new(),
            decisions: std::collections::HashMap::new(),
            phase: String::new(),
            last_event: None,
        };
        if ((players).len() as i64) < 3 {
            __xlate_raise("ValueError", format!("{}", "3人以上必要です"));
        }
        __this.players = Some(serde_json::json!(players
            .iter()
            .cloned()
            .collect::<Vec<_>>()));
        __this.rng = Some(serde_json::json!(__truthy(&rng) || random.Random()));
        __this.banked = players
            .iter()
            .map(|uid| (*uid, 0))
            .collect::<std::collections::HashMap<_, _>>();
        __this.removed_hazards = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.round_index = -1;
        __this.deck = Some(serde_json::json!(vec![]));
        __this.in_ruin = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.carrying = Some(serde_json::json!({}));
        __this.path_gems = Some(serde_json::json!(0));
        __this.path_artifacts = vec![];
        __this.seen_hazards = HashMap::new();
        __this.path = vec![];
        __this.decisions = HashMap::new();
        __this.phase = "done".to_string();
        __this.last_event = None;
        __this
    }
    pub fn game_finished(&mut self) -> bool {
        self.round_index >= TOTAL_ROUNDS
    }
    pub fn start_round(&mut self) {
        self.round_index += 1;
        if self.game_finished() {
            self.phase = "done".to_string();
            return;
        }
        self.deck = Some(serde_json::json!(build_deck(self.round_index, self.rng)));
        for hazard in self.removed_hazards.into_iter() {
            for (i, card) in self
                .deck
                .into_iter()
                .enumerate()
                .map(|(__i, __x)| (__i as i64 + 0, __x))
            {
                if card == ("hazard", hazard) {
                    // UNIMPLEMENTED: statement Delete is not supported in v1 (core/game/ruins/ruins.py:70:20)
                    break;
                }
            }
        }
        self.in_ruin = Some(serde_json::json!(self
            .players
            .into_iter()
            .copied()
            .collect::<std::collections::HashSet<_>>(
        )));
        self.carrying = Some(serde_json::json!(self
            .players
            .into_iter()
            .map(|uid| (uid, 0))
            .collect::<std::collections::HashMap<_, _>>()));
        self.path_gems = Some(serde_json::json!(0));
        self.path_artifacts = vec![];
        self.seen_hazards = HashMap::new();
        self.path = vec![];
        self.phase = "decide".to_string();
    }
    pub fn reveal(&mut self) {
        todo!("UNIMPLEMENTED: method `reveal` return type annotation has no Rust equivalent")
    }
    pub fn decide(&mut self, user_id: i64, go_further: bool) -> bool {
        if self.phase.as_str() != "decide" || !self.in_ruin.contains(&user_id) {
            return false;
        }
        self.decisions.insert(user_id, go_further);
        true
    }
    pub fn all_decided(&mut self) -> bool {
        self.in_ruin
            .into_iter()
            .all(|uid| self.decisions.contains_key(&*uid))
    }
    pub fn resolve_decisions<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `resolve_decisions` return type annotation has no Rust equivalent")
    }
    pub fn _end_round<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_end_round` return type annotation has no Rust equivalent")
    }
    pub fn winners(&mut self) -> Vec<i64> {
        let mut best = self
            .banked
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
        self.banked
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<_>>()
            .iter()
            .filter_map(|__comp_item| {
                let (uid, v) = __comp_item.clone();
                if v == best {
                    Some(uid)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    }
}

fn main() {}
