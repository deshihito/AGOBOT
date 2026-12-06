//! グローバルVCの言語（ルームの言語・表示フィルタ・言語設定）とテーマなし指定のテスト。
//!
//! Discord には接続しない。対象:
//! - rooms.py: language の永続化
//! - lang.py: room_visible / effective_filter_lang
//! - manage.py: 作成時の言語記録、テーマ「なし」の解釈、_lang_setting_impl
//! - ui.py: 一覧の言語フィルタ

use std::collections::HashMap;

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:13:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:14:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:15:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:25:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:26:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:27:0)

// UNIMPLEMENTED: import core.vc.globalvc.rooms (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:28:0)

const ADMIN_ID: i64 = 424242;

// UNIMPLEMENTED: class FakeBot: field `_admin_ids` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:33:0)

// UNIMPLEMENTED: class FakeResponder: field `user` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:41:0)

// UNIMPLEMENTED: class StoreResetCase: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:57:0)

// UNIMPLEMENTED: class LanguagePersistenceTest: inheritance from StoreResetCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:70:0)

// UNIMPLEMENTED: class RoomVisibleTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:84:0)

// UNIMPLEMENTED: class FakeGuildStore: field `data` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:92:0)

// UNIMPLEMENTED: class EffectiveFilterTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:111:0)

// UNIMPLEMENTED: class LangSettingImplTest: inheritance from StoreResetCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:138:0)

// UNIMPLEMENTED: class CreateLanguageAndThemeTest: inheritance from StoreResetCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:185:0)

// UNIMPLEMENTED: function collect_texts: parameter `item` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:235:0)

// UNIMPLEMENTED: class ListFilterViewTest: inheritance from StoreResetCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_language.py:243:0)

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
