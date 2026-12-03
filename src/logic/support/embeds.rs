//! embed 構築の共通ヘルパー。
//! 元: core/support/embeds.py
//!
//! 文言の単一置き場である messages とは役割を分け、こちらは embed の
//! 様式（色などの構造）だけを持つ。Discord への送信は対象外で、
//! embed の仕様（タイトル・説明・色）を値として返す。

/// 白基調の基調色（原本の WHITE）。
pub const WHITE: u32 = 0xFFFFFF;

/// embed の仕様（discord.Embed に渡す値）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmbedSpec {
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: u32,
}

/// 白基調の embed を作る（Python 版 we()、color 既定は WHITE）。
pub fn we(description: Option<&str>, title: Option<&str>) -> EmbedSpec {
    we_with_color(description, title, WHITE)
}

/// 基調色を上書きして embed を作る（Python 版 we(color=...)）。
pub fn we_with_color(description: Option<&str>, title: Option<&str>, color: u32) -> EmbedSpec {
    EmbedSpec {
        title: title.map(str::to_string),
        description: description.map(str::to_string),
        color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn we_defaults_to_white() {
        let e = we(None, None);
        assert_eq!(e.color, 0xFFFFFF);
        assert_eq!(e.title, None);
        assert_eq!(e.description, None);
    }

    #[test]
    fn we_sets_title_and_description() {
        let e = we(Some("本文"), Some("題"));
        assert_eq!(e.title.as_deref(), Some("題"));
        assert_eq!(e.description.as_deref(), Some("本文"));
    }

    #[test]
    fn we_color_override() {
        let e = we_with_color(Some("x"), None, 0x3498DB);
        assert_eq!(e.color, 0x3498DB);
    }
}
