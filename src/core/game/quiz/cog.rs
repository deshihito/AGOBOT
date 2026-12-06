//! クイズ大会（4択ボタン・全員同時回答）。
//!
//! 問題は core/game/quiz/quiz_bank.py の同梱バンクから供給する（供給インターフェース
//! 越しなので、将来 AI 生成に差し替え可能）。進行と採点は
//! core/game/quiz/quiz_game.py。優勝者は party_ranking に記録される。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:8:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:9:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:10:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:11:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:13:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:14:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:16:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:17:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:18:0)

// UNIMPLEMENTED: import core.game.quiz.quiz_bank (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:19:0)

// UNIMPLEMENTED: import core.game.quiz.quiz_game (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:20:0)

const GAME_ID: &str = "quiz";

const QUESTION_COUNT: i64 = 10;

const QUESTION_SECONDS: i64 = 20;

const RECRUIT_SECONDS: i64 = 60;

const MAX_PLAYERS: i64 = 99;

// UNIMPLEMENTED: function standings_text: parameter `names` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:33:0)

// UNIMPLEMENTED: class AnswerPanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:44:0)

// UNIMPLEMENTED: class Quiz: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:80:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register("quiz");
    let mut AnswerView = AnswerPanel;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/cog.py:168:0)
}
