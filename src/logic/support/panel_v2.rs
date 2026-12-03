//! Components V2 変換の純粋ロジック（Embed のテキスト化・メディア抽出・
//! ActionRow への分割）。
//! 元: core/support/panel_v2.py の embed_text / embed_media_gallery /
//! build_rows
//!
//! 対象外: LayoutView の構築・編集・送信（PanelLayoutView /
//! edit_panel_v2 等の Discord 配線）。
//!
//! Python 版との差分:
//! - embed の author / timestamp は Python 版でも TextDisplay 化で
//!   保持されない（欠落の記録のみ）ため、入力モデルに含めない。

pub const TEXT_DISPLAY_LIMIT: usize = 4000;
pub const TRUNCATION_MARKER: &str = "-# ⚠️ 表示が長いため、一部が省略されました";

fn py_truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

/// embed_text / embed_media_gallery が必要とする Embed の部分モデル。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EmbedData {
    pub title: Option<String>,
    pub description: Option<String>,
    /// (name, value)
    pub fields: Vec<(String, String)>,
    pub footer_text: Option<String>,
    pub image_url: Option<String>,
    pub thumbnail_url: Option<String>,
}

/// Embed相当の内容をComponents V2のTextDisplay用Markdownへ変換する。
/// 上限（4,000字）を超える場合は末尾に省略マーカーを付ける。
pub fn embed_text(embed: Option<&EmbedData>) -> String {
    let embed = match embed {
        Some(e) => e,
        None => return "(表示内容がありません)".to_string(),
    };
    let mut parts: Vec<String> = Vec::new();
    if let Some(title) = &embed.title {
        if !title.is_empty() {
            parts.push(format!("## {title}"));
        }
    }
    if let Some(description) = &embed.description {
        if !description.is_empty() {
            parts.push(description.clone());
        }
    }
    for (name, value) in &embed.fields {
        parts.push(format!("**{name}**\n{value}"));
    }
    if let Some(footer) = &embed.footer_text {
        if !footer.is_empty() {
            parts.push(format!("-# {footer}"));
        }
    }
    let mut text = parts.join("\n\n");
    if char_len(&text) > TEXT_DISPLAY_LIMIT {
        let keep = TEXT_DISPLAY_LIMIT - char_len(TRUNCATION_MARKER) - 2;
        text = format!("{}\n\n{}", py_truncate(&text, keep), TRUNCATION_MARKER);
    }
    if text.is_empty() {
        "(表示内容がありません)".to_string()
    } else {
        text
    }
}

/// Embed の画像/サムネイル URL を重複なしで返す（MediaGallery の中身）。
pub fn embed_media_urls(embed: Option<&EmbedData>) -> Vec<String> {
    let mut urls: Vec<String> = Vec::new();
    if let Some(embed) = embed {
        for url in [&embed.image_url, &embed.thumbnail_url]
            .into_iter()
            .flatten()
        {
            if !url.is_empty() && !urls.contains(url) {
                urls.push(url.clone());
            }
        }
    }
    urls
}

/// build_rows の入力アイテム（Select かどうかと row 指定）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowItem {
    pub is_select: bool,
    pub row: Option<i64>,
}

/// V1のchildrenをComponents V2のActionRow規約へ分割する。
///
/// - Selectは1つのActionRowに1つだけ
/// - Button等は1つのActionRowに5つまで
///
/// 戻り値は元のインデックスの行列。
pub fn build_rows(items: &[RowItem]) -> Vec<Vec<usize>> {
    use std::collections::BTreeMap;
    let mut explicit: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    let mut auto: Vec<usize> = Vec::new();
    for (idx, item) in items.iter().enumerate() {
        match item.row {
            None => auto.push(idx),
            Some(row) => explicit.entry(row).or_default().push(idx),
        }
    }
    let mut groups: Vec<Vec<usize>> = explicit.into_values().collect();
    if !auto.is_empty() {
        groups.push(auto);
    }
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut buffer: Vec<usize> = Vec::new();
    for group in groups {
        for idx in group {
            if items[idx].is_select {
                if !buffer.is_empty() {
                    rows.push(std::mem::take(&mut buffer));
                }
                rows.push(vec![idx]);
            } else {
                buffer.push(idx);
                if buffer.len() >= 5 {
                    rows.push(std::mem::take(&mut buffer));
                }
            }
        }
        if !buffer.is_empty() {
            rows.push(std::mem::take(&mut buffer));
        }
    }
    rows
}

// ---------------------------------------------------------------------
// テスト
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embed_text_cases() {
        assert_eq!(embed_text(None), "(表示内容がありません)");
        assert_eq!(
            embed_text(Some(&EmbedData::default())),
            "(表示内容がありません)"
        );
        let embed = EmbedData {
            title: Some("題".into()),
            description: Some("本文".into()),
            fields: vec![("名前".into(), "値".into())],
            footer_text: Some("脚".into()),
            ..Default::default()
        };
        assert_eq!(
            embed_text(Some(&embed)),
            "## 題\n\n本文\n\n**名前**\n値\n\n-# 脚"
        );
        // 空タイトルは出さない
        let embed = EmbedData {
            title: Some("".into()),
            description: Some("x".into()),
            ..Default::default()
        };
        assert_eq!(embed_text(Some(&embed)), "x");
        // 4000字超はマーカー付きでちょうど4000字
        let embed = EmbedData {
            description: Some("あ".repeat(5000)),
            ..Default::default()
        };
        let text = embed_text(Some(&embed));
        assert_eq!(text.chars().count(), TEXT_DISPLAY_LIMIT);
        assert!(text.ends_with(TRUNCATION_MARKER));
    }

    #[test]
    fn media_url_cases() {
        let embed = EmbedData {
            image_url: Some("https://i/1.png".into()),
            thumbnail_url: Some("https://i/1.png".into()),
            ..Default::default()
        };
        assert_eq!(embed_media_urls(Some(&embed)), ["https://i/1.png"]);
        let embed = EmbedData {
            image_url: Some("https://i/1.png".into()),
            thumbnail_url: Some("https://i/2.png".into()),
            ..Default::default()
        };
        assert_eq!(
            embed_media_urls(Some(&embed)),
            ["https://i/1.png", "https://i/2.png"]
        );
        assert!(embed_media_urls(None).is_empty());
        assert!(embed_media_urls(Some(&EmbedData::default())).is_empty());
    }

    #[test]
    fn build_rows_cases() {
        let btn = RowItem {
            is_select: false,
            row: None,
        };
        let sel = RowItem {
            is_select: true,
            row: None,
        };
        // ボタン→Select→ボタン5つ
        let items = [btn, sel, btn, btn, btn, btn, btn];
        assert_eq!(build_rows(&items), [vec![0], vec![1], vec![2, 3, 4, 5, 6]]);
        // ボタン6つは 5+1
        let items = [btn, btn, btn, btn, btn, btn];
        assert_eq!(build_rows(&items), [vec![0, 1, 2, 3, 4], vec![5]]);
        // 明示 row は番号順、auto は最後
        let items = [
            RowItem {
                is_select: false,
                row: Some(2),
            },
            RowItem {
                is_select: false,
                row: Some(2),
            },
            RowItem {
                is_select: true,
                row: Some(0),
            },
            btn,
        ];
        assert_eq!(build_rows(&items), [vec![2], vec![0, 1], vec![3]]);
        assert!(build_rows(&[]).is_empty());
    }
}
