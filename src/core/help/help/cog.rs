//! /help: カテゴリごとのコマンド一覧と、コマンドごとの使い方・ガイドを表示する。
//!
//! 一覧は core/command_catalog.py のカタログ（Web サイトと同じデータ）から作る。
//! プレフィックスの !help もこのカタログを使う形に置き換える（詳しい一覧は /help に案内する）。

use std::collections::HashMap;

// from __future__ import annotations (compile-time only)

// import re (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/help/help/cog.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/help/help/cog.py:12:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/help/help/cog.py:13:0)

pub use crate::core::help::help::command_catalog::command_key;
pub use crate::core::help::help::command_catalog::permission_label;
// UNIMPLEMENTED: project import `core.help.help.command_catalog` has unresolved symbol(s): build_catalog, find_command, registered_commands, visible_commands (core/help/help/cog.py:15:0)

// UNIMPLEMENTED: project import `core.help.help.command_meta` has unresolved symbol(s): COMMAND_META (core/help/help/cog.py:17:0)

pub use crate::core::support::emojis::BACK;
pub use crate::core::support::emojis::BOOK;
pub use crate::core::support::emojis::LEFT;
pub use crate::core::support::emojis::RIGHT;

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2, edit_panel_v2, track_panel_from_interaction, wrap_panel_view (core/help/help/cog.py:19:0)

pub const EMBED_TITLE: i64 = 256;

pub const EMBED_DESCRIPTION: i64 = 4096;

pub const FIELD_VALUE: i64 = 1024;

pub const FIELD_NAME: i64 = 256;

pub const MAX_FIELDS: i64 = 25;

pub const SELECT_OPTIONS: i64 = 25;

pub const OPTION_TEXT: i64 = 100;

pub const CHOICES: i64 = 25;

pub const CHOICE_TEXT: i64 = 100;

pub const PAGE_BUDGET: i64 = 3500;

pub const COLOR: i64 = 16777215;

pub const VIEW_TIMEOUT: i64 = 600;

pub fn clip(text: Option<String>, limit: i64) -> String {
    text = {
        let __v = (text).clone();
        if __v.is_some() {
            __v
        } else {
            ""
        }
    };
    if ((text).len() as i64) <= limit {
        text
    } else {
        todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported") + "…"
    }
}

pub fn discord_markdown(text: String) -> String {
    regex::Regex::new(&"^#{1,6}\\s*(.+?)\\s*$")
        .unwrap()
        .replace_all(
            &{
                let __v = (text).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    ""
                }
            },
            "**\\1**".as_str(),
        )
        .into_owned()
        .trim()
        .to_string()
}

// UNIMPLEMENTED: function `_category` has unannotated parameter(s): catalog (core/help/help/cog.py:47:0)

// UNIMPLEMENTED: function `_permission_note` has unannotated parameter(s): entry (core/help/help/cog.py:51:0)

// UNIMPLEMENTED: function `entry_line` has unannotated parameter(s): entry (core/help/help/cog.py:57:0)

pub fn __data_ACTION_CATEGORY_MAP() -> &'static HashMap<String, Vec<(String, Option<String>)>> {
    static DATA: std::sync::OnceLock<HashMap<String, Vec<(String, Option<String>)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "support".to_string(),
                vec![
                    ("general", "survival"),
                    ("support", "automation"),
                    ("support", "notices"),
                    ("support", "analysis"),
                ],
            ),
            (
                "economy".to_string(),
                vec![
                    ("general", "money"),
                    ("general", "trade_craft"),
                    ("general", "play"),
                    ("general", "rta"),
                    ("general", "boardnotify_rta"),
                ],
            ),
            ("game".to_string(), vec![("game", ())]),
            ("voice".to_string(), vec![("vc", ())]),
            (
                "fun".to_string(),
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
                "admin".to_string(),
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

pub fn panel_action_lines(category_id: String) -> Vec<String> {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (specs) escape into enclosing scope (core/help/help/cog.py:92:4)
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
            if genre.is_some() && spec.genre != genre {
                continue;
            }
            if ("game", "vc").contains(&root) {
                let mut route = format!("/{}", root);
            } else {
                let mut route = format!("/{} → {}", root, spec.genre_label);
            }
            lines.push(format!("・{}（{}）", spec.label, route));
        }
    }
    lines
}

pub const HIDDEN_FEATURE_LINE: &str =
    "隠し機能: チャンネルで「今北産業」と送ると、直近の会話を最大3行で要約します。";

// UNIMPLEMENTED: function `overview_embed` has unannotated parameter(s): catalog (core/help/help/cog.py:118:0)

// UNIMPLEMENTED: function `category_pages` has unannotated parameter(s): catalog (core/help/help/cog.py:135:0)

// UNIMPLEMENTED: function `command_embed` has unannotated parameter(s): entry, catalog (core/help/help/cog.py:163:0)

// UNIMPLEMENTED: function guide_embed: return type annotation has no Rust equivalent in v1 (core/help/help/cog.py:192:0)

// UNIMPLEMENTED: function `command_choices` has unannotated parameter(s): catalog (core/help/help/cog.py:197:0)

// UNIMPLEMENTED: class CategorySelect: inheritance from discord.ui.Select is not supported in v1 (core/help/help/cog.py:222:0)

// UNIMPLEMENTED: class FunctionSelect: inheritance from discord.ui.Select is not supported in v1 (core/help/help/cog.py:240:0)

pub const CATEGORY_GUIDE: &str = "__category__";

// UNIMPLEMENTED: class GuideSelect: inheritance from discord.ui.Select is not supported in v1 (core/help/help/cog.py:266:0)

// UNIMPLEMENTED: class HelpView: inheritance from discord.ui.View is not supported in v1 (core/help/help/cog.py:296:0)

// UNIMPLEMENTED: class BackView: inheritance from discord.ui.View is not supported in v1 (core/help/help/cog.py:373:0)

// UNIMPLEMENTED: class CommandView: inheritance from discord.ui.View is not supported in v1 (core/help/help/cog.py:400:0)

// UNIMPLEMENTED: class CatalogHelpCommand: inheritance from commands.HelpCommand is not supported in v1 (core/help/help/cog.py:436:0)

// UNIMPLEMENTED: class HelpCog: inheritance from commands.Cog is not supported in v1 (core/help/help/cog.py:484:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/help/help/cog.py:534:0)

fn main() {}
