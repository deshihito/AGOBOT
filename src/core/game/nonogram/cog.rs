//! ノノグラム（ピクロス、ソロ）。
//!
//! ヒント数字を頼りにマスを塗って絵を浮かばせる。5×5 と 8×8。
//! 入力は X（横）セレクト→Y（縦）セレクト→操作ボタン（塗る／バツ／消す）
//! （座標表記は X/Y 統一、レビュー対応 2026-11-06）。
//! クリアタイムは core/game/hub/game_records.py の nonogram にサイズ別で残る。
//!
//! 盤面画像化タスク（2026-11-06）: 盤面＋行列ヒントの表示をテキストから
//! PIL 画像（core/game/board_image.render_nonogram）に差し替え、パネルは
//! Components V2（GamePanelView + MediaGallery）にした。操作方式・
//! ロジック・記録は不変。選択中の行・列ヒントとマスは画像上で強調される。

// import asyncio (mapped)

// import io (mapped)

// import random (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/nonogram/cog.py:19:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/nonogram/cog.py:20:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached, render_nonogram (core/game/nonogram/cog.py:23:0)

// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView (core/game/nonogram/cog.py:24:0)

pub use crate::core::game::nonogram::nonogram::NonogramPuzzle;
pub use crate::core::game::nonogram::nonogram::SIZES;
// UNIMPLEMENTED: project import `core.game.nonogram.nonogram` has unresolved symbol(s): NonogramBoard (core/game/nonogram/cog.py:25:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2 (core/game/nonogram/cog.py:26:0)

pub const GAME_ID: &str = "nonogram";

pub const CELL_LABEL: &[(i64, &str)] = &[(0, "未定"), (1, "塗り"), (2, "バツ")];

// UNIMPLEMENTED: function `board_png` has unannotated parameter(s): selected (core/game/nonogram/cog.py:32:0)

// UNIMPLEMENTED: function `board_file` has unannotated parameter(s): selected (core/game/nonogram/cog.py:40:0)

// UNIMPLEMENTED: class NonogramView: inheritance from GamePanelView is not supported in v1 (core/game/nonogram/cog.py:44:0)

// UNIMPLEMENTED: class SizeView: inheritance from GamePanelView is not supported in v1 (core/game/nonogram/cog.py:165:0)

// UNIMPLEMENTED: class Nonogram: inheritance from commands.Cog is not supported in v1 (core/game/nonogram/cog.py:194:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/nonogram/cog.py:203:0)

fn main() {}
