//! ! に移した持ち主専用コマンド（!d1ping・!check_api）のテスト。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_admin_prefix.py:3:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_admin_prefix.py:5:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_admin_prefix.py:6:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_admin_prefix.py:8:0)

// UNIMPLEMENTED: import core.general.d1_test (/home/hatch/workspace/BOT-xlate-src/tests/test_admin_prefix.py:14:0)

// UNIMPLEMENTED: import core.support.stat (/home/hatch/workspace/BOT-xlate-src/tests/test_admin_prefix.py:15:0)

// UNIMPLEMENTED: import cogs.support (/home/hatch/workspace/BOT-xlate-src/tests/test_admin_prefix.py:16:0)

// UNIMPLEMENTED: function ctx: parameter `author_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_admin_prefix.py:21:0)

// UNIMPLEMENTED: class AdminPrefixTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_admin_prefix.py:25:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    let mut OWNER = next(iter(ALLOWED_USER_IDS));
    unittest::main();
}
