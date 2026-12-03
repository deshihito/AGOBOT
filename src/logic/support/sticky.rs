//! Sticky パネルの設定取得と表示ロジック。
//! 元: core/support/sticky.py（設定取得は core/support/common.py の
//! get_sticky_settings）
//!
//! パネルの削除・再送信や設定画面の配線は対象外。ここでは設定の掃除、
//! 送信可否の判定、設定画面の説明文の組み立てを移植する。
//!
//! ハニーポットとの違い: enabled の既定は False 固定
//! （チャンネル設定だけではオンにならない）。

/// bot_kv のセクション名（元の STICKY_SECTION）。
pub const STICKY_SECTION: &str = "sticky";

/// 設定画面の色（原本 StickySettingsView の embed 色）。
pub const SETTINGS_COLOR: u32 = 0x3498DB;

/// 文言モーダルの最大長（原本の TextInput max_length）。
pub const CONTENT_MAX_LENGTH: usize = 2000;

/// 生の設定値（JSON の値の型再現）。
#[derive(Debug, Clone, PartialEq, Default)]
pub enum RawValue {
    Int(i64),
    Bool(bool),
    Str(String),
    Other,
    #[default]
    Missing,
}

/// 生の Sticky 設定（store から読んだままの形）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StickyRaw {
    pub channel_id: RawValue,
    pub message_id: RawValue,
    pub enabled: RawValue,
    pub content: RawValue,
}

/// Python 版の int 判定: bool は int ではないものとして弾く。
fn as_id(raw: &RawValue) -> Option<i64> {
    match raw {
        RawValue::Int(n) => Some(*n),
        _ => None,
    }
}

/// Sticky 設定（掃除済み）。未設定時はオフ・送信先なし・文言なし。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StickySettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub message_id: Option<i64>,
    pub content: String,
}

/// 設定を掃除する（Python 版 get_sticky_settings）。
pub fn get_sticky_settings(raw: &StickyRaw) -> StickySettings {
    StickySettings {
        enabled: matches!(raw.enabled, RawValue::Bool(true)),
        channel_id: as_id(&raw.channel_id),
        message_id: as_id(&raw.message_id),
        content: match &raw.content {
            RawValue::Str(s) => s.clone(),
            _ => String::new(),
        },
    }
}

/// パネルを送信すべきか（Python 版 send_sticky_panel の判定）。
pub fn should_send(settings: &StickySettings) -> bool {
    settings.enabled && settings.channel_id.is_some() && !settings.content.is_empty()
}

/// オンにできるか（設置先と文言が両方そろっているか）。
/// Python 版 StickySettingsView.set_enabled のガード。
pub fn can_enable(settings: &StickySettings) -> bool {
    settings.channel_id.is_some() && !settings.content.is_empty()
}

/// 設定画面に出す文言のプレビュー（200文字を超えたら 199文字＋「…」）。
pub fn content_preview(content: &str) -> String {
    if content.is_empty() {
        return "未設定".to_string();
    }
    let chars: Vec<char> = content.chars().collect();
    if chars.len() > 200 {
        let mut head: String = chars[..199].iter().collect();
        head.push('…');
        head
    } else {
        content.to_string()
    }
}

/// 設定画面の説明文（Python 版 StickySettingsView.embed の description）。
/// `notice` がある場合は先頭に付く。
pub fn settings_description(settings: &StickySettings, notice: Option<&str>) -> String {
    let channel_label = match settings.channel_id {
        Some(id) => format!("<#{id}>"),
        None => "未設定".to_string(),
    };
    let description = format!(
        "状態: **{}**\n設置先: {}\n文言: {}\n\n設置先のチャンネルに誰かが投稿すると、直前のStickyパネルを削除して再送信します。",
        if settings.enabled { "オン" } else { "オフ" },
        channel_label,
        content_preview(&settings.content),
    );
    match notice {
        Some(notice) => format!("{notice}\n\n{description}"),
        None => description,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_cleaning() {
        let s = get_sticky_settings(&StickyRaw::default());
        assert_eq!(s, StickySettings::default());
        assert!(!s.enabled);

        let raw = StickyRaw {
            channel_id: RawValue::Int(42),
            message_id: RawValue::Int(7),
            enabled: RawValue::Bool(true),
            content: RawValue::Str("お知らせ".into()),
        };
        let s = get_sticky_settings(&raw);
        assert_eq!(
            s,
            StickySettings {
                enabled: true,
                channel_id: Some(42),
                message_id: Some(7),
                content: "お知らせ".into(),
            }
        );

        // bool の ID・文字列でない文言・bool でない enabled は落とす
        let raw = StickyRaw {
            channel_id: RawValue::Bool(true),
            message_id: RawValue::Str("7".into()),
            enabled: RawValue::Int(1),
            content: RawValue::Int(5),
        };
        let s = get_sticky_settings(&raw);
        assert_eq!(s, StickySettings::default());
    }

    #[test]
    fn send_and_enable_guards() {
        let mut s = StickySettings {
            enabled: true,
            channel_id: Some(42),
            message_id: None,
            content: "文言".into(),
        };
        assert!(should_send(&s));
        assert!(can_enable(&s));
        s.content = String::new();
        assert!(!should_send(&s));
        assert!(!can_enable(&s));
        s.content = "文言".into();
        s.channel_id = None;
        assert!(!should_send(&s));
        assert!(!can_enable(&s));
        s.channel_id = Some(42);
        s.enabled = false;
        assert!(!should_send(&s));
        assert!(can_enable(&s)); // オフでも揃っていればオンにできる
    }

    #[test]
    fn preview_truncation() {
        assert_eq!(content_preview(""), "未設定");
        assert_eq!(content_preview("短い"), "短い");
        let exact = "あ".repeat(200);
        assert_eq!(content_preview(&exact), exact);
        let over = "あ".repeat(201);
        let preview = content_preview(&over);
        assert_eq!(preview.chars().count(), 200);
        assert!(preview.ends_with('…'));
        assert_eq!(preview, format!("{}…", "あ".repeat(199)));
    }

    #[test]
    fn description_format() {
        let s = StickySettings {
            enabled: true,
            channel_id: Some(42),
            message_id: None,
            content: "お問い合わせはこちら".into(),
        };
        assert_eq!(
            settings_description(&s, None),
            "状態: **オン**\n設置先: <#42>\n文言: お問い合わせはこちら\n\n設置先のチャンネルに誰かが投稿すると、直前のStickyパネルを削除して再送信します。"
        );
        assert_eq!(
            settings_description(&StickySettings::default(), Some("保存しました。")),
            "保存しました。\n\n状態: **オフ**\n設置先: 未設定\n文言: 未設定\n\n設置先のチャンネルに誰かが投稿すると、直前のStickyパネルを削除して再送信します。"
        );
    }
}
