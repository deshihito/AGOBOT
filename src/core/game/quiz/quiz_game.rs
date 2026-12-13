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
    pub questions: Option<Value>,
    pub players: Value,
    pub index: i64,
    pub answers: Value,
    pub finished: bool,
}
impl QuizSession {
    pub fn __xlate_placeholder() -> Self {
        Self {
            questions: None,
            players: serde_json::Value::Null,
            index: 0i64,
            answers: serde_json::Value::Null,
            finished: false,
        }
    }
    pub fn new(questions: Value) -> Self {
        let mut __this = Self {
            questions: None,
            players: serde_json::Value::Null,
            index: 0i64,
            answers: serde_json::Value::Null,
            finished: false,
        };
        __this.questions = Some(
            serde_json::to_value(
                &({
                    let __v = (questions);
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
                .collect::<Vec<_>>()),
            )
            .unwrap(),
        );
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
            return Some(self.questions[self.index as usize]);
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
    pub fn close_question(&mut self) {
        todo!(
            "UNIMPLEMENTED: method `close_question` return type annotation has no Rust equivalent"
        )
    }
    pub fn standings(&mut self) {
        todo!("UNIMPLEMENTED: method `standings` return type annotation has no Rust equivalent")
    }
    pub fn winners(&mut self) {
        todo!("UNIMPLEMENTED: method `winners` return type annotation has no Rust equivalent")
    }
}

fn main() {}
