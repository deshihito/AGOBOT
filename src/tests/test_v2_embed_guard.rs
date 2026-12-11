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

use std::collections::HashSet;

use std::path::PathBuf;

// UNIMPLEMENTED: import `ast` has no Rust mapping (tests/test_v2_embed_guard.py:17:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_v2_embed_guard.py:18:0)

// import pathlib (mapped)

pub fn __data_REPO_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
    })
}

pub fn __data_TARGET_DIRS() -> &'static Vec<PathBuf> {
    static DATA: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        vec![
            __data_REPO_ROOT().join("core"),
            __data_REPO_ROOT().join("cogs"),
        ]
    })
}

pub fn __data_V2_VIEW_FUNCS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "as_panel_v2".to_string(),
            "as_embed_v2".to_string(),
            "wrap_panel_view".to_string(),
            "PanelLayoutView".to_string(),
            "EmbedLayoutView".to_string(),
        ])
    })
}

pub fn __data_SEND_EDIT_ATTRS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "send".to_string(),
            "send_message".to_string(),
            "edit".to_string(),
            "edit_message".to_string(),
            "edit_original_response".to_string(),
        ])
    })
}

// UNIMPLEMENTED: function `_is_none` has unannotated parameter(s): expr (tests/test_v2_embed_guard.py:32:0)

// UNIMPLEMENTED: function `_builds_v2_view` has unannotated parameter(s): expr (tests/test_v2_embed_guard.py:36:0)

// UNIMPLEMENTED: function `_violations_in_source` has unannotated parameter(s): src, label (tests/test_v2_embed_guard.py:46:0)

// UNIMPLEMENTED: function `_violations` has unannotated parameter(s): path (tests/test_v2_embed_guard.py:66:0)

// UNIMPLEMENTED: class V2EmbedGuardTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_v2_embed_guard.py:71:0)

pub fn main() {
    unittest.main();
}
