//! 監査 #10「常時フッター／定型文の棚卸し」の結果を固定するテスト。
//!
//! - /help: 📖 の凡例はカテゴリページ全ページのフッターから、概要（入口）へ移設
//! - /game: 詳細・ランキングの静的フッターを削除
//! - UNO 募集: ボタン説明の静的フッターを削除
//! Discord には接続しない。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:9:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:12:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:21:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:22:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:24:0)

// UNIMPLEMENTED: import tests.test_all_commands (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:25:0)

// UNIMPLEMENTED: import core.game.hub.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:27:0)

// UNIMPLEMENTED: import core.game.uno.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:28:0)

// UNIMPLEMENTED: import cogs.help (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:29:0)

// UNIMPLEMENTED: import core.game.hub.game_guides (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:30:0)

const BOOK_LEGEND: &str = "はガイド（くわしい説明）があるコマンドです";

fn _catalog() -> Value {
    HashMap::from([
        (
            "categories",
            vec![HashMap::from([
                ("id", "general"),
                ("label", "一般"),
                ("description", "日常機能"),
                ("guide", ""),
            ])],
        ),
        (
            "commands",
            vec![HashMap::from([
                ("name", "general"),
                ("kind", "slash"),
                ("hidden", false),
                ("category", "general"),
                ("usage", "/general"),
                ("summary", "一般機能の操作パネルを表示します"),
                ("guide", "ガイド本文"),
                ("permissions", vec![]),
                ("options", vec![]),
                ("aliases", vec![]),
                ("guild_only", false),
            ])],
        ),
    ])
}

// UNIMPLEMENTED: class HelpFooterTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:49:0)

// UNIMPLEMENTED: class GameFooterTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:63:0)

// UNIMPLEMENTED: class UnoLobbyFooterTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_static_footers.py:77:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    if !sys.path.contains(&(ROOT / "tests".to_string())) {
        sys.path.insert(0, (ROOT / "tests".to_string()));
    }
    unittest::main();
}
