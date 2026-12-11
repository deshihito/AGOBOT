//! にょっきゲーム（元ネタ: たけのこニョッキ）の進行ロジック（Discord 非依存）。
//!
//! 順番は決まっておらず、各プレイヤーが自分のタイミングで次の番号を
//! チャットで「1ニョッキ！」のように宣言する。宣言はこのモジュールの
//! ``parse_declaration`` で全文一致のパターンとして判定する。
//!
//! ルール:
//! - 対象番号への最初の正しい宣言が来たら、その人は勝ち抜け候補になる。
//!   最初の宣言から ``GRACE_SECONDS`` 以内に同じ番号をもう1人が宣言したら
//!   「同時宣言（カブり）」で両者とも1アウトを取り、ラウンドは終了する。
//!   猶予を過ぎれば最初の宣言者が勝ち抜け、対象番号が次へ進む。
//! - 対象でない番号を宣言した人は1アウトを取り、そのラウンドは退場
//!   （ラウンド自体は続く）。
//! - 宣言が無いままウィンドウ（``WINDOW_SECONDS``）が過ぎたら1回だけ
//!   延長し、それでも無ければアウト無しでラウンドを強制終了する。
//! - 勝ち抜けが進んで未宣言が1人だけ残ったら、その人が1アウトを取って
//!   ラウンド終了。3アウトで脱落。脱落者を除いて1人だけ残れば優勝、
//!   全員が同時に脱落条件に達したら引き分け。``MAX_ROUNDS`` ラウンドで
//!   決着しなければ、アウトの少ない人の勝ち（同数なら共同優勝）。
//!
//! 時刻は呼び出し側が単調時計の秒で渡す前提（テストで差し替え可能にする）。

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// import random (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `unicodedata` has no Rust mapping (core/game/nyokki/nyokki.py:26:0)

pub const MIN_PLAYERS: i64 = 2;

pub const MAX_PLAYERS: i64 = 8;

pub const MAX_OUTS: i64 = 3;

pub const MAX_ROUNDS: i64 = 10;

pub const WINDOW_SECONDS: f64 = 10.0;

pub const GRACE_SECONDS: f64 = 2.0;

pub const CPU_DECLARE_CHANCE: f64 = 0.8;

pub const CPU_WRONG_CHANCE: f64 = 0.1;

pub fn __data__DECLARATION_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^(\\d{1,2})\\s*(?:ニョッキ|にょっき)[!。.…ー~]*$"))
}

// UNIMPLEMENTED: function `parse_declaration` has unannotated parameter(s): text (core/game/nyokki/nyokki.py:42:0)

pub struct NyokkiSession {
    pub players: Option<Value>,
    pub cpu_ids: Option<Value>,
    pub rng: Option<Value>,
    pub outs: Option<Value>,
    pub eliminated: Option<Value>,
    pub round_no: i64,
    pub finished: bool,
    pub champions: Option<Value>,
    pub draw: bool,
    pub active: Option<Value>,
    pub escaped: Option<Value>,
    pub round_out: Option<Value>,
    pub target: i64,
    pub pending: Option<Value>,
    pub window_start: f64,
    pub extended: bool,
    pub round_over: bool,
    pub _cpu_plans: Value,
}
impl NyokkiSession {
    pub fn new(player_ids: Value, cpu_ids: Value, rng: Value) -> Self {
        let mut __this = Self {
            players: None,
            cpu_ids: None,
            rng: None,
            outs: None,
            eliminated: None,
            round_no: 0i64,
            finished: false,
            champions: None,
            draw: false,
            active: None,
            escaped: None,
            round_out: None,
            target: 0i64,
            pending: None,
            window_start: 0.0f64,
            extended: false,
            round_over: false,
            _cpu_plans: serde_json::Value::Null,
        };
        __this.players = Some(serde_json::json!(player_ids
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .collect::<Vec<_>>()));
        __this.cpu_ids = Some(serde_json::json!(cpu_ids
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .cloned()
            .collect::<std::collections::HashSet<_>>()));
        __this.rng = Some(serde_json::json!(if rng.is_some() {
            rng
        } else {
            random.Random()
        }));
        __this.outs = Some(serde_json::json!(__this
            .players
            .into_iter()
            .map(|uid| (uid, 0))
            .collect::<std::collections::HashMap<_, _>>()));
        __this.eliminated = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.round_no = 0;
        __this.finished = false;
        __this.champions = Some(serde_json::json!(vec![]));
        __this.draw = false;
        __this.active = Some(serde_json::json!(vec![]));
        __this.escaped = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.round_out = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.target = 1;
        __this.pending = None;
        __this.window_start = 0.0;
        __this.extended = false;
        __this.round_over = true;
        __this._cpu_plans = serde_json::json!({});
        __this
    }
    pub fn remaining(&mut self) {
        todo!("UNIMPLEMENTED: method `remaining` return type annotation has no Rust equivalent")
    }
    pub fn is_cpu<__T0>(&mut self, __arg0: __T0) -> bool {
        todo!("UNIMPLEMENTED: method `is_cpu` has unannotated parameter `user_id`")
    }
    pub fn result_rows(&mut self) {
        todo!("UNIMPLEMENTED: method `result_rows` return type annotation has no Rust equivalent")
    }
    pub fn start_round(&mut self, now: f64) {
        if self.finished {
            return;
        }
        self.round_no += 1;
        self.active = Some(serde_json::json!(self
            .players
            .into_iter()
            .filter(|uid| !self.eliminated.contains(&uid))
            .map(|uid| uid)
            .collect::<Vec<_>>()));
        self.escaped = Some(serde_json::json!(std::collections::HashSet::new()));
        self.round_out = Some(serde_json::json!(std::collections::HashSet::new()));
        self.target = 1;
        self.pending = None;
        self.window_start = (now as f64);
        self.extended = false;
        self.round_over = false;
        self._plan_cpu(now);
    }
    pub fn declare<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `declare` has unannotated parameter `user_id`")
    }
    pub fn _wrong_number<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_wrong_number` has unannotated parameter `user_id`")
    }
    pub fn _last_one_check(&mut self) {
        todo!(
            "UNIMPLEMENTED: method `_last_one_check` return type annotation has no Rust equivalent"
        )
    }
    pub fn _confirm_escape<__T0>(&mut self, __arg0: __T0) {
        todo!(
            "UNIMPLEMENTED: method `_confirm_escape` return type annotation has no Rust equivalent"
        )
    }
    pub fn tick<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `tick` return type annotation has no Rust equivalent")
    }
    pub fn _finish_round(&mut self) {
        todo!("UNIMPLEMENTED: method `_finish_round` return type annotation has no Rust equivalent")
    }
    pub fn _plan_cpu(&mut self, now: f64) {
        self._cpu_plans = serde_json::json!({});
        for uid in self.remaining() {
            if !self.cpu_ids.contains(&uid) {
                continue;
            }
            if self.rng.random() < CPU_DECLARE_CHANCE {
                self._cpu_plans[uid] =
                    serde_json::json!((now as f64) + self.rng.uniform(0.4, WINDOW_SECONDS - 1.0));
            }
        }
    }
    pub fn due_cpu<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `due_cpu` return type annotation has no Rust equivalent")
    }
    pub fn cpu_number<__T0>(&mut self, __arg0: __T0) -> i64 {
        todo!("UNIMPLEMENTED: method `cpu_number` has unannotated parameter `user_id`")
    }
}

fn main() {}
