//! グローバルVC 常設ルームとテーマ（日替わり自動テーマ）のテスト。Discord には接続しない。
//!
//! - core/vc/globalvc/themes.py: ルーム名と日付から決まる決定的なテーマ割り当て
//! - core/vc/globalvc/rooms.py: permanent / theme / theme_auto の永続化（旧形式との互換）
//!   と rotate_room_themes の対象範囲（自動テーマの常設ルームだけが回る）

use std::collections::HashMap;

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:9:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:12:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:13:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:14:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:24:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:25:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:26:0)

// UNIMPLEMENTED: import core.vc.globalvc.manage (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:27:0)

// UNIMPLEMENTED: import core.vc.globalvc.rooms (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:28:0)

// UNIMPLEMENTED: class ThemeForTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:35:0)

// UNIMPLEMENTED: class RoomPersistenceTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:55:0)

// UNIMPLEMENTED: class RotateRoomThemesTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:89:0)

const ADMIN_ID: i64 = 999;

// UNIMPLEMENTED: class FakeBot: field `_admin_ids` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:129:0)

// UNIMPLEMENTED: class FakeResponder: field `user` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:137:0)

// UNIMPLEMENTED: class AdminGateTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:153:0)

// UNIMPLEMENTED: class AdminDeleteTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:227:0)

// UNIMPLEMENTED: class ThemePoolExpansionTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:283:0)

// UNIMPLEMENTED: class GvcPermCommandTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_themes.py:294:0)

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
    let mut JST = themes.JST;
    let mut DAY1 = datetime::datetime(2026, 11, 8, 12, 0);
    let mut DAY2 = datetime::datetime(2026, 11, 9, 12, 0);
    unittest::main();
}
