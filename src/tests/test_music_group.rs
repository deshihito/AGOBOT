//! /music グループ（PR-B）のテスト。Discord・Supabase には接続しない。
//!
//! 現行構造（メソッド＋パネル方式）への対応メモ:
//! - 旧 /music グループ（app_commands.Group）は廃止され、入口は /vc パネル
//!   （VoiceHub.dispatch_voice_action）と音楽パネル／モーダルに移った。
//!   そのため「サブコマンドが実装関数を正しい引数で呼ぶ」検証は、現行の
//!   振り分け層（dispatch_voice_action・MusicSearchModal・PlaylistNameModal・
//!   PlaylistLibraryView）が各 _xxx_impl を正しい引数で呼ぶことで確認する。
//! - 一時停止・スキップ・ループ・シャッフル・停止は、現行では音楽パネルの
//!   ボタンが状態を直接操作し、impl への引数変換層が存在しない。変換層の
//!   検証は意味を失ったため削除し、停止の実挙動は PlayAutoJoinTest で、
//!   立体音響の値設定は _spatial_impl の実挙動で確認する。
//! - _play_impl / _seek_impl / _eq_impl / _volume_impl / _speed_impl は
//!   現行の振り分け層からは呼ばれない（impl 自体の挙動は _play_impl の
//!   自動参加テストで確認する）。
//!
//! - 削除した旧コマンド（/play・!panel・/spotify_* など）が登録されていないこと
//! - プレイリストの scope（自分 / サーバー）が別々の保存先を使うこと
//! - 再生が VC に自動で参加し、別の機能が使用中なら断ること

use std::collections::HashMap;

// UNIMPLEMENTED: import inspect (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:22:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:26:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:27:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:29:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:38:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:40:0)

// UNIMPLEMENTED: import core.support.legacy (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:41:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:42:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:43:0)

// UNIMPLEMENTED: import core.vc.common (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:44:0)

// UNIMPLEMENTED: import core.vc.music (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:45:0)

// UNIMPLEMENTED: import tests.test_all_commands (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:46:0)

// UNIMPLEMENTED: import tests.test_voice_session (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:47:0)

// UNIMPLEMENTED: function _view_text: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:50:0)

// UNIMPLEMENTED: function sent_text: parameter `content` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:66:0)

// UNIMPLEMENTED: class FakeResponse: field `interaction` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:80:0)

// UNIMPLEMENTED: class FakeInteraction: field `sent` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:100:0)

// UNIMPLEMENTED: class FakeCtx: field `message` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:120:0)

// UNIMPLEMENTED: function choice: parameter `value` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:138:0)

// UNIMPLEMENTED: class Base: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:142:0)

// UNIMPLEMENTED: class SubcommandImplementationTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:169:0)

const REMOVED_SLASH: &[&str] = &[
    "join",
    "leave",
    "play",
    "pause",
    "skip",
    "seek",
    "loop",
    "shuffle",
    "queue",
    "playlist",
    "eq",
    "spatial",
    "speak",
    "spotify_link",
    "spotify_unlink",
    "spotify_playlists",
];

const REMOVED_PREFIX: &[&str] = &[
    "panel",
    "search",
    "list",
    "plist",
    "save_current",
    "plsave",
    "pllist",
    "plplay",
    "volume",
    "speed",
    "stop_all",
    "rval",
    "rres",
];

// UNIMPLEMENTED: class LegacyRemovedTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:271:0)

// UNIMPLEMENTED: class PlaylistScopeTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:290:0)

// UNIMPLEMENTED: class PlayAutoJoinTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_music_group.py:391:0)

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
