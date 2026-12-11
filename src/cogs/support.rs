//! サポート系の集約入口（cogs/ 6ファイル化）。
//!
//! このファイルは「目次＋登録表」に徹し、実装はすべて core/support/ 配下にある。
//! 旧入口ファイル（cogs/auth.py など19本）はこのファイルに統合された。
//!
//! 対応表（機能 → 実装モジュール → Cog）:
//!     support本体    core/support/entry.py                        SupportCog
//!     allstats       core/support/allstats/cog.py                 SystemStatsCog
//!     auth           core/support/auth/cog.py                     VerificationCog
//!     clear          core/support/clear/cog.py                    ClearCog
//!     daily_report   core/support/daily_report/cog.py             DailyReportCog
//!     earthquake     core/support/earthquake/cog.py               EarthquakeCog
//!     errorhandler   core/support/errorhandler/cog.py             ErrorHandler
//!     globalchat     core/support/globalchat/cog.py               GlobalChatCog
//!     localization   core/support/localization/cog.py             LocalizationCog
//!     log_viewer     core/support/log_viewer/cog.py               LogViewer
//!     muted          core/support/muted/cog.py                    Muted
//!     ngword         core/support/ngword/cog.py                   NGWord
//!     panel_recovery core/support/panel_recovery/cog.py           PanelRecoveryCog
//!     person_analysis core/support/person_analysis/cog.py         PersonAnalysisCog
//!     server_analytics core/support/server_analytics/cog.py       ServerAnalyticsCog
//!     server_assist  core/support/server_assist/cog.py            ServerAssistCog
//!     server_setup   core/support/server_setup/cog.py             ServerSetup
//!     stat           core/support/stat/cog.py                     SystemInfoCog
//!     status_updater core/support/status_updater/cog.py           StatusUpdater
//!     terminal       core/support/terminal/cog.py                 TerminalCog
//!     ticket         core/support/ticket/cog.py                   TicketCog
//!     usage_stats    core/support/usage_stats/cog.py              UsageStatsCog
//!
//! 互換メモ:
//! - 旧 cogs.support / 旧各入口から import できた名前は、このファイルから
//!   再エクスポートする（テストのパッチ先・他モジュールからの参照を維持）。
//! - RECOVERY_WAIT_SECONDS はこのファイルで定義する。実装
//!   （core/support/panel_recovery/cog.py）は実行時にここから読み直す。
//! - ALLOWED_USER_IDS は terminal のものを代表として再エクスポートする
//!   （log_viewer にも同値の別リストがあるが、そちらは実装モジュール側に残る）。
//! - 並び順の制約: core/support/common.py など実装モジュールの一部は
//!   モジュール読み込み時に `from cogs.support import ...` で定数を引くため、
//!   それらの名前（auth / clear / terminal 由来）は SupportCog 本体
//!   （core/support/entry.py）を取り込む前にここで確定させる。

use std::collections::HashMap;

use std::collections::HashSet;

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

// UNIMPLEMENTED: import `importlib` has no Rust mapping (cogs/support.py:45:0)

// import logging (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (cogs/support.py:48:0)

pub fn __data_FAILED_FEATURES() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

// project import `core.support` resolved via crate::

pub use crate::core::support::guild_settings::get_store;

pub use crate::core::support::auth::cog::sanitize_webhook_name;
pub use crate::core::support::auth::cog::INTRO_CHANNEL_ID;
pub use crate::core::support::auth::cog::PANEL_SETTINGS_ID;
pub use crate::core::support::auth::cog::WEBHOOK_NAME;
// UNIMPLEMENTED: project import `core.support.auth.cog` has unresolved symbol(s): SUCCESS, FAILED, auth_settings, get_intro_webhook, role_failure_reason, QuestionModal, VerifyView, VerificationCog, sync_category_perms (cogs/support.py:63:0)

pub use crate::core::support::clear::cog::MAX_CLEAR;
// UNIMPLEMENTED: project import `core.support.clear.cog` has unresolved symbol(s): ClearCog (cogs/support.py:80:0)

// UNIMPLEMENTED: project import `core.support.terminal.cog` has unresolved symbol(s): ALLOWED_USER_IDS, TARGET_DIR, run_interactive_terminal, TerminalModal, TerminalView, TerminalCog, guild_list_messages (cogs/support.py:83:0)

pub const RECOVERY_WAIT_SECONDS: f64 = 1.5;

// UNIMPLEMENTED: project import `core.support.entry` has unresolved symbol(s): * (cogs/support.py:109:0)

// UNIMPLEMENTED: project import `core.support.daily_report.cog` has unresolved symbol(s): DailyReportCog (cogs/support.py:114:0)

// UNIMPLEMENTED: project import `core.support.earthquake.cog` has unresolved symbol(s): EarthquakeCog (cogs/support.py:119:0)

pub use crate::core::support::errorhandler::cog::_with_usage;
pub use crate::core::support::errorhandler::cog::classify;
pub use crate::core::support::errorhandler::cog::new_error_id;
pub use crate::core::support::errorhandler::cog::unexpected_message;
// UNIMPLEMENTED: project import `core.support.errorhandler.cog` has unresolved symbol(s): permission_label, _permissions_text, prefix_usage, _cog_overrides, prefix_has_local_handler, app_has_local_handler, ErrorHandler (cogs/support.py:124:0)

// UNIMPLEMENTED: project import `core.support.globalchat.cog` has unresolved symbol(s): CROCK, GlobalChatCog (cogs/support.py:141:0)

pub use crate::core::support::localization::cog::install_discord_localization;
pub use crate::core::support::localization::cog::_PATCHED;
// UNIMPLEMENTED: project import `core.support.localization.cog` has unresolved symbol(s): LanguageSelect, LanguageView, LocalizationCog (cogs/support.py:146:0)

// UNIMPLEMENTED: project import `core.support.log_viewer.cog` has unresolved symbol(s): VALID_LEVELS, is_log_allowed, LogViewer (cogs/support.py:158:0)

pub use crate::core::support::muted::cog::NAMESPACE;
// UNIMPLEMENTED: project import `core.support.muted.cog` has unresolved symbol(s): parse_guild, Muted (cogs/support.py:167:0)

pub use crate::core::support::ngword::cog::contains_ng;
pub use crate::core::support::ngword::cog::contains_ng_char;
pub use crate::core::support::ngword::cog::normalize_kana;
pub use crate::core::support::ngword::cog::COLOR;
pub use crate::core::support::ngword::cog::DEFAULT_MINUTES;
pub use crate::core::support::ngword::cog::GAME_SECONDS;
pub use crate::core::support::ngword::cog::MAX_PLAYERS;
pub use crate::core::support::ngword::cog::MIN_PLAYERS;
pub use crate::core::support::ngword::cog::MODES;
pub use crate::core::support::ngword::cog::NG_WORDS;
pub use crate::core::support::ngword::cog::RECRUIT_SECONDS;
pub use crate::core::support::ngword::cog::TIME_CHOICES;
// UNIMPLEMENTED: project import `core.support.ngword.cog` has unresolved symbol(s): NG_CHARS, _SMALL, NGGame, PlayPanel, PlayView, NGWord (cogs/support.py:172:0)

pub use crate::core::support::panel_recovery::cog::CUSTOM_ID_PREFIX;
pub use crate::core::support::panel_recovery::cog::FALLBACK_MESSAGE;
// UNIMPLEMENTED: project import `core.support.panel_recovery.cog` has unresolved symbol(s): KNOWN_ROOTS, build_panel, PanelRecoveryCog (cogs/support.py:197:0)

// UNIMPLEMENTED: project import `core.support.person_analysis.cog` has unresolved symbol(s): PersonAnalysisCog, PersonAnalysisView, message_targets (cogs/support.py:208:0)

// UNIMPLEMENTED: project import `core.support.server_analytics.cog` has unresolved symbol(s): ServerAnalyticsCog, ServerAnalyticsView (cogs/support.py:217:0)

// UNIMPLEMENTED: project import `core.support.server_assist.cog` has unresolved symbol(s): discover_features, has_manage_permission, ServerAssistCog (cogs/support.py:225:0)

pub use crate::core::support::server_setup::cog::build_welcome_view;
pub use crate::core::support::server_setup::cog::EMBED_COLOR;
pub use crate::core::support::server_setup::cog::ONBOARDING_SECTION;
pub use crate::core::support::server_setup::cog::SITE_URL;
pub use crate::core::support::server_setup::cog::SUPPORT_SERVER_URL;
pub use crate::core::support::server_setup::cog::WELCOME_VERSION;
// UNIMPLEMENTED: project import `core.support.server_setup.cog` has unresolved symbol(s): can_post, pick_welcome_channel, can_post_v2, pick_welcome_channel_v2, WELCOME_RESEND_GUARD, welcome_stats, WelcomeView, _missing, check_permissions, format_permission_report, check_onboarding_permissions, has_missing_permissions, format_onboarding_report, ServerSetup (cogs/support.py:234:0)

// UNIMPLEMENTED: project import `core.support.stat.cog` has unresolved symbol(s): SystemInfoCog (cogs/support.py:260:0)

pub use crate::core::support::status_updater::cog::_ensure_log_output;
pub use crate::core::support::status_updater::cog::truncate_text;
pub use crate::core::support::status_updater::cog::STATUS_MODE;
pub use crate::core::support::status_updater::cog::STATUS_SOURCE;
pub use crate::core::support::status_updater::cog::TEXT_TEMPLATE;
pub use crate::core::support::status_updater::cog::UPDATE_MINUTES;
// UNIMPLEMENTED: project import `core.support.status_updater.cog` has unresolved symbol(s): TARGET_GUILD_ID, _ACTIVITY_TYPES, StatusUpdater (cogs/support.py:265:0)

pub use crate::core::support::ticket::cog::MAX_TICKET_TYPES;
pub use crate::core::support::ticket::cog::TICKET_MODE_CHANNEL;
pub use crate::core::support::ticket::cog::TICKET_MODE_THREAD;
pub use crate::core::support::ticket::cog::TICKET_SECTION;
pub use crate::core::support::ticket::cog::TRANSCRIPT_LIMIT;
// UNIMPLEMENTED: project import `core.support.ticket.cog` has unresolved symbol(s): TICKET_DELETE_OPTIONS, TICKET_DELETE_LABELS, _int_list, _normalize_types, parse_ticket_types, format_ticket_types, _normalize_assignments, build_transcript, get_ticket_settings, _ticket_embed, TicketPanelView, TicketRoomView, TicketModeSelect, TicketChannelSelect, TicketCategorySelect, TicketViewerRoleSelect, TicketAdvancedButton, TicketSettingsView, TicketIdsModal, TicketTypesModal, TicketTranscriptChannelSelect, TicketAdvancedSettingsView, TicketAssignView, TicketCog (cogs/support.py:280:0)

pub use crate::core::support::usage_stats::cog::_action_label;
pub use crate::core::support::usage_stats::cog::_started_date;
// UNIMPLEMENTED: project import `core.support.usage_stats.cog` has unresolved symbol(s): UsageStatsCog (cogs/support.py:315:0)

pub const _FEATURE_MODULES: (
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
    (&str, &str),
) = (
    ("allstats", "core.support.allstats.cog"),
    ("auth", "core.support.auth.cog"),
    ("bot_status", "core.support.bot_status.cog"),
    ("clear", "core.support.clear.cog"),
    ("daily_report", "core.support.daily_report.cog"),
    ("earthquake", "core.support.earthquake.cog"),
    ("errorhandler", "core.support.errorhandler.cog"),
    ("globalchat", "core.support.globalchat.cog"),
    ("localization", "core.support.localization.cog"),
    ("log_viewer", "core.support.log_viewer.cog"),
    ("muted", "core.support.muted.cog"),
    ("ngword", "core.support.ngword.cog"),
    ("panel_recovery", "core.support.panel_recovery.cog"),
    ("person_analysis", "core.support.person_analysis.cog"),
    ("server_analytics", "core.support.server_analytics.cog"),
    ("public_ranking", "core.support.public_ranking.cog"),
    ("server_assist", "core.support.server_assist.cog"),
    ("server_setup", "core.support.server_setup.cog"),
    ("stat", "core.support.stat.cog"),
    ("status_updater", "core.support.status_updater.cog"),
    ("support", "core.support.entry"),
    ("terminal", "core.support.terminal.cog"),
    ("ticket", "core.support.ticket.cog"),
    ("usage_stats", "core.support.usage_stats.cog"),
    ("worldbox", "core.support.worldbox.cog"),
);

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (cogs/support.py:356:0)

// UNIMPLEMENTED: return type of `__getattr__` cannot be determined uniquely from its return statements (cogs/support.py:374:0)

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.support"));
    let mut _ALLSTATS_NAMES = std::collections::HashSet::from([
        "FIELD_VALUE_LIMIT".to_string(),
        "_limit_field_value".to_string(),
        "SystemStatsCog".to_string(),
    ])
    .iter()
    .cloned()
    .collect::<std::collections::HashSet<_>>();
}
