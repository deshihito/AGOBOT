//! パーティゲーム配線の共通部品（バッチ AN）。
//!
//! 各パーティゲーム Cog（core/game/*/cog.py）は「共通ロビーで募集 →
//! チャンネル占有チェック → パネルで進行」という形が共通している。
//! ここではその共通部分（占有管理・募集・モーダル待ち・勝者記録）を寄せる。

use std::collections::HashMap;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ComponentInteraction, CreateInteractionResponse, CreateInteractionResponseFollowup,
    CreateInteractionResponseMessage, CreateMessage, CreateModal, ModalInteraction,
};

use crate::features::{Context, Data, Error};

use super::current_month_key;
use super::lobby::{run_lobby, LobbyMember};

/// チャンネルの占有を開始する。既に同じゲームが進行中なら false。
pub fn try_begin(data: &Data, channel_id: u64, game_id: &'static str) -> bool {
    data.party_active_channels
        .lock()
        .unwrap()
        .insert((channel_id, game_id))
}

/// チャンネルの占有を解放する。
pub fn finish(data: &Data, channel_id: u64, game_id: &'static str) {
    data.party_active_channels
        .lock()
        .unwrap()
        .remove(&(channel_id, game_id));
}

/// 参加者 ID -> 表示名。
pub fn names_of(members: &[LobbyMember]) -> HashMap<u64, String> {
    members
        .iter()
        .map(|m| (m.user_id, m.name.clone()))
        .collect()
}

/// 参加者をメンション列にする。
pub fn mention_list(ids: &[u64]) -> String {
    ids.iter()
        .map(|id| format!("<@{id}>"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// 募集ロビーを共通の形で回す。
///
/// - 中止されたら None（ロビー側が中止表示に差し替える）。
/// - 最低人数に届かなければ不足メッセージを送って None。
/// - `description` はロビー本文の先頭（ゲーム説明）。参加者列は自動で付く。
#[allow(clippy::too_many_arguments)]
pub async fn recruit(
    ctx: Context<'_>,
    title: &str,
    description: &str,
    recruit_seconds: u64,
    min_players: usize,
    max_players: usize,
) -> Result<Option<Vec<LobbyMember>>, Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let host = LobbyMember {
        user_id: ctx.author().id.get(),
        name: ctx.author().name.clone(),
    };
    let host_id = host.user_id;
    let description = description.to_string();
    let note = move |members: &[LobbyMember]| {
        format!(
            "{description}\n<@{host_id}> さんが募集中です。{recruit_seconds}秒以内に参加してください。\n参加者（{}名）: {}",
            members.len(),
            mention_list(&members.iter().map(|m| m.user_id).collect::<Vec<_>>())
        )
    };
    let no_hook = |_: u64| None;
    let (outcome, _lobby_msg) = run_lobby(
        http,
        &shard,
        channel_id,
        host,
        title,
        &note,
        recruit_seconds,
        max_players,
        &no_hook,
    )
    .await?;
    if outcome.cancelled {
        return Ok(None);
    }
    if outcome.members.len() < min_players {
        channel_id
            .send_message(
                http,
                CreateMessage::new().content(format!(
                    "参加者が{min_players}人集まらなかったため、開始できませんでした。"
                )),
            )
            .await?;
        return Ok(None);
    }
    Ok(Some(outcome.members))
}

/// ボタン押下からモーダルを開き、送信を待つ（元: 各 Cog の Modal 起動）。
/// 送信が無ければ（時間切れ）None。
pub async fn prompt_modal(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    modal: CreateModal,
    custom_id: &str,
    user_id: u64,
    timeout_seconds: u64,
) -> Option<ModalInteraction> {
    interaction
        .create_response(http, CreateInteractionResponse::Modal(modal))
        .await
        .ok()?;
    let custom_id = custom_id.to_string();
    serenity::collector::ModalInteractionCollector::new(shard)
        .author_id(serenity::UserId::new(user_id))
        .timeout(Duration::from_secs(timeout_seconds))
        .filter(move |submit| submit.data.custom_id == custom_id)
        .await
}

/// モーダル送信から custom_id の入力値を取り出す。
pub fn modal_field(submit: &ModalInteraction, custom_id: &str) -> String {
    for row in &submit.data.components {
        for component in &row.components {
            if let serenity::ActionRowComponent::InputText(input) = component {
                if input.custom_id == custom_id {
                    return input.value.clone().unwrap_or_default();
                }
            }
        }
    }
    String::new()
}

/// モーダル送信へ ephemeral テキストで応答する。
pub async fn respond_modal_ephemeral(
    http: &serenity::Context,
    interaction: &ModalInteraction,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// ボタン応答済みのあとに ephemeral なフォローアップを送る（本人のみ表示）。
pub async fn followup_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_followup(
            http,
            CreateInteractionResponseFollowup::new()
                .content(content)
                .ephemeral(true),
        )
        .await?;
    Ok(())
}

/// party_ranking へ勝者を記録する（元: party_ranking.shared().record_win）。
pub fn record_wins(data: &Data, guild_id: u64, game_id: &str, winners: &[u64]) {
    record_wins_ranking(&data.party_ranking, guild_id, game_id, winners);
}

/// ランキングストアを直接受ける版（Data を持たない復旧タスク等から使う）。
pub fn record_wins_ranking(
    party_ranking: &std::sync::Mutex<crate::logic::game::hub::party_ranking::PartyRanking>,
    guild_id: u64,
    game_id: &str,
    winners: &[u64],
) {
    if winners.is_empty() {
        return;
    }
    let month = current_month_key();
    let mut ranking = party_ranking.lock().unwrap();
    for winner in winners {
        ranking.record_win(guild_id as i64, *winner as i64, game_id, &month);
    }
}

/// スラッシュコマンド冒頭の共通ガード（占有チェック付きで本体を回す）。
pub async fn run_guarded(
    ctx: Context<'_>,
    game_id: &'static str,
    body: impl std::future::Future<Output = Result<(), Error>>,
) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    if !try_begin(ctx.data(), channel_id, game_id) {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既に同じゲームが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = body.await;
    finish(ctx.data(), channel_id, game_id);
    result
}
