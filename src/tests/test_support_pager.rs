//! support パネルのページめくりと、ショートカット管理の削除再描画の回帰テスト。
//!
//! 本番障害 (2026-11-08): /support のページめくりボタンが、状態 (action_page)
//! だけ進んで表示が切り替わらなかった。原因は callback が内側パネルの
//! refresh() を呼ばずにラッパーの _sync() だけで再描画していたこと。
//! あわせて同型監査で見つけた ShortcutManageSelect の削除経路
//! （内側 View への _sync() 呼び出しで AttributeError）も固定する。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:10:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:11:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:13:0)

// UNIMPLEMENTED: import cogs.support (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:15:0)

// UNIMPLEMENTED: import core.support.panel (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:16:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:17:0)

// UNIMPLEMENTED: class FakeResponse: field `edits` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:20:0)

// UNIMPLEMENTED: function walk: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:34:0)

// UNIMPLEMENTED: function find_by_custom_id: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:47:0)

// UNIMPLEMENTED: function make_interaction: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:54:0)

// UNIMPLEMENTED: class SupportPagerTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:62:0)

// UNIMPLEMENTED: class StaleGenreShortcutTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:141:0)

// UNIMPLEMENTED: class ShortcutManageDeleteTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_pager.py:162:0)

fn main() {
    unittest::main();
}
