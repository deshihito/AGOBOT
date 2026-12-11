//! HCD監査 quick fix #9（失敗アイコンの一次統一）の回帰テスト。
//!
//! ユーザ向け失敗文の接頭辞 ⚠️ を core/emojis の FAILED に寄せた。
//! 警告そのものに意味がある箇所（UNO のドロー警告、ハニーポットの警告文、
//! 市場の取引停止の見出し、統計行、設定プレビューの注意書き等）は対象外として残す。

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_hcd_icon_fixes.py:12:0)

// project import `core.support` resolved via crate::

pub use crate::core::support::emojis::FAILED;

pub const CONVERTED_FILES: &[&str] = &[
    "core/support/globalchat/cog.py",
    "core/support/server_setup/cog.py",
    "core/game/shiritori/cog.py",
    "core/vc/karaoke/entry.py",
    "core/vc/rec/entry.py",
    "core/vc/saito.py",
    "core/vc/transcription/entry.py",
    "core/vc/voicechanger/entry.py",
    "core/support/messages.py",
    "core/vc/music/connection.py",
    "core/vc/globalvc/chat.py",
    "core/vc/globalvc/manage.py",
    "core/support/quest.py",
    "core/support/sns.py",
    "core/support/voice_trigger.py",
    "core/vc/hub.py",
    "core/vc/trigger.py",
    "core/vc/tts.py",
    "core/vc/voice_session.py",
];

pub const ALLOWED_MARKERS: (&str,) = ("アンダーラン",);

// UNIMPLEMENTED: class IconUnificationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hcd_icon_fixes.py:48:0)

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
    unittest.main();
}
