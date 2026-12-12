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
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(std::boxed::Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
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
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&("other")).unwrap(),
                ),
                (
                    ("label").to_string(),
                    serde_json::to_value(&("その他")).unwrap(),
                ),
                (
                    ("description").to_string(),
                    serde_json::to_value(&("まだカテゴリが決まっていないコマンドです。")).unwrap(),
                ),
                (("guide").to_string(), serde_json::to_value(&(())).unwrap()),
            ]
            .into_iter()
            .collect(),
        )
    })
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
    let mut out: Vec<String> = Vec::<String>::new();
    for items in lists {
        for item in {
            let __v = ({
                let __v = (items).clone();
                if __truthy(&(__v)) {
                    __v
                } else {
                    serde_json::to_value(&(vec![])).unwrap()
                }
            });
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        } {
            if !out.contains(&(__str_of(&(item)))) {
                out.push(__str_of(&(item.clone())));
            }
        }
    }
    out
}

pub fn _slash_root(command: Command) -> Command {
    let mut root = command;
    while getattr(root, "parent", ()).is_some() {
        root = root.parent;
    }
    root
}

pub fn _clean_description(mut text: Option<String>) -> String {
    text = Some(
        {
            let __v = (text).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                "".to_string()
            }
        }
        .trim()
        .to_string(),
    );
    if ("…".to_string(), "...".to_string()).contains(&text.clone().unwrap()) {
        "".to_string()
    } else {
        text.clone().unwrap()
    }
}

// UNIMPLEMENTED: function `_slash_option` has unannotated parameter(s): parameter (core/help/help/command_catalog.py:138:0)

pub fn _slash_usage(name: String, options: Vec<Value>) -> String {
    let mut parts = vec![format!("/{}", name)];
    for option in options {
        let mut label = format!(
            "{}:<{}>",
            __str_of(
                &(option)
                    .get("name")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                    .clone()
            ),
            TYPE_LABELS
                .iter()
                .find(|(__k, _)| *__k
                    == (option)
                        .get("type")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "type")))
                        .clone())
                .map(|(_, __v)| *__v)
                .unwrap_or(
                    (option)
                        .get("type")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "type")))
                        .clone()
                )
        );
        parts.push(
            if __truthy(
                &((option)
                    .get("required")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "required")))
                    .clone()),
            ) {
                label
            } else {
                format!("[{}]", label)
            },
        );
    }
    parts.join(" ")
}

// UNIMPLEMENTED: function _slash_entry: return type annotation has no Rust equivalent in v1 (core/help/help/command_catalog.py:166:0)

// UNIMPLEMENTED: function `_annotation_type` has unannotated parameter(s): annotation (core/help/help/command_catalog.py:195:0)

pub fn _prefix_summary(command: Command) -> String {
    for text in (command.brief, command.short_doc, command.description) {
        text = text || !("").is_empty().strip();
        if text {
            return text.splitlines()[0 as usize];
        }
    }
    "".to_string()
}

// UNIMPLEMENTED: function _prefix_entry: return type annotation has no Rust equivalent in v1 (core/help/help/command_catalog.py:230:0)

// UNIMPLEMENTED: function registered_commands: return type annotation has no Rust equivalent in v1 (core/help/help/command_catalog.py:266:0)

// UNIMPLEMENTED: function `_apply_meta` has unannotated parameter(s): entry, meta (core/help/help/command_catalog.py:277:0)

// UNIMPLEMENTED: function build_catalog: return type annotation has no Rust equivalent in v1 (core/help/help/command_catalog.py:294:0)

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
