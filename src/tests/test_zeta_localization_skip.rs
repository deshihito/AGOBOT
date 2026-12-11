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

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_zeta_localization_skip.py:17:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_zeta_localization_skip.py:18:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_zeta_localization_skip.py:19:0)

// project import `core.support.localization` resolved via crate::

pub use crate::core::game::zeta::common::BotPersona;

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): ZetaModoki (tests/test_zeta_localization_skip.py:27:0)

pub fn _persona() -> BotPersona {
    BotPersona::new(
        "テストキャラ",
        "明るい性格",
        "カフェ",
        "いらっしゃいませ！",
        "https://example.com/icon.png",
    )
}

// UNIMPLEMENTED: class ZetaWebhookSkipTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_zeta_localization_skip.py:40:0)

// UNIMPLEMENTED: class ZetaHistoryOriginalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_zeta_localization_skip.py:59:0)

// UNIMPLEMENTED: class TransportSkipTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_zeta_localization_skip.py:76:0)

pub fn main() {
    let mut ROOT = std::path::Path::new(
        &std::path::Path::new(&os.path.abspath(std::path::PathBuf::from(file!())))
            .parent()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    )
    .parent()
    .map(|__s| __s.to_string_lossy().into_owned())
    .unwrap_or_default();
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest.main();
}
