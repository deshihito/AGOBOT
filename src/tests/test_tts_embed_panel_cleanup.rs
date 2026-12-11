//! 表示系改善（2026-11-07）のテスト。
//!
//! - TTS（VOICEVOX 読み上げ）の開始/停止/1回読み上げ/設定確認が embed で出ること
//! - 音楽パネルが新しいメッセージへ切り替わるとき、旧パネルが
//!   「スナップショット付け替え → 旧削除」の順で消えること、削除失敗が
//!   パネル表示を止めないこと

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_tts_embed_panel_cleanup.py:8:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_tts_embed_panel_cleanup.py:9:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_tts_embed_panel_cleanup.py:10:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_tts_embed_panel_cleanup.py:12:0)

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (tests/test_tts_embed_panel_cleanup.py:14:0)

pub use crate::core::vc::tts::TTSSettings;
// UNIMPLEMENTED: project import `core.vc.tts` has unresolved symbol(s): TTSCog (tests/test_tts_embed_panel_cleanup.py:15:0)

pub use crate::core::vc::music::panel::PanelMixin;

pub use crate::core::vc::music::search::SearchMixin;

pub use crate::core::vc::music::state::StateMixin;

// UNIMPLEMENTED: function `_ctx` has unannotated parameter(s): send_result (tests/test_tts_embed_panel_cleanup.py:21:0)

// UNIMPLEMENTED: return type of `_tts_cog` cannot be determined uniquely from its return statements (tests/test_tts_embed_panel_cleanup.py:30:0)

// UNIMPLEMENTED: function `_view_text` has unannotated parameter(s): view (tests/test_tts_embed_panel_cleanup.py:42:0)

// UNIMPLEMENTED: class TTSEmbedTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_tts_embed_panel_cleanup.py:58:0)

// UNIMPLEMENTED: class _PanelCog: inheritance from StateMixin, SearchMixin, PanelMixin is not supported in v1 (tests/test_tts_embed_panel_cleanup.py:98:0)

// UNIMPLEMENTED: function `_panel_cog` has unannotated parameter(s): events (tests/test_tts_embed_panel_cleanup.py:102:0)

// UNIMPLEMENTED: function `_panel_message` has unannotated parameter(s): mid, events, fail (tests/test_tts_embed_panel_cleanup.py:115:0)

// UNIMPLEMENTED: class MusicPanelCleanupTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_tts_embed_panel_cleanup.py:125:0)

pub fn main() {
    unittest.main();
}
