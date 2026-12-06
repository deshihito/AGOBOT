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

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_judge_cog_collision.py:12:0)

// UNIMPLEMENTED: import importlib (/home/hatch/workspace/BOT-xlate-src/tests/test_judge_cog_collision.py:13:0)

// UNIMPLEMENTED: import importlib.util (/home/hatch/workspace/BOT-xlate-src/tests/test_judge_cog_collision.py:14:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_judge_cog_collision.py:17:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_judge_cog_collision.py:18:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_judge_cog_collision.py:33:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/tests/test_judge_cog_collision.py:34:0)

fn _install_needle_stub() -> bool {
    "needle が無い環境向けに import 用スタブを差し込む。差し込んだら True。";
    if importlib.util.find_spec("needle") != () {
        return false;
    }
    let mut stub = types::ModuleType("needle");
    stub.extract = || ();
    sys.modules["needle"] = stub;
    true
}

// UNIMPLEMENTED: class JudgeCogCollisionTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_judge_cog_collision.py:47:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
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
    unittest::main();
}
