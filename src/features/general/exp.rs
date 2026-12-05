//! EXP 配線（原本: src/core/general/exp/exp.py / levelup.py / exp_ui.py /
//! exp_board.py、入口は src/core/general/entry.py の on_message /
//! on_voice_state_update / exp_vc_tick）。
//!
//! 保存は data/exp.json（環境変数 EXP_DATA_PATH で変更可）に Python 版と
//! 同形式 {gid: {uid: {chat_exp, vc_exp, last_chat_grant, vc_accum_sec,
//! vc_last_tick}}} で持つ。ランキングボード・ステータスカード・
//! レベルアップカードの画像も移植済み（フォントが読めない環境では
//! ランキング/ステータスは従来のテキスト Embed にフォールバックする）。
//! 活動ボードは未移植（TODO）。
//!
//! Python 版との差分:
//! - 旧パスずれファイル（core/data/exp.json）の最大値マージ引き継ぎは未対応。
//! - 通知先チャンネルの投稿可否は Python 版の権限チェックの代わりに
//!   「設定チャンネルへ送信を試み、失敗したら EXP が入った場所へ送る」
//!   ことで近似する。
//! - レベルアップカード: 2倍解像度のスーパーサンプリング（SS=2）は
//!   行わず 1 倍で描く。見出しフォントはディスプレイフォント候補が
//!   無いためボード用フォントで代替する。
//! - ステータスカードの枠線は Python 版 width=3 に対し基盤の角丸矩形の
//!   1px 枠で近似する。

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use serenity::{
    ButtonStyle, ChannelId, CreateActionRow, CreateAttachment, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, GuildId, Message,
    RoleId, UserId, VoiceState,
};

use super::econ::{disable_components, followup_text_ephemeral, now_epoch, wait_owner_action};
use crate::features::game::board::load_board_font;
use crate::features::support::GuildSettingsStore;
use crate::features::{Context, Data, Error};
use crate::logic::general::exp::{
    general_level, level_from_exp, UserExp, CHAT_EXP_BASE, CHAT_EXP_RATIO, VC_EXP_BASE,
    VC_EXP_RATIO,
};
use crate::logic::general::wallet::fmt_thousands;
use crate::logic::support::common::Json;
use crate::logic::support::levelup::get_levelup_settings;
use crate::logic::support::server_assist::leveling;
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};
use crate::shared::image::{
    board_white, decode_image, draw_ellipse_outline_box, draw_filled_ellipse_box,
    draw_filled_polygon, draw_filled_rect_box, draw_line, draw_rounded_rect, draw_text,
    draw_text_right, fit_text, fmt_int, new_canvas, paste, rgba, to_png_bytes, TextFont,
};
use crate::shared::json_store::{DirtyFlush, JsonStore};
use crate::shared::leaderboard::{
    board_safe_name, circle_avatar, draw_bar, render_leaderboard_png, BoardRow,
};

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
pub const PAGE_SIZE: usize = 10;
const LEVELUP_SECTION: &str = "levelup_notify";

/// 添付ファイル名（Python 版 exp_ui.BOARD_FILENAME / CARD_FILENAME、
/// levelup.py の "levelup.png"）。
pub const BOARD_FILENAME: &str = "exp_board.png";
pub const CARD_FILENAME: &str = "exp_card.png";
const LEVELUP_FILENAME: &str = "levelup.png";

/// 軸別アクセント（Python 版 exp_board.AXIS_ACCENTS）。
const ACCENT_GENERAL: (u8, u8, u8) = (169, 112, 220);
const ACCENT_CHAT: (u8, u8, u8) = (88, 150, 255);
const ACCENT_VC: (u8, u8, u8) = (72, 199, 142);

fn axis_accent(axis: &str) -> (u8, u8, u8) {
    match axis {
        "chat" => ACCENT_CHAT,
        "vc" => ACCENT_VC,
        _ => ACCENT_GENERAL,
    }
}

/// ボード/カード描画用フォント（盤面ゲームと共通の候補順）。
/// None のときは呼び出し側がテキスト表示にフォールバックする。
fn load_exp_font() -> Option<TextFont> {
    load_board_font()
}

/// アバター画像の取得（leaderboard_image.fetch_avatar_bytes 相当）。
/// shared::leaderboard::fetch_avatar_bytes は serenity のキャッシュ参照
/// （UserRef、NotSend）を await 跨ぎで保持してしまい poise コマンドの
/// Send フューチャから呼べないため、ここでは URL 文字列だけを
/// キャッシュから取り出し（ガードは文の終わりで落ちる）、残りは
/// HTTP 取得で賄う同等実装を持つ。取得は先頭25件まで、失敗は None。
pub(crate) async fn fetch_exp_avatars(
    http: &serenity::Context,
    user_ids: &[u64],
) -> HashMap<u64, Option<Vec<u8>>> {
    let mut result = HashMap::new();
    let transport = ReqwestTransport;
    for &user_id in user_ids.iter().take(25) {
        let id = UserId::new(user_id);
        // キャッシュ参照はこの文の中だけで使い、URL 文字列化して落とす。
        let cached_url = http.cache.user(id).map(|user| user.face());
        let url = match cached_url {
            Some(url) => Some(url),
            None => id.to_user(http).await.ok().map(|user| user.face()),
        };
        let mut data = None;
        if let Some(url) = url {
            let request = HttpRequest::get(url).timeout(Duration::from_secs(10));
            if let Ok(response) = transport.request(request).await {
                if response.status == 200 && !response.body.is_empty() {
                    data = Some(response.body);
                }
            }
        }
        result.insert(user_id, data);
    }
    result
}

/// EXP の保存ストア。
pub struct ExpFeature {
    file: JsonStore,
    pub data: BTreeMap<String, BTreeMap<String, UserExp>>,
}

fn json_i64(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(v)) => *v,
        Some(Json::Num(v)) => *v as i64,
        Some(Json::Bool(b)) => *b as i64,
        _ => 0,
    }
}

fn json_f64(value: Option<&Json>) -> f64 {
    match value {
        Some(Json::Int(v)) => *v as f64,
        Some(Json::Num(v)) => *v,
        _ => 0.0,
    }
}

impl ExpFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("EXP_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/exp.json"));
        Self::load_from(path)
    }

    pub fn load_from(path: PathBuf) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut data: BTreeMap<String, BTreeMap<String, UserExp>> = BTreeMap::new();
        if let Json::Obj(root) = file.state() {
            for (gid, users) in root {
                let Json::Obj(users) = users else { continue };
                let mut guild_map = BTreeMap::new();
                for (uid, entry) in users {
                    let get = |key: &str| entry.get(key);
                    guild_map.insert(
                        uid.clone(),
                        UserExp::from_raw(
                            json_i64(get("chat_exp")),
                            json_i64(get("vc_exp")),
                            json_f64(get("last_chat_grant")),
                            json_f64(get("vc_accum_sec")),
                            json_f64(get("vc_last_tick")),
                        ),
                    );
                }
                data.insert(gid.clone(), guild_map);
            }
        }
        Self { file, data }
    }

    pub fn sync(&mut self) {
        let guilds: Vec<(String, Json)> = self
            .data
            .iter()
            .map(|(gid, users)| {
                let users: Vec<(String, Json)> = users
                    .iter()
                    .map(|(uid, exp)| {
                        (
                            uid.clone(),
                            Json::Obj(vec![
                                ("chat_exp".to_string(), Json::Int(exp.chat_exp)),
                                ("vc_exp".to_string(), Json::Int(exp.vc_exp)),
                                (
                                    "last_chat_grant".to_string(),
                                    Json::Num(exp.last_chat_grant),
                                ),
                                ("vc_accum_sec".to_string(), Json::Num(exp.vc_accum_sec)),
                                ("vc_last_tick".to_string(), Json::Num(exp.vc_last_tick)),
                            ]),
                        )
                    })
                    .collect();
                (gid.clone(), Json::Obj(users))
            })
            .collect();
        self.file.update(|slot| *slot = Json::Obj(guilds));
        self.file.flush();
    }

    pub fn ensure(&mut self, guild_id: u64, user_id: u64) -> &mut UserExp {
        self.data
            .entry(guild_id.to_string())
            .or_default()
            .entry(user_id.to_string())
            .or_default()
    }

    pub fn get(&self, guild_id: u64, user_id: u64) -> UserExp {
        self.data
            .get(&guild_id.to_string())
            .and_then(|users| users.get(&user_id.to_string()))
            .copied()
            .unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// 画像描画（ステータスカード／レベルアップカード）
// ---------------------------------------------------------------------------

/// 次の general レベルまでの (進捗 0..1, チャットの残りEXP, VCの残りEXP)
/// （Python 版 levelup.levelup_xp_info。進捗は general 軸と同じ
/// 「chat/vc 両軸のレベル内進捗の平均」）。
pub fn levelup_xp_info(chat_exp: i64, vc_exp: i64) -> (f64, i64, i64) {
    let (_, ccur, cneed) = level_from_exp(chat_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO);
    let (_, vcur, vneed) = level_from_exp(vc_exp, VC_EXP_BASE, VC_EXP_RATIO);
    let mut frac = 0.0;
    if cneed > 0 {
        frac += ccur as f64 / cneed as f64;
    }
    if vneed > 0 {
        frac += vcur as f64 / vneed as f64;
    }
    (
        (frac / 2.0).min(1.0),
        (cneed - ccur).max(0),
        (vneed - vcur).max(0),
    )
}

/// 個人ランクカード（Python 版 exp_board.render_card_png、1000×400・白基調）。
/// 順位が None のときは「圏外」と出す。
#[allow(clippy::too_many_arguments)]
pub fn render_card_png(
    font: &TextFont,
    user_id: u64,
    name: &str,
    avatar_bytes: Option<&[u8]>,
    chat_exp: i64,
    vc_exp: i64,
    server_rank: Option<usize>,
    global_rank: Option<usize>,
) -> Vec<u8> {
    let (w, h) = (1000i32, 400i32);
    let mut img = new_canvas(w as u32, h as u32, board_white::BG);
    // 白カード＋general アクセント枠（Python 版は width=3、基盤は 1px 枠で近似）。
    draw_rounded_rect(
        &mut img,
        10,
        10,
        (w - 20) as u32,
        (h - 20) as u32,
        24,
        Some(rgba((255, 255, 255))),
        Some(rgba(ACCENT_GENERAL)),
    );
    let avatar = circle_avatar(font, Some(user_id), name, avatar_bytes, 220);
    paste(&mut img, &avatar, 44, (h - 220) / 2);

    let x = 300;
    let shown = fit_text(
        font,
        if name.is_empty() {
            "ユーザー"
        } else {
            name
        },
        44.0,
        640.0,
    );
    draw_text(&mut img, x, 36, &shown, font, 44.0, rgba(board_white::INK));
    let gl = general_level(chat_exp, vc_exp);
    draw_text(
        &mut img,
        x,
        92,
        &format!("general Lv.{gl}"),
        font,
        64.0,
        rgba(ACCENT_GENERAL),
    );
    draw_text(
        &mut img,
        x,
        172,
        &format!("総EXP {}", fmt_int(chat_exp + vc_exp)),
        font,
        28.0,
        rgba(board_white::MUTE),
    );

    let (cl, ccur, cneed) = level_from_exp(chat_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO);
    let (vl, vcur, vneed) = level_from_exp(vc_exp, VC_EXP_BASE, VC_EXP_RATIO);
    let rows = [
        ("チャット", cl, ccur, cneed, ACCENT_CHAT),
        ("VC", vl, vcur, vneed, ACCENT_VC),
    ];
    let mut y = 224;
    for (label, level, cur, need, color) in rows {
        draw_text(
            &mut img,
            x,
            y,
            &format!("{label} Lv.{level}"),
            font,
            28.0,
            rgba(board_white::INK),
        );
        let frac = if need > 0 {
            cur as f64 / need as f64
        } else {
            1.0
        };
        draw_bar(&mut img, x + 250, y + 8, 240, 14, frac, color);
        draw_text_right(
            &mut img,
            w - 36,
            y + 2,
            &format!("{}/{}", fmt_int(cur), fmt_int(need)),
            font,
            24.0,
            rgba(board_white::MUTE),
        );
        y += 48;
    }

    let server = match server_rank {
        Some(rank) => format!("サーバー内 {rank}位"),
        None => "サーバー内 圏外".to_string(),
    };
    let global = match global_rank {
        Some(rank) => format!("全体 {rank}位"),
        None => "全体 圏外".to_string(),
    };
    draw_text(
        &mut img,
        x,
        y + 6,
        &format!("{server}　／　{global}"),
        font,
        30.0,
        rgba((184, 134, 11)),
    );
    to_png_bytes(&img)
}

/// レベルアップカードのテーマ（Python 版 levelup_card.THEMES）。
#[derive(Debug, Clone, Copy)]
pub struct LevelupPalette {
    pub bg: (u8, u8, u8),
    pub ink: (u8, u8, u8),
    pub mute: (u8, u8, u8),
    pub line: (u8, u8, u8),
    pub accent: (u8, u8, u8),
    pub ring: (u8, u8, u8),
}

/// テーマキーの並び（Python 版 levelup_card.THEMES の定義順）。
pub const LEVELUP_THEME_KEYS: [&str; 6] =
    ["default", "ocean", "sakura", "forest", "sunset", "midnight"];

/// テーマの表示名（Python 版 levelup_card.theme_label）。
pub fn levelup_theme_label(theme: &str) -> &'static str {
    match theme {
        "ocean" => "オーシャン",
        "sakura" => "サクラ",
        "forest" => "フォレスト",
        "sunset" => "サンセット",
        "midnight" => "ミッドナイト",
        _ => "デフォルト",
    }
}

/// 次のテーマ（Python 版 levelup_card.next_theme: 未知の現在値は
/// 2番目のテーマから始める）。
pub fn next_levelup_theme(current: &str) -> &'static str {
    match LEVELUP_THEME_KEYS.iter().position(|key| *key == current) {
        Some(index) => LEVELUP_THEME_KEYS[(index + 1) % LEVELUP_THEME_KEYS.len()],
        None => LEVELUP_THEME_KEYS[1],
    }
}

/// 保存済み値からテーマキーを取り出す純関数（levelup_card.get_theme の
/// 検証部分: dict で theme が既知キーのときだけ採用、それ以外は default）。
pub fn levelup_theme_from_value(value: Option<&Json>) -> String {
    if let Some(Json::Obj(fields)) = value {
        if let Some(Json::Str(theme)) = fields
            .iter()
            .find(|(key, _)| key == "theme")
            .map(|(_, value)| value)
        {
            if LEVELUP_THEME_KEYS.contains(&theme.as_str()) {
                return theme.clone();
            }
        }
    }
    "default".to_string()
}

/// ユーザーのレベルアップカードテーマを KV（levelup_card_prefs）から
/// 読む（Python 版 levelup_card.get_theme: load_local ベース）。
pub fn levelup_user_theme(user_id: u64) -> String {
    let store = crate::shared::kv::KvStore::new("levelup_card_prefs");
    let map = store.load_local();
    levelup_theme_from_value(map.get(&user_id.to_string()))
}

/// テーマ名からパレットを引く（不明な名前は default）。
pub fn levelup_palette(theme: &str) -> LevelupPalette {
    let (bg, ink, mute, line, accent, ring) = match theme {
        "ocean" => (
            (233, 240, 255),
            (35, 48, 84),
            (120, 134, 168),
            (203, 219, 250),
            (37, 99, 235),
            (96, 165, 250),
        ),
        "sakura" => (
            (255, 241, 246),
            (84, 40, 62),
            (178, 130, 152),
            (251, 207, 232),
            (236, 72, 153),
            (249, 168, 212),
        ),
        "forest" => (
            (238, 250, 242),
            (36, 64, 48),
            (128, 160, 140),
            (204, 238, 216),
            (22, 163, 74),
            (134, 239, 172),
        ),
        "sunset" => (
            (255, 246, 232),
            (84, 52, 32),
            (176, 142, 110),
            (250, 224, 186),
            (234, 88, 12),
            (253, 186, 116),
        ),
        "midnight" => (
            (32, 36, 48),
            (238, 241, 248),
            (150, 158, 176),
            (62, 70, 90),
            (129, 160, 255),
            (96, 118, 178),
        ),
        _ => (
            (255, 255, 255),
            (44, 52, 74),
            (150, 156, 170),
            (228, 232, 240),
            (59, 91, 255),
            (127, 178, 201),
        ),
    };
    LevelupPalette {
        bg,
        ink,
        mute,
        line,
        accent,
        ring,
    }
}

/// 画像に描けない文字を落とす（Python 版 levelup._levelup_safe_name の
/// CJK フォントありの場合）。
pub fn levelup_safe_name(name: &str) -> String {
    name.chars()
        .filter(|&c| {
            let o = c as u32;
            !(o >= 0x1F000
                || (0x2190..=0x2BFF).contains(&o)
                || o == 0x200D
                || o == 0xFE0F
                || o == 0xFE0E
                || o < 0x20)
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// 字間（tracking）を加えてテキストを描く。戻り値は描画幅
/// （Python 版 _levelup_draw_tracked の左寄せ描画）。
#[allow(clippy::too_many_arguments)]
fn draw_tracked_text(
    img: &mut image::RgbaImage,
    x: i32,
    y: i32,
    text: &str,
    font: &TextFont,
    size: f32,
    color: (u8, u8, u8),
    tracking: f32,
) -> f32 {
    let mut cursor = x as f32;
    for c in text.chars() {
        let s = c.to_string();
        draw_text(img, cursor.round() as i32, y, &s, font, size, rgba(color));
        cursor += font.text_width(&s, size) + tracking;
    }
    (cursor - tracking) - x as f32
}

/// レベルアップカード（Python 版 levelup.render_levelup_card、1000×360）。
/// xp_progress が Some のとき (進捗, チャット残り, VC残り) をバーで出す。
/// 差分: SS=2 のスーパーサンプリングなし（1倍描画）、見出しはボード用
/// フォントで代替、BOT バッジのリングは line 色 width 2 相当を近似描画。
#[allow(clippy::too_many_arguments)]
pub fn render_levelup_card(
    font: &TextFont,
    avatar_bytes: Option<&[u8]>,
    bot_avatar_bytes: Option<&[u8]>,
    name: &str,
    before: i64,
    after: i64,
    theme: &str,
    xp_progress: Option<(f64, i64, i64)>,
) -> Vec<u8> {
    let pal = levelup_palette(theme);
    let (w, h) = (1000i32, 360i32);
    // Python 版は透明地に角丸カードを描く。
    let mut img = image::RgbaImage::new(w as u32, h as u32);
    draw_rounded_rect(
        &mut img,
        0,
        0,
        w as u32,
        h as u32,
        28,
        Some(rgba(pal.bg)),
        Some(rgba(pal.line)),
    );

    // 左: ユーザーアイコン＋リング。
    let d = 196i32;
    let (ax, ay) = (56, (h - d) / 2);
    let (acx, acy) = (ax + d / 2, ay + d / 2);
    let ring_r = d / 2 + 12;
    draw_ellipse_outline_box(
        &mut img,
        acx - ring_r,
        acy - ring_r,
        acx + ring_r,
        acy + ring_r,
        rgba(pal.ring),
        4,
    );
    let avatar_img = match avatar_bytes.and_then(decode_image) {
        Some(_) => circle_avatar(font, None, "", avatar_bytes, d as u32),
        None => {
            // プレースホルダ: (235,238,245) 地＋白シルエット（頭・体の楕円）。
            let mut img = new_canvas(d as u32, d as u32, (235, 238, 245));
            let f = d as f32;
            draw_filled_ellipse_box(
                &mut img,
                (f * 0.34) as i32,
                (f * 0.20) as i32,
                (f * 0.66) as i32,
                (f * 0.52) as i32,
                rgba((255, 255, 255)),
            );
            draw_filled_ellipse_box(
                &mut img,
                (f * 0.18) as i32,
                (f * 0.58) as i32,
                (f * 0.82) as i32,
                (f * 1.15) as i32,
                rgba((255, 255, 255)),
            );
            // 円形マスク（circle_avatar と同じ）。
            let center = (d as f64 - 1.0) / 2.0;
            let radius = d as f64 / 2.0;
            for py in 0..d {
                for px in 0..d {
                    let dx = (px as f64 - center) / radius;
                    let dy = (py as f64 - center) / radius;
                    if dx * dx + dy * dy > 1.0 {
                        img.put_pixel(px as u32, py as u32, image::Rgba([0, 0, 0, 0]));
                    }
                }
            }
            img
        }
    };
    paste(&mut img, &avatar_img, ax, ay);

    // 右上: BOT バッジ（Bot アバターが取得できた場合のみ）。
    if let Some(bot_bytes) = bot_avatar_bytes {
        if decode_image(bot_bytes).is_some() {
            let bot_d = 56i32;
            let (bx, by) = (w - 28 - bot_d, 28);
            let (bcx, bcy) = (bx + bot_d / 2, by + bot_d / 2);
            let br = bot_d / 2 + 6;
            draw_ellipse_outline_box(
                &mut img,
                bcx - br,
                bcy - br,
                bcx + br,
                bcy + br,
                rgba(pal.line),
                2,
            );
            let bot_img = circle_avatar(font, None, "", Some(bot_bytes), bot_d as u32);
            paste(&mut img, &bot_img, bx, by);
        }
    }

    // 中央: 見出し＋レベル変化。
    let tx = ax + d + 52; // 304
    let right = w - 56; // 944
    let heading_cy: i32 = if xp_progress.is_some() { 124 } else { h / 2 };

    let up_text = "LEVEL UP";
    let mut up_size = 64.0f32;
    let max_up_w = (right - tx) as f32 * 0.58;
    while up_size > 30.0 && font.text_width(up_text, up_size) > max_up_w {
        up_size -= 2.0;
    }
    let up_y = heading_cy - (font.line_height(up_size) / 2.0).round() as i32;
    let up_w = draw_tracked_text(&mut img, tx, up_y, up_text, font, up_size, pal.ink, 3.0);

    let prev_text = before.to_string();
    let new_text = after.to_string();
    let arrow_w = 56i32;
    let arrow_h = 26i32;
    let shaft_h = (arrow_h * 18 / 100).max(4);
    let gap_before = 20i32;
    let gap_after = 16i32;
    let (mut p_size, mut n_size) = (42.0f32, 72.0f32);
    let (mut p_w, mut n_w, mut group_w, mut group_x);
    loop {
        p_w = font.text_width(&prev_text, p_size);
        n_w = font.text_width(&new_text, n_size);
        group_w = p_w + gap_before as f32 + arrow_w as f32 + gap_after as f32 + n_w;
        group_x = tx as f32 + up_w + 56.0;
        if group_x + group_w <= right as f32 || n_size <= 40.0 {
            break;
        }
        p_size -= 2.0;
        n_size -= 2.0;
    }
    if group_x + group_w > right as f32 {
        group_x = (right as f32 - group_w).max(tx as f32);
    }
    let group_x = group_x.round() as i32;
    let p_y = heading_cy - (font.line_height(p_size) / 2.0).round() as i32;
    let n_y = heading_cy - (font.line_height(n_size) / 2.0).round() as i32;
    draw_text(
        &mut img,
        group_x,
        p_y,
        &prev_text,
        font,
        p_size,
        rgba(pal.mute),
    );
    let arrow_x0 = group_x + p_w.round() as i32 + gap_before;
    draw_filled_rect_box(
        &mut img,
        arrow_x0,
        heading_cy - shaft_h / 2,
        arrow_x0 + arrow_w - 16,
        heading_cy + shaft_h / 2,
        rgba(pal.accent),
    );
    draw_filled_polygon(
        &mut img,
        &[
            (arrow_x0 + arrow_w, heading_cy),
            (arrow_x0 + arrow_w - 20, heading_cy - arrow_h / 2),
            (arrow_x0 + arrow_w - 20, heading_cy + arrow_h / 2),
        ],
        rgba(pal.accent),
    );
    draw_text(
        &mut img,
        arrow_x0 + arrow_w + gap_after,
        n_y,
        &new_text,
        font,
        n_size,
        rgba(pal.accent),
    );

    // 次のレベルまでの進捗バー（XP 情報があるときだけ）。
    if let Some((prog_raw, remain_chat, remain_vc)) = xp_progress {
        let prog = prog_raw.clamp(0.0, 1.0);
        let label = format!(
            "次のレベルまで あと {} EXP（チャット {} / VC {}）",
            fmt_int(remain_chat + remain_vc),
            fmt_int(remain_chat),
            fmt_int(remain_vc)
        );
        let pct_text = format!("{:.0}%", prog * 100.0);
        let mut label_size = 21.0f32;
        while label_size > 14.0
            && font.text_width(&label, label_size) + 16.0 + font.text_width(&pct_text, label_size)
                > (right - tx) as f32
        {
            label_size -= 1.0;
        }
        draw_text(&mut img, tx, 196, &label, font, label_size, rgba(pal.mute));
        draw_text_right(
            &mut img,
            right,
            196,
            &pct_text,
            font,
            label_size,
            rgba(pal.ink),
        );
        let track = (
            (pal.bg.0 as f32 * 0.35 + pal.line.0 as f32 * 0.65) as u8,
            (pal.bg.1 as f32 * 0.35 + pal.line.1 as f32 * 0.65) as u8,
            (pal.bg.2 as f32 * 0.35 + pal.line.2 as f32 * 0.65) as u8,
        );
        draw_rounded_rect(
            &mut img,
            tx,
            228,
            (right - tx + 1) as u32,
            17,
            8,
            Some(rgba(track)),
            None,
        );
        if prog > 0.0 {
            let fill_w = ((right - tx) as f64 * prog) as i32;
            draw_rounded_rect(
                &mut img,
                tx,
                228,
                fill_w.max(16) as u32,
                17,
                8,
                Some(rgba(pal.accent)),
                None,
            );
        }
    }

    // 下部: 区切り線＋ユーザー名。
    draw_line(&mut img, 56, h - 58, w - 56, h - 58, rgba(pal.line), 2);
    let shown = levelup_safe_name(name);
    if !shown.is_empty() {
        let shown = fit_text(font, &shown, 20.0, (w - 112) as f32);
        let name_y = h - 32 - (font.line_height(20.0) * 0.8).round() as i32;
        draw_text(&mut img, 56, name_y, &shown, font, 20.0, rgba(pal.mute));
    }
    to_png_bytes(&img)
}

/// レベルアップ通知＋レベル報酬（Python 版 _notify_levelup /
/// _notify_level_rewards）。失敗しても呼び出し側は止めない。
#[allow(clippy::too_many_arguments)]
pub async fn notify_levelup(
    http: &serenity::Context,
    guild_settings: &GuildSettingsStore,
    guild_id: GuildId,
    user_id: UserId,
    before: i64,
    after: i64,
    fallback_channel: Option<ChannelId>,
    user_exp: Option<UserExp>,
) {
    guild_settings.ensure_loaded(now_epoch());
    let raw = guild_settings.get_raw_section(guild_id.get() as i64, LEVELUP_SECTION);
    let settings = get_levelup_settings(&raw);
    if settings.enabled {
        let content = format!(
            "🎉 <@{}> がレベルアップしました！ **Lv.{} → Lv.{}**",
            user_id.get(),
            before,
            after
        );
        // レベルアップカード（Python 版 render_levelup_image）。
        // 呼び出し側が EXP を持っている場合のみ XP 進捗付きで描く。
        // テーマは KV（levelup_card_prefs）のユーザー別設定を使う
        // （Python 版 levelup.py: theme=levelup_card.get_theme(user.id)）。
        let mut attachment_png: Option<Vec<u8>> = None;
        if let (Some(font), Some(exp)) = (load_exp_font(), user_exp) {
            let bot_id = http.http.get_current_user().await.ok().map(|u| u.id.get());
            let mut ids = vec![user_id.get()];
            if let Some(bot_id) = bot_id {
                ids.push(bot_id);
            }
            let avatars = fetch_exp_avatars(http, &ids).await;
            let name = match user_id.to_user(http).await {
                Ok(user) => user.global_name.clone().unwrap_or(user.name),
                Err(_) => String::new(),
            };
            let xp = levelup_xp_info(exp.chat_exp, exp.vc_exp);
            let theme = levelup_user_theme(user_id.get());
            let png = render_levelup_card(
                &font,
                avatars.get(&user_id.get()).and_then(|data| data.as_deref()),
                bot_id.and_then(|id| avatars.get(&id).and_then(|data| data.as_deref())),
                &name,
                before,
                after,
                &theme,
                Some(xp),
            );
            if !png.is_empty() {
                attachment_png = Some(png);
            }
        }
        let configured = settings
            .channel_id
            .filter(|id| *id > 0)
            .map(|id| ChannelId::new(id as u64));
        let mut sent = false;
        for channel in configured.iter().chain(fallback_channel.iter()) {
            let mut message = CreateMessage::new()
                .content(content.clone())
                .allowed_mentions(serenity::CreateAllowedMentions::new().empty_users());
            if let Some(png) = &attachment_png {
                message = message.add_file(CreateAttachment::bytes(png.clone(), LEVELUP_FILENAME));
            }
            match channel.send_message(http, message).await {
                Ok(_) => {
                    sent = true;
                    break;
                }
                Err(error) => {
                    tracing::warn!(
                        "レベルアップ通知の送信に失敗しました (channel={}): {error}",
                        channel.get()
                    );
                }
            }
        }
        if !sent {
            tracing::info!(
                "レベルアップ通知: 投稿できるチャンネルがありません (guild={})",
                guild_id.get()
            );
        }
    }
    // レベル報酬ロール。
    let raw = guild_settings.get_section(guild_id.get() as i64, leveling::KEY);
    let settings = leveling::settings(&raw);
    if let Some(role_id) = leveling::reward_to_grant(&settings, before, after) {
        if role_id > 0 {
            match guild_id.member(http, user_id).await {
                Ok(member) => {
                    if let Err(error) = member.add_role(http, RoleId::new(role_id as u64)).await {
                        tracing::warn!("レベル報酬ロールの付与に失敗しました: {error}");
                    }
                }
                Err(error) => {
                    tracing::warn!("レベル報酬: メンバーの取得に失敗しました: {error}");
                }
            }
        }
    }
}

/// メッセージでのチャット EXP 付与（Python 版 on_message の EXP 部分）。
pub async fn handle_message(ctx: &serenity::Context, msg: &Message, data: &Data) {
    let Some(guild_id) = msg.guild_id else { return };
    let user_id = msg.author.id;
    let now = now_epoch();
    let outcome = {
        let mut exp = data.exp.lock().unwrap();
        let user = exp.ensure(guild_id.get(), user_id.get());
        let before = user.general_level();
        if user.grant_chat_exp(now) {
            let after = user.general_level();
            let snapshot = *user;
            exp.sync();
            Some((before, after, snapshot))
        } else {
            None
        }
    };
    if let Some((before, after, snapshot)) = outcome {
        if after > before {
            notify_levelup(
                ctx,
                &data.guild_settings,
                guild_id,
                user_id,
                before,
                after,
                Some(msg.channel_id),
                Some(snapshot),
            )
            .await;
        }
    }
}

/// VC 入退室（Python 版 on_voice_state_update）。
pub async fn handle_voice_state_update(
    ctx: &serenity::Context,
    old: Option<&VoiceState>,
    new: &VoiceState,
    data: &Data,
) {
    let Some(guild_id) = new.guild_id else { return };
    let user_id = new.user_id;
    if new.member.as_ref().map(|m| m.user.bot).unwrap_or(false) {
        return;
    }
    let was_in = old.and_then(|state| state.channel_id).is_some();
    let now_in = new.channel_id.is_some();
    let now = now_epoch();
    let mut levelup: Option<(i64, i64, UserExp)> = None;
    {
        let mut exp = data.exp.lock().unwrap();
        let user = exp.ensure(guild_id.get(), user_id.get());
        let tick_before = user.vc_last_tick;
        let changed = if !was_in && now_in {
            user.vc_last_tick = now;
            tick_before != now
        } else if was_in && !now_in {
            let before = user.general_level();
            let granted = user.grant_vc_exp(now);
            let after = user.general_level();
            if after > before {
                levelup = Some((before, after, *user));
            }
            user.vc_last_tick = 0.0;
            granted || tick_before != 0.0
        } else {
            return;
        };
        if changed {
            exp.sync();
        }
    }
    if let Some((before, after, snapshot)) = levelup {
        let fallback = old.and_then(|state| state.channel_id);
        notify_levelup(
            ctx,
            &data.guild_settings,
            guild_id,
            user_id,
            before,
            after,
            fallback,
            Some(snapshot),
        )
        .await;
    }
}

/// VC tick（Python 版 exp_vc_tick、1分間隔）。
pub async fn vc_tick(
    ctx: &serenity::Context,
    exp: &Arc<Mutex<ExpFeature>>,
    guild_settings: &Arc<GuildSettingsStore>,
) {
    let now = now_epoch();
    // 現在 VC にいるユーザー一覧（ギルド、ユーザー、チャンネル、Bot か）。
    let mut active: Vec<(u64, u64, ChannelId)> = Vec::new();
    for guild_id in ctx.cache.guilds() {
        let Some(guild) = ctx.cache.guild(guild_id) else {
            continue;
        };
        for (user_id, state) in &guild.voice_states {
            let Some(channel_id) = state.channel_id else {
                continue;
            };
            let is_bot = guild
                .members
                .get(user_id)
                .map(|member| member.user.bot)
                .unwrap_or(false);
            if !is_bot {
                active.push((guild_id.get(), user_id.get(), channel_id));
            }
        }
    }
    let mut levelups: Vec<(u64, u64, i64, i64, ChannelId, UserExp)> = Vec::new();
    {
        let mut store = exp.lock().unwrap();
        let mut touched = false;
        for (gid, uid, channel) in &active {
            let user = store.ensure(*gid, *uid);
            let before = user.general_level();
            if user.grant_vc_exp(now) {
                touched = true;
            }
            let after = user.general_level();
            if after > before {
                levelups.push((*gid, *uid, before, after, *channel, *user));
            }
        }
        // VC にいないのに計測中のままの人は計測を止める。
        let active_keys: std::collections::HashSet<(String, String)> = active
            .iter()
            .map(|(gid, uid, _)| (gid.to_string(), uid.to_string()))
            .collect();
        for (gid, users) in store.data.iter_mut() {
            for (uid, user) in users.iter_mut() {
                if active_keys.contains(&(gid.clone(), uid.clone())) {
                    continue;
                }
                if user.vc_last_tick > 0.0 {
                    user.vc_last_tick = 0.0;
                    touched = true;
                }
            }
        }
        if touched {
            store.sync();
        }
    }
    for (gid, uid, before, after, channel, snapshot) in levelups {
        notify_levelup(
            ctx,
            guild_settings,
            GuildId::new(gid),
            UserId::new(uid),
            before,
            after,
            Some(channel),
            Some(snapshot),
        )
        .await;
    }
}

/// VC tick ループを開始する（Python 版の tasks.loop(minutes=1) 相当）。
pub fn spawn_vc_tick(
    ctx: serenity::Context,
    exp: Arc<Mutex<ExpFeature>>,
    guild_settings: Arc<GuildSettingsStore>,
) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            vc_tick(&ctx, &exp, &guild_settings).await;
        }
    });
}

// ---------------------------------------------------------------------------
// ステータス表示
// ---------------------------------------------------------------------------

fn bar(cur: i64, need: i64) -> String {
    const WIDTH: i64 = 12;
    if need <= 0 {
        return "█".repeat(WIDTH as usize);
    }
    let filled = (WIDTH * cur / need).clamp(0, WIDTH);
    format!(
        "{}{}",
        "█".repeat(filled as usize),
        "░".repeat((WIDTH - filled) as usize)
    )
}

/// EXP ステータスの Embed（Python 版 ExpStatusView.embed のテキスト版）。
pub fn status_embed(user: &UserExp) -> CreateEmbed {
    let (cl, ccur, cneed) = level_from_exp(user.chat_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO);
    let (vl, vcur, vneed) = level_from_exp(user.vc_exp, VC_EXP_BASE, VC_EXP_RATIO);
    let gl = general_level(user.chat_exp, user.vc_exp);
    CreateEmbed::new()
        .title("EXP状況")
        .description(format!(
            "**general Lv.{gl}**\n\n**チャット** Lv.{cl} — {ccur}/{cneed} EXP\n`{}`\n\n**VC** Lv.{vl} — {vcur}/{vneed} EXP\n`{}`",
            bar(ccur, cneed),
            bar(vcur, vneed),
        ))
        .colour(0x3498DB)
}

pub fn status_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        "exp:share",
    )
    .label("公開で出す")
    .style(ButtonStyle::Primary)])]
}

/// ステータスカードの Embed と PNG を作る（Python 版 ExpStatusView の
/// embed + card_file）。フォントが読めない場合は PNG なしで、Embed は
/// 従来のテキスト版のまま返す。
pub async fn build_status_panel(
    http: &serenity::Context,
    data: &Data,
    guild_id: u64,
    owner: u64,
    author_name: &str,
) -> (CreateEmbed, Option<Vec<u8>>) {
    let (user, server_rank, global_rank) = {
        let store = data.exp.lock().unwrap();
        let user = store.get(guild_id, owner);
        let find_rank = |rows: &[RankRow]| {
            rows.iter()
                .find(|row| row.user_id == owner)
                .map(|row| row.rank)
        };
        let server_rank = if guild_id != 0 {
            find_rank(&build_rows(&store, "general", Some(guild_id)))
        } else {
            None
        };
        let global_rank = find_rank(&build_rows(&store, "general", None));
        (user, server_rank, global_rank)
    };
    let mut embed = status_embed(&user);
    let mut png = None;
    if let Some(font) = load_exp_font() {
        let avatars = fetch_exp_avatars(http, &[owner]).await;
        let name = board_safe_name(&font, author_name, "ユーザー");
        let bytes = render_card_png(
            &font,
            owner,
            &name,
            avatars.get(&owner).and_then(|data| data.as_deref()),
            user.chat_exp,
            user.vc_exp,
            server_rank,
            global_rank,
        );
        if !bytes.is_empty() {
            embed = embed.image(format!("attachment://{CARD_FILENAME}"));
            png = Some(bytes);
        }
    }
    (embed, png)
}

/// /exp: 自分の EXP ステータス（既定は本人のみ表示、公開ボタン付き）。
#[poise::command(slash_command)]
pub async fn exp(ctx: Context<'_>) -> Result<(), Error> {
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let author_name = ctx
        .author()
        .global_name
        .clone()
        .unwrap_or_else(|| ctx.author().name.clone());
    let http = ctx.serenity_context();
    let (embed, png) = build_status_panel(http, data, guild_id, owner, &author_name).await;
    let mut reply = CreateReply::default()
        .embed(embed)
        .components(status_components())
        .ephemeral(true);
    if let Some(png) = png {
        reply = reply.attachment(CreateAttachment::bytes(png, CARD_FILENAME));
    }
    let reply = ctx.send(reply).await?;
    let message = reply.message().await?.into_owned();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        if interaction.data.custom_id == "exp:share" {
            let (embed, png) = build_status_panel(http, data, guild_id, owner, &author_name).await;
            let mut public = CreateMessage::new().embed(embed);
            if let Some(png) = png {
                public = public.add_file(CreateAttachment::bytes(png, CARD_FILENAME));
            }
            match ctx.channel_id().send_message(http, public).await {
                Ok(_) => {
                    followup_text_ephemeral(
                        http,
                        &interaction,
                        "EXP状況をチャンネルに公開しました。",
                    )
                    .await?;
                }
                Err(_) => {
                    followup_text_ephemeral(
                        http,
                        &interaction,
                        "公開できるチャンネルがありません。",
                    )
                    .await?;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// ランキング
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct RankRow {
    pub user_id: u64,
    pub chat_exp: i64,
    pub vc_exp: i64,
    pub general_level: i64,
    pub level: i64,
    pub value: i64,
    /// レベル内進捗 0..1（Python 版 exp_board._row_from の progress。
    /// general は chat/vc 両軸の進捗の平均、chat/vc は各軸 cur/need）。
    pub progress: f64,
    pub rank: usize,
}

/// ランキング行の構築（Python 版 exp_board.build_rows）。
pub fn build_rows(exp: &ExpFeature, axis: &str, guild_id: Option<u64>) -> Vec<RankRow> {
    let axis = if ["general", "chat", "vc"].contains(&axis) {
        axis
    } else {
        "general"
    };
    let mut totals: BTreeMap<u64, (i64, i64)> = BTreeMap::new();
    match guild_id {
        None => {
            for users in exp.data.values() {
                for (uid, user) in users {
                    let Ok(uid) = uid.parse::<u64>() else {
                        continue;
                    };
                    let entry = totals.entry(uid).or_default();
                    entry.0 += user.chat_exp;
                    entry.1 += user.vc_exp;
                }
            }
        }
        Some(gid) => {
            if let Some(users) = exp.data.get(&gid.to_string()) {
                for (uid, user) in users {
                    let Ok(uid) = uid.parse::<u64>() else {
                        continue;
                    };
                    totals.insert(uid, (user.chat_exp, user.vc_exp));
                }
            }
        }
    }
    let mut rows: Vec<RankRow> = totals
        .into_iter()
        .map(|(user_id, (chat_exp, vc_exp))| {
            let gl = general_level(chat_exp, vc_exp);
            let (_, ccur, cneed) = level_from_exp(chat_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO);
            let (_, vcur, vneed) = level_from_exp(vc_exp, VC_EXP_BASE, VC_EXP_RATIO);
            let (level, value, progress) = match axis {
                "chat" => (
                    level_from_exp(chat_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO).0,
                    chat_exp,
                    if cneed > 0 {
                        ccur as f64 / cneed as f64
                    } else {
                        1.0
                    },
                ),
                "vc" => (
                    level_from_exp(vc_exp, VC_EXP_BASE, VC_EXP_RATIO).0,
                    vc_exp,
                    if vneed > 0 {
                        vcur as f64 / vneed as f64
                    } else {
                        1.0
                    },
                ),
                _ => {
                    // general のバーは chat/vc 両軸の進捗の平均。
                    let mut frac = 0.0;
                    if cneed > 0 {
                        frac += ccur as f64 / cneed as f64;
                    }
                    if vneed > 0 {
                        frac += vcur as f64 / vneed as f64;
                    }
                    (gl, chat_exp + vc_exp, (frac / 2.0).min(1.0))
                }
            };
            RankRow {
                user_id,
                chat_exp,
                vc_exp,
                general_level: gl,
                level,
                value,
                progress,
                rank: 0,
            }
        })
        .collect();
    if axis == "general" {
        rows.sort_by(|a, b| {
            (b.general_level, b.value, b.user_id).cmp(&(a.general_level, a.value, a.user_id))
        });
    } else {
        rows.sort_by(|a, b| {
            (b.value, b.chat_exp + b.vc_exp, b.user_id).cmp(&(
                a.value,
                a.chat_exp + a.vc_exp,
                a.user_id,
            ))
        });
    }
    for (index, row) in rows.iter_mut().enumerate() {
        row.rank = index + 1;
    }
    rows
}

fn axis_label(axis: &str) -> &'static str {
    match axis {
        "chat" => "チャット",
        "vc" => "VC",
        _ => "総合",
    }
}

pub fn ranking_components(
    axis: &str,
    scope_guild: bool,
    page: usize,
    total_pages: usize,
) -> Vec<CreateActionRow> {
    let style = |active: bool| {
        if active {
            ButtonStyle::Primary
        } else {
            ButtonStyle::Secondary
        }
    };
    vec![
        CreateActionRow::Buttons(vec![
            CreateButton::new("exp_rank:axis_general")
                .label("総合")
                .style(style(axis == "general")),
            CreateButton::new("exp_rank:axis_chat")
                .label("チャット")
                .style(style(axis == "chat")),
            CreateButton::new("exp_rank:axis_vc")
                .label("VC")
                .style(style(axis == "vc")),
        ]),
        CreateActionRow::Buttons(vec![
            CreateButton::new("exp_rank:scope_guild")
                .label("サーバー内")
                .style(style(scope_guild)),
            CreateButton::new("exp_rank:scope_all")
                .label("全体")
                .style(style(!scope_guild)),
            CreateButton::new("exp_rank:refresh")
                .label("更新")
                .style(ButtonStyle::Secondary),
        ]),
        CreateActionRow::Buttons(vec![
            CreateButton::new("exp_rank:prev")
                .label("◀")
                .style(ButtonStyle::Secondary)
                .disabled(page == 0),
            CreateButton::new("exp_rank:next")
                .label("▶")
                .style(ButtonStyle::Secondary)
                .disabled(page + 1 >= total_pages),
            CreateButton::new("exp_rank:my_rank")
                .label("自分の順位")
                .style(ButtonStyle::Secondary),
        ]),
    ]
}

/// ランキングの Embed とボード PNG を作る（Python 版 ExpRankingView の
/// embed + board_file）。フォントが読める場合は盤面画像を描き、Embed は
/// 画像参照のみにする。フォントが無い場合は従来のテキスト行に倒れる。
/// 戻り値は (Embed, PNG, 総ページ数, 補正後ページ)。
#[allow(clippy::too_many_arguments)]
pub async fn ranking_panel(
    http: &serenity::Context,
    data: &Data,
    axis: &str,
    scope_guild: bool,
    guild_id: Option<u64>,
    page: usize,
    rival_text: Option<&str>,
    highlight_user_id: Option<u64>,
) -> (CreateEmbed, Option<Vec<u8>>, usize, usize) {
    let rows = {
        let store = data.exp.lock().unwrap();
        build_rows(&store, axis, if scope_guild { guild_id } else { None })
    };
    let total_pages = rows.len().div_ceil(PAGE_SIZE).max(1);
    let page = page.min(total_pages - 1);
    let start = page * PAGE_SIZE;
    let page_rows = &rows[start.min(rows.len())..(start + PAGE_SIZE).min(rows.len())];
    let scope_label = if scope_guild {
        "サーバー内"
    } else {
        "全体"
    };
    let mut lines = vec![format!(
        "{}ランキング／{}（全{}人）",
        axis_label(axis),
        scope_label,
        rows.len()
    )];
    if let Some(text) = rival_text {
        lines.push(text.to_string());
    }
    let mut embed = CreateEmbed::new().title("EXPランキング").colour(0x9B59B6);

    if let Some(font) = load_exp_font() {
        // 盤面画像: 名前は board_safe_name（fallback は Python 版の
        // render_board_png と同じ「ユーザー」）、アバターは共通取得。
        let ids: Vec<u64> = page_rows.iter().map(|row| row.user_id).collect();
        let mut names: HashMap<u64, String> = HashMap::new();
        for row in page_rows {
            let raw = match UserId::new(row.user_id).to_user(http).await {
                Ok(user) => user.global_name.clone().unwrap_or(user.name),
                Err(_) => String::new(),
            };
            names.insert(row.user_id, board_safe_name(&font, &raw, "ユーザー"));
        }
        let avatars = fetch_exp_avatars(http, &ids).await;
        let board_rows: Vec<BoardRow> = page_rows
            .iter()
            .map(|row| {
                BoardRow::new(
                    names.get(&row.user_id).cloned().unwrap_or_default(),
                    format!("Lv.{}", row.level),
                )
                .with_user(row.user_id)
                .with_sub(format!("{} EXP", fmt_int(row.value)))
                .with_bar(row.progress)
            })
            .collect();
        let png = render_leaderboard_png(
            &font,
            &format!("EXPランキング｜{}", axis_label(axis)),
            &[(None, board_rows)],
            axis_accent(axis),
            &format!("{scope_label}　{}/{} ページ", page + 1, total_pages),
            page == 0,
            highlight_user_id,
            &avatars,
            "まだEXPデータがありません。",
            "exp-board",
        );
        if !png.is_empty() {
            embed = embed
                .description(lines.join("\n"))
                .image(format!("attachment://{BOARD_FILENAME}"));
            return (embed, Some(png), total_pages, page);
        }
    }

    // フォールバック: 従来のテキスト行。
    for row in page_rows {
        let name = match UserId::new(row.user_id).to_user(http).await {
            Ok(user) => user.global_name.clone().unwrap_or(user.name),
            Err(_) => row.user_id.to_string(),
        };
        lines.push(format!(
            "{}. {} — Lv.{}（{} EXP）",
            row.rank,
            name,
            row.level,
            fmt_thousands(row.value)
        ));
    }
    if rows.is_empty() {
        lines.push("（データがありません）".to_string());
    }
    (embed.description(lines.join("\n")), None, total_pages, page)
}

/// /exp_ranking: EXP ランキングボード（公開表示・誰でも操作可）。
#[poise::command(slash_command)]
pub async fn exp_ranking(ctx: Context<'_>) -> Result<(), Error> {
    let data = ctx.data();
    let guild_id = ctx.guild_id().map(|g| g.get());
    let http = ctx.serenity_context();
    let mut axis = "general".to_string();
    let mut scope_guild = true;
    let mut page = 0usize;
    let mut rival_text: Option<String> = None;
    let mut highlight: Option<u64> = None;
    let (embed, png, total_pages, _) = ranking_panel(
        http,
        data,
        &axis,
        scope_guild,
        guild_id,
        page,
        None,
        highlight,
    )
    .await;
    let mut reply = CreateReply::default()
        .embed(embed)
        .components(ranking_components(&axis, scope_guild, page, total_pages));
    if let Some(png) = png {
        reply = reply.attachment(CreateAttachment::bytes(png, BOARD_FILENAME));
    }
    let reply = ctx.send(reply).await?;
    let message = reply.message().await?.into_owned();
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = message
        .await_component_interactions(&shard)
        .timeout(PANEL_TIMEOUT)
        .stream();
    use poise::futures_util::StreamExt;
    while let Some(interaction) = stream.next().await {
        let custom_id = interaction.data.custom_id.as_str();
        match custom_id {
            "exp_rank:axis_general" | "exp_rank:axis_chat" | "exp_rank:axis_vc" => {
                axis = custom_id.trim_start_matches("exp_rank:axis_").to_string();
                rival_text = None;
                highlight = None;
                page = 0;
            }
            "exp_rank:scope_guild" => {
                scope_guild = true;
                rival_text = None;
                highlight = None;
                page = 0;
            }
            "exp_rank:scope_all" => {
                scope_guild = false;
                rival_text = None;
                highlight = None;
                page = 0;
            }
            "exp_rank:prev" => {
                page = page.saturating_sub(1);
            }
            "exp_rank:next" => {
                page += 1;
            }
            "exp_rank:my_rank" => {
                let uid = interaction.user.id.get();
                highlight = Some(uid);
                let rows = {
                    let store = data.exp.lock().unwrap();
                    build_rows(&store, &axis, if scope_guild { guild_id } else { None })
                };
                match rows.iter().find(|row| row.user_id == uid) {
                    None => {
                        rival_text = Some(
                            "あなたはまだこのランキングにデータがありません。チャットやVCで活動するとEXPが貯まります。"
                                .to_string(),
                        );
                    }
                    Some(me) => {
                        if me.rank == 1 {
                            rival_text = Some(format!("あなたは {} 位で首位です。", me.rank));
                        } else {
                            let above = rows[me.rank - 2];
                            let name = match UserId::new(above.user_id).to_user(http).await {
                                Ok(user) => user.global_name.clone().unwrap_or(user.name),
                                Err(_) => "ライバル".to_string(),
                            };
                            rival_text = Some(format!(
                                "あなたは {} 位。真上の {} まであと {} EXP です。",
                                me.rank,
                                name,
                                fmt_thousands(above.value - me.value)
                            ));
                            page = (me.rank - 1) / PAGE_SIZE;
                        }
                    }
                }
            }
            _ => continue,
        }
        let (embed, png, total_pages, fixed_page) = ranking_panel(
            http,
            data,
            &axis,
            scope_guild,
            guild_id,
            page,
            rival_text.as_deref(),
            highlight,
        )
        .await;
        page = fixed_page;
        let mut update = CreateInteractionResponseMessage::new()
            .embed(embed)
            .components(ranking_components(&axis, scope_guild, page, total_pages));
        if let Some(png) = png {
            update = update.add_file(CreateAttachment::bytes(png, BOARD_FILENAME));
        }
        interaction
            .create_response(http, CreateInteractionResponse::UpdateMessage(update))
            .await?;
    }
    disable_components(http, &message).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levelup_theme_cycle_and_labels() {
        // Python 版 levelup_card.next_theme / theme_label の順序と表示名。
        assert_eq!(next_levelup_theme("default"), "ocean");
        assert_eq!(next_levelup_theme("ocean"), "sakura");
        assert_eq!(next_levelup_theme("midnight"), "default");
        assert_eq!(next_levelup_theme("unknown"), "ocean");
        assert_eq!(levelup_theme_label("default"), "デフォルト");
        assert_eq!(levelup_theme_label("sunset"), "サンセット");
        assert_eq!(levelup_theme_label("unknown"), "デフォルト");
    }

    #[test]
    fn levelup_theme_from_value_validates() {
        let obj =
            |theme: &str| Json::Obj(vec![("theme".to_string(), Json::Str(theme.to_string()))]);
        assert_eq!(levelup_theme_from_value(Some(&obj("sakura"))), "sakura");
        assert_eq!(levelup_theme_from_value(Some(&obj("bogus"))), "default");
        assert_eq!(
            levelup_theme_from_value(Some(&Json::Str("ocean".into()))),
            "default"
        );
        assert_eq!(levelup_theme_from_value(None), "default");
    }

    fn feature() -> (ExpFeature, PathBuf) {
        let path =
            std::env::temp_dir().join(format!("agobot-exp-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        (ExpFeature::load_from(path.clone()), path)
    }

    #[test]
    fn chat_grant_and_persistence() {
        let (mut feature, path) = feature();
        let user = feature.ensure(1, 42);
        assert!(user.grant_chat_exp(1_000.0));
        assert!(!user.grant_chat_exp(1_100.0));
        feature.sync();
        let reloaded = ExpFeature::load_from(path.clone());
        assert_eq!(reloaded.get(1, 42).chat_exp, 5);
        let _ = std::fs::remove_file(path);
    }

    fn test_font() -> Option<TextFont> {
        // shared/leaderboard.rs の tests と同じ探し方（無ければ skip）。
        if let Ok(path) = std::env::var("AGOBOT_TEST_FONT") {
            if let Some(font) = TextFont::load(std::path::Path::new(&path)) {
                return Some(font);
            }
        }
        load_exp_font().or_else(|| {
            TextFont::load_first(&[
                std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
                std::path::Path::new("font.ttf"),
            ])
        })
    }

    #[test]
    fn card_png_smoke() {
        let Some(font) = test_font() else { return };
        let png = render_card_png(&font, 42, "テスト", None, 500, 300, Some(2), None);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (1000, 400));
    }

    #[test]
    fn levelup_card_png_smoke() {
        let Some(font) = test_font() else { return };
        // XP 進捗あり（バー表示）と無しの両方。
        let png = render_levelup_card(
            &font,
            None,
            None,
            "テスト🎉ユーザー",
            9,
            10,
            "default",
            Some(levelup_xp_info(500, 300)),
        );
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (1000, 360));
        let png = render_levelup_card(&font, None, None, "abc", 1, 2, "midnight", None);
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (1000, 360));
    }

    #[test]
    fn levelup_safe_name_strips_emoji() {
        assert_eq!(levelup_safe_name("a🎉b\u{200D}c"), "abc");
        assert_eq!(levelup_safe_name("  名前  "), "名前");
    }

    #[test]
    fn levelup_xp_info_progress_is_average() {
        let (prog, crem, vrem) = levelup_xp_info(25, 0);
        // チャットはレベル内 25/50、VC は 0/50 → 平均 0.25。
        assert!((prog - 0.25).abs() < 1e-9);
        assert_eq!(crem, 25);
        assert_eq!(vrem, 50);
    }

    #[test]
    fn build_rows_progress_matches_axis() {
        let (mut feature, path) = feature();
        feature.ensure(1, 1).chat_exp = 25;
        let rows = build_rows(&feature, "chat", Some(1));
        assert!((rows[0].progress - 0.5).abs() < 1e-9);
        let rows = build_rows(&feature, "general", Some(1));
        // general は chat (25/50) と vc (0/50) の平均。
        assert!((rows[0].progress - 0.25).abs() < 1e-9);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn build_rows_sorts_by_general_level_then_total() {
        let (mut feature, path) = feature();
        feature.ensure(1, 1).chat_exp = 500;
        feature.ensure(1, 2).chat_exp = 100;
        feature.ensure(1, 2).vc_exp = 100;
        feature.ensure(2, 1).vc_exp = 50;
        let rows = build_rows(&feature, "general", Some(1));
        assert_eq!(rows[0].user_id, 1);
        let all = build_rows(&feature, "general", None);
        assert_eq!(all[0].chat_exp + all[0].vc_exp, 550);
        let _ = std::fs::remove_file(path);
    }
}
