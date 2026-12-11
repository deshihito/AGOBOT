//! judgement と judge_comment の両機能がロードできることの回帰テスト。
//!
//! 両モジュールが同名の ``JudgeCog`` クラスを定義していたため、discord.py の
//! cog 名一意性チェック（ClientException: Cog named 'JudgeCog' already loaded）に
//! 引っかかり、後から読み込まれた方が常時ロード失敗していた（どちらが死ぬかは
//! os.listdir の順序依存）。judge_comment 側を ``JudgeCommentCog`` に改名したので、
//! 読み込み順序によらず両機能が共存できることを確認する。
//!
//! judgement はラズパイにだけ入っている ``needle`` に依存する。無い環境では
//! import 用の最小スタブを差し込んでテストする（実物がある環境ではそちらを使う）。

use std::collections::HashMap;

// import asyncio (mapped)

// UNIMPLEMENTED: import `importlib` has no Rust mapping (tests/test_judge_cog_collision.py:13:0)

// UNIMPLEMENTED: import `importlib.util` has no Rust mapping (tests/test_judge_cog_collision.py:14:0)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_judge_cog_collision.py:17:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_judge_cog_collision.py:18:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_judge_cog_collision.py:33:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_judge_cog_collision.py:34:0)

pub fn _install_needle_stub() -> bool {
    if importlib.util.find_spec("needle").is_some() {
        return false;
    }
    let mut stub = todo!("UNIMPLEMENTED: `types.ModuleType()` has no Rust equivalent");
    stub.extract = || ();
    // UNIMPLEMENTED: assignment target is unsupported (tests/test_judge_cog_collision.py:43:4)
    true
}

// UNIMPLEMENTED: class JudgeCogCollisionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_judge_cog_collision.py:47:0)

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
    for (name, value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
        ("BOT_API_KEY", "dummy-key"),
        ("GROQ_API_KEY", "dummy-key"),
        ("GEMINI_API_KEY", "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(name, value);
    }
    unittest.main();
}
