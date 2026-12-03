//! /support の入口ディスパッチに関する対応表と権限判定の純粋ロジック。
//! 元: core/support/entry.py（SupportCog の ASSIST_PRESET_ACTIONS /
//! BUMPRTA_SERVICE_ACTIONS / SNS_PLATFORM_ACTIONS /
//! SUPPORT_REQUIRED_PERMISSIONS / has_support_permission /
//! check_support_permission / show_bumprta_service の予定計算）
//!
//! 対象外: コマンド/インタラクションの Discord 配線そのもの（dispatch の
//! 各分岐の実行、パネル表示、利用履歴の記録）。

// ---------------------------------------------------------------------
// 機能数再編の対応表
// ---------------------------------------------------------------------

/// assist_ preset 入口 -> (元機能キー, preset 名, 案内文)。
pub const ASSIST_PRESET_ACTIONS: [(&str, &str, &str, &str); 6] = [
    (
        "assist_reminder",
        "timed",
        "reminders",
        "一回限りリマインダーは、下の「リマインダーを追加」から登録できます。",
    ),
    (
        "assist_goodbye",
        "welcome",
        "goodbye",
        "退出メッセージの設定です（送信先・文面・オン/オフ）。参加側は「参加・退出メッセージ」から変更できます。",
    ),
    (
        "assist_embed_templates",
        "embed",
        "templates",
        "埋め込みテンプレートの管理です（保存・読み込み・削除）。",
    ),
    (
        "assist_warning_escalation",
        "warnings",
        "escalation",
        "警告エスカレーション（警告が一定件数たまったときの自動処分）の設定です。",
    ),
    (
        "assist_application_review",
        "applications",
        "review",
        "応募審査まわりの設定です（レビュー先チャンネルなど）。審査自体は、レビュー先に届いた応募メッセージのボタンから行います。",
    ),
    (
        "assist_events_link",
        "events",
        "scheduled",
        "公式イベント連携（Discordのスケジュールイベントへの同期）の設定です。",
    ),
];

/// (元機能キー, preset 名, 案内文) を返す。
pub fn assist_preset(selected: &str) -> Option<(&'static str, &'static str, &'static str)> {
    ASSIST_PRESET_ACTIONS
        .iter()
        .find(|(value, ..)| *value == selected)
        .map(|(_, key, preset, notice)| (*key, *preset, *notice))
}

/// boardNotify サービス別入口 -> (BumpRta の event_type, 表示名)。
pub const BUMPRTA_SERVICE_ACTIONS: [(&str, &str, &str); 9] = [
    ("bumprta_bump", "bump", "DISBOARD"),
    ("bumprta_up", "up", "ディス速"),
    ("bumprta_vote", "vote", "鯖ちゃんねる"),
    ("bumprta_takasumi", "takasumi", "TakasumiBOT"),
    ("bumprta_dicoall", "dicoall", "Dicoall"),
    ("bumprta_dcafe", "dcafe", "Discord Cafe"),
    ("bumprta_sharkbot", "sharkbot", "SharkBot"),
    ("bumprta_dsio", "dsio", "DiscordServers.io"),
    ("bumprta_discom", "discom", "DISCOM"),
];

/// (event_type, 表示名) を返す。
pub fn bumprta_service(selected: &str) -> Option<(&'static str, &'static str)> {
    BUMPRTA_SERVICE_ACTIONS
        .iter()
        .find(|(value, ..)| *value == selected)
        .map(|(_, event_type, label)| (*event_type, *label))
}

/// SNS プラットフォーム別入口 -> SnsNotifyPanel の platform preset。
pub const SNS_PLATFORM_ACTIONS: [(&str, &str); 4] = [
    ("sns_youtube", "youtube"),
    ("sns_x", "x"),
    ("sns_github", "github"),
    ("sns_rss", "rss"),
];

pub fn sns_platform(selected: &str) -> Option<&'static str> {
    SNS_PLATFORM_ACTIONS
        .iter()
        .find(|(value, _)| *value == selected)
        .map(|(_, platform)| *platform)
}

// ---------------------------------------------------------------------
// 権限判定
// ---------------------------------------------------------------------

/// SUPPORT_REQUIRED_PERMISSIONS。None は「権限要件なし」の明示。
pub const SUPPORT_REQUIRED_PERMISSIONS: [(&str, Option<&str>); 68] = [
    ("muted", Some("manage_roles")),
    ("muted_settings", Some("manage_roles")),
    ("whisper", Some("manage_channels")),
    ("sticky", Some("manage_guild")),
    ("clear", Some("manage_messages")),
    ("role_bulk", Some("manage_roles")),
    ("binjou", Some("manage_guild")),
    ("binjou_custom", Some("manage_guild")),
    ("auto_react", Some("manage_guild")),
    ("giveaway", Some("manage_guild")),
    ("vc_log", Some("manage_guild")),
    ("message_log", Some("manage_guild")),
    ("moderation_log", Some("manage_guild")),
    ("honeypot", Some("manage_guild")),
    ("ticket", Some("manage_guild")),
    ("ticket_types", Some("manage_guild")),
    ("ticket_transcript", Some("manage_guild")),
    ("ticket_assign", Some("manage_guild")),
    ("auth_panel", Some("administrator")),
    ("auth_questions", Some("administrator")),
    ("role_panel", Some("administrator")),
    ("language", Some("manage_guild")),
    ("sns_notify", Some("administrator")),
    ("sns_youtube", Some("administrator")),
    ("sns_x", Some("administrator")),
    ("sns_github", Some("administrator")),
    ("sns_rss", Some("administrator")),
    ("sns_youtube_live", Some("administrator")),
    ("earthquake", Some("administrator")),
    ("quest_notify", Some("administrator")),
    ("quest_manual", Some("administrator")),
    ("levelup_notify", Some("manage_guild")),
    ("levelup_card_theme", Some("manage_guild")),
    ("vc_auto_start", Some("manage_guild")),
    ("news_notify", Some("manage_guild")),
    ("commentgacha", Some("manage_guild")),
    ("bot_fixer", Some("manage_guild")),
    ("bot_fixer_bots", Some("manage_guild")),
    ("bot_fixer_rates", Some("manage_guild")),
    ("globalchat", Some("manage_guild")),
    ("globalchat_mod", Some("manage_guild")),
    ("worldbox_link", Some("manage_guild")),
    ("tempvoice_panel", Some("manage_guild")),
    ("bumprta_bump", Some("manage_guild")),
    ("bumprta_up", Some("manage_guild")),
    ("bumprta_vote", Some("manage_guild")),
    ("bumprta_takasumi", Some("manage_guild")),
    ("bumprta_dicoall", Some("manage_guild")),
    ("bumprta_dcafe", Some("manage_guild")),
    ("bumprta_sharkbot", Some("manage_guild")),
    ("bumprta_dsio", Some("manage_guild")),
    ("bumprta_discom", Some("manage_guild")),
    ("bumprta_settings", Some("manage_guild")),
    ("assist_reminder", Some("manage_guild")),
    ("assist_goodbye", Some("manage_guild")),
    ("assist_embed_templates", Some("manage_guild")),
    ("assist_warning_escalation", Some("manage_guild")),
    ("assist_application_review", Some("manage_guild")),
    ("assist_events_link", Some("manage_guild")),
    ("server_assist", Some("manage_guild")),
    ("sokunuke_settings", Some("manage_guild")),
    ("sokunuke_status", Some("manage_guild")),
    ("sokunuke_on", Some("manage_guild")),
    ("sokunuke_off", Some("manage_guild")),
    ("sokunuke_vc_on", Some("manage_guild")),
    ("sokunuke_vc_off", Some("manage_guild")),
    ("person_analysis", None),
    ("server_analytics", None),
];

/// selected に対して必要な権限（不要なら None）。
/// 表に無い assist_ 始まりは manage_guild（汎用 assist_ 分岐と同じ水準）。
pub fn required_permission(selected: &str) -> Option<&'static str> {
    for (value, permission) in SUPPORT_REQUIRED_PERMISSIONS {
        if value == selected {
            return permission;
        }
    }
    if selected.starts_with("assist_") {
        return Some("manage_guild");
    }
    None
}

/// has_support_permission が見る権限フラグ一式。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SupportPermissions {
    pub administrator: bool,
    pub manage_guild: bool,
    pub manage_roles: bool,
    pub manage_channels: bool,
    pub manage_messages: bool,
}

impl SupportPermissions {
    pub fn get(&self, name: &str) -> bool {
        match name {
            "administrator" => self.administrator,
            "manage_guild" => self.manage_guild,
            "manage_roles" => self.manage_roles,
            "manage_channels" => self.manage_channels,
            "manage_messages" => self.manage_messages,
            _ => false,
        }
    }
}

/// 管理者、または指定権限を持っていれば true。
pub fn has_support_permission(permissions: &SupportPermissions, permission: &str) -> bool {
    permissions.administrator || permissions.get(permission)
}

/// check_support_permission の権限名ラベル。
pub fn permission_label(name: &str) -> &str {
    match name {
        "manage_guild" => "サーバーの管理",
        "manage_roles" => "ロールの管理",
        "manage_channels" => "チャンネルの管理",
        "manage_messages" => "メッセージの管理",
        "administrator" => "管理者",
        _ => name,
    }
}

/// 権限不足なら表示するメッセージを返す（足りていれば None）。
pub fn permission_denied_message(
    selected: &str,
    permissions: &SupportPermissions,
) -> Option<String> {
    let permission = required_permission(selected)?;
    if has_support_permission(permissions, permission) {
        return None;
    }
    Some(format!(
        "この機能を使うには「{}」権限が必要です。",
        permission_label(permission)
    ))
}

// ---------------------------------------------------------------------
// boardNotify の次回予定（show_bumprta_service の純粋部）
// ---------------------------------------------------------------------

/// リマインダー1件分（guild_id, kind, due_ts）。
#[derive(Debug, Clone, PartialEq)]
pub struct ReminderInfo {
    pub guild_id: i64,
    pub kind: String,
    pub due_ts: f64,
}

/// そのサービスの最も早い次回通知予定の表示文。
pub fn bumprta_next_text(reminders: &[ReminderInfo], guild_id: i64, event_type: &str) -> String {
    let mut best: Option<f64> = None;
    for reminder in reminders {
        if reminder.guild_id == guild_id && reminder.kind == event_type {
            best = Some(match best {
                None => reminder.due_ts,
                Some(current) => current.min(reminder.due_ts),
            });
        }
    }
    match best {
        None => "予定なし（次にコマンドが成功すると予約されます）".to_string(),
        Some(due) => {
            let due = due as i64; // Python の int() は0方向への切り捨て
            format!("<t:{due}:F>（<t:{due}:R>）")
        }
    }
}

// ---------------------------------------------------------------------
// テスト
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_tables() {
        assert_eq!(
            assist_preset("assist_goodbye"),
            Some((
                "welcome",
                "goodbye",
                "退出メッセージの設定です（送信先・文面・オン/オフ）。参加側は「参加・退出メッセージ」から変更できます。"
            ))
        );
        assert_eq!(assist_preset("assist_unknown"), None);
        assert_eq!(bumprta_service("bumprta_up"), Some(("up", "ディス速")));
        assert_eq!(bumprta_service("bumprta_settings"), None);
        assert_eq!(sns_platform("sns_x"), Some("x"));
        assert_eq!(sns_platform("sns_youtube_live"), None);
    }

    #[test]
    fn permission_resolution() {
        assert_eq!(required_permission("muted"), Some("manage_roles"));
        assert_eq!(required_permission("auth_panel"), Some("administrator"));
        assert_eq!(required_permission("person_analysis"), None);
        assert_eq!(required_permission("server_analytics"), None);
        assert_eq!(
            required_permission("assist_new_feature"),
            Some("manage_guild")
        );
        assert_eq!(required_permission("unknown_feature"), None);

        let none = SupportPermissions::default();
        assert_eq!(
            permission_denied_message("ticket", &none).as_deref(),
            Some("この機能を使うには「サーバーの管理」権限が必要です。")
        );
        assert_eq!(
            permission_denied_message("muted", &none).as_deref(),
            Some("この機能を使うには「ロールの管理」権限が必要です。")
        );
        assert_eq!(permission_denied_message("person_analysis", &none), None);
        let admin = SupportPermissions {
            administrator: true,
            ..Default::default()
        };
        assert_eq!(permission_denied_message("auth_panel", &admin), None);
        let manager = SupportPermissions {
            manage_guild: true,
            ..Default::default()
        };
        assert_eq!(permission_denied_message("ticket", &manager), None);
        assert!(permission_denied_message("auth_panel", &manager).is_some());
    }

    #[test]
    fn next_text_cases() {
        let reminders = [
            ReminderInfo {
                guild_id: 1,
                kind: "bump".into(),
                due_ts: 1768000000.9,
            },
            ReminderInfo {
                guild_id: 1,
                kind: "bump".into(),
                due_ts: 1767000000.2,
            },
            ReminderInfo {
                guild_id: 2,
                kind: "bump".into(),
                due_ts: 1766000000.0,
            },
            ReminderInfo {
                guild_id: 1,
                kind: "up".into(),
                due_ts: 1765000000.0,
            },
        ];
        assert_eq!(
            bumprta_next_text(&reminders, 1, "bump"),
            "<t:1767000000:F>（<t:1767000000:R>）"
        );
        assert_eq!(
            bumprta_next_text(&reminders, 1, "vote"),
            "予定なし（次にコマンドが成功すると予約されます）"
        );
        assert_eq!(
            bumprta_next_text(&reminders, 3, "bump"),
            "予定なし（次にコマンドが成功すると予約されます）"
        );
    }
}
