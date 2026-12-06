//! 対局中ゲームセッションの再起動復旧テスト（core/game/hub/game_restore.py と各ゲーム cog）。
//!
//! Discord には接続しない。検証すること:
//!
//! - 各対象ゲーム: 状態の保存 → 実ファイルへの flush → 再読込（別プロセスの
//!   起動を模す）→ （新しい cog での）復旧で対局が一致し、
//!   そのまま続行・終了まで進んで後片付けされる
//! - チャンネルが消えたスナップショットは復旧されず掃除される
//! - ストアの JSON が壊れていても、またエントリの中身が壊れていても、
//!   復旧処理が例外なく終わり対象エントリが掃除される

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:13:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:14:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:15:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:18:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:21:0)

// UNIMPLEMENTED: import core.game.shogi.shogi_engine (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:22:0)

// UNIMPLEMENTED: import core.game.babanuki.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:23:0)

// UNIMPLEMENTED: import core.game.chess.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:24:0)

// UNIMPLEMENTED: import core.game.daifugo.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:25:0)

// UNIMPLEMENTED: import core.game.othello.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:26:0)

// UNIMPLEMENTED: import core.game.shinkei.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:27:0)

// UNIMPLEMENTED: import core.game.shiritori.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:28:0)

// UNIMPLEMENTED: import core.game.shogi.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:29:0)

// UNIMPLEMENTED: import core.game.uno.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:30:0)

// UNIMPLEMENTED: import core.game.wordle.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:31:0)

// UNIMPLEMENTED: class FetchChannel: inheritance from FakeChannel is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:34:0)

// UNIMPLEMENTED: function make_world: parameter `channel_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:54:0)

// UNIMPLEMENTED: class StoreTestCase: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:62:0)

// UNIMPLEMENTED: class StoreBasicsTest: inheritance from StoreTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:97:0)

// UNIMPLEMENTED: class ShogiRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:114:0)

// UNIMPLEMENTED: class ChessRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:172:0)

// UNIMPLEMENTED: class OthelloRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:200:0)

// UNIMPLEMENTED: class DaifugoRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:228:0)

// UNIMPLEMENTED: class BabanukiRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:258:0)

// UNIMPLEMENTED: class ShinkeiRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:287:0)

// UNIMPLEMENTED: class ShiritoriRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:326:0)

// UNIMPLEMENTED: class UnoRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:359:0)

// UNIMPLEMENTED: class WordleRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_session_persistence.py:412:0)

fn main() {
    unittest::main();
}
