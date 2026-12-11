//! ワードウルフがチャンネルごとに独立して同時進行できることのテスト。
//!
//! 以前は Cog の単一フィールドで状態を持っていたため、Bot 全体で同時に
//! 1 ゲームしか開けなかった。セッション化（channel_id -> WordWolfSession）で
//! 2 チャンネルが干渉せずに進むことを確かめる。

// import asyncio (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_wordwolf_sessions.py:10:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_wordwolf_sessions.py:11:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_wordwolf_sessions.py:20:0)

// project import `core.game.wordwolf.cog` resolved via crate::

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: class WordWolfSessionsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_wordwolf_sessions.py:26:0)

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
