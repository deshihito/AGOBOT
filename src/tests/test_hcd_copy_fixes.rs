//! HCD監査 quick fix（文言系）の回帰テスト。
//!
//! - #1 「Botのログを確認してください」がユーザ向け文から消えていること
//! - #2 NOT_LOADED 系に回復手段が入っていること
//! - #3 /help「コイン」カテゴリが現行マネー機能を案内すること
//! - #4 サーバーアシスト入口が全機能を一覧に載せ、開発都合の表現を含まないこと
//! - #5 /game の説明文体と GAME_GENRES の目的文
//! - #6 サーバーアシストジャンル説明が部分列挙でないこと
//! - #8 言語設定に実対応範囲の注記が出ること

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:12:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:16:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:17:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:23:0)

// UNIMPLEMENTED: import core.help.help (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:24:0)

// UNIMPLEMENTED: import core.support.localization (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:25:0)

// UNIMPLEMENTED: class LogPointerRemovalTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:28:0)

// UNIMPLEMENTED: class NotLoadedRecoveryTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:43:0)

// UNIMPLEMENTED: class CoinHelpTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:55:0)

// UNIMPLEMENTED: class ServerAssistHubRemovedTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:64:0)

// UNIMPLEMENTED: class GameCopyTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:78:0)

// UNIMPLEMENTED: class SupportGenreTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:90:0)

// UNIMPLEMENTED: class LanguageNoteTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hcd_copy_fixes.py:99:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest::main();
}
