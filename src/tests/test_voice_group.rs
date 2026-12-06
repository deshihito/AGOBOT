//! 統合したボイス機能（PR-C）のテスト。Discord には接続しない。
//!
//! 現行構造（メソッド＋パネル方式）への対応メモ:
//! - 旧 /voice グループ（app_commands.Group）は廃止され、入口は VoiceHub の
//!   メソッド（voice_connection / voice_studio / voice_effects / voice_community）
//!   と /vc パネルになった。そのため検証は hub のメソッド経由で行う。
//!   テスト本体の呼び出し名（join・record・changer など）は可読性のため残し、
//!   Base.voice() が現行メソッドへ変換する。
//! - 返信は embed ではなく Components V2 ビュー（view=）で送られるため、
//!   本文の確認は FakeInteraction.texts()（V2 の TextDisplay を読む）で行う。
//!
//! - 4 個の統合入口が、各機能の実装関数を正しい引数で呼ぶこと
//! - 旧コマンド（/join・!rec・!stt・!saito・!gvc join など）が登録されていないこと
//! - 状態表示が、VC を使っている機能と開始した人を表示すること
//! - Sarashinaキーが無いとき文字起こし、Voskモデルが無いときカラオケは VC に入らずに断ること
//! - 録音の音程解析が NameError にならず音階を返すこと
//! - 録音を始めると、テキストチャンネルに全員に見えるお知らせが出ること

use std::collections::HashMap;

// UNIMPLEMENTED: import inspect (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:20:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:23:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:24:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:26:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:35:0)

// UNIMPLEMENTED: import numpy (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:36:0)

// UNIMPLEMENTED: import core.general.ai (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:38:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:39:0)

// UNIMPLEMENTED: import core.support.legacy (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:40:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:41:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:42:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:43:0)

// UNIMPLEMENTED: import core.vc.karaoke (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:44:0)

// UNIMPLEMENTED: import core.vc.music (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:45:0)

// UNIMPLEMENTED: import core.vc.rec (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:46:0)

// UNIMPLEMENTED: import core.vc.transcription (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:47:0)

// UNIMPLEMENTED: import core.vc.voicechanger (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:48:0)

// UNIMPLEMENTED: import tests.test_all_commands (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:49:0)

// UNIMPLEMENTED: import tests.test_music_group (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:50:0)

// UNIMPLEMENTED: import tests.test_voice_session (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:51:0)

// UNIMPLEMENTED: class Base: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:54:0)

// UNIMPLEMENTED: class SubcommandImplementationTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:120:0)

// UNIMPLEMENTED: class LegacyRemovedTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:207:0)

// UNIMPLEMENTED: class StatusTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:238:0)

// UNIMPLEMENTED: class ModelMissingTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:263:0)

// UNIMPLEMENTED: class RecordingTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:312:0)

// UNIMPLEMENTED: class ChangerOptionsTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_group.py:348:0)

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
