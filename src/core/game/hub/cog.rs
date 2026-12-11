//! /game: パーティーゲーム（人狼・ワードウルフ・UNO・ダウト・NGワード・お題しりとり・じゃんけん・Wordle・神経衰弱・ババ抜き・数字当て・フラッシュ暗算・大富豪・オセロ・ポーカー・将棋・チェス）の入口。
//!
//! ゲームを選ぶと、人数の目安・所要時間と「ルール」「募集する」ボタンが出る。
//! 募集は各ゲームの cog の ``start_recruit(interaction)`` をそのまま呼ぶので、個別のコマンド
//! （!doubt）と同じ流れになる。案内文は core/game/hub/game_guides.py。

use std::collections::HashSet;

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

// import io (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/hub/cog.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/hub/cog.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/hub/cog.py:14:0)

// project import `core.general` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.support.usage_stats` resolved via crate::

pub use crate::core::support::emojis::BACK;

pub use crate::core::game::hub::game_guides::guide_for_discord;
pub use crate::core::game::hub::game_guides::is_preview_game;
pub use crate::core::game::hub::game_guides::GAME_ORDER;
pub use crate::core::game::hub::game_guides::PREVIEW_LABEL;
pub use crate::core::game::hub::game_guides::PREVIEW_NOTICE;
// UNIMPLEMENTED: project import `core.game.hub.game_guides` has unresolved symbol(s): GAME_GUIDES (core/game/hub/cog.py:21:0)

// UNIMPLEMENTED: project import `core.support.auto_defer` has unresolved symbol(s): defer_if_not_done (core/game/hub/cog.py:29:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2, edit_panel_v2, track_panel_message (core/game/hub/cog.py:30:0)

// UNIMPLEMENTED: project import `core.support.public_share` has unresolved symbol(s): PublicShareView (core/game/hub/cog.py:31:0)

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): resolve_display_names (core/game/hub/cog.py:32:0)

pub use crate::core::leaderboard_image::BoardRow;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): fetch_avatar_bytes, render_leaderboard_png (core/game/hub/cog.py:33:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.hub.cog"))
}

pub const HUB_COLOR: i64 = 16777215;

pub const WORLDBOX_URL: &str = "https://agobot.app/games/worldbox";

pub const GAME_COGS: &[(&str, &str)] = &[
    ("jinrou", "JinrouCog"),
    ("wordwolf", "CustomWordWolf"),
    ("uno", "Uno"),
    ("doubt", "Doubt"),
    ("ngword", "NGWord"),
    ("shiritori", "OdaiShiritori"),
    ("janken", "Janken"),
    ("wordle", "Wordle"),
    ("shinkei", "Shinkei"),
    ("babanuki", "Babanuki"),
    ("guess", "Guess"),
    ("flash", "FlashMentalArithmetic"),
    ("minesweeper", "Minesweeper"),
    ("daifugo", "Daifugo"),
    ("othello", "Othello"),
    ("poker", "Poker"),
    ("shogi", "Shogi"),
    ("chess", "Chess"),
    ("quiz", "Quiz"),
    ("bingo", "Bingo"),
    ("majority", "Majority"),
    ("onenight", "OneNight"),
    ("loveletter", "LoveLetter"),
    ("codenames", "Codenames"),
    ("twochoice", "TwoChoice"),
    ("thirtyone", "ThirtyOne"),
    ("koikoi", "Koikoi"),
    ("gomoku", "Gomoku"),
    ("connect4", "Connect4"),
    ("sudoku", "Sudoku"),
    ("game2048", "Game2048Cog"),
    ("nonogram", "Nonogram"),
    ("highlow", "HighLow"),
    ("justone", "JustOne"),
    ("ito", "Ito"),
    ("insider", "Insider"),
    ("gauge", "Gauge"),
    ("ruins", "Ruins"),
    ("hanabi", "Hanabi"),
    ("hoshi", "Hoshi"),
    ("liequiz", "LieQuiz"),
    ("cipher", "Cipher"),
    ("wirecut", "WireCut"),
    ("liardice", "LiarDice"),
    ("mendou", "Mendou"),
    ("yotsuba", "Yotsuba"),
    ("nyokki", "Nyokki"),
    ("trpg", "TrpgCog"),
];

pub fn __data_RANKED_GAMES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from(["ngword".to_string(), "shiritori".to_string()])
    })
}

pub const WORDWOLF_LISTS: &[(&str, &str)] = &[
    ("standard", "標準"),
    ("starail", "崩壊：スターレイル"),
    ("genshin", "原神"),
];

pub const GAME_GENRES: &[(&str, (&str, &str))] = &[
    ("party", ("パーティーゲーム", "")),
    ("word", ("ワード・推理", "")),
    ("solo", ("ミニゲーム", "")),
    ("board", ("ボード・カードゲーム", "")),
];

pub fn select_label(game_id: String) -> String {
    let mut name = GAME_GUIDES[game_id]["name"];
    if is_preview_game(game_id) {
        format!("{}（{}）", name, PREVIEW_LABEL)
    } else {
        name
    }
}

// UNIMPLEMENTED: function `_send_preview_notice` has unannotated parameter(s): interaction (core/game/hub/cog.py:127:0)

// UNIMPLEMENTED: function hub_embed: return type annotation has no Rust equivalent in v1 (core/game/hub/cog.py:154:0)

// UNIMPLEMENTED: function detail_embed: return type annotation has no Rust equivalent in v1 (core/game/hub/cog.py:163:0)

// UNIMPLEMENTED: function rules_embed: return type annotation has no Rust equivalent in v1 (core/game/hub/cog.py:173:0)

pub const KING_BOARD_FILENAME: &str = "game_king.png";

pub const RANKING_BOARD_FILENAME: &str = "game_ranking.png";

pub const GAME_ACCENT: (i64, i64, i64) = (88, 101, 242);

pub const KING_ACCENT: (i64, i64, i64) = (217, 164, 32);

// UNIMPLEMENTED: function `monthly_board` has unannotated parameter(s): guild_id, bot (core/game/hub/cog.py:188:0)

// UNIMPLEMENTED: function `monthly_embed` has unannotated parameter(s): guild_id, bot (core/game/hub/cog.py:221:0)

// UNIMPLEMENTED: function `ranking_board` has unannotated parameter(s): guild_id, bot (core/game/hub/cog.py:227:0)

// UNIMPLEMENTED: function `ranking_embed` has unannotated parameter(s): guild_id, bot (core/game/hub/cog.py:271:0)

// UNIMPLEMENTED: class GameGenreSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:276:0)

pub const SELECT_PAGE_SIZE: i64 = 25;

// UNIMPLEMENTED: function game_select_pages: return type annotation has no Rust equivalent in v1 (core/game/hub/cog.py:305:0)

// UNIMPLEMENTED: class GameSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:311:0)

// UNIMPLEMENTED: class GamePageButton: inheritance from discord.ui.Button is not supported in v1 (core/game/hub/cog.py:347:0)

// UNIMPLEMENTED: class GameHistorySelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:378:0)

// UNIMPLEMENTED: class GameHubView: inheritance from discord.ui.View is not supported in v1 (core/game/hub/cog.py:403:0)

// UNIMPLEMENTED: class WordlistSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:489:0)

pub const NG_TIME_CHOICES: (i64, i64, i64) = (3, 5, 10);

pub const NG_MODES: ((&str, &str), &[&str]) = (
    ("word", "ワードモード（NGは言葉）"),
    &["char", "一文字モード（NGはひらがな1文字）"],
);

// UNIMPLEMENTED: class NGTimeSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:506:0)

// UNIMPLEMENTED: class NGModeSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:519:0)

pub const WORDLE_MODES: ((&str, &str), (&str, &str), (&str, &str)) = (
    ("shared", "みんなで（チャンネルの全員で推理）"),
    ("solo", "ひとりで（始めた人だけ）"),
    ("daily", "デイリー（今日の問題・全員同じ答え）"),
);

// UNIMPLEMENTED: class WordleModeSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:535:0)

pub const JINROU_MODES: ((&str, &str), &[&str]) = (
    ("local", "ローカルモード（このサーバーだけ）"),
    &["global", "グローバルモード（他サーバーと合流）"],
);

pub fn __data_ENDABLE_GAMES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::collections::HashSet::from(["jinrou".to_string(), "uno".to_string()]))
}

// UNIMPLEMENTED: class JinrouModeSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:552:0)

// UNIMPLEMENTED: class ChessModeSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:565:0)

// UNIMPLEMENTED: class BoardGameModeSelect: inheritance from ChessModeSelect is not supported in v1 (core/game/hub/cog.py:580:0)

// UNIMPLEMENTED: class ChessDifficultySelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:586:0)

// UNIMPLEMENTED: class DaifugoRuleSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:599:0)

pub const JANKEN_WAGER_CHOICES: (i64, i64, i64, i64, i64) = (0, 10, 50, 100, 500);

// UNIMPLEMENTED: class JankenWagerSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:625:0)

// UNIMPLEMENTED: class GameDetailView: inheritance from discord.ui.View is not supported in v1 (core/game/hub/cog.py:639:0)

// UNIMPLEMENTED: class GameHub: inheritance from commands.Cog is not supported in v1 (core/game/hub/cog.py:783:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/hub/cog.py:861:0)

pub fn main() {
    let mut GAME_GENRE_BY_GAME =
        todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
}
