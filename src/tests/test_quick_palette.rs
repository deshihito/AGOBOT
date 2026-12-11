//! /quick クイックパレット（cogs/quick.py）のテスト。
//!
//! オートコンプリートのフィルタ、root 別 dispatch 委譲、required 引数ありで
//! 補完フローに入ることを、Discord に接続せずモックで確認する。

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_quick_palette.py:6:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_quick_palette.py:7:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_quick_palette.py:8:0)

// project import `cogs` resolved via crate::

// project import `core.general` resolved via crate::

pub fn registry() -> ActionRegistry {
    crate::core::general::action_registry::default_registry()
}

// UNIMPLEMENTED: return type of `fake_interaction` cannot be determined uniquely from its return statements (tests/test_quick_palette.py:18:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_quick_palette.py:34:0)

// UNIMPLEMENTED: class AutocompleteFilterTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_quick_palette.py:38:0)

// UNIMPLEMENTED: class DispatchDelegationTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_quick_palette.py:78:0)

// UNIMPLEMENTED: class QuickCommandFlowTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_quick_palette.py:130:0)

pub fn main() {
    unittest.main();
}
