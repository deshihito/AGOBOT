//! コメントガチャの /support 設定パネルの表示ロジック。
//! 元: core/support/commentgacha.py（_channel_mentions と embed の
//! description 組み立て）
//!
//! 設定の正は core/general/commentgacha/settings.py（移植先は
//! general/commentgacha）。ここでは表示用の整形だけを移植する。
//! パネル View・保存は対象外。

use crate::logic::general::commentgacha::{cooldown_label, CommentGachaSettings};

/// _channel_mentions: チャンネル ID の列をメンション表記にする。
/// 10 件まで並べ、それ以上は「他N件」と畳む。空なら「なし」。
pub fn channel_mentions(channel_ids: &[i64]) -> String {
    if channel_ids.is_empty() {
        return "なし".to_string();
    }
    let mut shown = channel_ids
        .iter()
        .take(10)
        .map(|id| format!("<#{id}>"))
        .collect::<Vec<_>>()
        .join(" ");
    if channel_ids.len() > 10 {
        shown += &format!(" 他{}件", channel_ids.len() - 10);
    }
    shown
}

/// パネルの説明文（embed description）。notice があれば先頭に付ける。
pub fn settings_description(settings: &CommentGachaSettings, notice: Option<&str>) -> String {
    let description = format!(
        "状態: **{}**\nクールダウン: **{}**（発動チャンネル単位）\n掘り返し元にできない: {}\n発動できない: {}",
        if settings.enabled { "オン" } else { "オフ" },
        cooldown_label(settings.cooldown_seconds).unwrap_or(""),
        channel_mentions(&settings.blocked_source_channel_ids),
        channel_mentions(&settings.blocked_trigger_channel_ids),
    );
    match notice {
        Some(notice) => format!("{notice}\n\n{description}"),
        None => description,
    }
}

/// トグルの結果文（"コメントガチャを<オン/オフ>にしました。"）。
/// 現在の設定を受け取り、切り替え後の状態で文を作る。
pub fn toggle_notice(currently_enabled: bool) -> String {
    format!(
        "コメントガチャを{}にしました。",
        if currently_enabled {
            "オフ"
        } else {
            "オン"
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::general::commentgacha::{normalize_settings, Json, COOLDOWN_PRESETS};

    #[test]
    fn mentions_formatting() {
        // オラクル mentions
        assert_eq!(channel_mentions(&[]), "なし");
        assert_eq!(channel_mentions(&[1, 2]), "<#1> <#2>");
        let many: Vec<i64> = (1..=12).collect();
        assert_eq!(
            channel_mentions(&many),
            "<#1> <#2> <#3> <#4> <#5> <#6> <#7> <#8> <#9> <#10> 他2件"
        );
        let ten: Vec<i64> = (1..=10).collect();
        assert!(!channel_mentions(&ten).contains("他"));
    }

    #[test]
    fn description_building() {
        // general/commentgacha の正規化済み設定で説明文を組む
        let raw = Json::Obj(vec![
            ("enabled".to_string(), Json::Bool(true)),
            (
                "cooldown_seconds".to_string(),
                Json::Int(COOLDOWN_PRESETS[0]),
            ),
            (
                "blocked_source_channel_ids".to_string(),
                Json::Arr(vec![Json::Int(10)]),
            ),
        ]);
        let settings = normalize_settings(Some(&raw));
        let label = cooldown_label(settings.cooldown_seconds).unwrap();
        let text = settings_description(&settings, None);
        assert!(text.starts_with("状態: **オン**"));
        assert!(text.contains(&format!("クールダウン: **{label}**（発動チャンネル単位）")));
        assert!(text.contains("掘り返し元にできない: <#10>"));
        assert!(text.contains("発動できない: なし"));
        let with_notice = settings_description(&settings, Some("更新しました。"));
        assert!(with_notice.starts_with("更新しました。\n\n状態:"));
        assert_eq!(toggle_notice(true), "コメントガチャをオフにしました。");
        assert_eq!(toggle_notice(false), "コメントガチャをオンにしました。");
    }
}
