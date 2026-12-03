//! 警告の純粋ロジック。
//! 元: core/support/server_assist/features/warnings.py
//!
//! 設定の正規化、警告の記録（エントリへの追加と通算）、自動エスカレーション
//! の判定と表示名、警告できる人の判定を移植する。KVStore への実保存、
//! 処罰の実適用、DM 通知は対象外。

use super::{setting_bool, Json};

pub const KEY: &str = "warnings";
pub const LABEL: &str = "警告";
pub const DESCRIPTION: &str = "メンバーへの警告を記録し、ログとDMで通知します。";
pub const ORDER: u32 = 100;

pub const MAX_WARNINGS: usize = 100;
pub const WARN_COOLDOWN: f64 = 3.0;

pub const ESCALATION_ACTIONS: [&str; 2] = ["timeout", "kick"];
pub const ESCALATION_THRESHOLDS: [i64; 5] = [2, 3, 4, 5, 10];
/// 処罰サイクル: (action, timeout_minutes)。
pub const ESCALATION_PRESETS: [(&str, i64); 4] = [
    ("timeout", 10),
    ("timeout", 60),
    ("timeout", 1440),
    ("kick", 0),
];

/// 警告の設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarningsSettings {
    pub enabled: bool,
    pub panel_channel_id: Option<i64>,
    pub log_channel_id: Option<i64>,
    pub mod_role_id: Option<i64>,
    pub escalation_enabled: bool,
    pub escalation_threshold: i64,
    pub escalation_action: String,
    pub escalation_timeout_minutes: i64,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// threshold は候補 (2,3,4,5,10) 以外なら 3、action は timeout/kick 以外
/// なら timeout、timeout_minutes は 1〜40320 以外なら 60。
pub fn settings(raw: &Json) -> WarningsSettings {
    let threshold = raw.get("escalation_threshold").and_then(|v| v.as_int());
    let timeout_minutes = raw
        .get("escalation_timeout_minutes")
        .and_then(|v| v.as_int());
    let action = raw.get("escalation_action").and_then(|v| v.as_str());
    WarningsSettings {
        enabled: setting_bool(raw, "enabled"),
        panel_channel_id: raw.get("panel_channel_id").and_then(|v| v.as_int()),
        log_channel_id: raw.get("log_channel_id").and_then(|v| v.as_int()),
        mod_role_id: raw.get("mod_role_id").and_then(|v| v.as_int()),
        escalation_enabled: setting_bool(raw, "escalation_enabled"),
        escalation_threshold: match threshold {
            Some(t) if ESCALATION_THRESHOLDS.contains(&t) => t,
            _ => 3,
        },
        escalation_action: match action {
            Some(a) if ESCALATION_ACTIONS.contains(&a) => a.to_string(),
            _ => "timeout".to_string(),
        },
        escalation_timeout_minutes: match timeout_minutes {
            Some(m) if (1..=40320).contains(&m) => m,
            _ => 60,
        },
    }
}

/// キャッシュキー（`_cache_key`）。
pub fn cache_key(guild_id: i64, user_id: i64) -> String {
    format!("{}:{}", guild_id, user_id)
}

/// `escalation_action_for`: 通算警告数が閾値の倍数に達したら適用する処罰。
/// エスカレーション無効時・total が 0 以下・倍数でないときは None。
pub fn escalation_action_for(total: i64, settings: &WarningsSettings) -> Option<String> {
    if !settings.escalation_enabled {
        return None;
    }
    let threshold = settings.escalation_threshold;
    if total <= 0 || threshold == 0 || total % threshold != 0 {
        return None;
    }
    Some(settings.escalation_action.clone())
}

/// `escalation_label`: 処罰の表示名。
pub fn escalation_label(settings: &WarningsSettings) -> String {
    if settings.escalation_action == "kick" {
        return "キック".to_string();
    }
    format!("タイムアウト{}分", settings.escalation_timeout_minutes)
}

/// `_record`: 警告を1件追加した新しいエントリと通算件数を返す。
/// 履歴は直近 MAX_WARNINGS 件だけを残し、total は常に +1 する。
pub fn record_warning(
    existing: Option<&Json>,
    guild_id: i64,
    user_id: i64,
    warning: Json,
) -> (Json, i64) {
    let mut warnings: Vec<Json> = match existing.and_then(|e| e.get("warnings")) {
        Some(Json::Arr(items)) => items.clone(),
        _ => Vec::new(),
    };
    warnings.push(warning);
    if warnings.len() > MAX_WARNINGS {
        warnings.drain(..warnings.len() - MAX_WARNINGS);
    }
    let previous_total = existing
        .and_then(|e| e.get("total"))
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    let total = previous_total + 1;
    let entry = Json::Obj(vec![
        ("guild_id".to_string(), Json::Int(guild_id)),
        ("user_id".to_string(), Json::Int(user_id)),
        ("warnings".to_string(), Json::Arr(warnings)),
        ("total".to_string(), Json::Int(total)),
    ]);
    (entry, total)
}

/// `can_warn`: 警告を出せる人か。管理者/サーバー管理は常時可、
/// それ以外はモデレーターロール保持者のみ（ギルド不明・ロール未設定は不可）。
pub fn can_warn(
    administrator: bool,
    manage_guild: bool,
    in_guild: bool,
    mod_role_id: Option<i64>,
    user_role_ids: &[i64],
) -> bool {
    if administrator || manage_guild {
        return true;
    }
    if !in_guild {
        return false;
    }
    match mod_role_id {
        None => false,
        Some(role_id) => user_role_ids.contains(&role_id),
    }
}

/// ログ Embed の表示データ（`build_log_embed`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEmbed {
    pub target_field: String,
    pub reason_field: String,
    pub moderator_field: String,
    pub total_field: String,
    pub escalation_field: Option<String>,
}

/// `build_log_embed`: 警告ログの表示データを組み立てる。
pub fn log_embed(
    target_name: &str,
    target_id: i64,
    moderator_id: i64,
    reason: &str,
    total: i64,
    escalation: Option<&str>,
) -> LogEmbed {
    LogEmbed {
        target_field: super::truncate_chars(&format!("{} (<@{}>)", target_name, target_id), 1024),
        reason_field: super::truncate_chars(reason, 1024),
        moderator_field: format!("<@{}>", moderator_id),
        total_field: format!("{}件", total),
        escalation_field: escalation.map(|s| s.to_string()),
    }
}

/// パネル Embed の説明文（`build_panel_embed`）。
pub const PANEL_DESCRIPTION: &str = "警告の理由を入力すると、記録・ログ・DM通知を行います。\n操作できるのは「サーバーの管理」権限か、設定したモデレーターロールを持つ人だけです。";

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn settings_default_matches_oracle() {
        let s = settings(&obj(vec![]));
        assert_eq!(
            s,
            WarningsSettings {
                enabled: false,
                panel_channel_id: None,
                log_channel_id: None,
                mod_role_id: None,
                escalation_enabled: false,
                escalation_threshold: 3,
                escalation_action: "timeout".into(),
                escalation_timeout_minutes: 60,
            }
        );
    }

    #[test]
    fn settings_full_and_invalid_match_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("panel_channel_id", Json::Int(1)),
            ("log_channel_id", Json::Int(2)),
            ("mod_role_id", Json::Int(3)),
            ("escalation_enabled", Json::Bool(true)),
            ("escalation_threshold", Json::Int(4)),
            ("escalation_action", Json::Str("kick".into())),
            ("escalation_timeout_minutes", Json::Int(500)),
        ]));
        assert_eq!(s.escalation_threshold, 4);
        assert_eq!(s.escalation_action, "kick");
        assert_eq!(s.escalation_timeout_minutes, 500);

        let s = settings(&obj(vec![
            ("escalation_threshold", Json::Int(7)),
            ("escalation_action", Json::Str("ban".into())),
            ("escalation_timeout_minutes", Json::Int(0)),
        ]));
        assert_eq!(s.escalation_threshold, 3);
        assert_eq!(s.escalation_action, "timeout");
        assert_eq!(s.escalation_timeout_minutes, 60);

        let s = settings(&obj(vec![("escalation_timeout_minutes", Json::Int(40320))]));
        assert_eq!(s.escalation_timeout_minutes, 40320);
        let s = settings(&obj(vec![("escalation_timeout_minutes", Json::Int(40321))]));
        assert_eq!(s.escalation_timeout_minutes, 60);
    }

    #[test]
    fn escalation_matches_oracle() {
        let cur = WarningsSettings {
            escalation_enabled: true,
            escalation_threshold: 3,
            escalation_action: "timeout".into(),
            escalation_timeout_minutes: 60,
            ..settings(&obj(vec![]))
        };
        let got: Vec<Option<String>> = [0, 1, 3, 6, -3]
            .iter()
            .map(|t| escalation_action_for(*t, &cur))
            .collect();
        assert_eq!(
            got,
            vec![
                None,
                None,
                Some("timeout".into()),
                Some("timeout".into()),
                None
            ]
        );
        let disabled = WarningsSettings {
            escalation_enabled: false,
            ..cur.clone()
        };
        assert_eq!(escalation_action_for(3, &disabled), None);
        assert_eq!(escalation_label(&cur), "タイムアウト60分");
        let kick = WarningsSettings {
            escalation_action: "kick".into(),
            ..cur.clone()
        };
        assert_eq!(escalation_label(&kick), "キック");
        assert_eq!(cache_key(11, 22), "11:22");
        assert_eq!(
            ESCALATION_PRESETS,
            [
                ("timeout", 10),
                ("timeout", 60),
                ("timeout", 1440),
                ("kick", 0)
            ]
        );
        assert_eq!(ESCALATION_THRESHOLDS, [2, 3, 4, 5, 10]);
    }

    #[test]
    fn record_warning_appends_and_caps() {
        let (entry, total) = record_warning(None, 1, 2, Json::Str("w1".into()));
        assert_eq!(total, 1);
        assert_eq!(entry.get("total"), Some(&Json::Int(1)));
        // 既存エントリへの追加
        let existing = obj(vec![
            ("warnings", Json::Arr(vec![Json::Str("old".into())])),
            ("total", Json::Int(41)),
        ]);
        let (entry, total) = record_warning(Some(&existing), 1, 2, Json::Str("new".into()));
        assert_eq!(total, 42);
        match entry.get("warnings") {
            Some(Json::Arr(items)) => assert_eq!(items.len(), 2),
            other => panic!("unexpected: {:?}", other),
        }
        // 100件を超えたら古いものから落ちる
        let many: Vec<Json> = (0..100).map(Json::Int).collect();
        let existing = obj(vec![
            ("warnings", Json::Arr(many)),
            ("total", Json::Int(100)),
        ]);
        let (entry, total) = record_warning(Some(&existing), 1, 2, Json::Int(1000));
        assert_eq!(total, 101);
        match entry.get("warnings") {
            Some(Json::Arr(items)) => {
                assert_eq!(items.len(), 100);
                assert_eq!(items[0], Json::Int(1));
                assert_eq!(items[99], Json::Int(1000));
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn can_warn_rules() {
        assert!(can_warn(true, false, false, None, &[]));
        assert!(can_warn(false, true, false, None, &[]));
        assert!(!can_warn(false, false, false, Some(5), &[5])); // ギルド不明は不可
        assert!(!can_warn(false, false, true, None, &[5])); // ロール未設定は不可
        assert!(can_warn(false, false, true, Some(5), &[1, 5]));
        assert!(!can_warn(false, false, true, Some(5), &[1]));
    }

    #[test]
    fn log_embed_fields() {
        let e = log_embed("対象者", 42, 7, "理由テキスト", 3, Some("タイムアウト60分"));
        assert_eq!(e.target_field, "対象者 (<@42>)");
        assert_eq!(e.reason_field, "理由テキスト");
        assert_eq!(e.moderator_field, "<@7>");
        assert_eq!(e.total_field, "3件");
        assert_eq!(e.escalation_field.as_deref(), Some("タイムアウト60分"));
        let e = log_embed("対象者", 42, 7, "理由", 1, None);
        assert_eq!(e.escalation_field, None);
    }
}
