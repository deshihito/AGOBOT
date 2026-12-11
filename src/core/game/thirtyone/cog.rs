//! 31ゲーム（カウントゲーム）。
//!
//! 順番に1〜3ずつ数え進め、31を言った人が脱落する。最後の1人が勝ち。
//! 手番はボタン（+1/+2/+3）で、30秒反応がなければ自動で+1する。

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

// import asyncio (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/thirtyone/cog.py:10:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/thirtyone/cog.py:11:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView (core/game/thirtyone/cog.py:15:0)

pub use crate::core::game::thirtyone::thirtyone::ThirtyOneGame;

pub const GAME_ID: &str = "thirtyone";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 30;

pub const TURN_SECONDS: i64 = 30;

pub const MAX_PLAYERS: i64 = 8;

// UNIMPLEMENTED: function `state_text` has unannotated parameter(s): members (core/game/thirtyone/cog.py:29:0)

// UNIMPLEMENTED: class CountPanel: inheritance from GamePanelView is not supported in v1 (core/game/thirtyone/cog.py:39:0)

// UNIMPLEMENTED: class ThirtyOne: inheritance from commands.Cog is not supported in v1 (core/game/thirtyone/cog.py:68:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/thirtyone/cog.py:156:0)

pub fn main() {
    let mut logger = __XlateLogger::new("core.game.thirtyone.cog");
    crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
    let mut CountView = CountPanel;
}
