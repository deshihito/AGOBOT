//! 開発先行公開フラグ（core/game/hub/game_guides.py の PREVIEW_GAMES）のテスト。
//!
//! フラグの単一の真実源・ハブ表示（セレクト/詳細/ガイド）・起動時通知・
//! ゲーム内パネルの注意行が、フラグの付け外しで切り替わることを確認する。
//! 通信はしない。

use std::collections::HashSet;

// import random (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_game_preview.py:10:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_game_preview.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_game_preview.py:13:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_game_preview.py:15:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_guides::guide_for_discord;
pub use crate::core::game::hub::game_guides::is_preview_game;
pub use crate::core::game::hub::game_guides::preview_notice_line;
pub use crate::core::game::hub::game_guides::GAME_ORDER;
pub use crate::core::game::hub::game_guides::PREVIEW_LABEL;
pub use crate::core::game::hub::game_guides::PREVIEW_NOTICE;
// UNIMPLEMENTED: project import `core.game.hub.game_guides` has unresolved symbol(s): GAME_GUIDES, PREVIEW_GAMES (tests/test_game_preview.py:20:0)

// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView (tests/test_game_preview.py:24:0)

pub use crate::core::game::hub::cog::detail_embed;
pub use crate::core::game::hub::cog::select_label;
pub use crate::core::game::hub::cog::GameSelect;
pub use crate::core::game::hub::cog::GAME_COGS;
// UNIMPLEMENTED: project import `core.game.hub.cog` has unresolved symbol(s): GameHub, game_select_pages (tests/test_game_preview.py:25:0)

pub fn __data_EXPECTED_PREVIEW() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "wirecut".to_string(),
            "liardice".to_string(),
            "ito".to_string(),
            "hanabi".to_string(),
            "hoshi".to_string(),
            "trpg".to_string(),
        ])
    })
}

// UNIMPLEMENTED: function `panel_text` has unannotated parameter(s): view (tests/test_game_preview.py:30:0)

// UNIMPLEMENTED: class PreviewSourceTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_preview.py:36:0)

// UNIMPLEMENTED: class GuideNoticeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_preview.py:57:0)

// UNIMPLEMENTED: class HubDisplayTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_preview.py:77:0)

// UNIMPLEMENTED: class PanelNoticeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_preview.py:116:0)

// UNIMPLEMENTED: class CogPanelTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_preview.py:143:0)

// UNIMPLEMENTED: class CogPanelAsyncTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_preview.py:166:0)

// UNIMPLEMENTED: class _RecordingFollowup: field `calls` has no usable type annotation (from the __init__ parameter) (tests/test_game_preview.py:202:0)

pub struct _StubCog {
    pub started: i64,
}
impl _StubCog {
    pub fn new() -> Self {
        Self { started: 0 }
    }
    // UNIMPLEMENTED: function `start_recruit` has unannotated parameter(s): interaction (tests/test_game_preview.py:214:4)
}

// UNIMPLEMENTED: class _StubBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (tests/test_game_preview.py:219:0)

// UNIMPLEMENTED: class StartNoticeTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_preview.py:227:0)

pub fn main() {
    unittest.main();
}
