//! /pay の送金の安全性と !gvc delete の権限のテスト。Discord・DB APIには接続しない。
//!
//! 偽の Discord とDB APIは tests/test_all_commands.py のものを使う。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:6:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:9:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:10:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:11:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:13:0)

// UNIMPLEMENTED: import tests.test_all_commands (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:19:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:21:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:22:0)

// UNIMPLEMENTED: import config (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:24:0)

// UNIMPLEMENTED: import core.support.api_client (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:25:0)

// UNIMPLEMENTED: import core.support.legacy (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:26:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:27:0)

// UNIMPLEMENTED: import core.general.wallet (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:28:0)

// UNIMPLEMENTED: class ThreadSafeFakeDBAPI: inheritance from FakeDBAPI is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:33:0)

// UNIMPLEMENTED: function make_interaction: parameter `bot` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:64:0)

// UNIMPLEMENTED: function user: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:83:0)

// UNIMPLEMENTED: class PayTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:87:0)

// UNIMPLEMENTED: class GvcDeleteTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_pay_gvc.py:266:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    (SENDER, RECEIVER, THIRD) = (
        (USER_ID.to_string()),
        (USER_ID + 1.to_string()),
        (USER_ID + 2.to_string()),
    );
    unittest::main();
}
