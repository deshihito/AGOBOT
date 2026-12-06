//! 一時ログの15秒自動削除と、5大ルートパネルの失効時削除のテスト。
//!
//! - VC参加/退出・読み上げ開始/停止/1回読み上げのステータスログは
//!   delete_after=15 で送られること（チャンネルに残り続けない）。
//! - Responder が delete_after を ctx / interaction の両経路へ渡すこと。
//! - 5大ルートパネル（delete_message_on_timeout=True を立てたパネル）は
//!   PanelLayoutView のタイムアウト時にメッセージごと消えること。
//!   フラグのないパネルは従来どおり消えないこと。

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:10:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:11:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:12:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:14:0)

// UNIMPLEMENTED: import core.support.legacy (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:16:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:17:0)

// UNIMPLEMENTED: import core.vc.tts (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:19:0)

// UNIMPLEMENTED: import core.vc.music.connection (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:20:0)

// UNIMPLEMENTED: function _ctx: parameter `send_result` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:23:0)

// UNIMPLEMENTED: function _tts_cog: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:34:0)

// UNIMPLEMENTED: class TransientLogDeleteAfterTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:46:0)

// UNIMPLEMENTED: class _FlaggedPanel: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:111:0)

// UNIMPLEMENTED: class _PlainPanel: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:121:0)

// UNIMPLEMENTED: class _OptOutPanel: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:129:0)

// UNIMPLEMENTED: class _OwnTimeoutPanel: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:139:0)

// UNIMPLEMENTED: function _message: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:150:0)

// UNIMPLEMENTED: class RootPanelTimeoutDeleteTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_transient_log_and_panel_autodelete.py:154:0)

fn main() {
    unittest::main();
}
