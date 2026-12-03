//! 一時VCの純粋ロジック。
//! 元: core/support/server_assist/features/tempvoice.py
//!
//! 設定の正規化、チャンネル名テンプレートの展開、チャンネル編集枠
//! （同一チャンネル10分に2回まで）の消費判定を移植する。VC の実作成・
//! 編集、KVStore への実保存は対象外。
//!
//! Python 版との差分:
//! - join_channel_id は `isinstance(v, int)` 判定（bool も通る）のため
//!   `as_int_loose` で再現する。
//! - user_limit は Python の `int()` 変換を starboard の `py_int` で再現する。
//! - 編集枠の時刻は Python 版が `time.monotonic()` を内部で読むため、
//!   ここでは呼び出し側が渡す単調時刻で判定する。

use super::starboard::py_int;
use super::{setting_bool, truncate_chars, Json};
use std::collections::HashMap;

pub const KEY: &str = "tempvoice";
pub const LABEL: &str = "一時VC";
pub const DESCRIPTION: &str =
    "参加すると専用のボイスチャンネルを自動作成し、名前変更やロックができます。";
pub const ORDER: u32 = 50;

pub const DEFAULT_TEMPLATE: &str = "{user}のVC";

/// チャンネル編集枠の窓（秒）と上限（名前変更と人数制限で共有）。
pub const CHANNEL_EDIT_WINDOW_SECONDS: f64 = 600.0;
pub const CHANNEL_EDIT_MAX_PER_WINDOW: usize = 2;

/// 一時VCの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempVoiceSettings {
    pub enabled: bool,
    pub join_channel_id: Option<i64>,
    pub name_template: String,
    pub user_limit: i64,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// テンプレートが文字列でない/空白だけなら既定、100文字まで。
/// user_limit は int 化できなければ 0、0〜99 に丸める。
pub fn settings(raw: &Json) -> TempVoiceSettings {
    let template = match raw.get("name_template") {
        Some(Json::Str(s)) if !s.trim().is_empty() => truncate_chars(s, 100),
        _ => DEFAULT_TEMPLATE.to_string(),
    };
    let limit = raw.get("user_limit").and_then(py_int).unwrap_or(0);
    TempVoiceSettings {
        enabled: setting_bool(raw, "enabled"),
        join_channel_id: raw.get("join_channel_id").and_then(|v| v.as_int_loose()),
        name_template: template,
        user_limit: limit.clamp(0, 99),
    }
}

/// `_build_name`: テンプレートの {user} / {name} / {id} を展開する。
/// {user} は表示名→名前→「メンバー」、{name} は表示名→「メンバー」。
/// 空になったら "VC"、100文字まで。
pub fn build_name(
    template: &str,
    display_name: Option<&str>,
    name: Option<&str>,
    id: Option<i64>,
) -> String {
    let template = if template.is_empty() {
        DEFAULT_TEMPLATE
    } else {
        template
    };
    let user = display_name
        .filter(|s| !s.is_empty())
        .or(name)
        .unwrap_or("メンバー");
    let display = display_name.filter(|s| !s.is_empty()).unwrap_or("メンバー");
    let replaced = template
        .replace("{user}", user)
        .replace("{name}", display)
        .replace("{id}", &id.map(|v| v.to_string()).unwrap_or_default());
    let trimmed = replaced.trim();
    let base = if trimmed.is_empty() { "VC" } else { trimmed };
    truncate_chars(base, 100)
}

/// チャンネル編集枠の消費管理（`_claim_channel_edit`）。
#[derive(Debug, Clone, Default)]
pub struct ChannelEditClaims {
    claims: HashMap<i64, Vec<f64>>,
}

impl ChannelEditClaims {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.claims.clear();
    }

    /// このチャンネルの編集枠を1つ消費する。上限に達していたら false。
    /// 窓（600秒）を過ぎた古い記録は数えない。
    pub fn claim(&mut self, channel_id: i64, now: f64) -> bool {
        let claims: Vec<f64> = self
            .claims
            .get(&channel_id)
            .map(|list| {
                list.iter()
                    .copied()
                    .filter(|ts| now - ts < CHANNEL_EDIT_WINDOW_SECONDS)
                    .collect()
            })
            .unwrap_or_default();
        if claims.len() >= CHANNEL_EDIT_MAX_PER_WINDOW {
            self.claims.insert(channel_id, claims);
            return false;
        }
        let mut claims = claims;
        claims.push(now);
        self.claims.insert(channel_id, claims);
        true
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
            TempVoiceSettings {
                enabled: false,
                join_channel_id: None,
                name_template: "{user}のVC".into(),
                user_limit: 0,
            }
        );
    }

    #[test]
    fn settings_variants_match_oracle() {
        // 空白テンプレートは既定に、文字列の上限も int 化される
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("join_channel_id", Json::Int(8)),
            ("name_template", Json::Str("  ".into())),
            ("user_limit", Json::Str("12".into())),
        ]));
        assert_eq!(s.name_template, "{user}のVC");
        assert_eq!(s.user_limit, 12);
        assert_eq!(s.join_channel_id, Some(8));

        let s = settings(&obj(vec![
            ("name_template", Json::Str("x".repeat(150))),
            ("user_limit", Json::Int(150)),
        ]));
        assert_eq!(s.name_template.chars().count(), 100);
        assert_eq!(s.user_limit, 99);

        let s = settings(&obj(vec![("user_limit", Json::Int(-3))]));
        assert_eq!(s.user_limit, 0);
        let s = settings(&obj(vec![("user_limit", Json::Str("abc".into()))]));
        assert_eq!(s.user_limit, 0);
    }

    #[test]
    fn build_name_matches_oracle() {
        assert_eq!(
            build_name("{user}のVC", Some("表示"), Some("名前"), Some(42)),
            "表示のVC"
        );
        assert_eq!(
            build_name("{name}-{id}", Some("表示"), Some("名前"), Some(42)),
            "表示-42"
        );
        // 表示名が無い {user} は名前、それも無ければ「メンバー」
        assert_eq!(build_name("", None, Some("名前"), Some(42)), "名前のVC");
        assert_eq!(build_name("{user}", None, None, None), "メンバー");
        // 展開結果が空白だけなら "VC"
        assert_eq!(
            build_name("   ", Some("表示"), Some("名前"), Some(42)),
            "VC"
        );
        assert_eq!(
            build_name(&"あ".repeat(120), Some("表示"), Some("名前"), Some(42))
                .chars()
                .count(),
            100
        );
    }

    #[test]
    fn claims_match_oracle() {
        let mut claims = ChannelEditClaims::new();
        let seq = vec![
            claims.claim(5, 1000.0),
            claims.claim(5, 1000.0),
            claims.claim(5, 1000.0), // 3回目は上限
            claims.claim(6, 1000.0), // 別チャンネルは別枠
            claims.claim(5, 1599.0), // まだ窓の中
            claims.claim(5, 1600.0), // 600秒ちょうどで窓の外
        ];
        assert_eq!(seq, vec![true, true, false, true, false, true]);
    }
}
