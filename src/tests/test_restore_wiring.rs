//! 再起動復旧の配線完全性テスト。
//!
//! A-1（人狼が game_restore.GAME_IDS 未登録で復旧が丸ごと死んだ）/
//! A-2（五目並べ・四目並べは GAME_IDS 登録済みで保存・復旧も実装済みなのに、
//! main.py の復旧ディスパッチに無く起動時に呼ばれなかった）型の事故を防ぐため、
//! 次を機械的に検証する:
//!
//! - GAME_IDS の各 game_id について、対応するゲーム cog（cogs/game.py の
//!   登録テーブル経由で特定する、モジュール内で定義された restore_after_restart
//!   持ち Cog クラス）が main.py の _restore_voice_sessions の
//!   ディスパッチ一覧に含まれていること
//! - 逆向き: GAME_IDS 外のゲーム cog がディスパッチ一覧に含まれていないこと
//!   （保存側が GAME_IDS で弾かれ、復旧だけが空回りする事故を防ぐ）
//! - main.py の復旧件数ログ用対応表 GAME_RESTORE_COG_IDS が
//!   GAME_IDS と過不足なく一致すること
//!
//! main.py は import すると Bot 本体が生成されるため、ast で静的に読む。

use std::collections::HashMap;

// UNIMPLEMENTED: import ast (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:20:0)

// UNIMPLEMENTED: import importlib (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:21:0)

// UNIMPLEMENTED: import inspect (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:22:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:25:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:41:0)

// UNIMPLEMENTED: import cogs.game (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:43:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:44:0)

// UNIMPLEMENTED: function _main_tree: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:47:0)

// UNIMPLEMENTED: function dispatch_cog_names: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:51:0)

// UNIMPLEMENTED: function logged_game_cog_ids: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:64:0)

// UNIMPLEMENTED: function restore_capable_game_cogs: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:77:0)

// UNIMPLEMENTED: class RestoreWiringTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_restore_wiring.py:92:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
        ("BOT_API_KEY", "dummy-key"),
        ("GROQ_API_KEY", "dummy-key"),
        ("GEMINI_API_KEY", "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(_name, _value);
    }
    unittest::main();
}
