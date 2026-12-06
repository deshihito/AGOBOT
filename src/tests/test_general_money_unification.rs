//! 導線最適化 U1（/general マネー導線のマネーパネルへの一本化）の固定テスト。
//!
//! - 通常モードの /general パネルは経済3ジャンル (money / trade_craft /
//!   play) を「マネー」1ジャンルに統合し、マネーパネルの6カテゴリ入口
//!   だけを出す。36件の個別アクションはマネーパネル内のボタンから実行する。
//! - レジストリ (GENERAL_ACTIONS)・dispatch・/help・AI・保存済み
//!   ショートカットは不変で、36件へは従来どおり直接到達できる。
//! - ショートカット作成モードではカタログ全体（13ジャンル・75件）を出し、
//!   個別アクションへの新規登録を残す。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:12:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:14:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:15:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:16:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:18:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:19:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:23:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:25:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:26:0)

// UNIMPLEMENTED: import core.general.common (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:27:0)

// UNIMPLEMENTED: import core.general.panel (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:32:0)

// UNIMPLEMENTED: import core.general.money_panel (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:40:0)

// UNIMPLEMENTED: import core.general.money_panel (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:41:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:42:0)

// UNIMPLEMENTED: function _genre_select: parameter `panel` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:45:0)

// UNIMPLEMENTED: function _action_select: parameter `panel` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:49:0)

// UNIMPLEMENTED: class MoneyGenreDisplayTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:60:0)

// UNIMPLEMENTED: class ShortcutModeCatalogTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:125:0)

// UNIMPLEMENTED: class MoneyCategoryDispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:147:0)

// UNIMPLEMENTED: class ShowPanelCategoryTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:183:0)

fn main() {
    sys.path.insert(
        0,
        (std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string()),
    );
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_general_money_unification.py:53:0)
    unittest::main();
}
