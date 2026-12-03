//! AutoMod の純粋ロジック。
//! 元: core/support/server_assist/features/automod.py
//!
//! 設定の正規化、単一メッセージの違反判定（招待/リンク/メンション/大文字）、
//! 連投・重複の検知、チャンネル横断のコピペ荒らし検知を移植する。
//! メッセージの実削除・タイムアウト・ログ送信は対象外。
//!
//! Python 版との差分:
//! - log_channel_id は `isinstance(v, int)` 判定（bool も通る）のため
//!   `as_int_loose` で再現する。各数値は Python の `int()` 変換を
//!   starboard の `py_int` で再現する。
//! - 招待/リンクの正規表現は依存追加を避けるため手続き的に再現する
//!   （INVITE_RE / LINK_RE と等価な部分文字列判定）。
//! - 検知状態は Python 版のモジュール global の代わりに構造体で持つ。
//!   時刻は Python 版が `time.monotonic()` を内部で読むため、
//!   ここでは呼び出し側が渡す単調時刻で判定する。
//! - 本文の正規化は `" ".join(text.split()).lower()` を
//!   split_whitespace + to_lowercase で近似する（Python の lower と
//!   Rust の to_lowercase は一部の文字で結果が異なり得る）。

use super::starboard::py_int;
use super::{setting_bool, Json};
use std::collections::{HashMap, VecDeque};

pub const KEY: &str = "automod";
pub const LABEL: &str = "AutoMod";
pub const DESCRIPTION: &str =
    "招待リンク・外部リンク・メンションスパム・大文字スパム・連投・チャンネル横断のコピペ荒らしを自動削除します。";
pub const ORDER: u32 = 70;

pub const TIMEOUT_CHOICES: [i64; 5] = [0, 1, 5, 10, 60];

pub const SPAM_WINDOW_SECONDS: f64 = 10.0;
pub const SPAM_DUP_WINDOW_SECONDS: f64 = 60.0;
pub const SPAM_DUP_COUNT: usize = 3;
pub const SPAM_COUNT_CHOICES: [i64; 4] = [0, 3, 5, 8];

pub const CROSS_WINDOW_SECONDS: f64 = 60.0;
pub const CROSS_MIN_TEXT_LENGTH: usize = 5;
pub const CROSS_COUNT_CHOICES: [i64; 3] = [0, 3, 5];
pub const RAID_USER_CHOICES: [i64; 4] = [0, 3, 5, 10];

/// 検知状態の掃除を始めるエントリ数の目安（Python 版の `len(...) > 5000`）。
const STATE_CLEANUP_THRESHOLD: usize = 5000;

/// AutoMod の設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoModSettings {
    pub enabled: bool,
    pub log_channel_id: Option<i64>,
    pub block_invites: bool,
    pub block_links: bool,
    pub max_mentions: i64,
    pub caps_percent: i64,
    pub timeout_minutes: i64,
    pub spam_count: i64,
    pub cross_count: i64,
    pub raid_users: i64,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// 数値は int 化できなければ既定値、範囲外は丸める。
/// spam/cross/raid は候補以外の値を 0（無効）に倒す。
pub fn settings(raw: &Json) -> AutoModSettings {
    let int_or =
        |key: &str, default: i64| -> i64 { raw.get(key).and_then(py_int).unwrap_or(default) };
    let spam_count = int_or("spam_count", 0);
    let cross_count = int_or("cross_count", 0);
    let raid_users = int_or("raid_users", 0);
    AutoModSettings {
        enabled: setting_bool(raw, "enabled"),
        log_channel_id: raw.get("log_channel_id").and_then(|v| v.as_int_loose()),
        block_invites: setting_bool(raw, "block_invites"),
        block_links: setting_bool(raw, "block_links"),
        max_mentions: int_or("max_mentions", 5).clamp(0, 25),
        caps_percent: int_or("caps_percent", 70).clamp(0, 100),
        timeout_minutes: int_or("timeout_minutes", 0).clamp(0, 1440),
        spam_count: if SPAM_COUNT_CHOICES.contains(&spam_count) {
            spam_count
        } else {
            0
        },
        cross_count: if CROSS_COUNT_CHOICES.contains(&cross_count) {
            cross_count
        } else {
            0
        },
        raid_users: if RAID_USER_CHOICES.contains(&raid_users) {
            raid_users
        } else {
            0
        },
    }
}

/// 本文の正規化（空白を1つに畳んで小文字化）。
fn normalize_text(content: &str) -> String {
    content
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// ASCII 大文字小文字を区別しない部分文字列の検索開始位置。
fn find_case_insensitive(haystack: &[char], needle: &[char]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    (0..=haystack.len() - needle.len()).find(|&i| {
        haystack[i..i + needle.len()]
            .iter()
            .zip(needle.iter())
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    })
}

/// INVITE_RE: `discord(.app)?.(gg|com/invite)/[A-Za-z0-9-]+`（大文字小文字不問）。
fn contains_invite(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let discord: Vec<char> = "discord".chars().collect();
    let mut start = 0;
    while let Some(found) = find_case_insensitive(&chars[start..], &discord) {
        let i = start + found + discord.len();
        // (?:app)? の分岐: "app" があれば読み飛ばす（大文字小文字不問）
        let has_app = chars[i..]
            .iter()
            .take(3)
            .collect::<String>()
            .eq_ignore_ascii_case("app");
        let after_app = if has_app { i + 3 } else { i };
        if chars.get(after_app) == Some(&'.') {
            let rest = &chars[after_app + 1..];
            for prefix in ["gg/", "com/invite/"] {
                let prefix_chars: Vec<char> = prefix.chars().collect();
                let matches = rest.len() > prefix_chars.len()
                    && rest[..prefix_chars.len()]
                        .iter()
                        .zip(prefix_chars.iter())
                        .all(|(a, b)| a.eq_ignore_ascii_case(b));
                if matches {
                    let code_head = rest[prefix_chars.len()];
                    if code_head.is_ascii_alphanumeric() || code_head == '-' {
                        return true;
                    }
                }
            }
        }
        start += found + 1;
        if start >= chars.len() {
            break;
        }
    }
    false
}

/// LINK_RE: `(?:https?://|www\.)\S+`（大文字小文字不問）。
fn contains_link(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    for needle in ["https://", "http://", "www."] {
        let needle_chars: Vec<char> = needle.chars().collect();
        let mut start = 0;
        while let Some(found) = find_case_insensitive(&chars[start..], &needle_chars) {
            let after = start + found + needle_chars.len();
            if after < chars.len() && !chars[after].is_whitespace() {
                return true;
            }
            start += found + 1;
            if start >= chars.len() {
                break;
            }
        }
    }
    false
}

/// `detect_violation`: 単一メッセージの違反判定。違反理由を返す。
pub fn detect_violation(
    content: &str,
    mention_count: i64,
    settings: &AutoModSettings,
) -> Option<String> {
    if settings.block_invites && contains_invite(content) {
        return Some("招待リンク".to_string());
    }
    if settings.block_links && contains_link(content) {
        return Some("外部リンク".to_string());
    }
    let max_mentions = settings.max_mentions;
    if max_mentions != 0 && mention_count >= max_mentions {
        return Some(format!("メンションスパム（{}件）", mention_count));
    }
    let caps_percent = settings.caps_percent;
    let letters: Vec<char> = content.chars().filter(|c| c.is_alphabetic()).collect();
    if caps_percent != 0 && letters.len() >= 10 {
        let uppercase = letters.iter().filter(|c| c.is_uppercase()).count();
        if (uppercase as f64) * 100.0 / (letters.len() as f64) >= caps_percent as f64 {
            return Some(format!(
                "大文字スパム（{}%）",
                uppercase * 100 / letters.len()
            ));
        }
    }
    None
}

/// 連投・重複検知の状態（`_spam_events`）。
#[derive(Debug, Clone, Default)]
pub struct SpamTracker {
    events: HashMap<(i64, i64), VecDeque<(f64, String)>>,
}

impl SpamTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.events.clear();
    }

    /// `detect_spam`: 同一ユーザーの連投（10秒間に上限件数）と
    /// 重複メッセージ（60秒間に同一内容3回）を検知する。
    pub fn detect_spam(
        &mut self,
        content: &str,
        settings: &AutoModSettings,
        guild_id: i64,
        user_id: i64,
        now: f64,
    ) -> Option<String> {
        let limit = settings.spam_count;
        if limit == 0 {
            return None;
        }
        if self.events.len() > STATE_CLEANUP_THRESHOLD {
            self.events.retain(|_, events| {
                !events.is_empty()
                    && now - events.back().map(|(ts, _)| *ts).unwrap_or(0.0)
                        <= SPAM_DUP_WINDOW_SECONDS
            });
        }
        let events = self.events.entry((guild_id, user_id)).or_default();
        while let Some((ts, _)) = events.front() {
            if now - ts > SPAM_DUP_WINDOW_SECONDS {
                events.pop_front();
            } else {
                break;
            }
        }
        if events.len() >= 32 {
            events.pop_front();
        }
        let normalized = normalize_text(content);
        events.push_back((now, normalized.clone()));
        let recent = events
            .iter()
            .filter(|(ts, _)| now - ts <= SPAM_WINDOW_SECONDS)
            .count();
        if recent >= limit as usize {
            return Some(format!(
                "連投スパム（{}秒間に{}件）",
                SPAM_WINDOW_SECONDS as i64, recent
            ));
        }
        if !normalized.is_empty() {
            let duplicates = events
                .iter()
                .filter(|(ts, text)| text == &normalized && now - ts <= SPAM_DUP_WINDOW_SECONDS)
                .count();
            if duplicates >= SPAM_DUP_COUNT {
                return Some(format!("重複メッセージ（同一内容{}回）", duplicates));
            }
        }
        None
    }
}

/// 横断検知のイベント列: キーは (ユーザーID, 正規化本文)、
/// 値は (時刻, チャンネルID, ユーザーID) のキュー。
type CrossEvents = HashMap<(i64, String), VecDeque<(f64, i64, i64)>>;

/// チャンネル横断検知の状態（`_cross_events`）。
#[derive(Debug, Clone, Default)]
pub struct CrossSpamTracker {
    events: CrossEvents,
}

impl CrossSpamTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.events.clear();
    }

    /// `detect_cross_spam`: 同一本文の横断連投（同一ユーザーが複数
    /// チャンネルに上限件数）と、複数ユーザーによるコピペ荒らしを検知する。
    /// 発火したらその本文の記録はクリアする。
    pub fn detect_cross_spam(
        &mut self,
        content: &str,
        settings: &AutoModSettings,
        guild_id: i64,
        user_id: i64,
        channel_id: i64,
        now: f64,
    ) -> Option<String> {
        let cross_limit = settings.cross_count;
        let raid_limit = settings.raid_users;
        if cross_limit == 0 && raid_limit == 0 {
            return None;
        }
        let normalized = normalize_text(content);
        if normalized.chars().count() < CROSS_MIN_TEXT_LENGTH {
            return None;
        }
        if self.events.len() > STATE_CLEANUP_THRESHOLD {
            self.events.retain(|_, events| {
                !events.is_empty()
                    && now - events.back().map(|(ts, _, _)| *ts).unwrap_or(0.0)
                        <= CROSS_WINDOW_SECONDS
            });
        }
        let key = (guild_id, normalized);
        let events = self.events.entry(key.clone()).or_default();
        while let Some((ts, _, _)) = events.front() {
            if now - ts > CROSS_WINDOW_SECONDS {
                events.pop_front();
            } else {
                break;
            }
        }
        if events.len() >= 64 {
            events.pop_front();
        }
        events.push_back((now, user_id, channel_id));
        if cross_limit != 0 {
            let mine: Vec<(f64, i64)> = events
                .iter()
                .filter(|(_, uid, _)| *uid == user_id)
                .map(|(ts, _, ch)| (*ts, *ch))
                .collect();
            let channels: std::collections::HashSet<i64> = mine.iter().map(|(_, ch)| *ch).collect();
            if mine.len() >= cross_limit as usize && channels.len() >= 2 {
                self.events.remove(&key);
                return Some(format!(
                    "横断連投（{}チャンネルに同一内容{}件）",
                    channels.len(),
                    mine.len()
                ));
            }
        }
        if raid_limit != 0 {
            let users: std::collections::HashSet<i64> =
                events.iter().map(|(_, uid, _)| *uid).collect();
            if users.len() >= raid_limit as usize {
                self.events.remove(&key);
                return Some(format!("コピペ荒らし（同一内容を{}人が投稿）", users.len()));
            }
        }
        None
    }
}

/// `_exempt`: 判定を免除するか（DM・Bot・管理者・メッセージ管理）。
pub fn is_exempt(in_guild: bool, is_bot: bool, administrator: bool, manage_messages: bool) -> bool {
    if !in_guild || is_bot {
        return true;
    }
    administrator || manage_messages
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    fn settings_with(pairs: Vec<(&str, Json)>) -> AutoModSettings {
        settings(&obj(pairs))
    }

    #[test]
    fn settings_default_matches_oracle() {
        let s = settings(&obj(vec![]));
        assert_eq!(
            s,
            AutoModSettings {
                enabled: false,
                log_channel_id: None,
                block_invites: false,
                block_links: false,
                max_mentions: 5,
                caps_percent: 70,
                timeout_minutes: 0,
                spam_count: 0,
                cross_count: 0,
                raid_users: 0,
            }
        );
    }

    #[test]
    fn settings_mixed_matches_oracle() {
        let s = settings_with(vec![
            ("enabled", Json::Bool(true)),
            ("log_channel_id", Json::Int(3)),
            ("block_invites", Json::Int(1)),
            ("max_mentions", Json::Str("7".into())),
            ("caps_percent", Json::Int(150)),
            ("timeout_minutes", Json::Int(-5)),
            ("spam_count", Json::Int(5)),
            ("cross_count", Json::Int(3)),
            ("raid_users", Json::Int(7)), // 候補に無いので 0
        ]);
        assert!(s.enabled);
        assert_eq!(s.log_channel_id, Some(3));
        assert!(s.block_invites);
        assert!(!s.block_links);
        assert_eq!(s.max_mentions, 7);
        assert_eq!(s.caps_percent, 100);
        assert_eq!(s.timeout_minutes, 0);
        assert_eq!(s.spam_count, 5);
        assert_eq!(s.cross_count, 3);
        assert_eq!(s.raid_users, 0);

        let s = settings_with(vec![
            ("max_mentions", Json::Str("abc".into())),
            ("caps_percent", Json::Null),
            ("spam_count", Json::Int(4)),
        ]);
        assert_eq!(s.max_mentions, 5);
        assert_eq!(s.caps_percent, 70);
        assert_eq!(s.spam_count, 0);
    }

    fn violation_settings() -> AutoModSettings {
        AutoModSettings {
            enabled: true,
            log_channel_id: None,
            block_invites: true,
            block_links: true,
            max_mentions: 5,
            caps_percent: 70,
            timeout_minutes: 0,
            spam_count: 0,
            cross_count: 0,
            raid_users: 0,
        }
    }

    #[test]
    fn violation_matches_oracle() {
        let cur = violation_settings();
        assert_eq!(
            detect_violation("join discord.gg/abc-DEF123 now", 0, &cur).as_deref(),
            Some("招待リンク")
        );
        assert_eq!(
            detect_violation("discordapp.com/invite/xyz", 0, &cur).as_deref(),
            Some("招待リンク")
        );
        assert_eq!(
            detect_violation("DISCORD.GG/ABC", 0, &cur).as_deref(),
            Some("招待リンク")
        );
        assert_eq!(
            detect_violation("see https://example.com/x", 0, &cur).as_deref(),
            Some("外部リンク")
        );
        assert_eq!(
            detect_violation("see www.example.com", 0, &cur).as_deref(),
            Some("外部リンク")
        );
        assert_eq!(
            detect_violation("hi", 5, &cur).as_deref(),
            Some("メンションスパム（5件）")
        );
        assert_eq!(detect_violation("hi", 4, &cur), None);
        assert_eq!(
            detect_violation("ABCDEFGHIJ", 0, &cur).as_deref(),
            Some("大文字スパム（100%）")
        );
        assert_eq!(detect_violation("ABCDEfghij", 0, &cur), None);
        assert_eq!(detect_violation("ABC", 0, &cur), None);
        assert_eq!(
            detect_violation("ABCDEFGhij", 0, &cur).as_deref(),
            Some("大文字スパム（70%）")
        );
        assert_eq!(detect_violation("普通の文章です", 0, &cur), None);
        // 招待コードが無いものは対象外
        assert_eq!(detect_violation("discord.gg/", 0, &cur), None);
        let off = AutoModSettings {
            block_invites: false,
            block_links: false,
            max_mentions: 0,
            caps_percent: 0,
            ..violation_settings()
        };
        assert_eq!(detect_violation("discord.gg/abc", 0, &off), None);
    }

    #[test]
    fn spam_matches_oracle() {
        let cur = AutoModSettings {
            spam_count: 3,
            ..violation_settings()
        };
        let mut tracker = SpamTracker::new();
        let seq: Vec<Option<String>> = [100.0, 103.0, 105.0]
            .iter()
            .map(|t| tracker.detect_spam("hello", &cur, 1, 42, *t))
            .collect();
        assert_eq!(
            seq,
            vec![None, None, Some("連投スパム（10秒間に3件）".to_string())]
        );

        let mut tracker = SpamTracker::new();
        let seq: Vec<Option<String>> = [100.0, 120.0, 140.0]
            .iter()
            .map(|t| tracker.detect_spam("same text", &cur, 1, 42, *t))
            .collect();
        assert_eq!(
            seq,
            vec![
                None,
                None,
                Some("重複メッセージ（同一内容3回）".to_string())
            ]
        );

        // 異なる本文でも連投は検知する
        let mut tracker = SpamTracker::new();
        let seq: Vec<Option<String>> = (0..3)
            .map(|i| tracker.detect_spam(&format!("msg{}", i), &cur, 1, 42, 100.0 + i as f64))
            .collect();
        assert_eq!(seq[2].as_deref(), Some("連投スパム（10秒間に3件）"));

        // 無効時は常に None で状態も持たない
        let mut tracker = SpamTracker::new();
        let off = AutoModSettings {
            spam_count: 0,
            ..violation_settings()
        };
        assert_eq!(tracker.detect_spam("hello", &off, 1, 42, 100.0), None);
    }

    #[test]
    fn cross_spam_matches_oracle() {
        let cur = AutoModSettings {
            cross_count: 3,
            raid_users: 0,
            ..violation_settings()
        };
        let mut tracker = CrossSpamTracker::new();
        assert_eq!(
            tracker.detect_cross_spam("copy pasta text", &cur, 1, 10, 100, 1000.0),
            None
        );
        assert_eq!(
            tracker.detect_cross_spam("copy pasta text", &cur, 1, 10, 200, 1001.0),
            None
        );
        assert_eq!(
            tracker
                .detect_cross_spam("copy pasta text", &cur, 1, 10, 100, 1002.0)
                .as_deref(),
            Some("横断連投（2チャンネルに同一内容3件）")
        );
        // 発火後は記録がクリアされる
        assert_eq!(
            tracker.detect_cross_spam("copy pasta text", &cur, 1, 10, 100, 1003.0),
            None
        );

        let raid = AutoModSettings {
            cross_count: 0,
            raid_users: 3,
            ..violation_settings()
        };
        let mut tracker = CrossSpamTracker::new();
        let seq: Vec<Option<String>> = [1, 2, 3]
            .iter()
            .map(|u| tracker.detect_cross_spam("raid text here", &raid, 1, *u, 100, 2000.0))
            .collect();
        assert_eq!(
            seq,
            vec![
                None,
                None,
                Some("コピペ荒らし（同一内容を3人が投稿）".to_string())
            ]
        );

        // 短すぎる本文は対象外、1チャンネルだけでは横断にならない
        let mut tracker = CrossSpamTracker::new();
        assert_eq!(
            tracker.detect_cross_spam("あい", &cur, 1, 10, 100, 3000.0),
            None
        );
        let seq: Vec<Option<String>> = (0..3)
            .map(|i| {
                tracker.detect_cross_spam(
                    "single channel spam",
                    &cur,
                    1,
                    10,
                    100,
                    3000.0 + i as f64,
                )
            })
            .collect();
        assert_eq!(seq, vec![None, None, None]);
    }

    #[test]
    fn exempt_rules() {
        assert!(is_exempt(false, false, false, false));
        assert!(is_exempt(true, true, false, false));
        assert!(is_exempt(true, false, true, false));
        assert!(is_exempt(true, false, false, true));
        assert!(!is_exempt(true, false, false, false));
    }
}
