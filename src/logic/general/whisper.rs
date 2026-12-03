//! 匿名のつぶやきパネルの表示と状態遷移。
//! 元: core/general/whisper/cog.py
//!
//! モーダル表示・投稿・旧パネル削除の実行は対象外。パネル/投稿の
//! embed 仕様と、アクティブパネルの差し替え計画だけを移植する。

use std::collections::HashMap;

/// パネル embed のタイトル（原本 whisper_panel_embed）。
pub const PANEL_TITLE: &str = "匿名のつぶやき";
/// embed の色（discord.Color.blue()）。
pub const PANEL_COLOR: u32 = 0x3498DB;
/// モーダルの入力上限（原本 WhisperModal の max_length）。
pub const CONTENT_MAX_LENGTH: usize = 1000;
/// パネルボタンの custom_id。
pub const BUTTON_CUSTOM_ID: &str = "whisper_button_panel";
/// パネルボタンのラベル。
pub const BUTTON_LABEL: &str = "つぶやき";

/// embed の仕様。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhisperEmbed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: u32,
}

/// つぶやきパネルの embed（投稿経路と表示経路で共用、原本
/// whisper_panel_embed）。
pub fn whisper_panel_embed() -> WhisperEmbed {
    WhisperEmbed {
        title: Some(PANEL_TITLE.to_string()),
        description: None,
        color: PANEL_COLOR,
    }
}

/// 投稿される匿名つぶやきの embed（原本 WhisperModal.on_submit）。
pub fn whisper_post_embed(content: &str) -> WhisperEmbed {
    WhisperEmbed {
        title: None,
        description: Some(content.to_string()),
        color: PANEL_COLOR,
    }
}

/// ギルドごとのアクティブパネル (チャンネルID, メッセージID)。
/// 原本 WhisperCog.active_panels の状態遷移だけを切り出したもの。
#[derive(Debug, Default)]
pub struct ActivePanels {
    panels: HashMap<i64, (i64, i64)>,
}

impl ActivePanels {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get(&self, guild_id: i64) -> Option<(i64, i64)> {
        self.panels.get(&guild_id).copied()
    }
    /// 新しいパネルを登録し、削除すべき旧パネルがあれば返す
    /// （原本は登録前に旧パネルを削除しようとする）。
    pub fn replace(
        &mut self,
        guild_id: i64,
        channel_id: i64,
        message_id: i64,
    ) -> Option<(i64, i64)> {
        self.panels.insert(guild_id, (channel_id, message_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embeds_match_python() {
        let panel = whisper_panel_embed();
        assert_eq!(panel.title.as_deref(), Some("匿名のつぶやき"));
        assert_eq!(panel.description, None);
        assert_eq!(panel.color, 0x3498DB);
        let post = whisper_post_embed("こんにちは");
        assert_eq!(post.title, None);
        assert_eq!(post.description.as_deref(), Some("こんにちは"));
        assert_eq!(post.color, 0x3498DB);
        assert_eq!(CONTENT_MAX_LENGTH, 1000);
        assert_eq!(BUTTON_CUSTOM_ID, "whisper_button_panel");
        assert_eq!(BUTTON_LABEL, "つぶやき");
    }

    #[test]
    fn active_panels_replace_returns_old() {
        let mut panels = ActivePanels::new();
        assert_eq!(panels.replace(1, 10, 100), None);
        assert_eq!(panels.get(1), Some((10, 100)));
        // 差し替えると旧パネルが返る（呼び出し側が削除する）。
        assert_eq!(panels.replace(1, 20, 200), Some((10, 100)));
        assert_eq!(panels.get(1), Some((20, 200)));
        assert_eq!(panels.get(2), None);
    }
}
