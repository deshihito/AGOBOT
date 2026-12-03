//! 応募フォームの純粋ロジック。
//! 元: core/support/server_assist/features/applications.py
//!
//! 設定の正規化、応募ステータスの表示名と判定済み判定、応募 Embed 用の
//! 表示データの組み立てを移植する。KVStore への実保存、審査の実適用、
//! 応募者への DM 通知は対象外。
//!
//! Python 版との差分: panel_channel_id / review_channel_id は
//! `isinstance(v, int)` 判定（bool も通る）のため `as_int_loose` で再現する。

use super::{py_str, setting_bool, truncate_chars, Json};

pub const KEY: &str = "applications";
pub const LABEL: &str = "応募フォーム";
pub const DESCRIPTION: &str = "スタッフ応募を受け付け、レビュー担当が承認・不承認を選べます。";
pub const ORDER: u32 = 150;

pub const APPLY_COOLDOWN: f64 = 30.0;
/// 判定済みステータス（`DECIDED`）。
pub const DECIDED: [&str; 3] = ["accepted", "denied", "on_hold"];

/// 応募フォームの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationsSettings {
    pub enabled: bool,
    pub panel_channel_id: Option<i64>,
    pub review_channel_id: Option<i64>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
pub fn settings(raw: &Json) -> ApplicationsSettings {
    ApplicationsSettings {
        enabled: setting_bool(raw, "enabled"),
        panel_channel_id: raw.get("panel_channel_id").and_then(|v| v.as_int_loose()),
        review_channel_id: raw.get("review_channel_id").and_then(|v| v.as_int_loose()),
    }
}

/// `_status_label`: ステータスの表示名。未知のステータスはそのまま返す。
pub fn status_label(status: &str) -> String {
    match status {
        "pending" => "審査中".to_string(),
        "accepted" => "承認".to_string(),
        "denied" => "不承認".to_string(),
        "on_hold" => "保留".to_string(),
        other => other.to_string(),
    }
}

/// 判定済み（承認・不承認・保留）かどうか。
pub fn is_decided(status: &str) -> bool {
    DECIDED.contains(&status)
}

fn entry_text(entry: &Json, key: &str, fallback: &str) -> String {
    // Python の `str(entry.get(key) or fallback)`
    match entry.get(key) {
        Some(v) if v.truthy() => py_str(v),
        _ => fallback.to_string(),
    }
}

/// 応募 Embed の表示データ（`build_application_embed`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationEmbed {
    pub description: String,
    pub fields: Vec<(String, String, bool)>,
    pub footer: String,
}

/// `build_application_embed`: 応募エントリから表示データを組み立てる。
pub fn application_embed(entry: &Json) -> ApplicationEmbed {
    let applicant = entry
        .get("applicant_id")
        .map(py_str)
        .unwrap_or_else(|| "None".into());
    let status_raw = entry_text(entry, "status", "pending");
    let mut fields = vec![
        (
            "名前 / 呼び名".to_string(),
            truncate_chars(&entry_text(entry, "name", "未記入"), 1024),
            false,
        ),
        (
            "応募理由".to_string(),
            truncate_chars(&entry_text(entry, "reason", "未記入"), 1024),
            false,
        ),
        (
            "経験・得意なこと".to_string(),
            truncate_chars(&entry_text(entry, "experience", "未記入"), 1024),
            false,
        ),
        ("状態".to_string(), status_label(&status_raw), true),
    ];
    if let Some(decided_by) = entry.get("decided_by") {
        if decided_by.truthy() {
            fields.push((
                "判定者".to_string(),
                format!("<@{}>", py_str(decided_by)),
                true,
            ));
        }
    }
    let id = entry.get("id").map(py_str).unwrap_or_default();
    ApplicationEmbed {
        description: format!("応募者: <@{}>", applicant),
        fields,
        footer: truncate_chars(&format!("Application ID: {}", id), 2048),
    }
}

/// パネル Embed の表示データ（`build_panel_embed`）。
pub fn panel_embed() -> (String, String) {
    (
        "スタッフ応募".to_string(),
        "応募内容はレビュー先チャンネルに投稿されます。閲覧範囲はそのチャンネルの権限に従います。"
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("panel_channel_id", Json::Int(1)),
            ("review_channel_id", Json::Bool(true)),
        ]));
        assert_eq!(
            s,
            ApplicationsSettings {
                enabled: true,
                panel_channel_id: Some(1),
                review_channel_id: Some(1), // bool は isinstance(int) を通る
            }
        );
    }

    #[test]
    fn status_label_matches_oracle() {
        assert_eq!(status_label("pending"), "審査中");
        assert_eq!(status_label("accepted"), "承認");
        assert_eq!(status_label("denied"), "不承認");
        assert_eq!(status_label("on_hold"), "保留");
        assert_eq!(status_label("weird"), "weird");
        assert!(is_decided("accepted"));
        assert!(is_decided("denied"));
        assert!(is_decided("on_hold"));
        assert!(!is_decided("pending"));
    }

    #[test]
    fn application_embed_matches_oracle() {
        let entry = obj(vec![
            ("applicant_id", Json::Int(42)),
            ("name", Json::Str("名前".into())),
            ("reason", Json::Str("理由".into())),
            ("experience", Json::Str("経験".into())),
            ("status", Json::Str("accepted".into())),
            ("decided_by", Json::Int(7)),
            ("id", Json::Str("abc".into())),
        ]);
        let e = application_embed(&entry);
        assert_eq!(e.description, "応募者: <@42>");
        assert_eq!(
            e.fields,
            vec![
                ("名前 / 呼び名".to_string(), "名前".to_string(), false),
                ("応募理由".to_string(), "理由".to_string(), false),
                ("経験・得意なこと".to_string(), "経験".to_string(), false),
                ("状態".to_string(), "承認".to_string(), true),
                ("判定者".to_string(), "<@7>".to_string(), true),
            ]
        );
        assert_eq!(e.footer, "Application ID: abc");

        let e = application_embed(&obj(vec![]));
        assert_eq!(e.description, "応募者: <@None>");
        assert_eq!(e.fields[0].1, "未記入");
        assert_eq!(e.fields[3].1, "審査中");
        assert_eq!(e.fields.len(), 4);
        assert_eq!(e.footer, "Application ID: ");
    }
}
