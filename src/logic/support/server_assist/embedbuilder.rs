//! 埋め込みビルダーの純粋ロジック。
//! 元: core/support/server_assist/features/embedbuilder.py
//!
//! Embed スペックの正規化（`_clean_spec`）、色パース、追加要素のミニ記法
//! （`parse_extra_lines`）、スペックからの Embed 組み立て時の検証
//! （URL 形式・合計6000文字）を移植する。実投稿とパネル配線は対象外。
//!
//! Python 版との差分: Embed は discord.py のオブジェクトの代わりに
//! 表示データの構造体で返す。合計文字数は discord.py の
//! `len(embed)`（title+description+footer+author+各フィールド名/値）と
//! 同じ数え方をする。

use super::{py_str, setting_bool, truncate_chars, Json};

pub const KEY: &str = "embed";
pub const LABEL: &str = "埋め込みビルダー";
pub const DESCRIPTION: &str =
    "タイトル・本文・色・フッター・画像・フィールドを指定してEmbedを投稿します。";
pub const ORDER: u32 = 90;

pub const CREATE_COOLDOWN: f64 = 3.0;
pub const POST_COOLDOWN: f64 = 3.0;
pub const MAX_TEMPLATES: usize = 5;
pub const MAX_FIELDS: usize = 10;
pub const DEFAULT_COLOR: i64 = 0xFFFFFF;
pub const MAX_EMBED_TOTAL: usize = 6000;

/// Embed の1フィールド。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbedField {
    pub name: String,
    pub value: String,
    pub inline: bool,
}

/// 正規化済みの Embed スペック（`_clean_spec` の結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbedSpec {
    pub title: String,
    pub description: String,
    pub color: Option<i64>,
    pub footer: String,
    pub image_url: String,
    pub thumbnail_url: String,
    pub fields: Vec<EmbedField>,
}

fn text_of(raw: &Json, key: &str) -> String {
    // Python の `str(raw.get(key) or "")`
    match raw.get(key) {
        Some(v) if v.truthy() => py_str(v),
        _ => String::new(),
    }
}

/// `parse_color`: #RRGGBB / RRGGBB を色へ。空なら Ok(None)、
/// 形式違いは Err("invalid color")。
pub fn parse_color(value: &Json) -> Result<Option<i64>, String> {
    let text = match value {
        v if v.truthy() => py_str(v),
        _ => String::new(),
    };
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let hex = text.strip_prefix('#').unwrap_or(text);
    if hex.chars().count() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(Some(i64::from_str_radix(hex, 16).unwrap()))
    } else {
        Err("invalid color".to_string())
    }
}

/// `_is_http_url`: http(s) で始まる11文字以上。
pub fn is_http_url(value: &str) -> bool {
    (value.starts_with("http://") || value.starts_with("https://")) && value.chars().count() > 10
}

/// `_clean_spec`: 保存済みスペックを正規化する。
/// title / description が両方とも空なら None。
pub fn clean_spec(raw: &Json) -> Option<EmbedSpec> {
    if !matches!(raw, Json::Obj(_)) {
        return None;
    }
    let title = truncate_chars(&text_of(raw, "title"), 256);
    let description = truncate_chars(&text_of(raw, "description"), 4000);
    if title.is_empty() && description.is_empty() {
        return None;
    }
    let color = match raw.get("color") {
        Some(v) => parse_color(v).unwrap_or(None),
        None => None,
    };
    let mut fields: Vec<EmbedField> = Vec::new();
    if let Some(Json::Arr(items)) = raw.get("fields") {
        for item in items {
            if !matches!(item, Json::Obj(_)) {
                continue;
            }
            let name = truncate_chars(&text_of(item, "name"), 256);
            let value = truncate_chars(&text_of(item, "value"), 1024);
            if !name.is_empty() && !value.is_empty() {
                fields.push(EmbedField {
                    name,
                    value,
                    inline: item.get("inline").map(|v| v.truthy()).unwrap_or(false),
                });
            }
            if fields.len() >= MAX_FIELDS {
                break;
            }
        }
    }
    let image_url = truncate_chars(&text_of(raw, "image_url"), 1000);
    let thumbnail_url = truncate_chars(&text_of(raw, "thumbnail_url"), 1000);
    Some(EmbedSpec {
        title,
        description,
        color,
        footer: truncate_chars(&text_of(raw, "footer"), 2048),
        image_url: if is_http_url(&image_url) {
            image_url
        } else {
            String::new()
        },
        thumbnail_url: if is_http_url(&thumbnail_url) {
            thumbnail_url
        } else {
            String::new()
        },
        fields,
    })
}

/// 埋め込みビルダーの設定（`settings` の正規化結果）。
/// templates は Python の dict と同じく挿入順を保つため Vec で持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbedSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub templates: Vec<(String, EmbedSpec)>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// テンプレートは先頭5件だけを見て、正規化できるものだけを残す。
/// 名前は空白を除いて空でなければ採用し、30文字まで。
pub fn settings(raw: &Json) -> EmbedSettings {
    let mut templates: Vec<(String, EmbedSpec)> = Vec::new();
    if let Some(Json::Obj(pairs)) = raw.get("templates") {
        for (name, spec) in pairs.iter().take(MAX_TEMPLATES) {
            let cleaned = match clean_spec(spec) {
                Some(c) => c,
                None => continue,
            };
            if name.trim().is_empty() {
                continue;
            }
            let key = truncate_chars(name, 30);
            if let Some(slot) = templates.iter_mut().find(|(k, _)| *k == key) {
                slot.1 = cleaned;
            } else {
                templates.push((key, cleaned));
            }
        }
    }
    EmbedSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int()),
        templates,
    }
}

/// 追加要素のミニ記法の解析結果（`parse_extra_lines`）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExtraLines {
    pub image_url: String,
    pub thumbnail_url: String,
    pub fields: Vec<EmbedField>,
}

/// `parse_extra_lines`: 「画像: <URL> / サムネ: <URL> /
/// F: <見出し> | <内容> (| inline)」のミニ記法を解析する。
pub fn parse_extra_lines(text: &str) -> ExtraLines {
    let mut extra = ExtraLines::default();
    for line in text.split('\n') {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = strip_any_prefix(line, &["画像:", "画像："]) {
            extra.image_url = rest.trim().to_string();
        } else if let Some(rest) = strip_any_prefix(line, &["サムネ:", "サムネ："]) {
            extra.thumbnail_url = rest.trim().to_string();
        } else if let Some(rest) = strip_any_prefix(line, &["F:", "F："]) {
            let parts: Vec<&str> = rest.split('|').map(|p| p.trim()).collect();
            if parts.len() >= 2 && !parts[0].is_empty() && !parts[1].is_empty() {
                extra.fields.push(EmbedField {
                    name: truncate_chars(parts[0], 256),
                    value: truncate_chars(parts[1], 1024),
                    inline: parts.len() >= 3
                        && (parts[2].to_lowercase() == "inline" || parts[2] == "横並び"),
                });
            }
        }
    }
    extra.fields.truncate(MAX_FIELDS);
    extra
}

fn strip_any_prefix<'a>(line: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    for prefix in prefixes {
        if let Some(rest) = line.strip_prefix(prefix) {
            return Some(rest);
        }
    }
    None
}

/// 組み立て済み Embed の表示データ（`build_embed_from_spec`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltEmbed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: i64,
    pub footer: Option<String>,
    pub image_url: Option<String>,
    pub thumbnail_url: Option<String>,
    pub fields: Vec<EmbedField>,
    /// discord.py の `len(embed)` と同じ数え方の合計文字数。
    pub total_chars: usize,
}

/// `build_embed_from_spec`: スペックから Embed を組み立てる。
/// URL 形式が不正、または合計が6000文字を超えたら Err（文言は Python 版どおり）。
pub fn build_embed(spec: &EmbedSpec) -> Result<BuiltEmbed, String> {
    for (url, label) in [
        (&spec.image_url, "画像URL"),
        (&spec.thumbnail_url, "サムネイルURL"),
    ] {
        if !url.is_empty() && !is_http_url(url) {
            return Err(format!("{}は http/https のURLで指定してください。", label));
        }
    }
    let title = truncate_chars(&spec.title, 256);
    let description = truncate_chars(&spec.description, 4000);
    let footer = spec.footer.trim();
    let built = BuiltEmbed {
        title: if title.is_empty() { None } else { Some(title) },
        description: if description.is_empty() {
            None
        } else {
            Some(description)
        },
        color: spec.color.unwrap_or(DEFAULT_COLOR),
        footer: if footer.is_empty() {
            None
        } else {
            Some(truncate_chars(footer, 2048))
        },
        image_url: if spec.image_url.is_empty() {
            None
        } else {
            Some(spec.image_url.clone())
        },
        thumbnail_url: if spec.thumbnail_url.is_empty() {
            None
        } else {
            Some(spec.thumbnail_url.clone())
        },
        fields: spec.fields.clone(),
        total_chars: 0,
    };
    let total = built.title.as_deref().unwrap_or("").chars().count()
        + built.description.as_deref().unwrap_or("").chars().count()
        + built.footer.as_deref().unwrap_or("").chars().count()
        + built
            .fields
            .iter()
            .map(|f| f.name.chars().count() + f.value.chars().count())
            .sum::<usize>();
    if total > MAX_EMBED_TOTAL {
        return Err(format!(
            "Embedの合計が6000文字を超えています（{}文字）。",
            total
        ));
    }
    Ok(BuiltEmbed {
        total_chars: total,
        ..built
    })
}

/// テンプレート名の一覧（設定画面表示用）。
pub fn template_names(settings: &EmbedSettings) -> Vec<String> {
    settings.templates.iter().map(|(k, _)| k.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    fn json_str(s: &str) -> Json {
        Json::Str(s.to_string())
    }

    #[test]
    fn parse_color_matches_oracle() {
        assert_eq!(parse_color(&json_str("#FF0000")), Ok(Some(16711680)));
        assert_eq!(parse_color(&json_str("00ff00")), Ok(Some(65280)));
        assert_eq!(parse_color(&json_str(" #123456 ")), Ok(Some(1193046)));
        assert_eq!(parse_color(&json_str("")), Ok(None));
        for bad in ["red", "#12345", "#1234567", "gggggg"] {
            assert_eq!(
                parse_color(&json_str(bad)),
                Err("invalid color".to_string())
            );
        }
    }

    #[test]
    fn clean_spec_matches_oracle() {
        let raw = obj(vec![
            ("title", json_str("T")),
            ("description", json_str("D")),
            ("color", json_str("#FF0000")),
            ("footer", json_str("F")),
            ("image_url", json_str("https://example.com/a.png")),
            ("thumbnail_url", json_str("ftp://x")),
            (
                "fields",
                Json::Arr(vec![
                    obj(vec![
                        ("name", json_str("n")),
                        ("value", json_str("v")),
                        ("inline", Json::Bool(true)),
                    ]),
                    obj(vec![("name", json_str("")), ("value", json_str("v"))]),
                    obj(vec![("name", json_str("n2"))]),
                    json_str("junk"),
                ]),
            ),
        ]);
        let spec = clean_spec(&raw).unwrap();
        assert_eq!(spec.title, "T");
        assert_eq!(spec.description, "D");
        assert_eq!(spec.color, Some(16711680));
        assert_eq!(spec.footer, "F");
        assert_eq!(spec.image_url, "https://example.com/a.png");
        assert_eq!(spec.thumbnail_url, "");
        assert_eq!(
            spec.fields,
            vec![EmbedField {
                name: "n".into(),
                value: "v".into(),
                inline: true
            }]
        );
        assert_eq!(
            clean_spec(&obj(vec![
                ("title", json_str("")),
                ("description", json_str("")),
            ])),
            None
        );
        assert_eq!(clean_spec(&json_str("x")), None);
        // 不正な色は None に倒れる
        let spec = clean_spec(&obj(vec![
            ("title", json_str("T")),
            ("color", json_str("red")),
        ]))
        .unwrap();
        assert_eq!(spec.color, None);
    }

    #[test]
    fn extra_lines_matches_oracle() {
        let extra = parse_extra_lines(
            "画像: https://a.com/i.png\nサムネ：https://a.com/t.png\nF: 見出し | 内容\nF: a | b | inline\nF: only\n\ntext",
        );
        assert_eq!(extra.image_url, "https://a.com/i.png");
        assert_eq!(extra.thumbnail_url, "https://a.com/t.png");
        assert_eq!(
            extra.fields,
            vec![
                EmbedField {
                    name: "見出し".into(),
                    value: "内容".into(),
                    inline: false
                },
                EmbedField {
                    name: "a".into(),
                    value: "b".into(),
                    inline: true
                },
            ]
        );
    }

    #[test]
    fn settings_templates_match_oracle() {
        let raw = obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(31)),
            (
                "templates",
                obj(vec![
                    ("tpl1", obj(vec![("title", json_str("T"))])),
                    ("  ", obj(vec![("title", json_str("T"))])),
                    ("bad", obj(vec![("title", json_str(""))])),
                    (
                        "longnamexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
                        obj(vec![("description", json_str("D"))]),
                    ),
                ]),
            ),
        ]);
        let s = settings(&raw);
        assert!(s.enabled);
        assert_eq!(s.channel_id, Some(31));
        assert_eq!(
            template_names(&s),
            vec![
                "tpl1".to_string(),
                "longnamexxxxxxxxxxxxxxxxxxxxxx".to_string()
            ]
        );
    }

    #[test]
    fn build_embed_matches_oracle() {
        let spec = EmbedSpec {
            title: "T".into(),
            description: "D".into(),
            color: Some(0xFF0000),
            footer: "F".into(),
            image_url: "https://example.com/a.png".into(),
            thumbnail_url: String::new(),
            fields: vec![EmbedField {
                name: "n".into(),
                value: "v".into(),
                inline: false,
            }],
        };
        let built = build_embed(&spec).unwrap();
        assert_eq!(built.title.as_deref(), Some("T"));
        assert_eq!(built.description.as_deref(), Some("D"));
        assert_eq!(built.color, 16711680);
        assert_eq!(built.footer.as_deref(), Some("F"));
        assert_eq!(
            built.image_url.as_deref(),
            Some("https://example.com/a.png")
        );
        assert_eq!(built.thumbnail_url, None);
        assert_eq!(built.total_chars, 5);

        let bad = EmbedSpec {
            image_url: "notaurl".into(),
            ..spec.clone()
        };
        assert_eq!(
            build_embed(&bad),
            Err("画像URLは http/https のURLで指定してください。".to_string())
        );
        let too_long = EmbedSpec {
            title: String::new(),
            description: "x".repeat(4000),
            footer: "y".repeat(2048),
            image_url: String::new(),
            fields: vec![],
            ..spec.clone()
        };
        assert_eq!(
            build_embed(&too_long),
            Err("Embedの合計が6000文字を超えています（6048文字）。".to_string())
        );
    }
}
