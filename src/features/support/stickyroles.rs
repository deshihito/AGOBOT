//! ロール復元（sticky roles）のイベント実行部。
//! 元: core/support/server_assist/features/stickyroles.py の
//! `on_member_remove` / `on_member_join`（設定画面は settings.rs が担当）。
//!
//! 保存先は Python 版と同じ KV namespace（server_assist_stickyroles）、
//! キーは `"{guild_id}:{user_id}"`、値はロール ID の配列。
//!
//! Python 版との差分:
//! - ロール表は serenity のキャッシュから取る。退出時にメンバー情報
//!   （member_data_if_available）が無い場合はロールが分からないため
//!   保存しない（Python 版はイベントで常にメンバーを受け取る）。

use std::collections::HashMap;

use poise::serenity_prelude as serenity;
use serenity::{GuildId, Member, RoleId, User};

use super::{from_assist, guild_role_infos, role_info};
use crate::features::Data;
use crate::logic::support::common::Json as CommonJson;
use crate::logic::support::server_assist::stickyroles::{self, JoinPlan, RemovePlan};
use crate::logic::support::server_assist::Json as AssistJson;
use crate::logic::support::server_assist::RoleInfo;

fn load_stored(data: &Data, key: &str) -> Option<Vec<i64>> {
    match data.assist.stickyroles_entries.get(key) {
        Some(CommonJson::Arr(values)) => Some(
            values
                .iter()
                .filter_map(|value| match value {
                    CommonJson::Int(n) => Some(*n),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    }
}

fn store_roles(data: &Data, key: &str, role_ids: &[i64]) {
    let value = AssistJson::Arr(role_ids.iter().map(|id| AssistJson::Int(*id)).collect());
    data.assist
        .stickyroles_entries
        .put(key, from_assist(&value));
}

/// メンバー退出時: 復元対象ロールを保存する（Python 版 `on_member_remove`）。
pub async fn handle_member_remove(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    user: &User,
    member: Option<&Member>,
) {
    // イベントにメンバーが付いていない場合はキャッシュのギルド
    // メンバー表から引く（discord.py は state の Member を渡す）。
    let cached_member;
    let member = match member {
        Some(member) => member,
        None => {
            cached_member = ctx
                .cache
                .guild(guild_id)
                .and_then(|guild| guild.members.get(&user.id).cloned());
            match &cached_member {
                Some(member) => member,
                None => return,
            }
        }
    };
    data.guild_settings.ensure_loaded(data.monotonic_now());
    let gid = guild_id.get() as i64;
    let current = stickyroles::settings(&data.guild_settings.get_section(gid, stickyroles::KEY));
    let plan = {
        let bot_id = ctx.cache.current_user().id;
        // ロール表と Bot 最上位はキャッシュ→API の順で引く。
        // キャッシュ参照（CacheRef は Send でない）を await の前に落とす。
        let cached_roles = ctx.cache.guild(guild_id).map(|guild| {
            let (infos, top) = guild_role_infos(&guild, bot_id);
            let _ = infos;
            (guild.roles.clone(), top)
        });
        let (roles, top) = match cached_roles {
            Some(pair) => pair,
            None => {
                let Ok(partial) = guild_id.to_partial_guild(&ctx.http).await else {
                    return;
                };
                let top = match guild_id.member(ctx, bot_id).await {
                    Ok(bot_member) => {
                        let mut top = partial
                            .roles
                            .get(&RoleId::new(guild_id.get()))
                            .map(|role| i32::from(role.position))
                            .unwrap_or(0);
                        for role_id in &bot_member.roles {
                            if let Some(role) = partial.roles.get(role_id) {
                                top = top.max(i32::from(role.position));
                            }
                        }
                        Some(top)
                    }
                    Err(_) => None,
                };
                (partial.roles, top)
            }
        };
        // Python 版 member.roles は @everyone を含む一覧。
        let mut member_roles: Vec<Option<RoleInfo>> = Vec::new();
        if let Some(everyone) = roles.get(&RoleId::new(guild_id.get())) {
            member_roles.push(Some(role_info(gid, everyone)));
        }
        for role_id in &member.roles {
            member_roles.push(roles.get(role_id).map(|role| role_info(gid, role)));
        }
        stickyroles::plan_remove(&current, user.bot, &member_roles, top)
    };
    let key = stickyroles::cache_key(gid, user.id.get() as i64);
    match plan {
        RemovePlan::Skip => {}
        RemovePlan::Store(role_ids) => store_roles(data, &key, &role_ids),
        RemovePlan::Delete => {
            data.assist.stickyroles_entries.remove(&key);
        }
    }
}

/// メンバー再参加時: 保存済みロールを復元する（Python 版 `on_member_join`）。
/// 付与に成功したときだけ保存を消す（失敗時は残す。Python 版どおり）。
pub async fn handle_member_join(ctx: &serenity::Context, data: &Data, member: &Member) {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    let guild_id = member.guild_id;
    let gid = guild_id.get() as i64;
    let current = stickyroles::settings(&data.guild_settings.get_section(gid, stickyroles::KEY));
    let key = stickyroles::cache_key(gid, member.user.id.get() as i64);
    let stored = load_stored(data, &key);
    let plan = {
        let Some(guild) = ctx.cache.guild(guild_id) else {
            return;
        };
        let bot_id = ctx.cache.current_user().id;
        let (roles, top) = guild_role_infos(&guild, bot_id);
        let guild_roles: HashMap<i64, RoleInfo> =
            roles.iter().map(|role| (role.id, *role)).collect();
        stickyroles::plan_join(
            &current,
            member.user.bot,
            stored.as_deref(),
            &guild_roles,
            top,
        )
    };
    match plan {
        JoinPlan::Skip => {}
        JoinPlan::ClearOnly => {
            data.assist.stickyroles_entries.remove(&key);
        }
        JoinPlan::Grant(role_ids) => {
            let roles: Vec<RoleId> = role_ids.iter().map(|id| RoleId::new(*id as u64)).collect();
            match member.add_roles(ctx, &roles).await {
                Ok(()) => {
                    data.assist.stickyroles_entries.remove(&key);
                }
                Err(error) => {
                    tracing::warn!(
                        "ロール復元に失敗しました: guild={} member={}: {error}",
                        gid,
                        member.user.id.get()
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_value_shape() {
        // 保存形式は Python 版と同じ「ロール ID の配列」。
        let value = AssistJson::Arr(vec![AssistJson::Int(10), AssistJson::Int(20)]);
        let common = from_assist(&value);
        assert_eq!(
            common,
            CommonJson::Arr(vec![CommonJson::Int(10), CommonJson::Int(20)])
        );
        let back = super::super::to_assist(&common);
        assert_eq!(back, value);
    }
}
