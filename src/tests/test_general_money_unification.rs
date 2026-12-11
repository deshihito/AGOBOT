//! 導線最適化 U1（/general マネー導線のマネーパネルへの一本化）の固定テスト。
//!
//! - 通常モードの /general パネルは経済3ジャンル (money / trade_craft /
//!   play) を「マネー」1ジャンルに統合し、マネーパネルの6カテゴリ入口
//!   だけを出す。36件の個別アクションはマネーパネル内のボタンから実行する。
//! - レジストリ (GENERAL_ACTIONS)・dispatch・/help・AI・保存済み
//!   ショートカットは不変で、36件へは従来どおり直接到達できる。
//! - ショートカット作成モードではカタログ全体（13ジャンル・75件）を出し、
//!   個別アクションへの新規登録を残す。

// import asyncio (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_general_money_unification.py:15:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_general_money_unification.py:16:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_general_money_unification.py:18:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_general_money_unification.py:19:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_general_money_unification.py:23:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): CATEGORIES, MoneyPanelCog (tests/test_general_money_unification.py:25:0)

// project import `core.general` resolved via crate::

pub use crate::core::general::common::GENERAL_ACTIONS;
pub use crate::core::general::common::GENERAL_GENRES;
pub use crate::core::general::common::MONEY_PANEL_CATEGORY_VALUES;

// UNIMPLEMENTED: project import `core.general.panel` has unresolved symbol(s): MONEY_PANEL_ENTRIES, GeneralActionSelect, GeneralGenreSelect, GeneralPanel, general_panel_actions, general_panel_genres (tests/test_general_money_unification.py:32:0)

// project import `core.general.money_panel` resolved via crate::

// project import `core.general.money_panel` resolved via crate::

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: function `_genre_select` has unannotated parameter(s): panel (tests/test_general_money_unification.py:45:0)

// UNIMPLEMENTED: function `_action_select` has unannotated parameter(s): panel (tests/test_general_money_unification.py:49:0)

pub async fn _drain_background_records() {
    let mut tasks = action_usage
        ._background_tasks
        .into_iter()
        .collect::<Vec<_>>();
    if tasks {
        (todo!("UNIMPLEMENTED: `asyncio.gather()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    }
}

// UNIMPLEMENTED: class MoneyGenreDisplayTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_general_money_unification.py:60:0)

// UNIMPLEMENTED: class ShortcutModeCatalogTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_general_money_unification.py:125:0)

// UNIMPLEMENTED: class MoneyCategoryDispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_general_money_unification.py:147:0)

// UNIMPLEMENTED: class ShowPanelCategoryTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_general_money_unification.py:183:0)

pub fn main() {
    {
        let _ = 0;
        let _ = format!(
            "{}",
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
        );
    };
    unittest.main();
}
