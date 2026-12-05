//! VC 接続の土台と入口（/vc パネル・/voice グループ）の Discord 配線。
//! 元: core/vc/hub.py（VoiceHub）と core/vc/voice_entry.py、
//!     core/vc/music/connection.py（_join_impl / _leave_impl）
//!
//! Python 版は /voice グループのサブコマンドと /vc パネル（ジャンル→
//! アクションの2段セレクト）が各機能の `_xxx_impl` を呼ぶ。Rust 版も
//! 同じ形で、各機能（music / tts / rec / transcription / echo /
//! voicechanger / karaoke / radio / trigger / saito / globalvc）へ振る。
//!
//! 既知の差分:
//! - /vc パネルはコレクタ方式だが制限時間は無い（台帳49: Python 版は
//!   永続 View で時間が経っても操作できるため、900 秒の制限を撤去）。
//!   パネルは Components V2（PanelLayoutView 形）で送る。
//! - tts の say / 設定はモーダルではなく /voice tts の引数で受ける。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, GuildId,
    InputTextStyle, ModalInteraction,
};

use crate::features::{Context, Data, Error};
use crate::logic::vc::common::{actions_of_genre, format_elapsed, VOICE_GENRES};
use crate::logic::vc::music::{format_search_duration, search_option_label};
use crate::logic::vc::voice_session::{can_leave, feature_label, stop_hint, MemberRef};

// ---------------------------------------------------------------- 選択肢

/// /voice connection のアクション（元: CONNECTION_ACTIONS）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, poise::ChoiceParameter)]
pub enum ConnectionAction {
    #[name = "参加"]
    #[name = "join"]
    Join,
    #[name = "退出"]
    #[name = "leave"]
    Leave,
    #[name = "状態"]
    #[name = "status"]
    Status,
}

/// /voice studio の機能（元: STUDIO_FEATURES）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, poise::ChoiceParameter)]
pub enum StudioFeature {
    #[name = "録音"]
    #[name = "record"]
    Record,
    #[name = "やまびこ"]
    #[name = "echo"]
    Echo,
    #[name = "文字起こし"]
    #[name = "transcribe"]
    Transcribe,
    #[name = "カラオケ"]
    #[name = "karaoke"]
    Karaoke,
}

/// /voice studio のアクション（元: STUDIO_ACTIONS）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, poise::ChoiceParameter)]
pub enum StudioAction {
    #[name = "開始"]
    #[name = "start"]
    Start,
    #[name = "停止/終了"]
    #[name = "stop"]
    Stop,
    #[name = "状態"]
    #[name = "status"]
    Status,
    #[name = "音程解析"]
    #[name = "pitch"]
    Pitch,
    #[name = "遅延変更"]
    #[name = "delay"]
    Delay,
    #[name = "採点"]
    #[name = "score"]
    Score,
}

/// /voice effects のアクション（元: EFFECT_ACTIONS）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, poise::ChoiceParameter)]
pub enum EffectAction {
    #[name = "開始"]
    #[name = "start"]
    Start,
    #[name = "停止"]
    #[name = "stop"]
    Stop,
    #[name = "状態/設定変更"]
    #[name = "status"]
    Status,
}

/// /voice community のネットワーク（元: COMMUNITY_NETWORKS）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, poise::ChoiceParameter)]
pub enum CommunityNetwork {
    #[name = "ランダム通話"]
    #[name = "match"]
    Match,
    #[name = "グローバルVC"]
    #[name = "global"]
    Global,
}

/// /voice community のアクション（元: COMMUNITY_ACTIONS）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, poise::ChoiceParameter)]
pub enum CommunityAction {
    #[name = "開始/参加"]
    #[name = "start"]
    Start,
    #[name = "終了/退出"]
    #[name = "stop"]
    Stop,
}

/// /voice tts の操作。
#[derive(Debug, Clone, Copy, PartialEq, Eq, poise::ChoiceParameter)]
pub enum TtsOperation {
    #[name = "開始"]
    #[name = "start"]
    Start,
    #[name = "停止"]
    #[name = "stop"]
    Stop,
    #[name = "1回だけ読み上げ"]
    #[name = "say"]
    Say,
    #[name = "設定"]
    #[name = "settings"]
    Settings,
}

// ---------------------------------------------------------------- 土台

/// 実行者の MemberRef（管理者相当権限の判定用）。
async fn member_ref(ctx: Context<'_>) -> Option<MemberRef> {
    let member = ctx.author_member().await?;
    let perms = member.permissions?;
    let is_admin = perms.administrator() || perms.manage_guild() || perms.move_members();
    Some(MemberRef {
        id: ctx.author().id.get() as i64,
        is_admin,
    })
}

/// VC 参加（元: music/connection.py の _join_impl）。
pub async fn join_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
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
    match super::acquire_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        user_channel.get(),
        "music",
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await
    {
        Ok(()) => {
            let name = user_channel
                .name(ctx.serenity_context())
                .await
                .unwrap_or_default();
            ctx.say(format!("🔊 **{name}** に参加しました。")).await?;
        }
        Err(message) => {
            ctx.say(message).await?;
        }
    }
    Ok(())
}

/// VC 退出（元: music/connection.py の _leave_impl）。
pub async fn leave_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let session_info = {
        let sessions = ctx.data().vc.sessions.lock().unwrap();
        sessions.get(&guild_id.get()).map(|s| {
            (
                s.feature.clone(),
                s.user_id,
                s.user_name.clone(),
                s.shared_leases
                    .iter()
                    .map(|l| l.user_id)
                    .collect::<Vec<_>>(),
                s.channel_id,
            )
        })
    };
    match session_info {
        Some((feature, owner_id, owner_name, lease_users, channel_id)) => {
            // 開始した人・管理者（または開始した人が不在）だけが止められる。
            // 音楽は誰でも可（ロジック側 can_leave）。
            let member_ids: Vec<i64> = match channel_id {
                Some(channel_id) => ctx
                    .serenity_context()
                    .cache
                    .guild(guild_id)
                    .map(|guild| {
                        guild
                            .voice_states
                            .values()
                            .filter(|vs| vs.channel_id.map(|c| c.get() as i64) == Some(channel_id))
                            .map(|vs| vs.user_id.get() as i64)
                            .collect()
                    })
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            let member = member_ref(ctx).await;
            if !can_leave(&feature, owner_id, &lease_users, member, &member_ids) {
                ctx.send(
                    poise::CreateReply::default()
                        .content(format!(
                            "いまは **{}**（{owner_name} さんが開始）で使用中です。止められるのは開始した人か管理者だけです（`{}`）。",
                            feature_label(&feature),
                            stop_hint(&feature)
                        ))
                        .ephemeral(true),
                )
                .await?;
                return Ok(());
            }
            ctx.defer().await?;
            shutdown_guild_voice(ctx.serenity_context(), ctx.data(), guild_id.get()).await;
            ctx.say("👋 退出しました。").await?;
        }
        None => {
            if super::bot_voice_channel(ctx.serenity_context(), guild_id)
                .await
                .is_some()
            {
                // 持ち主の記録がない古い接続。
                shutdown_guild_voice(ctx.serenity_context(), ctx.data(), guild_id.get()).await;
                ctx.say("👋 退出しました。").await?;
            } else {
                ctx.send(
                    poise::CreateReply::default()
                        .content("ボットはボイスチャンネルに参加していません。")
                        .ephemeral(true),
                )
                .await?;
            }
        }
    }
    Ok(())
}

/// ギルドの音声を全部止めて切断する（退出・自動退出の共通後片付け）。
/// 録音中なら結果を先に送る（Python 版の cleanup 相当）。
pub async fn shutdown_guild_voice(
    ctx: &serenity::Context,
    data: &crate::features::Data,
    guild_id: u64,
) {
    let rec_session = data.vc.rec.lock().unwrap().remove(&guild_id);
    if let Some(session) = rec_session {
        super::rec::deliver(ctx, &data.vc, guild_id, &session, "stop").await;
    }
    data.vc.transcription.lock().unwrap().remove(&guild_id);
    data.vc.tts.read_channels.lock().unwrap().remove(&guild_id);
    data.vc.tts.queues.lock().unwrap().remove(&guild_id);
    super::release_connection(ctx, data, guild_id, None).await;
}

/// 状態 Embed（元: hub.py の status_embed）。
pub fn status_embed(ctx: Context<'_>, guild_id: GuildId) -> CreateEmbed {
    status_embed_for(ctx.data(), guild_id)
}

/// status_embed の Data 直接版（パネル着地・開き直し用、バッチ BT）。
pub fn status_embed_for(data: &Data, guild_id: GuildId) -> CreateEmbed {
    let sessions = data.vc.sessions.lock().unwrap();
    match sessions.get(&guild_id.get()) {
        Some(session) => {
            let mut active = vec![session.feature.clone()];
            active.extend(session.shared_leases.iter().map(|l| l.feature.clone()));
            let labels: Vec<String> = active.iter().map(|f| feature_label(f)).collect();
            let channel_text = session
                .channel_id
                .map(|id| format!("<#{id}>"))
                .unwrap_or_else(|| "不明".to_string());
            let hints: Vec<String> = active
                .iter()
                .map(|f| format!("{}: `{}`", feature_label(f), stop_hint(f)))
                .collect();
            CreateEmbed::new()
                .title("🔊 ボイスチャンネルの使用状況")
                .color(0x2ECC71)
                .field("機能", labels.join("、"), true)
                .field("開始した人", session.user_name.clone(), true)
                .field("チャンネル", channel_text, true)
                .field(
                    "経過時間",
                    format_elapsed(data.vc.now() - session.started_at),
                    true,
                )
                .field("機能を個別に停止", hints.join("\n"), false)
                .footer(serenity::CreateEmbedFooter::new(
                    "音楽・GVC・読み上げ・文字起こしは同じVC接続を共有します。",
                ))
        }
        None => CreateEmbed::new()
            .title("🔇 ボイスチャンネルの使用状況")
            .color(0x95A5A6)
            .description("いまはどの機能も使っていません。"),
    }
}

/// VC 状態の表示（元: hub の voice_connection status）。
pub async fn status_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let embed = status_embed(ctx, guild_id);
    ctx.send(poise::CreateReply::default().embed(embed)).await?;
    Ok(())
}

/// 誰もいなくなったときの自動退出（元: voice_session の AUTO_LEAVE_SECONDS）。
/// main.rs の VoiceStateUpdate から呼ばれる。
pub async fn handle_voice_state_update(
    ctx: &serenity::Context,
    data: &crate::features::Data,
    guild_id: GuildId,
) {
    // Bot が未接続なら、グローバルVCの自動接続を試す
    // （元: globalvc/manage.py の自動接続）。
    if super::bot_voice_channel(ctx, guild_id).await.is_none() {
        let candidate = ctx.cache.guild(guild_id).and_then(|guild| {
            guild
                .voice_states
                .values()
                .filter(|vs| vs.member.as_ref().map(|m| !m.user.bot).unwrap_or(false))
                .find_map(|vs| {
                    vs.channel_id.map(|channel| {
                        (
                            channel,
                            vs.user_id,
                            vs.member
                                .as_ref()
                                .map(|m| m.user.name.clone())
                                .unwrap_or_default(),
                        )
                    })
                })
        });
        if let Some((channel, user_id, user_name)) = candidate {
            super::globalvc::try_auto_connect(
                ctx,
                data,
                guild_id.get(),
                channel.get(),
                user_id.get(),
                &user_name,
            )
            .await;
        }
        return;
    }
    let Some(bot_channel) = super::bot_voice_channel(ctx, guild_id).await else {
        return;
    };
    let humans = {
        let Some(guild) = ctx.cache.guild(guild_id) else {
            return;
        };
        guild
            .voice_states
            .values()
            .filter(|vs| vs.channel_id == Some(bot_channel))
            .filter(|vs| vs.member.as_ref().map(|m| !m.user.bot).unwrap_or(true))
            .count()
    };
    if humans > 0 {
        return;
    }
    let idle_exempt = data
        .vc
        .sessions
        .lock()
        .unwrap()
        .get(&guild_id.get())
        .map(|s| s.idle_exempt)
        .unwrap_or(false);
    if idle_exempt {
        return;
    }
    let sctx = ctx.clone();
    let vc_state = data.vc.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(
            crate::logic::vc::voice_session::AUTO_LEAVE_SECONDS as u64,
        ))
        .await;
        // まだ誰もいなければ退出する。
        let Some(bot_channel) = super::bot_voice_channel(&sctx, guild_id).await else {
            return;
        };
        let humans = sctx
            .cache
            .guild(guild_id)
            .map(|guild| {
                guild
                    .voice_states
                    .values()
                    .filter(|vs| vs.channel_id == Some(bot_channel))
                    .filter(|vs| vs.member.as_ref().map(|m| !m.user.bot).unwrap_or(true))
                    .count()
            })
            .unwrap_or(0);
        if humans == 0
            && vc_state
                .sessions
                .lock()
                .unwrap()
                .contains_key(&guild_id.get())
        {
            let rec_session = vc_state.rec.lock().unwrap().remove(&guild_id.get());
            if let Some(session) = rec_session {
                super::rec::deliver(&sctx, &vc_state, guild_id.get(), &session, "stop").await;
            }
            vc_state
                .transcription
                .lock()
                .unwrap()
                .remove(&guild_id.get());
            vc_state
                .tts
                .read_channels
                .lock()
                .unwrap()
                .remove(&guild_id.get());
            vc_state.sessions.lock().unwrap().remove(&guild_id.get());
            if let Some(manager) = super::songbird(&sctx).await {
                let _ = manager.leave(guild_id).await;
            }
            super::music::on_connection_released_for_state(&vc_state, guild_id.get());
        }
    });
}

// ---------------------------------------------------------------- /vc パネル

/// ジャンルセレクトの行（/vc パネル初期表示）。
fn genre_row() -> CreateActionRow {
    let genre_menu = CreateSelectMenu::new(
        "panel:vc:genre",
        CreateSelectMenuKind::String {
            options: VOICE_GENRES
                .iter()
                .map(|(value, label, description)| {
                    let mut option = CreateSelectMenuOption::new(*label, *value);
                    if !description.is_empty() {
                        option = option.description(*description);
                    }
                    option
                })
                .collect(),
        },
    )
    .placeholder("ジャンルを選んでください");
    CreateActionRow::SelectMenu(genre_menu)
}

/// アクションセレクトの行（ジャンル選択後の /vc パネル）。
/// 未知のジャンルには None。
fn action_row(genre: &str) -> Option<CreateActionRow> {
    let actions = actions_of_genre(genre)?;
    let action_menu = CreateSelectMenu::new(
        "panel:vc:action",
        CreateSelectMenuKind::String {
            options: actions
                .iter()
                .map(|(label, v)| CreateSelectMenuOption::new(*label, *v))
                .collect(),
        },
    )
    .placeholder("操作を選んでください");
    Some(CreateActionRow::SelectMenu(action_menu))
}

/// 音楽・ボイス機能の操作パネルを表示します
///
/// （元: /vc、VoicePanelView）
#[poise::command(slash_command, rename = "vc")]
pub async fn vc(ctx: Context<'_>) -> Result<(), Error> {
    // 永続パネル: コレクタに制限時間を付けない（台帳49）。表示は
    // Components V2（panel_v2 の PanelLayoutView 形、台帳71の /vc 分）。
    use poise::futures_util::StreamExt;
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let message = crate::features::panel_v2::send_panel_initial(
        ctx,
        status_embed(ctx, guild_id),
        vec![genre_row()],
        false,
    )
    .await?;
    // send_panel_initial は生の HTTP で初期応答するため、poise 側の
    // 「初期応答済み」フラグが立たない。このままだと後続の dispatch
    // （ctx.send / ctx.say）が初期応答を二重に送ろうとして失敗するので、
    // defer_response と同じ作法でフラグを立てておく。
    if let poise::Context::Application(app) = ctx {
        app.has_sent_initial_response
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
    let shard = ctx.serenity_context().shard.clone();
    ctx.data()
        .live_panels
        .lock()
        .unwrap()
        .insert(message.id.get());
    ctx.data()
        .vc_panels
        .lock()
        .unwrap()
        .insert(message.id.get(), (ctx.author().id.get(), None));
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .stream(),
    );
    let mut current_genre: Option<String> = None;
    while let Some(interaction) = stream.next().await {
        let serenity::ComponentInteractionDataKind::StringSelect { values } =
            &interaction.data.kind
        else {
            continue;
        };
        let Some(value) = values.first() else {
            continue;
        };
        match interaction.data.custom_id.as_str() {
            "panel:vc:genre" => {
                current_genre = Some(value.clone());
                ctx.data().vc_panels.lock().unwrap().insert(
                    message.id.get(),
                    (ctx.author().id.get(), current_genre.clone()),
                );
                let Some(row) = action_row(value) else {
                    continue;
                };
                let _ = crate::shared::cv2::respond_update(
                    &ctx.serenity_context().http,
                    &interaction,
                    &crate::shared::cv2::panel_edit_data(&status_embed(ctx, guild_id), &[row]),
                )
                .await;
            }
            "panel:vc:action" => {
                // BOT fixer のコマンド制限（Python 版 dispatch_voice_action の guard）。
                let action_id = format!("vc:{value}");
                if !crate::features::support::guard::guard_component(
                    ctx.serenity_context(),
                    ctx.data(),
                    &interaction,
                    &action_id,
                )
                .await
                {
                    continue;
                }
                if let Some(guild_id) = interaction.guild_id {
                    crate::features::general::quick::record_action_usage(
                        ctx.data(),
                        guild_id.get() as i64,
                        interaction.user.id.get() as i64,
                        &action_id,
                    );
                }
                let _ = interaction
                    .create_response(
                        ctx.serenity_context(),
                        serenity::CreateInteractionResponse::Acknowledge,
                    )
                    .await;
                dispatch_panel_action(ctx, guild_id, value).await;
                let _ = current_genre.take();
                ctx.data()
                    .vc_panels
                    .lock()
                    .unwrap()
                    .insert(message.id.get(), (ctx.author().id.get(), None));
            }
            _ => {}
        }
    }
    Ok(())
}

/// ジャンルワープのボタン行（Python 版 panel_warps の genre
/// スコープ。対象が無ければ None）。
fn warp_row_for(genre: Option<&str>) -> Option<CreateActionRow> {
    let warps = crate::logic::panel_warps::warps_from_scope("vc", genre, "genre");
    if warps.is_empty() {
        return None;
    }
    Some(CreateActionRow::Buttons(
        warps
            .iter()
            .map(|warp| {
                serenity::CreateButton::new(crate::logic::panel_warps::warp_custom_id("vc", warp))
                    .label(format!(
                        "↗ {}",
                        crate::features::general::panel::warp_button_label(warp)
                    ))
                    .style(serenity::ButtonStyle::Secondary)
            })
            .collect(),
    ))
}

/// ジャンル状態からパネルの行を組む（着地・開き直し用）。
fn panel_rows_for(genre: Option<&str>) -> Vec<CreateActionRow> {
    let mut rows = match genre {
        Some(genre) => action_row(genre)
            .map(|row| vec![row])
            .unwrap_or_else(|| vec![genre_row()]),
        None => vec![genre_row()],
    };
    if let Some(row) = warp_row_for(genre) {
        rows.push(row);
    }
    rows
}

/// 他パネル・復旧経路から /vc パネルを ephemeral で開き直す
/// （バッチ BT）。状態を台帳へ登録し、以降は状態駆動で受ける。
pub async fn open_panel_ephemeral_state(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    genre: Option<&str>,
    owner: u64,
) -> bool {
    let Some(guild_id) = interaction.guild_id else {
        return false;
    };
    let embed = status_embed_for(data, guild_id);
    let rows = panel_rows_for(genre);
    let Some(message) =
        crate::features::panel_v2::respond_panel_ephemeral(http, interaction, &embed, &rows).await
    else {
        return false;
    };
    data.vc_panels
        .lock()
        .unwrap()
        .insert(message.id.get(), (owner, genre.map(str::to_string)));
    true
}

/// ジャンルワープの着地（現在のメッセージを /vc パネルへ差し替え）。
pub async fn land_panel_on_message(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    genre: Option<&str>,
    owner: u64,
) {
    let Some(guild_id) = interaction.guild_id else {
        return;
    };
    let embed = status_embed_for(data, guild_id);
    let rows = panel_rows_for(genre);
    if crate::shared::cv2::respond_update(
        &http.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&embed, &rows),
    )
    .await
    .is_ok()
    {
        data.vc_panels.lock().unwrap().insert(
            interaction.message.id.get(),
            (owner, genre.map(str::to_string)),
        );
    }
}

/// 状態駆動のフォールバック処理（panel_recovery 経由、バッチ BT）。
/// ジャンル航行のみ受け、アクション実行は poise の Context が必要な
/// ため /vc コマンド起点のコレクタに限る（台帳に理由を明記）。
pub async fn handle_component(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> bool {
    let message_id = interaction.message.id.get();
    if data.live_panels.lock().unwrap().contains(&message_id) {
        return true;
    }
    let state = data.vc_panels.lock().unwrap().get(&message_id).cloned();
    let Some((owner, _genre)) = state else {
        return false;
    };
    if interaction.user.id.get() != owner {
        return true;
    }
    let Some(guild_id) = interaction.guild_id else {
        return true;
    };
    if interaction.data.custom_id == "panel:vc:genre" {
        if let serenity::ComponentInteractionDataKind::StringSelect { values } =
            &interaction.data.kind
        {
            if let Some(value) = values.first() {
                data.vc_panels
                    .lock()
                    .unwrap()
                    .insert(message_id, (owner, Some(value.clone())));
                if let Some(row) = action_row(value) {
                    let _ = crate::shared::cv2::respond_update(
                        &http.http,
                        interaction,
                        &crate::shared::cv2::panel_edit_data(
                            &status_embed_for(data, guild_id),
                            &[row],
                        ),
                    )
                    .await;
                }
            }
        }
        return true;
    }
    if interaction.data.custom_id.starts_with("panel:vc:warp_") {
        if let Some((to_root, to_genre)) =
            crate::logic::panel_warps::parse_warp_target(&interaction.data.custom_id)
        {
            crate::features::panel_open::land_warp(http, data, interaction, to_root, to_genre)
                .await;
        }
        return true;
    }
    false
}

/// 楽曲検索のモーダル（元: hub.MusicSearchModal）。
fn music_search_modal() -> CreateModal {
    CreateModal::new("vc:music_search", "楽曲検索・追加（選択式）").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "検索キーワードまたはURL", "keyword")
                .required(true)
                .max_length(200),
        ),
    ])
}

/// モーダル送信への ephemeral 応答（未応答時のみ使う）。
async fn music_search_modal_reply(
    http: &serenity::Context,
    submit: &ModalInteraction,
    content: &str,
) {
    let _ = submit
        .create_response(
            http,
            serenity::CreateInteractionResponse::Message(
                serenity::CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await;
}

/// 検索で選んだ曲をキューへ入れる（元: SearchView.select_callback の
/// enqueue_track 呼び出し）。接続確保は play_impl と同じ
/// acquire_connection で行い、投入と再生開始（kick）は music 側の
/// enqueue_and_kick に委ねる（スナップショット保存もそちらで行う）。
/// 戻り値: Ok(位置。開始した場合は 0) / Err(ユーザー向け文面)。
async fn enqueue_search_track(
    ctx: Context<'_>,
    guild_id: GuildId,
    track: super::music::MusicTrack,
) -> Result<usize, String> {
    let Some(user_channel) =
        super::user_voice_channel(ctx.serenity_context(), guild_id, ctx.author().id)
    else {
        return Err("先にボイスチャンネルに参加してください。".to_string());
    };
    super::acquire_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        user_channel.get(),
        "music",
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await?;
    if ctx
        .data()
        .vc
        .music_guild(guild_id.get())
        .lock()
        .unwrap()
        .queue
        .len()
        >= crate::logic::vc::music::MAX_QUEUE_SIZE
    {
        return Err(format!(
            "キューの上限（{}件）に達しています。",
            crate::logic::vc::music::MAX_QUEUE_SIZE
        ));
    }
    super::music::enqueue_and_kick(ctx, guild_id.get(), track)
        .await
        .map_err(|error| error.to_string())
}

/// /vc パネル経由の楽曲検索・追加（元: hub.dispatch_voice_action の
/// music_search → MusicSearchModal → music._search_impl / SearchView）。
///
/// 流れ: ボタン→モーダルでキーワードを聞き、URL なら yt_extract して
/// そのままキューへ、キーワードなら公開関数 yt_search の上位10件を
/// セレクト（制限時間60秒）で出し、選んだ曲をキューへ入れる
/// （enqueue_search_track。再生開始の kick まで music 側に委ねる）。
async fn music_search_panel_flow(ctx: Context<'_>, guild_id: GuildId) {
    use poise::futures_util::StreamExt;
    let http = ctx.serenity_context();
    // ボタン→モーダル（tts の say_panel_flow と同じ2段）。
    let reply = match ctx
        .send(
            poise::CreateReply::default()
                .content("フォームを開きます。")
                .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                    "vc:music_search_open",
                )
                .label("🔍 楽曲検索・追加")])])
                .ephemeral(true),
        )
        .await
    {
        Ok(reply) => reply,
        Err(_) => return,
    };
    let Ok(button_message) = reply.into_message().await else {
        return;
    };
    let shard = http.shard.clone();
    let mut button_stream = Box::pin(
        button_message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(300))
            .stream(),
    );
    let Some(button_interaction) = button_stream.next().await else {
        return;
    };
    let Some(submit) = crate::features::game::lobby::prompt_modal(
        http,
        &shard,
        &button_interaction,
        music_search_modal(),
        "vc:music_search",
        ctx.author().id.get(),
        Duration::from_secs(300),
    )
    .await
    else {
        return;
    };
    let keyword = crate::features::game::party::modal_field(&submit, "keyword")
        .trim()
        .to_string();
    if keyword.is_empty() {
        music_search_modal_reply(http, &submit, "検索キーワードを入力してください。").await;
        return;
    }
    // URL は検索を挟まず、そのままキュー追加する
    // （原本 _search_impl の URL 系分岐と同じ結果）。
    if keyword.starts_with("http://") || keyword.starts_with("https://") {
        let message = match super::music::yt_extract(&keyword).await {
            Ok(info) => {
                let track = super::music::MusicTrack {
                    input: if info.webpage_url.is_empty() {
                        keyword.clone()
                    } else {
                        info.webpage_url.clone()
                    },
                    title: info.title.clone(),
                    duration: info.duration,
                    requester_id: ctx.author().id.get(),
                    is_yt: true,
                };
                match enqueue_search_track(ctx, guild_id, track).await {
                    Ok(_) => format!("➕ **{}** をキューに追加しました。", info.title),
                    Err(message) => message,
                }
            }
            Err(error) => format!("取得に失敗しました: {error}"),
        };
        music_search_modal_reply(http, &submit, &message).await;
        return;
    }
    let _ = submit
        .create_response(
            http,
            serenity::CreateInteractionResponse::Defer(
                serenity::CreateInteractionResponseMessage::new(),
            ),
        )
        .await;
    let results = match super::music::yt_search(&keyword, 10).await {
        Ok(results) if !results.is_empty() => results,
        Ok(_) => {
            let _ = submit
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content("検索結果が見つかりませんでした。"),
                )
                .await;
            return;
        }
        Err(error) => {
            let _ = submit
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content(format!("検索中にエラーが発生しました: {error}")),
                )
                .await;
            return;
        }
    };
    // SearchView 相当: 候補一覧＋セレクト（制限時間60秒、原本どおり）。
    let lines: Vec<String> = results
        .iter()
        .enumerate()
        .map(|(index, info)| {
            let duration = format_search_duration(info.duration.map(|d| d as i64).unwrap_or(0));
            format!("**{}.** {} `[{duration}]`", index + 1, info.title)
        })
        .collect();
    let embed = CreateEmbed::new()
        .title(format!("「{keyword}」の検索結果 (上位10件)"))
        .description(lines.join("\n"));
    let select = CreateSelectMenu::new(
        "vc:music_search_result",
        CreateSelectMenuKind::String {
            options: results
                .iter()
                .enumerate()
                .map(|(index, info)| {
                    CreateSelectMenuOption::new(
                        search_option_label(index, &info.title),
                        index.to_string(),
                    )
                    .description("この楽曲を再生・キューに追加します")
                })
                .collect(),
        },
    )
    .placeholder("再生したい楽曲を選んでください...");
    let Ok(mut result_message) = submit
        .create_followup(
            http,
            serenity::CreateInteractionResponseFollowup::new()
                .embed(embed)
                .components(vec![CreateActionRow::SelectMenu(select)]),
        )
        .await
    else {
        return;
    };
    let mut select_stream = Box::pin(
        result_message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(60))
            .stream(),
    );
    let Some(selection) = select_stream.next().await else {
        return;
    };
    let serenity::ComponentInteractionDataKind::StringSelect { values } = &selection.data.kind
    else {
        return;
    };
    let Some(index) = values.first().and_then(|v| v.parse::<usize>().ok()) else {
        return;
    };
    let Some(info) = results.get(index) else {
        return;
    };
    let _ = selection
        .create_response(http, serenity::CreateInteractionResponse::Acknowledge)
        .await;
    // 選択後はセレクトを外す（原本 SearchView.disable_all_items 相当）。
    let _ = result_message
        .edit(http, serenity::EditMessage::new().components(Vec::new()))
        .await;
    let track = super::music::MusicTrack {
        input: info.webpage_url.clone(),
        title: info.title.clone(),
        duration: info.duration,
        requester_id: ctx.author().id.get(),
        is_yt: true,
    };
    match enqueue_search_track(ctx, guild_id, track).await {
        Ok(0) => {
            let _ = ctx
                .say(format!("➕ **{}** をキューに追加しました。", info.title))
                .await;
        }
        Ok(position) => {
            let _ = ctx
                .say(format!(
                    "➕ **{}** をキューに追加しました（{position} 番目）。",
                    info.title
                ))
                .await;
        }
        Err(message) => {
            let _ = ctx
                .send(
                    poise::CreateReply::default()
                        .content(message)
                        .ephemeral(true),
                )
                .await;
        }
    }
}

/// /vc パネルのアクション振り分け（元: hub.dispatch_voice_action）。
pub async fn dispatch_panel_action(ctx: Context<'_>, guild_id: GuildId, value: &str) {
    let _ = guild_id;
    match value {
        "join" => {
            let _ = join_impl(ctx).await;
        }
        "leave" => {
            let _ = leave_impl(ctx).await;
        }
        "status" => {
            let _ = status_impl(ctx).await;
        }
        "music_panel" => {
            let _ = super::music::open_panel(ctx, guild_id).await;
        }
        "music_search" => {
            music_search_panel_flow(ctx, guild_id).await;
        }
        "music_queue" => {
            let _ = super::music::open_queue(ctx, guild_id).await;
        }
        "record_start" => {
            let _ = super::rec::start_impl(ctx).await;
        }
        "record_stop" => {
            let _ = super::rec::stop_impl(ctx).await;
        }
        "record_status" => {
            let _ = super::rec::status_impl(ctx).await;
        }
        "record_pitch" => {
            let _ = super::rec::pitch_impl(ctx).await;
        }
        "transcribe_start" => {
            let _ = super::transcription::start_impl(ctx, None).await;
        }
        "transcribe_stop" => {
            let _ = super::transcription::stop_impl(ctx).await;
        }
        "tts_start" => {
            let _ = super::tts::start_impl(ctx).await;
        }
        "tts_stop" => {
            let _ = super::tts::stop_impl(ctx).await;
        }
        "radio_panel" => {
            let _ = super::radio::open_panel(ctx, guild_id).await;
        }
        "echo_start" => {
            let _ = super::echo::start_impl(ctx, None).await;
        }
        "echo_stop" => {
            let _ = super::echo::stop_impl(ctx).await;
        }
        "echo_status" => {
            let _ = super::echo::status_impl(ctx).await;
        }
        "echo_delay" => {
            let _ = ctx
                .send(
                    poise::CreateReply::default()
                        .content("遅延の変更は `/voice studio`（やまびこ・遅延変更）で秒数を指定してください。")
                        .ephemeral(true),
                )
                .await;
        }
        "karaoke_start" => {
            let _ = super::karaoke::start_impl(ctx, None).await;
        }
        "karaoke_stop" => {
            let _ = super::karaoke::stop_impl(ctx).await;
        }
        "karaoke_score" => {
            let _ = super::karaoke::score_impl(ctx).await;
        }
        "changer_start" => {
            let _ = super::voicechanger::changer_impl(ctx, "start", None, None, None).await;
        }
        "changer_stop" => {
            let _ = super::voicechanger::changer_impl(ctx, "stop", None, None, None).await;
        }
        "changer_status" => {
            let _ = super::voicechanger::changer_impl(ctx, "status", None, None, None).await;
        }
        "trigger_register" => {
            let _ = super::trigger::register_flow(ctx).await;
        }
        "trigger_panel" => {
            let _ = super::trigger::open_panel(ctx).await;
        }
        "match_start" => {
            let _ = super::saito::start_impl(ctx).await;
        }
        "match_stop" => {
            let _ = super::saito::stop_impl(ctx).await;
        }
        "music_playlist" => {
            let _ = super::music::open_playlist_panel(ctx, guild_id).await;
        }
        "music_autoplay" => {
            let _ = super::music::autoplay_impl(ctx, guild_id).await;
        }
        "music_spatial" => {
            let _ = super::music::open_spatial_panel(ctx, guild_id).await;
        }
        "music_files" => {
            let _ = super::music::open_files(ctx, guild_id).await;
        }
        "global_start" => {
            let _ = super::globalvc::global_impl(ctx, "join").await;
        }
        "global_stop" => {
            let _ = super::globalvc::global_impl(ctx, "leave").await;
        }
        "gvc_room_list"
        | "gvc_members"
        | "gvc_room_create"
        | "gvc_room_theme"
        | "gvc_room_info"
        | "gvc_room_delete"
        | "gvc_lang_setting"
        | "gvc_chat_connect"
        | "gvc_chat_disconnect"
        | "gvc_auto_connect" => {
            let _ = super::globalvc::global_rooms_impl(ctx, value).await;
        }
        "tts_say" => {
            let _ = super::tts::say_panel_flow(ctx).await;
        }
        "tts_config" => {
            let _ = super::tts::settings_panel_flow(ctx).await;
        }
        _ => {
            let _ = ctx
                .send(
                    poise::CreateReply::default()
                        .content("その操作は Rust 版ではまだ利用できません。")
                        .ephemeral(true),
                )
                .await;
        }
    }
}

// ---------------------------------------------------------------- /voice グループ

/// ボイスチャンネルを使う機能の入口（元: /voice グループ）
// サブコマンドは mod.rs の commands() で組み立てる（poise 0.6.2 +
// darling 0.20.11 では subcommands 属性の裸パスが解釈できないため）。
#[poise::command(slash_command, rename = "voice")]
pub async fn voice(_ctx: Context<'_>) -> Result<(), Error> {
    Ok(())
}

/// VC接続（参加・退出・状態）（元: hub.voice_connection）
#[poise::command(slash_command, rename = "connection")]
pub async fn connection(
    ctx: Context<'_>,
    #[description = "操作"] action: ConnectionAction,
) -> Result<(), Error> {
    match action {
        ConnectionAction::Join => join_impl(ctx).await,
        ConnectionAction::Leave => leave_impl(ctx).await,
        ConnectionAction::Status => status_impl(ctx).await,
    }
}

/// 録音・やまびこ・文字起こし・カラオケ（元: hub.voice_studio）
#[poise::command(slash_command, rename = "studio")]
pub async fn studio(
    ctx: Context<'_>,
    #[description = "機能"] feature: StudioFeature,
    #[description = "操作"] action: StudioAction,
    #[description = "やまびこの遅延（秒）"] delay: Option<f64>,
    #[description = "文字起こしの投稿先チャンネル"] channel: Option<ChannelId>,
    #[description = "カラオケの歌詞"] lyrics: Option<String>,
) -> Result<(), Error> {
    match (feature, action) {
        (StudioFeature::Record, StudioAction::Start) => super::rec::start_impl(ctx).await,
        (StudioFeature::Record, StudioAction::Stop) => super::rec::stop_impl(ctx).await,
        (StudioFeature::Record, StudioAction::Pitch) => super::rec::pitch_impl(ctx).await,
        (StudioFeature::Record, _) => super::rec::status_impl(ctx).await,
        (StudioFeature::Transcribe, StudioAction::Start) => {
            super::transcription::start_impl(ctx, channel).await
        }
        (StudioFeature::Transcribe, StudioAction::Stop) => {
            super::transcription::stop_impl(ctx).await
        }
        (StudioFeature::Transcribe, _) => {
            super::transcription::transcribe_impl(ctx, "status", channel).await
        }
        (StudioFeature::Echo, StudioAction::Start) => super::echo::start_impl(ctx, delay).await,
        (StudioFeature::Echo, StudioAction::Stop) => super::echo::stop_impl(ctx).await,
        (StudioFeature::Echo, StudioAction::Delay) => super::echo::delay_impl(ctx, delay).await,
        (StudioFeature::Echo, _) => super::echo::status_impl(ctx).await,
        (StudioFeature::Karaoke, StudioAction::Start) => {
            super::karaoke::start_impl(ctx, lyrics).await
        }
        (StudioFeature::Karaoke, StudioAction::Stop) => super::karaoke::stop_impl(ctx).await,
        (StudioFeature::Karaoke, StudioAction::Score) => super::karaoke::score_impl(ctx).await,
        (StudioFeature::Karaoke, _) => super::karaoke::score_impl(ctx).await,
    }
}

/// ボイスチェンジャー（元: hub.voice_effects）。
#[poise::command(slash_command, rename = "effects")]
pub async fn effects(
    ctx: Context<'_>,
    #[description = "操作"] action: EffectAction,
    #[description = "ピッチ（半音）"] pitch: Option<f64>,
    #[description = "バッファ（ミリ秒）"] buffer_ms: Option<f64>,
    #[description = "最大遅延（ミリ秒）"] max_ms: Option<f64>,
) -> Result<(), Error> {
    let action = match action {
        EffectAction::Start => "start",
        EffectAction::Stop => "stop",
        EffectAction::Status => "status",
    };
    super::voicechanger::changer_impl(ctx, action, pitch, buffer_ms, max_ms).await
}

/// ランダム通話・グローバルVC（元: hub.voice_community）
#[poise::command(slash_command, rename = "community")]
pub async fn community(
    ctx: Context<'_>,
    #[description = "ネットワーク"] network: CommunityNetwork,
    #[description = "操作"] action: CommunityAction,
    #[description = "ルーム名（グローバルVC）"] room: Option<String>,
    #[description = "パスワード（グローバルVC）"] password: Option<String>,
) -> Result<(), Error> {
    match network {
        CommunityNetwork::Global => match action {
            CommunityAction::Start => match room {
                Some(room) => super::globalvc::join_impl(ctx, &room, password).await,
                None => super::globalvc::global_impl(ctx, "join").await,
            },
            CommunityAction::Stop => super::globalvc::global_impl(ctx, "leave").await,
        },
        CommunityNetwork::Match => {
            super::saito::dispatch(
                ctx,
                match action {
                    CommunityAction::Start => "start",
                    CommunityAction::Stop => "stop",
                },
            )
            .await
        }
    }
}

/// 読み上げ（元: hub.voice_tts）。say / settings は Python 版どおり
/// モーダルを開く（TTSSayModal / TTSSettingsModal）。
#[poise::command(slash_command, rename = "tts")]
pub async fn tts(
    ctx: Context<'_>,
    #[description = "操作"] operation: TtsOperation,
) -> Result<(), Error> {
    match operation {
        TtsOperation::Start => super::tts::start_impl(ctx).await,
        TtsOperation::Stop => super::tts::stop_impl(ctx).await,
        TtsOperation::Say => super::tts::say_impl(ctx).await,
        TtsOperation::Settings => super::tts::settings_impl(ctx).await,
    }
}

/// 音声トリガー（元: hub.voice_trigger）。
#[poise::command(slash_command, rename = "trigger")]
pub async fn trigger(
    ctx: Context<'_>,
    #[description = "操作（panel/register）"] operation: String,
) -> Result<(), Error> {
    super::trigger::dispatch(ctx, &operation).await
}

/// グローバルVCルーム（元: hub.voice_global_rooms）。
#[poise::command(slash_command, rename = "global_rooms")]
pub async fn global_rooms(
    ctx: Context<'_>,
    #[description = "操作"] operation: String,
) -> Result<(), Error> {
    super::globalvc::global_rooms_impl(ctx, &operation).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_parameters_list_python_values() {
        // 表示名は Python 版の Choice 名（日本語）、from_name は Python 版の
        // Choice 値（英語）でも引けること。
        assert_eq!(
            poise::ChoiceParameter::name(&ConnectionAction::Join),
            "参加"
        );
        assert_eq!(
            poise::ChoiceParameter::from_name("join"),
            Some(ConnectionAction::Join)
        );
        assert_eq!(
            poise::ChoiceParameter::from_name("record"),
            Some(StudioFeature::Record)
        );
        assert_eq!(
            poise::ChoiceParameter::from_name("say"),
            Some(TtsOperation::Say)
        );
    }

    #[test]
    fn panel_rows_cover_all_genres() {
        // ジャンル行は VOICE_GENRES 全件を含み、各ジャンルの
        // アクション行が作れる（未知ジャンルは None）。
        let row_json = serde_json::to_value(genre_row()).unwrap();
        let options = row_json["components"][0]["options"].as_array().unwrap();
        assert_eq!(options.len(), VOICE_GENRES.len());
        assert_eq!(row_json["components"][0]["custom_id"], "panel:vc:genre");
        for (genre, _, _) in VOICE_GENRES {
            let row = action_row(genre).expect("既知ジャンルの行");
            let row_json = serde_json::to_value(row).unwrap();
            assert_eq!(row_json["components"][0]["custom_id"], "panel:vc:action");
            assert!(!row_json["components"][0]["options"]
                .as_array()
                .unwrap()
                .is_empty());
        }
        assert!(action_row("no_such_genre").is_none());
    }

    #[test]
    fn panel_v2_payload_shape() {
        // /vc パネルは Components V2 で送る: panel_data は V2 フラグと
        // Container（type 17）を持ち、ジャンルセレクトが中に入る。
        let embed = CreateEmbed::new().title("テスト");
        let data = crate::shared::cv2::panel_data(&embed, &[genre_row()]);
        assert_eq!(data["flags"], crate::shared::cv2::IS_COMPONENTS_V2);
        let container = &data["components"][0];
        assert_eq!(container["type"], 17);
        let text = serde_json::to_string(container).unwrap();
        assert!(text.contains("panel:vc:genre"));
    }

    #[test]
    fn music_search_modal_shape() {
        // MusicSearchModal 相当: keyword 入力1件・必須・上限200字。
        let modal = serde_json::to_value(music_search_modal()).unwrap();
        assert_eq!(modal["custom_id"], "vc:music_search");
        let input = &modal["components"][0]["components"][0];
        assert_eq!(input["custom_id"], "keyword");
        assert_eq!(input["required"], true);
        assert_eq!(input["max_length"], 200);
    }
}
