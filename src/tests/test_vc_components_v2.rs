//! VC まわりの Components V2 化の構成テスト（Discord には接続しない）。
//!
//! - 埋め込み返信は as_embed_v2（EmbedLayoutView）で送られる
//! - パネル系ビューは PanelLayoutView で包める（embed() を持つ）
//! - グロチャ切替ビューはネイティブ LayoutView

use std::collections::HashMap;

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_components_v2.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_components_v2.py:12:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_components_v2.py:22:0)

// UNIMPLEMENTED: function walk: parameter `item` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_components_v2.py:25:0)

// UNIMPLEMENTED: function all_items: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_components_v2.py:31:0)

// UNIMPLEMENTED: class EmbedV2Test: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_components_v2.py:38:0)

// UNIMPLEMENTED: class PanelWrapTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_components_v2.py:60:0)

// UNIMPLEMENTED: class TextChatToggleViewTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_components_v2.py:95:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
        ("BOT_API_KEY", "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(_name, _value);
    }
    unittest::main();
}
