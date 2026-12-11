//! ハイ＆ロー（ソロ・ストリーク型）。
//!
//! 今見えているカードより、次にめくるカードが高いか低いかを当て続ける。
//! 同点は引き分け: その札を今のカードにしてストリークを維持したまま、
//! 「続ける／ここでやめる」をボタンで選べる（2026-11-07 仕様変更。
//! 変更前は同点=外れだった）。連続正解数が記録（core/game/hub/game_records.py
//! の highlow）に残る。賭け要素はない。パネルは Components V2。

// import asyncio (mapped)

// import io (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/highlow/cog.py:14:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/highlow/cog.py:15:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached, render_card_hand (core/game/highlow/cog.py:18:0)

// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView (core/game/highlow/cog.py:19:0)

pub use crate::core::game::highlow::highlow::rank_label;
pub use crate::core::game::highlow::highlow::HighLowGame;
// UNIMPLEMENTED: project import `core.game.highlow.highlow` has unresolved symbol(s): card_label (core/game/highlow/cog.py:20:0)

// UNIMPLEMENTED: project import `core.support.auto_defer` has unresolved symbol(s): defer_if_not_done (core/game/highlow/cog.py:21:0)

// UNIMPLEMENTED: function `_edit_panel` has unannotated parameter(s): interaction, panel, file (core/game/highlow/cog.py:24:0)

pub const GAME_ID: &str = "highlow";

pub const _SUIT_TO_LETTER: &[(&str, &str)] = &[("♠", "S"), ("♥", "H"), ("♦", "D"), ("♣", "C")];

pub const IMAGE_NAME: &str = "highlow_cards.png";

pub const TIE_SECONDS: i64 = 120;

// UNIMPLEMENTED: function `card_spec_of` has unannotated parameter(s): card (core/game/highlow/cog.py:42:0)

// UNIMPLEMENTED: function `state_file` has unannotated parameter(s): prev (core/game/highlow/cog.py:48:0)

// UNIMPLEMENTED: function `game_text` has unannotated parameter(s): user (core/game/highlow/cog.py:58:0)

// UNIMPLEMENTED: class HighLowPanel: inheritance from GamePanelView is not supported in v1 (core/game/highlow/cog.py:67:0)

// UNIMPLEMENTED: class HighLow: inheritance from commands.Cog is not supported in v1 (core/game/highlow/cog.py:188:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/highlow/cog.py:216:0)

pub fn main() {
    let mut HighLowView = HighLowPanel;
}
