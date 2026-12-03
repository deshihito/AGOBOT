//! ハニーポットの設定取得と投稿判定。
//! 元: core/support/honeypot.py（設定取得 get_honeypot_settings と
//! _handle_honeypot_message の判定部）
//!
//! 警告パネルの送信・投稿削除・ソフトバン実行などの Discord 操作は
//! 対象外。ここでは「設定の掃除」と「この投稿を処理すべきか」の
//! 純粋判定のみを移植する。

/// bot_kv のセクション名（元の HONEYPOT_SECTION）。
pub const HONEYPOT_SECTION: &str = "honeypot";

/// ソフトバン時に削除する過去メッセージの日数（原本の delete_message_days）。
pub const SOFTBAN_DELETE_MESSAGE_DAYS: u8 = 7;

/// ソフトバンの理由（原本どおり）。
pub const BAN_REASON: &str = "ハニーポットチャンネルへの投稿";
pub const UNBAN_REASON: &str = "ハニーポットによる一時BAN解除";

/// 警告パネルの文言（原本の HoneypotPanelView どおり）。
pub const PANEL_TEXT: &str = "\
## ⚠️ 警告
このチャンネルはハニーポットです。
ここにメッセージを送信すると、投稿は削除され、送信者はソフトバン（7日分のメッセージ削除後に解除）されます。";

/// 生の設定値（JSON の値の型再現）。int 判定の再現に使う。
#[derive(Debug, Clone, PartialEq, Default)]
pub enum RawId {
    Int(i64),
    Bool(bool),
    Other,
    #[default]
    Missing,
}

/// 生のハニーポット設定（store から読んだままの形）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HoneypotRaw {
    pub channel_id: RawId,
    pub message_id: RawId,
    /// bool のときだけ有効。それ以外は None（未設定扱い）。
    pub enabled: Option<bool>,
}

/// Python 版の int 判定: bool は int ではないものとして弾く。
fn as_id(raw: &RawId) -> Option<i64> {
    match raw {
        RawId::Int(n) => Some(*n),
        _ => None,
    }
}

/// ハニーポット設定（掃除済み）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HoneypotSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub message_id: Option<i64>,
}

/// 設定を掃除する（Python 版 get_honeypot_settings）。
/// enabled が bool でなければ「チャンネルが設定されているか」で決まる。
pub fn get_honeypot_settings(raw: &HoneypotRaw) -> HoneypotSettings {
    let channel_id = as_id(&raw.channel_id);
    let message_id = as_id(&raw.message_id);
    let enabled = raw.enabled.unwrap_or(channel_id.is_some());
    HoneypotSettings {
        enabled,
        channel_id,
        message_id,
    }
}

/// 投稿者の管理系権限（ソフトバンの免除判定に使う分）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExemptPermissions {
    pub administrator: bool,
    pub manage_guild: bool,
    pub ban_members: bool,
}

impl ExemptPermissions {
    pub fn any(&self) -> bool {
        self.administrator || self.manage_guild || self.ban_members
    }
}

/// この投稿をハニーポットとして処理すべきか
/// （Python 版 _handle_honeypot_message の冒頭の判定）。
/// Bot の投稿と管理系権限を持つメンバーの投稿は対象外。
pub fn should_trigger(
    settings: &HoneypotSettings,
    message_channel_id: i64,
    author_is_bot: bool,
    permissions: ExemptPermissions,
) -> bool {
    if !settings.enabled || settings.channel_id != Some(message_channel_id) {
        return false;
    }
    if author_is_bot {
        return false;
    }
    !permissions.any()
}

/// 警告パネルを設置すべきか（Python 版 send_honeypot_panel の冒頭の判定）。
pub fn should_send_panel(settings: &HoneypotSettings) -> bool {
    settings.enabled && settings.channel_id.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(channel: RawId, message: RawId, enabled: Option<bool>) -> HoneypotRaw {
        HoneypotRaw {
            channel_id: channel,
            message_id: message,
            enabled,
        }
    }

    #[test]
    fn settings_cleaning() {
        // 未設定: 全て無効
        let s = get_honeypot_settings(&HoneypotRaw::default());
        assert_eq!(
            s,
            HoneypotSettings {
                enabled: false,
                channel_id: None,
                message_id: None
            }
        );
        // チャンネルだけ設定: enabled は bool(channel_id) で true
        let s = get_honeypot_settings(&raw(RawId::Int(42), RawId::Missing, None));
        assert_eq!(
            s,
            HoneypotSettings {
                enabled: true,
                channel_id: Some(42),
                message_id: None
            }
        );
        // enabled が bool で明示されていればそれが優先
        let s = get_honeypot_settings(&raw(RawId::Int(42), RawId::Int(7), Some(false)));
        assert_eq!(
            s,
            HoneypotSettings {
                enabled: false,
                channel_id: Some(42),
                message_id: Some(7)
            }
        );
        // bool や文字列の ID は弾く（Python の isinstance(int) かつ not bool）
        let s = get_honeypot_settings(&raw(RawId::Bool(true), RawId::Other, None));
        assert_eq!(s.channel_id, None);
        assert!(!s.enabled);
    }

    #[test]
    fn trigger_judgement() {
        let s = HoneypotSettings {
            enabled: true,
            channel_id: Some(42),
            message_id: None,
        };
        let none = ExemptPermissions::default();
        assert!(should_trigger(&s, 42, false, none));
        // 別チャンネル・Bot・権限持ちは対象外
        assert!(!should_trigger(&s, 43, false, none));
        assert!(!should_trigger(&s, 42, true, none));
        assert!(!should_trigger(
            &s,
            42,
            false,
            ExemptPermissions {
                administrator: true,
                ..Default::default()
            }
        ));
        assert!(!should_trigger(
            &s,
            42,
            false,
            ExemptPermissions {
                ban_members: true,
                ..Default::default()
            }
        ));
        // 無効化されていれば対象外
        let off = HoneypotSettings {
            enabled: false,
            ..s
        };
        assert!(!should_trigger(&off, 42, false, none));
        assert!(!should_send_panel(&off));
        assert!(should_send_panel(&s));
    }

    #[test]
    fn panel_text_and_constants() {
        assert!(PANEL_TEXT.contains("このチャンネルはハニーポットです。"));
        assert_eq!(SOFTBAN_DELETE_MESSAGE_DAYS, 7);
        assert_eq!(BAN_REASON, "ハニーポットチャンネルへの投稿");
    }
}
