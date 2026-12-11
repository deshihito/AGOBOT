//! /vc コマンドの応答期限切れ（10062 Unknown interaction）フォールバックのテスト。
//!
//! defer が期限切れで失敗しても、パネルを通常メッセージとしてチャンネルに出す。
//! Discord には接続しない。

use std::collections::HashMap;

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_vc_hub_panel_fallback.py:9:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_vc_hub_panel_fallback.py:10:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_vc_hub_panel_fallback.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_vc_hub_panel_fallback.py:22:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_vc_hub_panel_fallback.py:23:0)

// project import `core.vc` resolved via crate::

pub struct _Resp {}
impl _Resp {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (tests/test_vc_hub_panel_fallback.py:29:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (tests/test_vc_hub_panel_fallback.py:30:4)
}

// UNIMPLEMENTED: function `not_found` has unannotated parameter(s): code (tests/test_vc_hub_panel_fallback.py:33:0)

// UNIMPLEMENTED: function `make_interaction` has unannotated parameter(s): defer_side_effect (tests/test_vc_hub_panel_fallback.py:37:0)

// UNIMPLEMENTED: class VcPanelFallbackTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_hub_panel_fallback.py:50:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL".to_string(), "http://127.0.0.1:9"),
        ("BOT_API_KEY".to_string(), "dummy"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        {
            let __k = _name.to_string();
            let __d = _value.to_string();
            match std::env::var(&__k) {
                Ok(__v) => __v,
                Err(_) => {
                    std::env::set_var(&__k, &__d);
                    __d
                }
            }
        };
    }
    sys.modules.setdefault(
        "yt_dlp",
        todo!("UNIMPLEMENTED: `types.ModuleType()` has no Rust equivalent"),
    );
    unittest.main();
}
