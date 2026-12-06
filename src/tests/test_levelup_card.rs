//! Tests for level-up card customization (feature gap #2).

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_card.py:2:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_card.py:6:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_card.py:7:0)

// UNIMPLEMENTED: import core.general.exp (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_card.py:13:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_card.py:14:0)

// UNIMPLEMENTED: import tests.fake_kv_supabase (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_card.py:15:0)

// UNIMPLEMENTED: class LevelupCardThemeTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_card.py:18:0)

// UNIMPLEMENTED: class LevelupCardPrefsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_card.py:33:0)

// UNIMPLEMENTED: class LevelupCardRenderThemeTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_card.py:61:0)

// UNIMPLEMENTED: class LevelupCardXpBarTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_levelup_card.py:80:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest::main();
}
