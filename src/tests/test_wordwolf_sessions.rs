//! ワードウルフがチャンネルごとに独立して同時進行できることのテスト。
//!
//! 以前は Cog の単一フィールドで状態を持っていたため、Bot 全体で同時に
//! 1 ゲームしか開けなかった。セッション化（channel_id -> WordWolfSession）で
//! 2 チャンネルが干渉せずに進むことを確かめる。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_wordwolf_sessions.py:8:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_wordwolf_sessions.py:10:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_wordwolf_sessions.py:11:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_wordwolf_sessions.py:20:0)

// UNIMPLEMENTED: import core.game.wordwolf.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_wordwolf_sessions.py:22:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_wordwolf_sessions.py:23:0)

// UNIMPLEMENTED: class WordWolfSessionsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_wordwolf_sessions.py:26:0)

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
