//! Starboard の純粋ロジック。
//! 元: core/support/server_assist/features/starboard.py
//!
//! 設定の正規化、リアクション数の数え方（自分票の除外）、転載 Embed 用の
//! 表示データの組み立てを移植する。KVStore への実保存と転載の実送信は対象外。
//!
//! Python 版との差分:
//! - channel_id は `isinstance(v, int)` 判定（bool も通る）のため
//!   `as_int_loose` で再現する。
//! - threshold は Python の `int()` 変換（文字列・小数・bool も受ける）を
//!   `py_int` で再現する。

use super::{setting_bool, truncate_chars, Json};

pub const KEY: &str = "starboard";
pub const LABEL: &str = "Starboard";
pub const DESCRIPTION: &str =
    "リアクションが集まったメッセージを、Starboardチャンネルへ転載します。";
pub const ORDER: u32 = 30;

pub const DEFAULT_EMOJI: &str = "⭐";
pub const EMOJIS: [&str; 6] = ["⭐", "🌟", "✨", "❤️", "🔥", "👀"];
pub const MAX_DESCRIPTION: usize = 1800;

/// Python の `int(v)`（失敗したら None）。文字列は前後の空白を許し、
/// 小数は 0 方向へ切り捨てる。
pub(crate) fn py_int(value: &Json) -> Option<i64> {
    match value {
        Json::Int(n) => Some(*n),
        Json::Bool(b) => Some(*b as i64),
        Json::Num(n) => {
            if n.is_finite() {
                Some(*n as i64)
            } else {
                None
            }
        }
        Json::Str(s) => parse_py_int(s),
        _ => None,
    }
}

/// Python の `int(str)`: 空白を挟んだ符号付き整数（アンダースコア区切りと
/// 全角数字も受ける）。
pub(crate) fn parse_py_int(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut normalized = String::new();
    for ch in trimmed.chars() {
        match ch {
            '０'..='９' => normalized.push((b'0' + (ch as u32 - '０' as u32) as u8) as char),
            '_' => normalized.push('_'),
            _ => normalized.push(ch),
        }
    }
    // アンダースコアは数字の間に1つだけ挟める
    let body = normalized.as_str();
    let digits_part = body
        .strip_prefix('+')
        .or_else(|| body.strip_prefix('-'))
        .unwrap_or(body);
    if digits_part.is_empty()
        || digits_part.starts_with('_')
        || digits_part.ends_with('_')
        || digits_part.contains("__")
    {
        return None;
    }
    let cleaned: String = normalized.chars().filter(|c| *c != '_').collect();
    cleaned.parse::<i64>().ok()
}

/// Starboard の設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarboardSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub emoji: String,
    pub threshold: i64,
    pub allow_self: bool,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// threshold は int 化できなければ 3、1〜10 に丸める。
/// emoji は文字列でなければ（空白だけでも）既定の ⭐、64文字まで。
pub fn settings(raw: &Json) -> StarboardSettings {
    let threshold = raw
        .get("threshold")
        .and_then(py_int)
        .unwrap_or(3)
        .clamp(1, 10);
    let emoji = match raw.get("emoji") {
        Some(Json::Str(s)) if !s.trim().is_empty() => truncate_chars(s, 64),
        _ => DEFAULT_EMOJI.to_string(),
    };
    StarboardSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int_loose()),
        emoji,
        threshold,
        allow_self: setting_bool(raw, "allow_self"),
    }
}

/// エントリの保存キー（`_entry_key`）。
pub fn entry_key(guild_id: i64, message_id: i64) -> String {
    format!("{}:{}", guild_id, message_id)
}

/// `_reaction_count`: 対象絵文字のリアクション数。
/// `reaction_total` は Discord 側の count（数値化できなければ None → 0）。
/// allow_self でなければ投稿者本人の票を除く。`reactor_ids` は票を入れた
/// ユーザー ID の列挙結果で、None は列挙に失敗した場合（総数をそのまま使う）。
pub fn reaction_count(
    reaction_total: Option<i64>,
    allow_self: bool,
    author_id: Option<i64>,
    reactor_ids: Option<&[Option<i64>]>,
) -> i64 {
    let total = match reaction_total {
        Some(total) => total,
        None => return 0,
    };
    if allow_self {
        return total;
    }
    match reactor_ids {
        None => total,
        Some(ids) => ids.iter().filter(|id| **id != author_id).count() as i64,
    }
}

/// 転載 Embed の表示データ（`build_board_embed`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardEmbed {
    pub description: String,
    pub author_name: String,
    pub author_icon: Option<String>,
    /// 「元メッセージ」フィールド（ジャンプ URL がある場合のみ）。
    pub source_field: Option<String>,
    pub image_url: Option<String>,
    pub footer: String,
}

/// `build_board_embed`: 転載先に表示する内容を組み立てる。
/// `attachments` は (content_type, url) の列。
#[allow(clippy::too_many_arguments)]
pub fn board_embed(
    content: &str,
    author_display_name: Option<&str>,
    author_name: Option<&str>,
    author_icon: Option<&str>,
    channel_name: &str,
    jump_url: Option<&str>,
    attachments: &[(String, String)],
    count: i64,
    emoji: &str,
) -> BoardEmbed {
    let trimmed = content.trim();
    let description = if trimmed.is_empty() {
        "*本文なし（添付ファイルのみ）*".to_string()
    } else {
        truncate_chars(trimmed, MAX_DESCRIPTION)
    };
    let name = match author_display_name {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => author_name.unwrap_or("メンバー").to_string(),
    };
    let source_field = jump_url.map(|url| format!("[#{} へ飛ぶ]({})", channel_name, url));
    let image_url = attachments
        .iter()
        .find(|(content_type, _)| content_type.starts_with("image/"))
        .map(|(_, url)| url.clone());
    BoardEmbed {
        description,
        author_name: name,
        author_icon: author_icon.map(|s| s.to_string()),
        source_field,
        image_url,
        footer: format!("{} {}", emoji, count),
    }
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn settings_default_matches_oracle() {
        let s = settings(&obj(vec![]));
        assert_eq!(
            s,
            StarboardSettings {
                enabled: false,
                channel_id: None,
                emoji: "⭐".into(),
                threshold: 3,
                allow_self: false,
            }
        );
    }

    #[test]
    fn settings_variants_match_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(9)),
            ("emoji", Json::Str("🔥".into())),
            ("threshold", Json::Str("5".into())),
            ("allow_self", Json::Bool(true)),
        ]));
        assert_eq!(s.threshold, 5);
        assert_eq!(s.emoji, "🔥");
        assert!(s.allow_self);

        // 0 は下限 1 に、空白 emoji は既定に
        let s = settings(&obj(vec![
            ("threshold", Json::Int(0)),
            ("emoji", Json::Str("  ".into())),
        ]));
        assert_eq!(s.threshold, 1);
        assert_eq!(s.emoji, "⭐");

        // 99 は上限 10 に、非文字列 emoji は既定に
        let s = settings(&obj(vec![
            ("threshold", Json::Int(99)),
            ("emoji", Json::Int(123)),
        ]));
        assert_eq!(s.threshold, 10);
        assert_eq!(s.emoji, "⭐");

        // 変換できない threshold は 3、長い emoji は64文字に切る
        let s = settings(&obj(vec![
            ("threshold", Json::Str("abc".into())),
            ("emoji", Json::Str("x".repeat(100))),
        ]));
        assert_eq!(s.threshold, 3);
        assert_eq!(s.emoji.chars().count(), 64);

        // 小数 threshold は int() で切り捨て
        let s = settings(&obj(vec![("threshold", Json::Num(3.9))]));
        assert_eq!(s.threshold, 3);
    }

    #[test]
    fn entry_key_and_emojis() {
        assert_eq!(entry_key(11, 22), "11:22");
        assert_eq!(EMOJIS, ["⭐", "🌟", "✨", "❤️", "🔥", "👀"]);
    }

    #[test]
    fn reaction_count_rules() {
        // 数値化できない count は 0
        assert_eq!(reaction_count(None, true, Some(1), None), 0);
        // allow_self なら総数そのまま
        assert_eq!(reaction_count(Some(5), true, Some(1), None), 5);
        // 列挙失敗時は総数
        assert_eq!(reaction_count(Some(5), false, Some(1), None), 5);
        // 投稿者本人を除く
        assert_eq!(
            reaction_count(Some(5), false, Some(1), Some(&[Some(1), Some(2), Some(3)])),
            2
        );
        // 投稿者 ID が不明なら全員数える
        assert_eq!(
            reaction_count(Some(2), false, None, Some(&[Some(1), None])),
            1
        );
    }

    #[test]
    fn board_embed_builds() {
        let e = board_embed(
            "  こんにちは  ",
            Some("表示名"),
            Some("名前"),
            Some("https://icon"),
            "雑談",
            Some("https://jump"),
            &[
                ("video/mp4".into(), "https://v".into()),
                ("image/png".into(), "https://img".into()),
            ],
            7,
            "⭐",
        );
        assert_eq!(e.description, "こんにちは");
        assert_eq!(e.author_name, "表示名");
        assert_eq!(e.author_icon.as_deref(), Some("https://icon"));
        assert_eq!(
            e.source_field.as_deref(),
            Some("[#雑談 へ飛ぶ](https://jump)")
        );
        assert_eq!(e.image_url.as_deref(), Some("https://img"));
        assert_eq!(e.footer, "⭐ 7");

        let e = board_embed("", None, None, None, "雑談", None, &[], 3, "🔥");
        assert_eq!(e.description, "*本文なし（添付ファイルのみ）*");
        assert_eq!(e.author_name, "メンバー");
        assert_eq!(e.source_field, None);
        assert_eq!(e.image_url, None);
    }

    #[test]
    fn py_int_parses() {
        assert_eq!(py_int(&Json::Str(" 42 ".into())), Some(42));
        assert_eq!(py_int(&Json::Str("-3".into())), Some(-3));
        assert_eq!(py_int(&Json::Str("1_0".into())), Some(10));
        assert_eq!(py_int(&Json::Str("４２".into())), Some(42));
        assert_eq!(py_int(&Json::Str("3.5".into())), None);
        assert_eq!(py_int(&Json::Bool(true)), Some(1));
        assert_eq!(py_int(&Json::Num(-2.9)), Some(-2));
    }
}
