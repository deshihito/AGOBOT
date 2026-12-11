//! サポート機能の共通基盤（定数・設定取得・共通ヘルパー）。
//!
//! 元 cogs/support.py の冒頭部。ログ名は分割前と揃えて cogs.support のままにする。

use std::collections::HashMap;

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

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_embed_v2, as_panel_v2, edit_panel_v2 (core/support/common.py:35:0)

pub use crate::core::support::messages::CALLBACK_ERROR;

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/common.py:41:0)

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

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/common.py:204:0)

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
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.support"));
    let mut SUPPORT_ACTIONS = vec![
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
        app_commands.Choice(),
    ];
    let mut _SUPPORT_ACTION_BY_VALUE = SUPPORT_ACTIONS
        .into_iter()
        .map(|choice| (choice.value, (choice.name, choice.value)))
        .collect::<std::collections::HashMap<_, _>>();
    let mut SUPPORT_ACTIONS_BY_GENRE = HashMap::from([
        (
            "moderation".to_string(),
            _support_actions(
                "muted",
                "muted_settings",
                "whisper",
                "sticky",
                "clear",
                "honeypot",
                "ticket",
                "ticket_types",
                "ticket_transcript",
                "ticket_assign",
                "giveaway",
                "bot_fixer",
                "bot_fixer_bots",
                "bot_fixer_rates",
                "assist_automod",
                "assist_warnings",
                "assist_applications",
            ),
        ),
        (
            "roles".to_string(),
            _support_actions(
                "role_bulk",
                "auth_panel",
                "auth_questions",
                "role_panel",
                "assist_autorole",
                "assist_leveling",
                "assist_reactionroles",
                "assist_stickyroles",
            ),
        ),
        (
            "logs".to_string(),
            _support_actions(
                "vc_log",
                "message_log",
                "moderation_log",
                "assist_serverlog",
                "assist_invites",
            ),
        ),
        (
            "automation".to_string(),
            _support_actions(
                "assist_welcome",
                "assist_goodbye",
                "assist_starboard",
                "assist_tempvoice",
                "tempvoice_panel",
                "assist_suggestions",
                "assist_polls",
                "assist_autothread",
                "assist_stats",
                "assist_embed",
                "assist_embed_templates",
                "assist_webhook",
                "assist_timed",
                "assist_reminder",
                "assist_autoreact",
                "commentgacha",
                "assist_events",
                "assist_events_link",
                "assist_customreplies",
                "assist_shiritori_resident",
                "assist_luna_ai",
                "assist_warning_escalation",
                "assist_application_review",
            ),
        ),
        (
            "notices".to_string(),
            _support_actions(
                "binjou",
                "binjou_custom",
                "auto_react",
                "levelup_notify",
                "levelup_card_theme",
                "voice_trigger",
                "quest_notify",
                "quest_manual",
                "earthquake",
                "news_notify",
                "language",
                "globalchat",
                "globalchat_mod",
                "worldbox_link",
                "vc_auto_start",
            ),
        ),
        (
            "boardnotify".to_string(),
            _support_actions(
                "bumprta_bump",
                "bumprta_up",
                "bumprta_vote",
                "bumprta_takasumi",
                "bumprta_dicoall",
                "bumprta_dcafe",
                "bumprta_sharkbot",
                "bumprta_dsio",
                "bumprta_discom",
                "bumprta_settings",
                "sokunuke_settings",
            ),
        ),
        (
            "sns".to_string(),
            _support_actions(
                "sns_youtube",
                "sns_x",
                "sns_github",
                "sns_rss",
                "sns_youtube_live",
            ),
        ),
        (
            "analysis".to_string(),
            _support_actions("person_analysis", "server_analytics"),
        ),
    ]);
    let mut THINKING_EMOJI = discord.PartialEmoji();
}
