//! 逮捕時間の帯変更（30分〜1時間）と脱獄のテスト（2026-11-06）。
//!
//! - 逮捕時間の定数が 30〜60 分の帯に収まっていること
//! - 脱獄: 成功で即時釈放、失敗で +10 分（通算 60 分キャップ）、
//!   10 分間隔のクールダウン、試行状態の永続化
//! - マネーパネル: 脱獄ボタンは逮捕中のときだけ出ること、逮捕中でない
//!   ユーザーは脱獄できないこと

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_prison_jailbreak.py:14:0)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_prison_jailbreak.py:17:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.general.items.items` has unresolved symbol(s): JST (tests/test_prison_jailbreak.py:22:0)

// UNIMPLEMENTED: class _ScriptedRandom: field `_values` has no usable type annotation (from the __init__ parameter) (tests/test_prison_jailbreak.py:27:0)

// UNIMPLEMENTED: function `_store` has unannotated parameter(s): tmp, rng (tests/test_prison_jailbreak.py:37:0)

// UNIMPLEMENTED: class PrisonDurationBandTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_prison_jailbreak.py:42:0)

// UNIMPLEMENTED: class JailbreakStoreTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_prison_jailbreak.py:58:0)

// UNIMPLEMENTED: class _FakeBot: field `_circulation` has no usable type annotation (from the __init__ parameter) (tests/test_prison_jailbreak.py:143:0)

// UNIMPLEMENTED: class JailbreakPanelTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_prison_jailbreak.py:151:0)

pub fn main() {
    {
        let _ = 0;
        let _ = format!(
            "{}",
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
        );
    };
    let mut T0 = datetime(2026, 11, 6, 12, 0);
    unittest.main();
}
