//! 公式の常設ルーム（言語ごとの自動作成）のテスト。Discord には接続しない。
//!
//! - 起動時の ensure_official_rooms が、対応言語ごとに
//!   「日替わりテーマ部屋」と「テーマなしフリー部屋」を1つずつ作る
//! - 既にあるルームは上書きしない（冪等・ユーザー作成ルームを奪わない）
//! - 自動テーマ部屋だけが日替わり回転の対象になる

use std::collections::HashMap;

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_gvc_official_rooms.py:13:0)

// import pathlib (mapped)

// project import `core.vc` resolved via crate::

// project import `core.vc.globalvc` resolved via crate::

pub use crate::core::vc::globalvc::lang::LOCALE_LABELS;

pub use crate::core::vc::globalvc::rooms::RoomConfig;

// UNIMPLEMENTED: class EnsureOfficialRoomsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_official_rooms.py:29:0)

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
