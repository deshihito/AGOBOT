//! AutoMod のイベント実行部。
//! 元: core/support/server_assist/features/automod.py の `on_message`
//! （設定画面は settings.rs が担当）。
//!
//! 違反検知（単一メッセージ／連投／横断）はロジック側の純関数と
//! トラッカーを使い、ここでは削除・タイムアウト・ログ送信だけを行う。
//!
//! Python 版との差分:
//! - 投稿者のギルド権限はメッセージ付帯→キャッシュ→API→ロール表
//!   合成の順で判定する（discord.py の guild_permissions 相当）。
//! - タイムアウト可否は Bot のメンバー権限（moderate_members）を
//!   キャッシュから判定する。

use std::time::{SystemTime, UNIX_EPOCH};

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, CreateEmbed, CreateMessage, Mentionable, Message, Timestamp};

use crate::features::Data;
use crate::logic::support::server_assist::automod::{
    self, AutoModSettings, CrossSpamTracker, SpamTracker,
};

/// 連投・横断検知の状態一式（Python 版 automod のモジュール global）。
pub struct AutoModTrackers {
    pub spam: SpamTracker,
    pub cross: CrossSpamTracker,
}

impl Default for AutoModTrackers {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoModTrackers {
    pub fn new() -> Self {
        AutoModTrackers {
            spam: SpamTracker::new(),
            cross: CrossSpamTracker::new(),
        }
    }
}

/// ログ Embed（Python 版 `_log_embed`）。
fn log_embed(msg: &Message, reason: &str, timeout_minutes: i64) -> CreateEmbed {
    let content = msg.content.trim();
    let content = if content.is_empty() {
        "*本文なし*".to_string()
    } else {
        content.chars().take(1000).collect()
    };
    let mut embed = CreateEmbed::new()
        .title("AutoMod")
        .description(format!("理由: **{reason}**"))
        .colour(0xFFFFFF)
        .field(
            "ユーザー",
            format!("{} / ID {}", msg.author.mention(), msg.author.id.get()),
            false,
        )
        .field("チャンネル", format!("<#{}>", msg.channel_id.get()), false)
        .field("内容", content, false);
    if timeout_minutes > 0 {
        embed = embed.footer(serenity::CreateEmbedFooter::new(format!(
            "{timeout_minutes}分のタイムアウトも適用"
        )));
    }
    embed
}

/// Bot がそのチャンネルでメッセージを管理できるか（キャッシュ判定）。
fn bot_can_manage_messages(ctx: &serenity::Context, msg: &Message) -> bool {
    let Some(guild_id) = msg.guild_id else {
        return false;
    };
    let Some(guild) = ctx.cache.guild(guild_id) else {
        return false;
    };
    let Some(channel) = guild.channels.get(&msg.channel_id) else {
        return false;
    };
    let bot_id = ctx.cache.current_user().id;
    let Some(member) = guild.members.get(&bot_id) else {
        return false;
    };
    guild.user_permissions_in(channel, member).manage_messages()
}

/// Bot にメンバー制限（タイムアウト）権限があるか（キャッシュ判定）。
fn bot_can_moderate(ctx: &serenity::Context, guild_id: serenity::GuildId) -> bool {
    let Some(guild) = ctx.cache.guild(guild_id) else {
        return false;
    };
    let bot_id = ctx.cache.current_user().id;
    let Some(member) = guild.members.get(&bot_id) else {
        return false;
    };
    member
        .permissions
        .map(|perms| perms.moderate_members())
        .unwrap_or(false)
}

/// 投稿者のギルド権限 (管理者, メッセージ管理) を引く。
/// メッセージ付帯のメンバー情報→キャッシュ→API の順に解決し、
/// 権限値が直接引けない場合はギルドのロール表から合成する
/// （discord.py の guild_permissions 相当）。
async fn author_permissions(ctx: &serenity::Context, msg: &Message) -> (bool, bool) {
    if let Some(perms) = msg.member.as_ref().and_then(|member| member.permissions) {
        return (perms.administrator(), perms.manage_messages());
    }
    let Some(guild_id) = msg.guild_id else {
        return (false, false);
    };
    let Ok(member) = guild_id.member(ctx, msg.author.id).await else {
        return (false, false);
    };
    if let Some(perms) = member.permissions {
        return (perms.administrator(), perms.manage_messages());
    }
    // ロール表から合成する: @everyone + 所持ロールの和集合、
    // ギルド所有者は全権限。
    // キャッシュ参照（CacheRef は Send でない）を await の前に落とす。
    let cached_guild = ctx
        .cache
        .guild(guild_id)
        .map(|guild| (guild.owner_id, guild.roles.clone()));
    let (owner_id, roles) = match cached_guild {
        Some(pair) => pair,
        None => match guild_id.to_partial_guild(&ctx.http).await {
            Ok(guild) => (guild.owner_id, guild.roles),
            Err(_) => return (false, false),
        },
    };
    if owner_id == msg.author.id {
        return (true, true);
    }
    let mut combined = roles
        .get(&serenity::RoleId::new(guild_id.get()))
        .map(|role| role.permissions)
        .unwrap_or(serenity::Permissions::empty());
    for role_id in &member.roles {
        if let Some(role) = roles.get(role_id) {
            combined |= role.permissions;
        }
    }
    (combined.administrator(), combined.manage_messages())
}

/// メッセージ監視（Python 版 `on_message`）。
pub async fn handle_message(ctx: &serenity::Context, data: &Data, msg: &Message) {
    let Some(guild_id) = msg.guild_id else {
        return;
    };
    data.guild_settings.ensure_loaded(data.monotonic_now());
    let current: AutoModSettings = automod::settings(
        &data
            .guild_settings
            .get_section(guild_id.get() as i64, automod::KEY),
    );
    if !current.enabled {
        return;
    }
    let (administrator, manage_messages) = author_permissions(ctx, msg).await;
    if automod::is_exempt(true, msg.author.bot, administrator, manage_messages) {
        return;
    }
    let gid = guild_id.get() as i64;
    let uid = msg.author.id.get() as i64;
    let now = data.monotonic_now();
    let reason = automod::detect_violation(&msg.content, msg.mentions.len() as i64, &current)
        .or_else(|| {
            let mut trackers = data.assist.automod_trackers.lock().unwrap();
            trackers
                .cross
                .detect_cross_spam(
                    &msg.content,
                    &current,
                    gid,
                    uid,
                    msg.channel_id.get() as i64,
                    now,
                )
                .or_else(|| {
                    trackers
                        .spam
                        .detect_spam(&msg.content, &current, gid, uid, now)
                })
        });
    let Some(reason) = reason else {
        return;
    };
    // Bot に削除権限が無ければ、削除もタイムアウトもログもしない。
    if !bot_can_manage_messages(ctx, msg) {
        return;
    }
    if let Err(error) = msg.delete(ctx).await {
        tracing::debug!(
            "AutoMod: メッセージを削除できませんでした: {}: {error}",
            msg.id.get()
        );
        return;
    }
    // タイムアウト（Bot にメンバー制限権限があるときだけ）。
    let timeout_minutes = current.timeout_minutes;
    if timeout_minutes > 0 && bot_can_moderate(ctx, guild_id) {
        let until = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64 + timeout_minutes * 60)
            .unwrap_or(0);
        if let Ok(timestamp) = Timestamp::from_unix_timestamp(until) {
            match guild_id.member(ctx, msg.author.id).await {
                Ok(mut member) => {
                    if let Err(error) = member
                        .disable_communication_until_datetime(ctx, timestamp)
                        .await
                    {
                        tracing::debug!(
                            "AutoMod: タイムアウトできませんでした: {}: {error}",
                            msg.author.id.get()
                        );
                    }
                }
                Err(error) => {
                    tracing::debug!("AutoMod: メンバーを取得できませんでした: {error}");
                }
            }
        }
    }
    // ログ送信。
    if let Some(log_channel_id) = current.log_channel_id {
        let channel = ChannelId::new(log_channel_id as u64);
        let message = CreateMessage::new().embed(log_embed(msg, &reason, timeout_minutes));
        if let Err(error) = channel.send_message(ctx, message).await {
            tracing::debug!("AutoMod: ログを送信できませんでした: guild={gid}: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trackers_start_empty() {
        let mut trackers = AutoModTrackers::new();
        let settings = AutoModSettings {
            enabled: true,
            log_channel_id: None,
            block_invites: false,
            block_links: false,
            max_mentions: 0,
            caps_percent: 0,
            timeout_minutes: 0,
            spam_count: 3,
            cross_count: 0,
            raid_users: 0,
        };
        assert_eq!(
            trackers.spam.detect_spam("hello", &settings, 1, 2, 0.0),
            None
        );
        assert_eq!(
            trackers
                .cross
                .detect_cross_spam("hello world", &settings, 1, 2, 3, 0.0),
            None
        );
    }
}
