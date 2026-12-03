//! 自動ロールの純粋ロジック。
//! 元: core/support/server_assist/features/autorole.py
//!
//! 設定の正規化、Bot が付与できるロールの解決（序列・managed・
//! @everyone の除外）、参加時の適用判定を移植する。ロールの実付与
//! （member.add_roles）と設定パネルは対象外。

use super::{setting_bool, Json, RoleInfo};

pub const KEY: &str = "autorole";
pub const LABEL: &str = "自動ロール";
pub const DESCRIPTION: &str = "メンバーが参加したときに、指定したロールを自動で付与します。";
pub const ORDER: u32 = 20;

pub const MAX_ROLES: usize = 10;
/// 設定パネルに出す候補の既定上限（`_assignable_roles` の limit 既定値）。
pub const SELECT_LIMIT: usize = 25;

/// 自動ロールの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoRoleSettings {
    pub enabled: bool,
    pub role_ids: Vec<i64>,
    pub include_bots: bool,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// role_ids は bool を除く整数だけを残し、重複を除いて MAX_ROLES 件まで。
pub fn settings(raw: &Json) -> AutoRoleSettings {
    let mut role_ids: Vec<i64> = Vec::new();
    if let Some(Json::Arr(values)) = raw.get("role_ids") {
        for value in values {
            if let Some(role_id) = value.as_int() {
                if !role_ids.contains(&role_id) {
                    role_ids.push(role_id);
                }
            }
        }
    }
    role_ids.truncate(MAX_ROLES);
    AutoRoleSettings {
        enabled: setting_bool(raw, "enabled"),
        role_ids,
        include_bots: setting_bool(raw, "include_bots"),
    }
}

/// `_assignable_roles`: Bot が付与できるロールの ID 一覧。
/// @everyone と managed ロールを除き、Bot の最上位ロール以上のものも
/// 除く。`limit` が None なら上限なし（Python 版で None を渡す解決用）、
/// 呼び出し側の既定は SELECT_LIMIT。
pub fn assignable_role_ids(
    roles: &[RoleInfo],
    bot_top_position: Option<i32>,
    limit: Option<usize>,
) -> Vec<i64> {
    let mut result: Vec<i64> = Vec::new();
    for role in roles {
        if role.is_default || role.managed {
            continue;
        }
        if let Some(top) = bot_top_position {
            if role.position >= top {
                continue;
            }
        }
        result.push(role.id);
    }
    if let Some(limit) = limit {
        result.truncate(limit);
    }
    result
}

/// `_resolve_roles`: 設定された role_ids のうち、実際に付与できるものを
/// 設定順で返す。
pub fn resolve_role_ids(
    roles: &[RoleInfo],
    bot_top_position: Option<i32>,
    role_ids: &[i64],
) -> Vec<i64> {
    let assignable = assignable_role_ids(roles, bot_top_position, None);
    role_ids
        .iter()
        .filter(|role_id| assignable.contains(role_id))
        .copied()
        .collect()
}

/// 参加時に自動付与すべきか（無効なら対象外、Bot は include_bots 次第）。
pub fn should_apply(settings: &AutoRoleSettings, is_bot: bool) -> bool {
    settings.enabled && (!is_bot || settings.include_bots)
}

/// セレクトで選ばれた値（文字列）の解釈: 整数化して MAX_ROLES 件まで。
/// 数値化できない値は呼び出し側では到達しない前提だが、読み飛ばす。
pub fn parse_selected_role_ids(values: &[&str]) -> Vec<i64> {
    let mut role_ids: Vec<i64> = Vec::new();
    for value in values {
        if let Ok(role_id) = value.trim().parse::<i64>() {
            role_ids.push(role_id);
        }
    }
    role_ids.truncate(MAX_ROLES);
    role_ids
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    fn role(id: i64, position: i32) -> RoleInfo {
        RoleInfo {
            id,
            position,
            is_default: false,
            managed: false,
        }
    }

    fn sample_roles() -> Vec<RoleInfo> {
        vec![
            role(1, 1),
            RoleInfo {
                is_default: true,
                ..role(2, 50)
            },
            RoleInfo {
                managed: true,
                ..role(3, 60)
            },
            role(4, 99),
            role(5, 100),
            role(6, 101),
        ]
    }

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            (
                "role_ids",
                Json::Arr(vec![
                    Json::Int(1),
                    Json::Int(2),
                    Json::Int(2),
                    Json::Bool(true),
                    Json::Str("3".into()),
                    Json::Num(4.0),
                    Json::Int(5),
                ]),
            ),
            ("include_bots", Json::Int(1)),
        ]));
        assert_eq!(
            s,
            AutoRoleSettings {
                enabled: true,
                role_ids: vec![1, 2, 5],
                include_bots: true
            }
        );
        let many: Vec<Json> = (1..=29).map(Json::Int).collect();
        let s = settings(&obj(vec![("role_ids", Json::Arr(many))]));
        assert_eq!(s.role_ids, (1..=10).collect::<Vec<i64>>());
        let s = settings(&obj(vec![("role_ids", Json::Str("notalist".into()))]));
        assert!(s.role_ids.is_empty());
    }

    #[test]
    fn assignable_matches_oracle() {
        let roles = sample_roles();
        // Bot の最上位が position 100 のとき: [1, 4]
        assert_eq!(
            assignable_role_ids(&roles, Some(100), Some(SELECT_LIMIT)),
            vec![1, 4]
        );
        assert_eq!(assignable_role_ids(&roles, Some(100), None), vec![1, 4]);
        assert_eq!(assignable_role_ids(&roles, Some(100), Some(2)), vec![1, 4]);
        // 最上位が取得できないときは序列で落とさない: [1, 4, 5, 6]
        assert_eq!(
            assignable_role_ids(&roles, None, Some(SELECT_LIMIT)),
            vec![1, 4, 5, 6]
        );
        // 解決は設定順を保つ: [6, 4, 999, 1] → [4, 1]
        assert_eq!(
            resolve_role_ids(&roles, Some(100), &[6, 4, 999, 1]),
            vec![4, 1]
        );
    }

    #[test]
    fn apply_gate() {
        let on = AutoRoleSettings {
            enabled: true,
            role_ids: vec![1],
            include_bots: false,
        };
        assert!(should_apply(&on, false));
        assert!(!should_apply(&on, true));
        let with_bots = AutoRoleSettings {
            include_bots: true,
            ..on.clone()
        };
        assert!(should_apply(&with_bots, true));
        let off = AutoRoleSettings {
            enabled: false,
            ..on
        };
        assert!(!should_apply(&off, false));
    }

    #[test]
    fn parse_selected() {
        assert_eq!(
            parse_selected_role_ids(&["1", "2", "x", " 3 "]),
            vec![1, 2, 3]
        );
        let many: Vec<String> = (1..=15).map(|i| i.to_string()).collect();
        let refs: Vec<&str> = many.iter().map(|s| s.as_str()).collect();
        assert_eq!(parse_selected_role_ids(&refs).len(), MAX_ROLES);
    }
}
