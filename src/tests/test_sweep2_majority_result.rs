//! sweep2 GA-17 回帰テスト: majority の最終結果が最後まで送られること。
//!
//! 監査で判明した不具合: _play のラウンド結果組み立てで表示名辞書 `names` を
//! 文字列で上書き (shadowing) していたため、回答のあったラウンドがあると
//! 最終結果の生成 (names.get) で AttributeError になり、最終結果も
//! record_win も実行されなかった。

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_sweep2_majority_result.py:8:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_sweep2_majority_result.py:9:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_sweep2_majority_result.py:10:0)

// project import `core.game.majority` resolved via crate::

// UNIMPLEMENTED: project import `core.game.majority.majority` has unresolved symbol(s): MajoritySession (tests/test_sweep2_majority_result.py:13:0)

// UNIMPLEMENTED: class MajorityFinalResultTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sweep2_majority_result.py:16:0)

pub fn main() {
    unittest.main();
}
