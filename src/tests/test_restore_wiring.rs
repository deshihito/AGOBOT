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

// UNIMPLEMENTED: import `ast` has no Rust mapping (tests/test_restore_wiring.py:20:0)

// UNIMPLEMENTED: import `importlib` has no Rust mapping (tests/test_restore_wiring.py:21:0)

// UNIMPLEMENTED: import `inspect` has no Rust mapping (tests/test_restore_wiring.py:22:0)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_restore_wiring.py:25:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_restore_wiring.py:41:0)

// project import `cogs.game` resolved via crate::

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: return type of `_main_tree` cannot be determined uniquely from its return statements (tests/test_restore_wiring.py:47:0)

// UNIMPLEMENTED: return type of `dispatch_cog_names` cannot be determined uniquely from its return statements (tests/test_restore_wiring.py:51:0)

// UNIMPLEMENTED: return type of `logged_game_cog_ids` cannot be determined uniquely from its return statements (tests/test_restore_wiring.py:64:0)

// UNIMPLEMENTED: return type of `restore_capable_game_cogs` cannot be determined uniquely from its return statements (tests/test_restore_wiring.py:77:0)

// UNIMPLEMENTED: class RestoreWiringTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_restore_wiring.py:92:0)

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
        ("GROQ_API_KEY".to_string(), "dummy-key"),
        ("GEMINI_API_KEY".to_string(), "dummy-key"),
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
    unittest.main();
}
