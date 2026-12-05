//! ランダム通話（saito マッチング）の Discord 配線。
//! 元: core/vc/saito.py（SaitoRelay）
//!
//! 仕組み: 全サーバー共通のマッチングキューを持ち、2サーバーが揃うと
//! 両方の VC を接続し、受信音声を相手サーバーへ中継する
//! （receive.rs の RelayTap → live.rs のライブフィード）。
//! テキストも相手サーバーのチャンネルへ中継する（handle_message）。
//!
//! 既知の差分:
//! - Python 版は Opus パケットをそのまま転送する。Rust 版は Songbird の
//!   復号済み PCM を GlobalAudioSource でミックスして転送する。
//! - 通話の再起動復旧は未配線。
//! - 「参加メンバーを表示」ボタン（押した人だけに見える参加者ボード）は
//!   コンポーネント応答の配線が要るため未実装。開始カード画像は送る。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, CreateAttachment, CreateEmbed, CreateMessage, GuildId};

use crate::features::game::board::load_board_font;
use crate::features::{Context, Data, Error};
use crate::logic::vc::globalvc::GlobalAudioSource;
use crate::logic::vc::match_image as match_card;
use crate::logic::vc::saito::{
    format_match_relay, pick_peer, prune_matching_queue, MatchLinks, QueueEntry,
};
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};
use crate::shared::image::{
    decode_image, draw_ellipse_outline_box, draw_filled_ellipse_box, draw_filled_polygon,
    draw_filled_rect_box, draw_line, draw_text, new_canvas, paste, resize_exact, rgba,
    to_png_bytes, TextFont,
};

use super::live::RelayTap;

/// マッチング全体の状態（Bot 全体で1つ）。
pub struct MatchState {
    pub queue: Vec<QueueEntry>,
    pub links: MatchLinks,
    /// ギルドごとのテキストチャンネル（カード投稿先）。
    pub text_channels: HashMap<u64, u64>,
    /// ギルドごとのボイスチャンネル（生存確認用）。
    pub voice_channels: HashMap<u64, u64>,
}

impl MatchState {
    pub fn new() -> Self {
        Self {
            queue: Vec::new(),
            links: MatchLinks::default(),
            text_channels: HashMap::new(),
            voice_channels: HashMap::new(),
        }
    }
}

impl Default for MatchState {
    fn default() -> Self {
        Self::new()
    }
}

/// ギルド名（キャッシュ参照、無ければ ID 表記）。
fn guild_name(ctx: &serenity::Context, guild_id: u64) -> String {
    ctx.cache
        .guild(GuildId::new(guild_id))
        .map(|g| g.name.clone())
        .unwrap_or_else(|| format!("サーバー {guild_id}"))
}

/// 通話開始カード画像（元: match_image.render_match_card）。
/// レイアウトは logic::vc::match_image の定数・計算に従う。
fn render_match_card_png(
    font: &TextFont,
    name_a: &str,
    name_b: &str,
    icon_a: Option<&[u8]>,
    icon_b: Option<&[u8]>,
    members_a: i64,
    members_b: i64,
) -> Vec<u8> {
    let mut img = new_canvas(
        match_card::CARD_W as u32,
        match_card::CARD_H as u32,
        match_card::BG,
    );
    // 上端のアクセント帯。
    draw_filled_rect_box(
        &mut img,
        0,
        0,
        match_card::CARD_W,
        10,
        rgba(match_card::ACCENT),
    );
    // タイトルとサブタイトル（中央寄せ）。
    let draw_centered =
        |img: &mut image::RgbaImage, y: i32, text: &str, size: i32, color: (u8, u8, u8)| {
            let width = font.text_width(text, size as f32);
            draw_text(
                img,
                ((match_card::CARD_W as f32 - width) / 2.0).round() as i32,
                y,
                text,
                font,
                size as f32,
                rgba(color),
            );
        };
    draw_centered(
        &mut img,
        30,
        match_card::TITLE,
        match_card::TITLE_FONT_SIZE,
        match_card::INK,
    );
    draw_centered(
        &mut img,
        88,
        match_card::SUBTITLE,
        match_card::SUBTITLE_FONT_SIZE,
        match_card::SUB,
    );
    let sides = [(name_a, icon_a, members_a), (name_b, icon_b, members_b)];
    for (index, (center, (name, icon, count))) in
        match_card::CENTERS.iter().zip(sides.iter()).enumerate()
    {
        let (cx, cy) = *center;
        let icon_img = circle_icon(font, *icon, name, match_card::SIDE_COLORS[index]);
        let (ox, oy) = match_card::icon_origin(*center);
        paste(&mut img, &icon_img, ox, oy);
        // 名前（収まるフォントサイズへ落とす）。
        let display_name = if name.is_empty() {
            "サーバー"
        } else {
            name
        };
        let name_size = match_card::fit_font_size(
            |size| font.text_width(display_name, size as f32).round() as i32,
            match_card::NAME_FONT_START,
            match_card::NAME_FONT_MIN,
            match_card::NAME_MAX_WIDTH,
        );
        let width = font.text_width(display_name, name_size as f32);
        draw_text(
            &mut img,
            (cx as f32 - width / 2.0).round() as i32,
            match_card::name_y(cy),
            display_name,
            font,
            name_size as f32,
            rgba(match_card::INK),
        );
        // 参加人数。
        let count_text = match_card::member_count_text(*count);
        let width = font.text_width(&count_text, match_card::COUNT_FONT_SIZE as f32);
        draw_text(
            &mut img,
            (cx as f32 - width / 2.0).round() as i32,
            match_card::count_y(cy),
            &count_text,
            font,
            match_card::COUNT_FONT_SIZE as f32,
            rgba(match_card::SUB),
        );
    }
    // 中央の双方向矢印。
    let cx = match_card::CARD_W / 2;
    for (dy, direction) in match_card::ARROW_ROWS {
        let y = 215 + dy;
        draw_line(
            &mut img,
            cx - match_card::ARROW_HALF_LEN,
            y,
            cx + match_card::ARROW_HALF_LEN,
            y,
            rgba(match_card::SUB),
            match_card::ARROW_WIDTH as u32,
        );
        let tip_x = if direction > 0 {
            cx + match_card::ARROW_HALF_LEN
        } else {
            cx - match_card::ARROW_HALF_LEN
        };
        let back = -match_card::ARROW_TIP_BACK * direction;
        draw_filled_polygon(
            &mut img,
            &[(tip_x, y), (tip_x + back, y - 11), (tip_x + back, y + 11)],
            rgba(match_card::SUB),
        );
    }
    to_png_bytes(&img)
}

/// サーバーアイコンを円形に切り抜く（元: match_image._circle_icon）。
/// 無ければ頭文字のプレースホルダ（側の色で塗る）。
fn circle_icon(
    font: &TextFont,
    icon_bytes: Option<&[u8]>,
    name: &str,
    color: (u8, u8, u8),
) -> image::RgbaImage {
    let size = match_card::ICON_SIZE;
    if let Some(decoded) = icon_bytes.and_then(decode_image) {
        let mut img = resize_exact(&decoded, size as u32, size as u32);
        // 円形マスク（外側を透明にする）。
        let center = (size as f64 - 1.0) / 2.0;
        let radius = size as f64 / 2.0;
        for y in 0..size {
            for x in 0..size {
                let dx = (x as f64 - center) / radius;
                let dy = (y as f64 - center) / radius;
                if dx * dx + dy * dy > 1.0 {
                    img.put_pixel(x as u32, y as u32, image::Rgba([0, 0, 0, 0]));
                }
            }
        }
        draw_ellipse_outline_box(&mut img, 0, 0, size - 1, size - 1, rgba((210, 214, 222)), 3);
        return img;
    }
    let mut img = image::RgbaImage::from_pixel(size as u32, size as u32, image::Rgba([0, 0, 0, 0]));
    draw_filled_ellipse_box(&mut img, 0, 0, size - 1, size - 1, rgba(color));
    let initial = match_card::placeholder_initial(name).to_string();
    let font_size = match_card::placeholder_font_size(size) as f32;
    let width = font.text_width(&initial, font_size);
    let height = font.line_height(font_size);
    draw_text(
        &mut img,
        ((size as f32 - width) / 2.0).round() as i32,
        ((size as f32 - height) / 2.0).round() as i32,
        &initial,
        font,
        font_size,
        image::Rgba([255, 255, 255, 255]),
    );
    img
}

/// サーバーアイコンの画像バイト列を取得する
/// （元: match_image.fetch_guild_icon_bytes）。失敗時は None。
async fn fetch_guild_icon_bytes(ctx: &serenity::Context, guild_id: u64) -> Option<Vec<u8>> {
    let url = ctx
        .cache
        .guild(GuildId::new(guild_id))
        .and_then(|guild| guild.icon_url())?;
    if !match_card::icon_url_acceptable(&url) {
        return None;
    }
    let transport = ReqwestTransport;
    let request = HttpRequest::get(url).timeout(std::time::Duration::from_secs(5));
    let response = transport.request(request).await.ok()?;
    if response.status == 200 && !response.body.is_empty() {
        Some(response.body)
    } else {
        None
    }
}

/// VC チャンネルの人間メンバー数（キャッシュ参照）。
fn human_member_count(ctx: &serenity::Context, guild_id: u64, channel_id: u64) -> i64 {
    let Some(guild) = ctx.cache.guild(GuildId::new(guild_id)) else {
        return 0;
    };
    guild
        .voice_states
        .values()
        .filter(|state| {
            state.channel_id == Some(ChannelId::new(channel_id))
                && state
                    .member
                    .as_ref()
                    .map(|member| !member.user.bot)
                    .unwrap_or(false)
        })
        .count() as i64
}

/// マッチ開始カードの PNG を用意する（元: saito.py の _announce_start の
/// 画像まわり）。フォントが無い等で失敗したら None（呼び出し側は
/// テキスト通知に落とす）。
async fn build_match_card(
    ctx: &serenity::Context,
    guild_a: u64,
    channel_a: u64,
    guild_b: u64,
    channel_b: u64,
) -> Option<Vec<u8>> {
    let font = load_board_font()?;
    let (icon_a, icon_b) = tokio::join!(
        fetch_guild_icon_bytes(ctx, guild_a),
        fetch_guild_icon_bytes(ctx, guild_b)
    );
    Some(render_match_card_png(
        &font,
        &guild_name(ctx, guild_a),
        &guild_name(ctx, guild_b),
        icon_a.as_deref(),
        icon_b.as_deref(),
        human_member_count(ctx, guild_a, channel_a),
        human_member_count(ctx, guild_b, channel_b),
    ))
}

/// そのギルドのボイスチャンネルに人がいるか（キャッシュ参照）。
fn guild_in_voice(ctx: &serenity::Context, state: &MatchState, guild_id: u64) -> bool {
    let Some(channel_id) = state.voice_channels.get(&guild_id).copied() else {
        return false;
    };
    ctx.cache
        .guild(GuildId::new(guild_id))
        .map(|guild| {
            guild
                .voice_states
                .values()
                .any(|vs| vs.channel_id == Some(ChannelId::new(channel_id)))
        })
        .unwrap_or(false)
}

/// 中継タップを登録する（src → dest）。
fn add_relay(data: &Data, src_guild: u64, dest_guild: u64) {
    let tap = Arc::new(RelayTap {
        dest_guild,
        dest_key: "relay".to_string(),
        mixer: Mutex::new(GlobalAudioSource::new()),
    });
    data.vc
        .relays
        .lock()
        .unwrap()
        .entry(src_guild)
        .or_default()
        .push(tap);
}

/// 2ギルド間の中継タップを両方向とも外す。
fn remove_relays(data: &Data, guild_a: u64, guild_b: u64) {
    let mut relays = data.vc.relays.lock().unwrap();
    for src in [guild_a, guild_b] {
        if let Some(taps) = relays.get_mut(&src) {
            taps.retain(|tap| tap.dest_guild != guild_a && tap.dest_guild != guild_b);
        }
    }
}

/// マッチング開始/参加（元: SaitoRelay の開始導線）。
pub async fn start_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let gid = guild_id.get();
    enum EarlyExit {
        Linked,
        Queued,
        None,
    }
    let early = {
        let state = ctx.data().vc.match_state.lock().unwrap();
        if state.links.is_linked(gid as i64) {
            EarlyExit::Linked
        } else if state.queue.iter().any(|e| e.guild_id == gid as i64) {
            EarlyExit::Queued
        } else {
            EarlyExit::None
        }
    };
    match early {
        EarlyExit::Linked => {
            ctx.send(
                poise::CreateReply::default()
                    .content("既にランダム通話中です。")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
        EarlyExit::Queued => {
            ctx.send(
                poise::CreateReply::default()
                    .content("既に相手を探しています。")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
        EarlyExit::None => {}
    }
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
    if let Err(message) = super::acquire_connection(
        ctx.serenity_context(),
        ctx.data(),
        gid,
        user_channel.get(),
        "match",
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await
    {
        ctx.say(message).await?;
        return Ok(());
    }

    // キューを掃除して相手を探す。
    let peer = {
        let mut state = ctx.data().vc.match_state.lock().unwrap();
        let liveness: HashMap<i64, bool> = state
            .queue
            .iter()
            .map(|e| {
                (
                    e.guild_id,
                    guild_in_voice(ctx.serenity_context(), &state, e.guild_id as u64),
                )
            })
            .collect();
        let refreshed: Vec<QueueEntry> = state
            .queue
            .iter()
            .map(|e| QueueEntry {
                guild_id: e.guild_id,
                in_voice: *liveness.get(&e.guild_id).unwrap_or(&false),
            })
            .collect();
        state.queue = prune_matching_queue(&refreshed, gid as i64);
        match pick_peer(&state.queue, gid as i64) {
            Some(index) => {
                let peer_entry = state.queue.remove(index);
                Some(peer_entry.guild_id as u64)
            }
            None => {
                state.queue.push(QueueEntry {
                    guild_id: gid as i64,
                    in_voice: true,
                });
                state.text_channels.insert(gid, ctx.channel_id().get());
                state.voice_channels.insert(gid, user_channel.get());
                None
            }
        }
    };

    let Some(peer_gid) = peer else {
        ctx.say("🔍 ランダム通話の相手を探しています…（他のサーバーで開始されるとつながります）")
            .await?;
        return Ok(());
    };

    // マッチ成立: リンク・中継・カード。
    let (peer_text, peer_voice) = {
        let mut state = ctx.data().vc.match_state.lock().unwrap();
        state.text_channels.insert(gid, ctx.channel_id().get());
        state.voice_channels.insert(gid, user_channel.get());
        let peer_text_id = state
            .text_channels
            .get(&peer_gid)
            .copied()
            .map(|c| c as i64);
        state.links.link(
            gid as i64,
            peer_gid as i64,
            Some(ctx.channel_id().get() as i64),
            peer_text_id,
        );
        (
            state.text_channels.get(&peer_gid).copied(),
            state.voice_channels.get(&peer_gid).copied(),
        )
    };
    let _ = peer_voice;
    super::live::start_feed(ctx.serenity_context(), &ctx.data().vc, gid, "relay").await;
    super::live::start_feed(ctx.serenity_context(), &ctx.data().vc, peer_gid, "relay").await;
    add_relay(ctx.data(), gid, peer_gid);
    add_relay(ctx.data(), peer_gid, gid);

    let my_name = guild_name(ctx.serenity_context(), gid);
    let peer_name = guild_name(ctx.serenity_context(), peer_gid);
    // 開始カード（相手サーバーのアイコン・名前・参加人数の画像）を
    // 両サーバーへ送る（元: _announce_start）。画像で失敗しても
    // 通話自体は続け、テキスト通知に落とす。
    let card = build_match_card(
        ctx.serenity_context(),
        gid,
        user_channel.get(),
        peer_gid,
        peer_voice.unwrap_or(0),
    )
    .await;
    match card {
        Some(png) => {
            let description = format!(
                "**{my_name}** ⇄ **{peer_name}**\n通話を開始しました。音楽や読み上げの音声も相手に届きます。\nこのチャンネルのチャットは、通話中だけ相手サーバーへ中継されます。"
            );
            let embed = CreateEmbed::new()
                .title("🎙️ ランダム通話")
                .color(0xFFFFFF)
                .description(description)
                .image("attachment://match_card.png");
            ctx.send(
                poise::CreateReply::default()
                    .embed(embed.clone())
                    .attachment(CreateAttachment::bytes(png.clone(), "match_card.png")),
            )
            .await?;
            if let Some(peer_text) = peer_text {
                let _ = ChannelId::new(peer_text)
                    .send_message(
                        ctx.serenity_context(),
                        CreateMessage::new()
                            .embed(embed)
                            .add_file(CreateAttachment::bytes(png, "match_card.png")),
                    )
                    .await;
            }
        }
        None => {
            ctx.say("🎙️ 通話を開始しました。").await?;
            if let Some(peer_text) = peer_text {
                let _ = ChannelId::new(peer_text)
                    .send_message(
                        ctx.serenity_context(),
                        CreateMessage::new().content("🎙️ 通話を開始しました。"),
                    )
                    .await;
            }
        }
    }
    Ok(())
}

/// マッチング終了/退出（元: SaitoRelay の終了導線）。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let gid = guild_id.get();
    let peer = {
        let mut state = ctx.data().vc.match_state.lock().unwrap();
        state.queue.retain(|e| e.guild_id != gid as i64);
        let peer = state.links.peer_of(gid as i64).map(|p| p as u64);
        state.links.forget(gid as i64);
        state.text_channels.remove(&gid);
        state.voice_channels.remove(&gid);
        peer
    };
    super::release_connection(ctx.serenity_context(), ctx.data(), gid, Some("match")).await;
    if let Some(peer_gid) = peer {
        remove_relays(ctx.data(), gid, peer_gid);
        super::live::stop_feed(&ctx.data().vc, gid, "relay");
        super::live::stop_feed(&ctx.data().vc, peer_gid, "relay");
        let peer_text = ctx
            .data()
            .vc
            .match_state
            .lock()
            .unwrap()
            .text_channels
            .get(&peer_gid)
            .copied();
        // 相手側も通話を終える。
        super::release_connection(ctx.serenity_context(), ctx.data(), peer_gid, Some("match"))
            .await;
        if let Some(peer_text) = peer_text {
            let _ = ChannelId::new(peer_text)
                .send_message(
                    ctx.serenity_context(),
                    serenity::CreateMessage::new()
                        .content("📞 相手サーバーがランダム通話を終了しました。"),
                )
                .await;
        }
        ctx.say("📞 ランダム通話を終了しました。").await?;
    } else {
        ctx.say("📞 ランダム通話の待機をやめました。").await?;
    }
    Ok(())
}

/// テキスト中継（元: 通話中チャット中継）。main.rs の Message フックから。
pub async fn handle_message(ctx: &serenity::Context, msg: &serenity::Message, data: &Data) {
    if msg.author.bot {
        return;
    }
    let Some(guild_id) = msg.guild_id else {
        return;
    };
    let dest = {
        let state = data.vc.match_state.lock().unwrap();
        state.links.chat_dest(msg.channel_id.get() as i64)
    };
    let Some(dest) = dest else {
        return;
    };
    let guild_name = guild_name(ctx, guild_id.get());
    let attachment_urls: Vec<&str> = msg.attachments.iter().map(|a| a.url.as_str()).collect();
    let text = format_match_relay(
        &msg.author.name,
        &guild_name,
        &msg.content,
        &attachment_urls,
    );
    let _ = ChannelId::new(dest as u64)
        .send_message(ctx, serenity::CreateMessage::new().content(text))
        .await;
}

/// /voice community（match）の振り分け。
pub async fn dispatch(ctx: Context<'_>, action: &str) -> Result<(), Error> {
    match action {
        "stop" => stop_impl(ctx).await,
        _ => start_impl(ctx).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_card_png_smoke() {
        // フォントが無い環境では skip（exp.rs の card_png_smoke と同じ探し方）。
        let font = load_board_font().or_else(|| {
            crate::shared::image::TextFont::load_first(&[
                std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
                std::path::Path::new("font.ttf"),
            ])
        });
        let Some(font) = font else { return };
        let png = render_match_card_png(&font, "サーバーA", "サーバーB", None, None, 3, 5);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (920, 400));
    }

    #[test]
    fn match_state_queue_and_links() {
        let mut state = MatchState::new();
        state.queue.push(QueueEntry {
            guild_id: 1,
            in_voice: true,
        });
        assert_eq!(pick_peer(&state.queue, 2), Some(0));
        state.links.link(1, 2, Some(10), Some(20));
        assert!(state.links.is_linked(1));
        assert_eq!(state.links.chat_dest(10), Some(20));
        // forget は片側分のみ解除する（ロジック側の仕様）。
        state.links.forget(1);
        assert!(!state.links.is_linked(1));
        state.links.forget(2);
        assert!(!state.links.is_linked(2));
    }
}
