//! 参加/退出メッセージ（welcome）の Discord 配線。
//! 元: core/support/server_assist/features/welcome.py
//!
//! 呼び出し形態は Python 版に合わせる:
//! - メンバー参加/退出イベントで、設定済みチャンネルへ Embed を送る。
//!   退出先が未設定なら参加チャンネルへフォールバック（ロジック側
//!   send_target）。Bot アカウントは対象外。
//! - 参加時かつ画像が有効な場合、ウェルカムカード画像（1000x360 PNG）を
//!   共有画像基盤（`shared::image`）で描いて添付する。
//!
//! アバター実画像は display_avatar の URL から取得して円形に
//! 合成する。取得できない場合は Python 版のアバター無し時
//! フォールバック（プレースホルダの円＋シルエット）で描く。
//! - フォントは Python 版と同じ候補順（assets/fonts 配下 → Noto CJK →
//!   DejaVu）で探す。見つからなければカードなしで Embed のみ送る。
//! - Python 版は 2 倍解像度で描いて縮小する（スーパーサンプリング）。
//!   Rust 版は等倍描画（image クレートに縮小品質の差はあるが、
//!   レイアウト・色・文面は同一）。

use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};
use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, CreateAllowedMentions, CreateAttachment, CreateEmbed, CreateEmbedAuthor,
    CreateEmbedFooter, CreateMessage, GuildId, Member, Timestamp, User,
};

use crate::features::{Data, Error};
use crate::logic::support::server_assist::welcome::{self, MessageKind, WelcomeSettings};
use crate::logic::support::server_assist::{format_template, TemplateGuild, TemplateMember};
use crate::shared::image::{draw_rounded_rect, draw_text, rgba, to_png_bytes, TextFont};

const COLOR: u32 = 0xFFFFFF;

/// フォント候補（Python 版 _FONT_CANDIDATES と同じ順序）。
/// 相対パスは Bot の作業ディレクトリ基準で解決される。
fn font_candidates() -> Vec<PathBuf> {
    vec![
        PathBuf::from("assets/fonts/MPLUSRounded1c-Regular.ttf"),
        PathBuf::from("assets/fonts/HachiMaruPop-Regular.ttf"),
        PathBuf::from("assets/fonts/font.ttf"),
        PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
    ]
}

/// カード用フォントを読む（見つからなければ None＝カードなし）。
fn load_card_font() -> Option<TextFont> {
    let owned = font_candidates();
    let candidates: Vec<&Path> = owned.iter().map(|p| p.as_path()).collect();
    TextFont::load_first(&candidates)
}

fn settings(data: &Data, guild_id: i64) -> WelcomeSettings {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    welcome::settings(&data.guild_settings.get_section(guild_id, welcome::KEY))
}

/// テンプレート展開用のメンバー情報（Python 版 format_template の入力）。
fn template_member(user: &User, member: Option<&Member>) -> TemplateMember {
    let display = super::display_name(user, member);
    TemplateMember {
        id: Some(user.id.get() as i64),
        mention: Some(format!("<@{}>", user.id.get())),
        display_name: Some(display.clone()),
        name: Some(display),
    }
}

/// 参加/退出 Embed の表示データ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WelcomeEmbedData {
    pub description: String,
    pub author_name: String,
    pub footer: String,
}

/// Embed の表示データ組み立て（Python 版 build_embed）。
/// description はテンプレート展開、footer はロジック側 footer_text。
pub fn embed_data(
    template: &str,
    member: &TemplateMember,
    guild_name: Option<&str>,
    member_count: Option<i64>,
    kind: MessageKind,
) -> WelcomeEmbedData {
    let guild = TemplateGuild {
        name: guild_name.map(str::to_string),
        member_count,
    };
    WelcomeEmbedData {
        description: format_template(template, member, &guild),
        author_name: format!(
            "{} さん",
            member.display_name.as_deref().unwrap_or_default()
        ),
        footer: welcome::footer_text(guild_name, kind, member_count),
    }
}

/// ウェルカムカード（1000x360 PNG）を描く（Python 版
/// render_welcome_card のレイアウト・テーマ色に合わせる）。
/// フォントが読めない場合は None。
///
/// アバター画像が無い場合は Python 版のアバター無し時と同じ
/// プレースホルダ（薄い円＋白シルエット）を描く。
pub fn render_card(
    font: &TextFont,
    display_name: &str,
    guild_name: &str,
    member_count: Option<i64>,
    theme_key: &str,
) -> Option<Vec<u8>> {
    render_card_with_avatar(
        font,
        display_name,
        guild_name,
        member_count,
        theme_key,
        None,
    )
}

/// ウェルカムカードを描く。avatar_bytes があれば実アバターを
/// 196x196 にリサイズして円形マスクで合成する（Python 版
/// render_welcome_card の avatar 合成相当）。
pub fn render_card_with_avatar(
    font: &TextFont,
    display_name: &str,
    guild_name: &str,
    member_count: Option<i64>,
    theme_key: &str,
    avatar_bytes: Option<&[u8]>,
) -> Option<Vec<u8>> {
    let theme = welcome::card_theme(theme_key);
    let w = welcome::CARD_W;
    let h = welcome::CARD_H;
    // 角の外は透過（Python 版は透明キャンバスに角丸を描く）
    let mut img = RgbaImage::new(w, h);
    draw_rounded_rect(
        &mut img,
        0,
        0,
        w,
        h,
        28,
        Some(rgba(theme.bg)),
        Some(rgba(theme.line)),
    );
    // アバター円（D=196、左端 56、中心 (154, 180)）＋外側のリング
    // （Python 版: リングは半径 D/2+8 の位置に幅4）
    let radius = 98i32;
    let (cx, cy) = (154i32, (h / 2) as i32);
    fill_circle(&mut img, cx, cy, radius, rgba((235, 238, 245)));
    let avatar = avatar_bytes.and_then(|bytes| {
        crate::shared::image::decode_image(bytes)
            .map(|image| crate::shared::image::resize_exact(&image, 196, 196))
    });
    match &avatar {
        Some(avatar) => {
            // 円形マスクで合成する（マスク外は下地のまま）。
            for (x, y, pixel) in avatar.enumerate_pixels() {
                let dx = x as i32 - radius;
                let dy = y as i32 - radius;
                if dx * dx + dy * dy <= radius * radius {
                    img.put_pixel(
                        (cx - radius + x as i32) as u32,
                        (cy - radius + y as i32) as u32,
                        *pixel,
                    );
                }
            }
        }
        None => draw_silhouette(&mut img, cx, cy, radius),
    }
    ring_circle(&mut img, cx, cy, radius + 10, 4, rgba(theme.ring));
    // テキスト（Python 版と同じ配置: TX=304、右端 944）
    let text_x = 304;
    let max_text_w = (1000 - 56 - text_x) as f32;
    let heading_size = fit_size(font, "WELCOME", 54.0, 28.0, max_text_w * 0.62);
    draw_text(
        &mut img,
        text_x,
        72,
        "WELCOME",
        font,
        heading_size,
        rgba(theme.accent),
    );
    let name = welcome::card_safe_name(display_name);
    let name_size = fit_size(font, &name, 64.0, 30.0, max_text_w);
    draw_text(
        &mut img,
        text_x,
        148,
        &name,
        font,
        name_size,
        rgba(theme.ink),
    );
    let sub = welcome::card_sub_text(guild_name, member_count);
    let sub_size = fit_size(font, &sub, 30.0, 20.0, max_text_w);
    draw_text(
        &mut img,
        text_x,
        248,
        &sub,
        font,
        sub_size,
        rgba(theme.mute),
    );
    let png = to_png_bytes(&img);
    if png.is_empty() {
        None
    } else {
        Some(png)
    }
}

/// Python 版のフォント縮小ループ（幅が収まるまで 2px ずつ下げる）。
fn fit_size(font: &TextFont, text: &str, start: f32, min: f32, max_w: f32) -> f32 {
    let mut size = start;
    while size > min && font.text_width(text, size) > max_w {
        size -= 2.0;
    }
    size
}

fn fill_circle(img: &mut RgbaImage, cx: i32, cy: i32, radius: i32, color: Rgba<u8>) {
    for y in (cy - radius)..=(cy + radius) {
        for x in (cx - radius)..=(cx + radius) {
            let dx = x - cx;
            let dy = y - cy;
            if dx * dx + dy * dy <= radius * radius
                && x >= 0
                && y >= 0
                && (x as u32) < img.width()
                && (y as u32) < img.height()
            {
                img.put_pixel(x as u32, y as u32, color);
            }
        }
    }
}

fn ring_circle(img: &mut RgbaImage, cx: i32, cy: i32, radius: i32, width: i32, color: Rgba<u8>) {
    let outer = radius + width / 2;
    let inner = radius - width / 2;
    for y in (cy - outer)..=(cy + outer) {
        for x in (cx - outer)..=(cx + outer) {
            let dx = x - cx;
            let dy = y - cy;
            let d2 = dx * dx + dy * dy;
            if d2 <= outer * outer
                && d2 >= inner * inner
                && x >= 0
                && y >= 0
                && (x as u32) < img.width()
                && (y as u32) < img.height()
            {
                img.put_pixel(x as u32, y as u32, color);
            }
        }
    }
}

/// 楕円を塗る（clip があればその円の内側だけ）。
fn fill_ellipse(
    img: &mut RgbaImage,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    color: Rgba<u8>,
    clip: Option<(i32, i32, i32)>,
) {
    let x0 = (cx - rx).floor() as i32;
    let x1 = (cx + rx).ceil() as i32;
    let y0 = (cy - ry).floor() as i32;
    let y1 = (cy + ry).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let nx = (x as f32 - cx) / rx;
            let ny = (y as f32 - cy) / ry;
            if nx * nx + ny * ny > 1.0 {
                continue;
            }
            if let Some((ccx, ccy, cr)) = clip {
                let dx = x - ccx;
                let dy = y - ccy;
                if dx * dx + dy * dy > cr * cr {
                    continue;
                }
            }
            if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
                img.put_pixel(x as u32, y as u32, color);
            }
        }
    }
}

/// アバター無し時のシルエット（Python 版フォールバックと同じ楕円）。
/// 頭: アバター局所 [0.34D, 0.20D]-[0.66D, 0.52D]、
/// 肩: [0.18D, 0.58D]-[0.82D, 1.15D]（円マスクで切り取る）。
fn draw_silhouette(img: &mut RgbaImage, cx: i32, cy: i32, radius: i32) {
    let white = Rgba([255, 255, 255, 255]);
    let d = (radius * 2) as f32;
    let top = (cy - radius) as f32;
    fill_ellipse(
        img,
        cx as f32,
        top + d * 0.36,
        d * 0.16,
        d * 0.16,
        white,
        None,
    );
    fill_ellipse(
        img,
        cx as f32,
        top + d * 0.865,
        d * 0.32,
        d * 0.285,
        white,
        Some((cx, cy, radius)),
    );
}

/// アバター画像を取得する（失敗時は None）。
async fn fetch_avatar_bytes(url: &str) -> Option<Vec<u8>> {
    use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};
    let transport = ReqwestTransport;
    let request = HttpRequest::get(url).timeout(std::time::Duration::from_secs(10));
    let response = transport.request(request).await.ok()?;
    if response.status == 200 && !response.body.is_empty() {
        Some(response.body)
    } else {
        None
    }
}

/// 参加/退出メッセージの送信本体（Python 版 _send）。
/// 送信したら true。
async fn send(
    http: &serenity::Context,
    guild_id: GuildId,
    user: &User,
    member: Option<&Member>,
    kind: MessageKind,
    current: &WelcomeSettings,
) -> Result<bool, Error> {
    let (channel_id, template) = welcome::send_target(current, kind);
    let Some(channel_id) = channel_id else {
        return Ok(false);
    };
    let channel = ChannelId::new(channel_id as u64);
    // ギルド名とメンバー数（概数）。取れなければ無しで続行する。
    let (guild_name, member_count) = match guild_id.to_partial_guild(http).await {
        Ok(partial) => (
            Some(partial.name.clone()),
            partial.approximate_member_count.map(|c| c as i64),
        ),
        Err(_) => (None, None),
    };
    let template_member = template_member(user, member);
    let parts = embed_data(
        template,
        &template_member,
        guild_name.as_deref(),
        member_count,
        kind,
    );
    let mut author = CreateEmbedAuthor::new(parts.author_name);
    if let Some(url) = user.avatar_url() {
        author = author.icon_url(url);
    }
    let embed = CreateEmbed::new()
        .description(parts.description)
        .color(COLOR)
        .author(author)
        .footer(CreateEmbedFooter::new(parts.footer))
        .timestamp(Timestamp::now());

    // 参加時の画像カード（welcome_image_enabled のときだけ）
    let mut files: Vec<CreateAttachment> = Vec::new();
    let mut embed = embed;
    if kind == MessageKind::Welcome && current.welcome_image_enabled {
        if let Some(font) = load_card_font() {
            // display_avatar（ギルドアバター優先）の実画像を取得する。
            let avatar_url = member
                .map(|member| member.face())
                .unwrap_or_else(|| user.face());
            let avatar_bytes = fetch_avatar_bytes(&avatar_url).await;
            if let Some(png) = render_card_with_avatar(
                &font,
                template_member.display_name.as_deref().unwrap_or_default(),
                guild_name.as_deref().unwrap_or_default(),
                member_count,
                &current.welcome_image_theme,
                avatar_bytes.as_deref(),
            ) {
                files.push(CreateAttachment::bytes(png, "welcome.png"));
                embed = embed.attachment("welcome.png");
            }
        }
    }

    let mentions = CreateAllowedMentions::new()
        .everyone(false)
        .all_roles(false)
        .all_users(true);
    let mut message = CreateMessage::new().embed(embed).allowed_mentions(mentions);
    if !files.is_empty() {
        message = message.add_files(files);
    }
    match channel.send_message(http, message).await {
        Ok(_) => Ok(true),
        Err(error) => {
            tracing::warn!(
                "参加/退出メッセージを送信できませんでした: guild={} channel={channel_id}: {error}",
                guild_id.get()
            );
            Ok(false)
        }
    }
}

/// メンバー参加（Python 版 on_member_join）。
pub async fn handle_member_join(
    http: &serenity::Context,
    data: &Data,
    member: &Member,
) -> Result<(), Error> {
    if member.user.bot {
        return Ok(());
    }
    let guild_id = member.guild_id;
    let current = settings(data, guild_id.get() as i64);
    if !welcome::should_notify(&current, MessageKind::Welcome, false) {
        return Ok(());
    }
    send(
        http,
        guild_id,
        &member.user,
        Some(member),
        MessageKind::Welcome,
        &current,
    )
    .await?;
    Ok(())
}

/// 設定画面の「テスト送信」（Python 版 SettingsView のテスト送信）。
/// 参加メッセージを押したメンバー宛てに送る。送信できたら true。
pub async fn send_test(
    http: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    member: &Member,
) -> Result<bool, Error> {
    let current = settings(data, guild_id.get() as i64);
    send(
        http,
        guild_id,
        &member.user,
        Some(member),
        MessageKind::Welcome,
        &current,
    )
    .await
}

/// メンバー退出（Python 版 on_member_remove）。
/// member_data_if_available が無い場合はニックなしで処理する。
pub async fn handle_member_remove(
    http: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    user: &User,
    member: Option<&Member>,
) -> Result<(), Error> {
    if user.bot {
        return Ok(());
    }
    let current = settings(data, guild_id.get() as i64);
    if !welcome::should_notify(&current, MessageKind::Goodbye, false) {
        return Ok(());
    }
    send(http, guild_id, user, member, MessageKind::Goodbye, &current).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(display: &str) -> TemplateMember {
        TemplateMember {
            id: Some(42),
            mention: Some("<@42>".into()),
            display_name: Some(display.into()),
            name: Some(display.into()),
        }
    }

    #[test]
    fn embed_data_expands_template() {
        let data = embed_data(
            welcome::DEFAULT_WELCOME,
            &member("たろう"),
            Some("テスト鯖"),
            Some(128),
            MessageKind::Welcome,
        );
        assert_eq!(data.description, "**<@42>** さん、テスト鯖 へようこそ！");
        assert_eq!(data.author_name, "たろう さん");
        assert_eq!(data.footer, "テスト鯖 • 参加 • 128人");
    }

    #[test]
    fn embed_data_goodbye_footer() {
        let data = embed_data(
            welcome::DEFAULT_GOODBYE,
            &member("はなこ"),
            None,
            None,
            MessageKind::Goodbye,
        );
        assert_eq!(data.description, "**はなこ** さんが退出しました。");
        // ギルド名が取れない場合はロジック側の既定「サーバー」になる
        assert_eq!(data.footer, "サーバー • 退出");
    }

    #[test]
    fn card_renders_png_with_test_font() {
        let font = TextFont::load(Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"))
            .expect("テスト用フォントが読めること");
        let png = render_card(&font, "たろう", "テストサーバー", Some(128), "white")
            .expect("カードが生成できること");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        // テーマを変えても生成できる
        let png2 = render_card(&font, "mem", "g", None, "dark").unwrap();
        assert_eq!(&png2[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn card_composites_avatar_image() {
        let font = TextFont::load(Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"))
            .expect("テスト用フォントが読めること");
        // 真っ赤なアバター画像を用意し、中心ピクセルが赤になることを見る。
        let avatar = RgbaImage::from_pixel(8, 8, Rgba([200, 30, 30, 255]));
        let avatar_png = crate::shared::image::to_png_bytes(&avatar);
        let png = render_card_with_avatar(
            &font,
            "たろう",
            "テストサーバー",
            Some(128),
            "white",
            Some(&avatar_png),
        )
        .expect("カードが生成できること");
        let img = image::load_from_memory(&png).expect("png").to_rgba8();
        let center = img.get_pixel(154, 180).0;
        assert_eq!(center, [200, 30, 30, 255]);
    }

    #[test]
    fn font_candidates_start_with_bundled_assets() {
        let candidates = font_candidates();
        assert!(candidates[0].ends_with("assets/fonts/MPLUSRounded1c-Regular.ttf"));
        assert!(candidates[1].ends_with("assets/fonts/HachiMaruPop-Regular.ttf"));
    }
}
