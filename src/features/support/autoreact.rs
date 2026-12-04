//! 自動リアクションのイベント実行部。
//! 元: core/support/server_assist/features/autoreact.py の `on_message`
//! （設定画面・絵文字モーダルは settings.rs が担当）。
//!
//! 付与は Python 版どおりバックグラウンドタスクで行い、メッセージ処理
//! 本体をレート制限待ちで止めない。同時タスク数の上限も Python 版と
//! 同じ MAX_TASKS。

use std::sync::atomic::Ordering;

use poise::serenity_prelude as serenity;
use serenity::{Message, ReactionType};

use crate::features::Data;
use crate::logic::support::server_assist::autoreact;

/// 絵文字文字列を ReactionType にする（Unicode / `<:name:id>` / `<a:name:id>`）。
pub fn reaction_type(raw: &str) -> ReactionType {
    let trimmed = raw.trim();
    if trimmed.starts_with('<') && trimmed.ends_with('>') {
        let inner = &trimmed[1..trimmed.len() - 1];
        let animated = inner.starts_with("a:");
        let body = inner.strip_prefix("a:").unwrap_or(inner);
        let body = body.strip_prefix(':').unwrap_or(body);
        if let Some((name, id)) = body.rsplit_once(':') {
            if let Ok(id) = id.parse::<u64>() {
                return ReactionType::Custom {
                    animated,
                    id: serenity::EmojiId::new(id),
                    name: Some(name.to_string()),
                };
            }
        }
    }
    ReactionType::Unicode(trimmed.to_string())
}

/// Bot のチャンネル権限 (read_message_history, add_reactions) を取る。
/// チャンネルがキャッシュに無い等で引けない場合は None（Python 版は
/// 例外時にそのまま続行する）。
fn bot_permissions(ctx: &serenity::Context, msg: &Message) -> Option<(bool, bool)> {
    let guild_id = msg.guild_id?;
    let guild = ctx.cache.guild(guild_id)?;
    let channel = guild.channels.get(&msg.channel_id)?;
    let bot_id = ctx.cache.current_user().id;
    let member = guild.members.get(&bot_id)?;
    let perms = guild.user_permissions_in(channel, member);
    Some((perms.read_message_history(), perms.add_reactions()))
}

/// メッセージ監視（Python 版 `on_message`）。
pub async fn handle_message(ctx: &serenity::Context, data: &Data, msg: &Message) {
    let Some(guild_id) = msg.guild_id else {
        return;
    };
    data.guild_settings.ensure_loaded(data.monotonic_now());
    let current = autoreact::settings(
        &data
            .guild_settings
            .get_section(guild_id.get() as i64, autoreact::KEY),
    );
    let permissions = bot_permissions(ctx, msg);
    if !autoreact::should_react(
        &current,
        msg.author.bot,
        msg.channel_id.get() as i64,
        permissions,
    ) {
        return;
    }
    {
        let mut seen = data.assist.autoreact_seen.lock().unwrap();
        if !seen.remember(msg.id.get() as i64) {
            return;
        }
    }
    if data.assist.autoreact_pending.load(Ordering::SeqCst) >= autoreact::MAX_TASKS {
        tracing::debug!(
            "自動リアクションの待ちタスクが上限に達しました: guild={}",
            guild_id.get()
        );
        return;
    }
    // レート制限待ちで他の処理を止めないよう、付与は背景タスクで行う。
    let pending = data.assist.autoreact_pending.clone();
    pending.fetch_add(1, Ordering::SeqCst);
    let ctx = ctx.clone();
    let msg = msg.clone();
    let emojis = current.emojis.clone();
    tokio::spawn(async move {
        for emoji in &emojis {
            if let Err(error) = msg.react(&ctx, reaction_type(emoji)).await {
                tracing::warn!(
                    "自動リアクションを付けられませんでした: message={} emoji={}: {error}",
                    msg.id.get(),
                    emoji
                );
            }
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaction_type_parses() {
        assert_eq!(reaction_type("👍"), ReactionType::Unicode("👍".to_string()));
        match reaction_type("<:custom:123456789>") {
            ReactionType::Custom { animated, id, name } => {
                assert!(!animated);
                assert_eq!(id.get(), 123456789);
                assert_eq!(name.as_deref(), Some("custom"));
            }
            other => panic!("unexpected: {other:?}"),
        }
        match reaction_type("<a:party:42>") {
            ReactionType::Custom { animated, id, .. } => {
                assert!(animated);
                assert_eq!(id.get(), 42);
            }
            other => panic!("unexpected: {other:?}"),
        }
        // 解釈できないものは Unicode としてそのまま渡す（Discord 側で弾かれる）
        assert_eq!(
            reaction_type("<:broken>"),
            ReactionType::Unicode("<:broken>".to_string())
        );
    }
}
