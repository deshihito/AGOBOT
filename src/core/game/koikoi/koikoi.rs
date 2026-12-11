//! 花札こいこい（2人・3局戦）の純粋ロジック。
//!
//! 札は月（1〜12）×4枚の48枚。種別は 光／種／短冊／カス で、役判定に使う
//! 固有タグ（鶴・幕・月・雨・鳳凰・猪・蝶・鹿・盃など）を持つ。
//!
//! 役（主要役のみ）:
//! - 五光10 / 四光8（雨入りは7）/ 三光5（雨は含まない3枚）
//! - 猪鹿蝶5（種が1枚増えるごとに+1）
//! - 赤短5・青短5（短冊が1枚増えるごとに+1）
//! - 短冊5枚5（+1/枚）/ 種5枚5（+1/枚）/ カス10枚5（+1/枚）
//! - 月見5（月＋盃）/ 花見5（幕＋盃）
//! 複数の役は合算する。
//!
//! 進行: 手札から1枚出す（同じ月の札が場にあれば取り、2枚あれば選ぶ、
//! 3枚あれば全部取る）→ 山から1枚めくって同じ処理 → 役が増えていたら
//! 「こいこい（続行）」か「勝負（確定）」を選ぶ。勝負で局終了。
//! 得点の倍加: 相手がこいこいしていたら×2、勝者の役点が7点以上でも×2
//! （両方なら×4）。手札が尽きたら、役のある側（両方あれば高得点側）が
//! その点数で局を取り、両方なければ流局。3局の合計点で勝敗を決める。
//! 場に同じ月が3枚配られた場合は配り直す。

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

// from __future__ import annotations (compile-time only)

// import random (mapped)

pub const MONTH_NAMES: &[(i64, &str)] = &[
    (1, "松"),
    (2, "梅"),
    (3, "桜"),
    (4, "藤"),
    (5, "菖蒲"),
    (6, "牡丹"),
    (7, "萩"),
    (8, "芒"),
    (9, "菊"),
    (10, "紅葉"),
    (11, "雨"),
    (12, "桐"),
];

pub const KIND_VALUES: &[(&str, i64)] =
    &[("hikari", 20), ("tane", 10), ("tanzaku", 5), ("kasu", 1)];

pub const TOTAL_ROUNDS: i64 = 3;

pub fn card_label(card_id: i64) -> String {
    let mut c = CARDS[card_id as usize];
    format!("{}月・{}", c["month"], c["name"])
}

// UNIMPLEMENTED: function `evaluate` has unannotated parameter(s): cards (core/game/koikoi/koikoi.py:55:0)

pub struct KoikoiMatch {
    pub players: Option<Value>,
    pub rng: Option<Value>,
    pub scores: Option<Value>,
    pub round_no: i64,
    pub match_winner: Option<Value>,
    pub dealer: Option<Value>,
    pub hands: Value,
    pub field: Option<Value>,
    pub deck: Option<Value>,
    pub captured: Option<Value>,
    pub koikoi_counts: Option<Value>,
    pub checked_points: Option<Value>,
    pub current: Option<Value>,
    pub phase: String,
    pub pending: Value,
    pub round_over: bool,
    pub round_result: Value,
}
impl KoikoiMatch {
    pub fn new(player_ids: Value, rng: Value) -> Self {
        let mut __this = Self {
            players: None,
            rng: None,
            scores: None,
            round_no: 0i64,
            match_winner: None,
            dealer: None,
            hands: serde_json::Value::Null,
            field: None,
            deck: None,
            captured: None,
            koikoi_counts: None,
            checked_points: None,
            current: None,
            phase: String::new(),
            pending: serde_json::Value::Null,
            round_over: false,
            round_result: serde_json::Value::Null,
        };
        let mut ids = player_ids
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .collect::<Vec<_>>();
        if ((ids).len() as i64) != 2 {
            __xlate_raise("ValueError", format!("{}", "こいこいは2人です"));
        }
        __this.players = Some(serde_json::json!(ids));
        __this.rng = Some(serde_json::json!(__truthy(&rng) || random.Random()));
        __this.scores = Some(serde_json::json!(ids
            .into_iter()
            .map(|pid| (pid, 0))
            .collect::<std::collections::HashMap<_, _>>(
        )));
        __this.round_no = 0;
        __this.match_winner = None;
        __this.start_round();
        __this
    }
    pub fn start_round(&mut self) {
        self.round_no += 1;
        let mut dealer = self.players[__pymod(self.round_no - 1, 2) as usize];
        self.dealer = Some(serde_json::json!(dealer));
        while true {
            let mut deck = (0..48)
                .collect::<Vec<i64>>()
                .into_iter()
                .collect::<Vec<_>>();
            self.rng.shuffle(deck);
            self.hands = serde_json::json!({ self.players[0 as usize]: vec![], self.players[1 as usize]: vec![] });
            for _ in 0..8 {
                for pid in self.players.into_iter() {
                    self.hands
                        .get(pid as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone()
                        .push(deck.pop());
                }
            }
            self.field = Some(serde_json::json!((0..8)
                .collect::<Vec<i64>>()
                .into_iter()
                .map(|_| deck.pop())
                .collect::<Vec<_>>()));
            let mut counts = serde_json::json!({});
            for c in self.field.into_iter() {
                counts[CARDS[c]["month"]] = serde_json::json!(
                    __get_or(&counts, CARDS[c]["month"], serde_json::json!(0)) + 1
                );
            }
            if max(counts.as_object().unwrap().values()) < 3 {
                self.deck = Some(serde_json::json!(deck));
                break;
            }
        }
        self.captured = Some(serde_json::json!(self
            .players
            .into_iter()
            .map(|pid| (pid, vec![]))
            .collect::<std::collections::HashMap<_, _>>()));
        self.koikoi_counts = Some(serde_json::json!(self
            .players
            .into_iter()
            .map(|pid| (pid, 0))
            .collect::<std::collections::HashMap<_, _>>()));
        self.checked_points = Some(serde_json::json!(self
            .players
            .into_iter()
            .map(|pid| (pid, 0))
            .collect::<std::collections::HashMap<_, _>>()));
        self.current = Some(serde_json::json!(dealer));
        self.phase = "play".to_string();
        self.pending = serde_json::Value::Null;
        self.round_over = false;
        self.round_result = serde_json::Value::Null;
    }
    pub fn opponent<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `opponent` has unannotated parameter `player`")
    }
    pub fn _field_matches<__T0>(&mut self, __arg0: __T0) {
        todo!(
            "UNIMPLEMENTED: method `_field_matches` return type annotation has no Rust equivalent"
        )
    }
    pub fn play_hand<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `play_hand` has unannotated parameter `player`")
    }
    pub fn choose_capture<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `choose_capture` has unannotated parameter `player`")
    }
    pub fn _resolve_placement<__T0, __T1, __T2>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
    ) {
        todo!("UNIMPLEMENTED: method `_resolve_placement` has unannotated parameter `player`")
    }
    pub fn _take<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_take` has unannotated parameter `player`")
    }
    pub fn _draw_step<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_draw_step` has unannotated parameter `player`")
    }
    pub fn _after_draw<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_after_draw` has unannotated parameter `player`")
    }
    pub fn decide<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `decide` has unannotated parameter `player`")
    }
    pub fn _next_turn_or_finish<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_next_turn_or_finish` has unannotated parameter `event`")
    }
    pub fn _advance<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_advance` has unannotated parameter `event`")
    }
    pub fn _finish_round<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_finish_round` has unannotated parameter `winner`")
    }
}

// UNIMPLEMENTED: function `_capture_gain` has unannotated parameter(s): player, take_id (core/game/koikoi/koikoi.py:307:0)

// UNIMPLEMENTED: function `cpu_choose_play` has unannotated parameter(s): player (core/game/koikoi/koikoi.py:315:0)

// UNIMPLEMENTED: function `cpu_choose_capture` has unannotated parameter(s): player, candidates (core/game/koikoi/koikoi.py:334:0)

// UNIMPLEMENTED: function `cpu_decide` has unannotated parameter(s): player (core/game/koikoi/koikoi.py:338:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _CARD_TABLE = vec![
            (1, "hikari", "松に鶴", "crane"),
            (1, "tanzaku", "松の赤短", "redtan"),
            (1, "kasu", "松のカス", ()),
            (1, "kasu", "松のカス", ()),
            (2, "tane", "梅に鶯", "bird"),
            (2, "tanzaku", "梅の赤短", "redtan"),
            (2, "kasu", "梅のカス", ()),
            (2, "kasu", "梅のカス", ()),
            (3, "hikari", "桜に幕", "curtain"),
            (3, "tanzaku", "桜の赤短", "redtan"),
            (3, "kasu", "桜のカス", ()),
            (3, "kasu", "桜のカス", ()),
            (4, "tane", "藤に郭公", ()),
            (4, "tanzaku", "藤の短冊", ()),
            (4, "kasu", "藤のカス", ()),
            (4, "kasu", "藤のカス", ()),
            (5, "tane", "菖蒲に八橋", ()),
            (5, "tanzaku", "菖蒲の短冊", ()),
            (5, "kasu", "菖蒲のカス", ()),
            (5, "kasu", "菖蒲のカス", ()),
            (6, "tane", "牡丹に蝶", "butterfly"),
            (6, "tanzaku", "牡丹の青短", "bluetan"),
            (6, "kasu", "牡丹のカス", ()),
            (6, "kasu", "牡丹のカス", ()),
            (7, "tane", "萩に猪", "boar"),
            (7, "tanzaku", "萩の短冊", ()),
            (7, "kasu", "萩のカス", ()),
            (7, "kasu", "萩のカス", ()),
            (8, "hikari", "芒に月", "moon"),
            (8, "tane", "芒に雁", ()),
            (8, "kasu", "芒のカス", ()),
            (8, "kasu", "芒のカス", ()),
            (9, "tane", "菊に盃", "sake"),
            (9, "tanzaku", "菊の青短", "bluetan"),
            (9, "kasu", "菊のカス", ()),
            (9, "kasu", "菊のカス", ()),
            (10, "tane", "紅葉に鹿", "deer"),
            (10, "tanzaku", "紅葉の青短", "bluetan"),
            (10, "kasu", "紅葉のカス", ()),
            (10, "kasu", "紅葉のカス", ()),
            (11, "hikari", "雨（小野道風）", "rain"),
            (11, "tane", "柳に燕", ()),
            (11, "tanzaku", "柳の短冊", ()),
            (11, "kasu", "柳のカス", ()),
            (12, "hikari", "桐に鳳凰", "phoenix"),
            (12, "kasu", "桐のカス", ()),
            (12, "kasu", "桐のカス", ()),
            (12, "kasu", "桐のカス", ()),
        ];
        let mut CARDS = _CARD_TABLE
            .iter()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|__comp_item| {
                let (i, (m, k, n, t)) = __comp_item.clone();
                Some((
                    i,
                    serde_json::json!({ "month": m, "kind": k, "name": n, "tag": t }),
                ))
            })
            .collect::<std::collections::HashMap<_, _>>();
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
