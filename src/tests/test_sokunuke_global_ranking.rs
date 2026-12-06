//! 即抜けRTAの全サーバー（グローバル）ランキングのテスト。Discord には接続しない。
//!
//! - core/game/sokunuke_rta/cog.py: _global_best_records の集計（全サーバー横断・
//!   ユーザーごとの最速）と leaderboard(scope="global") の表示
//! - core/support/guild_settings.py: all_sections（全サーバー分の1セクション取得）

use std::collections::HashMap;

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:14:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:15:0)

// UNIMPLEMENTED: import core.game.sokunuke_rta (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:24:0)

// UNIMPLEMENTED: import core.game.sokunuke_rta.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:25:0)

// UNIMPLEMENTED: import core.support.guild_settings (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:26:0)

// UNIMPLEMENTED: class GlobalBestRecordsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:31:0)

// UNIMPLEMENTED: class AllSectionsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:64:0)

// UNIMPLEMENTED: class FakeStore: field `_by_guild` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:82:0)

// UNIMPLEMENTED: class GlobalLeaderboardTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sokunuke_global_ranking.py:96:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
        ("BOT_API_KEY", "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(_name, _value);
    }
    let mut SECTION = sokunuke_mod.SECTION;
    unittest::main();
}
