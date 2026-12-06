//! Configurable AutoMod filters for invite links, links, mentions, caps, and spam.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:2:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:4:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:6:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:8:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:9:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:11:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:13:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:14:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:15:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:16:0)

const KEY: &str = "automod";

const SPAM_WINDOW_SECONDS: f64 = 10.0;

const SPAM_DUP_WINDOW_SECONDS: f64 = 60.0;

const SPAM_DUP_COUNT: i64 = 3;

const SPAM_COUNT_CHOICES: (i64, i64, i64, i64) = (0, 3, 5, 8);

const CROSS_WINDOW_SECONDS: f64 = 60.0;

const CROSS_MIN_TEXT_LENGTH: i64 = 5;

const CROSS_COUNT_CHOICES: (i64, i64, i64) = (0, 3, 5);

const RAID_USER_CHOICES: (i64, i64, i64, i64) = (0, 3, 5, 10);

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:54:4)
    let mut max_mentions = (raw.get("max_mentions", 5) as i64);
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:58:4)
    let mut caps_percent = (raw.get("caps_percent", 70) as i64);
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:62:4)
    let mut timeout_minutes = (raw.get("timeout_minutes", 0) as i64);
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:66:4)
    let mut spam_count = (raw.get("spam_count", 0) as i64);
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:70:4)
    let mut cross_count = (raw.get("cross_count", 0) as i64);
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:74:4)
    let mut raid_users = (raw.get("raid_users", 0) as i64);
    HashMap::from([
        ("enabled", bool(raw.get("enabled", false))),
        (
            "log_channel_id",
            if isinstance(raw.get("log_channel_id"), int) {
                raw.get("log_channel_id")
            } else {
                ()
            },
        ),
        ("block_invites", bool(raw.get("block_invites", false))),
        ("block_links", bool(raw.get("block_links", false))),
        (
            "max_mentions",
            std::cmp::max(0, std::cmp::min(25, max_mentions)),
        ),
        (
            "caps_percent",
            std::cmp::max(0, std::cmp::min(100, caps_percent)),
        ),
        (
            "timeout_minutes",
            std::cmp::max(0, std::cmp::min(1440, timeout_minutes)),
        ),
        (
            "spam_count",
            if SPAM_COUNT_CHOICES.contains(&spam_count) {
                spam_count
            } else {
                0
            },
        ),
        (
            "cross_count",
            if CROSS_COUNT_CHOICES.contains(&cross_count) {
                cross_count
            } else {
                0
            },
        ),
        (
            "raid_users",
            if RAID_USER_CHOICES.contains(&raid_users) {
                raid_users
            } else {
                0
            },
        ),
    ])
}

fn detect_spam(
    content: String,
    current: HashMap<String, Any>,
    guild_id: i64,
    user_id: i64,
    now: Option<f64>,
) -> Option<String> {
    "同一ユーザーの連投・重複メッセージを検知する。状態はメモリ内のみ。";
    let mut limit = (current.get(&"spam_count").cloned() || 0 as i64);
    if !limit {
        return None;
    }
    now = Some(if now == () { time::monotonic() } else { now });
    if (_spam_events.len() as i64) > 5000 {
        for key in _spam_events
            .items()
            .iter()
            .filter(|(k, events)| {
                !events || now - events[(-1) as usize][0] > SPAM_DUP_WINDOW_SECONDS
            })
            .map(|(k, events)| k)
            .collect()
        {
            _spam_events.pop(key, ());
        }
    }
    let mut events = _spam_events.setdefault((guild_id, user_id), deque());
    while events && now - events[0][0] > SPAM_DUP_WINDOW_SECONDS {
        events.popleft();
    }
    let mut normalized = content || "".split().join(" ").to_lowercase();
    events.push((now, normalized));
    let mut recent = events
        .iter()
        .filter(|(stamp, _)| now - stamp <= SPAM_WINDOW_SECONDS)
        .count() as i64;
    if recent >= limit {
        return Some(format!(
            "連投スパム（{}秒間に{}件）",
            (SPAM_WINDOW_SECONDS as i64),
            recent
        ));
    }
    if normalized {
        let mut duplicates = events
            .iter()
            .filter(|(stamp, text)| text == normalized && now - stamp <= SPAM_DUP_WINDOW_SECONDS)
            .count() as i64;
        if duplicates >= SPAM_DUP_COUNT {
            return Some(format!("重複メッセージ（同一内容{}回）", duplicates));
        }
    }
    None
}

fn detect_cross_spam(
    content: String,
    current: HashMap<String, Any>,
    guild_id: i64,
    user_id: i64,
    channel_id: i64,
    now: Option<f64>,
) -> Option<String> {
    "チャンネル横断の同一文連投と、複数ユーザーによるコピペ荒らしを検知する。\n\n    どちらも複数メッセージを跨いだ状態比較でしか判定できない。状態はメモリ\n    内のみ。発火したらその本文の記録はクリアし、同じ荒らしでログが流れ続\n    けないようにする (次の一連の投稿で再び判定する)。\n    ";
    let mut cross_limit = (current.get(&"cross_count").cloned() || 0 as i64);
    let mut raid_limit = (current.get(&"raid_users").cloned() || 0 as i64);
    if !cross_limit && !raid_limit {
        return None;
    }
    let mut normalized = content || "".split().join(" ").to_lowercase();
    if (normalized.len() as i64) < CROSS_MIN_TEXT_LENGTH {
        return None;
    }
    now = Some(if now == () { time::monotonic() } else { now });
    if (_cross_events.len() as i64) > 5000 {
        for key in _cross_events
            .items()
            .iter()
            .filter(|(k, events)| !events || now - events[(-1) as usize][0] > CROSS_WINDOW_SECONDS)
            .map(|(k, events)| k)
            .collect()
        {
            _cross_events.pop(key, ());
        }
    }
    let mut events = _cross_events.setdefault((guild_id, normalized), deque());
    while events && now - events[0][0] > CROSS_WINDOW_SECONDS {
        events.popleft();
    }
    events.push((now, user_id, channel_id));
    if cross_limit {
        let mut mine = events
            .iter()
            .filter(|(stamp, uid, ch)| uid == user_id)
            .map(|(stamp, uid, ch)| (stamp, ch))
            .collect();
        let mut channels = unimplemented!();
        if (mine.len() as i64) >= cross_limit && (channels.len() as i64) >= 2 {
            _cross_events.pop((guild_id, normalized), ());
            return Some(format!(
                "横断連投（{}チャンネルに同一内容{}件）",
                (channels.len() as i64),
                (mine.len() as i64)
            ));
        }
    }
    if raid_limit {
        let mut users = unimplemented!();
        if (users.len() as i64) >= raid_limit {
            _cross_events.pop((guild_id, normalized), ());
            return Some(format!(
                "コピペ荒らし（同一内容を{}人が投稿）",
                (users.len() as i64)
            ));
        }
    }
    None
}

fn detect_violation(
    content: String,
    mention_count: i64,
    current: HashMap<String, Any>,
) -> Option<String> {
    let mut text = content || "";
    if current.get(&"block_invites").cloned() && INVITE_RE.search(text) {
        return Some("招待リンク".to_string());
    }
    if current.get(&"block_links").cloned() && LINK_RE.search(text) {
        return Some("外部リンク".to_string());
    }
    let mut max_mentions = (current.get(&"max_mentions").cloned() || 0 as i64);
    if max_mentions && mention_count >= max_mentions {
        return Some(format!("メンションスパム（{}件）", mention_count));
    }
    let mut caps_percent = (current.get(&"caps_percent").cloned() || 0 as i64);
    let mut letters = text
        .iter()
        .filter(|char| **char.isalpha())
        .map(|char| *char)
        .collect();
    if caps_percent && (letters.len() as i64) >= 10 {
        let mut uppercase = letters.iter().filter(|char| **char.isupper()).count() as i64;
        if uppercase * 100 / (letters.len() as i64) >= caps_percent {
            return Some(format!(
                "大文字スパム（{}%）",
                uppercase * 100 / (letters.len() as i64)
            ));
        }
    }
    None
}

fn _exempt(message: Any) -> bool {
    let mut guild = getattr(message, "guild", ());
    let mut author = getattr(message, "author", ());
    if guild == () || author == () || getattr(author, "bot", false) {
        return true;
    }
    let mut permissions = getattr(author, "guild_permissions", ());
    bool(
        getattr(permissions, "administrator", false)
            || getattr(permissions, "manage_messages", false),
    )
}

// UNIMPLEMENTED: function _log_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:193:0)

// UNIMPLEMENTED: class AutoModMentionSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:266:0)

// UNIMPLEMENTED: class AutoModCapsSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:288:0)

const TIMEOUT_CHOICES: (i64, i64, i64, i64, i64) = (0, 1, 5, 10, 60);

// UNIMPLEMENTED: class AutoModTimeoutButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:313:0)

// UNIMPLEMENTED: class AutoModCrossSpamButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:334:0)

// UNIMPLEMENTED: class AutoModRaidButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:355:0)

// UNIMPLEMENTED: class AutoModInvitesButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:376:0)

// UNIMPLEMENTED: class AutoModLinksButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:392:0)

// UNIMPLEMENTED: class AutoModSpamButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:408:0)

// UNIMPLEMENTED: class AutoModSettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:429:0)

fn build_view(cog: Any, guild_id: i64) -> AutoModSettingsView {
    AutoModSettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut FEATURE = Feature();
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:36:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:46:0)
    let mut INVITE_RE = re::compile(
        "(?:discord(?:app)?\\.(?:gg|com/invite)/[A-Za-z0-9-]+)",
        re.I,
    );
    let mut LINK_RE = re::compile("(?:https?://|www\\.)\\S+", re.I);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/automod.py:212:0)
}
