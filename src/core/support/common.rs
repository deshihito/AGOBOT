//! サポート機能の共通基盤（定数・設定取得・共通ヘルパー）。
//!
//! 元 cogs/support.py の冒頭部。ログ名は分割前と揃えて cogs.support のままにする。

use std::collections::HashMap;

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
        std::panic::set_hook(Box::new(move |info| {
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
#[derive(Clone, Debug, PartialEq)]
struct __XlateChoice {
    name: String,
    value: serde_json::Value,
}
impl __XlateChoice {
    fn new(name: String, value: serde_json::Value) -> Self {
        Self { name, value }
    }
    fn to_dict(&self) -> serde_json::Value {
        serde_json::json!({ "name": self.name, "value": self.value })
    }
}
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        if lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// from __future__ import annotations (compile-time only)

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// UNIMPLEMENTED: import `html` has no Rust mapping (core/support/common.py:10:0)

// UNIMPLEMENTED: import `inspect` has no Rust mapping (core/support/common.py:11:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import re (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `xml.etree.ElementTree` has no Rust mapping (core/support/common.py:18:0)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `email.utils` has no Rust mapping (core/support/common.py:21:0)

// UNIMPLEMENTED: import `urllib.parse` has no Rust mapping (core/support/common.py:22:0)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/support/common.py:24:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/common.py:25:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/common.py:26:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/support/common.py:27:0)

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): MAX_CLEAR (core/support/common.py:29:0)

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): get_intro_webhook, sanitize_webhook_name, role_failure_reason (core/support/common.py:30:0)

// UNIMPLEMENTED: project import `core.channel_safety` has unresolved symbol(s): channel_display_name (core/support/common.py:31:0)

// project import `core.support` resolved via crate::

// project import `core.general` resolved via crate::

// project import `core.support.usage_stats` resolved via crate::

pub use crate::core::support::panel_v2::as_embed_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2, edit_panel_v2 (core/support/common.py:35:0)

pub use crate::core::support::messages::CALLBACK_ERROR;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.support")))
}

// UNIMPLEMENTED: function `edit_interaction_message` has unannotated parameter(s): interaction (core/support/common.py:41:0)

// UNIMPLEMENTED: function `report_callback_error` has unannotated parameter(s): interaction (core/support/common.py:48:0)

pub const SUPPORT_GENRES: &[(&str, (&str, &str))] = &[
    ("moderation", ("モデレーション", "")),
    ("roles", ("ロール・認証", "")),
    ("logs", ("履歴・ログ", "")),
    ("automation", ("自動化", "")),
    ("notices", ("通知", "")),
    ("boardnotify", ("boardNotify", "")),
    ("sns", ("SNS通知", "")),
    ("analysis", ("分析", "")),
];

pub const SUPPORT_GENRE_ALIASES: &[(&str, &str)] = &[
    ("server", "roles"),
    ("notify", "automation"),
    ("bumprta", "boardnotify"),
    ("sokunuke", "boardnotify"),
    ("rta", "boardnotify"),
    ("language", "automation"),
    ("event", "moderation"),
    ("assist", "automation"),
];

pub fn support_genre_for_action(value: String) -> Option<String> {
    for (genre, items) in SUPPORT_ACTIONS_BY_GENRE.iter() {
        if items
            .into_iter()
            .any(|(_label, item_value)| item_value == value)
        {
            return Some(genre);
        }
    }
    None
}

pub fn _support_actions(values: Vec<String>) -> Vec<(String, String)> {
    values
        .iter()
        .map(|value| _SUPPORT_ACTION_BY_VALUE[*value])
        .collect::<Vec<_>>()
}

pub const THINKING_SECTION: &str = "thinking_reaction";

pub const BINJOU_SECTION: &str = "binjou";

pub const VC_LOG_SECTION: &str = "vc_log";

pub const MESSAGE_LOG_SECTION: &str = "message_log";

pub const MODERATION_LOG_SECTION: &str = "moderation_log";

pub const STICKY_SECTION: &str = "sticky";

pub const AUTH_SECTION: &str = "auth";

pub const ROLE_PANEL_SECTION: &str = "role_panel";

pub const HONEYPOT_SECTION: &str = "honeypot";

pub const AUTO_REACT_SECTION: &str = "auto_react";

pub const COMMENTGACHA_SECTION: &str = "commentgacha";

pub const VOICE_TRIGGER_SETTINGS_SECTION: &str = "voice_trigger";

pub const AUTH_MODE_SIMPLE: &str = "simple";

pub const AUTH_MODE_FORM: &str = "form";

pub const AUTH_MAX_QUESTIONS: i64 = 5;

pub const ROLE_PANEL_MAX_ROLES: i64 = 25;

pub const BINJOU_DEFAULTS: &[(&str, bool)] = &[("thinking", true), ("thumbsup", true)];

pub const AUTH_DEFAULT_QUESTIONS: &[&[(&str, &str)]] = &[&[
    ("label", "あだ名はなんですか？(20文字以内)"),
    ("placeholder", "20文字以内で入力"),
    ("max_length", 20),
    ("style", "short"),
    ("required", true),
]];

// UNIMPLEMENTED: function `_support_int` has unannotated parameter(s): value (core/support/common.py:293:0)

// UNIMPLEMENTED: function `normalize_auth_questions` has unannotated parameter(s): value (core/support/common.py:299:0)

// UNIMPLEMENTED: function `get_auth_settings` has unannotated parameter(s): store (core/support/common.py:336:0)

// UNIMPLEMENTED: function `get_role_panel_settings` has unannotated parameter(s): store (core/support/common.py:367:0)

// UNIMPLEMENTED: function `assignable_role_error` has unannotated parameter(s): guild, role (core/support/common.py:394:0)

// UNIMPLEMENTED: function `can_manage_guild` has unannotated parameter(s): interaction (core/support/common.py:415:0)

// UNIMPLEMENTED: function `can_manage_support_panel` has unannotated parameter(s): interaction (core/support/common.py:424:0)

// UNIMPLEMENTED: function `can_manage_auth_panel` has unannotated parameter(s): interaction (core/support/common.py:430:0)

// UNIMPLEMENTED: function `can_manage_role_panel` has unannotated parameter(s): interaction (core/support/common.py:434:0)

// UNIMPLEMENTED: function `get_sticky_settings` has unannotated parameter(s): store (core/support/common.py:438:0)

// UNIMPLEMENTED: function `self_clip` has unannotated parameter(s): value, limit (core/support/common.py:463:0)

// UNIMPLEMENTED: function `mention_with_id` has unannotated parameter(s): user (core/support/common.py:468:0)

// UNIMPLEMENTED: function `get_vc_log_settings` has unannotated parameter(s): store (core/support/common.py:475:0)

// UNIMPLEMENTED: function `vc_log_embed` has unannotated parameter(s): member, channel (core/support/common.py:490:0)

// UNIMPLEMENTED: function `get_activity_log_settings` has unannotated parameter(s): store (core/support/common.py:507:0)

// UNIMPLEMENTED: function `get_voice_trigger_settings` has unannotated parameter(s): store (core/support/common.py:529:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut SUPPORT_ACTIONS = vec![
            __XlateChoice::new("Muted".to_string(), serde_json::json!("muted")),
            __XlateChoice::new("Muted設定".to_string(), serde_json::json!("muted_settings")),
            __XlateChoice::new(
                "匿名つぶやきパネル".to_string(),
                serde_json::json!("whisper"),
            ),
            __XlateChoice::new("Stickyパネル".to_string(), serde_json::json!("sticky")),
            __XlateChoice::new("メッセージ削除".to_string(), serde_json::json!("clear")),
            __XlateChoice::new(
                "一括ロール付与・剥奪".to_string(),
                serde_json::json!("role_bulk"),
            ),
            __XlateChoice::new("DISBOARD".to_string(), serde_json::json!("bumprta_bump")),
            __XlateChoice::new("ディス速".to_string(), serde_json::json!("bumprta_up")),
            __XlateChoice::new(
                "鯖ちゃんねる".to_string(),
                serde_json::json!("bumprta_vote"),
            ),
            __XlateChoice::new(
                "TakasumiBOT".to_string(),
                serde_json::json!("bumprta_takasumi"),
            ),
            __XlateChoice::new("Dicoall".to_string(), serde_json::json!("bumprta_dicoall")),
            __XlateChoice::new(
                "Discord Cafe".to_string(),
                serde_json::json!("bumprta_dcafe"),
            ),
            __XlateChoice::new(
                "SharkBot".to_string(),
                serde_json::json!("bumprta_sharkbot"),
            ),
            __XlateChoice::new(
                "DiscordServers.io".to_string(),
                serde_json::json!("bumprta_dsio"),
            ),
            __XlateChoice::new("DISCOM".to_string(), serde_json::json!("bumprta_discom")),
            __XlateChoice::new(
                "boardNotify設定（共通）".to_string(),
                serde_json::json!("bumprta_settings"),
            ),
            __XlateChoice::new(
                "絵文字便乗設定（binjou）".to_string(),
                serde_json::json!("binjou"),
            ),
            __XlateChoice::new(
                "カスタム便乗ルール".to_string(),
                serde_json::json!("binjou_custom"),
            ),
            __XlateChoice::new(
                "抽選（giveaway）".to_string(),
                serde_json::json!("giveaway"),
            ),
            __XlateChoice::new("VC入退室履歴".to_string(), serde_json::json!("vc_log")),
            __XlateChoice::new(
                "メッセージ編集履歴".to_string(),
                serde_json::json!("message_log"),
            ),
            __XlateChoice::new(
                "モデレート履歴（TO/KICK/BAN）".to_string(),
                serde_json::json!("moderation_log"),
            ),
            __XlateChoice::new("ハニーポット".to_string(), serde_json::json!("honeypot")),
            __XlateChoice::new("チケットツール".to_string(), serde_json::json!("ticket")),
            __XlateChoice::new(
                "チケット種別".to_string(),
                serde_json::json!("ticket_types"),
            ),
            __XlateChoice::new(
                "チケット記録（トランスクリプト）".to_string(),
                serde_json::json!("ticket_transcript"),
            ),
            __XlateChoice::new(
                "チケット担当アサイン".to_string(),
                serde_json::json!("ticket_assign"),
            ),
            __XlateChoice::new(
                "認証パネル作成".to_string(),
                serde_json::json!("auth_panel"),
            ),
            __XlateChoice::new(
                "認証フォーム質問編集".to_string(),
                serde_json::json!("auth_questions"),
            ),
            __XlateChoice::new(
                "ロールパネル作成".to_string(),
                serde_json::json!("role_panel"),
            ),
            __XlateChoice::new("言語設定".to_string(), serde_json::json!("language")),
            __XlateChoice::new(
                "グローバルチャット".to_string(),
                serde_json::json!("globalchat"),
            ),
            __XlateChoice::new(
                "グローバルチャット モデレーション".to_string(),
                serde_json::json!("globalchat_mod"),
            ),
            __XlateChoice::new(
                "WORLD BOX連携".to_string(),
                serde_json::json!("worldbox_link"),
            ),
            __XlateChoice::new(
                "Auto react設定".to_string(),
                serde_json::json!("auto_react"),
            ),
            __XlateChoice::new(
                "コメントガチャ".to_string(),
                serde_json::json!("commentgacha"),
            ),
            __XlateChoice::new("YouTube通知".to_string(), serde_json::json!("sns_youtube")),
            __XlateChoice::new("X通知".to_string(), serde_json::json!("sns_x")),
            __XlateChoice::new("GitHub通知".to_string(), serde_json::json!("sns_github")),
            __XlateChoice::new("RSS通知".to_string(), serde_json::json!("sns_rss")),
            __XlateChoice::new(
                "YouTubeライブ通知".to_string(),
                serde_json::json!("sns_youtube_live"),
            ),
            __XlateChoice::new("地震情報".to_string(), serde_json::json!("earthquake")),
            __XlateChoice::new("ニュース通知".to_string(), serde_json::json!("news_notify")),
            __XlateChoice::new(
                "Quest通知（Discord Orbs）".to_string(),
                serde_json::json!("quest_notify"),
            ),
            __XlateChoice::new(
                "Quest手動投稿".to_string(),
                serde_json::json!("quest_manual"),
            ),
            __XlateChoice::new(
                "レベルアップ通知（EXP）".to_string(),
                serde_json::json!("levelup_notify"),
            ),
            __XlateChoice::new(
                "レベルアップカードテーマ".to_string(),
                serde_json::json!("levelup_card_theme"),
            ),
            __XlateChoice::new(
                "参加・退出メッセージ".to_string(),
                serde_json::json!("assist_welcome"),
            ),
            __XlateChoice::new(
                "退出メッセージ".to_string(),
                serde_json::json!("assist_goodbye"),
            ),
            __XlateChoice::new(
                "自動ロール".to_string(),
                serde_json::json!("assist_autorole"),
            ),
            __XlateChoice::new(
                "Starboard".to_string(),
                serde_json::json!("assist_starboard"),
            ),
            __XlateChoice::new(
                "レベル報酬".to_string(),
                serde_json::json!("assist_leveling"),
            ),
            __XlateChoice::new("一時VC".to_string(), serde_json::json!("assist_tempvoice")),
            __XlateChoice::new(
                "一時VC操作パネル".to_string(),
                serde_json::json!("tempvoice_panel"),
            ),
            __XlateChoice::new(
                "提案箱".to_string(),
                serde_json::json!("assist_suggestions"),
            ),
            __XlateChoice::new("AutoMod".to_string(), serde_json::json!("assist_automod")),
            __XlateChoice::new("投票".to_string(), serde_json::json!("assist_polls")),
            __XlateChoice::new(
                "サーバーログ".to_string(),
                serde_json::json!("assist_serverlog"),
            ),
            __XlateChoice::new(
                "自動スレッド".to_string(),
                serde_json::json!("assist_autothread"),
            ),
            __XlateChoice::new(
                "サーバースタッツ".to_string(),
                serde_json::json!("assist_stats"),
            ),
            __XlateChoice::new(
                "埋め込みビルダー".to_string(),
                serde_json::json!("assist_embed"),
            ),
            __XlateChoice::new(
                "埋め込みテンプレート管理".to_string(),
                serde_json::json!("assist_embed_templates"),
            ),
            __XlateChoice::new(
                "Webhookビルダー".to_string(),
                serde_json::json!("assist_webhook"),
            ),
            __XlateChoice::new(
                "タイマー告知".to_string(),
                serde_json::json!("assist_timed"),
            ),
            __XlateChoice::new(
                "一回限りリマインダー".to_string(),
                serde_json::json!("assist_reminder"),
            ),
            __XlateChoice::new("警告".to_string(), serde_json::json!("assist_warnings")),
            __XlateChoice::new(
                "警告エスカレーション".to_string(),
                serde_json::json!("assist_warning_escalation"),
            ),
            __XlateChoice::new(
                "招待トラッカー".to_string(),
                serde_json::json!("assist_invites"),
            ),
            __XlateChoice::new(
                "自動リアクション".to_string(),
                serde_json::json!("assist_autoreact"),
            ),
            __XlateChoice::new("イベント".to_string(), serde_json::json!("assist_events")),
            __XlateChoice::new(
                "公式イベント連携".to_string(),
                serde_json::json!("assist_events_link"),
            ),
            __XlateChoice::new(
                "リアクションロール".to_string(),
                serde_json::json!("assist_reactionroles"),
            ),
            __XlateChoice::new(
                "ロール復元".to_string(),
                serde_json::json!("assist_stickyroles"),
            ),
            __XlateChoice::new(
                "カスタム返信".to_string(),
                serde_json::json!("assist_customreplies"),
            ),
            __XlateChoice::new(
                "常駐しりとり".to_string(),
                serde_json::json!("assist_shiritori_resident"),
            ),
            __XlateChoice::new("Luna AI".to_string(), serde_json::json!("assist_luna_ai")),
            __XlateChoice::new(
                "応募フォーム".to_string(),
                serde_json::json!("assist_applications"),
            ),
            __XlateChoice::new(
                "応募審査".to_string(),
                serde_json::json!("assist_application_review"),
            ),
            __XlateChoice::new(
                "音声トリガーのサーバー設定".to_string(),
                serde_json::json!("voice_trigger"),
            ),
            __XlateChoice::new(
                "VC参加時の自動開始".to_string(),
                serde_json::json!("vc_auto_start"),
            ),
            __XlateChoice::new("BOT fixer".to_string(), serde_json::json!("bot_fixer")),
            __XlateChoice::new(
                "他ボット制限（BOT fixer）".to_string(),
                serde_json::json!("bot_fixer_bots"),
            ),
            __XlateChoice::new(
                "コマンドレート制限（BOT fixer）".to_string(),
                serde_json::json!("bot_fixer_rates"),
            ),
            __XlateChoice::new(
                "即抜けRTA設定".to_string(),
                serde_json::json!("sokunuke_settings"),
            ),
            __XlateChoice::new("人物分析".to_string(), serde_json::json!("person_analysis")),
            __XlateChoice::new(
                "サーバー分析".to_string(),
                serde_json::json!("server_analytics"),
            ),
        ];
        let mut _SUPPORT_ACTION_BY_VALUE = SUPPORT_ACTIONS
            .iter()
            .map(|choice| ((*choice).value, ((*choice).name, (*choice).value)))
            .collect::<std::collections::HashMap<_, _>>();
        let mut SUPPORT_ACTIONS_BY_GENRE = HashMap::from([
            (
                "moderation".to_string(),
                _support_actions(vec![
                    "muted".to_string(),
                    "muted_settings".to_string(),
                    "whisper".to_string(),
                    "sticky".to_string(),
                    "clear".to_string(),
                    "honeypot".to_string(),
                    "ticket".to_string(),
                    "ticket_types".to_string(),
                    "ticket_transcript".to_string(),
                    "ticket_assign".to_string(),
                    "giveaway".to_string(),
                    "bot_fixer".to_string(),
                    "bot_fixer_bots".to_string(),
                    "bot_fixer_rates".to_string(),
                    "assist_automod".to_string(),
                    "assist_warnings".to_string(),
                    "assist_applications".to_string(),
                ]),
            ),
            (
                "roles".to_string(),
                _support_actions(vec![
                    "role_bulk".to_string(),
                    "auth_panel".to_string(),
                    "auth_questions".to_string(),
                    "role_panel".to_string(),
                    "assist_autorole".to_string(),
                    "assist_leveling".to_string(),
                    "assist_reactionroles".to_string(),
                    "assist_stickyroles".to_string(),
                ]),
            ),
            (
                "logs".to_string(),
                _support_actions(vec![
                    "vc_log".to_string(),
                    "message_log".to_string(),
                    "moderation_log".to_string(),
                    "assist_serverlog".to_string(),
                    "assist_invites".to_string(),
                ]),
            ),
            (
                "automation".to_string(),
                _support_actions(vec![
                    "assist_welcome".to_string(),
                    "assist_goodbye".to_string(),
                    "assist_starboard".to_string(),
                    "assist_tempvoice".to_string(),
                    "tempvoice_panel".to_string(),
                    "assist_suggestions".to_string(),
                    "assist_polls".to_string(),
                    "assist_autothread".to_string(),
                    "assist_stats".to_string(),
                    "assist_embed".to_string(),
                    "assist_embed_templates".to_string(),
                    "assist_webhook".to_string(),
                    "assist_timed".to_string(),
                    "assist_reminder".to_string(),
                    "assist_autoreact".to_string(),
                    "commentgacha".to_string(),
                    "assist_events".to_string(),
                    "assist_events_link".to_string(),
                    "assist_customreplies".to_string(),
                    "assist_shiritori_resident".to_string(),
                    "assist_luna_ai".to_string(),
                    "assist_warning_escalation".to_string(),
                    "assist_application_review".to_string(),
                ]),
            ),
            (
                "notices".to_string(),
                _support_actions(vec![
                    "binjou".to_string(),
                    "binjou_custom".to_string(),
                    "auto_react".to_string(),
                    "levelup_notify".to_string(),
                    "levelup_card_theme".to_string(),
                    "voice_trigger".to_string(),
                    "quest_notify".to_string(),
                    "quest_manual".to_string(),
                    "earthquake".to_string(),
                    "news_notify".to_string(),
                    "language".to_string(),
                    "globalchat".to_string(),
                    "globalchat_mod".to_string(),
                    "worldbox_link".to_string(),
                    "vc_auto_start".to_string(),
                ]),
            ),
            (
                "boardnotify".to_string(),
                _support_actions(vec![
                    "bumprta_bump".to_string(),
                    "bumprta_up".to_string(),
                    "bumprta_vote".to_string(),
                    "bumprta_takasumi".to_string(),
                    "bumprta_dicoall".to_string(),
                    "bumprta_dcafe".to_string(),
                    "bumprta_sharkbot".to_string(),
                    "bumprta_dsio".to_string(),
                    "bumprta_discom".to_string(),
                    "bumprta_settings".to_string(),
                    "sokunuke_settings".to_string(),
                ]),
            ),
            (
                "sns".to_string(),
                _support_actions(vec![
                    "sns_youtube".to_string(),
                    "sns_x".to_string(),
                    "sns_github".to_string(),
                    "sns_rss".to_string(),
                    "sns_youtube_live".to_string(),
                ]),
            ),
            (
                "analysis".to_string(),
                _support_actions(vec![
                    "person_analysis".to_string(),
                    "server_analytics".to_string(),
                ]),
            ),
        ]);
        let mut THINKING_EMOJI = discord.PartialEmoji();
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
