//! 一時ログの15秒自動削除と、5大ルートパネルの失効時削除のテスト。
//!
//! - VC参加/退出・読み上げ開始/停止/1回読み上げのステータスログは
//!   delete_after=15 で送られること（チャンネルに残り続けない）。
//! - Responder が delete_after を ctx / interaction の両経路へ渡すこと。
//! - 5大ルートパネル（delete_message_on_timeout=True を立てたパネル）は
//!   PanelLayoutView のタイムアウト時にメッセージごと消えること。
//!   フラグのないパネルは従来どおり消えないこと。

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_transient_log_and_panel_autodelete.py:10:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_transient_log_and_panel_autodelete.py:11:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_transient_log_and_panel_autodelete.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_transient_log_and_panel_autodelete.py:14:0)

pub use crate::core::support::legacy::TRANSIENT_LOG_DELETE_AFTER_SECONDS;
// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (tests/test_transient_log_and_panel_autodelete.py:16:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): PanelLayoutView, as_panel_v2, edit_panel_v2, track_panel_from_interaction (tests/test_transient_log_and_panel_autodelete.py:17:0)

// UNIMPLEMENTED: project import `core.vc.tts` has unresolved symbol(s): TTSCog (tests/test_transient_log_and_panel_autodelete.py:19:0)

pub use crate::core::vc::music::connection::ConnectionMixin;

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:23:0)

// UNIMPLEMENTED: return type of `_tts_cog` cannot be determined uniquely from its return statements (tests/test_transient_log_and_panel_autodelete.py:34:0)

// UNIMPLEMENTED: class TransientLogDeleteAfterTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:46:0)

// UNIMPLEMENTED: class _FlaggedPanel: inheritance from discord.ui.View is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:111:0)

// UNIMPLEMENTED: class _PlainPanel: inheritance from discord.ui.View is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:121:0)

// UNIMPLEMENTED: class _OptOutPanel: inheritance from discord.ui.View is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:129:0)

// UNIMPLEMENTED: class _OwnTimeoutPanel: inheritance from discord.ui.View is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:139:0)

// UNIMPLEMENTED: return type of `_message` cannot be determined uniquely from its return statements (tests/test_transient_log_and_panel_autodelete.py:150:0)

// UNIMPLEMENTED: class RootPanelTimeoutDeleteTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:154:0)

pub fn main() {
    unittest.main();
}
