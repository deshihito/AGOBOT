//! ランダム通話（saito マッチング）の Discord 配線。
//! 元: core/vc/saito.py（SaitoRelay）
//!
//! 仕組み: 全サーバー共通のマッチングキューを持ち、2サーバーが揃うと
//! 両方の VC を接続し、受信音声を相手サーバーへ中継する
//! （receive.rs の RelayTap → live.rs のライブフィード）。
//! テキストも相手サーバーのチャンネルへ中継する（handle_message）。
//!
//! 既知の差分:
//! - Python 版は Opus パケットをそのまま転送する。Rust 版は Songbird の
//!   復号済み PCM を GlobalAudioSource でミックスして転送する。
//! - 参加メンバー一覧の画像（match_image のカード）はテキストで代替。
//! - 通話の再起動復旧は未配線。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, GuildId};

use crate::features::{Context, Data, Error};
use crate::logic::vc::globalvc::GlobalAudioSource;
use crate::logic::vc::saito::{
    format_match_relay, pick_peer, prune_matching_queue, MatchLinks, QueueEntry,
};

use super::live::RelayTap;

/// マッチング全体の状態（Bot 全体で1つ）。
pub struct MatchState {
    pub queue: Vec<QueueEntry>,
    pub links: MatchLinks,
    /// ギルドごとのテキストチャンネル（カード投稿先）。
    pub text_channels: HashMap<u64, u64>,
    /// ギルドごとのボイスチャンネル（生存確認用）。
    pub voice_channels: HashMap<u64, u64>,
}

impl MatchState {
    pub fn new() -> Self {
        Self {
            queue: Vec::new(),
            links: MatchLinks::default(),
            text_channels: HashMap::new(),
            voice_channels: HashMap::new(),
        }
    }
}

impl Default for MatchState {
    fn default() -> Self {
        Self::new()
    }
}

/// ギルド名（キャッシュ参照、無ければ ID 表記）。
fn guild_name(ctx: &serenity::Context, guild_id: u64) -> String {
    ctx.cache
        .guild(GuildId::new(guild_id))
        .map(|g| g.name.clone())
        .unwrap_or_else(|| format!("サーバー {guild_id}"))
}

/// そのギルドのボイスチャンネルに人がいるか（キャッシュ参照）。
fn guild_in_voice(ctx: &serenity::Context, state: &MatchState, guild_id: u64) -> bool {
    let Some(channel_id) = state.voice_channels.get(&guild_id).copied() else {
        return false;
    };
    ctx.cache
        .guild(GuildId::new(guild_id))
        .map(|guild| {
            guild
                .voice_states
                .values()
                .any(|vs| vs.channel_id == Some(ChannelId::new(channel_id)))
        })
        .unwrap_or(false)
}

/// 中継タップを登録する（src → dest）。
fn add_relay(data: &Data, src_guild: u64, dest_guild: u64) {
    let tap = Arc::new(RelayTap {
        dest_guild,
        dest_key: "relay".to_string(),
        mixer: Mutex::new(GlobalAudioSource::new()),
    });
    data.vc
        .relays
        .lock()
        .unwrap()
        .entry(src_guild)
        .or_default()
        .push(tap);
}

/// 2ギルド間の中継タップを両方向とも外す。
fn remove_relays(data: &Data, guild_a: u64, guild_b: u64) {
    let mut relays = data.vc.relays.lock().unwrap();
    for src in [guild_a, guild_b] {
        if let Some(taps) = relays.get_mut(&src) {
            taps.retain(|tap| tap.dest_guild != guild_a && tap.dest_guild != guild_b);
        }
    }
}

/// マッチング開始/参加（元: SaitoRelay の開始導線）。
pub async fn start_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let gid = guild_id.get();
    enum EarlyExit {
        Linked,
        Queued,
        None,
    }
    let early = {
        let state = ctx.data().vc.match_state.lock().unwrap();
        if state.links.is_linked(gid as i64) {
            EarlyExit::Linked
        } else if state.queue.iter().any(|e| e.guild_id == gid as i64) {
            EarlyExit::Queued
        } else {
            EarlyExit::None
        }
    };
    match early {
        EarlyExit::Linked => {
            ctx.send(
                poise::CreateReply::default()
                    .content("既にランダム通話中です。")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
        EarlyExit::Queued => {
            ctx.send(
                poise::CreateReply::default()
                    .content("既に相手を探しています。")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
        EarlyExit::None => {}
    }
    let Some(user_channel) =
        super::user_voice_channel(ctx.serenity_context(), guild_id, ctx.author().id)
    else {
        ctx.send(
            poise::CreateReply::default()
                .content("先にボイスチャンネルに参加してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    ctx.defer().await?;
    if let Err(message) = super::acquire_connection(
        ctx.serenity_context(),
        ctx.data(),
        gid,
        user_channel.get(),
        "match",
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await
    {
        ctx.say(message).await?;
        return Ok(());
    }

    // キューを掃除して相手を探す。
    let peer = {
        let mut state = ctx.data().vc.match_state.lock().unwrap();
        let liveness: HashMap<i64, bool> = state
            .queue
            .iter()
            .map(|e| {
                (
                    e.guild_id,
                    guild_in_voice(ctx.serenity_context(), &state, e.guild_id as u64),
                )
            })
            .collect();
        let refreshed: Vec<QueueEntry> = state
            .queue
            .iter()
            .map(|e| QueueEntry {
                guild_id: e.guild_id,
                in_voice: *liveness.get(&e.guild_id).unwrap_or(&false),
            })
            .collect();
        state.queue = prune_matching_queue(&refreshed, gid as i64);
        match pick_peer(&state.queue, gid as i64) {
            Some(index) => {
                let peer_entry = state.queue.remove(index);
                Some(peer_entry.guild_id as u64)
            }
            None => {
                state.queue.push(QueueEntry {
                    guild_id: gid as i64,
                    in_voice: true,
                });
                state.text_channels.insert(gid, ctx.channel_id().get());
                state.voice_channels.insert(gid, user_channel.get());
                None
            }
        }
    };

    let Some(peer_gid) = peer else {
        ctx.say("🔍 ランダム通話の相手を探しています…（他のサーバーで開始されるとつながります）")
            .await?;
        return Ok(());
    };

    // マッチ成立: リンク・中継・カード。
    let (peer_text, peer_voice) = {
        let mut state = ctx.data().vc.match_state.lock().unwrap();
        state.text_channels.insert(gid, ctx.channel_id().get());
        state.voice_channels.insert(gid, user_channel.get());
        let peer_text_id = state
            .text_channels
            .get(&peer_gid)
            .copied()
            .map(|c| c as i64);
        state.links.link(
            gid as i64,
            peer_gid as i64,
            Some(ctx.channel_id().get() as i64),
            peer_text_id,
        );
        (
            state.text_channels.get(&peer_gid).copied(),
            state.voice_channels.get(&peer_gid).copied(),
        )
    };
    let _ = peer_voice;
    super::live::start_feed(ctx.serenity_context(), &ctx.data().vc, gid, "relay").await;
    super::live::start_feed(ctx.serenity_context(), &ctx.data().vc, peer_gid, "relay").await;
    add_relay(ctx.data(), gid, peer_gid);
    add_relay(ctx.data(), peer_gid, gid);

    let my_name = guild_name(ctx.serenity_context(), gid);
    let peer_name = guild_name(ctx.serenity_context(), peer_gid);
    ctx.say(format!(
        "📞 ランダム通話が始まりました！ 相手サーバー: **{peer_name}**\n声もテキストも相手サーバーへ中継されます。終了は `/voice community match stop`。"
    ))
    .await?;
    if let Some(peer_text) = peer_text {
        let _ = ChannelId::new(peer_text)
            .send_message(
                ctx.serenity_context(),
                serenity::CreateMessage::new().content(format!(
                    "📞 ランダム通話が始まりました！ 相手サーバー: **{my_name}**\n声もテキストも相手サーバーへ中継されます。"
                )),
            )
            .await;
    }
    Ok(())
}

/// マッチング終了/退出（元: SaitoRelay の終了導線）。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let gid = guild_id.get();
    let peer = {
        let mut state = ctx.data().vc.match_state.lock().unwrap();
        state.queue.retain(|e| e.guild_id != gid as i64);
        let peer = state.links.peer_of(gid as i64).map(|p| p as u64);
        state.links.forget(gid as i64);
        state.text_channels.remove(&gid);
        state.voice_channels.remove(&gid);
        peer
    };
    super::release_connection(ctx.serenity_context(), ctx.data(), gid, Some("match")).await;
    if let Some(peer_gid) = peer {
        remove_relays(ctx.data(), gid, peer_gid);
        super::live::stop_feed(&ctx.data().vc, gid, "relay");
        super::live::stop_feed(&ctx.data().vc, peer_gid, "relay");
        let peer_text = ctx
            .data()
            .vc
            .match_state
            .lock()
            .unwrap()
            .text_channels
            .get(&peer_gid)
            .copied();
        // 相手側も通話を終える。
        super::release_connection(ctx.serenity_context(), ctx.data(), peer_gid, Some("match"))
            .await;
        if let Some(peer_text) = peer_text {
            let _ = ChannelId::new(peer_text)
                .send_message(
                    ctx.serenity_context(),
                    serenity::CreateMessage::new()
                        .content("📞 相手サーバーがランダム通話を終了しました。"),
                )
                .await;
        }
        ctx.say("📞 ランダム通話を終了しました。").await?;
    } else {
        ctx.say("📞 ランダム通話の待機をやめました。").await?;
    }
    Ok(())
}

/// テキスト中継（元: 通話中チャット中継）。main.rs の Message フックから。
pub async fn handle_message(ctx: &serenity::Context, msg: &serenity::Message, data: &Data) {
    if msg.author.bot {
        return;
    }
    let Some(guild_id) = msg.guild_id else {
        return;
    };
    let dest = {
        let state = data.vc.match_state.lock().unwrap();
        state.links.chat_dest(msg.channel_id.get() as i64)
    };
    let Some(dest) = dest else {
        return;
    };
    let guild_name = guild_name(ctx, guild_id.get());
    let attachment_urls: Vec<&str> = msg.attachments.iter().map(|a| a.url.as_str()).collect();
    let text = format_match_relay(
        &msg.author.name,
        &guild_name,
        &msg.content,
        &attachment_urls,
    );
    let _ = ChannelId::new(dest as u64)
        .send_message(ctx, serenity::CreateMessage::new().content(text))
        .await;
}

/// /voice community（match）の振り分け。
pub async fn dispatch(ctx: Context<'_>, action: &str) -> Result<(), Error> {
    match action {
        "stop" => stop_impl(ctx).await,
        _ => start_impl(ctx).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_state_queue_and_links() {
        let mut state = MatchState::new();
        state.queue.push(QueueEntry {
            guild_id: 1,
            in_voice: true,
        });
        assert_eq!(pick_peer(&state.queue, 2), Some(0));
        state.links.link(1, 2, Some(10), Some(20));
        assert!(state.links.is_linked(1));
        assert_eq!(state.links.chat_dest(10), Some(20));
        // forget は片側分のみ解除する（ロジック側の仕様）。
        state.links.forget(1);
        assert!(!state.links.is_linked(1));
        state.links.forget(2);
        assert!(!state.links.is_linked(2));
    }
}
