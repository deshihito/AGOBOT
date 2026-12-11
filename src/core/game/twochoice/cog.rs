//! 究極の二択（投票パーティー）。
//!
//! お題を5題出し、各題20秒間ボタンで投票する。全員が投票でき、結果は
//! 割合と少数派とあわせて表示される。勝敗はなく、参加記録だけが
//! core/game/hub/game_records.py の twochoice に残る。

// import asyncio (mapped)

// import io (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/twochoice/cog.py:12:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/twochoice/cog.py:13:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_bars, render_cached (core/game/twochoice/cog.py:16:0)

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView (core/game/twochoice/cog.py:17:0)

pub use crate::core::game::twochoice::twochoice::QUESTIONS_PER_SESSION;
// UNIMPLEMENTED: project import `core.game.twochoice.twochoice` has unresolved symbol(s): minority_side, pick_questions, tally (core/game/twochoice/cog.py:18:0)

pub const GAME_ID: &str = "twochoice";

pub const VOTE_SECONDS: i64 = 20;

pub const COLOR: i64 = 16777215;

// UNIMPLEMENTED: class VotePanel: inheritance from GamePanelView is not supported in v1 (core/game/twochoice/cog.py:25:0)

// UNIMPLEMENTED: class TwoChoice: inheritance from commands.Cog is not supported in v1 (core/game/twochoice/cog.py:54:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/twochoice/cog.py:118:0)

pub fn main() {
    let mut VoteView = VotePanel;
}
