//! 人狼の Components V2 移行の回帰テスト。
//!
//! - 人狼の全 View が LayoutView（V2）で、コンポーネント上限内に収まること
//! - 4つのフェーズ境界スナップショットから復旧すると、再開パネルが
//!   V2（RoleCheckView）で再描画され、境界どおり再開されること
//! - 投票パネルは役割を終えたら削除されること（残留クリーンアップ）

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:8:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:10:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:11:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:13:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:20:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:22:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:23:0)

// UNIMPLEMENTED: import core.game.jinrou.entry (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:24:0)

// UNIMPLEMENTED: import core.game.jinrou (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:25:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:26:0)

// UNIMPLEMENTED: import core.game.jinrou (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:27:0)

// UNIMPLEMENTED: import core.game.jinrou.common (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:28:0)

// UNIMPLEMENTED: import core.game.jinrou.game (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:29:0)

// UNIMPLEMENTED: import core.game.jinrou.views (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:30:0)

// UNIMPLEMENTED: function view_text: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:37:0)

// UNIMPLEMENTED: function make_game: parameter `guild` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:43:0)

// UNIMPLEMENTED: class AllViewsAreV2Test: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:56:0)

// UNIMPLEMENTED: class RestoreRecoveryTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:86:0)

// UNIMPLEMENTED: class VotePanelCleanupTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_v2.py:123:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    for p in (ROOT.clone(), ROOT / "tests") {
        if !sys.path.contains(&(p.to_string())) {
            sys.path.insert(0, (p.to_string()));
        }
    }
    unittest::main();
}
