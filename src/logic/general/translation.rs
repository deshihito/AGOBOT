//! 自動翻訳パネルの表示組み立てと、翻訳リスナーの対象判定。
//! 元: core/general/translation.py（TranslationView.embed と
//! on_message_translation の冒頭判定）
//!
//! 設定の正規化は translation_settings.py（移植先は
//! general/translation_settings）。ここでは表示文と、リスナーが
//! 「翻訳処理へ進むか」の判定だけを移植する。Webhook の取得・
//! メッセージの削除と再投稿は対象外。

use super::translation_settings::{source_locale_label, TranslationSettings};
use crate::logic::support::localization::locale_label;

/// パネルの説明文（embed description）。
pub fn panel_description(settings: &TranslationSettings) -> String {
    let status = if settings.enabled { "オン" } else { "オフ" };
    let source = source_locale_label(settings.source_locale).unwrap_or("");
    let target = locale_label(settings.target_locale).unwrap_or("");
    format!(
        "状態: **{status}**\n翻訳前: **{source}** → 翻訳後: **{target}**\n\nオンにすると、あなたのメッセージを削除し、送信者の名前とアイコンで翻訳結果を再投稿します。"
    )
}

/// トグルボタンのラベル。
pub fn toggle_label(enabled: bool) -> &'static str {
    if enabled {
        "自動翻訳をオフにする"
    } else {
        "自動翻訳をオンにする"
    }
}

/// Webhook 表示名（username）は表示名の先頭 80 文字（原本の [:80]）。
pub fn webhook_username(display_name: &str) -> String {
    display_name.chars().take(80).collect()
}

/// on_message_translation の冒頭判定: 翻訳処理へ進むべきか。
/// DM（ギルドなし）・Bot・Webhook 投稿・本文も添付も無いメッセージは
/// 対象外。設定がオフのときも対象外。
pub fn should_translate(
    in_guild: bool,
    author_is_bot: bool,
    webhook_id: Option<i64>,
    content: &str,
    has_attachments: bool,
    settings_enabled: bool,
) -> bool {
    if !in_guild || author_is_bot || webhook_id.is_some() {
        return false;
    }
    if content.trim().is_empty() && !has_attachments {
        return false;
    }
    settings_enabled
}

/// 権限チェック: メッセージ管理と Webhook 管理の両方が必要。
pub fn has_required_permissions(manage_messages: bool, manage_webhooks: bool) -> bool {
    manage_messages && manage_webhooks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::general::translation_settings::translation_settings;
    use crate::logic::support::common::Json;

    #[test]
    fn panel_text() {
        let settings = translation_settings(
            &Json::Obj(vec![
                ("enabled".to_string(), Json::Bool(true)),
                ("source_locale".to_string(), Json::Str("auto".to_string())),
                ("target_locale".to_string(), Json::Str("en".to_string())),
            ]),
            None,
        );
        let text = panel_description(&settings);
        assert!(text.starts_with("状態: **オン**\n翻訳前: **自動検出** → 翻訳後: **"));
        assert!(text.ends_with("送信者の名前とアイコンで翻訳結果を再投稿します。"));
        assert_eq!(toggle_label(true), "自動翻訳をオフにする");
        assert_eq!(toggle_label(false), "自動翻訳をオンにする");
        assert_eq!(webhook_username(&"x".repeat(100)).chars().count(), 80);
        assert_eq!(webhook_username("短い名前"), "短い名前");
    }

    #[test]
    fn listener_gates() {
        assert!(should_translate(true, false, None, "hello", false, true));
        assert!(should_translate(true, false, None, "", true, true));
        assert!(!should_translate(false, false, None, "hello", false, true));
        assert!(!should_translate(true, true, None, "hello", false, true));
        assert!(!should_translate(
            true,
            false,
            Some(1),
            "hello",
            false,
            true
        ));
        assert!(!should_translate(true, false, None, "   ", false, true));
        assert!(!should_translate(true, false, None, "hello", false, false));
        assert!(has_required_permissions(true, true));
        assert!(!has_required_permissions(true, false));
        assert!(!has_required_permissions(false, true));
    }
}
