// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_shortcuts.py:1:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_shortcuts.py:2:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_shortcuts.py:3:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): GENERAL_ACTIONS, GENERAL_GENRES, GeneralPanel, GeneralCog, ShortcutManagerView, ShortcutRootPanel, ShortcutMessageInteraction (tests/test_shortcuts.py:4:0)

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): GameDetailView, GameHubView (tests/test_shortcuts.py:7:0)

// project import `core.general` resolved via crate::

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2 (tests/test_shortcuts.py:9:0)

// UNIMPLEMENTED: class MemoryStore: field `data` has no usable type annotation (from the __init__ parameter) (tests/test_shortcuts.py:12:0)

// UNIMPLEMENTED: class ShortcutTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_shortcuts.py:26:0)

pub fn main() {
    unittest.main();
}
