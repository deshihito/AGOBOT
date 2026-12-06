//! core/support/usage_stats/usage_stats.py（管理者向け総量カウンタ）と !usage_stats の登録テスト。
//!
//! 個人単位の履歴（action_usage）とは別集計で、ここで見るのは総量だけ:
//! 加算・割合・トップN・日別ローテーション・保存/読み戻し・リセット。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:6:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:8:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:11:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:14:0)

// UNIMPLEMENTED: import core.help.help (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:18:0)

// UNIMPLEMENTED: import core.support.usage_stats (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:19:0)

// UNIMPLEMENTED: function make_store: parameter `tmpdir` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:20:0)

// UNIMPLEMENTED: class UsageStatsStoreTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:24:0)

// UNIMPLEMENTED: class UsageStatsHelpersTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:123:0)

// UNIMPLEMENTED: class UsageStatsSafelyTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:144:0)

// UNIMPLEMENTED: class UsageStatsRegistrationTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_usage_stats.py:158:0)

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
