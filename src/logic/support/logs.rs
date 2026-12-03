//! 活動ログ / モデレーションログ / VCログの設定画面と判定の純粋ロジック。
//! 元: core/support/logs.py（設定取得は core/support/common.py 側 = common.rs）
//!
//! 対象外: ログの実送信、監査ログの取得、View の配線。ここでは設定画面の
//! 説明文組み立て、トグルボタンのラベル、送信可否の判定、タイムアウト
//! ログのタイトル/詳細、監査ログの鮮度判定を移植する。

use super::common::{ActivityLogSettings, MODERATION_LOG_SECTION};

/// ログ設定画面の Embed 色。
pub const SETTINGS_COLOR: u32 = 0x3498DB;

/// 設定画面 Embed の表示データ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSettingsEmbed {
    pub title: String,
    pub description: String,
    pub color: u32,
}

/// ActivityLogSettingsView.embed の組み立て。
pub fn log_settings_embed(
    section: &str,
    title: &str,
    log_description: &str,
    settings: &ActivityLogSettings,
    notice: Option<&str>,
) -> LogSettingsEmbed {
    let channel_label = match settings.channel_id {
        Some(id) => format!("<#{id}>"),
        None => "未設定".to_string(),
    };
    let mut description = format!(
        "状態: **{}**\n送信先: {}",
        if settings.enabled { "オン" } else { "オフ" },
        channel_label
    );
    if let Some(notice) = notice {
        description = format!("{notice}\n\n{description}");
    }
    description.push_str(&format!("\n\n{log_description}"));
    if section == MODERATION_LOG_SECTION {
        let on_off = |flag: Option<bool>| {
            if flag == Some(true) {
                "オン"
            } else {
                "オフ"
            }
        };
        description.push_str(&format!(
            "\n\n個別設定: TO {} / KICK {} / BAN {}",
            on_off(settings.timeout_enabled),
            on_off(settings.kick_enabled),
            on_off(settings.ban_enabled)
        ));
    }
    LogSettingsEmbed {
        title: title.to_string(),
        description,
        color: SETTINGS_COLOR,
    }
}

/// モデレーション個別トグルのボタンラベル。
pub fn moderation_toggle_label(action_label: &str, currently_enabled: bool) -> String {
    let next = if currently_enabled {
        "オフにする"
    } else {
        "オンにする"
    };
    format!("{action_label}履歴を{next}")
}

/// 履歴をオンにするときの事前検証（送信先が無ければエラー文を返す）。
pub fn enable_guard(settings: &ActivityLogSettings, enabled: bool) -> Option<&'static str> {
    if enabled && settings.channel_id.is_none() {
        return Some("先に履歴を送るテキストチャンネルを選択してください。");
    }
    None
}

/// モデレーション種別が記録対象か（全体オン＋個別オン）。
pub fn moderation_action_enabled(settings: &ActivityLogSettings, action: &str) -> bool {
    if !settings.enabled {
        return false;
    }
    let flag = match action {
        "timeout" => settings.timeout_enabled,
        "kick" => settings.kick_enabled,
        "ban" => settings.ban_enabled,
        _ => None,
    };
    flag == Some(true)
}

/// 個別設定の切替後の値と通知文（toggle_action）。
pub fn toggle_action_result(action: &str, currently_enabled: bool) -> (bool, String) {
    let enabled = !currently_enabled;
    (
        enabled,
        format!(
            "{}履歴を{}にしました。",
            action.to_uppercase(),
            if enabled { "オン" } else { "オフ" }
        ),
    )
}

/// オン/オフ切替後の通知文（set_enabled）。
pub fn set_enabled_notice(enabled: bool) -> String {
    format!(
        "履歴を{}にしました。",
        if enabled { "オン" } else { "オフ" }
    )
}

/// 監査ログの対象エントリとして新しいか（-5 秒〜60 秒）。
pub fn is_recent_audit_entry(age_seconds: f64) -> bool {
    (-5.0..=60.0).contains(&age_seconds)
}

/// タイムアウトのログのタイトルと詳細（on_member_update の分岐）。
/// until_ts は期限の UNIX 秒（解除時は None）。
pub fn timeout_log_title_detail(until_ts: Option<i64>) -> (String, String) {
    match until_ts {
        Some(ts) => (
            "タイムアウト（TO）".to_string(),
            format!("タイムアウト期限: <t:{ts}:f>"),
        ),
        None => (
            "タイムアウト解除（TO）".to_string(),
            "タイムアウト解除".to_string(),
        ),
    }
}

/// メッセージ編集ログ Embed のフィールド値（message_edit_embed の組み立て）。
pub fn message_edit_fields(
    author_mention: &str,
    author_id: u64,
    channel_mention: &str,
    channel_id: u64,
    before_content: Option<&str>,
    after_content: Option<&str>,
    jump_url: &str,
) -> Vec<(String, String)> {
    use super::common::self_clip;
    vec![
        (
            "ユーザー".to_string(),
            format!("{author_mention} (`{author_id}`)"),
        ),
        (
            "チャンネル".to_string(),
            format!("{channel_mention} (`{channel_id}`)"),
        ),
        ("編集前".to_string(), self_clip(before_content, 1024)),
        ("編集後".to_string(), self_clip(after_content, 1024)),
        (
            "メッセージ".to_string(),
            format!("[元のメッセージへ]({jump_url})"),
        ),
    ]
}

/// モデレーションログ Embed のフィールド値（moderation_embed の組み立て）。
pub fn moderation_fields(
    executor_display: &str,
    target_display: &str,
    detail: &str,
    reason: Option<&str>,
) -> Vec<(String, String)> {
    use super::common::self_clip;
    vec![
        ("対処したユーザー".to_string(), executor_display.to_string()),
        ("適用されたユーザー".to_string(), target_display.to_string()),
        ("対処詳細".to_string(), self_clip(Some(detail), 1024)),
        (
            "理由".to_string(),
            // Python の `reason or "理由なし"`（空文字も理由なしに倒す）
            self_clip(
                Some(match reason {
                    Some(r) if !r.is_empty() => r,
                    _ => "理由なし",
                }),
                1024,
            ),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(enabled: bool, channel_id: Option<i64>) -> ActivityLogSettings {
        ActivityLogSettings {
            enabled,
            channel_id,
            timeout_enabled: None,
            kick_enabled: None,
            ban_enabled: None,
        }
    }

    #[test]
    fn log_settings_embed_matches_python() {
        let embed = log_settings_embed(
            "message_log",
            "メッセージ編集履歴の設定",
            "編集を記録します。",
            &settings(true, Some(555)),
            None,
        );
        assert_eq!(embed.title, "メッセージ編集履歴の設定");
        assert_eq!(
            embed.description,
            "状態: **オン**\n送信先: <#555>\n\n編集を記録します。"
        );
        assert_eq!(embed.color, 0x3498DB);

        let embed = log_settings_embed(
            "message_log",
            "メッセージ編集履歴の設定",
            "編集を記録します。",
            &settings(true, Some(555)),
            Some("更新しました。"),
        );
        assert_eq!(
            embed.description,
            "更新しました。\n\n状態: **オン**\n送信先: <#555>\n\n編集を記録します。"
        );

        let mut moderation = settings(false, None);
        moderation.timeout_enabled = Some(true);
        moderation.kick_enabled = Some(false);
        moderation.ban_enabled = Some(true);
        let embed = log_settings_embed(
            MODERATION_LOG_SECTION,
            "モデレート履歴の設定",
            "対処を記録します。",
            &moderation,
            None,
        );
        assert_eq!(
            embed.description,
            "状態: **オフ**\n送信先: 未設定\n\n対処を記録します。\n\n個別設定: TO オン / KICK オフ / BAN オン"
        );
    }

    #[test]
    fn toggle_and_guard_match_python() {
        assert_eq!(moderation_toggle_label("TO", true), "TO履歴をオフにする");
        assert_eq!(moderation_toggle_label("BAN", false), "BAN履歴をオンにする");
        assert_eq!(
            enable_guard(&settings(false, None), true),
            Some("先に履歴を送るテキストチャンネルを選択してください。")
        );
        assert_eq!(enable_guard(&settings(false, Some(1)), true), None);
        assert_eq!(enable_guard(&settings(false, None), false), None);
        assert_eq!(
            toggle_action_result("timeout", false),
            (true, "TIMEOUT履歴をオンにしました。".to_string())
        );
        assert_eq!(
            toggle_action_result("kick", true),
            (false, "KICK履歴をオフにしました。".to_string())
        );
        assert_eq!(set_enabled_notice(true), "履歴をオンにしました。");
        assert_eq!(set_enabled_notice(false), "履歴をオフにしました。");
    }

    #[test]
    fn moderation_action_enabled_matches_python() {
        let mut s = settings(true, Some(1));
        s.timeout_enabled = Some(true);
        s.kick_enabled = Some(false);
        assert!(moderation_action_enabled(&s, "timeout"));
        assert!(!moderation_action_enabled(&s, "kick"));
        assert!(!moderation_action_enabled(&s, "ban"));
        s.enabled = false;
        assert!(!moderation_action_enabled(&s, "timeout"));
    }

    #[test]
    fn audit_freshness_and_timeout_detail_match_python() {
        assert!(is_recent_audit_entry(-5.0));
        assert!(is_recent_audit_entry(0.0));
        assert!(is_recent_audit_entry(60.0));
        assert!(!is_recent_audit_entry(-5.1));
        assert!(!is_recent_audit_entry(60.1));
        assert_eq!(
            timeout_log_title_detail(Some(1700000000)),
            (
                "タイムアウト（TO）".to_string(),
                "タイムアウト期限: <t:1700000000:f>".to_string()
            )
        );
        assert_eq!(
            timeout_log_title_detail(None),
            (
                "タイムアウト解除（TO）".to_string(),
                "タイムアウト解除".to_string()
            )
        );
    }

    #[test]
    fn edit_and_moderation_fields_match_python() {
        let fields = message_edit_fields(
            "<@1>",
            1,
            "<#2>",
            2,
            Some("前"),
            Some("後"),
            "https://discord.com/channels/1/2/3",
        );
        assert_eq!(
            fields[0],
            ("ユーザー".to_string(), "<@1> (`1`)".to_string())
        );
        assert_eq!(fields[2], ("編集前".to_string(), "前".to_string()));
        assert_eq!(
            fields[4],
            (
                "メッセージ".to_string(),
                "[元のメッセージへ](https://discord.com/channels/1/2/3)".to_string()
            )
        );
        let fields = moderation_fields("実行者 (`1`)", "対象 (`2`)", "サーバーからBAN", None);
        assert_eq!(fields[3], ("理由".to_string(), "理由なし".to_string()));
        assert_eq!(
            fields[2],
            ("対処詳細".to_string(), "サーバーからBAN".to_string())
        );
    }
}
