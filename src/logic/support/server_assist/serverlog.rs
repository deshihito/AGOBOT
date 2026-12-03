//! サーバーログの純粋ロジック。
//! 元: core/support/server_assist/features/serverlog.py
//!
//! 設定の正規化と、イベント種別ごとの記録可否の判定を移植する。
//! Embed の構築・送信は対象外。
//!
//! Python 版との差分: channel_id は `isinstance(v, int)` 判定（bool も
//! 通る）のため `as_int_loose` で再現する（True は 1 になる）。

use super::{setting_bool, Json};

pub const KEY: &str = "serverlog";
pub const LABEL: &str = "サーバーログ";
pub const DESCRIPTION: &str =
    "参加・退出、メッセージ削除、ロール/チャンネルの作成削除を記録します。";
pub const ORDER: u32 = 80;

/// サーバーログの設定（`settings` の正規化結果）。
/// 各 log_* は Python 版どおり既定が True。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerLogSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub log_joins: bool,
    pub log_leaves: bool,
    pub log_message_delete: bool,
    pub log_roles: bool,
    pub log_channels: bool,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
pub fn settings(raw: &Json) -> ServerLogSettings {
    fn flag(raw: &Json, key: &str) -> bool {
        raw.get(key).map(|v| v.truthy()).unwrap_or(true)
    }
    ServerLogSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int_loose()),
        log_joins: flag(raw, "log_joins"),
        log_leaves: flag(raw, "log_leaves"),
        log_message_delete: flag(raw, "log_message_delete"),
        log_roles: flag(raw, "log_roles"),
        log_channels: flag(raw, "log_channels"),
    }
}

/// ログ対象のイベント種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    Join,
    Leave,
    MessageDelete,
    Role,
    Channel,
}

impl ServerLogSettings {
    /// その種別を記録する設定か（各 on_* ハンドラ冒頭の判定）。
    /// 送信可否（enabled かつ channel_id あり）は `can_send` で別に判定する。
    pub fn logs(&self, kind: LogKind) -> bool {
        match kind {
            LogKind::Join => self.log_joins,
            LogKind::Leave => self.log_leaves,
            LogKind::MessageDelete => self.log_message_delete,
            LogKind::Role => self.log_roles,
            LogKind::Channel => self.log_channels,
        }
    }

    /// `_send` の送信条件: 有効かつ送信先チャンネルが設定されている。
    pub fn can_send(&self) -> bool {
        self.enabled && self.channel_id.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn settings_defaults_match_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(42)),
        ]));
        assert_eq!(
            s,
            ServerLogSettings {
                enabled: true,
                channel_id: Some(42),
                log_joins: true,
                log_leaves: true,
                log_message_delete: true,
                log_roles: true,
                log_channels: true,
            }
        );
    }

    #[test]
    fn settings_mixed_match_oracle() {
        let s = settings(&obj(vec![
            ("log_joins", Json::Bool(false)),
            ("log_roles", Json::Int(0)),
            ("channel_id", Json::Num(4.5)),
        ]));
        assert!(!s.enabled);
        assert_eq!(s.channel_id, None); // float は isinstance(int) でない
        assert!(!s.log_joins);
        assert!(s.log_leaves);
        assert!(s.log_message_delete);
        assert!(!s.log_roles);
        assert!(s.log_channels);
        assert!(!s.can_send());
    }

    #[test]
    fn logs_and_can_send() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(1)),
            ("log_message_delete", Json::Bool(false)),
        ]));
        assert!(s.logs(LogKind::Join));
        assert!(!s.logs(LogKind::MessageDelete));
        assert!(s.can_send());
    }
}
