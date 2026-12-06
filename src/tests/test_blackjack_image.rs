//! ブラックジャック盤面画像（core/game/gambling/blackjack_image.py と
//! GamblingCog 側の盤面表示）のテスト。
//!
//! 見るもの: 値モデルと一致する合計表示、伏せ札の情報マスク（隠れた
//! ディーラーカードが画像へ一切影響しないこと）、スート割り当ての
//! 安定性、精算表示、そして描画失敗時にテキスト表示へフォールバック
//! してゲームが止まらないこと。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:9:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:13:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:18:0)

// UNIMPLEMENTED: import core.game.gambling (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:20:0)

// UNIMPLEMENTED: import core.game.gambling.gambling (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:21:0)

// UNIMPLEMENTED: class RankAndSuitTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:24:0)

// UNIMPLEMENTED: class TotalConsistencyTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:41:0)

// UNIMPLEMENTED: class DeltaFormatTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:66:0)

// UNIMPLEMENTED: function _render: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:73:0)

// UNIMPLEMENTED: class RenderTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:82:0)

// UNIMPLEMENTED: class _FakeStore: field `_session` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:119:0)

// UNIMPLEMENTED: class _FakeCog: field `store` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:127:0)

// UNIMPLEMENTED: function _session: parameter `player` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:138:0)

// UNIMPLEMENTED: class BlackjackViewBoardTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_blackjack_image.py:143:0)

fn main() {
    sys.path.insert(
        0,
        (std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string()),
    );
    unittest::main();
}
