//! じゃんけん: チャンネルのみんなで（または Bot と）遊ぶじゃんけん。
//!
//! - スラッシュコマンドは増やさず、/game の「じゃんけん」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 手はボタンで選び、返事は本人にだけ見える（ephemeral）。全員そろうか時間切れで一斉に公開する。
//! - 参加者が 1 人だけなら Bot が相手になる。
//! - 3 種類の手がそろう／全員同じ手のときは「あいこ」で、同じ人でもう一度。
//!   勝った手の人だけが残り、最後の 1 人が勝ち。時間内に出さなかった人は負け。
//! - 勝利数は core/game/hub/party_ranking.py に記録する（人間 2 人以上の勝負のときだけ。Bot 戦は数えない）。
//! - 放置した人の手を代わりに出す共通の仕組み（Lunancy さん担当）ができたら ``auto_hand`` を差し替えて使える。
//! - 賭け金は開始時に参加者から預かり、精算までメモリ上の ``escrow`` に置かれる。
//!   預かりは都度 data/janken_escrow.json の台帳にも記録し、精算前に Bot が
//!   再起動したら起動時に台帳から全額返金する（ポーカーのチップ台帳と同じ考え方）。

use std::path::PathBuf;

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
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
        if lvl >= self.eff_level() {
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

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import pathlib (mapped)

pub use crate::core::support::emojis::CROCK;

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/janken/cog.py:24:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): INSUFFICIENT (core/game/janken/cog.py:25:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, safe_delete (core/game/janken/cog.py:28:0)

// project import `core.support` resolved via crate::

pub use crate::core::support::messages::recruit_join_prompt;

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/janken/cog.py:31:0)

// project import `core.game.hub` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.janken.cog"))
}

pub const GAME_ID: &str = "janken";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 30;

pub const HAND_SECONDS: i64 = 20;

pub const MAX_PLAYERS: i64 = 10;

pub const MAX_ROUNDS: i64 = 20;

pub const BOT_ID: i64 = 0;

pub const HANDS: (&str, &str, &str) = ("rock", "scissors", "paper");

pub const HAND_LABELS: &[(&str, &str)] = &[
    ("rock", "✊ グー"),
    ("scissors", "✌ チョキ"),
    ("paper", "✋ パー"),
];

pub const BEATS: &[(&str, &str)] = &[
    ("rock", "scissors"),
    ("scissors", "paper"),
    ("paper", "rock"),
];

// UNIMPLEMENTED: function `judge` has unannotated parameter(s): choices (core/game/janken/cog.py:52:0)

// UNIMPLEMENTED: function `auto_hand` has unannotated parameter(s): rng (core/game/janken/cog.py:62:0)

pub fn escrow_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"JANKEN_ESCROW_PATH").ok()).clone();
        if __v.is_some() {
            __v
        } else {
            crate::core::support::data_paths::data_path("janken_escrow.json".to_string())
        }
    })
}

// UNIMPLEMENTED: class EscrowLedger: field `path` has no usable type annotation (from the __init__ parameter) (core/game/janken/cog.py:74:0)

// UNIMPLEMENTED: class JankenGame: field `escrow` has no usable type annotation (from the __init__ parameter) (core/game/janken/cog.py:148:0)

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (core/game/janken/cog.py:169:0)

// UNIMPLEMENTED: return type of `_janken_join_hook` cannot be determined uniquely from its return statements (core/game/janken/cog.py:192:0)

// UNIMPLEMENTED: class HandPanel: inheritance from GamePanelView is not supported in v1 (core/game/janken/cog.py:201:0)

// UNIMPLEMENTED: class Janken: inheritance from commands.Cog is not supported in v1 (core/game/janken/cog.py:236:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/janken/cog.py:446:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
    let mut HandView = HandPanel;
}
