//! コマンドカタログ（core/help/help/command_catalog.py・core/help/help/command_meta.py）と /help・!help のテスト。
//!
//! 全 cog を tools/export_commands.py と同じ方法でオフラインに読み込み（Discord・Supabase には接続しない）、
//! - 登録されているコマンドすべてに command_meta のカテゴリがあること
//! - 書き出した JSON が合意した形式どおりであること
//! - /help がどのカテゴリも Discord の上限内で表示でき、候補の補完が動くこと
//! を確かめる。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:10:0)

// UNIMPLEMENTED: import contextlib (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:11:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:12:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:15:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:16:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:17:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:19:0)

// UNIMPLEMENTED: import tools (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:25:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:27:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:28:0)

// UNIMPLEMENTED: import core.help.help (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:30:0)

// UNIMPLEMENTED: import core.help.help.command_catalog (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:31:0)

const LIMITS: &[(&str, i64)] = &[
    ("title", 256),
    ("description", 4096),
    ("field_name", 256),
    ("field_value", 1024),
    ("fields", 25),
    ("total", 6000),
    ("footer", 2048),
];

// UNIMPLEMENTED: function assert_embed_ok: parameter `test` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:37:0)

// UNIMPLEMENTED: function assert_view_ok: parameter `test` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:48:0)

// UNIMPLEMENTED: class FakeResponse: field `calls` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:59:0)

// UNIMPLEMENTED: function fake_interaction: parameter `bot` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:73:0)

// UNIMPLEMENTED: class CommandCatalogTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_command_catalog.py:77:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
