//! 自動スレッドの純粋ロジック。
//! 元: core/support/server_assist/features/autothread.py
//!
//! 設定の正規化（アーカイブ時間の選択肢検証）、スレッド名の生成、
//! 対象メッセージの判定を移植する。既読管理は共有の `SeenSet`
//! （上限は SEEN_LIMIT）を使う。スレッドの実作成と設定パネルは対象外。
//!
//! Python 版との差分:
//! - アーカイブ時間は Python 版が dict のキー一致で判定するため、
//!   float の 1440.0 も 1440 として通る。その値だけ i64 に寄せて再現する。
//! - スレッド名の行分割は `str.splitlines()` ではなく Rust の `lines()`。

use super::{setting_bool, truncate_chars, Json, SeenSet};

pub const KEY: &str = "autothread";
pub const LABEL: &str = "自動スレッド";
pub const DESCRIPTION: &str = "指定したチャンネルの各メッセージにスレッドを作ります。";
pub const ORDER: u32 = 80;

/// アーカイブ時間の選択肢（分 → 表示名、定義順）。
pub const ARCHIVE_CHOICES: [(i64, &str); 4] = [
    (60, "1時間"),
    (1440, "1日"),
    (4320, "3日"),
    (10080, "1週間"),
];
pub const DEFAULT_ARCHIVE: i64 = 1440;
pub const SEEN_LIMIT: usize = 1000;
pub const MAX_PENDING_TASKS: usize = 100;

/// 自動スレッド用の既読セットを作る。
pub fn new_seen_set() -> SeenSet {
    SeenSet::new(SEEN_LIMIT)
}

/// 自動スレッドの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoThreadSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub archive_minutes: i64,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// archive_minutes は選択肢にある値だけを通し、それ以外は既定値。
pub fn settings(raw: &Json) -> AutoThreadSettings {
    let archive_minutes = match raw.get("archive_minutes") {
        Some(Json::Int(value)) if ARCHIVE_CHOICES.iter().any(|(m, _)| m == value) => *value,
        Some(Json::Num(value))
            if value.fract() == 0.0 && ARCHIVE_CHOICES.iter().any(|(m, _)| *m as f64 == *value) =>
        {
            *value as i64
        }
        _ => DEFAULT_ARCHIVE,
    };
    AutoThreadSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int()),
        archive_minutes,
    }
}

/// アーカイブ時間の表示名（選択肢に無ければ数値をそのまま文字列化）。
pub fn archive_label(minutes: i64) -> String {
    ARCHIVE_CHOICES
        .iter()
        .find(|(value, _)| *value == minutes)
        .map(|(_, label)| label.to_string())
        .unwrap_or_else(|| minutes.to_string())
}

/// `_thread_name`: 本文の先頭行をスレッド名にする（100文字まで）。
/// 本文が空なら「新しいスレッド」。
pub fn thread_name(content: &str) -> String {
    let trimmed = content.trim();
    let first_line = if trimmed.is_empty() {
        ""
    } else {
        trimmed.lines().next().unwrap_or("").trim()
    };
    let name = if first_line.is_empty() {
        "新しいスレッド"
    } else {
        first_line
    };
    truncate_chars(name, 100)
}

/// `on_message` の対象判定（既読チェックとタスク上限は配線側）。
/// `can_create_public_threads` は Bot の権限で、取得できない場合は
/// None（Python 版はそのまま続行する）。
pub fn should_thread(
    settings: &AutoThreadSettings,
    author_is_bot: bool,
    channel_id: i64,
    can_create_public_threads: Option<bool>,
    already_has_thread: bool,
) -> bool {
    if !settings.enabled || settings.channel_id.is_none() {
        return false;
    }
    if author_is_bot {
        return false;
    }
    if settings.channel_id != Some(channel_id) {
        return false;
    }
    if can_create_public_threads == Some(false) {
        return false;
    }
    !already_has_thread
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn archive_choices_match_oracle() {
        assert_eq!(
            ARCHIVE_CHOICES,
            [
                (60, "1時間"),
                (1440, "1日"),
                (4320, "3日"),
                (10080, "1週間")
            ]
        );
        assert_eq!(archive_label(60), "1時間");
        assert_eq!(archive_label(999), "999");
    }

    #[test]
    fn settings_matches_oracle() {
        let cases: Vec<(Json, i64)> = vec![
            (Json::Int(60), 60),
            (Json::Int(999), DEFAULT_ARCHIVE),
            (Json::Num(1440.0), 1440),
            (Json::Bool(true), DEFAULT_ARCHIVE),
            (Json::Str("1440".into()), DEFAULT_ARCHIVE),
        ];
        for (value, expected) in cases {
            let s = settings(&obj(vec![("archive_minutes", value)]));
            assert_eq!(s.archive_minutes, expected);
            assert_eq!(s.channel_id, None);
            assert!(!s.enabled);
        }
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(42)),
            ("archive_minutes", Json::Int(4320)),
        ]));
        assert_eq!(
            s,
            AutoThreadSettings {
                enabled: true,
                channel_id: Some(42),
                archive_minutes: 4320
            }
        );
    }

    #[test]
    fn thread_name_matches_oracle() {
        assert_eq!(thread_name("hello\nworld"), "hello");
        assert_eq!(thread_name("  "), "新しいスレッド");
        assert_eq!(thread_name(""), "新しいスレッド");
        assert_eq!(thread_name("  先頭の行  \n次"), "先頭の行");
        assert_eq!(thread_name(&"x".repeat(150)), "x".repeat(100));
        assert_eq!(thread_name("\n\nabc"), "abc");
    }

    #[test]
    fn thread_gate() {
        let s = AutoThreadSettings {
            enabled: true,
            channel_id: Some(10),
            archive_minutes: DEFAULT_ARCHIVE,
        };
        assert!(should_thread(&s, false, 10, None, false));
        assert!(should_thread(&s, false, 10, Some(true), false));
        assert!(!should_thread(&s, false, 10, Some(false), false));
        assert!(!should_thread(&s, false, 10, None, true));
        assert!(!should_thread(&s, true, 10, None, false));
        assert!(!should_thread(&s, false, 11, None, false));
    }
}
