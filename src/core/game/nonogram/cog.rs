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

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:14:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:15:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:16:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:17:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:19:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:20:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:22:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:23:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:24:0)

// UNIMPLEMENTED: import core.game.nonogram.nonogram (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:25:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:26:0)

const GAME_ID: &str = "nonogram";

const CELL_LABEL: &[(i64, &str)] = &[(0, "未定"), (1, "塗り"), (2, "バツ")];

// UNIMPLEMENTED: function board_png: parameter `selected` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:32:0)

// UNIMPLEMENTED: function board_file: parameter `selected` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:40:0)

// UNIMPLEMENTED: class NonogramView: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:44:0)

// UNIMPLEMENTED: class SizeView: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:165:0)

// UNIMPLEMENTED: class Nonogram: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:194:0)

fn main() {
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/cog.py:203:0)
}
