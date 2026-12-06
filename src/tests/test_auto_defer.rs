//! 自動 defer ウォッチドッグ（core/support/auto_defer.py）の回帰テスト。
//!
//! 実機症状: パネル操作で、callback の読み込み（DB/API 往復・画像生成）だけで
//! 初回応答の制限（約3秒）を超えて「応答しませんでした」になる。
//!
//! 対策の検証:
//! - 遅い callback は制限前に defer で ACK され、後段の編集が
//!   edit_original_response で届く（処理が落ちない）
//! - 速い callback には defer が割り込まない（見た目・挙動不変）
//! - component 以外（スラッシュコマンド本体）は対象外
//! - View / callback 単位の opt-out が効く（モーダル起動系など）
//! - modal_submit は thinking defer で ACK される
//! - GamePanelView.on_error が InteractionResponded を可視化しない

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:16:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:17:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:18:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:19:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:21:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:23:0)

// UNIMPLEMENTED: import core.support.auto_defer (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:24:0)

// UNIMPLEMENTED: class FakeResponse: field `_holder` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:36:0)

// UNIMPLEMENTED: class FakeFollowup: field `sent` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:66:0)

// UNIMPLEMENTED: function fake_interaction: parameter `interaction_type` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:75:0)

// UNIMPLEMENTED: function make_view: parameter `callback` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:94:0)

// UNIMPLEMENTED: class ErrorRecordingView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:102:0)

// UNIMPLEMENTED: class AutoDeferDispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:115:0)

// UNIMPLEMENTED: class AutoDeferModalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:204:0)

// UNIMPLEMENTED: class HelperTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:227:0)

// UNIMPLEMENTED: class GamePanelViewOnErrorTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_auto_defer.py:246:0)

fn main() {
    unittest::main();
}
