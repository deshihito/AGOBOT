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

use serde_json::Value;

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `inspect` has no Rust mapping (core/help/help/command_catalog.py:27:0)

// UNIMPLEMENTED: import `typing` has runtime use (typing) and is not erased (core/help/help/command_catalog.py:28:0)

// import datetime (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/help/help/command_catalog.py:31:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/help/help/command_catalog.py:32:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/help/help/command_catalog.py:33:0)

// project import `core.help.help` resolved via crate::

pub const KINDS: (&str, &str) = ("slash", "prefix");

pub const PREFIX: &str = "!";

pub fn __data_OTHER_CATEGORY() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ "id": "other", "label": "その他", "description": "まだカテゴリが決まっていないコマンドです。", "guide": () }))
}

pub const PERMISSION_LABELS: &[(&str, &str)] = &[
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

pub const TYPE_LABELS: &[(&str, &str)] = &[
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

pub fn command_key(kind: String, name: String) -> String {
    format!(
        "{}{}",
        if kind.as_str() == "slash" {
            "/"
        } else {
            PREFIX
        },
        name
    )
}

pub fn permission_label(name: String) -> String {
    PERMISSION_LABELS
        .iter()
        .find(|(__k, _)| *__k == name.as_str())
        .map(|(_, __v)| *__v)
        .unwrap_or(name)
        .to_string()
}

// UNIMPLEMENTED: function `_flag_names` has unannotated parameter(s): permissions (core/help/help/command_catalog.py:93:0)

// UNIMPLEMENTED: function `_check_info` has unannotated parameter(s): check (core/help/help/command_catalog.py:99:0)

pub fn _merge_unique(lists: Vec<Value>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for items in lists {
        for item in {
            let __v = (items).clone();
            if __truthy(&__v) {
                __v
            } else {
                vec![]
            }
        } {
            if !out.contains(&item) {
                out.push(item);
            }
        }
    }
    out
}

// UNIMPLEMENTED: function `_slash_root` has unannotated parameter(s): command (core/help/help/command_catalog.py:126:0)

pub fn _clean_description(text: Option<String>) -> String {
    text = {
        let __v = (text).clone();
        if __v.is_some() {
            __v
        } else {
            ""
        }
    }
    .strip();
    if ("…", "...").contains(&text) {
        ""
    } else {
        text
    }
}

// UNIMPLEMENTED: function `_slash_option` has unannotated parameter(s): parameter (core/help/help/command_catalog.py:138:0)

// UNIMPLEMENTED: function `_slash_usage` has unannotated parameter(s): options (core/help/help/command_catalog.py:158:0)

// UNIMPLEMENTED: function `_slash_entry` has unannotated parameter(s): command (core/help/help/command_catalog.py:166:0)

// UNIMPLEMENTED: function `_annotation_type` has unannotated parameter(s): annotation (core/help/help/command_catalog.py:195:0)

// UNIMPLEMENTED: function `_prefix_summary` has unannotated parameter(s): command (core/help/help/command_catalog.py:222:0)

// UNIMPLEMENTED: function `_prefix_entry` has unannotated parameter(s): command (core/help/help/command_catalog.py:230:0)

// UNIMPLEMENTED: function `registered_commands` has unannotated parameter(s): bot (core/help/help/command_catalog.py:266:0)

// UNIMPLEMENTED: function `_apply_meta` has unannotated parameter(s): entry, meta (core/help/help/command_catalog.py:277:0)

// UNIMPLEMENTED: function `build_catalog` has unannotated parameter(s): bot, meta, categories (core/help/help/command_catalog.py:294:0)

pub const CATEGORY_FIELDS: (&str, &str, &str, &str) = ("id", "label", "description", "guide");

pub const COMMAND_FIELDS: (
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

pub const OPTION_FIELDS: (&str, &str, &str, &str) = ("name", "type", "required", "description");

// UNIMPLEMENTED: function `visible_commands` has unannotated parameter(s): catalog (core/help/help/command_catalog.py:329:0)

// UNIMPLEMENTED: function `find_command` has unannotated parameter(s): catalog (core/help/help/command_catalog.py:334:0)

// UNIMPLEMENTED: function `validate_catalog` has unannotated parameter(s): catalog (core/help/help/command_catalog.py:357:0)

fn main() {}
