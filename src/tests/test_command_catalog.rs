//! コマンドカタログ（core/help/help/command_catalog.py・core/help/help/command_meta.py）と /help・!help のテスト。
//!
//! 全 cog を tools/export_commands.py と同じ方法でオフラインに読み込み（Discord・Supabase には接続しない）、
//! - 登録されているコマンドすべてに command_meta のカテゴリがあること
//! - 書き出した JSON が合意した形式どおりであること
//! - /help がどのカテゴリも Discord の上限内で表示でき、候補の補完が動くこと
//! を確かめる。

// import asyncio (mapped)

// UNIMPLEMENTED: import `contextlib` has no Rust mapping (tests/test_command_catalog.py:11:0)

// import io (mapped)

// import json (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_command_catalog.py:16:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_command_catalog.py:17:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_command_catalog.py:19:0)

// project import `tools` resolved via crate::

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_command_catalog.py:27:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_command_catalog.py:28:0)

// project import `core.help.help` resolved via crate::

pub use crate::core::help::help::command_catalog::command_key;
// UNIMPLEMENTED: project import `core.help.help.command_catalog` has unresolved symbol(s): build_catalog, registered_commands, validate_catalog (tests/test_command_catalog.py:31:0)

pub const LIMITS: &[(&str, i64)] = &[
    ("title", 256),
    ("description", 4096),
    ("field_name", 256),
    ("field_value", 1024),
    ("fields", 25),
    ("total", 6000),
    ("footer", 2048),
];

// UNIMPLEMENTED: function `assert_embed_ok` has unannotated parameter(s): test, embed, label (tests/test_command_catalog.py:37:0)

// UNIMPLEMENTED: function `assert_view_ok` has unannotated parameter(s): test, view, label (tests/test_command_catalog.py:48:0)

// UNIMPLEMENTED: class FakeResponse: field `calls` has no usable type annotation (from the __init__ parameter) (tests/test_command_catalog.py:59:0)

// UNIMPLEMENTED: function `fake_interaction` has unannotated parameter(s): bot (tests/test_command_catalog.py:73:0)

// UNIMPLEMENTED: class CommandCatalogTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_command_catalog.py:77:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    unittest.main();
}
