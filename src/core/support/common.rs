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
}
