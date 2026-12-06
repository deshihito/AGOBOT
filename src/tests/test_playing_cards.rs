//! 共通トランプ描画基盤（core/game/hub/board_image.py）と各ゲームへの適用のテスト。
//!
//! カード画像化タスク（2026-11-06）:
//! - 標準52枚＋ジョーカーが全て描ける・決定的・スートが描き分けられる。
//! - 各 cog の内部表記 → 描画 spec 変換が漏れなく一意。
//! - 秘匿: ダウトの場／ババ抜きの相手手札の共有画像は「枚数だけ」から作られ、
//!   中身が違っても同枚数なら同一バイト列になる（構造的に混入しない）。

// UNIMPLEMENTED: import inspect (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:11:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:13:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:15:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:17:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:18:0)

// UNIMPLEMENTED: import core.game.poker (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:22:0)

// UNIMPLEMENTED: import core.game.daifugo (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:23:0)

// UNIMPLEMENTED: import core.game.doubt (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:24:0)

// UNIMPLEMENTED: import core.game.babanuki (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:25:0)

// UNIMPLEMENTED: import core.game.highlow (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:26:0)

// UNIMPLEMENTED: import core.game.highlow.highlow (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:27:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:28:0)

// UNIMPLEMENTED: function png_size: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:31:0)

// UNIMPLEMENTED: function full_deck_specs: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:35:0)

// UNIMPLEMENTED: class CardRenderTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:40:0)

// UNIMPLEMENTED: class ConverterTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:96:0)

// UNIMPLEMENTED: class SecrecyStructureTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_playing_cards.py:128:0)

fn main() {
    unittest::main();
}
