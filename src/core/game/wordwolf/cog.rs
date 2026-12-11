//! ワードウルフ: 1 人だけ違うお題を持つ「ウルフ」を、会話から見つけ出すゲーム。
//!
//! - 状態はチャンネルごとの WordWolfSession で持ち、Cog は channel_id -> session の
//!   dict だけを持つ。以前は Cog の単一フィールド（self.game_running 等）だったため、
//!   Bot 全体で同時に 1 ゲームしか開けなかった。
//! - 募集の 60 秒待ちと本編タイマー（1 分ごとの経過報告）はセッション側が担う。
//! - ルール・お題・勝利数記録（core/game/hub/party_ranking.py）の挙動は従来どおり。

use serde_json::Value;

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/wordwolf/cog.py:10:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, original_response_or_none, safe_delete (core/game/wordwolf/cog.py:12:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/wordwolf/cog.py:13:0)

// project import `core.game.hub` resolved via crate::

// import asyncio (mapped)

// import logging (mapped)

// import random (mapped)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.wordwolf.cog"))
}

pub const RECRUIT_SECONDS: i64 = 60;

pub const CHAT_MINUTES: i64 = 5;

pub const LIST_NAMES: &[(&str, &str)] = &[
    ("standard", "標準"),
    ("starail", "崩壊：スターレイル"),
    ("genshin", "原神"),
];

pub struct WordWolfSession {
    pub cog: Option<Value>,
    pub channel: Option<Value>,
    pub channel_id: Option<Value>,
    pub wordlist: String,
    pub game_running: bool,
    pub players: Option<Value>,
    pub alive_players: Option<Value>,
    pub wolf: Option<Value>,
    pub player_words: Value,
    pub remaining_challenges: i64,
    pub last_notice: Option<Value>,
}
impl WordWolfSession {
    pub fn new(cog: Value, channel: Value, wordlist: String) -> Self {
        let mut __this = Self {
            cog: None,
            channel: None,
            channel_id: None,
            wordlist: String::new(),
            game_running: false,
            players: None,
            alive_players: None,
            wolf: None,
            player_words: serde_json::Value::Null,
            remaining_challenges: 0i64,
            last_notice: None,
        };
        __this.cog = Some(cog);
        __this.channel = Some(channel);
        __this.channel_id = Some(serde_json::json!(channel.id));
        __this.wordlist = wordlist;
        __this.game_running = false;
        __this.players = Some(serde_json::json!(vec![]));
        __this.alive_players = Some(serde_json::json!(vec![]));
        __this.wolf = None;
        __this.player_words = serde_json::json!({});
        __this.remaining_challenges = 3;
        __this.last_notice = None;
        __this
    }
    pub fn list_name(&mut self) -> String {
        LIST_NAMES
            .iter()
            .find(|(__k, _)| *__k == self.wordlist.as_str())
            .map(|(_, __v)| *__v)
            .unwrap_or("標準")
            .to_string()
    }
    pub async fn notice(&mut self, title: String, body: String) {
        let mut old = self.last_notice;
        if old.is_some() {
            self.last_notice = None;
            (safe_delete(old)).await;
        }
        self.last_notice = Some(serde_json::json!((self.channel.send()).await));
    }
    pub async fn finish_recruitment<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `finish_recruitment` has unannotated parameter `lobby`")
    }
    pub async fn begin(&mut self) {
        let mut pool = self
            .cog
            .word_pools
            .get(self.wordlist, self.cog.word_pools["standard"]);
        let mut selected_words = _RNG.sample(pool, 2);
        let (mut common_word, mut wolf_word) = selected_words;
        self.wolf = Some(serde_json::json!(_RNG.choice(self.players)));
        self.alive_players = Some(serde_json::json!(self.players.copy()));
        for p in self.players.into_iter() {
            self.player_words[p.id] = serde_json::json!(if p == self.wolf {
                wolf_word
            } else {
                common_word
            });
        }
        let mut check_view = CheckWordPanel::new(self);
        let mut body = format!("参加者: {}\nリスト: **{}** / 各自ボタンでワードを確認してください。\n**【ルール】メンションで判定（全体で残り {} 回まで）**", self.players.into_iter().map(|p| p.display_name).collect::<Vec<_>>().join(", "), self.list_name(), self.remaining_challenges);
        check_view.set_content();
        (game_panels.replace(self.channel, "party")).await;
        self.game_running = true;
        todo!("UNIMPLEMENTED: `asyncio.create_task()` requires an async runtime (tokio/async-std) and is unsupported");
    }
    pub async fn game_timer(&mut self) {
        for i in (CHAT_MINUTES - 1..0).step_by(-1 as usize) {
            (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
            if !(self.game_running) {
                return;
            }
            let mut alive_names = self
                .alive_players
                .into_iter()
                .map(|p| p.display_name)
                .collect::<Vec<_>>();
            (self.notice(
                "経過報告",
                format!(
                    "**残り {} 分** / **チャレンジ残り: {}回**\n生存者: {}",
                    i,
                    self.remaining_challenges,
                    alive_names.join(", ")
                ),
            ))
            .await;
        }
        (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        if self.game_running {
            (self.cog.end_game(self.channel, "time_up")).await;
        }
    }
    pub async fn execute_challenge<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `execute_challenge` has unannotated parameter `challenger`")
    }
}

// UNIMPLEMENTED: class CustomWordWolf: inheritance from commands.Cog is not supported in v1 (core/game/wordwolf/cog.py:164:0)

// UNIMPLEMENTED: class CheckWordPanel: inheritance from GamePanelView is not supported in v1 (core/game/wordwolf/cog.py:323:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/wordwolf/cog.py:350:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register("wordwolf".to_string());
    let mut _RNG = random.SystemRandom();
    let mut CheckWordView = CheckWordPanel;
}
