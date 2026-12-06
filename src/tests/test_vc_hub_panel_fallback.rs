//! /vc コマンドの応答期限切れ（10062 Unknown interaction）フォールバックのテスト。
//!
//! defer が期限切れで失敗しても、パネルを通常メッセージとしてチャンネルに出す。
//! Discord には接続しない。

use std::collections::HashMap;

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:9:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:10:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:12:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:22:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:23:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:25:0)

struct _Resp {}

impl _Resp {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:29:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:30:4)
}

// UNIMPLEMENTED: function not_found: parameter `code` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:33:0)

// UNIMPLEMENTED: function make_interaction: parameter `defer_side_effect` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:37:0)

// UNIMPLEMENTED: class VcPanelFallbackTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_hub_panel_fallback.py:50:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:9"),
        ("BOT_API_KEY", "dummy"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(_name, _value);
    }
    sys.modules
        .setdefault("yt_dlp", types::ModuleType("yt_dlp"));
    unittest::main();
}
