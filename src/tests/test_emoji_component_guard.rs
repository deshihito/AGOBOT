//! アプリ絵文字ロールアウトの同型バグ再発防止ガード。
//!
//! Discord はコンポーネントの label / placeholder 文字列内ではカスタム絵文字
//! markup を描画しない (本文/TextDisplay/Embed では描画される)。そのため:
//!
//! - label= / placeholder= 引数に core.support.emojis の定数や "<:" markup を埋めない
//!   (絵文字は emoji= 引数側で持たせる)。
//! - 通常文字列 (f文字列でないセグメント) に {MUSIC} のような定数名
//!   プレースホルダを残さない (暗黙の文字列連結で f文字列に混ざると
//!   そのセグメントだけ展開されず波括弧ごと表示される)。
//!
//! 対象は修正済みモジュール群。入力書式の例示 placeholder や Embed の
//! title は描画・用途が異なるため対象外 (監査で個別に disposition 済み)。

// UNIMPLEMENTED: import `ast` has no Rust mapping (tests/test_emoji_component_guard.py:15:0)

// import re (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_emoji_component_guard.py:17:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_emoji_component_guard.py:18:0)

// import pathlib (mapped)

// UNIMPLEMENTED: function `_emoji_names` has unannotated parameter(s): tree (tests/test_emoji_component_guard.py:33:0)

// UNIMPLEMENTED: function `_value_uses_emoji` has unannotated parameter(s): node, emoji_names (tests/test_emoji_component_guard.py:52:0)

// UNIMPLEMENTED: function `_violations` has unannotated parameter(s): path (tests/test_emoji_component_guard.py:63:0)

// UNIMPLEMENTED: class EmojiComponentGuardTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_emoji_component_guard.py:103:0)

// UNIMPLEMENTED: class ChessShogiPageOptionsEmojiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_emoji_component_guard.py:111:0)

// UNIMPLEMENTED: class BinjouViewEmojiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_emoji_component_guard.py:124:0)

// UNIMPLEMENTED: class SpatialControlViewEmojiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_emoji_component_guard.py:139:0)

pub fn main() {
    let mut REPO_ROOT = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .to_path_buf()
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .to_path_buf();
    let mut TARGET_FILES = vec![
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        REPO_ROOT.join("core/support/binjou.py"),
        REPO_ROOT.join("core/game/chess/cog.py"),
        REPO_ROOT.join("core/game/shogi/cog.py"),
    ];
    let mut _SINGLE_BRACE = re.compile("(?<!\\{)\\{([A-Za-z_][A-Za-z0-9_]*)\\}(?!\\})");
    unittest.main();
}
