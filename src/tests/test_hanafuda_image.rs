//! 花札描画基盤（core/game/hub/board_image.py の render_hanafuda 系）と
//! こいこい cog への適用のテスト。
//!
//! こいこい画像化タスク（2026-11-06）:
//! - 48枚＋裏面が全て描ける・決定的・月/種別が描き分けられる。
//! - 短冊帯の色（赤短/青短/無地）と光の赤帯をピクセルで検証する。
//! - 秘匿: 公開盤面の行構成は場札と取り札だけから作られ、手札は混入しない。
//!   手札画像は「自分の手札＋場の月の集合」だけに依存する。

use serde_json::Value;

// UNIMPLEMENTED: import `inspect` has no Rust mapping (tests/test_hanafuda_image.py:12:0)

// import io (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_hanafuda_image.py:15:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (tests/test_hanafuda_image.py:17:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::board_image::PAD;
// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_hanafuda, render_hanafuda_hand, render_hanafuda_rows (tests/test_hanafuda_image.py:20:0)

// UNIMPLEMENTED: project import `core.game.koikoi.koikoi` has unresolved symbol(s): CARDS, KoikoiMatch (tests/test_hanafuda_image.py:21:0)

// project import `core.game.koikoi` resolved via crate::

// UNIMPLEMENTED: return type of `png` cannot be determined uniquely from its return statements (tests/test_hanafuda_image.py:25:0)

// UNIMPLEMENTED: return type of `card_pixel` cannot be determined uniquely from its return statements (tests/test_hanafuda_image.py:29:0)

// UNIMPLEMENTED: function `by_tag` has unannotated parameter(s): tag (tests/test_hanafuda_image.py:36:0)

// UNIMPLEMENTED: class HanafudaRenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hanafuda_image.py:40:0)

// UNIMPLEMENTED: class HanafudaComposeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hanafuda_image.py:108:0)

// UNIMPLEMENTED: class _Member: field `display_name` has no usable type annotation (from the __init__ parameter) (tests/test_hanafuda_image.py:131:0)

pub fn _members() -> Value {
    serde_json::json!({ 111: _Member::new("あなた"), 222: _Member::new("あいて") })
}

// UNIMPLEMENTED: class KoikoiImageIntegrationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hanafuda_image.py:141:0)

pub fn main() {
    unittest.main();
}
