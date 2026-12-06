//! ZetaModoki（AIロールプレイ）の本文が送信時翻訳で書き換わらないことの固定テスト。
//!
//! 背景: 送信時翻訳（core/support/localization/localization.py の断片置換）は静的UI文向けの仕組みで、
//! AI生成の動的本文にかけると英語設定サーバーで文章が崩れ、表示と会話履歴が
//! 食い違う。!ai 本体は _reply_without_localization で対象外になっており、
//! ZetaModoki の Webhook 送信も同じ扱いにする。
//!
//! - Webhook 送信 kwargs に _agobot_skip_localization が付くこと
//! - 会話履歴には生成された原文がそのまま保存されること
//! - フラグ付きペイロードは英語ロケールでも localize_kwargs で不変なこと

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_zeta_localization_skip.py:13:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_zeta_localization_skip.py:17:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_zeta_localization_skip.py:18:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_zeta_localization_skip.py:19:0)

// UNIMPLEMENTED: import core.support.localization (/home/hatch/workspace/BOT-xlate-src/tests/test_zeta_localization_skip.py:25:0)

// UNIMPLEMENTED: import core.game.zeta.common (/home/hatch/workspace/BOT-xlate-src/tests/test_zeta_localization_skip.py:26:0)

// UNIMPLEMENTED: import cogs.game (/home/hatch/workspace/BOT-xlate-src/tests/test_zeta_localization_skip.py:27:0)

fn _persona() -> BotPersona {
    BotPersona()
}

// UNIMPLEMENTED: class ZetaWebhookSkipTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_zeta_localization_skip.py:40:0)

// UNIMPLEMENTED: class ZetaHistoryOriginalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_zeta_localization_skip.py:59:0)

// UNIMPLEMENTED: class TransportSkipTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_zeta_localization_skip.py:76:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest::main();
}
