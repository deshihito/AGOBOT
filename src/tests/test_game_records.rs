//! ソロゲーム記録（core/game/hub/game_records.py）のテスト。
//!
//! フラッシュ暗算の設定別ベストと、数字当ての通算成績の集計・永続化、
//! および各 cog の結果表示への接続を確かめる。

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:8:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:9:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:10:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:19:0)

// UNIMPLEMENTED: import core.game.flash.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:21:0)

// UNIMPLEMENTED: import core.game.guess.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:22:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:23:0)

// UNIMPLEMENTED: class StoreTestCase: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:26:0)

// UNIMPLEMENTED: class FlashRecordTest: inheritance from StoreTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:36:0)

// UNIMPLEMENTED: class GuessRecordTest: inheritance from StoreTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:68:0)

// UNIMPLEMENTED: class CogConnectionTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_records.py:80:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    if !sys.path.contains(
        &(std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string()),
    ) {
        sys.path.insert(
            0,
            (std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .to_path_buf()
                .to_string()),
        );
    }
    unittest::main();
}
