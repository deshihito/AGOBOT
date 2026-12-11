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

// import tempfile (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_game_session_persistence.py:15:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_game_session_persistence.py:18:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.shogi.shogi_engine` has unresolved symbol(s): Color (tests/test_game_session_persistence.py:22:0)

// project import `core.game.babanuki.cog` resolved via crate::

// project import `core.game.chess.cog` resolved via crate::

// project import `core.game.daifugo.cog` resolved via crate::

// project import `core.game.othello.cog` resolved via crate::

// project import `core.game.shinkei.cog` resolved via crate::

// project import `core.game.shiritori.cog` resolved via crate::

// project import `core.game.shogi.cog` resolved via crate::

// project import `core.game.uno.cog` resolved via crate::

// project import `core.game.wordle.cog` resolved via crate::

// UNIMPLEMENTED: class FetchChannel: inheritance from FakeChannel is not supported in v1 (tests/test_game_session_persistence.py:34:0)

// UNIMPLEMENTED: function `make_world` has unannotated parameter(s): channel_id, guild_id, user_ids (tests/test_game_session_persistence.py:54:0)

// UNIMPLEMENTED: class StoreTestCase: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_session_persistence.py:62:0)

// UNIMPLEMENTED: class StoreBasicsTest: inheritance from StoreTestCase is not supported in v1 (tests/test_game_session_persistence.py:97:0)

// UNIMPLEMENTED: class ShogiRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_session_persistence.py:114:0)

// UNIMPLEMENTED: class ChessRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_session_persistence.py:172:0)

// UNIMPLEMENTED: class OthelloRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_session_persistence.py:200:0)

// UNIMPLEMENTED: class DaifugoRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_session_persistence.py:228:0)

// UNIMPLEMENTED: class BabanukiRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_session_persistence.py:258:0)

// UNIMPLEMENTED: class ShinkeiRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_session_persistence.py:287:0)

// UNIMPLEMENTED: class ShiritoriRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_session_persistence.py:326:0)

// UNIMPLEMENTED: class UnoRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_session_persistence.py:359:0)

// UNIMPLEMENTED: class WordleRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_game_session_persistence.py:412:0)

pub fn main() {
    unittest.main();
}
