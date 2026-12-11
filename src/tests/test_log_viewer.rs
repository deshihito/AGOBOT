//! ログビューア（core/support/log_viewer/cog.py、!logs）のテスト（監査 #9）。
//!
//! bot.log_buffer のフェイクで、行数指定・重要度フィルタ・エラー分岐を固定する。

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_log_viewer.py:6:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_log_viewer.py:7:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_log_viewer.py:8:0)

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): LogViewer (tests/test_log_viewer.py:10:0)

pub const LOGS: &[&str] = &[
    "[INFO] 起動しました",
    "[ERROR] 何か壊れた",
    "[INFO] 処理中",
    "[WARNING] 注意",
    "[ERROR] また壊れた",
];

// UNIMPLEMENTED: function `_make_cog` has unannotated parameter(s): logs, with_buffer (tests/test_log_viewer.py:21:0)

// UNIMPLEMENTED: class LogsCommandTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_log_viewer.py:36:0)

pub fn main() {
    unittest.main();
}
