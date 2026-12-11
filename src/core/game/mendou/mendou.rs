//! 「めんどうパス」（Cockroach Poker 系の押し付け合いブラフゲーム）の純ロジック。
//!
//! ルール（AGO版）: 害虫カードを「めんどうな用事」カードに読み替えた。
//! - 用事カード8種×各4枚の山から、1人5枚ずつだけ配る（残りは使わない）。
//!   配り切る旧仕様だと1ゲームが長くなりすぎたための短縮（レビュー対応
//!   2026-11-06）。負け条件（同じ用事4枚）・種×4枚の構造は維持する。
//! - 手番の人は手札1枚を裏向きで相手に渡し、「これは『○○』だ」と宣言する
//!   （宣言は嘘でもよい）。
//! - 渡された人は次のどれかを選ぶ:
//!   (a)「本当だと思う」: 宣言が本当なら渡した人が、外れていれば自分が引き取る。
//!   (b)「嘘だと思う」: 宣言が嘘なら渡した人が、本当なら自分が引き取る。
//!   (c)「回す」: 中身を自分だけ見て、まだこのカードを持っていない別の人に
//!       宣言し直して渡す。全員が一度持ったカードは最後の人が引き取るしかない。
//! - 引き取ったカードは表向きで自分の前に置く。同じ用事が4枚溜まった人の負け。
//!   チェーン開始時に手札が無い人も負け。敗者以外は全員勝ち。

use std::collections::HashMap;

use serde_json::Value;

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

// import collections (mapped)

pub const KINDS: &[&str] = &[
    "宿題",
    "残業",
    "掃除当番",
    "ゴミ出し",
    "買い出し",
    "プレゼン",
    "修理",
    "洗濯",
];

pub const COPIES: i64 = 4;

pub const LOSE_COUNT: i64 = 4;

pub const DEAL_PER_PLAYER: i64 = 5;

pub struct MendouGame {
    pub players: Option<Value>,
    pub rng: Option<Value>,
    pub dealt_total: Option<Value>,
    pub excluded_total: i64,
    pub hands: Option<Value>,
    pub fronts: Option<Value>,
    pub card: Option<String>,
    pub passer: Option<i64>,
    pub holder: Option<i64>,
    pub declaration: Option<String>,
    pub visited: Option<Value>,
    pub starter: Option<Value>,
    pub loser: Option<Value>,
    pub last_result: Option<Value>,
}
impl MendouGame {
    pub fn new(players: Vec<i64>, rng: Value) -> Self {
        let mut __this = Self {
            players: None,
            rng: None,
            dealt_total: None,
            excluded_total: 0i64,
            hands: None,
            fronts: None,
            card: None,
            passer: None,
            holder: None,
            declaration: None,
            visited: None,
            starter: None,
            loser: None,
            last_result: None,
        };
        if ((players).len() as i64) < 2 {
            __xlate_raise("ValueError", format!("{}", "2人以上必要です"));
        }
        __this.players = Some(serde_json::json!(players
            .iter()
            .cloned()
            .collect::<Vec<_>>()));
        __this.rng = Some(serde_json::json!(if rng.is_some() { rng } else { random }));
        let mut deck =
            todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
        __this.rng.shuffle(deck);
        __this.dealt_total = Some(serde_json::json!(std::cmp::min(
            ((deck).len() as i64),
            DEAL_PER_PLAYER * ((__this.players).len() as i64)
        )));
        __this.excluded_total = ((deck).len() as i64) - __this.dealt_total;
        __this.hands = Some(serde_json::json!(__this
            .players
            .into_iter()
            .map(|uid| (uid, Vec::<(String, i64)>::new()))
            .collect::<std::collections::HashMap<_, _>>()));
        for (i, kind) in todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported").into_iter().enumerate().map(|(__i, __x)| (__i as i64 + 0, __x)) {
            __this.hands[__this.players[__pymod(i, ((__this.players).len() as i64)) as usize]][kind] += 1;
        }
        __this.fronts = Some(serde_json::json!(__this
            .players
            .into_iter()
            .map(|uid| (uid, Vec::<(String, i64)>::new()))
            .collect::<std::collections::HashMap<_, _>>()));
        __this.card = None;
        __this.passer = None;
        __this.holder = None;
        __this.declaration = None;
        __this.visited = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.starter = Some(serde_json::json!(__this.players[0 as usize]));
        __this.loser = None;
        __this.last_result = None;
        __this
    }
    pub fn finished(&mut self) -> bool {
        self.loser.is_some()
    }
    pub fn chain_active(&mut self) -> bool {
        self.card.is_some()
    }
    pub fn winners(&mut self) -> Vec<i64> {
        if self.loser.is_none() {
            return vec![];
        }
        self.players
            .into_iter()
            .filter(|uid| uid != self.loser)
            .map(|uid| uid)
            .collect::<Vec<_>>()
    }
    pub fn hand_size(&mut self, user_id: i64) -> i64 {
        self.hands[user_id as usize]
            .values()
            .into_iter()
            .sum::<i64>()
    }
    pub fn must_accept(&mut self) -> bool {
        if !(self.chain_active()) {
            return false;
        }
        !(!(self.pass_targets(self.holder)).is_empty())
    }
    pub fn pass_targets(&mut self, user_id: i64) -> Vec<i64> {
        self.players
            .into_iter()
            .filter(|uid| uid != user_id && !self.visited.contains(&uid) && uid != self.holder)
            .map(|uid| uid)
            .collect::<Vec<_>>()
    }
    pub fn check_starter_can_play(&mut self) -> bool {
        if !(self.chain_active()) && self.loser.is_none() && self.hand_size(self.starter) == 0 {
            self.loser = self.starter;
            return false;
        }
        true
    }
    pub fn start_chain(
        &mut self,
        user_id: i64,
        kind: String,
        target_id: i64,
        declaration: String,
    ) -> bool {
        if self.finished() || self.chain_active() || user_id != self.starter {
            return false;
        }
        if self.hands[user_id as usize].get(kind, 0) <= 0 {
            return false;
        }
        if target_id == user_id || !self.players.contains(&target_id) {
            return false;
        }
        if !KINDS.contains(&declaration) {
            return false;
        }
        self.hands[user_id as usize][kind] -= 1;
        if self.hands[user_id as usize][kind] <= 0 {
            // UNIMPLEMENTED: statement Delete is not supported in v1 (core/game/mendou/mendou.py:100:12)
        }
        self.card = Some(kind);
        self.passer = Some(user_id);
        self.holder = Some(target_id);
        self.declaration = Some(declaration);
        self.visited = Some(serde_json::json!(std::collections::HashSet::from([
            user_id
        ])));
        true
    }
    pub fn peek(&mut self, user_id: i64) -> Option<String> {
        if self.chain_active() && user_id == self.holder {
            return self.card;
        }
        None
    }
    pub fn pass_on(&mut self, user_id: i64, target_id: i64, declaration: String) -> bool {
        if !(self.chain_active()) || user_id != self.holder {
            return false;
        }
        if !KINDS.contains(&declaration) {
            return false;
        }
        if !self.pass_targets(user_id).contains(&target_id) {
            return false;
        }
        self.visited.add(user_id);
        self.passer = Some(user_id);
        self.holder = Some(target_id);
        self.declaration = Some(declaration);
        true
    }
    pub fn accept<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `accept` return type annotation has no Rust equivalent")
    }
}

fn main() {}
