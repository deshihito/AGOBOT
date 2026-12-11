//! boardNotify 検知の堅牢化テスト。
//!
//! 成功文が Embed の description 以外（フィールド / Components V2）にあっても
//! 検知できること、Bot ID ゲートとフレーズ対の条件は維持されることを確かめる。
//! Discord には接続しない。

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_disboard_rta_rich_content.py:12:0)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_disboard_rta_rich_content.py:13:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_disboard_rta_rich_content.py:21:0)

pub use crate::core::game::rta::common::DICOALL_BOT_ID;
pub use crate::core::game::rta::common::SABACHA_BOT_ID;
pub use crate::core::game::rta::common::SHARKBOT_BOT_ID;
pub use crate::core::game::rta::common::TAKASUMI_BOT_ID;

// UNIMPLEMENTED: project import `core.game.rta.detect` has unresolved symbol(s): detect_event (tests/test_disboard_rta_rich_content.py:29:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_disboard_rta_rich_content.py:34:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_disboard_rta_rich_content.py:54:0)

// UNIMPLEMENTED: function `text_display` has unannotated parameter(s): text (tests/test_disboard_rta_rich_content.py:63:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_disboard_rta_rich_content.py:67:0)

// UNIMPLEMENTED: class RichContentDetectionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_disboard_rta_rich_content.py:71:0)

pub fn main() {
    let mut ROOT = std::path::Path::new(
        &std::path::Path::new(&os.path.abspath(std::path::PathBuf::from(file!())))
            .parent()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    )
    .parent()
    .map(|__s| __s.to_string_lossy().into_owned())
    .unwrap_or_default();
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    os.environ.setdefault("BOT_API_KEY", "test-key");
    os.environ
        .setdefault("BOT_API_BASE_URL", "http://localhost:9");
    let mut MESSAGE_ID = 1767225600000 - 1420070400000 << 22;
    unittest.main();
}
