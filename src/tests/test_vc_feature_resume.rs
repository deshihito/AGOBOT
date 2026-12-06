//! VC 各機能（録音・カラオケ・文字起こし・ボイスチェンジャー）の再起動後自動再開のテスト。
//!
//! Discord には接続しない。
//!
//! - core/vc/vc_feature_restore.py: 再開用エントリの保存・読み出し・掃除
//! - 各 cog の restore_after_restart: 保存→復旧で再開に必要な情報が揃うこと、
//!   人がいない／チャンネルが消えた場合は再開せず掃除されること、
//!   壊れたスナップショットでも起動が止まらないこと
//!
//! 再開は「同設定の新規セッション」が上限で、録音データ・歌唱履歴などの
//! セッション途中データは復元されない（各 cog の docstring 参照）。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:14:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:17:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:18:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:19:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:21:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:30:0)

// UNIMPLEMENTED: import core.general.ai (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:32:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:33:0)

// UNIMPLEMENTED: import core.vc.karaoke (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:34:0)

// UNIMPLEMENTED: import core.vc.rec (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:35:0)

// UNIMPLEMENTED: import core.vc.transcription (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:36:0)

// UNIMPLEMENTED: import core.vc.voicechanger (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:37:0)

// UNIMPLEMENTED: class FakeMember: field `guild_permissions` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:41:0)

// UNIMPLEMENTED: class FakeTextChannel: field `name` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:49:0)

// UNIMPLEMENTED: class FakeVC: field `connected` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:69:0)

// UNIMPLEMENTED: class FakeVoiceChannel: field `members` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:103:0)

// UNIMPLEMENTED: class FakeGuild: field `voice_client` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:116:0)

// UNIMPLEMENTED: function make_bot: parameter `guilds` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:130:0)

// UNIMPLEMENTED: class StoreTestCase: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:140:0)

// UNIMPLEMENTED: function make_world: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:151:0)

// UNIMPLEMENTED: function entry: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:164:0)

// UNIMPLEMENTED: class FeatureStoreTest: inheritance from StoreTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:175:0)

// UNIMPLEMENTED: class RecordResumeTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:208:0)

// UNIMPLEMENTED: function _kwargs_text: parameter `kwargs` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:293:0)

// UNIMPLEMENTED: class KaraokeResumeTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:309:0)

// UNIMPLEMENTED: class TranscriptionResumeTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:362:0)

// UNIMPLEMENTED: class ChangerResumeTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_feature_resume.py:425:0)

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
