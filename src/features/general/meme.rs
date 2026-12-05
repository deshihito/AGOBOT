//! meme 作成（画像＋上下テキスト）の Discord 配線。
//! 元: core/general/meme.py（MemeMixin._meme_panel_texts_done /
//!     _meme_wait_for_image / _meme_build_file / meme_context、
//!     MemeTextModal / MemeCancelView、render_meme_png）+
//!     core/general/attachment_wait.py（wait_for_attachment）+
//!     core/general/entry.py の meme_help 分岐。
//!
//! 呼び出し形態は Python 版に合わせる:
//! - /general パネル dispatch 値 "meme_create" から open_panel で
//!   上/下テキストのモーダルを開き、送信後に同じチャンネルで
//!   ベース画像の投稿を最大 120 秒待つ（キャンセルボタン付き）。
//! - dispatch 値 "meme_help" は open_help_panel が使い方 Embed を返す。
//! - 右クリックメニュー「meme画像にする」(meme_context) は、対象
//!   メッセージの 添付画像 → embed 画像 → 投稿者のアバター の順で
//!   ベース画像を決めてから同じモーダルを開く。アバターを使う場合
//!   のみ MIQ の引用拒否を適用する。
//! - 描画は shared/image 基盤（TextFont / draw_text）で行い、
//!   レイアウト数値・テキスト整形・フォント選択はロジック層
//!   （logic::general::meme）を使う。
//!
//! Python 版との主な差分:
//! - guild の filesize_limit は serenity に無いため常に None 扱い
//!   （上限は meme 側の 8MB。miq 配線と同じ方針）。
//! - レンダリングの同時実行制限 (_levelup_sem) は設けていない
//!   （miq 配線と同じ）。
//! - フォントが1つも見つからない場合は Python 版の load_default
//!   フォールバックが無く、生成エラーとして返す。

use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, CreateActionRow, CreateAllowedMentions, CreateAttachment, CreateButton,
    CreateEmbed, CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage, CreateModal, EditMessage, InputTextStyle, Message,
};

use crate::features::game::lobby::respond_ephemeral;
use crate::features::game::party::{modal_field, prompt_modal, respond_modal_ephemeral};
use crate::features::{Context, Data, Error};
use crate::logic::general::attachment_wait::WaitOutcome;
use crate::logic::general::meme::{
    meme_font_path, meme_image_attachment_index, meme_layout, meme_size_limit, prepare_meme_texts,
    validate_modal_texts, FontEntry, MemeAttachment, MemeLayout, ERR_NO_IMAGE, MEME_MAX_TEXT,
    MEME_WAIT_TIMEOUT,
};
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};
use crate::shared::image::{draw_text, to_png_bytes, TextFont};

/// 待ち受けメッセージのキャンセルボタンの custom_id。
const CANCEL_CUSTOM_ID: &str = "meme:cancel";
/// テキスト入力モーダルの custom_id。
const MODAL_CUSTOM_ID: &str = "meme:texts";
/// ベース画像の取得上限の実効値（guild 上限が無いため meme 側上限）。
fn size_limit() -> i64 {
    meme_size_limit(None)
}

// ------------------------------------------------------------
// 実行時状態 (Data.meme)
// ------------------------------------------------------------

/// meme 配線の実行時状態（Python 版 Cog の _meme_waits）。
#[derive(Default)]
pub struct MemeFeature {
    /// 画像待ち中の (チャンネル ID, ユーザー ID)。
    pub waits: HashSet<(u64, u64)>,
}

impl MemeFeature {
    pub fn new() -> Self {
        Self::default()
    }
}

// ------------------------------------------------------------
// HTTP 取得（添付 / embed 画像 / アバター）
// ------------------------------------------------------------

/// URL からバイト列を取得する（_meme_fetch_url_image と添付読み取りの
/// 共通形）。200 以外・上限超過・通信失敗は None。
/// 通信は shared::http の ReqwestTransport 経由。
async fn fetch_bytes(url: &str, limit: i64) -> Option<Vec<u8>> {
    let req = HttpRequest::get(url).timeout(Duration::from_secs(10));
    let resp = ReqwestTransport.request(req).await.ok()?;
    if resp.status != 200 {
        return None;
    }
    if let Some(len) = resp.header("Content-Length") {
        if len.parse::<i64>().map(|v| v > limit).unwrap_or(false) {
            return None;
        }
    }
    if resp.body.len() as i64 > limit {
        return None;
    }
    Some(resp.body)
}

// ------------------------------------------------------------
// 添付待ち（attachment_wait.py の配線版。fast_html と同型）
// ------------------------------------------------------------

/// メッセージの添付に画像らしいものが1つでもあるか（check 関数）。
fn has_image_attachment(msg: &Message) -> bool {
    let infos: Vec<MemeAttachment> = msg
        .attachments
        .iter()
        .map(|att| MemeAttachment {
            content_type: att.content_type.clone(),
            filename: att.filename.clone(),
        })
        .collect();
    meme_image_attachment_index(&infos).is_some()
}

/// 待ち受けメッセージへの返信（mention_author=False 相当）。
async fn reply_text(http: &serenity::Context, msg: &Message, content: &str) {
    let _ = msg
        .channel_id
        .send_message(
            http,
            CreateMessage::new()
                .content(content)
                .reference_message(msg)
                .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await;
}

/// 待ち受けメッセージへのファイル返信（mention_author=False 相当）。
async fn reply_file(http: &serenity::Context, msg: &Message, bytes: Vec<u8>, filename: &str) {
    let _ = msg
        .channel_id
        .send_message(
            http,
            CreateMessage::new()
                .reference_message(msg)
                .allowed_mentions(CreateAllowedMentions::new())
                .add_file(CreateAttachment::bytes(bytes, filename.to_string())),
        )
        .await;
}

/// 待ち受けメッセージの文面差し替え（edit_original_response_quietly 相当）。
async fn edit_prompt(http: &serenity::Context, prompt: &Message, content: &str) {
    let _ = prompt
        .channel_id
        .edit_message(
            http,
            prompt.id,
            EditMessage::new().content(content).components(Vec::new()),
        )
        .await;
}

/// 投稿待ちの結果。
enum PostWait {
    Message(Box<Message>),
    Cancelled,
    TimedOut,
}

/// メッセージ受信とキャンセルボタンを競合させる
/// （wait_for_attachment の配線版）。
#[allow(clippy::too_many_arguments)]
async fn wait_for_post(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    prompt: &Message,
    owner: u64,
    channel_id: serenity::ChannelId,
    timeout: Duration,
    cancel_custom_id: &str,
    cancel_text: &str,
    pick: fn(&Message) -> bool,
) -> PostWait {
    let mut messages = serenity::collector::MessageCollector::new(shard)
        .author_id(serenity::UserId::new(owner))
        .channel_id(channel_id)
        .timeout(timeout + Duration::from_secs(30))
        .filter(pick)
        .stream();
    let mut actions = prompt
        .await_component_interactions(shard)
        .timeout(timeout + Duration::from_secs(30))
        .stream();
    let sleep = tokio::time::sleep(timeout);
    tokio::pin!(sleep);
    loop {
        tokio::select! {
            biased;
            _ = &mut sleep => return PostWait::TimedOut,
            Some(interaction) = actions.next() => {
                if interaction.user.id.get() != owner {
                    let _ = respond_ephemeral(http, &interaction, "これは他の人のパネルです。").await;
                    continue;
                }
                if interaction.data.custom_id != cancel_custom_id {
                    continue;
                }
                let _ = interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content(cancel_text)
                                .components(Vec::new()),
                        ),
                    )
                    .await;
                return PostWait::Cancelled;
            }
            Some(msg) = messages.next() => return PostWait::Message(Box::new(msg)),
            else => return PostWait::TimedOut,
        }
    }
}

fn to_wait_outcome(wait: &PostWait) -> WaitOutcome {
    match wait {
        PostWait::Message(_) => WaitOutcome::Message,
        PostWait::Cancelled => WaitOutcome::Cancel,
        PostWait::TimedOut => WaitOutcome::Timeout,
    }
}

// ------------------------------------------------------------
// フォント解決 (_meme_font_for / _meme_font_path)
// ------------------------------------------------------------

/// ユーザーの MIQ フォント設定があればそれを、無ければ meme 用の
/// 太めフォントを返す（_meme_font_for）。
fn meme_font_for(data: &Data, user_id: u64) -> Option<String> {
    let prefs = data.miq.lock().unwrap().store.prefs(user_id);
    let options = super::miq::available_fonts();
    if let Some(font_key) = &prefs.font {
        if let Some(found) = options.iter().find(|opt| &opt.key == font_key) {
            if let Some(path) = &found.path {
                return Some(path.clone());
            }
        }
    }
    let entries: Vec<FontEntry> = options
        .iter()
        .map(|opt| FontEntry {
            key: opt.key.clone(),
            label: opt.label.clone(),
            path: opt.path.clone(),
        })
        .collect();
    let bold_path = "assets/fonts/MPLUSRounded1c-Bold.ttf";
    let bold_file = if Path::new(bold_path).exists() {
        Some(bold_path)
    } else {
        None
    };
    meme_font_path(&entries, bold_file)
}

// ------------------------------------------------------------
// 描画 (render_meme_png)
// ------------------------------------------------------------

/// 行頭禁則文字（Python 版 _MIQ_NO_LINE_START）。
const NO_LINE_START: &str =
    "。、，．,.!?！？」』）)］]｝}ー々ゝゞぁぃぅぇぉっゃゅょァィゥェォッャュョ…・:;：；";

/// 幅測り関数を差し替えられる折り返し（Python 版 _miq_wrap の移植）。
/// 日本語は文字単位、英数字は単語単位を優先し、行頭禁則つき。
fn wrap_with_width(text: &str, max_w: f32, width: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for ch in para.chars() {
            let test = format!("{line}{ch}");
            if line.is_empty() || width(&test) <= max_w {
                line = test;
                continue;
            }
            if NO_LINE_START.contains(ch) && line.chars().count() > 1 {
                // 行頭禁則: 直前の1文字ごと次の行へ送る。
                let mut chars: Vec<char> = line.chars().collect();
                let last = chars.pop().unwrap_or_default();
                let head: String = chars.iter().collect::<String>().trim_end().to_string();
                lines.push(head);
                line = format!("{last}{ch}");
                continue;
            }
            let prev = line.chars().last().unwrap_or_default();
            if ch.is_ascii_alphanumeric() && prev.is_ascii_alphanumeric() && line.contains(' ') {
                // 英単語優先: 最後のスペースで割って単語を次行へ送る。
                let split = line.rfind(' ').unwrap_or(0);
                let head = line[..split].trim_end().to_string();
                let tail = line[split + 1..].to_string();
                lines.push(head);
                line = format!("{tail}{ch}");
            } else {
                lines.push(line.trim_end().to_string());
                line = if ch.is_whitespace() {
                    String::new()
                } else {
                    ch.to_string()
                };
            }
        }
        lines.push(line.trim_end().to_string());
    }
    lines
}

/// 縁取りのオフセット列（中心を除く円内）。
fn stroke_offsets(sw: i64) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    for dy in -sw..=sw {
        for dx in -sw..=sw {
            if (dx, dy) != (0, 0) && dx * dx + dy * dy <= sw * sw {
                out.push((dx, dy));
            }
        }
    }
    out
}

/// meme の1ブロックを領域に収めるフォントサイズと折り返しを返す
/// （_meme_fit）。戻り値は (行列, 行高, サイズ)。
fn fit_block(
    font: &TextFont,
    text: &str,
    max_w: i64,
    max_h: i64,
    max_size: i64,
) -> (Vec<String>, i64, i64) {
    let mut size = max_size;
    let mut lines;
    let mut lh;
    loop {
        lines = wrap_with_width(text, max_w as f32, &|s| font.text_width(s, size as f32));
        lh = (size as f64 * 1.3) as i64;
        if (lines.len() as i64) * lh <= max_h || size <= 12 {
            break;
        }
        size -= 2;
    }
    let max_lines = (max_h / lh).max(1);
    if lines.len() as i64 > max_lines {
        lines.truncate(max_lines as usize);
        if let Some(last) = lines.last_mut() {
            while !last.is_empty()
                && font.text_width(&format!("{last}…"), size as f32) > max_w as f32
            {
                last.pop();
            }
            last.push('…');
        }
    }
    (lines, lh, size)
}

/// 1ブロック（上 or 下）を白文字+黒の太縁取りで描く。
fn draw_block(
    img: &mut image::RgbaImage,
    font: &TextFont,
    text: &str,
    at_top: bool,
    layout: &MemeLayout,
) {
    let (lines, lh, size) = fit_block(
        font,
        text,
        layout.max_text_width,
        layout.band_height,
        layout.max_font_size,
    );
    let block_h = lines.len() as i64 * lh;
    let mut y = if at_top {
        layout.margin_y
    } else {
        layout.height - layout.margin_y - block_h
    };
    let sw = (size / 9).max(2);
    let offsets = stroke_offsets(sw);
    let white = image::Rgba([255, 255, 255, 255]);
    let black = image::Rgba([0, 0, 0, 255]);
    for line in &lines {
        if !line.is_empty() {
            let w = font.text_width(line, size as f32);
            let x = ((layout.width as f32 - w) / 2.0) as i32;
            for (dx, dy) in &offsets {
                draw_text(
                    img,
                    x + *dx as i32,
                    y as i32 + *dy as i32,
                    line,
                    font,
                    size as f32,
                    black,
                );
            }
            draw_text(img, x, y as i32, line, font, size as f32, white);
        }
        y += lh;
    }
}

/// ベース画像に上下テキストを描いた meme 画像 (PNG) を返す
/// （render_meme_png）。GIF アニメは1フレーム目を使う。
/// エラーはユーザーに見せてよい文面。
pub fn render_meme_png(
    image_bytes: &[u8],
    top_text: &str,
    bottom_text: &str,
    font_path: Option<&str>,
) -> Result<Vec<u8>, String> {
    let (top, bottom) = prepare_meme_texts(top_text, bottom_text).map_err(|e| e.to_string())?;
    if image_bytes.is_empty() {
        return Err(ERR_NO_IMAGE.to_string());
    }
    let decoded = image::load_from_memory(image_bytes)
        .map_err(|_| "画像として読み込めませんでした".to_string())?;
    let mut img = decoded.to_rgba8();
    // PIL の convert("RGB") 相当: 透過は破棄して不透明化する
    // （RGB 値はそのまま、アルファだけを落とす）。
    for pixel in img.pixels_mut() {
        pixel.0[3] = 255;
    }
    let layout = meme_layout(img.width() as i64, img.height() as i64).map_err(|e| e.to_string())?;
    if img.width() as i64 != layout.width || img.height() as i64 != layout.height {
        img = image::imageops::resize(
            &img,
            layout.width as u32,
            layout.height as u32,
            image::imageops::FilterType::Lanczos3,
        );
    }
    let font = font_path
        .and_then(|path| TextFont::load(Path::new(path)))
        .ok_or_else(|| "meme画像を作れませんでした。".to_string())?;
    if !top.is_empty() {
        draw_block(&mut img, &font, &top, true, &layout);
    }
    if !bottom.is_empty() {
        draw_block(&mut img, &font, &bottom, false, &layout);
    }
    Ok(to_png_bytes(&img))
}

/// meme 画像を作る（_meme_build_file）。戻り値は (PNG バイト列, エラー文面)。
fn build_meme_file(
    data: &Data,
    image_bytes: &[u8],
    top: &str,
    bottom: &str,
    user_id: u64,
) -> Result<Vec<u8>, String> {
    let font_path = meme_font_for(data, user_id);
    render_meme_png(image_bytes, top, bottom, font_path.as_deref())
}

// ------------------------------------------------------------
// パネル入口 (meme_create / meme_help)
// ------------------------------------------------------------

fn text_modal() -> CreateModal {
    CreateModal::new(MODAL_CUSTOM_ID, "memeを作成").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "上テキスト", "top")
                .required(false)
                .max_length(MEME_MAX_TEXT as u16)
                .placeholder("例: テスト前日なのに"),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "下テキスト", "bottom")
                .required(false)
                .max_length(MEME_MAX_TEXT as u16)
                .placeholder("例: 全然勉強してない"),
        ),
    ])
}

/// /general パネル dispatch 値 "meme_create" の入口。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = http.shard.clone();
    let Some(submit) = prompt_modal(
        http,
        &shard,
        interaction,
        text_modal(),
        MODAL_CUSTOM_ID,
        owner,
        300,
    )
    .await
    else {
        return Ok(());
    };
    let top = modal_field(&submit, "top");
    let bottom = modal_field(&submit, "bottom");
    if let Err(error) = validate_modal_texts(&top, &bottom) {
        respond_modal_ephemeral(http, &submit, error).await?;
        return Ok(());
    }
    // _meme_panel_texts_done: テキスト確定後、同じチャンネルで画像を待つ。
    let channel_id = submit.channel_id;
    let key = (channel_id.get(), owner);
    if data.meme.lock().unwrap().waits.contains(&key) {
        respond_modal_ephemeral(
            http,
            &submit,
            "このチャンネルでは既にmeme作成の画像待ち中です。画像を投稿するか、先にキャンセルしてください。",
        )
        .await?;
        return Ok(());
    }
    data.meme.lock().unwrap().waits.insert(key);
    let result = wait_and_build(http, &shard, data, &submit, owner, &top, &bottom).await;
    data.meme.lock().unwrap().waits.remove(&key);
    result
}

async fn wait_and_build(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    data: &Data,
    submit: &serenity::ModalInteraction,
    owner: u64,
    top: &str,
    bottom: &str,
) -> Result<(), Error> {
    let channel_id = submit.channel_id;
    submit
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(
                        "このチャンネルに、ベースにしたい画像を投稿してください（120秒以内）。",
                    )
                    .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                        CANCEL_CUSTOM_ID,
                    )
                    .label("キャンセル")
                    .style(ButtonStyle::Secondary)])]),
            ),
        )
        .await?;
    let prompt = submit.get_response(http).await?;

    let wait = wait_for_post(
        http,
        shard,
        &prompt,
        owner,
        channel_id,
        Duration::from_secs_f64(MEME_WAIT_TIMEOUT),
        CANCEL_CUSTOM_ID,
        "meme作成をキャンセルしました。",
        has_image_attachment,
    )
    .await;

    match to_wait_outcome(&wait) {
        WaitOutcome::Cancel => Ok(()), // キャンセルボタン側で案内済み
        WaitOutcome::Timeout => {
            edit_prompt(http, &prompt, "時間切れのためmeme作成を終了しました。").await;
            Ok(())
        }
        WaitOutcome::Message => {
            let PostWait::Message(msg) = wait else {
                unreachable!()
            };
            let infos: Vec<MemeAttachment> = msg
                .attachments
                .iter()
                .map(|att| MemeAttachment {
                    content_type: att.content_type.clone(),
                    filename: att.filename.clone(),
                })
                .collect();
            let Some(index) = meme_image_attachment_index(&infos) else {
                return Ok(());
            };
            let att = &msg.attachments[index];
            let limit = size_limit();
            if att.size as i64 > limit {
                reply_text(
                    http,
                    &msg,
                    &format!(
                        "画像が大きすぎます（上限 {}MB）。meme作成を終了しました。",
                        limit / (1024 * 1024)
                    ),
                )
                .await;
                return Ok(());
            }
            let Some(image_bytes) = fetch_bytes(&att.url, limit).await else {
                reply_text(http, &msg, "画像を取得できませんでした。").await;
                return Ok(());
            };
            match build_meme_file(data, &image_bytes, top, bottom, owner) {
                Err(error) => {
                    reply_text(http, &msg, &error).await;
                }
                Ok(bytes) => {
                    reply_file(http, &msg, bytes, "meme.png").await;
                    edit_prompt(http, &prompt, "memeを作成しました。").await;
                }
            }
            Ok(())
        }
    }
}

/// /general パネル dispatch 値 "meme_help" の入口（使い方 Embed）。
pub async fn open_help_panel(
    ctx: &Context<'_>,
    _data: &Data,
    interaction: &serenity::ComponentInteraction,
    _owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let embed = CreateEmbed::new()
        .title("meme作成")
        .color(0xFFFFFF)
        .description(
            "**作り方**\n・`/general` → 画像作成 → **memeを作成**：上/下テキストを入力したあと、同じチャンネルにベースにしたい画像を投稿してください（120秒以内）。\n・画像のあるメッセージを右クリック(スマホは長押し) → アプリ → **meme画像にする**：その画像（無ければ投稿者のアバター）がベースになります。\n\n**仕様**\n・上テキスト/下テキストは各100文字まで。どちらか一方だけでも作れます。\n・GIFアニメは1フレーム目を使った静止画になります。出力は常にPNGです。\n・ベース画像は最大8MBまで。生成画像は最大1200x1200に収まります。\n・アバターをベースにする場合のみ、MIQの引用拒否設定が適用されます。",
        );
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().embed(embed),
            ),
        )
        .await?;
    Ok(())
}

// ------------------------------------------------------------
// 右クリックメニュー (meme_context)
// ------------------------------------------------------------

/// MIQ のクールダウン判定（miq 配線の cooldown_ok と同じ）。
fn miq_cooldown_ok(data: &Data, user_id: u64) -> bool {
    let now = data.monotonic_now();
    data.miq.lock().unwrap().cooldown.check(user_id as i64, now)
}

/// アバター CDN URL を組み立てる（ギルドアバター優先、miq の
/// avatar_url の静止画版）。
fn avatar_url(msg: &Message, size: u32) -> String {
    let user = &msg.author;
    let member_avatar = msg
        .member
        .as_ref()
        .and_then(|m| m.avatar)
        .map(|h| h.to_string());
    if let (Some(hash), Some(guild_id)) = (member_avatar, msg.guild_id) {
        let animated = hash.starts_with("a_");
        let ext = if animated { "gif" } else { "png" };
        return format!(
            "https://cdn.discordapp.com/guilds/{}/users/{}/avatars/{hash}.{ext}?size={size}",
            guild_id.get(),
            user.id.get()
        );
    }
    if let Some(hash) = &user.avatar {
        let animated = hash.is_animated();
        let hash = hash.to_string();
        let ext = if animated { "gif" } else { "png" };
        return format!(
            "https://cdn.discordapp.com/avatars/{}/{hash}.{ext}?size={size}",
            user.id.get()
        );
    }
    user.default_avatar_url()
}

/// メッセージの右クリックメニュー「meme画像にする」。
#[poise::command(context_menu_command = "meme画像にする")]
pub async fn meme_context(ctx: Context<'_>, msg: Message) -> Result<(), Error> {
    let data = ctx.data();
    let requester_id = ctx.author().id.get();
    let limit = size_limit();
    let mut image_bytes: Option<Vec<u8>> = None;

    // 添付画像 → embed 画像 → 投稿者のアバター の順で決める。
    let infos: Vec<MemeAttachment> = msg
        .attachments
        .iter()
        .map(|att| MemeAttachment {
            content_type: att.content_type.clone(),
            filename: att.filename.clone(),
        })
        .collect();
    if let Some(index) = meme_image_attachment_index(&infos) {
        let att = &msg.attachments[index];
        if att.size as i64 > limit {
            ctx.send(
                poise::CreateReply::default()
                    .content(format!(
                        "画像が大きすぎます（上限 {}MB）。",
                        limit / (1024 * 1024)
                    ))
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
        match fetch_bytes(&att.url, limit).await {
            Some(bytes) => image_bytes = Some(bytes),
            None => {
                ctx.send(
                    poise::CreateReply::default()
                        .content("画像を取得できませんでした。")
                        .ephemeral(true),
                )
                .await?;
                return Ok(());
            }
        }
    }
    if image_bytes.is_none() {
        for embed in &msg.embeds {
            if let Some(image) = &embed.image {
                if let Some(bytes) = fetch_bytes(&image.url, limit).await {
                    image_bytes = Some(bytes);
                    break;
                }
            }
        }
    }
    if image_bytes.is_none() {
        let author_id = msg.author.id.get();
        if author_id != requester_id && data.miq.lock().unwrap().store.is_refusing(Some(author_id))
        {
            ctx.send(
                poise::CreateReply::default()
                    .content("このユーザーは引用画像(MIQ)を拒否しています。")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
        let url = avatar_url(&msg, 512);
        match fetch_bytes(&url, limit).await {
            Some(bytes) => image_bytes = Some(bytes),
            None => {
                ctx.send(
                    poise::CreateReply::default()
                        .content("ベースにできる画像を取得できませんでした。")
                        .ephemeral(true),
                )
                .await?;
                return Ok(());
            }
        }
    }
    let Some(image_bytes) = image_bytes else {
        return Ok(());
    };
    if !miq_cooldown_ok(data, requester_id) {
        ctx.send(
            poise::CreateReply::default()
                .content("少し待ってからもう一度お試しください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }

    let Context::Application(app_ctx) = ctx else {
        return Ok(());
    };
    let http = app_ctx.serenity_context;
    let shard = http.shard.clone();
    let author = app_ctx.interaction.user.id;
    app_ctx
        .interaction
        .create_response(http, CreateInteractionResponse::Modal(text_modal()))
        .await?;
    let submit = serenity::collector::ModalInteractionCollector::new(&shard)
        .author_id(author)
        .timeout(Duration::from_secs(300))
        .filter(|i| i.data.custom_id == MODAL_CUSTOM_ID)
        .await;
    let Some(submit) = submit else {
        return Ok(());
    };
    let top = modal_field(&submit, "top");
    let bottom = modal_field(&submit, "bottom");
    if let Err(error) = validate_modal_texts(&top, &bottom) {
        respond_modal_ephemeral(http, &submit, error).await?;
        return Ok(());
    }
    submit
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    match build_meme_file(data, &image_bytes, &top, &bottom, requester_id) {
        Err(error) => {
            submit
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new().content(error),
                )
                .await?;
        }
        Ok(bytes) => {
            submit
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new()
                        .add_file(CreateAttachment::bytes(bytes, "meme.png".to_string())),
                )
                .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_greedy_by_width() {
        // 1文字 = 幅10 のフェイクメトリクス。
        let width = |s: &str| s.chars().count() as f32 * 10.0;
        assert_eq!(
            wrap_with_width("abcdef", 30.0, &width),
            vec!["abc".to_string(), "def".to_string()]
        );
        assert_eq!(
            wrap_with_width("ab\ncdef", 30.0, &width),
            vec!["ab".to_string(), "cde".to_string(), "f".to_string()]
        );
        // 1文字だけでも幅超過ならそのまま1行にする（無限ループ回避）。
        assert_eq!(
            wrap_with_width("ab", 5.0, &width),
            vec!["a".to_string(), "b".to_string()]
        );
        // 空文字列は Python 版と同じく空行1つになる。
        assert_eq!(wrap_with_width("", 30.0, &width), vec![String::new()]);
        // 行頭禁則: 「。」は行頭に来ないよう直前の1文字と一緒に送る。
        assert_eq!(
            wrap_with_width("あいう。", 30.0, &width),
            vec!["あい".to_string(), "う。".to_string()]
        );
        // 英単語優先: スペースで割って単語ごと次行へ送る。
        assert_eq!(
            wrap_with_width("hello world", 80.0, &width),
            vec!["hello".to_string(), "world".to_string()]
        );
    }

    #[test]
    fn stroke_offsets_shape() {
        // sw=2: 円内 (dx,dy) != (0,0) は 12 点。
        let offsets = stroke_offsets(2);
        assert_eq!(offsets.len(), 12);
        assert!(offsets.contains(&(2, 0)));
        assert!(offsets.contains(&(0, -2)));
        assert!(!offsets.contains(&(0, 0)));
        assert!(!offsets.contains(&(2, 2)));
        // sw は最低 2（draw_block の max(2, size/9) と対応）。
        assert_eq!(stroke_offsets(1).len(), 4);
    }

    #[test]
    fn render_error_paths_without_font() {
        // テキスト無しはフォント以前に弾く。
        assert_eq!(
            render_meme_png(b"x", "", "", None).unwrap_err(),
            "上テキストと下テキストのどちらかは必要です"
        );
        // 画像無し。
        assert_eq!(
            render_meme_png(b"", "上", "", None).unwrap_err(),
            ERR_NO_IMAGE
        );
        // 画像として読めない。
        assert_eq!(
            render_meme_png(b"not an image", "上", "", None).unwrap_err(),
            "画像として読み込めませんでした"
        );
    }

    #[test]
    fn feature_waits_set() {
        let mut feature = MemeFeature::new();
        let key = (1u64, 2u64);
        assert!(!feature.waits.contains(&key));
        feature.waits.insert(key);
        assert!(feature.waits.contains(&key));
        feature.waits.remove(&key);
        assert!(!feature.waits.contains(&key));
    }

    #[test]
    fn size_limit_is_meme_cap() {
        assert_eq!(size_limit(), 8 * 1024 * 1024);
    }
}
