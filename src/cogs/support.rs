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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:43:0)

// UNIMPLEMENTED: import importlib (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:45:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:46:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:48:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:59:0)

// UNIMPLEMENTED: import core.support.guild_settings (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:60:0)

// UNIMPLEMENTED: import core.support.auth.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:63:0)

// UNIMPLEMENTED: import core.support.clear.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:80:0)

// UNIMPLEMENTED: import core.support.terminal.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:83:0)

const RECOVERY_WAIT_SECONDS: f64 = 1.5;

// UNIMPLEMENTED: import core.support.entry (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:109:0)

// UNIMPLEMENTED: import core.support.daily_report.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:114:0)

// UNIMPLEMENTED: import core.support.earthquake.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:119:0)

// UNIMPLEMENTED: import core.support.errorhandler.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:124:0)

// UNIMPLEMENTED: import core.support.globalchat.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:141:0)

// UNIMPLEMENTED: import core.support.localization.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:146:0)

// UNIMPLEMENTED: import core.support.log_viewer.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:158:0)

// UNIMPLEMENTED: import core.support.muted.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:167:0)

// UNIMPLEMENTED: import core.support.ngword.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:172:0)

// UNIMPLEMENTED: import core.support.panel_recovery.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:197:0)

// UNIMPLEMENTED: import core.support.person_analysis.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:208:0)

// UNIMPLEMENTED: import core.support.server_analytics.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:217:0)

// UNIMPLEMENTED: import core.support.server_assist.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:225:0)

// UNIMPLEMENTED: import core.support.server_setup.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:234:0)

// UNIMPLEMENTED: import core.support.stat.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:260:0)

// UNIMPLEMENTED: import core.support.status_updater.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:265:0)

// UNIMPLEMENTED: import core.support.ticket.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:280:0)

// UNIMPLEMENTED: import core.support.usage_stats.cog (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:315:0)

const _FEATURE_MODULES: (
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

// UNIMPLEMENTED: function __getattr__: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:374:0)

fn main() {
    let mut logger = logging::getLogger("cogs.support");
    let mut FAILED_FEATURES: HashMap<String, String> = HashMap::new();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/cogs/support.py:356:0)
    let mut _ALLSTATS_NAMES = frozenset(unimplemented!());
}
