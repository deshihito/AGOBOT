//! support パネルのページめくりと、ショートカット管理の削除再描画の回帰テスト。
//!
//! 本番障害 (2026-11-08): /support のページめくりボタンが、状態 (action_page)
//! だけ進んで表示が切り替わらなかった。原因は callback が内側パネルの
//! refresh() を呼ばずにラッパーの _sync() だけで再描画していたこと。
//! あわせて同型監査で見つけた ShortcutManageSelect の削除経路
//! （内側 View への _sync() 呼び出しで AttributeError）も固定する。

// import asyncio (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_support_pager.py:11:0)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_support_pager.py:12:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_support_pager.py:13:0)

// project import `cogs.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.panel` has unresolved symbol(s): SupportPanelView, support_action_pages (tests/test_support_pager.py:16:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2 (tests/test_support_pager.py:17:0)

// UNIMPLEMENTED: class FakeResponse: field `edits` has no usable type annotation (from the __init__ parameter) (tests/test_support_pager.py:20:0)

// UNIMPLEMENTED: function `walk` has unannotated parameter(s): view (tests/test_support_pager.py:34:0)

// UNIMPLEMENTED: function `find_by_custom_id` has unannotated parameter(s): view, custom_id (tests/test_support_pager.py:47:0)

// UNIMPLEMENTED: function `make_interaction` has unannotated parameter(s): user_id, guild_id (tests/test_support_pager.py:54:0)

// UNIMPLEMENTED: class SupportPagerTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_pager.py:62:0)

// UNIMPLEMENTED: class StaleGenreShortcutTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_pager.py:141:0)

// UNIMPLEMENTED: class ShortcutManageDeleteTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_pager.py:162:0)

pub fn main() {
    unittest.main();
}
