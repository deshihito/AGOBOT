use std::collections::HashMap;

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

// import logging (mapped)

// typing import (Optional) (erased)

// import asyncio (mapped)

// import random (mapped)

// import collections (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/game.py:7:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::SUCCESS;

// project import `core.game.jinrou` resolved via crate::

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/game.py:11:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/jinrou/game.py:12:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// project import `core.game.hub` resolved via crate::

// import math (mapped)

// project import `config` resolved via crate::

// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): * (core/game/jinrou/game.py:19:0)

pub struct JinrouGame {
    pub is_running: bool,
    pub players: Vec<Value>,
    pub roles: Value,
    pub display_roles: Value,
    pub ura_reveal_triggers: Value,
    pub aho_fake_role: Value,
    pub alive_players: Vec<Value>,
    pub last_speak_time: Value,
    pub night_actions: Value,
    pub voted_count: Value,
    pub last_executed: Option<Value>,
    pub game_channel: Option<Value>,
    pub used_hadouhou: bool,
    pub day_count: i64,
    pub wan_owner: Value,
    pub masai_evasion: Value,
    pub silenced_players: Option<Value>,
    pub chairman_skip_event: Option<Value>,
    pub chairman_ketsugu_used: bool,
    pub chairman_ketsugu_target: Option<Value>,
    pub chairman_forced_vote: bool,
    pub chairman_vote_event: Option<Value>,
    pub in_discussion: bool,
    pub in_night_phase: bool,
    pub riacchu_pairs: Vec<Value>,
    pub kizoku_slave: Value,
    pub musician_party_used: bool,
    pub required_roles: Vec<Value>,
    pub excluded_roles: Vec<Value>,
    pub host_id: Option<Value>,
    pub game_mode: String,
    pub mokumoku_turns: i64,
    pub yandere_targets: Value,
    pub is_global: bool,
    pub channels: Vec<Value>,
    pub _original_channel: Option<Value>,
    pub review: Vec<Value>,
    pub review_divines: Value,
    pub ai_fill: bool,
    pub ai_players: Value,
    pub ai_private: Value,
    pub ai_public_log: Vec<Value>,
    pub ai_claims: Vec<Value>,
    pub ai_fallbacks: Vec<Value>,
    pub _ai_tasks: Option<Value>,
    pub started: bool,
}
impl JinrouGame {
    pub fn new() -> Self {
        let mut __this = Self {
            is_running: false,
            players: Vec::new(),
            roles: serde_json::Value::Null,
            display_roles: serde_json::Value::Null,
            ura_reveal_triggers: serde_json::Value::Null,
            aho_fake_role: serde_json::Value::Null,
            alive_players: Vec::new(),
            last_speak_time: serde_json::Value::Null,
            night_actions: serde_json::Value::Null,
            voted_count: serde_json::Value::Null,
            last_executed: None,
            game_channel: None,
            used_hadouhou: false,
            day_count: 0i64,
            wan_owner: serde_json::Value::Null,
            masai_evasion: serde_json::Value::Null,
            silenced_players: None,
            chairman_skip_event: None,
            chairman_ketsugu_used: false,
            chairman_ketsugu_target: None,
            chairman_forced_vote: false,
            chairman_vote_event: None,
            in_discussion: false,
            in_night_phase: false,
            riacchu_pairs: Vec::new(),
            kizoku_slave: serde_json::Value::Null,
            musician_party_used: false,
            required_roles: Vec::new(),
            excluded_roles: Vec::new(),
            host_id: None,
            game_mode: String::new(),
            mokumoku_turns: 0i64,
            yandere_targets: serde_json::Value::Null,
            is_global: false,
            channels: Vec::new(),
            _original_channel: None,
            review: Vec::new(),
            review_divines: serde_json::Value::Null,
            ai_fill: false,
            ai_players: serde_json::Value::Null,
            ai_private: serde_json::Value::Null,
            ai_public_log: Vec::new(),
            ai_claims: Vec::new(),
            ai_fallbacks: Vec::new(),
            _ai_tasks: None,
            started: false,
        };
        __this.is_running = false;
        __this.players = vec![];
        __this.roles = serde_json::json!({});
        __this.display_roles = serde_json::json!({});
        __this.ura_reveal_triggers = serde_json::json!({});
        __this.aho_fake_role = serde_json::json!({});
        __this.alive_players = vec![];
        __this.last_speak_time = serde_json::json!({});
        __this.night_actions = serde_json::json!({});
        __this.voted_count = serde_json::json!({});
        __this.last_executed = None;
        __this.game_channel = None;
        __this.used_hadouhou = false;
        __this.day_count = 0;
        __this.wan_owner = serde_json::json!({});
        __this.masai_evasion = serde_json::json!({});
        __this.silenced_players = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.chairman_skip_event = None;
        __this.chairman_ketsugu_used = false;
        __this.chairman_ketsugu_target = None;
        __this.chairman_forced_vote = false;
        __this.chairman_vote_event = None;
        __this.in_discussion = false;
        __this.in_night_phase = false;
        __this.riacchu_pairs = vec![];
        __this.kizoku_slave = serde_json::json!({});
        __this.musician_party_used = false;
        __this.required_roles = vec![];
        __this.excluded_roles = vec![];
        __this.host_id = None;
        __this.game_mode = "プロ".to_string();
        __this.mokumoku_turns = 0;
        __this.yandere_targets = serde_json::json!({});
        __this.is_global = false;
        __this.channels = vec![];
        __this._original_channel = None;
        __this.review = vec![];
        __this.review_divines = serde_json::json!({});
        __this.ai_fill = false;
        __this.ai_players = serde_json::json!({});
        __this.ai_private = serde_json::json!({});
        __this.ai_public_log = vec![];
        __this.ai_claims = vec![];
        __this.ai_fallbacks = vec![];
        __this._ai_tasks = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.started = false;
        __this
    }
    fn __classvar__KEEP_ON_RESET() -> (String, String, String, String) {
        static DATA: std::sync::OnceLock<(String, String, String, String)> =
            std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            (
                "is_global".to_string(),
                "channels".to_string(),
                "_original_channel".to_string(),
                "game_channel".to_string(),
            )
        })
        .clone()
    }
    pub fn reset_for_new_game(&mut self) {
        let mut kept = JinrouGame::__classvar__KEEP_ON_RESET()
            .into_iter()
            .map(|name| (name, getattr(self, name)))
            .collect::<std::collections::HashMap<_, _>>();
        self.__init__();
        for (name, value) in kept.iter() {
            setattr(self, name, value);
        }
    }
    pub fn is_dead_player<__T0>(&mut self, __arg0: __T0) -> bool {
        todo!("UNIMPLEMENTED: method `is_dead_player` has unannotated parameter `user_id`")
    }
}

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.jinrou"));
}
