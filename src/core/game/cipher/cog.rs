//! 「暗号バトル」（Decrypto 系の2チーム対抗ワードゲーム）。
//!
//! 盤面表現: ヒント履歴とトークンは蓄積するテキスト情報で、空間的な盤面では
//! ないため V2 構造化テキストで表示する（判断は実装ログ参照）。
//! 秘匿: 合言葉はチーム内だけ ephemeral で見せ、コードは暗号担当のモーダルに
//! だけ出す。回答（傍受/解読）は ephemeral のコードセレクトで行う。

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

// import random (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/cipher/cog.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/cipher/cog.py:14:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::cipher::cipher::CipherGame;
pub use crate::core::game::cipher::cipher::MAX_ROUNDS;
pub use crate::core::game::cipher::cipher::WORDS;
// UNIMPLEMENTED: project import `core.game.cipher.cipher` has unresolved symbol(s): ALL_CODES, code_label (core/game/cipher/cog.py:17:0)

pub use crate::core::game::hub::game_v2::lobby_auto_start_text;
pub use crate::core::game::hub::game_v2::lobby_not_enough_text;
pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView (core/game/cipher/cog.py:18:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.cipher.cog"))
}

pub const GAME_ID: &str = "cipher";

pub const RECRUIT_SECONDS: i64 = 60;

pub const HINT_SECONDS: i64 = 150;

pub const GUESS_SECONDS: i64 = 120;

pub const MIN_PLAYERS: i64 = 4;

pub const MAX_PLAYERS: i64 = 8;

pub const TEAM_NAMES: (&str, &str) = ("🔴 レッド", "🔵 ブルー");

pub fn history_text(game: CipherGame) -> String {
    let mut lines: Vec<String> = Vec::new();
    for team in (0, 1).into_iter() {
        let mut slots = game.hints_by_slot(team);
        lines.push(format!(
            "**{}チーム**（傍受 {}・失敗 {}）",
            TEAM_NAMES[team], game.intercept_tokens[team], game.miscom_tokens[team]
        ));
        for digit in (1, 2, 3, 4).into_iter() {
            let mut hints = slots[digit];
            lines.push(format!(
                "{}{}",
                format!("　{}番: ", digit),
                if hints {
                    hints.into_iter().map(|h| format!("「{}」", h)).join("、")
                } else {
                    "―"
                }
            ));
        }
    }
    lines.join("\n")
}

// UNIMPLEMENTED: class HintModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/cipher/cog.py:45:0)

// UNIMPLEMENTED: class CodeSelectView: inheritance from discord.ui.View is not supported in v1 (core/game/cipher/cog.py:69:0)

// UNIMPLEMENTED: class Cipher: inheritance from commands.Cog is not supported in v1 (core/game/cipher/cog.py:97:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/cipher/cog.py:290:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register("cipher".to_string());
}
