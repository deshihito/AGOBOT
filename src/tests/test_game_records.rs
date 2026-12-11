//! ソロゲーム記録（core/game/hub/game_records.py）のテスト。
//!
//! フラッシュ暗算の設定別ベストと、数字当ての通算成績の集計・永続化、
//! および各 cog の結果表示への接続を確かめる。

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_game_records.py:9:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_game_records.py:10:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_game_records.py:19:0)

// project import `core.game.flash.cog` resolved via crate::

// project import `core.game.guess.cog` resolved via crate::

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: class StoreTestCase: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_records.py:26:0)

// UNIMPLEMENTED: class FlashRecordTest: inheritance from StoreTestCase is not supported in v1 (tests/test_game_records.py:36:0)

// UNIMPLEMENTED: class GuessRecordTest: inheritance from StoreTestCase is not supported in v1 (tests/test_game_records.py:68:0)

// UNIMPLEMENTED: class CogConnectionTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_records.py:80:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    if !sys.path.contains(&format!(
        "{}",
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
    )) {
        {
            let _ = 0;
            let _ = format!(
                "{}",
                std::env::current_exe()
                    .unwrap()
                    .parent()
                    .unwrap_or(std::path::Path::new(""))
                    .to_path_buf()
            );
        };
    }
    unittest.main();
}
