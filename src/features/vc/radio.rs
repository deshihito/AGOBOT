//! 24/7 ラジオの Discord 配線。
//! 元: core/vc/radio.py（RadioCog / RadioPanelView / _supervise_guild）
//!
//! 仕組み: 局の公式ストリームを Songbird の HttpRequest 入力で再生する。
//! 設定は guild_settings の `radio` セクションに保存し、スーパーバイザー
//! タスクが logic::vc::radio::supervise_action の判定で再接続・復帰を行う。
//!
//! 既知の差分:
//! - Python 版は FFmpeg の再接続オプション（-reconnect …）に一次対応を
//!   任せる。Songbird の HttpRequest には相当オプションが無いため、
//!   切断時はスーパーバイザーのバックオフ再接続のみで復帰する。
//! - スーパーバイザーが見るのは、このプロセスで一度ラジオを扱った
//!   ギルドだけ（Python 版は全ギルドを走査する）。Bot 再起動直後の
//!   24/7 復帰は、そのギルドで最初にラジオ状態へ触れた時点から始まる。
//! - パネルは Components V2 ではなく Embed＋セレクト/ボタン（既定方針）。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, GuildId,
};
use songbird::events::{Event, EventContext, EventHandler};
use songbird::input::HttpRequest;
use songbird::tracks::TrackHandle;

use crate::features::support::GuildSettingsStore;
use crate::features::{Context, Data, Error};
use crate::logic::support::common::Json as CommonJson;
use crate::logic::vc::radio::{
    clean_radio_settings, station_by_id, supervise_action, Json as RadioJson, RadioSettings,
    RadioState, SuperviseAction, FEATURE, SECTION, STATIONS,
};
use crate::logic::vc::voice_session::SessionState;

/// ギルドごとのラジオ実行状態。
pub struct RadioGuild {
    pub logic: RadioState,
    /// 再生中トラックの生存フラグ（終了/エラーで false）。
    pub alive: Arc<AtomicBool>,
    pub handle: Option<TrackHandle>,
    /// 次に再接続を試してよい時刻（state.now() 基準）。
    pub next_retry_at: f64,
    /// 結果を出すテキストチャンネル。
    pub text_channel_id: u64,
}

impl RadioGuild {
    fn new() -> Self {
        Self {
            logic: RadioState::default(),
            alive: Arc::new(AtomicBool::new(false)),
            handle: None,
            next_retry_at: 0.0,
            text_channel_id: 0,
        }
    }
}

/// CommonJson（guild_settings）→ ラジオ用 Json へ変換する。
fn to_radio_json(value: &CommonJson) -> RadioJson {
    match value {
        CommonJson::Null => RadioJson::Null,
        CommonJson::Bool(b) => RadioJson::Bool(*b),
        CommonJson::Int(n) => RadioJson::Int(*n),
        CommonJson::Num(n) => RadioJson::Num(*n),
        CommonJson::Str(s) => RadioJson::Str(s.clone()),
        CommonJson::Arr(items) => RadioJson::Arr(items.iter().map(to_radio_json).collect()),
        CommonJson::Obj(pairs) => RadioJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), to_radio_json(v)))
                .collect(),
        ),
    }
}

/// ギルドのラジオ設定を読む（元: radio_settings）。
pub fn load_settings(store: &GuildSettingsStore, guild_id: u64) -> RadioSettings {
    let raw = store.get_raw_section(guild_id as i64, SECTION);
    clean_radio_settings(&to_radio_json(&raw))
}

/// ギルドのラジオ設定を保存する（元: save_radio_settings）。
pub fn save_settings(
    store: &GuildSettingsStore,
    guild_id: u64,
    settings: &RadioSettings,
    now: f64,
) {
    let values: Vec<(String, Option<CommonJson>)> = vec![
        (
            "station".into(),
            Some(CommonJson::Str(settings.station.clone())),
        ),
        (
            "channel_id".into(),
            settings.channel_id.map(CommonJson::Int),
        ),
        (
            "always_on".into(),
            Some(CommonJson::Bool(settings.always_on)),
        ),
        ("playing".into(), Some(CommonJson::Bool(settings.playing))),
    ];
    store.update_raw_section(guild_id as i64, SECTION, &values, now);
}

/// トラック終了/エラーで生存フラグを落とす通知。
struct RadioEndNotifier {
    alive: Arc<AtomicBool>,
}

#[async_trait::async_trait]
impl EventHandler for RadioEndNotifier {
    async fn act(&self, _ctx: &EventContext<'_>) -> Option<Event> {
        self.alive.store(false, Ordering::SeqCst);
        None
    }
}

/// ストリームを再生する（既存のラジオトラックは止める）。
async fn play_stream(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    station_id: &str,
) -> Result<(), String> {
    let station = station_by_id(station_id).ok_or_else(|| "不明なラジオ局です。".to_string())?;
    let manager = super::songbird(ctx)
        .await
        .ok_or_else(|| "音声基盤が初期化されていません。".to_string())?;
    let call = manager
        .get(GuildId::new(guild_id))
        .ok_or_else(|| "ボイスチャンネルに接続していません。".to_string())?;
    let alive = Arc::new(AtomicBool::new(true));
    let input = HttpRequest::new(state.songbird_client.clone(), station.url.to_string());
    let handle = {
        let mut handler = call.lock().await;
        handler.play_input(input.into())
    };
    for event in [
        Event::Track(songbird::events::TrackEvent::End),
        Event::Track(songbird::events::TrackEvent::Error),
    ] {
        let _ = handle.add_event(
            event,
            RadioEndNotifier {
                alive: alive.clone(),
            },
        );
    }
    let mut radios = state.radio.lock().unwrap();
    let entry = radios.entry(guild_id).or_insert_with(RadioGuild::new);
    if let Some(old) = entry.handle.take() {
        let _ = old.stop();
    }
    entry.handle = Some(handle);
    entry.alive = alive;
    entry.logic.station_id = station_id.to_string();
    entry.logic.desired = true;
    entry.logic.note_play_started();
    Ok(())
}

/// ラジオ開始（元: start_radio）。
pub async fn start_impl(ctx: Context<'_>, station_id: Option<String>) -> Result<(), Error> {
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
    let mut settings = load_settings(&ctx.data().guild_settings, guild_id.get());
    if let Some(station_id) = &station_id {
        if station_by_id(station_id).is_none() {
            ctx.send(
                poise::CreateReply::default()
                    .content("不明なラジオ局です。")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
        settings.station = station_id.clone();
    }
    ctx.defer().await?;
    if let Err(message) = super::acquire_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        user_channel.get(),
        FEATURE,
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await
    {
        ctx.say(message).await?;
        return Ok(());
    }
    settings.channel_id = Some(user_channel.get() as i64);
    settings.playing = true;
    save_settings(
        &ctx.data().guild_settings,
        guild_id.get(),
        &settings,
        ctx.data().monotonic_now(),
    );
    apply_idle_exempt(ctx.data(), guild_id.get(), settings.always_on);
    {
        let mut radios = ctx.data().vc.radio.lock().unwrap();
        let entry = radios.entry(guild_id.get()).or_insert_with(RadioGuild::new);
        entry.text_channel_id = ctx.channel_id().get();
        entry.logic.channel_id = settings.channel_id;
    }
    ensure_supervisor(ctx);
    match play_stream(
        ctx.serenity_context(),
        &ctx.data().vc,
        guild_id.get(),
        &settings.station,
    )
    .await
    {
        Ok(()) => {
            let station = station_by_id(&settings.station);
            ctx.say(format!(
                "📻 **{}** を再生中です。",
                station.map(|s| s.name).unwrap_or("ラジオ")
            ))
            .await?;
        }
        Err(message) => {
            ctx.say(message).await?;
        }
    }
    Ok(())
}

/// ラジオ停止（元: stop_radio）。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    stop_radio(ctx.serenity_context(), ctx.data(), guild_id.get()).await;
    let mut settings = load_settings(&ctx.data().guild_settings, guild_id.get());
    settings.playing = false;
    save_settings(
        &ctx.data().guild_settings,
        guild_id.get(),
        &settings,
        ctx.data().monotonic_now(),
    );
    ctx.say("📻 ラジオを停止しました。").await?;
    Ok(())
}

/// トラックを止めてリースを手放す（スーパーバイザー・退出と共通）。
pub async fn stop_radio(ctx: &serenity::Context, data: &Data, guild_id: u64) {
    let handle = {
        let mut radios = data.vc.radio.lock().unwrap();
        match radios.get_mut(&guild_id) {
            Some(entry) => {
                entry.logic.desired = false;
                entry.alive.store(false, Ordering::SeqCst);
                entry.handle.take()
            }
            None => None,
        }
    };
    if let Some(handle) = handle {
        let _ = handle.stop();
    }
    super::release_connection(ctx, data, guild_id, Some(FEATURE)).await;
}

/// 24/7（always_on）に応じてセッションの自動退出免除を設定する。
fn apply_idle_exempt(data: &Data, guild_id: u64, always_on: bool) {
    let mut sessions = data.vc.sessions.lock().unwrap();
    if let Some(session) = sessions.get_mut(&guild_id) {
        session.idle_exempt = always_on;
    }
}

/// 24/7 の切替（元: パネルの 24/7 ボタン。管理権限が必要）。
pub async fn toggle_always_on(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let member = ctx.author_member().await;
    let can_manage = member
        .as_ref()
        .and_then(|m| m.permissions)
        .map(|p| p.manage_guild() || p.administrator())
        .unwrap_or(false);
    if !can_manage {
        ctx.send(
            poise::CreateReply::default()
                .content("24/7 モードの切替にはサーバー管理権限が必要です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let mut settings = load_settings(&ctx.data().guild_settings, guild_id.get());
    settings.always_on = !settings.always_on;
    save_settings(
        &ctx.data().guild_settings,
        guild_id.get(),
        &settings,
        ctx.data().monotonic_now(),
    );
    apply_idle_exempt(ctx.data(), guild_id.get(), settings.always_on);
    if settings.always_on {
        ensure_supervisor(ctx);
    }
    ctx.say(format!(
        "📻 24/7 モードを **{}** にしました。",
        if settings.always_on { "ON" } else { "OFF" }
    ))
    .await?;
    Ok(())
}

/// 状態 Embed（元: パネルの表示）。
pub fn status_embed(data: &Data, guild_id: u64) -> CreateEmbed {
    let settings = load_settings(&data.guild_settings, guild_id);
    let station = station_by_id(&settings.station);
    let playing = data
        .vc
        .radio
        .lock()
        .unwrap()
        .get(&guild_id)
        .map(|entry| entry.logic.desired && entry.alive.load(Ordering::SeqCst))
        .unwrap_or(false);
    CreateEmbed::new()
        .title("📻 ラジオ")
        .color(if playing { 0x2ECC71 } else { 0x95A5A6 })
        .field(
            "局",
            station
                .map(|s| format!("{}（{}）", s.name, s.desc))
                .unwrap_or_default(),
            true,
        )
        .field("状態", if playing { "再生中" } else { "停止中" }, true)
        .field("24/7", if settings.always_on { "ON" } else { "OFF" }, true)
}

/// ラジオパネル（元: RadioPanelView）。/vc パネルの radio_panel から開く。
pub async fn open_panel(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let station_menu = CreateSelectMenu::new(
        "radio:station",
        CreateSelectMenuKind::String {
            options: STATIONS
                .iter()
                .map(|s| CreateSelectMenuOption::new(format!("{}（{}）", s.name, s.desc), s.id))
                .collect(),
        },
    )
    .placeholder("局を選ぶと再生を開始します");
    let buttons = vec![
        CreateButton::new("radio:stop").label("⏹ 停止"),
        CreateButton::new("radio:always_on").label("24/7 切替"),
    ];
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .embed(status_embed(ctx.data(), guild_id.get()))
                .components(vec![
                    CreateActionRow::SelectMenu(station_menu),
                    CreateActionRow::Buttons(buttons),
                ]),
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
    while let Some(interaction) = stream.next().await {
        let _ = interaction
            .create_response(
                ctx.serenity_context(),
                serenity::CreateInteractionResponse::Acknowledge,
            )
            .await;
        match interaction.data.custom_id.as_str() {
            "radio:station" => {
                let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &interaction.data.kind
                else {
                    continue;
                };
                if let Some(station_id) = values.first().cloned() {
                    let _ = start_impl(ctx, Some(station_id)).await;
                }
            }
            "radio:stop" => {
                let _ = stop_impl(ctx).await;
            }
            "radio:always_on" => {
                let _ = toggle_always_on(ctx).await;
            }
            _ => {}
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- スーパーバイザー

/// スーパーバイザーを起動する（初回だけ。元: RadioCog.cog_load）。
pub fn ensure_supervisor(ctx: Context<'_>) {
    let state = ctx.data().vc.clone();
    {
        let mut started = state.radio_supervisor.lock().unwrap();
        if *started {
            return;
        }
        *started = true;
    }
    let serenity_ctx = ctx.serenity_context().clone();
    let settings_store = ctx.data().guild_settings.clone();
    tokio::spawn(supervise_loop(serenity_ctx, state, settings_store));
}

/// 24/7 復帰と再接続の監視（元: _supervise_guild の周期実行）。
async fn supervise_loop(
    ctx: serenity::Context,
    state: Arc<super::VcState>,
    settings_store: Arc<GuildSettingsStore>,
) {
    loop {
        tokio::time::sleep(Duration::from_secs(15)).await;
        let guild_ids: Vec<u64> = state.radio.lock().unwrap().keys().copied().collect();
        for guild_id in guild_ids {
            supervise_one(&ctx, &state, &settings_store, guild_id).await;
        }
    }
}

async fn supervise_one(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    settings_store: &GuildSettingsStore,
    guild_id: u64,
) {
    let settings = load_settings(settings_store, guild_id);
    let (has_session, vc_connected, has_source, next_retry_at) = {
        let sessions = state.sessions.lock().unwrap();
        let session = sessions.get(&guild_id);
        let has_session = session
            .map(|s| {
                crate::logic::vc::radio::session_has_radio(
                    &s.feature,
                    &s.shared_leases
                        .iter()
                        .map(|l| l.feature.as_str())
                        .collect::<Vec<_>>(),
                )
            })
            .unwrap_or(false);
        let radios = state.radio.lock().unwrap();
        let entry = radios.get(&guild_id);
        (
            has_session,
            session.is_some(),
            entry
                .map(|e| e.alive.load(Ordering::SeqCst))
                .unwrap_or(false),
            entry.map(|e| e.next_retry_at).unwrap_or(0.0),
        )
    };
    let channel_found = settings
        .channel_id
        .map(|id| {
            ctx.cache
                .guild(GuildId::new(guild_id))
                .map(|guild| guild.channels.contains_key(&ChannelId::new(id as u64)))
                .unwrap_or(false)
        })
        .unwrap_or(false);
    let action = supervise_action(
        &settings,
        true,
        channel_found,
        has_session,
        vc_connected,
        has_source,
    );
    let now = state.now();
    match action {
        SuperviseAction::Skip => {}
        SuperviseAction::ReplayInPlace => {
            if now < next_retry_at {
                return;
            }
            schedule_retry(state, guild_id, now);
            let _ = play_stream(ctx, state, guild_id, &settings.station).await;
        }
        SuperviseAction::RestartStream => {
            if now < next_retry_at {
                return;
            }
            schedule_retry(state, guild_id, now);
            let Some(channel_id) = settings.channel_id else {
                return;
            };
            // セッションを作り直して接続し、流し直す。
            {
                let mut sessions = state.sessions.lock().unwrap();
                sessions.entry(guild_id).or_insert_with(|| {
                    SessionState::new(FEATURE, 0, "radio", Some(channel_id), now)
                });
                if let Some(session) = sessions.get_mut(&guild_id) {
                    session.idle_exempt = settings.always_on;
                }
            }
            let manager = match super::songbird(ctx).await {
                Some(manager) => manager,
                None => return,
            };
            let call = manager.get_or_insert(GuildId::new(guild_id));
            let current = {
                let handler = call.lock().await;
                handler.current_channel().map(|c| c.0.get())
            };
            if current != Some(channel_id as u64) {
                let mut handler = call.lock().await;
                if handler
                    .join(ChannelId::new(channel_id as u64))
                    .await
                    .is_err()
                {
                    return;
                }
            }
            super::receive::ensure_receiver_registered(state, guild_id, &call).await;
            let _ = play_stream(ctx, state, guild_id, &settings.station).await;
        }
    }
}

/// 再接続のバックオフを進め、次回試行時刻を記録する。
fn schedule_retry(state: &Arc<super::VcState>, guild_id: u64, now: f64) {
    let mut radios = state.radio.lock().unwrap();
    let entry = radios.entry(guild_id).or_insert_with(RadioGuild::new);
    let delay = entry.logic.restart_delay_and_advance();
    entry.next_retry_at = now + delay;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_json_conversion_roundtrip() {
        let common = CommonJson::Obj(vec![
            ("station".into(), CommonJson::Str("lush".into())),
            ("channel_id".into(), CommonJson::Int(42)),
            ("always_on".into(), CommonJson::Bool(true)),
        ]);
        let settings = clean_radio_settings(&to_radio_json(&common));
        assert_eq!(settings.station, "lush");
        assert_eq!(settings.channel_id, Some(42));
        assert!(settings.always_on);
        assert!(!settings.playing);
    }
}
