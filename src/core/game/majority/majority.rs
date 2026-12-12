//! マジョリティ連想ゲームのお題バンクと集計ロジック（Discord 非依存）。
//!
//! お題に対して全員が答えを出し、同じ答えを書いた人数が多いほど得点。
//! 表記ゆれの吸収は v1 では「前後の空白を取り、英字を小文字にそろえる」
//! まで（曖昧なマッチはしない）。得点は同じ答えの人数（自分を含む）で、
//! 1人だけの答えは 0 点。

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

// UNIMPLEMENTED: import `unicodedata` has no Rust mapping (core/game/majority/majority.py:9:0)

pub const TOPICS: &[&str] = &[
    "赤い食べ物といえば？",
    "コンビニで買う飲み物といえば？",
    "動物園で一番人気の動物といえば？",
    "冬に食べたい鍋の具材といえば？",
    "学校の教科といえば？",
    "丸いものといえば？",
    "日本の都道府県といえば？",
    "誕生日ケーキに乗っているものといえば？",
    "雨の日に必要なものといえば？",
    "楽器といえば？",
    "スポーツといえば？",
    "黄色い果物といえば？",
    "朝ごはんの定番といえば？",
    "海の生き物といえば？",
    "四季の中で一番人気の季節は？",
    "カレーの辛さの好みは？",
    "文房具といえば？",
    "乗り物といえば？",
    "花といえば？",
    "甘いお菓子といえば？",
    "休みの日にすることといえば？",
    "色といえば？",
    "犬の名前で多そうなのは？",
    "魔法で使ってみたい能力といえば？",
    "寿司のネタといえば？",
];

pub fn normalize_answer(text: String) -> String {
    unicodedata
        .normalize("NFKC", format!("{}", text))
        .strip()
        .lower()
}

#[derive(Debug)]
pub struct MajoritySession {
    pub topics: Option<Value>,
    pub players: Value,
    pub index: i64,
    pub answers: Value,
    pub finished: bool,
}
impl MajoritySession {
    pub fn new(topics: Value) -> Self {
        let mut __this = Self {
            topics: None,
            players: serde_json::Value::Null,
            index: 0i64,
            answers: serde_json::Value::Null,
            finished: false,
        };
        __this.topics = Some(serde_json::json!(topics
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .collect::<Vec<_>>()));
        __this.players = serde_json::json!({});
        __this.index = -1;
        __this.answers = serde_json::json!({});
        __this.finished = false;
        __this
    }
    pub fn add_player<__T0>(&mut self, __arg0: __T0) -> bool {
        todo!("UNIMPLEMENTED: method `add_player` has unannotated parameter `user_id`")
    }
    // UNIMPLEMENTED: return type of `current_topic` cannot be determined uniquely from its return statements (core/game/majority/majority.py:60:4)
    // UNIMPLEMENTED: return type of `next_round` cannot be determined uniquely from its return statements (core/game/majority/majority.py:65:4)
    pub fn submit<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> bool {
        todo!("UNIMPLEMENTED: method `submit` has unannotated parameter `user_id`")
    }
    pub fn all_answered(&mut self) -> bool {
        __truthy(&self.players)
            && self
                .players
                .as_array()
                .into_iter()
                .flat_map(|__a| __a.iter().cloned())
                .all(|uid| self.answers.get(&*uid).is_some())
    }
    pub fn tally(&mut self) {
        todo!("UNIMPLEMENTED: method `tally` return type annotation has no Rust equivalent")
    }
    pub fn standings(&mut self) {
        todo!("UNIMPLEMENTED: method `standings` return type annotation has no Rust equivalent")
    }
    pub fn winners(&mut self) {
        todo!("UNIMPLEMENTED: method `winners` return type annotation has no Rust equivalent")
    }
}

fn main() {}
