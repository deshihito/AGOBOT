//! クイズ大会の進行ロジック（Discord 非依存）。
//!
//! スコア: 正解で 100 点 ＋ 速度ボーナス（制限時間の残り割合 × 50 を切り捨て）
//! ＋ 連続正解ボーナス（連続正解数 × 10、上限 50）。不正解で連続はリセット。
//! 途中参加は、次の問題からそのまま回答に参加できる。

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
        std::panic::set_hook(std::boxed::Box::new(move |info| {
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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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

pub const BASE_POINTS: i64 = 100;

pub const SPEED_BONUS_MAX: i64 = 50;

pub const STREAK_BONUS_PER: i64 = 10;

pub const STREAK_BONUS_MAX: i64 = 50;

pub fn points_for(is_correct: bool, remaining_ratio: f64, streak_after: i64) -> i64 {
    if !(is_correct) {
        return 0;
    }
    let mut speed = ((0.0).max((1.0).min(remaining_ratio)) * (SPEED_BONUS_MAX as f64) as i64);
    let mut streak_bonus = std::cmp::min(
        STREAK_BONUS_MAX,
        std::cmp::max(0, streak_after - 1) * STREAK_BONUS_PER,
    );
    BASE_POINTS + speed + streak_bonus
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct QuizSession {
    pub questions: Vec<Value>,
    pub players: Value,
    pub index: i64,
    pub answers: Value,
    pub finished: bool,
}
impl QuizSession {
    pub fn __xlate_placeholder() -> Self {
        Self {
            questions: Vec::new(),
            players: serde_json::Value::Null,
            index: 0i64,
            answers: serde_json::Value::Null,
            finished: false,
        }
    }
    pub fn new(questions: Vec<Value>) -> Self {
        let mut __this = Self {
            questions: Vec::new(),
            players: serde_json::Value::Null,
            index: 0i64,
            answers: serde_json::Value::Null,
            finished: false,
        };
        __this.questions = questions.iter().cloned().collect::<Vec<_>>();
        __this.players = serde_json::Value::Object(vec![].into_iter().collect());
        __this.index = -1;
        __this.answers = serde_json::Value::Object(vec![].into_iter().collect());
        __this.finished = false;
        __this
    }
    pub fn add_player(&mut self, user_id: i64) -> bool {
        if self.players.get(&user_id).is_some() {
            return false;
        }
        self.players[user_id] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (("score").to_string(), serde_json::to_value(&(0)).unwrap()),
                    (("streak").to_string(), serde_json::to_value(&(0)).unwrap()),
                    (("correct").to_string(), serde_json::to_value(&(0)).unwrap()),
                    (
                        ("answered").to_string(),
                        serde_json::to_value(&(0)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        true
    }
    pub fn current(&mut self) -> Option<Value> {
        if {
            let __cmp_0 = self.index;
            (0 <= __cmp_0) && (__cmp_0 < ((self.questions).len() as i64))
        } {
            return Some(__xlate_index(&self.questions, self.index as i64));
        }
        {
            None
        }
    }
    pub fn next_question(&mut self) -> Option<Value> {
        self.index += 1;
        self.answers = serde_json::Value::Object(vec![].into_iter().collect());
        if self.index >= ((self.questions).len() as i64) {
            self.finished = true;
            return { None };
        }
        self.current().clone()
    }
    pub fn submit<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) -> bool {
        todo!("UNIMPLEMENTED: method `submit` has unannotated parameter `user_id`")
    }
    pub fn all_answered(&mut self) -> bool {
        __truthy(&(self.players)) && {
            let __v = (self.players);
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        }
        .all(|uid| self.answers.get(&(*uid)).is_some())
    }
    pub fn close_question(&mut self) -> Value {
        let mut q = self.current();
        let mut gained = serde_json::Value::Object(vec![].into_iter().collect());
        if q.is_none() {
            return gained;
        }
        for (uid, entry) in self.players.as_object().unwrap().iter() {
            if !self.answers.get(uid).is_some() {
                entry["streak"] = serde_json::to_value(&(0)).unwrap();
                gained[uid] = serde_json::to_value(&(0)).unwrap();
                continue;
            }
            let (mut choice, mut ratio) = (self.answers)
                .get(uid)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", uid)))
                .clone();
            let mut is_correct = choice
                == (q.clone().unwrap())
                    .get("answer")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "answer")))
                    .clone();
            (entry)
                .get("answered")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "answered")))
                .clone() += 1;
            if is_correct {
                (entry)
                    .get("streak")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "streak")))
                    .clone() += 1;
                (entry)
                    .get("correct")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "correct")))
                    .clone() += 1;
            } else {
                entry["streak"] = serde_json::to_value(&(0)).unwrap();
            }
            let mut pts = points_for(
                is_correct,
                (ratio).as_f64().unwrap(),
                ((entry)
                    .get("streak")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "streak")))
                    .clone())
                .as_i64()
                .unwrap(),
            );
            (entry)
                .get("score")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "score")))
                .clone() += pts;
            gained[uid] = serde_json::to_value(&(pts)).unwrap();
        }
        gained
    }
    pub fn standings(&mut self) -> Vec<Value> {
        let mut rows = self
            .players
            .as_object()
            .unwrap()
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<(String, serde_json::Value)>>()
            .iter()
            .filter_map(|__comp_item| {
                let (uid, e) = __comp_item.clone();
                Some((
                    uid,
                    (e).get("score")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "score")))
                        .clone(),
                    (e).get("correct")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "correct")))
                        .clone(),
                    (e).get("answered")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "answered")))
                        .clone(),
                ))
            })
            .collect::<Vec<_>>();
        {
            let mut __v = rows.clone();
            let __kf = |r| (-r[1 as usize], -r[2 as usize], r[0 as usize]);
            __v.sort_by(|__a, __b| {
                __kf(__a)
                    .partial_cmp(&__kf(__b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if false {
                __v.reverse();
            }
            __v
        }
    }
    pub fn winners(&mut self) -> Vec<Value> {
        let mut rows = self.standings();
        if !(!(rows).is_empty()) {
            return Vec::<serde_json::Value>::new();
        }
        let mut top = (__xlate_index(&rows, 0 as i64))
            .get((1) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone();
        rows.iter()
            .filter_map(|__comp_item| {
                let (uid, score, _c, _a) = __comp_item.clone();
                if score == top {
                    Some(uid)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    }
}

fn main() {}
