//! /help: カテゴリごとのコマンド一覧と、コマンドごとの使い方・ガイドを表示する。
//!
//! 一覧は core/command_catalog.py のカタログ（Web サイトと同じデータ）から作る。
//! プレフィックスの !help もこのカタログを使う形に置き換える（詳しい一覧は /help に案内する）。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:7:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:11:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:12:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:13:0)

// UNIMPLEMENTED: import core.help.help.command_catalog (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:15:0)

// UNIMPLEMENTED: import core.help.help.command_meta (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:17:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:18:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:19:0)

const EMBED_TITLE: i64 = 256;

const EMBED_DESCRIPTION: i64 = 4096;

const FIELD_VALUE: i64 = 1024;

const FIELD_NAME: i64 = 256;

const MAX_FIELDS: i64 = 25;

const SELECT_OPTIONS: i64 = 25;

const OPTION_TEXT: i64 = 100;

const CHOICES: i64 = 25;

const CHOICE_TEXT: i64 = 100;

const PAGE_BUDGET: i64 = 3500;

const COLOR: i64 = 16777215;

const VIEW_TIMEOUT: i64 = 600;

fn clip(text: Option<String>, limit: i64) -> String {
    text = Some(text || "");
    if (text.len() as i64) <= limit {
        text
    } else {
        format!("{}{}", text[unimplemented!()], "…")
    }
}

fn discord_markdown(text: String) -> String {
    "Markdown の見出し（## など）を、埋め込みでも読みやすい太字に置き換える。";
    re::sub("^#{1,6}\\s*(.+?)\\s*$", "**\\1**", text || "").strip()
}

// UNIMPLEMENTED: function _category: parameter `catalog` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:47:0)

// UNIMPLEMENTED: function _permission_note: parameter `entry` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:51:0)

// UNIMPLEMENTED: function entry_line: parameter `entry` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:57:0)

fn __data_ACTION_CATEGORY_MAP() -> &'static HashMap<String, Vec<(String, Option<String>)>> {
    static DATA: std::sync::OnceLock<HashMap<String, Vec<(String, Option<String>)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "support",
                vec![
                    ("general", "survival"),
                    ("support", "automation"),
                    ("support", "notices"),
                    ("support", "analysis"),
                ],
            ),
            (
                "economy",
                vec![
                    ("general", "money"),
                    ("general", "trade_craft"),
                    ("general", "play"),
                    ("general", "rta"),
                    ("general", "boardnotify_rta"),
                ],
            ),
            ("game", vec![("game", ())]),
            ("voice", vec![("vc", ())]),
            (
                "fun",
                vec![
                    ("general", "custom"),
                    ("general", "zeta"),
                    ("general", "make_image"),
                    ("general", "exp"),
                    ("general", "garden"),
                    ("general", "fortune"),
                    ("general", "utility"),
                ],
            ),
            (
                "admin",
                vec![
                    ("support", "moderation"),
                    ("support", "roles"),
                    ("support", "logs"),
                    ("support", "boardnotify"),
                    ("support", "sns"),
                ],
            ),
        ])
    })
}

fn panel_action_lines(category_id: String) -> Vec<String> {
    "カテゴリに対応するパネル機能を「開き方」つきの行として生成する。\n\n    レジストリの読み込みに失敗しても /help 自体は壊さない（空リストを返す）。\n    ";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:92:4)
    // UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:93:8)
    let mut specs = action_registry.default_registry().all();
    let mut targets = __data_ACTION_CATEGORY_MAP()
        .get(&category_id)
        .cloned()
        .unwrap_or(vec![]);
    let mut lines: Vec<String> = vec![];
    for (root, genre) in targets {
        for spec in specs {
            if spec.root != root {
                continue;
            }
            if genre != () && spec.genre != genre {
                continue;
            }
            if ("game", "vc").contains(&root) {
                let mut route = format!("/{}", root);
            } else {
                route = format!("/{} → {}", root, spec.genre_label);
            }
            lines.push(format!("・{}（{}）", spec.label, route));
        }
    }
    lines
}

const HIDDEN_FEATURE_LINE: &str =
    "隠し機能: チャンネルで「今北産業」と送ると、直近の会話を最大3行で要約します。";

// UNIMPLEMENTED: function overview_embed: parameter `catalog` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:118:0)

// UNIMPLEMENTED: function category_pages: parameter `catalog` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:135:0)

// UNIMPLEMENTED: function command_embed: parameter `entry` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:163:0)

// UNIMPLEMENTED: function guide_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:192:0)

// UNIMPLEMENTED: function command_choices: parameter `catalog` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:197:0)

// UNIMPLEMENTED: class CategorySelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:222:0)

// UNIMPLEMENTED: class FunctionSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:240:0)

const CATEGORY_GUIDE: &str = "__category__";

// UNIMPLEMENTED: class GuideSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:266:0)

// UNIMPLEMENTED: class HelpView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:296:0)

// UNIMPLEMENTED: class BackView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:373:0)

// UNIMPLEMENTED: class CommandView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:400:0)

// UNIMPLEMENTED: class CatalogHelpCommand: inheritance from commands.HelpCommand is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:436:0)

// UNIMPLEMENTED: class HelpCog: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:484:0)

fn main() {
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/cog.py:534:0)
}
