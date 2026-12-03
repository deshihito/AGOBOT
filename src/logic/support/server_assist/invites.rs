//! 招待トラッカーの純粋ロジック。
//! 元: core/support/server_assist/features/invites.py
//!
//! 設定の正規化と、招待の使用回数キャッシュから「どの招待が使われたか」を
//! 特定する差分判定を移植する。招待一覧の取得・Embed の送信は対象外。
//!
//! Python 版との差分: channel_id は `isinstance(v, int)` 判定（bool も
//! 通る）のため `as_int_loose` で再現する（True は 1 になる）。

use super::{setting_bool, Json};
use std::collections::{HashMap, HashSet};

pub const KEY: &str = "invites";
pub const LABEL: &str = "招待トラッカー";
pub const DESCRIPTION: &str = "新しいメンバーがどの招待リンクから参加したかを記録します。";
pub const ORDER: u32 = 110;

/// 招待トラッカーの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitesSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
pub fn settings(raw: &Json) -> InvitesSettings {
    InvitesSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int_loose()),
    }
}

/// キャッシュキー（`_key`）。
pub fn cache_key(guild_id: i64, code: &str) -> String {
    format!("{}:{}", guild_id, code)
}

/// 招待の使用回数スナップショット（`_invites` / `_primed` の状態）。
#[derive(Debug, Clone, Default)]
pub struct InviteTracker {
    uses: HashMap<String, i64>,
    primed: HashSet<i64>,
}

/// 1件の招待の観測値（guild_id, code, uses）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InviteObservation {
    pub guild_id: i64,
    pub code: String,
    pub uses: i64,
}

impl InviteTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.uses.clear();
        self.primed.clear();
    }

    /// `_remember`: 観測した招待の使用回数を覚える。
    /// code が空のものは読み飛ばす（Python 版は guild が無いものも飛ばすが、
    /// ここでは呼び出し側が guild_id を解決済みの前提）。
    pub fn remember(&mut self, invites: &[InviteObservation]) {
        for invite in invites {
            if invite.code.is_empty() {
                continue;
            }
            self.uses
                .insert(cache_key(invite.guild_id, &invite.code), invite.uses);
        }
    }

    /// 招待が削除されたときのキャッシュ除去（`on_invite_delete`）。
    pub fn forget(&mut self, guild_id: i64, code: &str) {
        if !code.is_empty() {
            self.uses.remove(&cache_key(guild_id, code));
        }
    }

    pub fn is_primed(&self, guild_id: i64) -> bool {
        self.primed.contains(&guild_id)
    }

    pub fn cached_uses(&self, guild_id: i64, code: &str) -> Option<i64> {
        self.uses.get(&cache_key(guild_id, code)).copied()
    }

    /// `on_member_join` の使用招待の特定: primed 済みで一覧取得に成功した
    /// ときだけ、前回比で最も増えた招待を「使われた招待」とする。
    /// 判定後に一覧を覚え直し、取得成功時は primed に入れる。
    /// 戻り値は使われた招待の code。
    pub fn find_used_invite(
        &mut self,
        guild_id: i64,
        invites: &[InviteObservation],
        fetched: bool,
    ) -> Option<String> {
        let primed = self.primed.contains(&guild_id);
        let mut used: Option<String> = None;
        let mut best: i64 = 0;
        if primed && fetched {
            for invite in invites {
                if invite.code.is_empty() {
                    continue;
                }
                let old = self
                    .uses
                    .get(&cache_key(guild_id, &invite.code))
                    .copied()
                    .unwrap_or(0);
                let now = invite.uses;
                if now > old && now - old > best {
                    used = Some(invite.code.clone());
                    best = now - old;
                }
            }
        }
        self.remember(invites);
        if fetched {
            self.primed.insert(guild_id);
        }
        used
    }
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    fn obs(guild_id: i64, code: &str, uses: i64) -> InviteObservation {
        InviteObservation {
            guild_id,
            code: code.to_string(),
            uses,
        }
    }

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(555)),
        ]));
        assert_eq!(
            s,
            InvitesSettings {
                enabled: true,
                channel_id: Some(555)
            }
        );
        // isinstance(int) は bool も通す（Python オラクルで確認）
        let s = settings(&obj(vec![
            ("enabled", Json::Int(1)),
            ("channel_id", Json::Bool(true)),
        ]));
        assert_eq!(s.channel_id, Some(1));
        assert!(s.enabled);
        let s = settings(&obj(vec![("channel_id", Json::Str("555".into()))]));
        assert_eq!(s.channel_id, None);
        assert!(!s.enabled);
        let s = settings(&obj(vec![]));
        assert_eq!(
            s,
            InvitesSettings {
                enabled: false,
                channel_id: None
            }
        );
    }

    #[test]
    fn cache_key_format() {
        assert_eq!(cache_key(7, "abcXYZ"), "7:abcXYZ");
    }

    #[test]
    fn remember_skips_empty_code() {
        let mut tracker = InviteTracker::new();
        tracker.remember(&[obs(7, "aaa", 3), obs(7, "bbb", 0), obs(7, "", 9)]);
        assert_eq!(tracker.cached_uses(7, "aaa"), Some(3));
        assert_eq!(tracker.cached_uses(7, "bbb"), Some(0));
        assert_eq!(tracker.cached_uses(7, ""), None);
        tracker.forget(7, "aaa");
        assert_eq!(tracker.cached_uses(7, "aaa"), None);
    }

    #[test]
    fn find_used_invite_picks_largest_increase() {
        let mut tracker = InviteTracker::new();
        // 初回は primed でないため特定できないが、primed には入る
        let first = tracker.find_used_invite(7, &[obs(7, "aaa", 3), obs(7, "bbb", 1)], true);
        assert_eq!(first, None);
        assert!(tracker.is_primed(7));
        // aaa が +2、bbb が +1 → aaa
        let used = tracker.find_used_invite(7, &[obs(7, "aaa", 5), obs(7, "bbb", 2)], true);
        assert_eq!(used.as_deref(), Some("aaa"));
        // 増えていなければ None
        let used = tracker.find_used_invite(7, &[obs(7, "aaa", 5), obs(7, "bbb", 2)], true);
        assert_eq!(used, None);
        // 取得失敗時は特定せず、primed のまま
        let used = tracker.find_used_invite(7, &[obs(7, "aaa", 9)], false);
        assert_eq!(used, None);
        assert_eq!(tracker.cached_uses(7, "aaa"), Some(9));
    }
}
