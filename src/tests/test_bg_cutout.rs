//! 背景透過・絵文字/スタンプ化（core/general/bg_cutout.py）のテスト。
//!
//! 移行後のフロー: パネルで用途選択 → 署名付き一時リンク発行（発行者だけに
//! エフェメラルで提示）→ ブラウザ側で処理 → 結果が bot_kv 経由で戻り、
//! Bot が発行元チャンネルへ公開投稿する。ここでは Discord に接続せず
//! 偽オブジェクトで、トークンの署名・検証、発行フロー、結果ポーリングの
//! 計画と投稿を確かめる。ブラウザ側の処理仕様（寸法・サイズ上限・GIF）は
//! web/tests/bgcut.test.mjs 側で確かめる。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:11:0)

// UNIMPLEMENTED: import base64 (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:12:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:13:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:16:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:17:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:19:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:25:0)

// UNIMPLEMENTED: import core.general.bg_cutout (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:26:0)

const _TEST_KEY: &str = "test-bot-api-key";

// UNIMPLEMENTED: function _with_key: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:39:0)

// UNIMPLEMENTED: class TokenTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:45:0)

// UNIMPLEMENTED: class _FakeUser: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:120:0)

// UNIMPLEMENTED: class _FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:126:0)

// UNIMPLEMENTED: class _FakeInteraction: field `user` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:136:0)

// UNIMPLEMENTED: class _Harness: inheritance from BgCutoutMixin is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:148:0)

// UNIMPLEMENTED: class FlowTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:154:0)

const _NOW: f64 = 1700100000.0;

// UNIMPLEMENTED: function _record: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:221:0)

// UNIMPLEMENTED: class _FakeKv: field `records` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:244:0)

// UNIMPLEMENTED: class PostPlanTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:257:0)

// UNIMPLEMENTED: class _FakeBot: field `_channel` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:280:0)

// UNIMPLEMENTED: class PollerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:291:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_bg_cutout.py:337:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
