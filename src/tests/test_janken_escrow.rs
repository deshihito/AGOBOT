//! じゃんけんの賭け金預かり台帳（data/janken_escrow.json）のテスト。
//!
//! ポーカーのチップ台帳と同じ考え方: 徴収のたびに台帳へ同期記録し、
//! 精算前にプロセスが再起動したら起動時返金 (_refund_orphaned) で全額戻る。
//! 再起動は「新しい cog インスタンス + ディスクから読み直した台帳」で模擬する。

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_janken_escrow.py:8:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_janken_escrow.py:9:0)

// import pathlib (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_janken_escrow.py:13:0)

// project import `core.game.janken.cog` resolved via crate::

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): INSUFFICIENT (tests/test_janken_escrow.py:15:0)

// UNIMPLEMENTED: class FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (tests/test_janken_escrow.py:18:0)

// UNIMPLEMENTED: class JankenEscrowTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_janken_escrow.py:42:0)

pub fn main() {
    unittest.main();
}
