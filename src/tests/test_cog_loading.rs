//! Discord に接続せずに cogs/ 配下の全拡張が読み込めるかを確認するテスト。
//!
//! 依存パッケージの書き忘れ、消えたファイルへの import、スラッシュコマンド名の重複を
//! 起動前に検出するためのもの。外部サービスのキーはダミー値を入れて読み込みだけを確かめる。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_cog_loading.py:6:0)

// UNIMPLEMENTED: import importlib.util (/home/hatch/workspace/BOT-xlate-src/tests/test_cog_loading.py:7:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_cog_loading.py:10:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_cog_loading.py:25:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/tests/test_cog_loading.py:26:0)

fn _cog_modules() -> Vec<String> {
    {
        let mut __v = os::listdir(os.path.join(ROOT, "cogs"))
            .iter()
            .filter(|name| **name.endswith(".py") && !**name.startswith("__"))
            .map(|name| format!("cogs.{}", *name[unimplemented!()]))
            .collect()
            .clone();
        __v.sort();
        __v
    }
}

// UNIMPLEMENTED: class CogLoadingTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_cog_loading.py:43:0)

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
