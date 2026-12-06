//! 人狼の初心者ガイド（core/game/jinrou/jinrou_guide.py）と役職 ID のテスト。通信はしない。

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:4:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:5:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:7:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:14:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:15:0)

// UNIMPLEMENTED: import core.game.jinrou.entry (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:16:0)

// UNIMPLEMENTED: import core.game.jinrou (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:17:0)

// UNIMPLEMENTED: function view_text: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:20:0)

// UNIMPLEMENTED: function interaction: parameter `uid` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:29:0)

// UNIMPLEMENTED: class RoleIdTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:35:0)

// UNIMPLEMENTED: class GuideTextTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:67:0)

// UNIMPLEMENTED: class RoleNoticeTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:97:0)

// UNIMPLEMENTED: class PhaseButtonTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:131:0)

// UNIMPLEMENTED: class YandereTeamTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_guide.py:174:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    for p in (ROOT.clone(), ROOT / "tests") {
        if !sys.path.contains(&(p.to_string())) {
            sys.path.insert(0, (p.to_string()));
        }
    }
    let mut SLUG = re::compile("^[a-z0-9]+(?:-[a-z0-9]+)*$");
    unittest::main();
}
