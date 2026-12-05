//! 自動ロールのイベント実行部。
//! 元: core/support/server_assist/features/autorole.py の `on_member_join`
//! （設定画面は settings.rs が担当）。
//!
//! ロール表と Bot の最上位ロールはキャッシュ優先で、ギルドが
//! キャッシュに無い場合は API で引く。

use poise::serenity_prelude as serenity;
use serenity::{Member, RoleId};

use super::guild_role_infos;
use crate::features::Data;
use crate::logic::support::server_assist::autorole;

/// メンバー参加時の自動ロール付与（Python 版 `on_member_join`）。
pub async fn handle_member_join(ctx: &serenity::Context, data: &Data, member: &Member) {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    let guild_id = member.guild_id;
    let current = autorole::settings(
        &data
            .guild_settings
            .get_section(guild_id.get() as i64, autorole::KEY),
    );
    if !autorole::should_apply(&current, member.user.bot) {
        return;
    }
    let role_ids = {
        let bot_id = ctx.cache.current_user().id;
        // キャッシュ参照（CacheRef は Send でない）を await の前に落とす。
        let cached: Option<Vec<i64>> = ctx.cache.guild(guild_id).map(|guild| {
            let (roles, top) = guild_role_infos(&guild, bot_id);
            autorole::resolve_role_ids(&roles, top, &current.role_ids)
        });
        match cached {
            Some(ids) => ids,
            None => {
                // キャッシュにギルドが無い場合は API でロール表と
                // Bot メンバーを引いて続行する（Python 版は参加イベントの
                // メンバー経由で常に引ける）。
                let Ok(partial) = guild_id.to_partial_guild(&ctx.http).await else {
                    return;
                };
                let gid = guild_id.get() as i64;
                let roles: Vec<crate::logic::support::server_assist::RoleInfo> = partial
                    .roles
                    .values()
                    .map(|role| super::role_info(gid, role))
                    .collect();
                let top = match guild_id.member(ctx, bot_id).await {
                    Ok(bot_member) => {
                        let mut top = partial
                            .roles
                            .get(&serenity::RoleId::new(guild_id.get()))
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
                autorole::resolve_role_ids(&roles, top, &current.role_ids)
            }
        }
    };
    if role_ids.is_empty() {
        return;
    }
    let roles: Vec<RoleId> = role_ids.iter().map(|id| RoleId::new(*id as u64)).collect();
    // Python 版 apply_roles: まとめて1回で付与し、失敗したら警告だけ残す。
    if let Err(error) = member.add_roles(ctx, &roles).await {
        tracing::warn!(
            "自動ロールを付与できませんでした: guild={} member={}: {error}",
            guild_id.get(),
            member.user.id.get()
        );
    }
}
