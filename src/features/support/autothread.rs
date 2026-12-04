//! 自動スレッドのイベント実行部。
//! 元: core/support/server_assist/features/autothread.py の `on_message`
//! （設定画面は settings.rs が担当）。
//!
//! 作成は Python 版どおりバックグラウンドタスクで行う。同時タスク数の
//! 上限も Python 版と同じ MAX_PENDING_TASKS。

use std::sync::atomic::Ordering;

use poise::serenity_prelude as serenity;
use serenity::{AutoArchiveDuration, CreateThread, Message};

use crate::features::Data;
use crate::logic::support::server_assist::autothread;

fn archive_duration(minutes: i64) -> AutoArchiveDuration {
    match minutes {
        60 => AutoArchiveDuration::OneHour,
        4320 => AutoArchiveDuration::ThreeDays,
        10080 => AutoArchiveDuration::OneWeek,
        _ => AutoArchiveDuration::OneDay,
    }
}

/// Bot がそのチャンネルで公開スレッドを作れるか。引けない場合は None
/// （Python 版は例外時にそのまま続行する）。
fn bot_can_create(ctx: &serenity::Context, msg: &Message) -> Option<bool> {
    let guild_id = msg.guild_id?;
    let guild = ctx.cache.guild(guild_id)?;
    let channel = guild.channels.get(&msg.channel_id)?;
    let bot_id = ctx.cache.current_user().id;
    let member = guild.members.get(&bot_id)?;
    let perms = guild.user_permissions_in(channel, member);
    Some(perms.create_public_threads())
}

/// メッセージ監視（Python 版 `on_message`）。
pub async fn handle_message(ctx: &serenity::Context, data: &Data, msg: &Message) {
    let Some(guild_id) = msg.guild_id else {
        return;
    };
    data.guild_settings.ensure_loaded(data.monotonic_now());
    let current = autothread::settings(
        &data
            .guild_settings
            .get_section(guild_id.get() as i64, autothread::KEY),
    );
    if !autothread::should_thread(
        &current,
        msg.author.bot,
        msg.channel_id.get() as i64,
        bot_can_create(ctx, msg),
        msg.thread.is_some(),
    ) {
        return;
    }
    {
        let mut seen = data.assist.autothread_seen.lock().unwrap();
        if !seen.remember(msg.id.get() as i64) {
            return;
        }
    }
    if data.assist.autothread_pending.load(Ordering::SeqCst) >= autothread::MAX_PENDING_TASKS {
        tracing::debug!(
            "自動スレッドの待ちタスクが上限に達しました: guild={} channel={}",
            guild_id.get(),
            msg.channel_id.get()
        );
        return;
    }
    let pending = data.assist.autothread_pending.clone();
    pending.fetch_add(1, Ordering::SeqCst);
    let ctx = ctx.clone();
    let channel_id = msg.channel_id;
    let message_id = msg.id;
    let name = autothread::thread_name(&msg.content);
    let builder =
        CreateThread::new(name).auto_archive_duration(archive_duration(current.archive_minutes));
    tokio::spawn(async move {
        if let Err(error) = channel_id
            .create_thread_from_message(&ctx, message_id, builder)
            .await
        {
            tracing::warn!(
                "自動スレッドを作成できませんでした: guild={} channel={}: {error}",
                guild_id.get(),
                channel_id.get()
            );
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_duration_maps_choices() {
        assert_eq!(archive_duration(60), AutoArchiveDuration::OneHour);
        assert_eq!(archive_duration(1440), AutoArchiveDuration::OneDay);
        assert_eq!(archive_duration(4320), AutoArchiveDuration::ThreeDays);
        assert_eq!(archive_duration(10080), AutoArchiveDuration::OneWeek);
    }
}
