//! 自動ロールのイベント実行部。
//! 元: core/support/server_assist/features/autorole.py の `on_member_join`
//! （設定画面は settings.rs が担当）。
//!
//! Python 版との差分:
//! - ロール表と Bot の最上位ロールは serenity のキャッシュから取る。
//!   ギルドがキャッシュに無い場合は何もしない（Python 版は
//!   member.guild 経由で常に引ける前提）。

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
        let Some(guild) = ctx.cache.guild(guild_id) else {
            return;
        };
        let bot_id = ctx.cache.current_user().id;
        let (roles, top) = guild_role_infos(&guild, bot_id);
        autorole::resolve_role_ids(&roles, top, &current.role_ids)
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
