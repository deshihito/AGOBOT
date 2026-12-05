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
//! - /vc パネルは永続 View ではなく、コマンド応答へのコレクタ方式
//!   （制限時間 900 秒。Python 版は timeout=None の永続 View）。
//! - tts の say / 設定はモーダルではなく /voice tts の引数で受ける。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, CreateActionRow, CreateEmbed, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, GuildId,
};

use crate::features::{Context, Error};
use crate::logic::vc::common::{actions_of_genre, format_elapsed, VOICE_GENRES};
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
    let data = ctx.data();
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

/// 音楽・ボイス機能の操作パネル（元: /vc、VoicePanelView）
#[poise::command(slash_command, rename = "vc")]
pub async fn vc(ctx: Context<'_>) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let genre_menu = CreateSelectMenu::new(
        "vc:genre",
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
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .embed(status_embed(ctx, guild_id))
                .components(vec![CreateActionRow::SelectMenu(genre_menu)]),
        )
        .await?;
    let message = reply.into_message().await?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(900))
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
            "vc:genre" => {
                current_genre = Some(value.clone());
                let actions = actions_of_genre(value).unwrap_or(&[]);
                let action_menu = CreateSelectMenu::new(
                    "vc:action",
                    CreateSelectMenuKind::String {
                        options: actions
                            .iter()
                            .map(|(label, v)| CreateSelectMenuOption::new(*label, *v))
                            .collect(),
                    },
                )
                .placeholder("操作を選んでください");
                let _ = interaction
                    .create_response(
                        ctx.serenity_context(),
                        serenity::CreateInteractionResponse::UpdateMessage(
                            serenity::CreateInteractionResponseMessage::new()
                                .embed(status_embed(ctx, guild_id))
                                .components(vec![CreateActionRow::SelectMenu(action_menu)]),
                        ),
                    )
                    .await;
            }
            "vc:action" => {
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
            }
            _ => {}
        }
    }
    Ok(())
}

/// /vc パネルのアクション振り分け（元: hub.dispatch_voice_action）。
async fn dispatch_panel_action(ctx: Context<'_>, guild_id: GuildId, value: &str) {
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
            // music_search は未配線。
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
}
