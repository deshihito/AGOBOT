//! 共通トランプ描画基盤（core/game/hub/board_image.py）と各ゲームへの適用のテスト。
//!
//! カード画像化タスク（2026-11-06）:
//! - 標準52枚＋ジョーカーが全て描ける・決定的・スートが描き分けられる。
//! - 各 cog の内部表記 → 描画 spec 変換が漏れなく一意。
//! - 秘匿: ダウトの場／ババ抜きの相手手札の共有画像は「枚数だけ」から作られ、
//!   中身が違っても同枚数なら同一バイト列になる（構造的に混入しない）。

// UNIMPLEMENTED: import `inspect` has no Rust mapping (tests/test_playing_cards.py:11:0)

// import io (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_playing_cards.py:13:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (tests/test_playing_cards.py:15:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::board_image::render_card_pile;
pub use crate::core::game::hub::board_image::CARD_JOKER;
// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): card_spec, render_card, render_card_hand, render_card_rows (tests/test_playing_cards.py:18:0)

// project import `core.game.poker` resolved via crate::

// project import `core.game.daifugo` resolved via crate::

// project import `core.game.doubt` resolved via crate::

// project import `core.game.babanuki` resolved via crate::

// project import `core.game.highlow` resolved via crate::

// UNIMPLEMENTED: project import `core.game.highlow.highlow` has unresolved symbol(s): new_deck (tests/test_playing_cards.py:27:0)

// import random (mapped)

// UNIMPLEMENTED: return type of `png_size` cannot be determined uniquely from its return statements (tests/test_playing_cards.py:31:0)

// UNIMPLEMENTED: return type of `full_deck_specs` cannot be determined uniquely from its return statements (tests/test_playing_cards.py:35:0)

// UNIMPLEMENTED: class CardRenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_playing_cards.py:40:0)

// UNIMPLEMENTED: class ConverterTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_playing_cards.py:96:0)

// UNIMPLEMENTED: class SecrecyStructureTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_playing_cards.py:128:0)

pub fn main() {
    unittest.main();
}
