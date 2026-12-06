//! boardNotify RTA 統合ボードの表示導線のテスト。Discord には接続しない。
//!
//! - /general の新ジャンル boardnotify_rta に統合ボード（rta_board）がある
//!   （その後、別機能のボードとして ぬるぽRTA（nurupo_board）が同居した）
//! - 旧 bump/up 個別ボード8件はジャンルにもレジストリにも無い
//! - dispatch_general は rta_board で統合ボードを開き、旧8件の ID は互換
//!   プリセット（スコープ/最速最遅のみ引き継ぎ）として統合ボードに着地する

use std::collections::HashMap;

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_bump_global_ranking.py:13:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_bump_global_ranking.py:14:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_bump_global_ranking.py:16:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_bump_global_ranking.py:17:0)

const OLD_BOARD_VALUES: (&str, &str, &str, &str, &str, &str, &str, &str) = (
    "bump_leaderboard",
    "up_leaderboard",
    "bump_global_leaderboard",
    "up_global_leaderboard",
    "bump_slowest",
    "up_slowest",
    "bump_global_slowest",
    "up_global_slowest",
);

// UNIMPLEMENTED: class UnifiedBoardGenreTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_bump_global_ranking.py:34:0)

// UNIMPLEMENTED: class UnifiedBoardDispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_bump_global_ranking.py:99:0)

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
    unittest::main();
}
