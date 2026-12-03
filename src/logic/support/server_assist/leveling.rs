//! レベル報酬の純粋ロジック。
//! 元: core/support/server_assist/features/leveling.py
//!
//! 設定の正規化（レベル→ロール ID 表の掃除）、到達レベルに対する
//! 報酬の解決、報酬入力テキストのパースを移植する。ロールの実付与と
//! 設定パネルは対象外。
//!
//! Python 版との差分:
//! - 数値化（Python の `int()`）は文字列のアンダースコア区切り
//!   （`int("1_0") == 10`）を受けない。それ以外（前後の空白・符号・
//!   float の切り捨て・bool の 1/0 化）は再現する。

use super::Json;
use std::collections::BTreeMap;

pub const KEY: &str = "leveling";
pub const LABEL: &str = "レベル報酬";
pub const DESCRIPTION: &str = "既存EXPのレベルに応じて、ロールを自動付与します。";
pub const ORDER: u32 = 40;

pub const MAX_REWARDS: usize = 10;
pub const MIN_LEVEL: i64 = 2;
pub const MAX_LEVEL: i64 = 1000;

/// レベル報酬の設定（`settings` の正規化結果）。
/// role_rewards はレベル昇順（BTreeMap のキー順＝ Python 版の
/// `sorted(..., key=int)` と同じ並び）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelingSettings {
    pub enabled: bool,
    pub role_rewards: BTreeMap<i64, i64>,
}

/// Python の `int(v)` 相当の変換（失敗したら None）。
/// int / float（0方向切り捨て）/ bool（1・0）/ 数字文字列を受ける。
fn py_int(value: &Json) -> Option<i64> {
    match value {
        Json::Int(n) => Some(*n),
        Json::Num(n) => Some(*n as i64),
        Json::Bool(b) => Some(*b as i64),
        Json::Str(s) => parse_py_int(s),
        _ => None,
    }
}

fn parse_py_int(text: &str) -> Option<i64> {
    text.trim().parse::<i64>().ok()
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// role_rewards は数値化できない組を読み飛ばし、レベル 2〜1000・
/// ロール ID が正の組だけを残す。
pub fn settings(raw: &Json) -> LevelingSettings {
    let mut rewards: BTreeMap<i64, i64> = BTreeMap::new();
    if let Some(Json::Obj(pairs)) = raw.get("role_rewards") {
        for (level, role_id) in pairs {
            let level_int = parse_py_int(level);
            let role_int = py_int(role_id);
            if let (Some(level_int), Some(role_int)) = (level_int, role_int) {
                if (MIN_LEVEL..=MAX_LEVEL).contains(&level_int) && role_int > 0 {
                    rewards.insert(level_int, role_int);
                }
            }
        }
    }
    LevelingSettings {
        enabled: super::setting_bool(raw, "enabled"),
        role_rewards: rewards,
    }
}

/// `_reward_for_level`: 到達したレベル以下で一番高い報酬のロール ID。
pub fn reward_for_level(rewards: &BTreeMap<i64, i64>, level: i64) -> Option<i64> {
    rewards
        .iter()
        .rev()
        .find(|(reward_level, _)| **reward_level <= level)
        .map(|(_, role_id)| *role_id)
}

/// `handle_level_rewards` の判定部: レベルが上がり、機能が有効な
/// ときだけ報酬を返す。
pub fn reward_to_grant(settings: &LevelingSettings, old_level: i64, new_level: i64) -> Option<i64> {
    if new_level <= old_level || !settings.enabled {
        return None;
    }
    reward_for_level(&settings.role_rewards, new_level)
}

/// `_parse_rewards`: 「レベル=ロールID」入力（改行またはカンマ区切り、
/// 区切りは `:` も可）を解釈する。エラーメッセージは Python 版どおり。
pub fn parse_rewards(value: &str) -> Result<BTreeMap<i64, i64>, String> {
    let mut rewards: BTreeMap<i64, i64> = BTreeMap::new();
    for token in value.split(['\n', ',']) {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let separator = if token.contains('=') {
            '='
        } else if token.contains(':') {
            ':'
        } else {
            return Err("レベル=ロールID の形式で入力してください。".to_string());
        };
        let (level_text, role_text) = token.split_once(separator).unwrap();
        let level = parse_py_int(level_text);
        let role_id = parse_py_int(role_text);
        let (level, role_id) = match (level, role_id) {
            (Some(level), Some(role_id)) => (level, role_id),
            _ => {
                return Err("レベルとロールIDは数値で入力してください。".to_string());
            }
        };
        if !(MIN_LEVEL..=MAX_LEVEL).contains(&level) || role_id <= 0 {
            return Err("レベルは2〜1000、ロールIDは正の整数で入力してください。".to_string());
        }
        rewards.insert(level, role_id);
    }
    if rewards.len() > MAX_REWARDS {
        return Err(format!("レベル報酬は最大{}件です。", MAX_REWARDS));
    }
    Ok(rewards)
}

/// 編集モーダルの初期値（`"{level}={role_id}"` を改行で並べる）。
pub fn format_rewards_input(rewards: &BTreeMap<i64, i64>) -> String {
    rewards
        .iter()
        .map(|(level, role_id)| format!("{}={}", level, role_id))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 設定パネル表示用の報酬一覧（`"Lv.{level} → <@&{role_id}>"`、
/// 無ければ「なし」）。
pub fn rewards_summary(rewards: &BTreeMap<i64, i64>) -> String {
    if rewards.is_empty() {
        return "なし".to_string();
    }
    rewards
        .iter()
        .map(|(level, role_id)| format!("Lv.{} → <@&{}>", level, role_id))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    fn sample_rewards() -> BTreeMap<i64, i64> {
        [(5, 222), (10, 111), (40, 12)].into_iter().collect()
    }

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            (
                "role_rewards",
                obj(vec![
                    ("10", Json::Int(111)),
                    ("5", Json::Str("222".into())),
                    ("1", Json::Int(333)),
                    ("1001", Json::Int(444)),
                    ("abc", Json::Int(555)),
                    ("20", Json::Int(0)),
                    ("30", Json::Int(-5)),
                    ("40", Json::Num(12.9)),
                    ("50", Json::Bool(true)),
                ]),
            ),
        ]));
        assert!(s.enabled);
        assert_eq!(
            s.role_rewards,
            [(5, 222), (10, 111), (40, 12), (50, 1)]
                .into_iter()
                .collect::<BTreeMap<_, _>>()
        );
        // dict でない role_rewards は空になる
        let s = settings(&obj(vec![(
            "role_rewards",
            Json::Arr(vec![Json::Int(1), Json::Int(2)]),
        )]));
        assert!(s.role_rewards.is_empty());
    }

    #[test]
    fn reward_for_level_matches_oracle() {
        let rewards = sample_rewards();
        let cases = [
            (1, None),
            (4, None),
            (5, Some(222)),
            (9, Some(222)),
            (10, Some(111)),
            (39, Some(111)),
            (40, Some(12)),
            (100, Some(12)),
        ];
        for (level, expected) in cases {
            assert_eq!(
                reward_for_level(&rewards, level),
                expected,
                "level={}",
                level
            );
        }
    }

    #[test]
    fn parse_rewards_matches_oracle() {
        let ok = |pairs: &[(i64, i64)]| Ok(pairs.iter().copied().collect::<BTreeMap<_, _>>());
        assert_eq!(parse_rewards("10=111\n20=222"), ok(&[(10, 111), (20, 222)]));
        assert_eq!(parse_rewards("10:111,20:222"), ok(&[(10, 111), (20, 222)]));
        assert_eq!(parse_rewards(""), ok(&[]));
        assert_eq!(parse_rewards("  \n,"), ok(&[]));
        assert_eq!(
            parse_rewards("abc"),
            Err("レベル=ロールID の形式で入力してください。".to_string())
        );
        assert_eq!(
            parse_rewards("10=abc"),
            Err("レベルとロールIDは数値で入力してください。".to_string())
        );
        for input in ["1=111", "1001=111", "10=0", "10=-5"] {
            assert_eq!(
                parse_rewards(input),
                Err("レベルは2〜1000、ロールIDは正の整数で入力してください。".to_string()),
                "input={}",
                input
            );
        }
        let many = (2..=12)
            .map(|i| format!("{}={}", i, 1000 + i))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            parse_rewards(&many),
            Err("レベル報酬は最大10件です。".to_string())
        );
        // 重複レベルは後勝ち
        assert_eq!(parse_rewards("10=111\n10=222"), ok(&[(10, 222)]));
        // 前後の空白は int() が吸収する
        assert_eq!(parse_rewards("10 = 111"), ok(&[(10, 111)]));
        // 区切りは "=" が優先され、残りが数値化できずエラー
        assert_eq!(
            parse_rewards("10=111=222"),
            Err("レベルとロールIDは数値で入力してください。".to_string())
        );
        assert_eq!(
            parse_rewards("10:111=222"),
            Err("レベルとロールIDは数値で入力してください。".to_string())
        );
    }

    #[test]
    fn grant_gate_and_formatting() {
        let s = LevelingSettings {
            enabled: true,
            role_rewards: sample_rewards(),
        };
        assert_eq!(reward_to_grant(&s, 4, 5), Some(222));
        assert_eq!(reward_to_grant(&s, 5, 5), None);
        assert_eq!(reward_to_grant(&s, 9, 3), None);
        let off = LevelingSettings {
            enabled: false,
            ..s.clone()
        };
        assert_eq!(reward_to_grant(&off, 4, 5), None);
        assert_eq!(
            format_rewards_input(&sample_rewards()),
            "5=222\n10=111\n40=12"
        );
        assert_eq!(
            rewards_summary(&sample_rewards()),
            "Lv.5 → <@&222>, Lv.10 → <@&111>, Lv.40 → <@&12>"
        );
        assert_eq!(rewards_summary(&BTreeMap::new()), "なし");
    }
}
