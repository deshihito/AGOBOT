//! 日替わりテーマの多言語化のテスト。Discord には接続しない。
//!
//! - 言語ごとのプール（THEME_POOLS）が全言語そろい、並び順が一致する
//! - theme_for はルームの言語でテーマを返し、同じ話題が言語横断で選ばれる
//! - rotate_room_themes は各ルームの言語でテーマを割り当てる

use std::collections::HashMap;

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:9:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:13:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:23:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:24:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:25:0)

// UNIMPLEMENTED: import core.vc.globalvc.lang (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:26:0)

// UNIMPLEMENTED: import core.vc.globalvc.rooms (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:27:0)

// UNIMPLEMENTED: class ThemePoolsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:32:0)

// UNIMPLEMENTED: class ThemeForLangTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:47:0)

// UNIMPLEMENTED: class RotateByRoomLanguageTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_theme_i18n.py:71:0)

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
    let mut DAY = datetime::date(2026, 11, 8);
    unittest::main();
}
