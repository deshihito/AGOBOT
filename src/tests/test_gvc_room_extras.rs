//! グローバルVCの追加機能（参加者数・グロチャ自動接続・メンバー確認）のテスト。
//!
//! Discord には接続しない。対象:
//! - rooms.py: text_chat の永続化、_room_members / _room_user_count
//! - chat.py: _auto_link_text_chat（VC参加に連動するグロチャ自動接続）
//! - ui.py: _TextChatToggleView（作成直後の ON/OFF 切り替え）
//! - manage.py: _members_impl（参加者全員の画像表示）

use std::collections::HashMap;

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:13:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:14:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:15:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:17:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:26:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:27:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:28:0)

// UNIMPLEMENTED: import core.vc.globalvc.chat (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:29:0)

// UNIMPLEMENTED: import core.vc.globalvc.rooms (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:30:0)

// UNIMPLEMENTED: import core.vc.globalvc.ui (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:31:0)

// UNIMPLEMENTED: function _walk_items: parameter `item` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:34:0)

// UNIMPLEMENTED: function _view_text: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:40:0)

// UNIMPLEMENTED: function _media_urls: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:51:0)

// UNIMPLEMENTED: function fake_member: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:63:0)

// UNIMPLEMENTED: function fake_client: parameter `guild_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:67:0)

// UNIMPLEMENTED: class RoomStateTestCase: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:73:0)

// UNIMPLEMENTED: class TextChatPersistenceTest: inheritance from RoomStateTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:98:0)

// UNIMPLEMENTED: class RoomMembersTest: inheritance from RoomStateTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:112:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:124:0)

// UNIMPLEMENTED: class AutoLinkTest: inheritance from RoomStateTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:141:0)

// UNIMPLEMENTED: class FakeResponder: field `user` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:169:0)

// UNIMPLEMENTED: class MembersImplTest: inheritance from RoomStateTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:183:0)

// UNIMPLEMENTED: class ToggleViewTest: inheritance from RoomStateTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:214:0)

// UNIMPLEMENTED: class BoardSafeNameTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:243:0)

// UNIMPLEMENTED: class MembersRowContentTest: inheritance from RoomStateTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:263:0)

// UNIMPLEMENTED: class MembersWiringTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_room_extras.py:301:0)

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
