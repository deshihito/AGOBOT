//! Wordle（英語版）: 5 文字の英単語を 6 回以内で当てる。
//!
//! - スラッシュコマンドは増やさず、/game の「Wordle」から始める（GameHub が start_recruit を呼ぶ）。
//! - モード: "shared"（みんなで）＝チャンネルのだれでも推理でき、6 回はみんなで共有。当てた人の勝ち。
//!           "solo"（ひとりで）＝始めた人だけが推理できる。
//! - 推理は盤面の「推理する」ボタン → モーダルに 5 文字を入力。単語リストに無い言葉は回数に数えない。
//! - 判定: <:g_:1563559471048032376> 位置も文字も合う／<:y_:1563559481768411257> 文字はあるが位置が違う／<:b_:1563559473422016512> 無い。
//!   同じ文字が複数あるときは、まず <:g_:1563559471048032376> を確定させ、残りの数だけ左から <:y_:1563559481768411257> にする（本家と同じ）。
//! - 単語リストは Assets/wordle/answers.txt（答え）と allowed.txt（答え以外に推理で使える言葉）。
//! - 勝利数は core/game/hub/party_ranking.py に記録する。手番の時間切れは無いので、放置対策（autoplay）はつながない。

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
}

// import asyncio (mapped)

// import logging (mapped)

// import random (mapped)

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: project import `core.paths` has unresolved symbol(s): asset_path (core/game/wordle/cog.py:19:0)

pub use crate::core::support::emojis::B_;
pub use crate::core::support::emojis::G_;
pub use crate::core::support::emojis::Y_;

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/wordle/cog.py:22:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, original_response_or_none, safe_delete (core/game/wordle/cog.py:24:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/wordle/cog.py:25:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

pub const GAME_ID: &str = "wordle";

pub const COLOR: i64 = 16777215;

pub const WORD_LEN: i64 = 5;

pub const MAX_GUESSES: i64 = 6;

pub const GAME_SECONDS: i64 = 600;

pub const MODES: ((&str, &str), &[&str]) = (
    ("shared", "みんなで（チャンネルの全員で推理）"),
    &["solo", "ひとりで（始めた人だけ）"],
);

// UNIMPLEMENTED: function _load: return type annotation has no Rust equivalent in v1 (core/game/wordle/cog.py:44:0)

// UNIMPLEMENTED: function `daily_key` has unannotated parameter(s): now (core/game/wordle/cog.py:54:0)

pub fn daily_answer(key: String) -> String {
    key = !key.is_empty() || !daily_key(()).is_empty();
    let mut seed = (key.replace("-", "") as i64);
    random.Random(seed).choice(ANSWERS)
}

// UNIMPLEMENTED: function score: return type annotation has no Rust equivalent in v1 (core/game/wordle/cog.py:66:0)

// UNIMPLEMENTED: return type of `check_guess` cannot be determined uniquely from its return statements (core/game/wordle/cog.py:83:0)

// UNIMPLEMENTED: class WordleGame: field `host` has no usable type annotation (from the __init__ parameter) (core/game/wordle/cog.py:93:0)

// UNIMPLEMENTED: class GuessModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/wordle/cog.py:147:0)

// UNIMPLEMENTED: class BoardView: inheritance from GamePanelView is not supported in v1 (core/game/wordle/cog.py:158:0)

// UNIMPLEMENTED: class Wordle: inheritance from commands.Cog is not supported in v1 (core/game/wordle/cog.py:187:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/wordle/cog.py:388:0)

pub fn main() {
    let mut logger = __XlateLogger::new("core.game.wordle.cog");
    crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
    let mut DATA_DIR = asset_path("wordle");
    let (mut GREEN, mut YELLOW, mut GRAY) = (G_, Y_, B_);
    let mut ANSWERS = _load("answers.txt".to_string());
    let mut VALID = set(ANSWERS) | set(_load("allowed.txt".to_string()));
}
