//! 即抜けRTAの全サーバー（グローバル）ランキングのテスト。Discord には接続しない。
//!
//! - core/game/sokunuke_rta/cog.py: _global_best_records の集計（全サーバー横断・
//!   ユーザーごとの最速）と leaderboard(scope="global") の表示
//! - core/support/guild_settings.py: all_sections（全サーバー分の1セクション取得）

use std::collections::HashMap;

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_sokunuke_global_ranking.py:11:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_sokunuke_global_ranking.py:12:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_sokunuke_global_ranking.py:14:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_sokunuke_global_ranking.py:15:0)

// project import `core.game.sokunuke_rta` resolved via crate::

// UNIMPLEMENTED: project import `core.game.sokunuke_rta.cog` has unresolved symbol(s): SokuNukeRta, _global_best_records (tests/test_sokunuke_global_ranking.py:25:0)

// UNIMPLEMENTED: project import `core.support.guild_settings` has unresolved symbol(s): GuildSettings (tests/test_sokunuke_global_ranking.py:26:0)

// UNIMPLEMENTED: class GlobalBestRecordsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sokunuke_global_ranking.py:31:0)

// UNIMPLEMENTED: class AllSectionsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sokunuke_global_ranking.py:64:0)

// UNIMPLEMENTED: class FakeStore: field `_by_guild` has no usable type annotation (from the __init__ parameter) (tests/test_sokunuke_global_ranking.py:82:0)

// UNIMPLEMENTED: class GlobalLeaderboardTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sokunuke_global_ranking.py:96:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL".to_string(), "http://127.0.0.1:8787"),
        ("BOT_API_KEY".to_string(), "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        {
            let __k = _name.to_string();
            let __d = _value.to_string();
            match std::env::var(&__k) {
                Ok(__v) => __v,
                Err(_) => {
                    std::env::set_var(&__k, &__d);
                    __d
                }
            }
        };
    }
    let mut SECTION = crate::core::game::sokunuke_rta::cog::SECTION;
    unittest.main();
}
