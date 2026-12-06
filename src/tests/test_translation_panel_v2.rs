//! 自動翻訳設定パネルの V2 編集回帰テスト。
//!
//! 本番障害 (2026-11-10): 翻訳の言語設定を選択すると
//! 「400 Bad Request (error code: 50035): In data.embeds: The 'embeds' field
//! cannot be used when using MessageFlags.IS_COMPONENTS_V2」が表示された。
//!
//! 原因: パネルは entry.py から as_panel_v2 で送信されるためメッセージには
//! IS_COMPONENTS_V2 フラグが付く (一度付くと外せない)。ところが言語セレクトと
//! ON/OFF トグルの callback が旧来の edit_message(embed=..., view=生View) で
//! 編集していたため、V2 メッセージへの編集に embeds が入り Discord に拒否
//! されていた (設定の保存自体は編集前に完了していた)。
//!
//! このテストは本番経路 (as_panel_v2 でラップした実 View の実 callback) を
//! 使い、callback が出す編集 kwargs を discord.py 本体のペイロードビルダに
//! 通して、embeds と V2 フラグが同居しないことを固定する。フェイクは実物が
//! 持つ属性だけに限定する (PR #648 の教訓)。

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:19:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:20:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:21:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:23:0)

// UNIMPLEMENTED: import discord.utils (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:24:0)

// UNIMPLEMENTED: import discord.webhook.async_ (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:25:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:27:0)

// UNIMPLEMENTED: import core.general.translation (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:28:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:33:0)

// UNIMPLEMENTED: class FakeResponse: field `calls` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:38:0)

// UNIMPLEMENTED: function make_interaction: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:54:0)

// UNIMPLEMENTED: function walk: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:69:0)

// UNIMPLEMENTED: function payload_data: parameter `kwargs` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:82:0)

// UNIMPLEMENTED: function rendered_text: parameter `wrapper` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:95:0)

// UNIMPLEMENTED: class TranslationPanelV2Test: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_translation_panel_v2.py:102:0)

fn main() {
    let mut V2_FLAG = discord::MessageFlags().value;
    unittest::main();
}
