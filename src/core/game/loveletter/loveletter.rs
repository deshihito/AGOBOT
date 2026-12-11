//! ラブレター型カードゲーム（AGO オリジナル名称）の純粋ロジック。
//!
//! アゴ姫へ手紙を届ける宮廷が舞台。カードは全て AGO オリジナルの名前で、
//! 構成（16枚）と効果の型だけを古典的な小箱ゲームに倣う。
//!
//! - 1 門番（×5）: 相手の手札を当てる。当たれば相手は脱落
//! - 2 密偵（×2）: 相手の手札を見る
//! - 3 騎士（×2）: 相手と手札を見せ合い、数字の小さい方が脱落
//! - 4 侍女（×2）: 次の自分の番まで、他人のカードの対象にならない
//! - 5 道化（×2）: 指名した相手（自分も可）の手札を捨てさせ、1枚引かせる
//! - 6 王子（×2）: 指名した相手と手札を交換する
//! - 7 女伯爵（×1）: 道化か王子を手札に持っている間は必ず出さなければならない
//! - 8 アゴ姫（×1）: 捨てたら脱落
//!
//! ラウンド制で、先に規定数の「届いた手紙」（トークン）を集めた人が勝ち。
//! 規定数は人数で変わる（2人: 3、3人: 2、4人: 2）。最大6ラウンドで打ち切り、
//! その場合はトークン数→最終ラウンド勝者の順で決める。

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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
}

// from __future__ import annotations (compile-time only)

// import random (mapped)

pub const CARD_INFO: &[(i64, (&str, i64, &str))] = &[
    (1, ("門番", 5, "相手の手札（門番以外）を当てると相手が脱落")),
    (2, ("密偵", 2, "相手の手札を見る")),
    (3, ("騎士", 2, "相手と手札を見せ合い、小さい方が脱落")),
    (4, ("侍女", 2, "次の自分の番まで対象にならない")),
    (
        5,
        ("道化", 2, "相手（自分可）の手札を捨てさせ、1枚引かせる"),
    ),
    (6, ("王子", 1, "相手と手札を交換する")),
    (7, ("女伯爵", 1, "道化か王子を持っている間は必ず出す")),
    (8, ("アゴ姫", 1, "捨てたら脱落")),
];

pub const TARGET_TOKENS: &[(i64, i64)] = &[(2, 3), (3, 2), (4, 2)];

pub const MAX_ROUNDS: i64 = 6;

pub fn __data_NEEDS_TARGET() -> &'static HashSet<i64> {
    static DATA: std::sync::OnceLock<HashSet<i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::collections::HashSet::from([1, 2, 3, 5, 6]))
}

pub fn __data_SELF_TARGET_OK() -> &'static HashSet<i64> {
    static DATA: std::sync::OnceLock<HashSet<i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::collections::HashSet::from([5]))
}

pub fn card_name(rank: i64) -> String {
    __xlate_str_index(
        &CARD_INFO
            .iter()
            .find(|(__k, _)| *__k == rank)
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank))),
        0 as i64,
    )
}

// UNIMPLEMENTED: function `build_deck` has unannotated parameter(s): rng (core/game/loveletter/loveletter.py:44:0)

pub struct LoveLetterGame {
    pub players: Option<Value>,
    pub rng: Option<Value>,
    pub tokens: Option<Value>,
    pub round_no: i64,
    pub game_winner: Option<Value>,
    pub last_round_winners: Option<Value>,
    pub burn: Option<Value>,
    pub removed: Option<Value>,
    pub deck: Option<Value>,
    pub hands: Option<Value>,
    pub discards: Option<Value>,
    pub alive: Option<Value>,
    pub protected: Option<Value>,
    pub turn_index: Option<Value>,
    pub round_over: bool,
    pub round_winners: Option<Value>,
    pub drawn: Option<Value>,
}
impl LoveLetterGame {
    pub fn new(player_ids: Value, rng: Value) -> Self {
        let mut __this = Self {
            players: None,
            rng: None,
            tokens: None,
            round_no: 0i64,
            game_winner: None,
            last_round_winners: None,
            burn: None,
            removed: None,
            deck: None,
            hands: None,
            discards: None,
            alive: None,
            protected: None,
            turn_index: None,
            round_over: false,
            round_winners: None,
            drawn: None,
        };
        let mut ids = player_ids
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .collect::<Vec<_>>();
        if !({
            let __cmp_0 = ((ids).len() as i64);
            (2 <= __cmp_0) && (__cmp_0 <= 4)
        }) {
            __xlate_raise("ValueError", format!("{}", "2〜4人です"));
        }
        __this.players = Some(serde_json::json!(ids));
        __this.rng = Some(serde_json::json!(__truthy(&rng) || random.Random()));
        __this.tokens = Some(serde_json::json!(ids
            .into_iter()
            .map(|pid| (pid, 0))
            .collect::<std::collections::HashMap<_, _>>(
        )));
        __this.round_no = 0;
        __this.game_winner = None;
        __this.last_round_winners = Some(serde_json::json!(vec![]));
        __this.start_round();
        __this
    }
    pub fn start_round(&mut self, first: bool) {
        self.round_no += 1;
        let mut deck = build_deck(self.rng);
        self.burn = Some(serde_json::json!(deck.pop()));
        self.removed = Some(serde_json::json!(vec![]));
        if ((self.players).len() as i64) == 2 {
            self.removed = Some(serde_json::json!((0..3)
                .collect::<Vec<i64>>()
                .into_iter()
                .map(|_| deck.pop())
                .collect::<Vec<_>>()));
        }
        self.deck = Some(serde_json::json!(deck));
        self.hands = Some(serde_json::json!(self
            .players
            .into_iter()
            .map(|pid| (pid, self.deck.pop()))
            .collect::<std::collections::HashMap<_, _>>()));
        self.discards = Some(serde_json::json!(self
            .players
            .into_iter()
            .map(|pid| (pid, vec![]))
            .collect::<std::collections::HashMap<_, _>>()));
        self.alive = Some(serde_json::json!(self
            .players
            .into_iter()
            .collect::<Vec<_>>()));
        self.protected = Some(serde_json::json!(std::collections::HashSet::new()));
        if first || !((self.last_round_winners).is_some()) {
            let mut starter = self.players[0 as usize];
        } else {
            let mut starter = self.last_round_winners[0 as usize];
        }
        self.turn_index = Some(serde_json::json!(self.players.index(starter)));
        self.round_over = false;
        self.round_winners = Some(serde_json::json!(vec![]));
        self.drawn = None;
    }
    // UNIMPLEMENTED: return type of `current` cannot be determined uniquely from its return statements (core/game/loveletter/loveletter.py:86:4)
    pub fn current_cards<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `current_cards` has unannotated parameter `player`")
    }
    // UNIMPLEMENTED: return type of `begin_turn` cannot be determined uniquely from its return statements (core/game/loveletter/loveletter.py:99:4)
    pub fn legal_cards(&mut self) {
        todo!("UNIMPLEMENTED: method `legal_cards` return type annotation has no Rust equivalent")
    }
    pub fn valid_targets<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `valid_targets` return type annotation has no Rust equivalent")
    }
    pub fn play<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `play` has unannotated parameter `target`")
    }
    pub fn _eliminate<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_eliminate` has unannotated parameter `player`")
    }
    pub fn _after_play<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_after_play` has unannotated parameter `event`")
    }
    pub fn _finish_round<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_finish_round` has unannotated parameter `winners`")
    }
}

fn main() {}
