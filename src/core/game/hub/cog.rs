//! /game: パーティーゲーム（人狼・ワードウルフ・UNO・ダウト・NGワード・お題しりとり・じゃんけん・Wordle・神経衰弱・ババ抜き・数字当て・フラッシュ暗算・大富豪・オセロ・ポーカー・将棋・チェス）の入口。
//!
//! ゲームを選ぶと、人数の目安・所要時間と「ルール」「募集する」ボタンが出る。
//! 募集は各ゲームの cog の ``start_recruit(interaction)`` をそのまま呼ぶので、個別のコマンド
//! （!doubt）と同じ流れになる。案内文は core/game/hub/game_guides.py。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:8:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:9:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:10:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:12:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:13:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:14:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:16:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:17:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:18:0)

// UNIMPLEMENTED: import core.support.usage_stats (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:19:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:20:0)

// UNIMPLEMENTED: import core.game.hub.game_guides (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:21:0)

// UNIMPLEMENTED: import core.support.auto_defer (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:29:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:30:0)

// UNIMPLEMENTED: import core.support.public_share (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:31:0)

// UNIMPLEMENTED: import core.general.user_names (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:32:0)

// UNIMPLEMENTED: import core.leaderboard_image (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:33:0)

const HUB_COLOR: i64 = 16777215;

const WORLDBOX_URL: &str = "https://agobot.app/games/worldbox";

const GAME_COGS: &[(&str, &str)] = &[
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

const WORDWOLF_LISTS: &[(&str, &str)] = &[
    ("standard", "標準"),
    ("starail", "崩壊：スターレイル"),
    ("genshin", "原神"),
];

const GAME_GENRES: &[(&str, (&str, &str))] = &[
    ("party", ("パーティーゲーム", "")),
    ("word", ("ワード・推理", "")),
    ("solo", ("ミニゲーム", "")),
    ("board", ("ボード・カードゲーム", "")),
];

fn select_label(game_id: String) -> String {
    "セレクトに出すゲーム名。開発先行公開フラグ付きは末尾に明示する。\n\n    セレクトのラベル上限（100字）に対してゲーム名は十分短いので、\n    付け足しても上限には触れない。\n    ";
    let mut name = GAME_GUIDES[(game_id) as usize]["name"];
    if is_preview_game(game_id) {
        format!("{}（{}）", name, PREVIEW_LABEL)
    } else {
        name
    }
}

// UNIMPLEMENTED: function hub_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:154:0)

// UNIMPLEMENTED: function detail_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:163:0)

// UNIMPLEMENTED: function rules_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:173:0)

const KING_BOARD_FILENAME: &str = "game_king.png";

const RANKING_BOARD_FILENAME: &str = "game_ranking.png";

const GAME_ACCENT: (i64, i64, i64) = (88, 101, 242);

const KING_ACCENT: (i64, i64, i64) = (217, 164, 32);

// UNIMPLEMENTED: class GameGenreSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:276:0)

const SELECT_PAGE_SIZE: i64 = 25;

// UNIMPLEMENTED: function game_select_pages: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:305:0)

// UNIMPLEMENTED: class GameSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:311:0)

// UNIMPLEMENTED: class GamePageButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:347:0)

// UNIMPLEMENTED: class GameHistorySelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:378:0)

// UNIMPLEMENTED: class GameHubView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:403:0)

// UNIMPLEMENTED: class WordlistSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:489:0)

const NG_TIME_CHOICES: (i64, i64, i64) = (3, 5, 10);

const NG_MODES: ((&str, &str), &[&str]) = (
    ("word", "ワードモード（NGは言葉）"),
    &["char", "一文字モード（NGはひらがな1文字）"],
);

// UNIMPLEMENTED: class NGTimeSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:506:0)

// UNIMPLEMENTED: class NGModeSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:519:0)

const WORDLE_MODES: ((&str, &str), (&str, &str), (&str, &str)) = (
    ("shared", "みんなで（チャンネルの全員で推理）"),
    ("solo", "ひとりで（始めた人だけ）"),
    ("daily", "デイリー（今日の問題・全員同じ答え）"),
);

// UNIMPLEMENTED: class WordleModeSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:535:0)

const JINROU_MODES: ((&str, &str), &[&str]) = (
    ("local", "ローカルモード（このサーバーだけ）"),
    &["global", "グローバルモード（他サーバーと合流）"],
);

// UNIMPLEMENTED: class JinrouModeSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:552:0)

// UNIMPLEMENTED: class ChessModeSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:565:0)

// UNIMPLEMENTED: class BoardGameModeSelect: inheritance from ChessModeSelect is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:580:0)

// UNIMPLEMENTED: class ChessDifficultySelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:586:0)

// UNIMPLEMENTED: class DaifugoRuleSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:599:0)

const JANKEN_WAGER_CHOICES: (i64, i64, i64, i64, i64) = (0, 10, 50, 100, 500);

// UNIMPLEMENTED: class JankenWagerSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:625:0)

// UNIMPLEMENTED: class GameDetailView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:639:0)

// UNIMPLEMENTED: class GameHub: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:783:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut RANKED_GAMES = unimplemented!();
    let mut GAME_GENRE_BY_GAME = HashMap::from([]);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:127:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:188:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:221:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:227:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:271:0)
    let mut ENDABLE_GAMES = unimplemented!();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/cog.py:861:0)
}
