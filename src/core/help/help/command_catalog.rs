//! Bot に登録されているコマンドを調べて、共通の「コマンドカタログ」を作る。
//!
//! カタログは /help と、Web サイト向けの書き出し（tools/export_commands.py）の両方で使う。
//! コマンド名・種類・説明・オプション・権限・サーバー限定かどうか・別名は Bot から自動で読み取り、
//! カテゴリ・使い方・非表示・ガイドなど人が決める情報は core/help/help/command_meta.py から合わせる。
//!
//! 形式（TYPETA の Web サイトと合意したもの）::
//!
//!     {
//!       "generated_at": "2026-10-12T03:00:00+00:00",
//!       "categories": [{"id", "label", "description", "guide"}],
//!       "commands": [{
//!         "name": "wallet history",        # グループ名を含めた名前（先頭の / や ! は付けない）
//!         "kind": "slash" | "prefix",
//!         "category": "economy",
//!         "summary": "…", "usage": "/wallet history",
//!         "options": [{"name", "type", "required", "description"}],
//!         "permissions": ["manage_messages", …],   # Discord の権限名。Bot の持ち主だけなら "owner"
//!         "guild_only": true, "aliases": [], "hidden": false,
//!         "guide": "Markdown" | null
//!       }]
//!     }

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:25:0)

// UNIMPLEMENTED: import inspect (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:27:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:28:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:29:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:31:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:32:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:33:0)

// UNIMPLEMENTED: import core.help.help (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:35:0)

const KINDS: (&str, &str) = ("slash", "prefix");

const PREFIX: &str = "!";

const PERMISSION_LABELS: &[(&str, &str)] = &[
    ("administrator", "管理者"),
    ("manage_guild", "サーバー管理"),
    ("manage_channels", "チャンネルの管理"),
    ("manage_messages", "メッセージの管理"),
    ("manage_roles", "ロールの管理"),
    ("manage_webhooks", "ウェブフックの管理"),
    ("moderate_members", "メンバーをタイムアウト"),
    ("kick_members", "メンバーをキック"),
    ("ban_members", "メンバーをBAN"),
    ("view_channel", "チャンネルを見る"),
    ("send_messages", "メッセージの送信"),
    ("embed_links", "埋め込みリンク"),
    ("attach_files", "ファイルの添付"),
    ("add_reactions", "リアクションの追加"),
    ("read_message_history", "メッセージ履歴を読む"),
    ("connect", "ボイスチャンネルに接続"),
    ("speak", "ボイスチャンネルで発言"),
    ("owner", "Bot の持ち主"),
    ("bot_admin", "Bot の管理者"),
];

const TYPE_LABELS: &[(&str, &str)] = &[
    ("string", "文字"),
    ("integer", "整数"),
    ("number", "数値"),
    ("boolean", "はい/いいえ"),
    ("user", "ユーザー"),
    ("channel", "チャンネル"),
    ("role", "ロール"),
    ("mentionable", "ユーザー/ロール"),
    ("attachment", "ファイル"),
    ("flags", "オプション"),
];

fn command_key(kind: String, name: String) -> String {
    "command_meta で使うキー（\"/wallet\" や \"!gvc join\"）。";
    format!("{}{}", if kind == "slash" { "/" } else { PREFIX }, name)
}

fn permission_label(name: String) -> String {
    PERMISSION_LABELS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| *v)
        .unwrap_or(name)
        .to_string()
}

// UNIMPLEMENTED: function _flag_names: parameter `permissions` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:93:0)

// UNIMPLEMENTED: function _check_info: parameter `check` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:99:0)

// UNIMPLEMENTED: function _merge_unique: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:116:0)

// UNIMPLEMENTED: function _slash_root: parameter `command` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:126:0)

fn _clean_description(text: Option<String>) -> String {
    text = Some(text || "".strip());
    if ("…", "...").contains(&text) {
        "".to_string()
    } else {
        text
    }
    .to_string()
}

// UNIMPLEMENTED: function _slash_option: parameter `parameter` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:138:0)

// UNIMPLEMENTED: function _slash_usage: parameter `options` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:158:0)

// UNIMPLEMENTED: function _slash_entry: parameter `command` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:166:0)

// UNIMPLEMENTED: function _annotation_type: parameter `annotation` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:195:0)

// UNIMPLEMENTED: function _prefix_summary: parameter `command` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:222:0)

// UNIMPLEMENTED: function _prefix_entry: parameter `command` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:230:0)

// UNIMPLEMENTED: function registered_commands: parameter `bot` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:266:0)

// UNIMPLEMENTED: function _apply_meta: parameter `entry` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:277:0)

// UNIMPLEMENTED: function build_catalog: parameter `bot` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:294:0)

const CATEGORY_FIELDS: (&str, &str, &str, &str) = ("id", "label", "description", "guide");

const COMMAND_FIELDS: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "name",
    "kind",
    "category",
    "summary",
    "usage",
    "options",
    "permissions",
    "guild_only",
    "aliases",
    "hidden",
    "guide",
);

const OPTION_FIELDS: (&str, &str, &str, &str) = ("name", "type", "required", "description");

// UNIMPLEMENTED: function visible_commands: parameter `catalog` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:329:0)

// UNIMPLEMENTED: function find_command: parameter `catalog` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:334:0)

// UNIMPLEMENTED: function validate_catalog: parameter `catalog` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/help/help/command_catalog.py:357:0)

fn main() {
    let mut OTHER_CATEGORY = HashMap::from([
        ("id", "other"),
        ("label", "その他"),
        ("description", "まだカテゴリが決まっていないコマンドです。"),
        ("guide", ()),
    ]);
}
