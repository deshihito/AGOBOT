//! サーバースタッツの純粋ロジック。
//! 元: core/support/server_assist/features/stats.py
//!
//! 設定の正規化、メンバー数の集計、チャンネル改名の間隔管理（429 回避の
//! ための記録の解釈・間引き・改名可否）を移植する。VC 名の実変更は対象外。

use super::{setting_bool, Json};
use std::collections::BTreeMap;

pub const KEY: &str = "stats";
pub const LABEL: &str = "サーバースタッツ";
pub const DESCRIPTION: &str = "メンバー数・オンライン数・ブースト数をVC名に反映します。";
pub const ORDER: u32 = 90;

pub const INTERVAL_SECONDS: u64 = 600;
/// Discord の改名上限を踏まないための最小改名間隔（秒）。
pub const MIN_RENAME_INTERVAL_SECONDS: f64 = 600.0;
pub const EDIT_TIMEOUT_SECONDS: u64 = 20;
/// 429 を踏んだチャンネルの改名停止（サーキットブレーカ）の長さ（秒）。
pub const RATE_LIMIT_BLOCK_SECONDS: f64 = 3600.0;
/// 改名記録を保持する期間（秒）。これより古い記録は保存時に落とす。
pub const RENAME_RECORD_KEEP_SECONDS: f64 = 86400.0;

/// サーバースタッツの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsSettings {
    pub enabled: bool,
    pub member_channel_id: Option<i64>,
    pub online_channel_id: Option<i64>,
    pub boost_channel_id: Option<i64>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// チャンネル ID は `as_int`（bool を除く整数のみ）。
pub fn settings(raw: &Json) -> StatsSettings {
    StatsSettings {
        enabled: setting_bool(raw, "enabled"),
        member_channel_id: raw.get("member_channel_id").and_then(|v| v.as_int()),
        online_channel_id: raw.get("online_channel_id").and_then(|v| v.as_int()),
        boost_channel_id: raw.get("boost_channel_id").and_then(|v| v.as_int()),
    }
}

/// 集計に使う1メンバー分の情報（Bot かどうか、オフラインかどうか）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberSnapshot {
    pub bot: bool,
    pub offline: bool,
}

/// `_counts`: メンバー総数・オンライン数・ブースト数。
/// member_count が整数でなければメンバー一覧の長さを使う。
/// オンライン数は Bot を除き、オフラインでないメンバーの数。
pub fn counts(
    member_count: Option<i64>,
    members: &[MemberSnapshot],
    premium_subscription_count: i64,
) -> (i64, i64, i64) {
    let member = member_count.unwrap_or(members.len() as i64);
    let online = members.iter().filter(|m| !m.bot && !m.offline).count() as i64;
    (member, online, premium_subscription_count)
}

/// 項目キー（"member" / "online" / "boost"）→ 表示ラベル。
pub fn label_for(key: &str) -> Option<&'static str> {
    match key {
        "member" => Some("メンバー"),
        "online" => Some("オンライン"),
        "boost" => Some("ブースト"),
        _ => None,
    }
}

/// チャンネル名の形式（`f"{label}: {count}"`）。
pub fn channel_name(label: &str, count: i64) -> String {
    format!("{}: {}", label, count)
}

/// `_as_epoch`: 数値（bool を除く）だけを epoch 秒として解釈する。
pub fn as_epoch(value: &Json) -> f64 {
    match value {
        Json::Int(n) => *n as f64,
        Json::Num(n) => *n,
        _ => 0.0,
    }
}

/// `_last_renames_by_channel`: 保存済みの改名記録を解釈する。
/// キーを整数化できない項目と、epoch が 0 以下の項目は読み飛ばす。
pub fn last_renames_by_channel(raw: &Json) -> BTreeMap<i64, f64> {
    let mut result = BTreeMap::new();
    if let Some(Json::Obj(pairs)) = raw.get("last_rename_channels") {
        for (raw_id, raw_ts) in pairs {
            let channel_id: i64 = match raw_id.trim().parse() {
                Ok(v) => v,
                Err(_) => continue,
            };
            let epoch = as_epoch(raw_ts);
            if epoch > 0.0 {
                result.insert(channel_id, epoch);
            }
        }
    }
    result
}

/// `_record_renames` の間引き: 24時間より古い記録を落とし、
/// 保存形式（文字列キー）にする。
pub fn prune_renames(renames: &BTreeMap<i64, f64>, now: f64) -> Vec<(String, f64)> {
    renames
        .iter()
        .filter(|(_, ts)| **ts > now - RENAME_RECORD_KEEP_SECONDS)
        .map(|(id, ts)| (id.to_string(), *ts))
        .collect()
}

/// 改名を試行してよいか（`update_stats` の判定）。
/// 名前が既に目標どおりなら不要、前回試行から最小間隔が経っていなければ
/// 見送る（force のときは間隔を無視する）。
pub fn should_attempt_rename(
    current_name: Option<&str>,
    desired_name: &str,
    last_rename: f64,
    now: f64,
    force: bool,
) -> bool {
    if current_name == Some(desired_name) {
        return false;
    }
    if !force && now - last_rename < MIN_RENAME_INTERVAL_SECONDS {
        return false;
    }
    true
}

/// 429 を踏んだときに記録する「次に試行してよい目安」の時刻
/// （`update_stats` のサーキットブレーカの記録式）。
pub fn rate_limit_blocked_until(now: f64) -> f64 {
    now + RATE_LIMIT_BLOCK_SECONDS - MIN_RENAME_INTERVAL_SECONDS
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("member_channel_id", Json::Int(11)),
            ("online_channel_id", Json::Bool(true)),
            ("boost_channel_id", Json::Str("22".into())),
        ]));
        assert_eq!(
            s,
            StatsSettings {
                enabled: true,
                member_channel_id: Some(11),
                online_channel_id: None,
                boost_channel_id: None,
            }
        );
    }

    #[test]
    fn as_epoch_matches_oracle() {
        let values = [
            Json::Int(5),
            Json::Num(5.5),
            Json::Bool(true),
            Json::Str("5".into()),
            Json::Null,
            Json::Int(0),
        ];
        let got: Vec<f64> = values.iter().map(as_epoch).collect();
        assert_eq!(got, vec![5.0, 5.5, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn last_renames_matches_oracle() {
        let raw = obj(vec![(
            "last_rename_channels",
            obj(vec![
                ("11", Json::Num(100.0)),
                ("x", Json::Int(50)),
                ("12", Json::Int(-5)),
                ("13", Json::Bool(true)),
                ("14", Json::Int(200)),
            ]),
        )]);
        let got = last_renames_by_channel(&raw);
        assert_eq!(got.len(), 2);
        assert_eq!(got.get(&11), Some(&100.0));
        assert_eq!(got.get(&14), Some(&200.0));
    }

    #[test]
    fn counts_match_oracle() {
        let members = [
            MemberSnapshot {
                bot: false,
                offline: false,
            },
            MemberSnapshot {
                bot: false,
                offline: true,
            },
            MemberSnapshot {
                bot: true,
                offline: false,
            },
            MemberSnapshot {
                bot: false,
                offline: false,
            },
        ];
        // member_count が無い → 一覧の長さ。オンラインは Bot とオフラインを除く
        assert_eq!(counts(None, &members, 7), (4, 2, 7));
        assert_eq!(counts(Some(999), &members, 7), (999, 2, 7));
    }

    #[test]
    fn rename_rules() {
        assert_eq!(channel_name("メンバー", 42), "メンバー: 42");
        assert!(!should_attempt_rename(
            Some("メンバー: 42"),
            "メンバー: 42",
            0.0,
            10000.0,
            false
        ));
        assert!(!should_attempt_rename(
            Some("old"),
            "メンバー: 42",
            1000.0,
            1500.0,
            false
        ));
        assert!(should_attempt_rename(
            Some("old"),
            "メンバー: 42",
            1000.0,
            1600.0,
            false
        ));
        assert!(should_attempt_rename(
            Some("old"),
            "メンバー: 42",
            1000.0,
            1500.0,
            true
        ));
        assert!(should_attempt_rename(
            None,
            "メンバー: 42",
            0.0,
            10000.0,
            false
        ));
        assert_eq!(rate_limit_blocked_until(1000.0), 4000.0);
    }

    #[test]
    fn prune_renames_drops_old() {
        let mut renames = BTreeMap::new();
        renames.insert(1, 100.0);
        renames.insert(2, 90000.0);
        let pruned = prune_renames(&renames, 100000.0);
        assert_eq!(pruned, vec![("2".to_string(), 90000.0)]);
    }
}
