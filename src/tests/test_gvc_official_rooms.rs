//! 公式の常設ルーム（言語ごとの自動作成）のテスト。Discord には接続しない。
//!
//! - 起動時の ensure_official_rooms が、対応言語ごとに
//!   「日替わりテーマ部屋」と「テーマなしフリー部屋」を1つずつ作る
//! - 既にあるルームは上書きしない（冪等・ユーザー作成ルームを奪わない）
//! - 自動テーマ部屋だけが日替わり回転の対象になる

use std::collections::HashMap;

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_official_rooms.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_official_rooms.py:13:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_official_rooms.py:23:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_official_rooms.py:24:0)

// UNIMPLEMENTED: import core.vc.globalvc.lang (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_official_rooms.py:25:0)

// UNIMPLEMENTED: import core.vc.globalvc.rooms (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_official_rooms.py:26:0)

// UNIMPLEMENTED: class EnsureOfficialRoomsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_official_rooms.py:29:0)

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
    unittest::main();
}
