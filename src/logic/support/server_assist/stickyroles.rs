//! ロール復元（sticky roles）の純粋ロジック。
//! 元: core/support/server_assist/features/stickyroles.py
//!
//! 設定の正規化、復元対象ロールの絞り込み、退出時の保存計画と
//! 再参加時の復元計画を移植する。KVStore への実保存とロールの
//! 実付与は対象外（計画だけを返し、実行と成否に応じた後処理は
//! 配線側の責務）。

use super::{setting_bool, Json, RoleInfo};
use std::collections::HashMap;

pub const KEY: &str = "stickyroles";
pub const LABEL: &str = "ロール復元";
pub const DESCRIPTION: &str = "退出したメンバーのロールを保存し、再参加時に戻します。";
pub const ORDER: u32 = 130;

pub const MAX_ROLES: usize = 25;

/// KVStore の名前空間（`KVStore("server_assist_stickyroles")`）。
pub const STORE_NAMESPACE: &str = "server_assist_stickyroles";

/// ロール復元の設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickyRolesSettings {
    pub enabled: bool,
    /// 既定は True（Python 版の `raw.get("ignore_bots", True)`）。
    pub ignore_bots: bool,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
pub fn settings(raw: &Json) -> StickyRolesSettings {
    StickyRolesSettings {
        enabled: setting_bool(raw, "enabled"),
        ignore_bots: match raw.get("ignore_bots") {
            Some(value) => value.truthy(),
            None => true,
        },
    }
}

/// 保存キー（`"{guild_id}:{user_id}"`）。
pub fn cache_key(guild_id: i64, user_id: i64) -> String {
    format!("{}:{}", guild_id, user_id)
}

/// 対象メンバーを保存/復元の処理から外すかどうか。
fn skipped(settings: &StickyRolesSettings, is_bot: bool) -> bool {
    !settings.enabled || (settings.ignore_bots && is_bot)
}

/// `_assignable_roles`: 復元してよいロールだけを残す。
/// None（取得できないロール）・@everyone・managed・Bot の最上位以上の
/// ロールを除き、重複を除いて MAX_ROLES 件まで。
pub fn restorable_role_ids(roles: &[Option<RoleInfo>], bot_top_position: Option<i32>) -> Vec<i64> {
    let mut result: Vec<i64> = Vec::new();
    for role in roles.iter().flatten() {
        if role.is_default || role.managed {
            continue;
        }
        if let Some(top) = bot_top_position {
            if role.position >= top {
                continue;
            }
        }
        if !result.contains(&role.id) {
            result.push(role.id);
        }
    }
    result.truncate(MAX_ROLES);
    result
}

/// 退出時の保存計画。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovePlan {
    /// 機能が無効、または Bot を除外する設定で対象が Bot。
    Skip,
    /// ロール一覧を保存する。
    Store(Vec<i64>),
    /// 保存できるロールが無いので、既存の保存を消す。
    Delete,
}

/// `on_member_remove` の計画: 退出メンバーのロールを保存するか。
pub fn plan_remove(
    settings: &StickyRolesSettings,
    is_bot: bool,
    member_roles: &[Option<RoleInfo>],
    bot_top_position: Option<i32>,
) -> RemovePlan {
    if skipped(settings, is_bot) {
        return RemovePlan::Skip;
    }
    let role_ids = restorable_role_ids(member_roles, bot_top_position);
    if role_ids.is_empty() {
        RemovePlan::Delete
    } else {
        RemovePlan::Store(role_ids)
    }
}

/// 再参加時の復元計画。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinPlan {
    /// 機能が無効、Bot 除外、または保存が無い。
    Skip,
    /// このロールを付与する。付与に成功したら保存を消す。
    /// 権限不足などで失敗したら保存は消さない（Python 版どおり）。
    Grant(Vec<i64>),
    /// 復元できるロールが残っていないので、保存だけ消す。
    ClearOnly,
}

/// `on_member_join` の計画: 保存済みロールをどう復元するか。
/// `guild_roles` はギルドのロール表（ID → ロール）で、保存済み ID の
/// 解決に使う（引けない ID は None として絞り込みに渡る）。
pub fn plan_join(
    settings: &StickyRolesSettings,
    is_bot: bool,
    stored: Option<&[i64]>,
    guild_roles: &HashMap<i64, RoleInfo>,
    bot_top_position: Option<i32>,
) -> JoinPlan {
    if skipped(settings, is_bot) {
        return JoinPlan::Skip;
    }
    let stored = match stored {
        Some(ids) if !ids.is_empty() => ids,
        _ => return JoinPlan::Skip,
    };
    let resolved: Vec<Option<RoleInfo>> = stored
        .iter()
        .map(|id| guild_roles.get(id).copied())
        .collect();
    let role_ids = restorable_role_ids(&resolved, bot_top_position);
    if role_ids.is_empty() {
        JoinPlan::ClearOnly
    } else {
        JoinPlan::Grant(role_ids)
    }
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

    fn member_roles() -> Vec<Option<RoleInfo>> {
        vec![
            Some(role(1, 1)),
            Some(RoleInfo {
                managed: true,
                ..role(2, 200)
            }),
            Some(role(3, 100)),
            Some(role(4, 99)),
            None,
            Some(role(1, 1)),
            Some(RoleInfo {
                is_default: true,
                ..role(5, 1)
            }),
        ]
    }

    #[test]
    fn settings_matches_oracle() {
        assert_eq!(
            settings(&obj(vec![])),
            StickyRolesSettings {
                enabled: false,
                ignore_bots: true
            }
        );
        assert_eq!(
            settings(&obj(vec![
                ("enabled", Json::Int(1)),
                ("ignore_bots", Json::Bool(false)),
            ])),
            StickyRolesSettings {
                enabled: true,
                ignore_bots: false
            }
        );
        assert_eq!(cache_key(123, 456), "123:456");
        assert_eq!(STORE_NAMESPACE, "server_assist_stickyroles");
    }

    #[test]
    fn restorable_matches_oracle() {
        // Bot の最上位が position 100: [1, 4]（100 のロールは >= で落ちる）
        assert_eq!(restorable_role_ids(&member_roles(), Some(100)), vec![1, 4]);
        // 最上位が取得できないとき: [1, 3, 4]
        assert_eq!(restorable_role_ids(&member_roles(), None), vec![1, 3, 4]);
        // 上限 25 件
        let many: Vec<Option<RoleInfo>> = (30..70).map(|id| Some(role(id, 1))).collect();
        let got = restorable_role_ids(&many, Some(100));
        assert_eq!(got, (30..55).collect::<Vec<i64>>());
    }

    #[test]
    fn remove_plan() {
        let on = StickyRolesSettings {
            enabled: true,
            ignore_bots: true,
        };
        assert_eq!(
            plan_remove(&on, false, &member_roles(), Some(100)),
            RemovePlan::Store(vec![1, 4])
        );
        assert_eq!(
            plan_remove(&on, true, &member_roles(), Some(100)),
            RemovePlan::Skip
        );
        assert_eq!(
            plan_remove(&on, false, &[None], Some(100)),
            RemovePlan::Delete
        );
        let off = StickyRolesSettings {
            enabled: false,
            ..on
        };
        assert_eq!(
            plan_remove(&off, false, &member_roles(), Some(100)),
            RemovePlan::Skip
        );
    }

    #[test]
    fn join_plan() {
        let on = StickyRolesSettings {
            enabled: true,
            ignore_bots: true,
        };
        let mut guild_roles = HashMap::new();
        guild_roles.insert(1, role(1, 1));
        guild_roles.insert(3, role(3, 100));
        guild_roles.insert(4, role(4, 99));
        // 保存 [1, 3, 4, 999]: 3 は序列で落ち、999 は引けない
        assert_eq!(
            plan_join(&on, false, Some(&[1, 3, 4, 999]), &guild_roles, Some(100)),
            JoinPlan::Grant(vec![1, 4])
        );
        // 復元できるものが無ければ保存だけ消す
        assert_eq!(
            plan_join(&on, false, Some(&[3, 999]), &guild_roles, Some(100)),
            JoinPlan::ClearOnly
        );
        assert_eq!(
            plan_join(&on, false, None, &guild_roles, Some(100)),
            JoinPlan::Skip
        );
        assert_eq!(
            plan_join(&on, false, Some(&[]), &guild_roles, Some(100)),
            JoinPlan::Skip
        );
        assert_eq!(
            plan_join(&on, true, Some(&[1]), &guild_roles, Some(100)),
            JoinPlan::Skip
        );
    }
}
