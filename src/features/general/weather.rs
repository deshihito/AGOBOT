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
//! 既知の差分:
//! - 予報カードは render.py 相当の PNG（白基調）を添付し、Embed は
//!   画像参照のみにする。フォントが読めない環境ではテキスト Embed
//!   （フィールド形式）にフォールバックする。
//! - 予報の10分キャッシュはプロセス内メモリのみ（Python 版と同じ）。
//! - 発表時刻・取得時刻は Embed フッターに必ず明記し、取得失敗時は
//!   古い予報を最新と偽らない（Python 版と同じ方針）。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, CreateActionRow, CreateAttachment, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, EditMessage, Message,
};

use super::econ::{
    disable_components, iso_from_epoch, jst_date_string, now_epoch, wait_owner_action,
};
use crate::features::game::board::load_board_font;
use crate::features::game::lobby::respond_ephemeral;
use crate::features::support::GuildSettingsStore;
use crate::features::{Context, Data, Error};
use crate::logic::general::weather::{
    self, AreaForecast, DayForecast, BLOCKS, FORECAST_URL, MAJOR_CITIES, USER_AGENT,
};
use crate::logic::support::common::Json;
use crate::logic::support::guild_settings::{weather_post_due, weather_settings, WEATHER_SECTION};
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};
use crate::shared::image::{
    board_white, draw_filled_ellipse_box, draw_filled_rect_box, draw_line, draw_rounded_rect,
    draw_text, draw_text_right, new_canvas, rgba, to_png_bytes, TextFont,
};
use crate::shared::json_store::{DirtyFlush, JsonStore};
use crate::shared::leaderboard::card_rect;
use image::RgbaImage;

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
// 画像描画（render.py の render_forecast_png / render_national_png）
// ---------------------------------------------------------------------

/// 予報カードのファイル名（cog.py CARD_FILENAME）。
pub const CARD_FILENAME: &str = "weather.png";
/// 全国カードのファイル名（cog.py NATIONAL_FILENAME）。
pub const NATIONAL_FILENAME: &str = "weather_national.png";

const ACCENT: (u8, u8, u8) = (88, 101, 242);
const TEMP_MAX: (u8, u8, u8) = (211, 47, 47);
const TEMP_MIN: (u8, u8, u8) = (41, 101, 185);
const SUN: (u8, u8, u8) = (245, 166, 35);
const CLOUD: (u8, u8, u8) = (144, 158, 178);
const RAIN: (u8, u8, u8) = (41, 128, 225);
const SNOW: (u8, u8, u8) = (110, 175, 225);
const CARD_W: i32 = 1000;
const HEADER_H: i32 = 128;

/// 中央寄せでテキストを描く（y は上端）。
fn draw_centered(
    img: &mut RgbaImage,
    cx: i32,
    y: i32,
    text: &str,
    font: &TextFont,
    size: f32,
    color: (u8, u8, u8),
) {
    let width = font.text_width(text, size);
    draw_text(
        img,
        (cx as f32 - width / 2.0).round() as i32,
        y,
        text,
        font,
        size,
        rgba(color),
    );
}

/// render.py の _wrap: 幅に合わせて折り返す（空白位置を優先し、
/// 収まらない分は末尾を … にする）。
fn wrap_weather_text(
    font: &TextFont,
    text: &str,
    size: f32,
    max_w: f32,
    max_lines: usize,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut rest: Vec<char> = text.chars().collect();
    while !rest.is_empty() && lines.len() < max_lines {
        let rest_text: String = rest.iter().collect();
        if font.text_width(&rest_text, size) <= max_w {
            lines.push(rest_text);
            rest.clear();
            break;
        }
        let mut cut = rest.len();
        while cut > 1 {
            let candidate: String = rest[..cut].iter().collect();
            if font.text_width(&candidate, size) <= max_w {
                break;
            }
            cut -= 1;
        }
        // 空白位置で優先的に切る（rest[..=cut] の範囲で最後の空白）。
        let space = rest[..=(cut.min(rest.len() - 1))]
            .iter()
            .rposition(|&c| c == ' ');
        if let Some(space) = space.filter(|&s| s >= cut / 2) {
            lines.push(rest[..space].iter().collect());
            rest = rest[space + 1..].to_vec();
        } else {
            lines.push(rest[..cut].iter().collect());
            rest = rest[cut..].to_vec();
        }
    }
    if !rest.is_empty() {
        if let Some(last) = lines.last_mut() {
            let trimmed = last.trim_end().to_string();
            *last = format!("{trimmed}…");
        } else {
            lines.push("…".to_string());
        }
    }
    lines
}

/// 太陽（render.py の _draw_sun）。
fn draw_sun(img: &mut RgbaImage, cx: i32, cy: i32, r: i32) {
    for angle in (0..360).step_by(45) {
        let rad = (angle as f64).to_radians();
        let x1 = cx + ((r + 4) as f64 * rad.cos()) as i32;
        let y1 = cy + ((r + 4) as f64 * rad.sin()) as i32;
        let x2 = cx + ((r + 13) as f64 * rad.cos()) as i32;
        let y2 = cy + ((r + 13) as f64 * rad.sin()) as i32;
        draw_line(img, x1, y1, x2, y2, rgba(SUN), (r / 5).max(3) as u32);
    }
    draw_filled_ellipse_box(img, cx - r, cy - r, cx + r, cy + r, rgba(SUN));
}

/// 雲（render.py の _draw_cloud）。
fn draw_cloud(img: &mut RgbaImage, cx: i32, cy: i32, half_w: i32, half_h: i32) {
    let top = cy - (half_h as f64 * 0.4) as i32;
    draw_rounded_rect(
        img,
        cx - half_w,
        top,
        (2 * half_w + 1).max(0) as u32,
        (cy + half_h - top + 1).max(0) as u32,
        half_h.max(0) as u32,
        Some(rgba(CLOUD)),
        None,
    );
    draw_filled_ellipse_box(
        img,
        cx - (half_w as f64 * 0.62) as i32,
        cy - half_h,
        cx + (half_w as f64 * 0.1) as i32,
        cy + (half_h as f64 * 0.45) as i32,
        rgba(CLOUD),
    );
    draw_filled_ellipse_box(
        img,
        cx - (half_w as f64 * 0.12) as i32,
        cy - (half_h as f64 * 0.78) as i32,
        cx + (half_w as f64 * 0.62) as i32,
        cy + (half_h as f64 * 0.45) as i32,
        rgba(CLOUD),
    );
}

/// 天気アイコン（render.py の draw_weather_icon）。
pub fn draw_weather_icon(
    img: &mut RgbaImage,
    font: &TextFont,
    kind: &str,
    cx: i32,
    cy: i32,
    size: i32,
) {
    let r = size / 2;
    match kind {
        "sunny" => draw_sun(img, cx, cy, (r as f64 * 0.52) as i32),
        "cloudy" => draw_cloud(
            img,
            cx,
            cy + (r as f64 * 0.08) as i32,
            (r as f64 * 0.95) as i32,
            (r as f64 * 0.52) as i32,
        ),
        "rain" => {
            draw_cloud(
                img,
                cx,
                cy - (r as f64 * 0.28) as i32,
                (r as f64 * 0.9) as i32,
                (r as f64 * 0.46) as i32,
            );
            let drop = (size / 16).max(3);
            for dx in [-0.42f64, 0.0, 0.42] {
                let x = cx + (r as f64 * dx) as i32;
                for dy in [0.28f64, 0.62] {
                    let y = cy + (r as f64 * dy) as i32;
                    draw_line(
                        img,
                        x - drop,
                        y + drop,
                        x + drop,
                        y - drop,
                        rgba(RAIN),
                        (size / 18).max(2) as u32,
                    );
                }
            }
        }
        "snow" => {
            draw_cloud(
                img,
                cx,
                cy - (r as f64 * 0.28) as i32,
                (r as f64 * 0.9) as i32,
                (r as f64 * 0.46) as i32,
            );
            let flake = (size / 15).max(3);
            for dx in [-0.42f64, 0.0, 0.42] {
                let x = cx + (r as f64 * dx) as i32;
                let y = cy + (r as f64 * 0.48) as i32;
                let width = (size / 20).max(2) as u32;
                draw_line(img, x - flake, y, x + flake, y, rgba(SNOW), width);
                draw_line(img, x, y - flake, x, y + flake, rgba(SNOW), width);
            }
        }
        _ => {
            let size_f = (size / 2).max(16) as f32;
            draw_centered(img, cx, cy - size / 4, "?", font, size_f, board_white::MUTE);
        }
    }
}

/// カードのヘッダー（render.py の _header）。戻り値は本文の開始 y。
fn draw_header(img: &mut RgbaImage, font: &TextFont, title: &str, subtitle: &str) -> i32 {
    draw_filled_rect_box(img, 0, 0, CARD_W - 1, 5, rgba(ACCENT));
    draw_text(img, 28, 26, title, font, 44.0, rgba(board_white::INK));
    draw_text(img, 30, 84, subtitle, font, 22.0, rgba(board_white::MUTE));
    HEADER_H
}

/// 気温の表示部品（最高→区切り→最低。render.py の _temp_text 相当で、
/// 区切り文字列は呼び出し側が選ぶ）。
fn temp_parts(
    temp_max: Option<i64>,
    temp_min: Option<i64>,
    sep: &str,
) -> Vec<(String, (u8, u8, u8))> {
    let mut parts = Vec::new();
    if let Some(max) = temp_max {
        parts.push((format!("{max}°"), TEMP_MAX));
    }
    if temp_max.is_some() && temp_min.is_some() {
        parts.push((sep.to_string(), board_white::MUTE));
    }
    if let Some(min) = temp_min {
        parts.push((format!("{min}°"), TEMP_MIN));
    }
    parts
}

/// 気温部品列を (x, y) から描き、終端カーソルを返す。
fn draw_temp_parts(
    img: &mut RgbaImage,
    font: &TextFont,
    x: f32,
    y: i32,
    parts: &[(String, (u8, u8, u8))],
    size: f32,
) -> f32 {
    let mut cursor = x;
    for (text, color) in parts {
        draw_text(
            img,
            cursor.round() as i32,
            y,
            text,
            font,
            size,
            rgba(*color),
        );
        cursor += font.text_width(text, size);
    }
    cursor
}

/// 地域予報カード（render.py の _draw_forecast）。
pub fn render_forecast_png(font: &TextFont, forecast: &AreaForecast) -> Vec<u8> {
    let days: Vec<&DayForecast> = forecast.days.iter().take(3).collect();
    let weekly: Vec<&weather::WeeklyDay> = forecast.weekly.iter().take(7).collect();
    let height = HEADER_H + 330 + if weekly.is_empty() { 0 } else { 238 } + 52;
    let mut img = new_canvas(CARD_W as u32, height as u32, board_white::BG);

    let office_label = weather::office_name(Some(&forecast.office_code)).unwrap_or("");
    let mut subtitle_parts: Vec<String> = Vec::new();
    if !office_label.is_empty() {
        subtitle_parts.push(office_label.to_string());
    }
    if !forecast.publishing_office.is_empty() {
        subtitle_parts.push(forecast.publishing_office.clone());
    }
    if let Some(report) = &forecast.report_datetime {
        subtitle_parts.push(format!("{}発表", short_stamp(report)));
    }
    subtitle_parts.push(format!("取得 {}", short_stamp(&forecast.fetched_at)));
    let mut y = draw_header(
        &mut img,
        font,
        &format!("{}の天気", forecast.area_name),
        &subtitle_parts.join("・"),
    );

    let day_labels = ["今日", "明日", "明後日"];
    let (card_w, gap, x0) = (304i32, 16i32, 24i32);
    for (index, day) in days.iter().enumerate() {
        let x = x0 + index as i32 * (card_w + gap);
        card_rect(
            &mut img,
            x,
            y,
            x + card_w,
            y + 314,
            board_white::CARD,
            14,
            Some(board_white::CARD_BORDER),
        );
        let label = day_labels.get(index).copied().unwrap_or("");
        draw_text(
            &mut img,
            x + 20,
            y + 14,
            &format!(
                "{} {}（{}）",
                label,
                weather::md(&day.date),
                weather::weekday(&day.date)
            ),
            font,
            26.0,
            rgba(board_white::INK),
        );
        draw_weather_icon(
            &mut img,
            font,
            weather::weather_kind(Some(&day.weather_code)),
            x + card_w / 2,
            y + 118,
            104,
        );
        let lines = wrap_weather_text(
            font,
            &weather::clean_weather_text(Some(&day.weather_text)),
            25.0,
            (card_w - 32) as f32,
            2,
        );
        for (line_index, line) in lines.iter().enumerate() {
            draw_centered(
                &mut img,
                x + card_w / 2,
                y + 178 + line_index as i32 * 32,
                line,
                font,
                25.0,
                board_white::INK,
            );
        }
        draw_temp_parts(
            &mut img,
            font,
            (x + 20) as f32,
            y + 248,
            &temp_parts(day.temp_max, day.temp_min, " / "),
            34.0,
        );
        let pop_text = match day.pop {
            Some(pop) => format!("降水 {pop}%"),
            None => "降水 —".to_string(),
        };
        draw_text_right(
            &mut img,
            x + card_w - 20,
            y + 256,
            &pop_text,
            font,
            23.0,
            rgba(board_white::MUTE),
        );
    }
    y += 330;

    if !weekly.is_empty() {
        draw_text(
            &mut img,
            28,
            y + 4,
            "週間予報",
            font,
            26.0,
            rgba(board_white::INK),
        );
        y += 44;
        let col_w = (CARD_W - 48) / 7;
        for (index, day) in weekly.iter().enumerate() {
            let x = 24 + index as i32 * col_w;
            card_rect(
                &mut img,
                x + 3,
                y,
                x + col_w - 3,
                y + 178,
                board_white::CARD,
                14,
                Some(board_white::CARD_BORDER),
            );
            let cx = x + col_w / 2;
            draw_centered(
                &mut img,
                cx,
                y + 10,
                &format!(
                    "{}（{}）",
                    weather::md(&day.date),
                    weather::weekday(&day.date)
                ),
                font,
                22.0,
                board_white::INK,
            );
            draw_weather_icon(
                &mut img,
                font,
                weather::weather_kind(Some(&day.weather_code)),
                cx,
                y + 66,
                52,
            );
            let parts = temp_parts(day.temp_max, day.temp_min, "/");
            let total: f32 = parts
                .iter()
                .map(|(text, _)| font.text_width(text, 21.0))
                .sum();
            draw_temp_parts(
                &mut img,
                font,
                cx as f32 - total / 2.0,
                y + 102,
                &parts,
                21.0,
            );
            let pop_text = match day.pop {
                Some(pop) => format!("{pop}%"),
                None => "—".to_string(),
            };
            draw_centered(
                &mut img,
                cx,
                y + 134,
                &pop_text,
                font,
                21.0,
                board_white::MUTE,
            );
        }
        y += 194;
    }
    let _ = y;

    draw_text(
        &mut img,
        28,
        height - 38,
        "出典: 気象庁（日本国内の予報です）",
        font,
        19.0,
        rgba(board_white::MUTE),
    );
    to_png_bytes(&img)
}

/// 全国概況カード（render.py の _draw_national）。
pub fn render_national_png(
    font: &TextFont,
    entries: &[(String, AreaForecast)],
    fetched_at: &str,
) -> Vec<u8> {
    let rows = entries.len().max(1) as i32;
    let height = HEADER_H + rows * 58 + 52;
    let mut img = new_canvas(CARD_W as u32, height as u32, board_white::BG);
    let subtitle = format!("主要地点の今日・明日 / 取得 {}", short_stamp(fetched_at));
    let y = draw_header(&mut img, font, "全国の天気", &subtitle);
    let col_w = CARD_W - 48;
    for (index, (label, forecast)) in entries.iter().enumerate() {
        let x = 24;
        let cy = y + index as i32 * 58;
        card_rect(
            &mut img,
            x + 3,
            cy,
            x + col_w - 3,
            cy + 50,
            board_white::CARD,
            14,
            Some(board_white::CARD_BORDER),
        );
        draw_text(
            &mut img,
            x + 16,
            cy + 12,
            label,
            font,
            25.0,
            rgba(board_white::INK),
        );
        for (day_index, day) in forecast.days.iter().take(2).enumerate() {
            let mut cursor = (x + 130 + day_index as i32 * 400) as f32;
            let tag = if day_index == 0 { "今日" } else { "明日" };
            draw_text(
                &mut img,
                cursor.round() as i32,
                cy + 15,
                tag,
                font,
                20.0,
                rgba(board_white::MUTE),
            );
            cursor += font.text_width(tag, 20.0) + 4.0;
            draw_weather_icon(
                &mut img,
                font,
                weather::weather_kind(Some(&day.weather_code)),
                cursor.round() as i32 + 17,
                cy + 25,
                34,
            );
            cursor += 42.0;
            cursor = draw_temp_parts(
                &mut img,
                font,
                cursor,
                cy + 13,
                &temp_parts(day.temp_max, day.temp_min, "/"),
                23.0,
            );
            cursor += 6.0;
            if let Some(pop) = day.pop {
                let pop_text = format!("{pop}%");
                draw_text(
                    &mut img,
                    cursor.round() as i32,
                    cy + 15,
                    &pop_text,
                    font,
                    20.0,
                    rgba(board_white::MUTE),
                );
                cursor += font.text_width(&pop_text, 20.0);
            }
            cursor += 18.0;
            let _ = cursor;
        }
    }
    draw_text(
        &mut img,
        28,
        height - 38,
        "出典: 気象庁（日本国内の予報です）",
        font,
        19.0,
        rgba(board_white::MUTE),
    );
    to_png_bytes(&img)
}

/// フォントを読み、地域予報カードを描く。フォントが無ければ None
/// （呼び出し側はテキスト Embed にフォールバックする）。
pub fn forecast_png(forecast: &AreaForecast) -> Option<Vec<u8>> {
    let font = load_board_font()?;
    Some(render_forecast_png(&font, forecast))
}

/// フォントを読み、全国概況カードを描く。フォントが無ければ None。
pub fn national_png(entries: &[(String, AreaForecast)], fetched_at: &str) -> Option<Vec<u8>> {
    let font = load_board_font()?;
    Some(render_national_png(&font, entries, fetched_at))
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

/// 予報パネルの Embed。`with_image` のときは Python 版どおり本文を
/// 簡素化し、画像参照だけを持たせる（詳細は添付 PNG 内）。
/// そうでないときはテキスト代替（フィールド形式）。
pub fn forecast_embed(state: &WeatherPanelState, with_image: bool) -> CreateEmbed {
    if with_image && state.forecast.is_some() {
        let mut lines: Vec<String> = Vec::new();
        if let Some(notice) = &state.notice {
            lines.push(notice.clone());
        }
        lines.push("出典: 気象庁 / 取得時刻はカード内に表示しています。".to_string());
        return CreateEmbed::new()
            .title("天気")
            .description(lines.join("\n"))
            .color(CARD_COLOR)
            .image(format!("attachment://{CARD_FILENAME}"));
    }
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

/// 全国の天気の Embed。`with_image` のときは画像参照のみ、
/// そうでないときはテキスト代替（フィールド形式）。
pub fn national_embed(
    entries: &[(String, AreaForecast)],
    fetched_at: &str,
    with_image: bool,
) -> CreateEmbed {
    if with_image {
        return CreateEmbed::new()
            .title("全国の天気")
            .color(CARD_COLOR)
            .image(format!("attachment://{NATIONAL_FILENAME}"));
    }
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

/// パネル表示用の (Embed, 添付 PNG) を組み立てる。PNG が描ければ
/// Embed は画像参照版になる。
fn panel_embed_and_file(state: &WeatherPanelState) -> (CreateEmbed, Option<CreateAttachment>) {
    let png = state.forecast.as_ref().and_then(forecast_png);
    let embed = forecast_embed(state, png.is_some());
    let file = png.map(|bytes| CreateAttachment::bytes(bytes, CARD_FILENAME.to_string()));
    (embed, file)
}

/// EditMessage に Embed・コンポーネント・添付 PNG を載せる。
fn panel_edit(state: &WeatherPanelState) -> EditMessage {
    let (embed, file) = panel_embed_and_file(state);
    let edit = EditMessage::new()
        .embed(embed)
        .components(weather_components(state))
        .remove_all_attachments();
    match file {
        Some(file) => edit.new_attachment(file),
        None => edit,
    }
}

async fn update_panel(
    http: &serenity::Context,
    interaction: &serenity::ComponentInteraction,
    state: &WeatherPanelState,
) -> Result<(), Error> {
    let (embed, file) = panel_embed_and_file(state);
    let mut message = CreateInteractionResponseMessage::new()
        .embed(embed)
        .components(weather_components(state));
    if let Some(file) = file {
        message = message.add_file(file);
    }
    interaction
        .create_response(http, CreateInteractionResponse::UpdateMessage(message))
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
    let (embed, file) = panel_embed_and_file(&state);
    let mut builder = CreateMessage::new()
        .embed(embed)
        .components(weather_components(&state));
    if let Some(file) = file {
        builder = builder.add_file(file);
    }
    let message = interaction.channel_id.send_message(http, builder).await?;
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
                    .edit_message(http, message.id, panel_edit(&state))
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
                            .edit_message(http, message.id, panel_edit(&state))
                            .await;
                    }
                    ScheduleOutcome::Timeout => return Ok(()),
                }
            }
            "weather:close" => {
                let (embed, file) = panel_embed_and_file(&state);
                let mut message = CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .components(Vec::new());
                if let Some(file) = file {
                    message = message.add_file(file);
                }
                interaction
                    .create_response(http, CreateInteractionResponse::UpdateMessage(message))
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
    let national_png_bytes = national_png(&entries, &fetched_at);
    for (guild_id, channel_id) in &due {
        let channel = ChannelId::new(*channel_id as u64);
        let mut builder = CreateMessage::new()
            .content(format!("🌤 全国の天気（{month_day}）"))
            .embed(national_embed(
                &entries,
                &fetched_at,
                national_png_bytes.is_some(),
            ));
        if let Some(bytes) = &national_png_bytes {
            builder = builder.add_file(CreateAttachment::bytes(
                bytes.clone(),
                NATIONAL_FILENAME.to_string(),
            ));
        }
        match channel.send_message(ctx, builder).await {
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
    fn forecast_and_national_png_render() {
        let Some(font) = crate::features::game::board::load_board_font() else {
            return; // フォント無し環境では skip
        };
        let forecast = AreaForecast {
            office_code: "130000".to_string(),
            area_name: "東京地方".to_string(),
            point_name: "東京".to_string(),
            publishing_office: "気象庁".to_string(),
            report_datetime: Some("2026-11-10T11:00:00+09:00".to_string()),
            fetched_at: "2026-11-10T12:00:00+09:00".to_string(),
            days: vec![sample_day()],
            weekly: vec![WeeklyDay {
                date: "2026-11-13".to_string(),
                weather_code: "300".to_string(),
                pop: Some(40),
                temp_min: Some(7),
                temp_max: Some(14),
                reliability: "A".to_string(),
            }],
        };
        let png = render_forecast_png(&font, &forecast);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&png).unwrap();
        // 128 + 330 + 238（週間あり） + 52。
        assert_eq!((img.width(), img.height()), (1000, 748));

        let entries = vec![("東京".to_string(), forecast)];
        let png = render_national_png(&font, &entries, "2026-11-10T12:00:00+09:00");
        let img = image::load_from_memory(&png).unwrap();
        // 128 + 1行*58 + 52。
        assert_eq!((img.width(), img.height()), (1000, 238));
    }

    #[test]
    fn wrap_weather_text_prefers_spaces() {
        let Some(font) = crate::features::game::board::load_board_font() else {
            return;
        };
        let lines = wrap_weather_text(&font, "晴れ 時々 くもり 所により 雨", 25.0, 120.0, 2);
        assert!(!lines.is_empty() && lines.len() <= 2);
        assert!(lines.iter().all(|line| !line.starts_with(' ')));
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
