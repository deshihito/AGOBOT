//! レベルアップ通知の送信先設定 (guild_settings "levelup_notify") のテスト。
//!
//! 仕様 (3状態):
//! - 未設定: オン扱いで、EXPが入った場所 (発言したチャンネル/いたVC) へ通知する。
//! - カスタムチャンネル設定時: そのチャンネルにのみ通知する。
//! - オフ (enabled=False): 一切通知しない。
//! - 指定チャンネルが削除済み/投稿不可なら、現行の送信先へフォールバックし、
//!   警告ログを残す (無言で行き先が変わらないようにする)。
//!
//! 送信経路は core/general/exp/levelup.py の _notify_levelup に集約されており、
//! チャットEXP / VC退室 / VC tick の3経路すべてがこれを通る。設定パネルは
//! core/support/levelup.py の LevelUpNotifyPanel (/support レベルアップ通知)。

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:15:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:16:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:17:0)

// UNIMPLEMENTED: import cogs.support (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:19:0)

// UNIMPLEMENTED: import core.general.exp.levelup (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:20:0)

// UNIMPLEMENTED: import core.support.levelup (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:21:0)

// UNIMPLEMENTED: import core.general.exp.levelup (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:22:0)

// UNIMPLEMENTED: import core.support.levelup (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:23:0)

const GUILD_ID: i64 = 100;

// UNIMPLEMENTED: class FakeStore: field `sections` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:33:0)

// UNIMPLEMENTED: function fake_channel: parameter `cid` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:53:0)

// UNIMPLEMENTED: function fake_guild: parameter `channels` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:68:0)

// UNIMPLEMENTED: function fake_user: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:77:0)

// UNIMPLEMENTED: function store_with: parameter `raw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:81:0)

// UNIMPLEMENTED: class GetLevelupSettingsTests: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:85:0)

// UNIMPLEMENTED: class NotifyLevelupRoutingTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:107:0)

// UNIMPLEMENTED: function fake_panel_interaction: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:183:0)

// UNIMPLEMENTED: class LevelUpPanelTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_notify.py:199:0)

fn main() {
    unittest::main();
}
