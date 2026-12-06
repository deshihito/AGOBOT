//! sweep2 VC-12 回帰テスト: vc:echo_status が dispatch に到達すること。
//!
//! 監査で判明した不具合: hub.voice_studio の valid 集合に echo の "status" が無く、
//! レジストリに登録された vc:echo_status が常に組み合わせエラーで弾かれていた
//! （status は record 側にしか無かった）。
//!
//! 注: test_voice_group.Base.voice() は hub.voice_group（現行コードに存在しない）
//! 前提でベースラインから壊れているため、ここでは voice_studio を直接呼ぶ。

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_vc_echo_status.py:10:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_vc_echo_status.py:11:0)

// UNIMPLEMENTED: import test_voice_group (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_vc_echo_status.py:13:0)

// UNIMPLEMENTED: import tests.test_music_group (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_vc_echo_status.py:14:0)

// UNIMPLEMENTED: class EchoStatusDispatchTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sweep2_vc_echo_status.py:17:0)

fn main() {
    unittest::main();
}
