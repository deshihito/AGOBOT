//! オプトアウト設定パネルの表示ロジック。
//! 元: core/general/optout_ui.py
//!
//! 自分の発言を「対象にしない」ための個人設定を1画面に集約する
//! パネルの、トグル定義・ボタンラベル・embed 文面だけを移植する。
//! 保存の実処理は対象外（MIQ 分は MIQ prefs の refuse が正）。

use crate::logic::general::optout::{FEATURE_COMMENTGACHA, FEATURE_IMAKITA};
use std::collections::HashMap;

/// MIQ 引用拒否のキー（保存先は MIQ prefs）。
pub const MIQ_KEY: &str = "miq";

/// トグル一覧 (キー, ラベル)。行順も原本どおり。
pub const TOGGLES: [(&str, &str); 3] = [
    (FEATURE_COMMENTGACHA, "コメントガチャで掘り返さない"),
    (FEATURE_IMAKITA, "今北産業の要約に使わない"),
    (MIQ_KEY, "MIQで引用しない"),
];

/// トグルボタンのラベル（原本 _OptOutToggleButton）。
pub fn toggle_button_label(label: &str, on: bool) -> String {
    format!("{label}: {}", if on { "ON" } else { "OFF" })
}

/// 状態表示の ON/OFF 表記（原本 embed の onoff）。
pub fn onoff(state: &HashMap<String, bool>, key: &str) -> &'static str {
    if state.get(key).copied().unwrap_or(false) {
        "ON（対象外）"
    } else {
        "OFF（対象）"
    }
}

/// パネル embed の説明文（原本 OptOutSettingsView.embed の description）。
pub fn embed_description(state: &HashMap<String, bool>) -> String {
    [
        format!(
            "コメントガチャで掘り返さない: `{}`",
            onoff(state, FEATURE_COMMENTGACHA)
        ),
        format!(
            "今北産業の要約に使わない: `{}`",
            onoff(state, FEATURE_IMAKITA)
        ),
        format!("MIQで引用しない: `{}`", onoff(state, MIQ_KEY)),
        "ONにすると、あなたの発言はその機能の対象になりません（全サーバー共通）。".to_string(),
    ]
    .join("\n")
}

/// パネル embed のタイトルと色。
pub const EMBED_TITLE: &str = "オプトアウト設定";
pub const EMBED_COLOR: u32 = 0xFFFFFF;

/// 保存失敗時の通知文（原本 toggle の followup）。
pub const SAVE_FAILED_MESSAGE: &str = "設定の保存に失敗しました。時間をおいて再試行してください。";
/// 他人のパネルを操作した場合の文言（原本 callback）。
pub const NOT_OWNER_MESSAGE: &str = "この設定画面を開いたユーザーだけ変更できます。";

/// パネルを操作できるか（原本 interaction_check: 開いた本人のみ）。
pub fn can_interact(owner_id: u64, user_id: u64) -> bool {
    user_id == owner_id
}

/// トグル後の新しい値（原本 toggle の `not state.get(key, False)`）。
pub fn toggled_value(state: &HashMap<String, bool>, key: &str) -> bool {
    !state.get(key).copied().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_match_python() {
        assert_eq!(TOGGLES.len(), 3);
        assert_eq!(TOGGLES[0], ("commentgacha", "コメントガチャで掘り返さない"));
        assert_eq!(TOGGLES[1], ("imakita", "今北産業の要約に使わない"));
        assert_eq!(TOGGLES[2], ("miq", "MIQで引用しない"));
    }

    #[test]
    fn labels_and_description() {
        assert_eq!(
            toggle_button_label("MIQで引用しない", true),
            "MIQで引用しない: ON"
        );
        assert_eq!(
            toggle_button_label("MIQで引用しない", false),
            "MIQで引用しない: OFF"
        );
        let mut state = HashMap::new();
        state.insert("commentgacha".to_string(), true);
        state.insert("miq".to_string(), false);
        let desc = embed_description(&state);
        assert_eq!(
            desc,
            "コメントガチャで掘り返さない: `ON（対象外）`\n今北産業の要約に使わない: `OFF（対象）`\nMIQで引用しない: `OFF（対象）`\nONにすると、あなたの発言はその機能の対象になりません（全サーバー共通）。"
        );
        assert_eq!(EMBED_TITLE, "オプトアウト設定");
        assert_eq!(EMBED_COLOR, 0xFFFFFF);
    }

    #[test]
    fn owner_and_toggle_value() {
        assert!(can_interact(5, 5));
        assert!(!can_interact(5, 6));
        let mut state = HashMap::new();
        assert!(toggled_value(&state, "miq"));
        state.insert("miq".to_string(), true);
        assert!(!toggled_value(&state, "miq"));
    }
}
