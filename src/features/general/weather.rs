//! 天気予報の Discord 配線。
//! 元: src/core/general/weather/cog.py（WeatherCog / WeatherView /
//! WeatherScheduleView）+ forecast.py の fetch_forecast + store.py。
//!
//! 呼び出し形態は Python 版どおり /general パネルの入口のみ
//! （dispatch 値 "weather"）。スラッシュコマンドは持たない。
//! 地域は「地方ブロック → 発表官署」の2段セレクトで選び、サーバーの
//! 既定地域（guild_settings の weather セクション）とユーザー個人の
//! 前回地域（weather_users.json）を覚える。
//! 定時投稿は spawn_tasks の毎分ループで、設定したサーバーへ主要12地点の
//! 「全国の天気」を毎日1回投稿する（既定 OFF）。
//!
//! 既知の差分 / TODO:
//! - Python 版は予報カードを PNG 画像（render.py）で出すが、Rust 版は
//!   テキスト Embed で代替する（TODO: shared/image 基盤でのカード描画）。
//! - 予報の10分キャッシュはプロセス内メモリのみ（Python 版と同じ）。
//! - 発表時刻・取得時刻は Embed フッターに必ず明記し、取得失敗時は
//!   古い予報を最新と偽らない（Python 版と同じ方針）。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, EditMessage, Message,
};

use super::econ::{
    disable_components, iso_from_epoch, jst_date_string, now_epoch, wait_owner_action,
};
use crate::features::game::lobby::respond_ephemeral;
use crate::features::support::GuildSettingsStore;
use crate::features::{Context, Data, Error};
use crate::logic::general::weather::{
    self, AreaForecast, DayForecast, BLOCKS, FORECAST_URL, MAJOR_CITIES, USER_AGENT,
};
use crate::logic::support::common::Json;
use crate::logic::support::guild_settings::{weather_post_due, weather_settings, WEATHER_SECTION};
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};
use crate::shared::json_store::{DirtyFlush, JsonStore};

const PANEL_TIMEOUT: Duration = Duration::from_secs(600);
const CACHE_TTL_SECONDS: u64 = 600; // Python 版 CACHE_TTL_SECONDS
const CARD_COLOR: u32 = 0xFF_FF_FF;

// ---------------------------------------------------------------------
// 状態（store.py の WeatherUserStore + Cog の予報キャッシュ）
// ---------------------------------------------------------------------

/// 天気配線の状態（Data に1つ持つ）。
pub struct WeatherFeature {
    file: JsonStore,
    /// ユーザーID文字列 -> 最後に見た office コード（store.py）。
    last_area: HashMap<String, String>,
    /// office コード -> (取得時刻, 予報) の短いキャッシュ（cog.py）。
    cache: HashMap<String, (Instant, AreaForecast)>,
    transport: Arc<dyn HttpTransport>,
}

impl WeatherFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("WEATHER_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| crate::features::game::data_file("weather_users.json"));
        Self::load_from(path, Arc::new(ReqwestTransport))
    }

    pub fn load_from(path: PathBuf, transport: Arc<dyn HttpTransport>) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut last_area = HashMap::new();
        if let Some(Json::Obj(pairs)) = file.state().get("last_area") {
            for (uid, code) in pairs {
                if let Json::Str(code) = code {
                    last_area.insert(uid.clone(), code.clone());
                }
            }
        }
        Self {
            file,
            last_area,
            cache: HashMap::new(),
            transport,
        }
    }

    /// store.last_area: そのユーザーの前回地域。
    pub fn last_area(&self, user_id: u64) -> Option<String> {
        self.last_area.get(&user_id.to_string()).cloned()
    }

    /// store.remember: 前回地域を覚える（変わったときだけ保存）。
    pub fn remember(&mut self, user_id: u64, office_code: &str) {
        let key = user_id.to_string();
        if self.last_area.get(&key).map(|v| v.as_str()) == Some(office_code) {
            return;
        }
        self.last_area.insert(key, office_code.to_string());
        self.sync();
    }

    fn sync(&mut self) {
        let entries: Vec<(String, Json)> = self
            .last_area
            .iter()
            .map(|(uid, code)| (uid.clone(), Json::Str(code.clone())))
            .collect();
        let root = Json::Obj(vec![
            ("version".to_string(), Json::Int(1)),
            ("last_area".to_string(), Json::Obj(entries)),
        ]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }
}

// ---------------------------------------------------------------------
// 予報取得（forecast.fetch_forecast + cog.get_forecast / get_national）
// ---------------------------------------------------------------------

/// 予報を取得する（10分キャッシュ付き。失敗は Err に Python 版
/// WeatherFetchError の文言）。
pub async fn get_forecast(
    feature: &Mutex<WeatherFeature>,
    office_code: &str,
) -> Result<AreaForecast, String> {
    let transport = {
        let guard = feature.lock().unwrap();
        if let Some((at, cached)) = guard.cache.get(office_code) {
            if at.elapsed() < Duration::from_secs(CACHE_TTL_SECONDS) {
                return Ok(cached.clone());
            }
        }
        guard.transport.clone()
    };
    let url = FORECAST_URL.replace("{code}", office_code);
    let request = HttpRequest::get(url)
        .with_header("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(15));
    let response = transport
        .request(request)
        .await
        .map_err(|_| "気象庁への接続に失敗しました".to_string())?;
    if response.status != 200 {
        return Err(format!(
            "気象庁への接続に失敗しました（HTTP {}）",
            response.status
        ));
    }
    let payload = weather::parse_json(&response.text())
        .ok_or_else(|| "予報データの形式が想定と異なります".to_string())?;
    let forecast = weather::parse_forecast(&payload, office_code, &iso_from_epoch(now_epoch()))?;
    feature
        .lock()
        .unwrap()
        .cache
        .insert(office_code.to_string(), (Instant::now(), forecast.clone()));
    Ok(forecast)
}

/// 主要12地点の予報を集める（取れた地点だけ返す。cog.get_national）。
pub async fn get_national(feature: &Mutex<WeatherFeature>) -> Vec<(String, AreaForecast)> {
    let mut entries = Vec::new();
    for (code, label) in MAJOR_CITIES {
        match get_forecast(feature, code).await {
            Ok(forecast) => entries.push((label.to_string(), forecast)),
            Err(error) => {
                tracing::warn!("weather: 全国概況の取得に失敗 code={code}: {error}");
            }
        }
    }
    entries
}

// ---------------------------------------------------------------------
// 表示整形（render.py のテキスト代替）
// ---------------------------------------------------------------------

/// ISO 文字列を "M/D HH:MM" に短くする（フッターの発表/取得時刻用）。
pub fn short_stamp(iso: &str) -> String {
    let bytes: Vec<char> = iso.chars().collect();
    if bytes.len() >= 16 && bytes[4] == '-' && bytes[7] == '-' {
        let date: String = bytes[5..10].iter().collect();
        let time: String = bytes[11..16].iter().collect();
        return format!("{} {time}", date.replace('-', "/"));
    }
    iso.to_string()
}

fn temp_string(temp_max: Option<i64>, temp_min: Option<i64>) -> String {
    weather::temp_text(temp_max, temp_min)
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

/// 短期予報1日分の表示行（Embed フィールド値）。
pub fn day_line(day: &DayForecast) -> String {
    let mut parts: Vec<String> = Vec::new();
    let text = weather::clean_weather_text(Some(&day.weather_text));
    if !text.is_empty() {
        parts.push(text);
    }
    let temps = temp_string(day.temp_max, day.temp_min);
    if !temps.is_empty() {
        parts.push(temps);
    }
    if let Some(pop) = day.pop {
        parts.push(format!("降水 {pop}%"));
    }
    if parts.is_empty() {
        "—".to_string()
    } else {
        parts.join("　")
    }
}

/// 週間予報1日分の表示行。
pub fn weekly_line(day: &weather::WeeklyDay) -> String {
    let mut parts: Vec<String> = vec![format!(
        "{}（{}）",
        weather::md(&day.date),
        weather::weekday(&day.date)
    )];
    let kind = match weather::weather_kind(Some(&day.weather_code)) {
        "sunny" => "晴れ",
        "cloudy" => "くもり",
        "rain" => "雨",
        "snow" => "雪",
        _ => "—",
    };
    parts.push(kind.to_string());
    if let Some(pop) = day.pop {
        parts.push(format!("{pop}%"));
    }
    let temps = temp_string(day.temp_max, day.temp_min);
    if !temps.is_empty() {
        parts.push(temps);
    }
    if !day.reliability.is_empty() {
        parts.push(format!("信頼度{}", day.reliability));
    }
    parts.join(" ")
}

/// 予報パネルの説明文（Python 版 WeatherView.embed の本文）。
pub fn panel_description(notice: Option<&str>, error: Option<&str>, has_forecast: bool) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(notice) = notice {
        lines.push(notice.to_string());
    }
    if let Some(error) = error {
        lines.push(format!(
            "予報を取得できませんでした（{error}）。時間をおいて地域を選び直してください。"
        ));
    } else if !has_forecast {
        lines.push(
            "地域を選ぶと、今日・明日・明後日の予報と週間予報を表示します（気象庁のデータ・日本国内のみ）。"
                .to_string(),
        );
    } else {
        lines.push("出典: 気象庁 / 取得時刻はフッターに表示しています。".to_string());
    }
    lines.join("\n")
}

/// 予報パネルの Embed（PNG カードのテキスト代替）。
pub fn forecast_embed(state: &WeatherPanelState) -> CreateEmbed {
    let mut embed = CreateEmbed::new()
        .title("天気")
        .description(panel_description(
            state.notice.as_deref(),
            state.error.as_deref(),
            state.forecast.is_some(),
        ))
        .color(CARD_COLOR);
    if let Some(forecast) = &state.forecast {
        let label = weather::office_name(Some(&forecast.office_code)).unwrap_or("");
        embed = embed.field(
            format!("{}（{}）", forecast.area_name, label),
            format!(
                "発表: {} {}",
                forecast.publishing_office,
                forecast
                    .report_datetime
                    .as_deref()
                    .map(short_stamp)
                    .unwrap_or_else(|| "—".to_string())
            ),
            false,
        );
        for day in &forecast.days {
            embed = embed.field(
                format!(
                    "{}（{}）",
                    weather::md(&day.date),
                    weather::weekday(&day.date)
                ),
                day_line(day),
                true,
            );
        }
        if !forecast.weekly.is_empty() {
            let lines: Vec<String> = forecast.weekly.iter().map(weekly_line).collect();
            embed = embed.field("週間予報", lines.join("\n"), false);
        }
        embed = embed.footer(serenity::CreateEmbedFooter::new(format!(
            "取得: {}",
            short_stamp(&forecast.fetched_at)
        )));
    }
    embed
}

/// 全国の天気の Embed（render_national_png のテキスト代替）。
pub fn national_embed(entries: &[(String, AreaForecast)], fetched_at: &str) -> CreateEmbed {
    let mut embed = CreateEmbed::new().title("全国の天気").color(CARD_COLOR);
    for (label, forecast) in entries {
        let value = match forecast.days.first() {
            Some(day) => day_line(day),
            None => "—".to_string(),
        };
        embed = embed.field(label.clone(), value, true);
    }
    embed.footer(serenity::CreateEmbedFooter::new(format!(
        "出典: 気象庁 / 取得: {}",
        short_stamp(fetched_at)
    )))
}

// ---------------------------------------------------------------------
// パネル状態とコンポーネント
// ---------------------------------------------------------------------

/// 天気パネルの状態（Python 版 WeatherView）。
pub struct WeatherPanelState {
    pub guild_id: i64,
    pub is_admin: bool,
    pub area_code: Option<String>,
    pub block_code: Option<String>,
    pub forecast: Option<AreaForecast>,
    pub error: Option<String>,
    pub notice: Option<String>,
}

impl WeatherPanelState {
    pub fn new(guild_id: i64, is_admin: bool, area_code: Option<String>) -> Self {
        let block_code = area_code
            .as_deref()
            .and_then(weather::office_block)
            .map(str::to_string);
        Self {
            guild_id,
            is_admin,
            area_code,
            block_code,
            forecast: None,
            error: None,
            notice: None,
        }
    }
}

fn select_options(pairs: &[(&str, &str)], current: Option<&str>) -> Vec<CreateSelectMenuOption> {
    pairs
        .iter()
        .map(|(value, label)| {
            CreateSelectMenuOption::new(*label, *value).default_selection(current == Some(*value))
        })
        .collect()
}

pub fn weather_components(state: &WeatherPanelState) -> Vec<CreateActionRow> {
    let block_pairs: Vec<(&str, &str)> = BLOCKS
        .iter()
        .map(|(code, label, _)| (*code, *label))
        .collect();
    let mut rows = vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "weather:block",
            CreateSelectMenuKind::String {
                options: select_options(&block_pairs, state.block_code.as_deref()),
            },
        )
        .placeholder("地方を選ぶ"),
    )];
    let offices: &[(&str, &str)] = state
        .block_code
        .as_deref()
        .map(weather::offices_of_block)
        .unwrap_or(&[]);
    let area_options = if offices.is_empty() {
        vec![CreateSelectMenuOption::new(
            "先に地方を選んでください",
            "__none__",
        )]
    } else {
        select_options(offices, state.area_code.as_deref())
    };
    rows.push(CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "weather:area",
            CreateSelectMenuKind::String {
                options: area_options,
            },
        )
        .placeholder("地域を選ぶ")
        .disabled(offices.is_empty()),
    ));
    let mut buttons = Vec::new();
    if state.is_admin {
        buttons.push(
            CreateButton::new("weather:set_default")
                .label("サーバーの既定地域に設定")
                .style(ButtonStyle::Secondary)
                .disabled(state.area_code.is_none()),
        );
        buttons.push(
            CreateButton::new("weather:schedule")
                .label("定時投稿の設定")
                .style(ButtonStyle::Secondary),
        );
    }
    buttons.push(
        CreateButton::new("weather:close")
            .label("閉じる")
            .style(ButtonStyle::Secondary),
    );
    rows.push(CreateActionRow::Buttons(buttons));
    rows
}

/// 選択中地域の予報を取り直す（Python 版 WeatherView.prepare）。
async fn prepare(data: &Data, state: &mut WeatherPanelState) {
    state.error = None;
    state.forecast = None;
    let Some(area_code) = state.area_code.clone() else {
        return;
    };
    match get_forecast(&data.weather, &area_code).await {
        Ok(forecast) => state.forecast = Some(forecast),
        Err(error) => state.error = Some(error),
    }
}

fn string_value(interaction: &serenity::ComponentInteraction) -> Option<String> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.first().cloned(),
        _ => None,
    }
}

async fn update_panel(
    http: &serenity::Context,
    interaction: &serenity::ComponentInteraction,
    state: &WeatherPanelState,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(forecast_embed(state))
                    .components(weather_components(state)),
            ),
        )
        .await?;
    Ok(())
}

/// /general パネルからの入口（dispatch 値 "weather"）。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let Some(guild_id) = interaction.guild_id.map(|g| g.get()) else {
        respond_ephemeral(http, interaction, "サーバー内でのみ使えます。").await?;
        return Ok(());
    };
    // 取得を伴うため先にACKする（Python 版 open_panel と同じ作法）。
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    data.guild_settings.ensure_loaded(now_epoch());
    let raw = data
        .guild_settings
        .get_raw_section(guild_id as i64, WEATHER_SECTION);
    let settings = weather_settings(&raw);
    let mut area_code = settings.default_area.clone();
    if area_code.is_none() {
        if let Some(last) = data.weather.lock().unwrap().last_area(owner) {
            if weather::office_name(Some(&last)).is_some() {
                area_code = Some(last);
            }
        }
    }
    let is_admin =
        crate::features::support::support_permissions(interaction.member.as_ref()).manage_guild;
    let mut state = WeatherPanelState::new(guild_id as i64, is_admin, area_code);
    prepare(data, &mut state).await;
    let message = interaction
        .channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(forecast_embed(&state))
                .components(weather_components(&state)),
        )
        .await?;
    drive_weather_panel(ctx, data, message, owner, state).await
}

/// 天気パネルの操作ループ。
pub async fn drive_weather_panel(
    ctx: &Context<'_>,
    data: &Data,
    message: Message,
    owner: u64,
    mut state: WeatherPanelState,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "weather:block" => {
                if let Some(value) = string_value(&interaction) {
                    state.block_code = Some(value);
                    state.notice = None;
                }
                update_panel(http, &interaction, &state).await?;
            }
            "weather:area" => {
                let Some(value) = string_value(&interaction) else {
                    continue;
                };
                if value == "__none__" {
                    interaction
                        .create_response(
                            http,
                            CreateInteractionResponse::Defer(
                                CreateInteractionResponseMessage::new(),
                            ),
                        )
                        .await?;
                    continue;
                }
                // prepare() は外部 HTTP のため、先に defer で ACK する。
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                state.area_code = Some(value.clone());
                state.block_code = weather::office_block(&value).map(str::to_string);
                state.notice = None;
                data.weather.lock().unwrap().remember(owner, &value);
                prepare(data, &mut state).await;
                let _ = message
                    .channel_id
                    .edit_message(
                        http,
                        message.id,
                        EditMessage::new()
                            .embed(forecast_embed(&state))
                            .components(weather_components(&state)),
                    )
                    .await;
            }
            "weather:set_default" => {
                if let Some(area_code) = state.area_code.clone() {
                    data.guild_settings.update_raw_section(
                        state.guild_id,
                        WEATHER_SECTION,
                        &[(
                            "default_area".to_string(),
                            Some(Json::Str(area_code.clone())),
                        )],
                        now_epoch(),
                    );
                    let label = weather::office_name(Some(&area_code)).unwrap_or(&area_code);
                    state.notice = Some(format!("サーバーの既定地域を「{label}」に設定しました。"));
                }
                update_panel(http, &interaction, &state).await?;
            }
            "weather:schedule" => {
                if !state.is_admin {
                    continue;
                }
                let raw = data
                    .guild_settings
                    .get_raw_section(state.guild_id, WEATHER_SECTION);
                let mut schedule = ScheduleState::new(weather_settings(&raw));
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(schedule_embed(&schedule))
                                .components(schedule_components(&schedule)),
                        ),
                    )
                    .await?;
                match drive_schedule_panel(
                    ctx,
                    data,
                    &message,
                    owner,
                    state.guild_id,
                    &mut schedule,
                )
                .await?
                {
                    ScheduleOutcome::Back => {
                        prepare(data, &mut state).await;
                        let _ = message
                            .channel_id
                            .edit_message(
                                http,
                                message.id,
                                EditMessage::new()
                                    .embed(forecast_embed(&state))
                                    .components(weather_components(&state)),
                            )
                            .await;
                    }
                    ScheduleOutcome::Timeout => return Ok(()),
                }
            }
            "weather:close" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(forecast_embed(&state))
                                .components(Vec::new()),
                        ),
                    )
                    .await?;
                return Ok(());
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------
// 定時投稿の設定ビュー（WeatherScheduleView）
// ---------------------------------------------------------------------

/// 定時投稿設定の状態。
pub struct ScheduleState {
    pub channel_id: Option<i64>,
    pub hour: u32,
    pub minute: u32,
    pub enabled: bool,
    pub notice: Option<String>,
}

impl ScheduleState {
    pub fn new(settings: crate::logic::support::guild_settings::WeatherSettings) -> Self {
        let (mut hour, mut minute) = (7u32, 0u32);
        if let Some(text) = settings.post_time.as_deref() {
            let parts: Vec<&str> = text.split(':').collect();
            if parts.len() == 2 {
                if let (Ok(h), Ok(m)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) {
                    hour = if h <= 23 { h } else { 7 };
                    minute = if [0, 15, 30, 45].contains(&m) { m } else { 0 };
                }
            }
        }
        Self {
            channel_id: settings.post_channel_id,
            hour,
            minute,
            enabled: settings.post_enabled,
            notice: None,
        }
    }
}

/// 定時投稿設定の説明文（Python 版 WeatherScheduleView.embed）。
pub fn schedule_description(state: &ScheduleState) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(notice) = &state.notice {
        lines.push(notice.clone());
    }
    let on_off = if state.enabled { "ON" } else { "OFF" };
    let channel = match state.channel_id {
        Some(id) => format!("<#{id}>"),
        None => "未設定".to_string(),
    };
    lines.push(format!(
        "現在の設定: **{on_off}** / 投稿先: {channel} / 時刻: {:02}:{:02}（JST）",
        state.hour, state.minute
    ));
    lines
        .push("保存すると、毎日その時刻に主要地点の「全国の天気」カードを投稿します。".to_string());
    lines.join("\n")
}

pub fn schedule_embed(state: &ScheduleState) -> CreateEmbed {
    CreateEmbed::new()
        .title("天気の定時投稿")
        .description(schedule_description(state))
        .color(CARD_COLOR)
}

pub fn schedule_components(state: &ScheduleState) -> Vec<CreateActionRow> {
    let hour_options: Vec<CreateSelectMenuOption> = (0..24u32)
        .map(|hour| {
            CreateSelectMenuOption::new(format!("{hour}時"), hour.to_string())
                .default_selection(hour == state.hour)
        })
        .collect();
    let minute_options: Vec<CreateSelectMenuOption> = [0u32, 15, 30, 45]
        .iter()
        .map(|minute| {
            CreateSelectMenuOption::new(format!("{minute:02}分"), minute.to_string())
                .default_selection(*minute == state.minute)
        })
        .collect();
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "weather:sched_channel",
                CreateSelectMenuKind::Channel {
                    channel_types: Some(vec![serenity::ChannelType::Text]),
                    default_channels: state.channel_id.map(|id| vec![ChannelId::new(id as u64)]),
                },
            )
            .placeholder("投稿先チャンネル"),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "weather:sched_hour",
                CreateSelectMenuKind::String {
                    options: hour_options,
                },
            )
            .placeholder("投稿する時"),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "weather:sched_minute",
                CreateSelectMenuKind::String {
                    options: minute_options,
                },
            )
            .placeholder("投稿する分"),
        ),
        CreateActionRow::Buttons(vec![
            CreateButton::new("weather:sched_save")
                .label("保存してONにする")
                .style(ButtonStyle::Primary),
            CreateButton::new("weather:sched_off")
                .label("定時投稿をOFFにする")
                .style(ButtonStyle::Secondary),
            CreateButton::new("weather:sched_back")
                .label("天気に戻る")
                .style(ButtonStyle::Secondary),
        ]),
    ]
}

enum ScheduleOutcome {
    Back,
    Timeout,
}

async fn update_schedule(
    http: &serenity::Context,
    interaction: &serenity::ComponentInteraction,
    state: &ScheduleState,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(schedule_embed(state))
                    .components(schedule_components(state)),
            ),
        )
        .await?;
    Ok(())
}

/// 定時投稿設定ビューの操作ループ。
async fn drive_schedule_panel(
    ctx: &Context<'_>,
    data: &Data,
    message: &Message,
    owner: u64,
    guild_id: i64,
    state: &mut ScheduleState,
) -> Result<ScheduleOutcome, Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, message).await;
            return Ok(ScheduleOutcome::Timeout);
        };
        match interaction.data.custom_id.as_str() {
            "weather:sched_channel" => {
                if let serenity::ComponentInteractionDataKind::ChannelSelect { values } =
                    &interaction.data.kind
                {
                    if let Some(channel) = values.first() {
                        state.channel_id = Some(channel.get() as i64);
                        state.notice = None;
                    }
                }
                update_schedule(http, &interaction, state).await?;
            }
            "weather:sched_hour" => {
                if let Some(value) = string_value(&interaction) {
                    if let Ok(hour) = value.parse::<u32>() {
                        state.hour = hour;
                        state.notice = None;
                    }
                }
                update_schedule(http, &interaction, state).await?;
            }
            "weather:sched_minute" => {
                if let Some(value) = string_value(&interaction) {
                    if let Ok(minute) = value.parse::<u32>() {
                        state.minute = minute;
                        state.notice = None;
                    }
                }
                update_schedule(http, &interaction, state).await?;
            }
            "weather:sched_save" => {
                let Some(channel_id) = state.channel_id else {
                    state.notice = Some("投稿先チャンネルを選んでください。".to_string());
                    update_schedule(http, &interaction, state).await?;
                    continue;
                };
                data.guild_settings.update_raw_section(
                    guild_id,
                    WEATHER_SECTION,
                    &[
                        ("post_enabled".to_string(), Some(Json::Bool(true))),
                        ("post_channel_id".to_string(), Some(Json::Int(channel_id))),
                        (
                            "post_time".to_string(),
                            Some(Json::Str(format!("{:02}:{:02}", state.hour, state.minute))),
                        ),
                    ],
                    now_epoch(),
                );
                state.enabled = true;
                state.notice = Some("定時投稿を保存しました。".to_string());
                update_schedule(http, &interaction, state).await?;
            }
            "weather:sched_off" => {
                data.guild_settings.update_raw_section(
                    guild_id,
                    WEATHER_SECTION,
                    &[("post_enabled".to_string(), Some(Json::Bool(false)))],
                    now_epoch(),
                );
                state.enabled = false;
                state.notice = Some("定時投稿をOFFにしました。".to_string());
                update_schedule(http, &interaction, state).await?;
            }
            "weather:sched_back" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                return Ok(ScheduleOutcome::Back);
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------
// 定時投稿（全国の天気。cog.post_loop / post_due_national）
// ---------------------------------------------------------------------

/// 定時が来たサーバーへ全国の天気を投稿し、投稿数を返す。
pub async fn post_due_national(
    ctx: &serenity::Context,
    feature: &Mutex<WeatherFeature>,
    guild_settings: &GuildSettingsStore,
) -> usize {
    let now = now_epoch();
    guild_settings.ensure_loaded(now);
    let today = jst_date_string(now);
    let jst_secs = (now as i64 + 9 * 3600).rem_euclid(86_400);
    let (hour, minute) = ((jst_secs / 3600) as u32, ((jst_secs % 3600) / 60) as u32);
    let mut due: Vec<(i64, i64)> = Vec::new();
    for (guild_id_text, raw) in guild_settings.all_raw_sections(WEATHER_SECTION) {
        let Ok(guild_id) = guild_id_text.parse::<i64>() else {
            continue;
        };
        if let Some(channel_id) = weather_post_due(&raw, &today, hour, minute) {
            due.push((guild_id, channel_id));
        }
    }
    if due.is_empty() {
        return 0;
    }
    let entries = get_national(feature).await;
    if entries.is_empty() {
        // 気象庁側の障害時はその日に偽の投稿をせず、次分で再試行する。
        tracing::warn!("weather: 全国概況を取得できず定時投稿を見送ります");
        return 0;
    }
    let fetched_at = entries[0].1.fetched_at.clone();
    let month_day = weather::md(&today);
    let mut posted = 0usize;
    for (guild_id, channel_id) in &due {
        let channel = ChannelId::new(*channel_id as u64);
        match channel
            .send_message(
                ctx,
                CreateMessage::new()
                    .content(format!("🌤 全国の天気（{month_day}）"))
                    .embed(national_embed(&entries, &fetched_at)),
            )
            .await
        {
            Ok(_) => posted += 1,
            Err(error) => {
                tracing::error!(
                    "weather: 定時投稿に失敗 guild={guild_id} channel={channel_id}: {error}"
                );
            }
        }
        // 投稿できなかったサーバーも当日分は試行済みにする（Python 版と同じ）。
        guild_settings.update_raw_section(
            *guild_id,
            WEATHER_SECTION,
            &[("posted_date".to_string(), Some(Json::Str(today.clone())))],
            now_epoch(),
        );
    }
    posted
}

/// 定時投稿の毎分ループを起動する（Python 版 tasks.loop(minutes=1)）。
/// main.rs の setup から ctx / data.weather / data.guild_settings を渡す。
pub fn spawn_tasks(
    ctx: serenity::Context,
    feature: Arc<Mutex<WeatherFeature>>,
    guild_settings: Arc<GuildSettingsStore>,
) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            post_due_national(&ctx, &feature, &guild_settings).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::general::weather::{DayForecast, WeeklyDay};

    fn sample_day() -> DayForecast {
        DayForecast {
            date: "2026-11-10".to_string(),
            weather_code: "100".to_string(),
            weather_text: "晴れ　時々　くもり".to_string(),
            pop: Some(30),
            temp_min: Some(9),
            temp_max: Some(17),
        }
    }

    #[test]
    fn day_line_formats_text_temps_and_pop() {
        assert_eq!(
            day_line(&sample_day()),
            "晴れ 時々 くもり　17° / 9°　降水 30%"
        );
        let bare = DayForecast {
            weather_text: String::new(),
            pop: None,
            temp_min: None,
            temp_max: None,
            ..sample_day()
        };
        assert_eq!(day_line(&bare), "—");
    }

    #[test]
    fn weekly_line_and_short_stamp() {
        let day = WeeklyDay {
            date: "2026-11-13".to_string(),
            weather_code: "300".to_string(),
            pop: Some(40),
            temp_min: Some(7),
            temp_max: Some(14),
            reliability: "A".to_string(),
        };
        assert_eq!(weekly_line(&day), "11/13（金） 雨 40% 14° / 7° 信頼度A");
        assert_eq!(short_stamp("2026-11-10T11:00:00+09:00"), "11/10 11:00");
        assert_eq!(short_stamp("bad"), "bad");
    }

    #[test]
    fn panel_description_matches_python_branches() {
        assert_eq!(
            panel_description(None, Some("接続失敗"), false),
            "予報を取得できませんでした（接続失敗）。時間をおいて地域を選び直してください。"
        );
        assert!(panel_description(None, None, false).contains("地域を選ぶと"));
        assert!(panel_description(Some("通知"), None, true).starts_with("通知\n"));
    }

    #[test]
    fn schedule_state_parses_post_time() {
        let raw = Json::Obj(vec![
            ("post_enabled".to_string(), Json::Bool(true)),
            ("post_channel_id".to_string(), Json::Int(555)),
            ("post_time".to_string(), Json::Str("07:30".to_string())),
        ]);
        let state = ScheduleState::new(weather_settings(&raw));
        assert!(state.enabled);
        assert_eq!(state.channel_id, Some(555));
        // Python 版は分が (0,15,30,45) のいずれかならそのまま採用する
        assert_eq!((state.hour, state.minute), (7, 30));
        let description = schedule_description(&state);
        assert!(description.contains("ON"));
        assert!(description.contains("<#555>"));
        assert!(description.contains("07:30"));
    }

    #[test]
    fn feature_store_roundtrip() {
        let path =
            std::env::temp_dir().join(format!("agobot-weather-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let transport: Arc<dyn HttpTransport> = Arc::new(ReqwestTransport);
        let mut feature = WeatherFeature::load_from(path.clone(), transport.clone());
        assert_eq!(feature.last_area(42), None);
        feature.remember(42, "130000");
        feature.remember(42, "130000");
        let reloaded = WeatherFeature::load_from(path.clone(), transport);
        assert_eq!(reloaded.last_area(42).as_deref(), Some("130000"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn components_follow_admin_and_block() {
        let mut state = WeatherPanelState::new(1, false, Some("130000".to_string()));
        // 非管理者: ボタンは「閉じる」だけ
        let rows = weather_components(&state);
        assert_eq!(rows.len(), 3);
        state.is_admin = true;
        let rows = weather_components(&state);
        assert_eq!(rows.len(), 3);
    }
}
