//! 「ライアーズダイス」（Perudo 系の伝統ダイスブラフゲーム）の純ロジック。
//!
//! ルール（AGO版 v1・適応は実装ログ参照）:
//! - 各自ダイス5個を伏せて振る（自分の出目だけ ephemeral で確認）。
//! - 手番の人は「場全体で（値）の目が（個数）個ある」と宣言する。
//!   次の人は宣言を上げるか、「嘘だ！」で全ダイスを公開して判定する。
//! - 1の目はワイルド（宣言した値として数える。1そのものの宣言では1だけ数える）。
//! - 宣言が本当なら指摘者が、嘘なら宣言者がダイスを1個失う。失った人が次の親。
//! - ダイスを全て失うと脱落。最後に残った1人の勝ち。
//!
//! 伝統ゲーム（パブリックドメイン）なのでルール自体の権利問題はない。

use std::collections::HashMap;

use serde_json::Value;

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

pub const DICE_START: i64 = 5;

pub fn count_matching(all_dice: Vec<i64>, face: i64) -> i64 {
    if face == 1 {
        return all_dice.iter().filter(|d| **d == 1).count() as i64;
    }
    all_dice.iter().filter(|d| **d == face || **d == 1).count() as i64
}

pub fn is_legal_raise(prev: Option<(i64, i64)>, new: (i64, i64)) -> bool {
    let (mut count, mut face) = new;
    if count < 1 || face < 1 || face > 6 {
        return false;
    }
    if prev.is_none() {
        return face != 1;
    }
    let (mut pcount, mut pface) = prev;
    if pface == 1 {
        if face == 1 {
            return count > pcount;
        }
        return count >= pcount * 2 + 1;
    }
    if face == 1 {
        return count >= __floordiv(pcount + 1, 2);
    }
    count > pcount || (count == pcount && face > pface)
}

pub struct LiarDiceGame {
    pub players: Option<Value>,
    pub rng: Option<Value>,
    pub dice_count: Option<Value>,
    pub hands: Option<Value>,
    pub bid: Option<(i64, i64)>,
    pub bidder: Option<i64>,
    pub turn_index: Option<Value>,
    pub round_starter: Option<Value>,
    pub winner: Option<Value>,
    pub last_result: Option<Value>,
}
impl LiarDiceGame {
    pub fn new(players: Vec<i64>, rng: Value) -> Self {
        let mut __this = Self {
            players: None,
            rng: None,
            dice_count: None,
            hands: None,
            bid: None,
            bidder: None,
            turn_index: None,
            round_starter: None,
            winner: None,
            last_result: None,
        };
        if ((players).len() as i64) < 2 {
            __xlate_raise("ValueError", format!("{}", "2人以上必要です"));
        }
        __this.players = Some(serde_json::json!(players
            .iter()
            .cloned()
            .collect::<Vec<_>>()));
        __this.rng = Some(serde_json::json!(if rng.is_some() {
            rng
        } else {
            random.SystemRandom()
        }));
        __this.dice_count = Some(serde_json::json!(__this
            .players
            .into_iter()
            .map(|uid| (uid, DICE_START))
            .collect::<std::collections::HashMap<_, _>>()));
        __this.hands = Some(serde_json::json!({}));
        __this.bid = None;
        __this.bidder = None;
        __this.turn_index = Some(serde_json::json!(0));
        __this.round_starter = None;
        __this.winner = None;
        __this.last_result = None;
        __this._roll_all();
        __this.round_starter = Some(serde_json::json!(__this.players[0 as usize]));
        __this
    }
    pub fn alive(&mut self) -> Vec<i64> {
        self.players
            .into_iter()
            .filter(|uid| self.dice_count[uid] > 0)
            .map(|uid| uid)
            .collect::<Vec<_>>()
    }
    pub fn current(&mut self) -> i64 {
        self.players[__pymod(self.turn_index, ((self.players).len() as i64))]
    }
    pub fn finished(&mut self) -> bool {
        self.winner.is_some()
    }
    pub fn total_dice(&mut self) -> i64 {
        self.dice_count.values().into_iter().sum::<i64>()
    }
    pub fn all_dice(&mut self) -> Vec<i64> {
        let mut out: Vec<i64> = vec![];
        for uid in self.alive() {
            out.extend(self.hands.get(uid, vec![]));
        }
        out
    }
    pub fn _roll_all(&mut self) {
        self.hands = Some(serde_json::json!(self
            .alive()
            .into_iter()
            .map(|uid| (
                uid,
                (0..self.dice_count[uid])
                    .collect::<Vec<i64>>()
                    .into_iter()
                    .map(|_| self.rng.randint(1, 6))
                    .collect::<Vec<_>>()
            ))
            .collect::<std::collections::HashMap<_, _>>()));
    }
    pub fn _set_turn_to(&mut self, user_id: i64) {
        self.turn_index = Some(serde_json::json!(self.players.index(user_id)));
    }
    pub fn _advance_turn(&mut self) {
        for _ in 0..((self.players).len() as i64) {
            self.turn_index = __pymod(self.turn_index + 1, ((self.players).len() as i64));
            if self.dice_count[self.current()] > 0 {
                return;
            }
        }
    }
    pub fn place_bid(&mut self, user_id: i64, count: i64, face: i64) -> bool {
        if self.finished() || user_id != self.current() {
            return false;
        }
        if self.bid.is_some() && self.bidder == user_id {
            return false;
        }
        if !(is_legal_raise(self.bid, (count, face))) {
            return false;
        }
        self.bid = Some((count, face));
        self.bidder = Some(user_id);
        self._advance_turn();
        true
    }
    pub fn challenge<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `challenge` return type annotation has no Rust equivalent")
    }
    pub fn _next_alive(&mut self, user_id: i64) -> i64 {
        let mut i = self.players.index(user_id);
        for step in 1..((self.players).len() as i64) + 1 {
            let mut cand = self.players[__pymod(i + step, ((self.players).len() as i64))];
            if self.dice_count[cand] > 0 {
                return cand;
            }
        }
        user_id
    }
}

fn main() {}
