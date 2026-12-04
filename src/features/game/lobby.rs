//! パーティーゲーム共通の募集ロビー配線。
//! 元: core/game/hub/game_v2.py の LobbyView（参加/退出/開始/中止ボタン）。
//!
//! Python 版の各 Cog は start_recruit の中でロビーを出し、募集時間
//! （RECRUIT_SECONDS）のあいだ started / cancelled をポーリングして、
//! 時間切れならその時点の参加者でそのまま始める。ここでは同じ意味を
//! コンポーネントコレクタで実装し、(結果, ロビーのメッセージ) を返す。
//! 中止された場合だけ、ロビーのメッセージを「募集は中止されました。」に
//! 差し替えてから返す（開始・時間切れの場合は呼び出し側が差し替える）。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateModal,
    Message, ModalInteraction,
};

use crate::features::Error;

/// ロビーの参加者（参加順。先頭がホスト）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyMember {
    pub user_id: u64,
    /// 表示名（ニックネーム優先、無ければユーザー名）。
    pub name: String,
}

/// ロビーの結果。
#[derive(Debug)]
pub struct LobbyOutcome {
    pub members: Vec<LobbyMember>,
    pub cancelled: bool,
}

/// インタラクションから表示名を取る（member_ref と同じ優先順位）。
fn display_name(interaction: &ComponentInteraction) -> String {
    interaction
        .member
        .as_ref()
        .and_then(|m| m.nick.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| interaction.user.name.clone())
}

/// ボタン押下へ ephemeral テキストで応答する。
pub(crate) async fn respond_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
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

/// ロビーのボタン列（参加/退出/開始/中止）。
fn lobby_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("lobby:join")
            .label("参加する")
            .style(ButtonStyle::Success),
        CreateButton::new("lobby:leave")
            .label("抜ける")
            .style(ButtonStyle::Secondary),
        CreateButton::new("lobby:start")
            .label("開始する（ホスト）")
            .style(ButtonStyle::Primary),
        CreateButton::new("lobby:cancel")
            .label("中止する（ホスト）")
            .style(ButtonStyle::Danger),
    ])]
}

fn lobby_embed(title: &str, body: &str) -> CreateEmbed {
    CreateEmbed::new().title(title).description(body)
}

/// ボタン押下からモーダルを開き、送信を待つ（gambling の prompt_modal と同型）。
/// custom_id が一致し、本人が送ったものだけを返す。
pub async fn prompt_modal(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    modal: CreateModal,
    custom_id: &str,
    owner_id: u64,
    timeout: Duration,
) -> Option<ModalInteraction> {
    interaction
        .create_response(http, CreateInteractionResponse::Modal(modal))
        .await
        .ok()?;
    let custom_id = custom_id.to_string();
    serenity::collector::ModalInteractionCollector::new(shard)
        .author_id(serenity::UserId::new(owner_id))
        .timeout(timeout)
        .filter(move |submit| submit.data.custom_id == custom_id)
        .await
}

/// ボタン押下へ ephemeral メッセージ（コンポーネント付き）で応答し、
/// そのメッセージを返す。以後の操作はこのメッセージへの
/// await_component_interactions で受ける（手札など本人だけが見える操作用）。
pub async fn start_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
    components: Vec<CreateActionRow>,
) -> Result<Message, Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .components(components)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(interaction.get_response(http).await?)
}

/// 募集ロビーを表示し、開始・中止・時間切れまで進行する。
///
/// - `note`: 現在の参加者列からロビー本文を作る（各ゲームの文面）。
/// - `join_hook`: 参加直前の追加チェック。Some(文面) を返すと参加を断り、
///   その文面を本人にだけ見せる（じゃんけんの逮捕中チェック等）。
#[allow(clippy::too_many_arguments)]
pub async fn run_lobby(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    channel_id: serenity::ChannelId,
    host: LobbyMember,
    title: &str,
    note: &(dyn Fn(&[LobbyMember]) -> String + Sync),
    recruit_seconds: u64,
    max_players: usize,
    join_hook: &(dyn Fn(u64) -> Option<String> + Sync),
) -> Result<(LobbyOutcome, serenity::Message), Error> {
    let host_id = host.user_id;
    let mut members: Vec<LobbyMember> = vec![host];
    let message = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(lobby_embed(title, &note(&members)))
                .components(lobby_components()),
        )
        .await?;

    let mut cancelled = false;
    {
        let mut stream = Box::pin(
            message
                .await_component_interactions(shard)
                .timeout(Duration::from_secs(recruit_seconds))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "lobby:join" => {
                    if members.iter().any(|m| m.user_id == uid) {
                        respond_ephemeral(http, &interaction, "すでに参加しています。").await?;
                    } else if members.len() >= max_players {
                        respond_ephemeral(http, &interaction, "定員に達しています。").await?;
                    } else if let Some(blocked) = join_hook(uid) {
                        respond_ephemeral(http, &interaction, &blocked).await?;
                    } else {
                        members.push(LobbyMember {
                            user_id: uid,
                            name: display_name(&interaction),
                        });
                        interaction
                            .create_response(
                                http,
                                CreateInteractionResponse::UpdateMessage(
                                    CreateInteractionResponseMessage::new()
                                        .embed(lobby_embed(title, &note(&members)))
                                        .components(lobby_components()),
                                ),
                            )
                            .await?;
                    }
                }
                "lobby:leave" => {
                    if uid == host_id {
                        respond_ephemeral(http, &interaction, "ホストは抜けられません。").await?;
                    } else if let Some(pos) = members.iter().position(|m| m.user_id == uid) {
                        members.remove(pos);
                        interaction
                            .create_response(
                                http,
                                CreateInteractionResponse::UpdateMessage(
                                    CreateInteractionResponseMessage::new()
                                        .embed(lobby_embed(title, &note(&members)))
                                        .components(lobby_components()),
                                ),
                            )
                            .await?;
                    } else {
                        respond_ephemeral(http, &interaction, "参加していません。").await?;
                    }
                }
                "lobby:start" => {
                    if uid != host_id {
                        respond_ephemeral(http, &interaction, "開始できるのはホストだけです。")
                            .await?;
                    } else {
                        respond_ephemeral(http, &interaction, "開始します！").await?;
                        break;
                    }
                }
                "lobby:cancel" => {
                    if uid != host_id {
                        respond_ephemeral(http, &interaction, "中止できるのはホストだけです。")
                            .await?;
                    } else {
                        cancelled = true;
                        interaction
                            .create_response(
                                http,
                                CreateInteractionResponse::UpdateMessage(
                                    CreateInteractionResponseMessage::new()
                                        .embed(lobby_embed(title, "募集は中止されました。"))
                                        .components(vec![]),
                                ),
                            )
                            .await?;
                        break;
                    }
                }
                _ => {}
            }
        }
    }

    Ok((LobbyOutcome { members, cancelled }, message))
}
