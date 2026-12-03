//! 自動リアクションの純粋ロジック。
//! 元: core/support/server_assist/features/autoreact.py
//!
//! 設定の正規化、絵文字入力のパース、対象メッセージの判定を移植する。
//! 既読管理は共有の `SeenSet`（上限は SEEN_LIMIT）を使う。リアクションの
//! 実付与（バックグラウンドタスク）と設定パネルは対象外。
//!
//! Python 版との差分:
//! - `parse_emojis` の入力は Python 版が `str(value or "")` と何でも
//!   文字列化するが、Rust 版は文字列で受ける（数値等は呼び出し側で
//!   文字列化する）。

use super::{setting_bool, truncate_chars, Json, SeenSet};

pub const KEY: &str = "autoreact";
pub const LABEL: &str = "自動リアクション";
pub const DESCRIPTION: &str = "指定チャンネルのメッセージに自動でリアクションを付けます。";
pub const ORDER: u32 = 110;

pub const MAX_EMOJIS: usize = 10;
pub const SEEN_LIMIT: usize = 1000;
pub const MAX_TASKS: usize = 100;

/// 自動リアクション用の既読セットを作る。
pub fn new_seen_set() -> SeenSet {
    SeenSet::new(SEEN_LIMIT)
}

/// 自動リアクションの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoReactSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub emojis: Vec<String>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// emojis は文字列だけを残し、前後の空白を落として重複を除き、
/// MAX_EMOJIS 件まで。channel_id は `as_int`（bool を除く整数）。
pub fn settings(raw: &Json) -> AutoReactSettings {
    let mut cleaned: Vec<String> = Vec::new();
    if let Some(Json::Arr(values)) = raw.get("emojis") {
        for value in values {
            if let Json::Str(emoji) = value {
                let stripped = emoji.trim();
                if !stripped.is_empty() && !cleaned.iter().any(|e| e == stripped) {
                    cleaned.push(stripped.to_string());
                }
            }
        }
    }
    cleaned.truncate(MAX_EMOJIS);
    AutoReactSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int()),
        emojis: cleaned,
    }
}

/// `parse_emojis`: カンマ・読点・改行で区切った絵文字入力を解釈する。
/// 各トークンは前後の空白を落とし、重複を除いて 100 文字に切り捨て、
/// MAX_EMOJIS 件まで。
/// 注意: Python 版は重複判定を切り捨て前のトークンで行うため、
/// 100 文字を超える部分だけが異なるトークンは別物として残り、
/// 切り捨て後に同じ文字列が重複し得る。その癖まで再現する。
pub fn parse_emojis(value: &str) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for token in value.split([',', '、', '\n']) {
        let token = token.trim();
        if !token.is_empty() && !result.iter().any(|e| e == token) {
            result.push(truncate_chars(token, 100));
        }
    }
    result.truncate(MAX_EMOJIS);
    result
}

/// `on_message` の対象判定（既読チェックとタスク上限は配線側）。
/// `permissions` は Bot の (read_message_history, add_reactions) で、
/// 取得できない・例外の場合は None（Python 版はそのまま続行する）。
pub fn should_react(
    settings: &AutoReactSettings,
    author_is_bot: bool,
    channel_id: i64,
    permissions: Option<(bool, bool)>,
) -> bool {
    if !settings.enabled || settings.channel_id.is_none() || settings.emojis.is_empty() {
        return false;
    }
    if author_is_bot {
        return false;
    }
    if settings.channel_id != Some(channel_id) {
        return false;
    }
    if let Some((read_history, add_reactions)) = permissions {
        if !read_history || !add_reactions {
            return false;
        }
    }
    true
}

/// 有効化の前提（トグルの require）: チャンネルとリアクションが
/// 両方設定されていること。
pub fn enable_blocker(settings: &AutoReactSettings) -> Option<&'static str> {
    if settings.channel_id.is_none() || settings.emojis.is_empty() {
        Some("先にチャンネルとリアクションを設定してください。")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(777)),
            (
                "emojis",
                Json::Arr(vec![
                    Json::Str(" 👍 ".into()),
                    Json::Str(String::new()),
                    Json::Str("👍".into()),
                    Json::Str("🎉".into()),
                    Json::Int(5),
                    Json::Str("  ".into()),
                ]),
            ),
        ]));
        assert_eq!(
            s,
            AutoReactSettings {
                enabled: true,
                channel_id: Some(777),
                emojis: vec!["👍".to_string(), "🎉".to_string()]
            }
        );
        let many: Vec<Json> = (0..15).map(|i| Json::Str(format!("e{}", i))).collect();
        let s = settings(&obj(vec![
            ("channel_id", Json::Bool(true)),
            ("emojis", Json::Arr(many)),
        ]));
        assert_eq!(s.channel_id, None);
        assert_eq!(s.emojis.len(), MAX_EMOJIS);
        assert_eq!(s.emojis[9], "e9");
    }

    #[test]
    fn parse_emojis_matches_oracle() {
        assert_eq!(parse_emojis("👍, 🎉"), vec!["👍", "🎉"]);
        assert_eq!(parse_emojis("👍、🎉\n😀"), vec!["👍", "🎉", "😀"]);
        assert_eq!(parse_emojis("👍,👍, 🎉"), vec!["👍", "🎉"]);
        assert_eq!(parse_emojis(""), Vec::<String>::new());
        assert_eq!(parse_emojis(&"x".repeat(150)), vec!["x".repeat(100)]);
        let joined = (0..12)
            .map(|i| format!("e{}", i))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(parse_emojis(&joined).len(), MAX_EMOJIS);
        assert_eq!(parse_emojis("123"), vec!["123"]);
        // 切り捨て前で重複判定するため、100文字目以降だけ違うトークンは両方残る
        let a = format!("{}{}", "a".repeat(100), "b".repeat(50));
        let b = format!("{}{}", "a".repeat(100), "c".repeat(50));
        assert_eq!(
            parse_emojis(&format!("{},{}", a, b)),
            vec!["a".repeat(100), "a".repeat(100)]
        );
    }

    #[test]
    fn react_gate() {
        let s = AutoReactSettings {
            enabled: true,
            channel_id: Some(10),
            emojis: vec!["👍".into()],
        };
        assert!(should_react(&s, false, 10, None));
        assert!(should_react(&s, false, 10, Some((true, true))));
        assert!(!should_react(&s, false, 10, Some((false, true))));
        assert!(!should_react(&s, false, 10, Some((true, false))));
        assert!(!should_react(&s, true, 10, None));
        assert!(!should_react(&s, false, 11, None));
        let off = AutoReactSettings {
            enabled: false,
            ..s.clone()
        };
        assert!(!should_react(&off, false, 10, None));
        assert_eq!(enable_blocker(&s), None);
        let empty = AutoReactSettings {
            emojis: vec![],
            ..s
        };
        assert_eq!(
            enable_blocker(&empty),
            Some("先にチャンネルとリアクションを設定してください。")
        );
    }
}
