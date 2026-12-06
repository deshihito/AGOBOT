//! Components V2 と embeds の併用 (50035) の再発防止ガード。
//!
//! Discord は IS_COMPONENTS_V2 フラグ付きメッセージで embeds を使えず、
//! 送信/編集ペイロードに「空でない embeds」と「V2 ビュー」が同居すると
//! 400 Bad Request (error code: 50035) になる。embed=None (embed のクリア)
//! と V2 ビューの併用は edit_panel_v2 の正規パターンなので対象外。
//!
//! 静的に断定できるのは「同じ呼び出しの中で embed(s)= (None 以外) と
//! V2 ビュー生成 (as_panel_v2 / as_embed_v2 / wrap_panel_view /
//! PanelLayoutView / EmbedLayoutView) を同時に渡す」形だけなので、
//! ガードの範囲はそこに限る。V2 で送信されたパネルの callback が
//! embed= で編集する形 (2026-11-10 の自動翻訳設定の障害) は呼び出し側と
//! 送信側が離れていて静的には断定できないため、フローの回帰テスト
//! (tests/test_translation_panel_v2.py) で固定する。

// UNIMPLEMENTED: import ast (/home/hatch/workspace/BOT-xlate-src/tests/test_v2_embed_guard.py:17:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_v2_embed_guard.py:18:0)

// UNIMPLEMENTED: function _is_none: parameter `expr` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_v2_embed_guard.py:32:0)

// UNIMPLEMENTED: function _builds_v2_view: parameter `expr` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_v2_embed_guard.py:36:0)

// UNIMPLEMENTED: function _violations_in_source: parameter `src` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_v2_embed_guard.py:46:0)

// UNIMPLEMENTED: function _violations: parameter `path` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_v2_embed_guard.py:66:0)

// UNIMPLEMENTED: class V2EmbedGuardTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_v2_embed_guard.py:71:0)

fn main() {
    let mut REPO_ROOT = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
        .parent()
        .unwrap()
        .to_path_buf();
    let mut TARGET_DIRS = vec![REPO_ROOT.join("core"), REPO_ROOT.join("cogs")];
    let mut V2_VIEW_FUNCS = unimplemented!();
    let mut SEND_EDIT_ATTRS = unimplemented!();
    unittest::main();
}
