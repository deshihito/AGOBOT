//! core/action_usage（利用履歴: よく使う／最近使った）のテスト。
//!
//! 集計はギルド×ユーザの個人単位のみ（仕様書 D-2）。保存先は guild_settings
//! ストアの "action_usage" セクションを模した MemoryStore を使う。

// UNIMPLEMENTED: import `copy` has no Rust mapping (tests/test_action_usage.py:6:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_action_usage.py:7:0)

// project import `core.general` resolved via crate::

// UNIMPLEMENTED: class MemoryStore: field `data` has no usable type annotation (from the __init__ parameter) (tests/test_action_usage.py:12:0)

pub const GUILD: i64 = 111;

pub const USER: i64 = 222;

// UNIMPLEMENTED: class RecordTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_action_usage.py:30:0)

// UNIMPLEMENTED: class HistoryPanelSpecsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_action_usage.py:92:0)

// UNIMPLEMENTED: class PanelHistorySelectTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_action_usage.py:125:0)

pub fn main() {
    unittest.main();
}
