//! 「星か爆弾か」（Skull 系ブラフ＆競りゲーム）。
//!
//! 盤面表現: 各人の山はディスク画像で示す（2026-11-08 の残存ギャップ対応で
//! テキストから画像化）。画像に渡すのは伏せディスクの「枚数」と公開済みの
//! めくれ結果だけ で、中身は最後まで共有面に出ない（秘匿の構造担保）。
//! 操作フェーズごとにパネルを差し替える（配置/競り/めくり）。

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

// import io (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/hoshi/cog.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/hoshi/cog.py:14:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached, render_hoshi_board (core/game/hoshi/cog.py:17:0)

pub use crate::core::game::hub::game_v2::lobby_auto_start_text;
pub use crate::core::game::hub::game_v2::lobby_not_enough_text;
pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, preview_notice_line (core/game/hoshi/cog.py:18:0)

pub use crate::core::game::hoshi::hoshi::BOMB;
pub use crate::core::game::hoshi::hoshi::FLOWER;
// UNIMPLEMENTED: project import `core.game.hoshi.hoshi` has unresolved symbol(s): HoshiGame (core/game/hoshi/cog.py:19:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.hoshi.cog"))
}

pub const GAME_ID: &str = "hoshi";

pub const RECRUIT_SECONDS: i64 = 60;

pub const PHASE_SECONDS: i64 = 120;

pub const MIN_PLAYERS: i64 = 3;

pub const MAX_PLAYERS: i64 = 6;

pub fn status_text(game: HoshiGame) -> String {
    let mut lines: Vec<String> = Vec::new();
    for uid in game.players {
        let mut mark = if game.eliminated.contains(&uid) {
            "💀脱落"
        } else {
            format!(
                "成功{}/2・残り{}枚",
                game.wins[uid],
                game.owned[uid].values().into_iter().sum::<i64>()
                    + ((game.stacks[uid]).len() as i64)
            )
        };
        lines.push(format!(
            "<@{}>: 伏せ{}枚（{}）",
            uid,
            ((game.stacks[uid]).len() as i64),
            mark
        ));
    }
    lines.join("\n")
}

// UNIMPLEMENTED: function board_rows: return type annotation has no Rust equivalent in v1 (core/game/hoshi/cog.py:40:0)

// UNIMPLEMENTED: function board_file: return type annotation has no Rust equivalent in v1 (core/game/hoshi/cog.py:58:0)

// UNIMPLEMENTED: class Hoshi: inheritance from commands.Cog is not supported in v1 (core/game/hoshi/cog.py:66:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/hoshi/cog.py:282:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register("hoshi".to_string());
}
