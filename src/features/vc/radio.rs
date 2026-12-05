//! 24/7 ラジオの Discord 配線。
//! 元: core/vc/radio.py（RadioCog / RadioPanelView / _supervise_guild）
//!
//! 仕組み: 局の公式ストリームを FFmpeg 子プロセス入力（再接続
//! オプションつき）で再生する。ffmpeg が使えない環境では Songbird の
//! HttpRequest 入力に落とす。
//! 設定は guild_settings の `radio` セクションに保存し、スーパーバイザー
//! タスクが logic::vc::radio::supervise_action の判定で再接続・復帰を行う。
//!
//! パネルは Python 版と同じく Components V2（PanelLayoutView 形）で
//! 送る。プレフィックス文脈では panel_v2 の共通入口が従来送信へ倒す。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateEmbedFooter, CreateInteractionResponse, CreateInteractionResponseFollowup,
    CreateInteractionResponseMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, GuildId,
};
use songbird::events::{Event, EventContext, EventHandler};
use songbird::input::{HttpRequest, Input, RawAdapter};
use songbird::tracks::TrackHandle;

use crate::features::support::GuildSettingsStore;
use crate::features::{Context, Data, Error};
use crate::logic::support::common::Json as CommonJson;
use crate::logic::support::emojis::{FAILED, SUCCESS};
use crate::logic::vc::radio::{
    clean_radio_settings, station_by_id, supervise_action, Json as RadioJson, RadioSettings,
    RadioState, Station, SuperviseAction, FEATURE, SECTION, STATIONS,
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

/// FFmpeg 子プロセスの stdout を Songbird へ流すための MediaSource
/// （music.rs の FfmpegPipeSource と同じ形。終了時にプロセスを止める）。
struct FfmpegPipeSource {
    child: std::process::Child,
    stdout: std::process::ChildStdout,
}

impl std::io::Read for FfmpegPipeSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.stdout.read(buf)
    }
}

impl std::io::Seek for FfmpegPipeSource {
    fn seek(&mut self, _pos: std::io::SeekFrom) -> std::io::Result<u64> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

impl symphonia::core::io::MediaSource for FfmpegPipeSource {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}

impl Drop for FfmpegPipeSource {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

/// FFmpeg の再接続オプション（元: radio.py の FFMPEG_BEFORE_OPTIONS）。
pub const FFMPEG_RECONNECT_ARGS: [&str; 6] = [
    "-reconnect",
    "1",
    "-reconnect_streamed",
    "1",
    "-reconnect_delay_max",
    "5",
];

/// 局ストリーム用の FFmpeg 入力を作る（元: make_stream_source の
/// FFmpegPCMAudio + FFMPEG_BEFORE_OPTIONS）。ストリーム切断時の一次
/// 復旧は FFmpeg の -reconnect が担い、プロセスごと落ちた場合だけ
/// スーパーバイザーのバックオフ再接続が効く。ffmpeg を起動できない
/// 環境では None（呼び出し側が HttpRequest に落とす）。
fn ffmpeg_stream_input(url: &str) -> Option<Input> {
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args(FFMPEG_RECONNECT_ARGS);
    cmd.args([
        "-i", url, "-vn", "-ar", "48000", "-ac", "2", "-f", "f32le", "pipe:1",
    ]);
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::null());
    cmd.stdin(std::process::Stdio::null());
    let mut child = cmd.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let source = FfmpegPipeSource { child, stdout };
    Some(RawAdapter::new(source, 48_000, 2).into())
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
    let input = ffmpeg_stream_input(station.url).unwrap_or_else(|| {
        HttpRequest::new(state.songbird_client.clone(), station.url.to_string()).into()
    });
    let handle = {
        let mut handler = call.lock().await;
        handler.play_input(input)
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

/// ラジオ開始の失敗種別（元: start_radio が投げる VoiceBusy と
/// それ以外の例外の区別）。
enum StartError {
    /// 他の機能が VC を使用中（元: VoiceBusy）。文面をそのまま返す。
    Busy(String),
    /// 接続などの失敗（元の汎用文面で返す）。
    Failed,
}

/// acquire のエラー文が「使用中」文（VoiceBusy 相当）かどうか。
fn is_busy_message(message: &str) -> bool {
    message.contains("で使用中です")
}

/// ラジオ開始の本体（元: RadioCog.start_radio）。
/// 接続確保→設定保存→再生までを行い、失敗は種別つきで返す。
#[allow(clippy::too_many_arguments)]
async fn start_radio_core(
    http: &serenity::Context,
    data: &Data,
    guild_id: u64,
    user_id: u64,
    user_name: &str,
    channel_id: u64,
    station_id: &str,
    text_channel_id: u64,
) -> Result<Station, StartError> {
    let station = station_by_id(station_id).ok_or(StartError::Failed)?;
    super::acquire_connection(
        http,
        data,
        guild_id,
        channel_id,
        FEATURE,
        user_id,
        user_name,
        text_channel_id,
    )
    .await
    .map_err(|message| {
        if is_busy_message(&message) {
            StartError::Busy(message)
        } else {
            StartError::Failed
        }
    })?;
    let mut settings = load_settings(&data.guild_settings, guild_id);
    settings.station = station_id.to_string();
    settings.channel_id = Some(channel_id as i64);
    settings.playing = true;
    save_settings(
        &data.guild_settings,
        guild_id,
        &settings,
        data.monotonic_now(),
    );
    apply_idle_exempt(data, guild_id, settings.always_on);
    {
        let mut radios = data.vc.radio.lock().unwrap();
        let entry = radios.entry(guild_id).or_insert_with(RadioGuild::new);
        entry.text_channel_id = text_channel_id;
        entry.logic.channel_id = settings.channel_id;
    }
    spawn_supervisor(http.clone(), data);
    play_stream(http, &data.vc, guild_id, station_id)
        .await
        .map_err(|_| StartError::Failed)?;
    Ok(*station)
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

/// パネル Embed の「使い方」フィールド（元: build_panel_embed）。
const PANEL_USAGE: &str = "1. ボイスチャンネルに入る\n\
    2. 下のメニューで局を選ぶ（選ばなければ現在の局）\n\
    3. 「再生開始」を押す\n\
    24/7 の ON/OFF はサーバー管理権限がある人だけが切り替えられます。";

/// パネル Embed のフッター（元: build_panel_embed）。
const PANEL_FOOTER: &str =
    "流れるのは各局が公式に公開しているストリームの再生だけです（再配信・録音はしません）。";

/// 「状態」フィールドの値（元: build_panel_embed の状態フィールド）。
fn panel_status_value(
    playing: bool,
    station: Option<&Station>,
    channel_label: &str,
    always_on: bool,
) -> String {
    let (name, desc) = station.map(|s| (s.name, s.desc)).unwrap_or(("", ""));
    format!(
        "再生中: **{}**\n局: **{name}**（{desc}）\nチャンネル: {channel_label}\n24/7: **{}**（ON の間は誰もいなくても退出せず、切れても自動で戻ります）",
        if playing { "はい" } else { "いいえ" },
        if always_on { "ON" } else { "OFF" },
    )
}

/// このギルドのセッションにラジオが乗っているか（元: session_has_radio）。
fn session_has_radio(data: &Data, guild_id: u64) -> bool {
    let sessions = data.vc.sessions.lock().unwrap();
    match sessions.get(&guild_id) {
        Some(session) => crate::logic::vc::radio::session_has_radio(
            &session.feature,
            &session
                .shared_leases
                .iter()
                .map(|lease| lease.feature.as_str())
                .collect::<Vec<_>>(),
        ),
        None => false,
    }
}

/// チャンネルがギルド内に実在するか（キャッシュ参照）。
fn channel_exists(http: &serenity::Context, guild_id: u64, channel_id: u64) -> bool {
    http.cache
        .guild(GuildId::new(guild_id))
        .map(|guild| guild.channels.contains_key(&ChannelId::new(channel_id)))
        .unwrap_or(false)
}

/// パネルの Embed（元: build_panel_embed）。
pub fn panel_embed(http: &serenity::Context, data: &Data, guild_id: u64) -> CreateEmbed {
    let settings = load_settings(&data.guild_settings, guild_id);
    let station = station_by_id(&settings.station);
    let channel_label = settings
        .channel_id
        .filter(|id| channel_exists(http, guild_id, *id as u64))
        .map(|id| format!("<#{id}>"))
        .unwrap_or_else(|| "未設定".to_string());
    CreateEmbed::new()
        .title("📻 ラジオ")
        .color(0x35B6F2)
        .field(
            "状態",
            panel_status_value(
                session_has_radio(data, guild_id),
                station,
                &channel_label,
                settings.always_on,
            ),
            false,
        )
        .field("使い方", PANEL_USAGE, false)
        .footer(CreateEmbedFooter::new(PANEL_FOOTER))
}

/// パネルの部品（元: RadioPanelView のセレクトとボタン3つ）。
pub fn panel_components(current_station: &str) -> Vec<CreateActionRow> {
    let select = CreateSelectMenu::new(
        "radio:station",
        CreateSelectMenuKind::String {
            options: STATIONS
                .iter()
                .map(|s| {
                    CreateSelectMenuOption::new(format!("{} — {}", s.name, s.desc), s.id)
                        .default_selection(s.id == current_station)
                })
                .collect(),
        },
    )
    .placeholder("流すラジオ局を選ぶ");
    let buttons = vec![
        CreateButton::new("radio:start")
            .label("▶ 再生開始")
            .style(ButtonStyle::Success),
        CreateButton::new("radio:stop")
            .label("⏹ 停止")
            .style(ButtonStyle::Danger),
        CreateButton::new("radio:toggle247")
            .label("🔁 24/7 切替")
            .style(ButtonStyle::Primary),
    ];
    vec![
        CreateActionRow::SelectMenu(select),
        CreateActionRow::Buttons(buttons),
    ]
}

/// ボタン応答を ephemeral で遅延させる
/// （元: interaction.response.defer(ephemeral=True)）。
async fn defer_ephemeral(http: &serenity::Context, interaction: &ComponentInteraction) {
    let _ = interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(
                CreateInteractionResponseMessage::new().ephemeral(true),
            ),
        )
        .await;
}

/// ephemeral の即時応答を返す
/// （元: interaction.response.send_message(..., ephemeral=True)）。
async fn respond_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) {
    let _ = interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await;
}

/// ephemeral の followup を送る
/// （元: interaction.followup.send(..., ephemeral=True)）。
async fn followup_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) {
    let _ = interaction
        .create_followup(
            http,
            CreateInteractionResponseFollowup::new()
                .content(content)
                .ephemeral(true),
        )
        .await;
}

/// 「▶ 再生開始」ボタン（元: RadioPanelView.start_button）。
async fn panel_start(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    guild_id: u64,
    selected_station: &str,
) {
    let Some(channel_id) =
        super::user_voice_channel(http, GuildId::new(guild_id), interaction.user.id)
    else {
        respond_ephemeral(
            http,
            interaction,
            &format!("{FAILED} 先にボイスチャンネルへ入ってください。"),
        )
        .await;
        return;
    };
    defer_ephemeral(http, interaction).await;
    match start_radio_core(
        http,
        data,
        guild_id,
        interaction.user.id.get(),
        &interaction.user.name,
        channel_id.get(),
        selected_station,
        interaction.channel_id.get(),
    )
    .await
    {
        Ok(station) => {
            followup_ephemeral(
                http,
                interaction,
                &format!("{SUCCESS} 📻 **{}** を流し始めました。", station.name),
            )
            .await;
        }
        Err(StartError::Busy(message)) => {
            followup_ephemeral(http, interaction, &message).await;
        }
        Err(StartError::Failed) => {
            followup_ephemeral(
                http,
                interaction,
                &format!("{FAILED} 接続に失敗しました。少し待ってからもう一度お試しください。"),
            )
            .await;
        }
    }
}

/// 「⏹ 停止」ボタン（元: RadioPanelView.stop_button）。
/// Python 版 stop_radio は playing=False と always_on=False を保存する。
async fn panel_stop(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    guild_id: u64,
) {
    defer_ephemeral(http, interaction).await;
    stop_radio(http, data, guild_id).await;
    let mut settings = load_settings(&data.guild_settings, guild_id);
    settings.playing = false;
    settings.always_on = false;
    save_settings(
        &data.guild_settings,
        guild_id,
        &settings,
        data.monotonic_now(),
    );
    followup_ephemeral(
        http,
        interaction,
        "📻 ラジオを止めました（24/7 も OFF になりました）。",
    )
    .await;
}

/// 「🔁 24/7 切替」ボタン（元: RadioPanelView.toggle_button）。
async fn panel_toggle(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    guild_id: u64,
    selected_station: &str,
) {
    let can_manage = interaction
        .member
        .as_ref()
        .and_then(|member| member.permissions)
        .map(|perms| perms.manage_guild() || perms.administrator())
        .unwrap_or(false);
    if !can_manage {
        respond_ephemeral(
            http,
            interaction,
            &format!("{FAILED} 24/7 の切替はサーバー管理権限がある人だけが行えます。"),
        )
        .await;
        return;
    }
    defer_ephemeral(http, interaction).await;
    let mut settings = load_settings(&data.guild_settings, guild_id);
    if settings.always_on {
        settings.always_on = false;
        save_settings(
            &data.guild_settings,
            guild_id,
            &settings,
            data.monotonic_now(),
        );
        apply_idle_exempt(data, guild_id, false);
        followup_ephemeral(
            http,
            interaction,
            "🔁 24/7 を **OFF** にしました（再生はそのまま続けます）。",
        )
        .await;
        return;
    }
    // ON にする: 流すチャンネルを決める（現在のセッション → 自分の VC → 保存済み）。
    let session_channel = {
        let sessions = data.vc.sessions.lock().unwrap();
        sessions
            .get(&guild_id)
            .and_then(|session| session.channel_id)
            .map(|id| id as u64)
            .filter(|id| channel_exists(http, guild_id, *id))
    };
    let channel_id = session_channel
        .or_else(|| {
            super::user_voice_channel(http, GuildId::new(guild_id), interaction.user.id)
                .map(|id| id.get())
        })
        .or_else(|| {
            settings
                .channel_id
                .map(|id| id as u64)
                .filter(|id| channel_exists(http, guild_id, *id))
        });
    let Some(channel_id) = channel_id else {
        followup_ephemeral(
            http,
            interaction,
            &format!(
                "{FAILED} 流すボイスチャンネルが決まっていません。先に VC へ入ってから切り替えてください。"
            ),
        )
        .await;
        return;
    };
    settings.always_on = true;
    settings.playing = true;
    settings.channel_id = Some(channel_id as i64);
    settings.station = selected_station.to_string();
    save_settings(
        &data.guild_settings,
        guild_id,
        &settings,
        data.monotonic_now(),
    );
    if session_has_radio(data, guild_id) {
        apply_idle_exempt(data, guild_id, true);
        followup_ephemeral(
            http,
            interaction,
            &format!("🔁 24/7 を **ON** にしました（<#{channel_id}> で流し続けます）。"),
        )
        .await;
        return;
    }
    match start_radio_core(
        http,
        data,
        guild_id,
        interaction.user.id.get(),
        &interaction.user.name,
        channel_id,
        selected_station,
        interaction.channel_id.get(),
    )
    .await
    {
        Ok(station) => {
            followup_ephemeral(
                http,
                interaction,
                &format!(
                    "🔁 24/7 を **ON** にしました。<#{channel_id}> で **{}** を流し続けます。",
                    station.name
                ),
            )
            .await;
        }
        Err(StartError::Busy(message)) => {
            followup_ephemeral(http, interaction, &message).await;
        }
        Err(StartError::Failed) => {
            followup_ephemeral(
                http,
                interaction,
                &format!("{FAILED} 接続に失敗しました。少し待ってからもう一度お試しください。"),
            )
            .await;
        }
    }
}

/// ラジオパネル（元: RadioPanelView）。/vc パネルの radio_panel から開く。
/// Python 版と同じく ephemeral で出し、View の選択状態（選んだ局）を
/// 保持してボタン操作へ渡す。timeout は Python 版 View と同じ 300 秒。
pub async fn open_panel(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let http = ctx.serenity_context();
    let data = ctx.data();
    let mut selected_station = load_settings(&data.guild_settings, guild_id.get()).station;
    let message = crate::features::panel_v2::send_panel_initial(
        ctx,
        panel_embed(http, data, guild_id.get()),
        panel_components(&selected_station),
        true,
    )
    .await?;
    let shard = http.shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(300))
            .stream(),
    );
    while let Some(interaction) = stream.next().await {
        match interaction.data.custom_id.as_str() {
            "radio:station" => {
                let _ = interaction
                    .create_response(http, serenity::CreateInteractionResponse::Acknowledge)
                    .await;
                if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &interaction.data.kind
                {
                    if let Some(value) = values.first() {
                        selected_station = value.clone();
                    }
                }
            }
            "radio:start" => {
                panel_start(http, data, &interaction, guild_id.get(), &selected_station).await;
            }
            "radio:stop" => {
                panel_stop(http, data, &interaction, guild_id.get()).await;
            }
            "radio:toggle247" => {
                panel_toggle(http, data, &interaction, guild_id.get(), &selected_station).await;
            }
            _ => {}
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- スーパーバイザー

/// スーパーバイザーを起動する（初回だけ）。起動フック用:
/// main.rs の on_ready から呼ぶと、Bot 再起動直後から全ギルドの
/// 24/7 復帰が始まる（元: RadioCog.cog_load の tasks.loop 起動）。
pub fn spawn_supervisor(ctx: serenity::Context, data: &Data) {
    let state = data.vc.clone();
    {
        let mut started = state.radio_supervisor.lock().unwrap();
        if *started {
            return;
        }
        *started = true;
    }
    let settings_store = data.guild_settings.clone();
    tokio::spawn(supervise_loop(ctx, state, settings_store));
}

/// 監視対象のギルド一覧: 実行状態を持つギルド ∪ guild_settings の
/// radio セクションを持つ全ギルド（元: _supervisor の
/// store.all_sections(SECTION) 走査）。設定側だけにあるギルドは
/// 実行状態を作ってから返す（再起動直後の復帰のため）。
fn supervised_guild_ids(
    state: &Arc<super::VcState>,
    settings_store: &GuildSettingsStore,
) -> Vec<u64> {
    let mut guild_ids: Vec<u64> = state.radio.lock().unwrap().keys().copied().collect();
    for (guild_key, _section) in settings_store.all_raw_sections(SECTION) {
        if let Ok(guild_id) = guild_key.parse::<u64>() {
            if !guild_ids.contains(&guild_id) {
                guild_ids.push(guild_id);
            }
        }
    }
    guild_ids
}

/// 24/7 復帰と再接続の監視（元: _supervise_guild の周期実行）。
async fn supervise_loop(
    ctx: serenity::Context,
    state: Arc<super::VcState>,
    settings_store: Arc<GuildSettingsStore>,
) {
    loop {
        tokio::time::sleep(Duration::from_secs(15)).await;
        for guild_id in supervised_guild_ids(&state, &settings_store) {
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
    fn ffmpeg_reconnect_args_match_python() {
        // オラクル: radio.py の FFMPEG_BEFORE_OPTIONS
        assert_eq!(
            FFMPEG_RECONNECT_ARGS.join(" "),
            "-reconnect 1 -reconnect_streamed 1 -reconnect_delay_max 5"
        );
    }

    #[test]
    fn panel_components_match_python_view() {
        // オラクル: radio.py の RadioPanelView（セレクト＋ボタン3つ）。
        let rows = panel_components("lush");
        let json = serde_json::to_value(&rows).unwrap();
        let rows = json.as_array().unwrap();
        assert_eq!(rows.len(), 2);
        // 局セレクト: custom_id・placeholder・選択肢ラベル・既定選択。
        let select = &rows[0]["components"][0];
        assert_eq!(select["custom_id"], "radio:station");
        assert_eq!(select["placeholder"], "流すラジオ局を選ぶ");
        let options = select["options"].as_array().unwrap();
        assert_eq!(options.len(), STATIONS.len());
        for (option, station) in options.iter().zip(STATIONS.iter()) {
            assert_eq!(
                option["label"],
                format!("{} — {}", station.name, station.desc)
            );
            assert_eq!(option["value"], station.id);
            assert_eq!(
                option["default"].as_bool().unwrap_or(false),
                station.id == "lush"
            );
        }
        // ボタン3つ: custom_id・ラベル・スタイル（primary=1, success=3, danger=4）。
        let buttons = rows[1]["components"].as_array().unwrap();
        assert_eq!(buttons.len(), 3);
        assert_eq!(buttons[0]["custom_id"], "radio:start");
        assert_eq!(buttons[0]["label"], "▶ 再生開始");
        assert_eq!(buttons[0]["style"], 3);
        assert_eq!(buttons[1]["custom_id"], "radio:stop");
        assert_eq!(buttons[1]["label"], "⏹ 停止");
        assert_eq!(buttons[1]["style"], 4);
        assert_eq!(buttons[2]["custom_id"], "radio:toggle247");
        assert_eq!(buttons[2]["label"], "🔁 24/7 切替");
        assert_eq!(buttons[2]["style"], 1);
    }

    #[test]
    fn panel_status_value_matches_python() {
        // オラクル: radio.py の build_panel_embed の「状態」フィールド。
        let station = station_by_id("groovesalad");
        assert_eq!(
            panel_status_value(true, station, "<#42>", false),
            "再生中: **はい**\n\
             局: **SomaFM Groove Salad**（アンビエント）\n\
             チャンネル: <#42>\n\
             24/7: **OFF**（ON の間は誰もいなくても退出せず、切れても自動で戻ります）"
        );
        assert_eq!(
            panel_status_value(false, station, "未設定", true),
            "再生中: **いいえ**\n\
             局: **SomaFM Groove Salad**（アンビエント）\n\
             チャンネル: 未設定\n\
             24/7: **ON**（ON の間は誰もいなくても退出せず、切れても自動で戻ります）"
        );
    }

    #[test]
    fn busy_message_detection() {
        assert!(is_busy_message(
            "<:failed:1490986584676368535> いまこのサーバーのボイスチャンネルは **音楽再生**（太郎 さんが開始）で使用中です。"
        ));
        assert!(!is_busy_message(
            "ボイスチャンネルへ接続できませんでした: test"
        ));
        assert!(!is_busy_message("音声基盤が初期化されていません。"));
    }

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
