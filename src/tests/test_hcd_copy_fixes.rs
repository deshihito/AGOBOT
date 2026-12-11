//! HCD監査 quick fix（文言系）の回帰テスト。
//!
//! - #1 「Botのログを確認してください」がユーザ向け文から消えていること
//! - #2 NOT_LOADED 系に回復手段が入っていること
//! - #3 /help「コイン」カテゴリが現行マネー機能を案内すること
//! - #4 サーバーアシスト入口が全機能を一覧に載せ、開発都合の表現を含まないこと
//! - #5 /game の説明文体と GAME_GENRES の目的文
//! - #6 サーバーアシストジャンル説明が部分列挙でないこと
//! - #8 言語設定に実対応範囲の注記が出ること

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// import types (types) (erased)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_hcd_copy_fixes.py:17:0)

// project import `core.support` resolved via crate::

// project import `core.help.help` resolved via crate::

// project import `core.support.localization` resolved via crate::

// UNIMPLEMENTED: class LogPointerRemovalTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hcd_copy_fixes.py:28:0)

// UNIMPLEMENTED: class NotLoadedRecoveryTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hcd_copy_fixes.py:43:0)

// UNIMPLEMENTED: class CoinHelpTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hcd_copy_fixes.py:55:0)

// UNIMPLEMENTED: class ServerAssistHubRemovedTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hcd_copy_fixes.py:64:0)

// UNIMPLEMENTED: class GameCopyTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hcd_copy_fixes.py:78:0)

// UNIMPLEMENTED: class SupportGenreTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hcd_copy_fixes.py:90:0)

// UNIMPLEMENTED: class LanguageNoteTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hcd_copy_fixes.py:99:0)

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
