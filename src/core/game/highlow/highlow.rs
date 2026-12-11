//! ハイ＆ロー（ソロ・ストリーク型）の純粋ロジック。
//!
//! 山札（52枚）から1枚を見せ、次のカードが「高い」か「低い」かを当て続ける。
//! 連続正解（ストリーク）がスコア。同点（同じ数字）は外れにせず、その札を
//! 今のカードにして「続ける／ここでやめる」を選べる引き分け扱いにする
//! （2026-11-07 仕様変更。以前は同点=外れだった）。賭け要素は無く、記録は
//! core/game/hub/game_records.py の highlow 区分に残す。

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
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}

// from __future__ import annotations (compile-time only)

// import random (mapped)

pub const SUITS: (&str, &str, &str, &str) = ("♠", "♥", "♦", "♣");

pub fn rank_label(rank: i64) -> String {
    __str_of(&__get_or(
        &HashMap::from([(11, "J"), (12, "Q"), (13, "K"), (14, "A")]),
        rank,
        serde_json::json!(format!("{}", rank)),
    ))
}

// UNIMPLEMENTED: function `card_label` has unannotated parameter(s): card (core/game/highlow/highlow.py:22:0)

// UNIMPLEMENTED: function `new_deck` has unannotated parameter(s): rng (core/game/highlow/highlow.py:27:0)

pub struct HighLowGame {
    pub rng: Option<Value>,
    pub deck: Option<Value>,
    pub current: Option<Value>,
    pub streak: i64,
    pub finished: bool,
    pub cleared: bool,
    pub last_drawn: Option<Value>,
    pub last_outcome: Option<String>,
}
impl HighLowGame {
    pub fn new(rng: Value) -> Self {
        let mut __this = Self {
            rng: None,
            deck: None,
            current: None,
            streak: 0i64,
            finished: false,
            cleared: false,
            last_drawn: None,
            last_outcome: None,
        };
        __this.rng = Some(serde_json::json!(__truthy(&rng) || random.Random()));
        __this.deck = Some(serde_json::json!(new_deck(__this.rng)));
        __this.current = Some(serde_json::json!(__this.deck.pop()));
        __this.streak = 0;
        __this.finished = false;
        __this.cleared = false;
        __this.last_drawn = None;
        __this.last_outcome = None;
        __this
    }
    pub fn remaining(&mut self) -> i64 {
        ((self.deck).len() as i64)
    }
    pub fn guess(&mut self, direction: String) -> bool {
        if self.finished || !((self.deck).is_some()) {
            return false;
        }
        let mut nxt = self.deck.pop();
        self.last_drawn = Some(serde_json::json!(nxt));
        if nxt[0 as usize] == self.current[0 as usize] {
            self.last_outcome = Some("tie".to_string());
            self.current = Some(serde_json::json!(nxt));
            if !((self.deck).is_some()) {
                self.finished = true;
            }
            return false;
        }
        if direction.as_str() == "high" {
            let mut correct = nxt[0 as usize] > self.current[0 as usize];
        } else {
            let mut correct = nxt[0 as usize] < self.current[0 as usize];
        }
        self.current = Some(serde_json::json!(nxt));
        self.last_outcome = Some(if correct { "correct" } else { "wrong" }.to_string());
        if correct {
            self.streak += 1;
            if !((self.deck).is_some()) {
                self.finished = true;
                self.cleared = true;
            }
        } else {
            self.finished = true;
        }
        correct
    }
}

pub fn main() {
    let mut RANKS = (2..15).collect::<Vec<i64>>();
}
