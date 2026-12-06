//! sweep2 GA-17 回帰テスト: majority の最終結果が最後まで送られること。
//!
//! 監査で判明した不具合: _play のラウンド結果組み立てで表示名辞書 `names` を
//! 文字列で上書き (shadowing) していたため、回答のあったラウンドがあると
//! 最終結果の生成 (names.get) で AttributeError になり、最終結果も
//! record_win も実行されなかった。

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_majority_result.py:8:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_majority_result.py:9:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_majority_result.py:10:0)

// UNIMPLEMENTED: import core.game.majority (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_majority_result.py:12:0)

// UNIMPLEMENTED: import core.game.majority.majority (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_majority_result.py:13:0)

// UNIMPLEMENTED: class MajorityFinalResultTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_majority_result.py:16:0)

fn main() {
    unittest::main();
}
