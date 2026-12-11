//! グローバルVCの言語（ルームの言語・表示フィルタ・言語設定）とテーマなし指定のテスト。
//!
//! Discord には接続しない。対象:
//! - rooms.py: language の永続化
//! - lang.py: room_visible / effective_filter_lang
//! - manage.py: 作成時の言語記録、テーマ「なし」の解釈、_lang_setting_impl
//! - ui.py: 一覧の言語フィルタ

use std::collections::HashMap;

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_gvc_language.py:14:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_gvc_language.py:15:0)

// import pathlib (mapped)

// project import `core.vc` resolved via crate::

// project import `core.vc.globalvc` resolved via crate::

// project import `core.vc.globalvc` resolved via crate::

pub use crate::core::vc::globalvc::rooms::RoomConfig;

pub const ADMIN_ID: i64 = 424242;

// UNIMPLEMENTED: class FakeBot: field `_admin_ids` has no usable type annotation (from the __init__ parameter) (tests/test_gvc_language.py:33:0)

// UNIMPLEMENTED: class FakeResponder: field `user` has no usable type annotation (from the __init__ parameter) (tests/test_gvc_language.py:41:0)

// UNIMPLEMENTED: class StoreResetCase: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_language.py:57:0)

// UNIMPLEMENTED: class LanguagePersistenceTest: inheritance from StoreResetCase is not supported in v1 (tests/test_gvc_language.py:70:0)

// UNIMPLEMENTED: class RoomVisibleTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_language.py:84:0)

// UNIMPLEMENTED: class FakeGuildStore: field `data` has no usable type annotation (from the __init__ parameter) (tests/test_gvc_language.py:92:0)

// UNIMPLEMENTED: class EffectiveFilterTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_language.py:111:0)

// UNIMPLEMENTED: class LangSettingImplTest: inheritance from StoreResetCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_gvc_language.py:138:0)

// UNIMPLEMENTED: class CreateLanguageAndThemeTest: inheritance from StoreResetCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_gvc_language.py:185:0)

// UNIMPLEMENTED: function `collect_texts` has unannotated parameter(s): item, out (tests/test_gvc_language.py:235:0)

// UNIMPLEMENTED: class ListFilterViewTest: inheritance from StoreResetCase is not supported in v1 (tests/test_gvc_language.py:243:0)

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
