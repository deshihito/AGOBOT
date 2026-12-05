//! おみくじの Discord 配線。
//! 元: core/general/omikuji/cog.py
//!
//! 呼び出し形態は Python 版に合わせる:
//! - メッセージ発動: 日本語設定のサーバーで通常発言に「おみくじ」が
//!   含まれていれば、その人の今日のおみくじを返す（Bot・Webhook・DM は対象外）。
//! - スラッシュコマンド `/omikuji`: /general パネルの入口の代替。
//!   結果は公開投稿で、言語設定に関係なく引ける。
//!
//! 結果は (ギルド, ユーザー, JST日付) の決定的抽選で固定され、保存ストアが
//! 無くても同日内は同じ結果になる（ロジック側 `seeded_rng`）。
//! 再表示には 30 秒のクールダウンが付き、対象外ユーザーは毎回新規抽選で
//! クールダウンも適用しない（Python 版 store/cog の仕様どおり）。
//!
//! 結果画像（render.py の PNG/GIF 描画）も移植済みで、フォントが
//! 無い環境でのみ Embed テキストへフォールバックする。透かし素材
//! （web/public/img/nomal.png）が無い場合は Python 版同様に透かし無し。
//! guild_locale は guild_settings の保存ロケールで判定する。
//! BOT fixer のコマンド制限は main.rs のメッセージフック側で
//! guard 経由で配線済み。

use poise::serenity_prelude as serenity;
use serenity::{CreateEmbed, CreateMessage};

use crate::features::{Context, Data, Error};
use crate::logic::general::omikuji::{
    draw_fortune, is_unlimited_user, seeded_rng, Fortune, TRIGGER_PHRASE,
};

/// JST の今日を 'YYYY-MM-DD' で返す（Python 版 store.jst_day）。
pub fn jst_today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 9 * 3600;
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// 日数（1970-01-01 起算）→ (年, 月, 日)。Howard Hinnant の civil 変換。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// その人の今日のおみくじを引く（Python 版 store.get_or_draw の抽選部分）。
/// 対象外ユーザーは保存せず毎回まっさらから抽選する。
pub fn draw_for(guild_id: u64, user_id: u64, day: &str) -> Fortune {
    if is_unlimited_user(user_id) {
        let mut rng = rand::thread_rng();
        draw_fortune(&mut rng)
    } else {
        draw_fortune(&mut seeded_rng(guild_id, user_id, day))
    }
}

/// 投稿してよいか判定し、許可する場合は投稿を記録する。
/// Python 版 cog の分岐どおり: 対象外ユーザーは常に許可（記録もしない）、
/// それ以外はクールダウン中なら不許可、許可時は先に記録してから投稿する。
pub fn check_and_mark(data: &Data, guild_id: u64, user_id: u64) -> bool {
    if is_unlimited_user(user_id) {
        return true;
    }
    let now = data.monotonic_now();
    let mut tracker = data.omikuji_cooldowns.lock().unwrap();
    if tracker.cooldown_left(guild_id, user_id, now) > 0.0 {
        return false;
    }
    tracker.mark_posted(guild_id, user_id, now);
    true
}

/// 結果の Embed（Python 版は画像のみのため、テキスト表現は配線側で組み立てる）。
/// タイトルはパネル版の投稿文「{display_name} のおみくじ」に合わせる。
pub fn fortune_embed(fortune: &Fortune, display_name: &str) -> CreateEmbed {
    let items = fortune
        .items
        .iter()
        .map(|(name, text)| format!("{name}：{text}"))
        .collect::<Vec<_>>()
        .join("\n");
    CreateEmbed::new()
        .title(format!("{display_name} のおみくじ"))
        .description(format!(
            "第{}番 **{}**\n{}",
            fortune.number, fortune.rank, fortune.summary
        ))
        .field(
            "和歌",
            format!("{}\n{}", fortune.waka.0, fortune.waka.1),
            false,
        )
        .field("項目別運勢", items, false)
}

/// メッセージ発動（Python 版 OmikujiCog.on_message）。
/// 発動しない条件では無言で終わる（制限・クールダウンも無言）。
pub async fn handle_message(
    ctx: &serenity::Context,
    msg: &serenity::Message,
    data: &Data,
) -> Result<(), Error> {
    let Some(guild_id) = msg.guild_id else {
        return Ok(());
    };
    if msg.author.bot || msg.webhook_id.is_some() {
        return Ok(());
    }
    if !msg.content.contains(TRIGGER_PHRASE) {
        return Ok(());
    }
    // 日本語設定（guild_locale = ja）のサーバーでのみ発動する。
    if crate::features::support::panels2::saved_locale(data, guild_id.get() as i64) != "ja" {
        return Ok(());
    }
    if !check_and_mark(data, guild_id.get(), msg.author.id.get()) {
        return Ok(());
    }
    let fortune = draw_for(guild_id.get(), msg.author.id.get(), &jst_today());
    let name = msg
        .member
        .as_ref()
        .and_then(|m| m.nick.clone())
        .unwrap_or_else(|| msg.author.display_name().to_string());
    let mut message = CreateMessage::new()
        .reference_message(msg)
        .allowed_mentions(serenity::CreateAllowedMentions::new());
    match render_omikuji_image(&fortune) {
        Some((bytes, filename)) => {
            message = message.add_file(serenity::CreateAttachment::bytes(bytes, filename));
        }
        None => {
            message = message.embed(fortune_embed(&fortune, &name));
        }
    }
    msg.channel_id.send_message(ctx, message).await?;
    Ok(())
}

/// 今日の運勢を占います（Python 版 /general パネルの入口に相当）。
#[poise::command(slash_command, rename = "omikuji")]
pub async fn omikuji(ctx: Context<'_>) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id() else {
        ctx.send(
            poise::CreateReply::default()
                .content("サーバー内でのみ使えます。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let author = ctx.author();
    if !check_and_mark(ctx.data(), guild_id.get(), author.id.get()) {
        ctx.send(
            poise::CreateReply::default()
                .content("今日のおみくじは表示済みです（結果は一日同じです）。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let fortune = draw_for(guild_id.get(), author.id.get(), &jst_today());
    let name = match ctx.author_member().await {
        Some(member) => member.display_name().to_string(),
        None => author.display_name().to_string(),
    };
    let reply = match render_omikuji_image(&fortune) {
        Some((bytes, filename)) => poise::CreateReply::default()
            .content(format!("{name} のおみくじ"))
            .attachment(serenity::CreateAttachment::bytes(bytes, filename)),
        None => poise::CreateReply::default().embed(fortune_embed(&fortune, &name)),
    };
    ctx.send(reply).await?;
    Ok(())
}

// ---------------------------------------------------------------------
// 札画像（元: core/general/omikuji/render.py）
// ---------------------------------------------------------------------

/// おみくじ用フォント（ZenOldMincho 優先、無ければ盤面フォント）。
fn omikuji_font() -> Option<crate::shared::image::TextFont> {
    let mut entries: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(read_dir) = std::fs::read_dir("assets/fonts") {
        for entry in read_dir.flatten() {
            entries.push(entry.path());
        }
    }
    entries.sort();
    for path in &entries {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name.contains("ZenOldMincho") {
            if let Some(font) = crate::shared::image::TextFont::load(path) {
                return Some(font);
            }
        }
    }
    crate::features::game::board::load_board_font()
}

/// 1〜100 を漢数字にする（札の「第○番」用）。
pub fn kanji_number(number: u32) -> String {
    const DIGITS: [char; 9] = ['一', '二', '三', '四', '五', '六', '七', '八', '九'];
    if number == 100 {
        return "百".to_string();
    }
    let (tens, ones) = (number / 10, number % 10);
    let mut out = String::new();
    if tens > 0 {
        if tens > 1 {
            out.push(DIGITS[(tens - 1) as usize]);
        }
        out.push('十');
    }
    if ones > 0 {
        out.push(DIGITS[(ones - 1) as usize]);
    }
    out
}

/// テーマ（フォーマット別の紙色・文字色・差し色・透かし色・見出し・枠幅）。
struct OmikujiTheme {
    paper: (u8, u8, u8),
    ink: (u8, u8, u8),
    accent: (u8, u8, u8),
    watermark_tint: (u8, u8, u8),
    header: &'static str,
    frame_outer_w: i32,
    frame_inner_w: i32,
}

fn rainbow_color(phase: f32) -> (u8, u8, u8) {
    // colorsys.hsv_to_rgb(phase, 0.78, 0.88) 相当。
    let h = (phase.rem_euclid(1.0) * 6.0) as i32;
    let f = phase.rem_euclid(1.0) * 6.0 - h as f32;
    let (s, v) = (0.78f32, 0.88f32);
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (r, g, b) = match h % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

fn omikuji_theme(format: &str) -> OmikujiTheme {
    match format {
        "luxury" => OmikujiTheme {
            paper: (36, 28, 20),
            ink: (238, 210, 140),
            accent: (205, 164, 74),
            watermark_tint: (96, 79, 50),
            header: "黄金おみくじ",
            frame_outer_w: 9,
            frame_inner_w: 2,
        },
        "spicy" => OmikujiTheme {
            paper: (252, 252, 250),
            ink: (38, 36, 33),
            accent: (38, 36, 33),
            watermark_tint: (229, 229, 225),
            header: "おみくじ",
            frame_outer_w: 4,
            frame_inner_w: 1,
        },
        "gaming" => OmikujiTheme {
            paper: (247, 242, 231),
            ink: (43, 39, 34),
            accent: rainbow_color(0.0),
            watermark_tint: (208, 196, 175),
            header: "ゲーミングおみくじ",
            frame_outer_w: 7,
            frame_inner_w: 2,
        },
        _ => OmikujiTheme {
            paper: (247, 242, 231),
            ink: (43, 39, 34),
            accent: (176, 54, 42),
            watermark_tint: (208, 196, 175),
            header: "おみくじ",
            frame_outer_w: 7,
            frame_inner_w: 2,
        },
    }
}

const OMIKUJI_W: i32 = 920;
const OMIKUJI_H: i32 = 1980;

/// 1列の縦書きを描く（Python 版 _draw_vertical）。
/// 空白は読み飛ばし、句読点は右上、小書き仮名は少し寄せる。
#[allow(clippy::too_many_arguments)]
fn draw_vertical(
    img: &mut image::RgbaImage,
    font: &crate::shared::image::TextFont,
    cx: i32,
    y_top: i32,
    text: &str,
    size: f32,
    pitch: i32,
    color: image::Rgba<u8>,
) {
    const PUNCT: [char; 4] = ['、', '。', '，', '．'];
    const SMALL_KANA: &str = "ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮ";
    let chars: Vec<char> = text.chars().filter(|c| *c != ' ' && *c != '　').collect();
    for (i, ch) in chars.iter().enumerate() {
        let mut x = cx as f32;
        let mut y = (y_top + i as i32 * pitch + pitch / 2) as f32;
        if PUNCT.contains(ch) {
            x += pitch as f32 * 0.30;
            y -= pitch as f32 * 0.30;
        } else if SMALL_KANA.contains(*ch) {
            x += pitch as f32 * 0.14;
            y -= pitch as f32 * 0.14;
        }
        crate::shared::image::draw_text_centered(
            img,
            x as i32,
            y as i32,
            &ch.to_string(),
            font,
            size,
            color,
        );
    }
}

/// 縦書き用に文字列を最大 max_columns 列へ均等分割（_split_columns）。
fn split_columns(text: &str, max_columns: usize) -> Vec<String> {
    let cleaned: Vec<char> = text.chars().filter(|c| *c != ' ' && *c != '　').collect();
    if cleaned.is_empty() {
        return Vec::new();
    }
    let chunk = cleaned.len().div_ceil(max_columns);
    cleaned
        .chunks(chunk)
        .map(|part| part.iter().collect())
        .collect()
}

/// 背景中央へ AGO アイコンの透かしを敷く（素材が無ければ何もしない）。
fn apply_watermark(img: &mut image::RgbaImage, tint: (u8, u8, u8)) {
    let Ok(icon) = image::open("web/public/img/nomal.png") else {
        return;
    };
    let gray = icon.to_luma8();
    let resized = image::imageops::resize(&gray, 680, 680, image::imageops::FilterType::Lanczos3);
    let ox = OMIKUJI_W / 2 - 340;
    let oy = OMIKUJI_H / 2 - 340;
    for (x, y, pixel) in resized.enumerate_pixels() {
        let alpha = pixel.0[0] as f32 / 255.0 * 0.15;
        let px = ox + x as i32;
        let py = oy + y as i32;
        if px < 0 || py < 0 || px >= OMIKUJI_W || py >= OMIKUJI_H {
            continue;
        }
        let base = img.get_pixel(px as u32, py as u32).0;
        img.put_pixel(
            px as u32,
            py as u32,
            image::Rgba([
                (base[0] as f32 * (1.0 - alpha) + tint.0 as f32 * alpha) as u8,
                (base[1] as f32 * (1.0 - alpha) + tint.1 as f32 * alpha) as u8,
                (base[2] as f32 * (1.0 - alpha) + tint.2 as f32 * alpha) as u8,
                255,
            ]),
        );
    }
}

/// 土台（紙・透かし・ink 色の要素）を描く。
fn draw_omikuji_base(
    fortune: &Fortune,
    theme: &OmikujiTheme,
    font: &crate::shared::image::TextFont,
) -> image::RgbaImage {
    use crate::shared::image::{draw_text_centered, new_canvas, rgba};
    let ink = rgba(theme.ink);
    let mut img = new_canvas(OMIKUJI_W as u32, OMIKUJI_H as u32, theme.paper);
    apply_watermark(&mut img, theme.watermark_tint);
    draw_text_centered(
        &mut img,
        OMIKUJI_W / 2,
        148,
        &format!("第{}番", kanji_number(fortune.number)),
        font,
        62.0,
        ink,
    );
    let rank_size = if fortune.rank.chars().count() <= 2 {
        168.0
    } else {
        148.0
    };
    draw_text_centered(
        &mut img,
        OMIKUJI_W / 2,
        308,
        &fortune.rank,
        font,
        rank_size,
        ink,
    );
    // 和歌（右2列）と総合（最大3列）。
    draw_vertical(&mut img, font, 796, 452, &fortune.waka.0, 40.0, 46, ink);
    draw_vertical(&mut img, font, 704, 452, &fortune.waka.1, 40.0, 46, ink);
    for (i, column) in split_columns(&fortune.summary, 3).iter().enumerate() {
        draw_vertical(
            &mut img,
            font,
            566 - i as i32 * 68,
            452,
            column,
            31.0,
            38,
            ink,
        );
    }
    // 項目別運勢の本文（右から左へ）。
    for (i, (_name, text)) in fortune.items.iter().enumerate() {
        draw_vertical(
            &mut img,
            font,
            828 - i as i32 * 80,
            1276 + 100,
            text,
            29.0,
            34,
            ink,
        );
    }
    img
}

/// 差し色レイヤー（枠・見出し・区切り線・項目見出し・フッター）を
/// 白で描いた透明レイヤー。色は合成時に付ける。
fn draw_omikuji_accent_layer(
    fortune: &Fortune,
    theme: &OmikujiTheme,
    font: &crate::shared::image::TextFont,
) -> image::RgbaImage {
    use crate::shared::image::{draw_filled_rect_box, draw_line, draw_text, draw_text_centered};
    let white = image::Rgba([255, 255, 255, 255]);
    let mut layer = image::RgbaImage::new(OMIKUJI_W as u32, OMIKUJI_H as u32);
    // 二重枠。
    for (inset, width) in [(26, theme.frame_outer_w), (46, theme.frame_inner_w)] {
        let edge_x = OMIKUJI_W - inset;
        let edge_y = OMIKUJI_H - inset;
        draw_filled_rect_box(&mut layer, inset, inset, edge_x, inset + width - 1, white);
        draw_filled_rect_box(&mut layer, inset, edge_y - width + 1, edge_x, edge_y, white);
        draw_filled_rect_box(&mut layer, inset, inset, inset + width - 1, edge_y, white);
        draw_filled_rect_box(&mut layer, edge_x - width + 1, inset, edge_x, edge_y, white);
    }
    draw_text_centered(
        &mut layer,
        OMIKUJI_W / 2,
        84,
        theme.header,
        font,
        30.0,
        white,
    );
    for y in [196, 412, 1236] {
        draw_line(&mut layer, 70, y, OMIKUJI_W - 70, y, white, 3);
        draw_line(&mut layer, 70, y + 8, OMIKUJI_W - 70, y + 8, white, 1);
    }
    for (i, (name, _text)) in fortune.items.iter().enumerate() {
        draw_vertical(
            &mut layer,
            font,
            828 - i as i32 * 80,
            1276,
            name,
            36.0,
            45,
            white,
        );
    }
    draw_text(
        &mut layer,
        58,
        OMIKUJI_H - 46 - 22 - 13,
        "AGO",
        font,
        26.0,
        white,
    );
    layer
}

/// 土台へ差し色レイヤーを accent 色で合成する。
fn compose_omikuji(
    base: &image::RgbaImage,
    layer: &image::RgbaImage,
    accent: (u8, u8, u8),
) -> image::RgbaImage {
    let mut img = base.clone();
    for (x, y, pixel) in layer.enumerate_pixels() {
        let alpha = pixel.0[3] as f32 / 255.0;
        if alpha <= 0.0 {
            continue;
        }
        let base_pixel = img.get_pixel(x, y).0;
        img.put_pixel(
            x,
            y,
            image::Rgba([
                (base_pixel[0] as f32 * (1.0 - alpha) + accent.0 as f32 * alpha) as u8,
                (base_pixel[1] as f32 * (1.0 - alpha) + accent.1 as f32 * alpha) as u8,
                (base_pixel[2] as f32 * (1.0 - alpha) + accent.2 as f32 * alpha) as u8,
                255,
            ]),
        );
    }
    img
}

/// 投稿用に (画像バイト列, ファイル名) を返す（render_omikuji_image）。
/// ゲーミングだけ GIF。フォントが無ければ None。
pub fn render_omikuji_image(fortune: &Fortune) -> Option<(Vec<u8>, &'static str)> {
    let font = omikuji_font()?;
    let theme = omikuji_theme(&fortune.format);
    let base = draw_omikuji_base(fortune, &theme, &font);
    let layer = draw_omikuji_accent_layer(fortune, &theme, &font);
    if fortune.format == "gaming" {
        // 枠の差し色だけ色相を回す16フレーム GIF（1周 1.6 秒）。
        let mut bytes: Vec<u8> = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
            encoder
                .set_repeat(image::codecs::gif::Repeat::Infinite)
                .ok()?;
            for i in 0..16 {
                let frame_img = compose_omikuji(&base, &layer, rainbow_color(i as f32 / 16.0));
                let delay = image::Delay::from_numer_denom_ms(100, 1);
                let frame = image::Frame::from_parts(frame_img, 0, 0, delay);
                encoder.encode_frame(frame).ok()?;
            }
        }
        Some((bytes, "omikuji.gif"))
    } else {
        let img = compose_omikuji(&base, &layer, theme.accent);
        Some((crate::shared::image::to_png_bytes(&img), "omikuji.png"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kanji_number_matches_python() {
        assert_eq!(kanji_number(1), "一");
        assert_eq!(kanji_number(9), "九");
        assert_eq!(kanji_number(10), "十");
        assert_eq!(kanji_number(11), "十一");
        assert_eq!(kanji_number(23), "二十三");
        assert_eq!(kanji_number(40), "四十");
        assert_eq!(kanji_number(100), "百");
    }

    #[test]
    fn omikuji_png_dimensions_when_font_available() {
        let fortune = draw_for(111, 222, "2026-12-04");
        if let Some((bytes, filename)) = render_omikuji_image(&fortune) {
            assert_eq!(filename, "omikuji.png");
            let img = image::load_from_memory(&bytes).expect("png");
            assert_eq!((img.width(), img.height()), (920, 1980));
        }
    }

    #[test]
    fn civil_from_days_known_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(20_089), (2025, 1, 1));
        // うるう日
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
    }

    #[test]
    fn draw_is_deterministic_per_day() {
        let a = draw_for(111, 222, "2026-12-04");
        let b = draw_for(111, 222, "2026-12-04");
        assert_eq!(a, b);
        // 別日では（少なくとも番号・札構成のどこかが）変わり得るが、
        // 決定的であることだけを確認する
        let c = draw_for(111, 222, "2026-12-05");
        assert_eq!(c, draw_for(111, 222, "2026-12-05"));
    }

    #[test]
    fn cooldown_gate_follows_python() {
        let data = Data::new();
        // 初回は許可され、直後はクールダウンで不許可
        assert!(check_and_mark(&data, 1, 2));
        assert!(!check_and_mark(&data, 1, 2));
        // 別ユーザー・別ギルドは独立
        assert!(check_and_mark(&data, 1, 3));
        assert!(check_and_mark(&data, 2, 2));
        // 対象外ユーザーは常時許可
        let unlimited = crate::logic::general::omikuji::UNLIMITED_USER_IDS[0];
        assert!(check_and_mark(&data, 1, unlimited));
        assert!(check_and_mark(&data, 1, unlimited));
    }
}
