//! MIQ (引用画像) の Discord 配線。
//! 元: core/general/miq/miq.py (miq_context / _miq_from_reply /
//!     _miq_build_file / _miq_regenerate_file / _miq_create_done)、
//!     core/general/miq/miq_line.py (チェーン収集と LINE/ペア/VS 生成)、
//!     core/general/miq/miq_ui.py (設定パネル / 拒否パネル / 出力 View)、
//!     core/general/entry.py (ContextMenu 登録と /general の各入口)。
//!
//! 呼び出し形態は Python 版に合わせる:
//! - コンテキストメニュー「引用画像にする」
//! - 引用したいメッセージに返信して `@BOT miq` と送信 (on_message)
//! - /general パネル経由の3入口は単独コマンドで代替する:
//!   `/miq_settings` (見た目・引用拒否の設定、ephemeral)、
//!   `/miq_refuse` (引用拒否トグル、公開)、`/miq_create` (モーダル作成)
//! - 生成メッセージには操作コンポーネント (フォーマット変更セレクト +
//!   削除ボタン) を付け、custom_id `miq_output:` で main.rs から
//!   handle_component へ回す (永続 View の代替。状態は Data 側に保持し
//!   3600 秒で失効する)。
//!
//! Python 版との主な差分:
//! - アバター/絵文字/添付/スタンプの取得は reqwest で CDN URL を直接
//!   引く (discord.py の Asset.read / Attachment.read 相当)。
//! - clean_content は自前近似: ユーザーメンションは表示名へ置換し、
//!   ロール/チャンネル名はキャッシュ→API の順で解決し、それでも
//!   引けない場合だけ `@deleted-role` / `#deleted-channel` に倒す。
//! - レンダリングの同時実行制限 (_levelup_sem) は設けていない。
//! - guild の filesize_limit は serenity に無いため常に None 扱い
//!   (Python でも discord.py の Guild には実質存在せず既定値になる)。
//! - 設定パネルは Components V2 ではなく通常の Embed + コンポーネント
//!   で送る (文面はロジック層の settings_summary / refuse_summary)。

pub mod render;
pub mod render_cards;
pub mod render_line;
pub mod render_styles;
pub mod store;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use poise::serenity_prelude as serenity;
use rand::Rng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateAttachment, CreateButton,
    CreateEmbed, CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    EditMessage, EmojiId, InputTextStyle, Message, ReactionType, User,
};

use crate::features::{Context, Data, Error};
use crate::logic::general::miq::formats::{
    asset_font_key, output_filename, resolve_format_str, route_for_format, BuildRoute,
    FontCandidateKind, MIQ_FONT_DEFS, MIQ_FORMATS, MIQ_JP_PROBE, MIQ_SYMBOL_PATHS, MIQ_THEMES,
};
use crate::logic::general::miq::line::{
    is_image_attachment, line_message_has_media, output_can_manage, split_segments,
    sticker_renderable, Segment,
};
use crate::logic::general::miq::prefs::{
    current_font_key, is_miq_trigger, refuse_summary, render_options, settings_summary, FontOption,
    MiqCooldown, MiqPrefs, RenderOptions, MIQ_OUTPUT_TIMEOUT, MIQ_TOGGLES,
};
use crate::logic::general::miq::text::clean_text;
use crate::logic::general::miq::{
    ago_geometry, ago_should_apply, date_str, gif_byte_limit, AgoCorner, TimeInput,
    MIQ_LINE_MAX_IMAGES, MIQ_LINE_MAX_MESSAGES,
};
use crate::shared::image::TextFont;

use render::{save_png, FontChain};
use render_line::LineEntry;
use render_styles::StyleFonts;
use store::MiqStore;

/// メディア取得の上限 (meme.py MEME_MAX_IMAGE_BYTES)。
const MEDIA_LIMIT: usize = 8 * 1024 * 1024;

// ------------------------------------------------------------
// 実行時状態 (Data.miq)
// ------------------------------------------------------------

/// 生成メッセージの操作状態 (MiqOutputView の保持情報)。
pub struct MiqOutput {
    pub requester_id: u64,
    pub target_author_id: Option<u64>,
    pub channel_id: u64,
    pub target_message_id: u64,
    pub current_format: String,
    pub created: Instant,
}

/// 設定パネルの種別。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PanelKind {
    Settings,
    Refuse,
}

/// パネルの所有者記録 (interaction_check 相当)。
pub struct PanelOwner {
    pub user_id: u64,
    pub kind: PanelKind,
    pub created: Instant,
}

/// フォント探索結果とチェーンのキャッシュ (_MIQ_FONTS_CACHE 相当)。
#[derive(Clone, Default)]
pub struct FontsCache {
    pub options: Vec<FontOption>,
    pub styles: HashMap<String, StyleFonts>,
}

/// MIQ 配線の実行時状態一式。
pub struct MiqFeature {
    pub store: MiqStore,
    pub cooldown: MiqCooldown,
    pub outputs: HashMap<u64, MiqOutput>,
    pub panels: HashMap<u64, PanelOwner>,
    pub fonts: Option<FontsCache>,
}

impl MiqFeature {
    pub fn load_default() -> Self {
        MiqFeature {
            store: MiqStore::load_default(),
            cooldown: MiqCooldown::new(),
            outputs: HashMap::new(),
            panels: HashMap::new(),
            fonts: None,
        }
    }

    /// フォントキャッシュを用意し、prefs のフォントパス向け StyleFonts を返す。
    pub fn style_fonts(&mut self, font_path: Option<&str>) -> StyleFonts {
        if self.fonts.is_none() {
            self.fonts = Some(FontsCache {
                options: available_fonts(),
                styles: HashMap::new(),
            });
        }
        let cache = self.fonts.as_mut().unwrap();
        let key = font_path.unwrap_or("").to_string();
        if let Some(styles) = cache.styles.get(&key) {
            return styles.clone();
        }
        let styles = build_style_fonts(&cache.options, font_path);
        cache.styles.insert(key, styles.clone());
        styles
    }

    /// フォント選択肢 (設定パネル用)。
    pub fn font_options(&mut self) -> Vec<FontOption> {
        if self.fonts.is_none() {
            self.fonts = Some(FontsCache {
                options: available_fonts(),
                styles: HashMap::new(),
            });
        }
        self.fonts.as_ref().unwrap().options.clone()
    }
}

// ------------------------------------------------------------
// フォント探索 (_miq_available_fonts / _miq_fallback_fonts /
// _miq_special_font_path)
// ------------------------------------------------------------

/// Abs 候補の %LOCALAPPDATA% と ~ を展開する。展開できない %VAR% を
/// 含む場合は None (候補から外す)。
fn expand_abs(raw: &str) -> Option<String> {
    let mut s = raw.to_string();
    if s.contains("%LOCALAPPDATA%") {
        let base = std::env::var("LOCALAPPDATA").ok()?;
        s = s.replace("%LOCALAPPDATA%", &base);
    }
    if s.contains('%') {
        return None;
    }
    if let Some(rest) = s.strip_prefix("~/") {
        let home = std::env::var("HOME").ok()?;
        s = format!("{home}/{rest}");
    }
    Some(s)
}

/// フォント候補1件を実パスへ解決する。解決できなければ None。
fn resolve_candidate(kind: FontCandidateKind, value: &str) -> Option<String> {
    match kind {
        FontCandidateKind::Env => match std::env::var(value) {
            Ok(v) if !v.is_empty() => Some(v),
            _ => None,
        },
        FontCandidateKind::Asset => Some(format!("assets/fonts/{value}")),
        FontCandidateKind::Abs => expand_abs(value),
        FontCandidateKind::RepoFont => Some(value.to_string()),
    }
}

/// 読み込み可能 + 日本語カバレッジありのフォントだけを採用する。
fn font_usable(path: &str) -> Option<TextFont> {
    let font = TextFont::load(Path::new(path))?;
    if FontChain::covers(&font, MIQ_JP_PROBE) {
        Some(font)
    } else {
        None
    }
}

/// 利用可能なフォント選択肢 (_miq_available_fonts)。常に1件以上返す。
pub fn available_fonts() -> Vec<FontOption> {
    let mut found: Vec<FontOption> = Vec::new();
    for def in MIQ_FONT_DEFS {
        for (kind, cand) in def.candidates {
            let Some(path) = resolve_candidate(*kind, cand) else {
                continue;
            };
            if !Path::new(&path).exists() {
                continue;
            }
            if font_usable(&path).is_some() {
                found.push(FontOption {
                    key: def.key.to_string(),
                    label: def.label.to_string(),
                    path: Some(path),
                });
                break;
            }
        }
    }
    // assets/fonts/ の自動発見 (_miq_discover_asset_fonts)
    let mut seen_paths: HashSet<String> = found.iter().filter_map(|f| f.path.clone()).collect();
    let mut seen_keys: HashSet<String> = found.iter().map(|f| f.key.clone()).collect();
    let mut entries: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir("assets/fonts") {
        for entry in rd.flatten() {
            entries.push(entry.path());
        }
    }
    entries.sort();
    for path in entries {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
            continue;
        }
        let path_str = path.to_string_lossy().into_owned();
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let key = asset_font_key(&stem);
        if seen_paths.contains(&path_str) || seen_keys.contains(&key) {
            continue;
        }
        if font_usable(&path_str).is_none() {
            continue;
        }
        seen_paths.insert(path_str.clone());
        seen_keys.insert(key.clone());
        found.push(FontOption {
            key,
            label: stem,
            path: Some(path_str),
        });
    }
    if found.is_empty() {
        // 最後の砦: リポジトリ同梱フォント (hachi)。defs の探索で通常は
        // ここに来ないが、念のため Python 版と同じ順序で再確認する。
        if Path::new("font.ttf").exists() && font_usable("font.ttf").is_some() {
            found.push(FontOption {
                key: "hachi".to_string(),
                label: "Hachi Maru Pop (リポジトリ同梱)".to_string(),
                path: Some("font.ttf".to_string()),
            });
        }
    }
    if found.is_empty() {
        found.push(FontOption {
            key: "default".to_string(),
            label: "Default".to_string(),
            path: None,
        });
    }
    found
}

/// assets/fonts からファイル名に needle を含むフォントを探す
/// (_miq_special_font_path)。見つからなければ None。
fn special_font_path(needle: &str) -> Option<String> {
    let mut entries: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir("assets/fonts") {
        for entry in rd.flatten() {
            entries.push(entry.path());
        }
    }
    entries.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    let needle = needle.to_lowercase();
    for path in entries {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if name.contains(&needle) {
            return Some(path.to_string_lossy().into_owned());
        }
    }
    None
}

/// フォントチェーンを組み立てる (_miq_fallback_fonts):
/// 優先パス → 利用可能フォント全部 → repo font.ttf → 記号フォント。
fn build_chain(priority: &[Option<String>], options: &[FontOption]) -> FontChain {
    let mut paths: Vec<String> = Vec::new();
    let push = |paths: &mut Vec<String>, p: &str| {
        if !p.is_empty() && !paths.iter().any(|x| x == p) {
            paths.push(p.to_string());
        }
    };
    for p in priority.iter().flatten() {
        push(&mut paths, p);
    }
    for opt in options {
        if let Some(p) = &opt.path {
            push(&mut paths, p);
        }
    }
    push(&mut paths, "font.ttf");
    for p in MIQ_SYMBOL_PATHS {
        push(&mut paths, p);
    }
    let mut fonts: Vec<TextFont> = paths
        .iter()
        .filter_map(|p| TextFont::load(Path::new(p)))
        .collect();
    if fonts.is_empty() {
        // どの候補も読めなかった場合の最終フォールバック
        // (board.rs と同じ候補順)。
        let candidates = [
            PathBuf::from("assets/fonts/MPLUSRounded1c-Regular.ttf"),
            PathBuf::from("assets/fonts/HachiMaruPop-Regular.ttf"),
            PathBuf::from("assets/fonts/font.ttf"),
            PathBuf::from("font.ttf"),
            PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        ];
        let refs: Vec<&Path> = candidates.iter().map(|p| p.as_path()).collect();
        if let Some(font) = TextFont::load_first(&refs) {
            fonts.push(font);
        }
    }
    FontChain { fonts }
}

/// レンダラ群へ渡すフォント一式を primary パスから組み立てる。
fn build_style_fonts(options: &[FontOption], primary: Option<&str>) -> StyleFonts {
    let primary = primary.map(|s| s.to_string());
    let chain = |special: Option<String>| -> Arc<FontChain> {
        Arc::new(build_chain(&[special, primary.clone()], options))
    };
    StyleFonts {
        main: Arc::new(build_chain(std::slice::from_ref(&primary), options)),
        serif: chain(special_font_path("ZenOldMincho")),
        dela: chain(special_font_path("DelaGothicOne")),
        hand: chain(special_font_path("YuseiMagic")),
    }
}

// ------------------------------------------------------------
// HTTP 取得 (アバター / 絵文字 / 添付 / スタンプ)
// ------------------------------------------------------------

fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default()
    })
}

/// URL からバイト列を取得する (_meme_fetch_url_image)。
/// 200 以外・上限超過・通信失敗は None。
async fn fetch_bytes(url: &str, limit: usize) -> Option<Vec<u8>> {
    let mut resp = http_client().get(url).send().await.ok()?;
    if resp.status() != reqwest::StatusCode::OK {
        return None;
    }
    if let Some(len) = resp.content_length() {
        if len > limit as u64 {
            return None;
        }
    }
    let mut data: Vec<u8> = Vec::new();
    while let Some(chunk) = resp.chunk().await.ok()? {
        data.extend_from_slice(&chunk);
        if data.len() > limit {
            return None;
        }
    }
    Some(data)
}

/// バイト列を画像としてデコードする。失敗時は None。
fn decode_image(bytes: &[u8]) -> Option<image::RgbaImage> {
    image::load_from_memory(bytes).ok().map(|i| i.to_rgba8())
}

/// ユーザーの表示名 (Member は nick 優先)。
fn user_display_name(user: &User, member_nick: Option<&str>) -> String {
    if let Some(nick) = member_nick {
        if !nick.is_empty() {
            return nick.to_string();
        }
    }
    user.global_name
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| user.name.clone())
}

/// メッセージ著者の表示名。
fn message_display_name(msg: &Message) -> String {
    let nick = msg.member.as_ref().and_then(|m| m.nick.as_deref());
    user_display_name(&msg.author, nick)
}

/// アバター CDN URL を組み立てる (ギルドアバター優先)。
/// 戻り値は (URL, アニメーションアバターか)。
fn avatar_url(
    user: &User,
    member_avatar: Option<&str>,
    guild_id: Option<u64>,
    size: u32,
    gif: bool,
) -> (String, bool) {
    if let (Some(hash), Some(gid)) = (member_avatar, guild_id) {
        let animated = hash.starts_with("a_");
        let ext = if gif && animated { "gif" } else { "png" };
        return (
            format!(
                "https://cdn.discordapp.com/guilds/{gid}/users/{}/avatars/{hash}.{ext}?size={size}",
                user.id.get()
            ),
            animated,
        );
    }
    if let Some(hash) = &user.avatar {
        let animated = hash.is_animated();
        let hash = hash.to_string();
        let ext = if gif && animated { "gif" } else { "png" };
        return (
            format!(
                "https://cdn.discordapp.com/avatars/{}/{hash}.{ext}?size={size}",
                user.id.get()
            ),
            animated,
        );
    }
    (user.default_avatar_url(), false)
}

/// アバターのバイト列を取得する (_miq_fetch_avatar_bytes)。
/// gif=true の時はアニメーションアバターを GIF で取得する。
/// 戻り値は (バイト列, アニメーションだったか)。
async fn fetch_avatar(
    user: &User,
    member_avatar: Option<&str>,
    guild_id: Option<u64>,
    size: u32,
    gif: bool,
) -> (Option<Vec<u8>>, bool) {
    let (url, animated) = avatar_url(user, member_avatar, guild_id, size, gif);
    let bytes = fetch_bytes(&url, MEDIA_LIMIT).await;
    (bytes, animated && gif)
}

// ------------------------------------------------------------
// メッセージ本文の整形 (clean_content 近似 / セグメント)
// ------------------------------------------------------------

/// discord.py の Message.clean_content の近似。
/// メンションを表示名へ置換する (解決できないロール/チャンネルは
/// `@deleted-role` / `#deleted-channel`)。
/// ロールはキャッシュ→ギルドロール一覧 API、チャンネルは
/// メッセージ内蔵のメンション情報→キャッシュ→チャンネル API の順で
/// 解決し、キャッシュ未投入でも実名へ寄せる。
async fn clean_content(ctx: &serenity::Context, msg: &Message) -> String {
    let mut raw = msg.content.clone();
    for user in &msg.mentions {
        let shown = user_display_name(user, None);
        raw = raw
            .replace(&format!("<@{}>", user.id.get()), &format!("@{shown}"))
            .replace(&format!("<@!{}>", user.id.get()), &format!("@{shown}"));
    }
    // ロール名はキャッシュで引けない場合に API へフォールバックする。
    let mut fetched_roles: Option<std::collections::HashMap<serenity::RoleId, serenity::Role>> =
        None;
    for role_id in &msg.mention_roles {
        let mut name = msg
            .guild_id
            .and_then(|gid| ctx.cache.guild(gid))
            .and_then(|g| g.roles.get(role_id).map(|r| format!("@{}", r.name)));
        if name.is_none() {
            if fetched_roles.is_none() {
                if let Some(gid) = msg.guild_id {
                    fetched_roles = gid.roles(ctx).await.ok();
                }
            }
            if let Some(roles) = &fetched_roles {
                name = roles.get(role_id).map(|r| format!("@{}", r.name));
            }
        }
        let name = name.unwrap_or_else(|| "@deleted-role".to_string());
        raw = raw.replace(&format!("<@&{}>", role_id.get()), &name);
    }
    // チャンネルメンション <#id>
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' && i + 1 < chars.len() && chars[i + 1] == '#' {
            let mut j = i + 2;
            let mut id_str = String::new();
            while j < chars.len() && chars[j].is_ascii_digit() {
                id_str.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && chars[j] == '>' && !id_str.is_empty() {
                let parsed = id_str.parse::<u64>().ok();
                // メッセージ内蔵のチャンネルメンション（名前つき）を最優先し、
                // 次にキャッシュのチャンネル/スレッド、最後に API で引く。
                let mut name = parsed.and_then(|id| {
                    msg.mention_channels
                        .iter()
                        .find(|mention| mention.id.get() == id)
                        .map(|mention| format!("#{}", mention.name))
                });
                if name.is_none() {
                    name = parsed.and_then(|id| {
                        msg.guild_id
                            .and_then(|gid| ctx.cache.guild(gid))
                            .and_then(|g| {
                                g.channels
                                    .get(&serenity::ChannelId::new(id))
                                    .map(|c| format!("#{}", c.name))
                                    .or_else(|| {
                                        g.threads
                                            .iter()
                                            .find(|t| t.id.get() == id)
                                            .map(|t| format!("#{}", t.name))
                                    })
                            })
                    });
                }
                if name.is_none() {
                    if let Some(id) = parsed {
                        if let Ok(serenity::Channel::Guild(guild_channel)) =
                            ctx.http.get_channel(serenity::ChannelId::new(id)).await
                        {
                            name = Some(format!("#{}", guild_channel.name));
                        }
                    }
                }
                let name = name.unwrap_or_else(|| "#deleted-channel".to_string());
                out.push_str(&name);
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// `<@id>` / `<@!id>` / `<@&id>` / `<#id>` 形式のメンショントークンを
/// 取り除く (LINE セグメント用の re.sub 相当)。
fn strip_mention_tokens(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' && i + 1 < chars.len() && matches!(chars[i + 1], '@' | '#') {
            let mut j = i + 2;
            if chars[i + 1] == '@' && j < chars.len() && (chars[j] == '!' || chars[j] == '&') {
                j += 1;
            }
            let digits_start = j;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j > digits_start && j < chars.len() && chars[j] == '>' {
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// 生 content 内のカスタム絵文字トークン (animated, name, id) を列挙する。
fn find_emoji_tokens(raw: &str) -> Vec<(bool, String, u64)> {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' {
            let mut j = i + 1;
            let animated =
                j < chars.len() && chars[j] == 'a' && j + 1 < chars.len() && chars[j + 1] == ':';
            if animated {
                j += 1;
            }
            if j < chars.len() && chars[j] == ':' {
                j += 1;
                let name_start = j;
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                if j > name_start && j < chars.len() && chars[j] == ':' {
                    let name: String = chars[name_start..j].iter().collect();
                    j += 1;
                    let id_start = j;
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        j += 1;
                    }
                    if j > id_start && j < chars.len() && chars[j] == '>' {
                        let id_str: String = chars[id_start..j].iter().collect();
                        if let Ok(id) = id_str.parse::<u64>() {
                            out.push((animated, name, id));
                        }
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out
}

/// LINE風用セグメント列を作る (_miq_line_segments_for)。
/// 絵文字画像はチェーン全体で共有するキャッシュに貯める。
/// 戻り値は (セグメント列, このエントリで使う絵文字画像)。
async fn segments_for(
    msg: &Message,
    emoji_cache: &mut HashMap<u64, Option<image::RgbaImage>>,
    limit: usize,
) -> (Vec<Segment>, HashMap<u64, image::RgbaImage>) {
    let mut raw = msg.content.clone();
    for user in &msg.mentions {
        let shown = user_display_name(user, None);
        raw = raw
            .replace(&format!("<@{}>", user.id.get()), &format!("@{shown}"))
            .replace(&format!("<@!{}>", user.id.get()), &format!("@{shown}"));
    }
    let raw = strip_mention_tokens(&raw);
    for (animated, _name, id) in find_emoji_tokens(&raw) {
        if let std::collections::hash_map::Entry::Vacant(slot) = emoji_cache.entry(id) {
            let ext = if animated { "gif" } else { "png" };
            let url = format!("https://cdn.discordapp.com/emojis/{id}.{ext}?size=64");
            let img = fetch_bytes(&url, limit)
                .await
                .and_then(|b| decode_image(&b));
            slot.insert(img);
        }
    }
    let cache_ref = &*emoji_cache;
    let segments = split_segments(&raw, &|id: i64| {
        if id >= 0 && matches!(cache_ref.get(&(id as u64)), Some(Some(_))) {
            Some(id as u64)
        } else {
            None
        }
    });
    let mut images: HashMap<u64, image::RgbaImage> = HashMap::new();
    for seg in &segments {
        if let Segment::Emoji {
            image: Some(key), ..
        } = seg
        {
            if let Some(Some(img)) = emoji_cache.get(key) {
                images.insert(*key, img.clone());
            }
        }
    }
    (segments, images)
}

/// セグメント列から表示テキストを復元する (Python の text 再構成)。
fn segments_text(segments: &[Segment]) -> String {
    let mut out = String::new();
    for seg in segments {
        match seg {
            Segment::Text(t) => out.push_str(t),
            Segment::Emoji { name, .. } => {
                out.push(':');
                out.push_str(name);
                out.push(':');
            }
        }
    }
    clean_text(Some(&out))
}

/// スタンプ形式を Python の format_type 値にする。
fn sticker_format_value(format: serenity::StickerFormatType) -> i64 {
    use serenity::StickerFormatType::*;
    match format {
        Png => 1,
        Apng => 2,
        Lottie => 3,
        Gif => 4,
        Unknown(v) => v as i64,
        _ => 0,
    }
}

/// メッセージのメディア有無 (LINE風の生成可否判定)。
fn message_has_media(msg: &Message) -> bool {
    let attachments: Vec<(Option<&str>, &str)> = msg
        .attachments
        .iter()
        .map(|a| (a.content_type.as_deref(), a.filename.as_str()))
        .collect();
    let sticker_formats: Vec<Option<i64>> = msg
        .sticker_items
        .iter()
        .map(|s| Some(sticker_format_value(s.format_type)))
        .collect();
    line_message_has_media(&attachments, &sticker_formats, &msg.content)
}

/// 添付画像を取得する (_miq_line_image_bytes_for)。
async fn message_images(msg: &Message, limit: usize) -> Vec<image::RgbaImage> {
    let mut out = Vec::new();
    for att in &msg.attachments {
        if out.len() >= MIQ_LINE_MAX_IMAGES {
            break;
        }
        if !is_image_attachment(att.content_type.as_deref(), &att.filename) {
            continue;
        }
        if att.size > 0 && (att.size as usize) > limit {
            continue;
        }
        if let Some(bytes) = fetch_bytes(&att.url, limit).await {
            if let Some(img) = decode_image(&bytes) {
                out.push(img);
            }
        }
    }
    out
}

/// スタンプ画像を取得する (_miq_line_sticker_bytes_for)。
async fn message_stickers(msg: &Message, limit: usize) -> Vec<image::RgbaImage> {
    let mut out = Vec::new();
    for sticker in &msg.sticker_items {
        if !sticker_renderable(Some(sticker_format_value(sticker.format_type))) {
            continue;
        }
        let ext = if sticker_format_value(sticker.format_type) == 4 {
            "gif"
        } else {
            "png"
        };
        let url = format!(
            "https://media.discordcdn.net/stickers/{}.{ext}",
            sticker.id.get()
        );
        if let Some(bytes) = fetch_bytes(&url, limit).await {
            if let Some(img) = decode_image(&bytes) {
                out.push(img);
            }
        }
    }
    out
}

// ------------------------------------------------------------
// アゴ合成 (apply_ago_overlay)
// ------------------------------------------------------------

fn ago_assets() -> &'static Vec<image::RgbaImage> {
    static CACHE: OnceLock<Vec<image::RgbaImage>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut found = Vec::new();
        let mut paths: Vec<PathBuf> = Vec::new();
        if let Ok(rd) = std::fs::read_dir("assets/miq_ago") {
            for entry in rd.flatten() {
                paths.push(entry.path());
            }
        }
        paths.sort();
        for path in paths {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name.starts_with("ago_") && name.ends_with(".png") {
                if let Ok(bytes) = std::fs::read(&path) {
                    if let Some(img) = decode_image(&bytes) {
                        found.push(img);
                    }
                }
            }
        }
        found
    })
}

/// 生成済み PNG に確率2%でアゴを合成する。GIF には適用しない。
fn apply_ago_overlay(png: Vec<u8>) -> Vec<u8> {
    let mut rng = rand::thread_rng();
    if !ago_should_apply(rng.gen::<f64>(), false) {
        return png;
    }
    let assets = ago_assets();
    if assets.is_empty() {
        return png;
    }
    let Some(mut base) = decode_image(&png) else {
        return png;
    };
    let ago = &assets[rng.gen_range(0..assets.len())];
    let scale = rng.gen_range(0.25..0.35);
    let corner = [
        AgoCorner::BottomLeft,
        AgoCorner::BottomRight,
        AgoCorner::TopLeft,
        AgoCorner::TopRight,
    ][rng.gen_range(0..4)];
    let over = rng.gen_range(0.22..0.38);
    let geo = ago_geometry(
        base.width() as i64,
        base.height() as i64,
        ago.width() as i64,
        ago.height() as i64,
        scale,
        corner,
        over,
    );
    let mut resized = image::imageops::resize(
        ago,
        geo.w.max(1) as u32,
        geo.h.max(1) as u32,
        image::imageops::FilterType::Lanczos3,
    );
    if geo.mirror {
        image::imageops::flip_horizontal_in_place(&mut resized);
    }
    render::paste_alpha(&mut base, &resized, geo.x as i32, geo.y as i32);
    save_png(&base)
}

// ------------------------------------------------------------
// 生成ディスパッチ (_miq_build_file / _miq_line_file_for 等)
// ------------------------------------------------------------

/// 生成結果。
pub struct BuiltFile {
    pub bytes: Vec<u8>,
    pub filename: &'static str,
    pub resolved_format: String,
}

/// 画像化する対象の著者情報。
pub struct AuthorInfo {
    pub user: User,
    pub member_avatar: Option<String>,
    pub guild_id: Option<u64>,
    pub display_name: String,
    pub username: String,
}

fn author_info(msg: &Message) -> AuthorInfo {
    AuthorInfo {
        display_name: message_display_name(msg),
        username: msg.author.name.clone(),
        member_avatar: msg
            .member
            .as_ref()
            .and_then(|m| m.avatar)
            .map(|h| h.to_string()),
        guild_id: msg.guild_id.map(|g| g.get()),
        user: msg.author.clone(),
    }
}

fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn prefs_of(data: &Data, user_id: u64) -> MiqPrefs {
    data.miq.lock().unwrap().store.prefs(user_id)
}

/// オプトアウト設定パネル用: MIQ 引用拒否の現在値（バッチ BI）。
pub fn refuse_of(data: &Data, user_id: u64) -> bool {
    prefs_of(data, user_id).refuse
}

/// オプトアウト設定パネル用: MIQ 引用拒否の保存。成功で true（バッチ BI）。
pub fn set_refuse(data: &Data, user_id: u64, value: bool) -> bool {
    let mut feature = data.miq.lock().unwrap();
    let mut prefs = feature.store.prefs(user_id);
    prefs.refuse = value;
    feature.store.save_prefs(user_id, &prefs)
}

fn is_refusing(data: &Data, user_id: Option<u64>) -> bool {
    data.miq.lock().unwrap().store.is_refusing(user_id)
}

/// prefs から描画引数とフォント一式を用意する。
fn render_setup(
    data: &Data,
    prefs: &MiqPrefs,
    bot_name: Option<&str>,
) -> (RenderOptions, StyleFonts) {
    let mut feature = data.miq.lock().unwrap();
    let options = feature.font_options();
    let opts = render_options(&store::prefs_to_json(prefs), &options, bot_name);
    let styles = feature.style_fonts(opts.font_path.as_deref());
    (opts, styles)
}

/// スタイル系フォーマットのレンダラ振り分け (_MIQ_FORMAT_RENDERERS)。
fn styled_render(
    fmt: &str,
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
    date: &str,
) -> Option<Vec<u8>> {
    use render_cards as cards;
    use render_styles as styles;
    let png = match fmt {
        "manga" => styles::render_manga(avatar_bytes, text, name, username, fonts),
        "music" => styles::render_music(avatar_bytes, text, name, username, fonts),
        "news" => styles::render_news(avatar_bytes, text, name, username, fonts),
        "xpost" => styles::render_xpost(avatar_bytes, text, name, username, fonts),
        "rpg" => styles::render_rpg(avatar_bytes, text, name, username, fonts),
        "blueprint" => styles::render_blueprint(avatar_bytes, text, name, username, fonts, date),
        "pixel" => styles::render_pixel(avatar_bytes, text, name, username, fonts),
        "luxury" => styles::render_luxury(avatar_bytes, text, name, username, fonts),
        "tate" => styles::render_tate(avatar_bytes, text, name, username, fonts),
        "novel" => styles::render_novel(avatar_bytes, text, name, username, fonts),
        "card" => cards::render_card(avatar_bytes, text, name, username, fonts, date),
        "neon" => cards::render_neon(avatar_bytes, text, name, username, fonts),
        "dark" => cards::render_dark(avatar_bytes, text, name, username, fonts),
        "pop" => cards::render_pop(avatar_bytes, text, name, username, fonts),
        "pastel" => cards::render_pastel(avatar_bytes, text, name, username, fonts),
        "ticket" => cards::render_ticket(avatar_bytes, text, name, username, fonts, date),
        "note" => cards::render_note(avatar_bytes, text, name, username, fonts),
        "glass" => cards::render_glass(avatar_bytes, text, name, username, fonts),
        _ => return None,
    };
    Some(png)
}

/// 単体生成 (_miq_build_file)。チェーン前提フォーマットは単体
/// レイアウトにフォールバックする (Python 版と同じ)。
/// フォーマットはここで1回だけ解決する。
pub async fn build_file(
    data: &Data,
    author: &AuthorInfo,
    text: &str,
    prefs: &MiqPrefs,
    bot_name: Option<&str>,
    created_epoch: Option<i64>,
) -> Option<BuiltFile> {
    let (opts, styles) = render_setup(data, prefs, bot_name);
    let fmt = resolve_format_str(Some(&opts.format), &mut rand::thread_rng());
    let route = route_for_format(&fmt);

    // アバター取得 (GIF 経路の時だけアニメーションで取る)
    let want_gif = prefs.gif && fmt == "quote";
    let (_, animated) = avatar_url(
        &author.user,
        author.member_avatar.as_deref(),
        author.guild_id,
        512,
        false,
    );
    let (avatar_bytes, is_animated) = if want_gif && animated {
        fetch_avatar(
            &author.user,
            author.member_avatar.as_deref(),
            author.guild_id,
            256,
            true,
        )
        .await
    } else {
        fetch_avatar(
            &author.user,
            author.member_avatar.as_deref(),
            author.guild_id,
            512,
            false,
        )
        .await
    };

    match route {
        BuildRoute::Line | BuildRoute::Pair | BuildRoute::Versus => {
            let entry = LineEntry {
                name: author.display_name.clone(),
                username: author.username.clone(),
                text: text.to_string(),
                created_epoch: Some(now_epoch()),
                avatar: avatar_bytes.as_deref().and_then(decode_image),
                author_key: Some(author.user.id.get()),
                segments: None,
                emoji_images: HashMap::new(),
                images: Vec::new(),
                stickers: Vec::new(),
            };
            let png = match route {
                BuildRoute::Line => render_line::render_line(&[entry], &styles),
                BuildRoute::Pair => render_line::render_pair(&[entry], &styles),
                _ => render_line::render_versus(&[entry], &styles),
            };
            Some(BuiltFile {
                bytes: apply_ago_overlay(png),
                filename: output_filename(route, false),
                resolved_format: fmt,
            })
        }
        BuildRoute::Styled => {
            let date = date_str(created_epoch.map(TimeInput::Aware), now_epoch());
            let png = styled_render(
                &fmt,
                avatar_bytes.as_deref(),
                text,
                &author.display_name,
                &author.username,
                &styles,
                &date,
            )?;
            Some(BuiltFile {
                bytes: apply_ago_overlay(png),
                filename: output_filename(route, false),
                resolved_format: fmt,
            })
        }
        BuildRoute::Quote => {
            if is_animated {
                if let Some(bytes) = &avatar_bytes {
                    let limit = gif_byte_limit(None);
                    let gif = render::render_miq_gif(
                        Some(bytes),
                        text,
                        &author.display_name,
                        &author.username,
                        &styles.main,
                        &opts,
                        limit as usize,
                    );
                    if (gif.len() as i64) <= limit {
                        return Some(BuiltFile {
                            bytes: gif,
                            filename: output_filename(route, true),
                            resolved_format: fmt,
                        });
                    }
                }
            }
            let png = render::render_miq_png(
                avatar_bytes.as_deref(),
                text,
                &author.display_name,
                &author.username,
                &styles.main,
                &opts,
            );
            Some(BuiltFile {
                bytes: apply_ago_overlay(png),
                filename: output_filename(route, false),
                resolved_format: fmt,
            })
        }
    }
}

/// 返信チェーンを時系列順に最大 MIQ_LINE_MAX_MESSAGES 件収集する
/// (miq_collect_line_chain)。
async fn collect_chain(http: &serenity::Context, start: &Message) -> Vec<Message> {
    let mut chain: Vec<Message> = Vec::new();
    let mut seen: HashSet<u64> = HashSet::new();
    let mut current = start.clone();
    loop {
        if !seen.insert(current.id.get()) {
            break;
        }
        chain.push(current.clone());
        if chain.len() >= MIQ_LINE_MAX_MESSAGES {
            break;
        }
        let Some(reference) = &current.message_reference else {
            break;
        };
        let Some(ref_id) = reference.message_id else {
            break;
        };
        if seen.contains(&ref_id.get()) {
            break;
        }
        let next = if let Some(resolved) = &current.referenced_message {
            (**resolved).clone()
        } else {
            match reference.channel_id.message(http, ref_id).await {
                Ok(m) => m,
                Err(_) => break,
            }
        };
        current = next;
    }
    chain.reverse();
    chain
}

/// チェーン全著者の引用拒否チェック (requester 本人は除く)。
fn chain_refused(data: &Data, chain: &[Message], requester_id: u64) -> bool {
    chain.iter().any(|msg| {
        let author_id = msg.author.id.get();
        author_id != requester_id && is_refusing(data, Some(author_id))
    })
}

/// チェーンから LINE風エントリを組み立てる (_miq_build_line_file)。
async fn build_line_entries(
    chain: &[Message],
    avatar_size: u32,
    with_media: bool,
) -> Vec<LineEntry> {
    let limit = MEDIA_LIMIT;
    let mut entries: Vec<LineEntry> = Vec::new();
    let mut avatar_cache: HashMap<u64, Option<image::RgbaImage>> = HashMap::new();
    let mut emoji_cache: HashMap<u64, Option<image::RgbaImage>> = HashMap::new();
    for msg in chain {
        let (segments, emoji_images) = segments_for(msg, &mut emoji_cache, limit).await;
        let text = segments_text(&segments);
        let (images, stickers) = if with_media {
            (
                message_images(msg, limit).await,
                message_stickers(msg, limit).await,
            )
        } else {
            (Vec::new(), Vec::new())
        };
        if with_media {
            let has_emoji_image = segments
                .iter()
                .any(|s| matches!(s, Segment::Emoji { image: Some(_), .. }));
            if text.is_empty() && !has_emoji_image && images.is_empty() && stickers.is_empty() {
                continue;
            }
        }
        let author_key = msg.author.id.get();
        if let std::collections::hash_map::Entry::Vacant(slot) = avatar_cache.entry(author_key) {
            let info = author_info(msg);
            let (bytes, _) = fetch_avatar(
                &info.user,
                info.member_avatar.as_deref(),
                info.guild_id,
                avatar_size,
                false,
            )
            .await;
            slot.insert(bytes.as_deref().and_then(decode_image));
        }
        entries.push(LineEntry {
            name: message_display_name(msg),
            username: msg.author.name.clone(),
            text,
            created_epoch: Some(msg.timestamp.timestamp()),
            avatar: avatar_cache.get(&author_key).cloned().flatten(),
            author_key: Some(author_key),
            segments: if with_media { Some(segments) } else { None },
            emoji_images,
            images,
            stickers,
        });
    }
    entries
}

/// チェーン前提フォーマットの生成結果。
pub enum ChainOutcome {
    Built(BuiltFile),
    Refused,
    Failed,
}

/// line / pair / versus の生成 (_miq_line_file_for 等)。
pub async fn chain_file_for(
    http: &serenity::Context,
    data: &Data,
    target: &Message,
    requester_id: u64,
    prefs: &MiqPrefs,
    route: BuildRoute,
    bot_name: Option<&str>,
) -> ChainOutcome {
    let chain = collect_chain(http, target).await;
    if chain_refused(data, &chain, requester_id) {
        return ChainOutcome::Refused;
    }
    let (_opts, styles) = render_setup(data, prefs, bot_name);
    let fmt = match route {
        BuildRoute::Line => "line",
        BuildRoute::Pair => "pair",
        _ => "versus",
    };
    let (entries, png) = match route {
        BuildRoute::Line => {
            let entries = build_line_entries(&chain, 128, true).await;
            if entries.is_empty() {
                return ChainOutcome::Failed;
            }
            let png = render_line::render_line(&entries, &styles);
            (entries, png)
        }
        BuildRoute::Pair | BuildRoute::Versus => {
            let mut entries = build_line_entries(&chain, 256, false).await;
            if entries.len() > 2 {
                entries = entries.split_off(entries.len() - 2);
            }
            if entries.is_empty() {
                return ChainOutcome::Failed;
            }
            let png = if route == BuildRoute::Pair {
                render_line::render_pair(&entries, &styles)
            } else {
                render_line::render_versus(&entries, &styles)
            };
            (entries, png)
        }
        _ => return ChainOutcome::Failed,
    };
    let _ = entries;
    ChainOutcome::Built(BuiltFile {
        bytes: apply_ago_overlay(png),
        filename: output_filename(route, false),
        resolved_format: fmt.to_string(),
    })
}

/// 生成ディスパッチ (コンテキストメニュー/返信/再生成の共通経路)。
/// fmt は解決済みの実フォーマット。戻り値は chain 系の拒否を含む。
pub async fn generate_for_target(
    ctx: &serenity::Context,
    data: &Data,
    target: &Message,
    requester_id: u64,
    prefs: &MiqPrefs,
    fmt: &str,
    bot_name: Option<&str>,
) -> ChainOutcome {
    let route = route_for_format(fmt);
    match route {
        BuildRoute::Line | BuildRoute::Pair | BuildRoute::Versus => {
            chain_file_for(ctx, data, target, requester_id, prefs, route, bot_name).await
        }
        _ => {
            let text = clean_text(Some(&clean_content(ctx, target).await));
            let info = author_info(target);
            let mut eff = prefs.clone();
            eff.format = fmt.to_string();
            match build_file(
                data,
                &info,
                &text,
                &eff,
                bot_name,
                Some(target.timestamp.timestamp()),
            )
            .await
            {
                Some(file) => ChainOutcome::Built(file),
                None => ChainOutcome::Failed,
            }
        }
    }
}

// ------------------------------------------------------------
// UI 構築 (MiqOutputView / MiqSettingsView / MiqRefuseView)
// ------------------------------------------------------------

fn onoff(value: bool) -> &'static str {
    if value {
        "ON"
    } else {
        "OFF"
    }
}

fn prefs_get(prefs: &MiqPrefs, field: &str) -> bool {
    match field {
        "grayscale" => prefs.grayscale,
        "color_text" => prefs.color_text,
        "flip" => prefs.flip,
        "bold" => prefs.bold,
        "full" => prefs.full,
        "gif" => prefs.gif,
        "refuse" => prefs.refuse,
        _ => false,
    }
}

fn prefs_set(prefs: &mut MiqPrefs, field: &str, value: bool) {
    match field {
        "grayscale" => prefs.grayscale = value,
        "color_text" => prefs.color_text = value,
        "flip" => prefs.flip = value,
        "bold" => prefs.bold = value,
        "full" => prefs.full = value,
        "gif" => prefs.gif = value,
        "refuse" => prefs.refuse = value,
        _ => {}
    }
}

/// MIQ_FORMATS / MIQ_THEMES の絵文字文字列を ReactionType にする。
fn select_emoji(raw: &str) -> Option<ReactionType> {
    if raw.starts_with("<:") || raw.starts_with("<a:") {
        let animated = raw.starts_with("<a:");
        let inner = raw.strip_suffix('>')?.get(2..)?;
        let (name, id) = inner.rsplit_once(':')?;
        let id: u64 = id.parse().ok()?;
        Some(ReactionType::Custom {
            animated,
            id: EmojiId::new(id),
            name: Some(name.to_string()),
        })
    } else if raw.is_empty() {
        None
    } else {
        Some(ReactionType::Unicode(raw.to_string()))
    }
}

fn format_options(current: &str) -> Vec<CreateSelectMenuOption> {
    MIQ_FORMATS
        .iter()
        .map(|(key, label, emoji)| {
            let mut opt =
                CreateSelectMenuOption::new(*label, *key).default_selection(*key == current);
            if let Some(e) = select_emoji(emoji) {
                opt = opt.emoji(e);
            }
            opt
        })
        .collect()
}

/// 生成メッセージの操作コンポーネント (MiqOutputView)。
pub fn output_components(current_format: &str) -> Vec<CreateActionRow> {
    let select = CreateSelectMenu::new(
        "miq_output:format",
        CreateSelectMenuKind::String {
            options: format_options(current_format),
        },
    )
    .placeholder("フォーマットを変更して再生成");
    let delete = CreateButton::new("miq_output:delete")
        .label("削除")
        .emoji(ReactionType::Unicode("🗑️".to_string()))
        .style(ButtonStyle::Danger);
    vec![
        CreateActionRow::SelectMenu(select),
        CreateActionRow::Buttons(vec![delete]),
    ]
}

/// トグルボタン (MiqToggleButton)。danger は refuse 用。
fn toggle_button(custom_id: String, label: &str, on: bool, danger: bool) -> CreateButton {
    let style = if on {
        if danger {
            ButtonStyle::Danger
        } else {
            ButtonStyle::Primary
        }
    } else {
        ButtonStyle::Secondary
    };
    CreateButton::new(custom_id)
        .label(format!("{label}: {}", onoff(on)))
        .style(style)
}

/// 設定パネルの Embed とコンポーネント (MiqSettingsView)。
pub fn settings_panel(
    prefs: &MiqPrefs,
    fonts: &[FontOption],
) -> (CreateEmbed, Vec<CreateActionRow>) {
    let embed = CreateEmbed::new()
        .title("MIQ設定")
        .description(settings_summary(prefs, fonts))
        .color(0xFFFFFF);
    let mut rows: Vec<CreateActionRow> = Vec::new();
    let toggles: Vec<CreateButton> = MIQ_TOGGLES
        .iter()
        .map(|(key, label)| {
            toggle_button(
                format!("miq_settings:toggle:{key}"),
                label,
                prefs_get(prefs, key),
                false,
            )
        })
        .collect();
    rows.push(CreateActionRow::Buttons(toggles));

    let current_font = current_font_key(prefs.font.as_deref(), fonts);
    let font_options: Vec<CreateSelectMenuOption> = fonts
        .iter()
        .map(|f| {
            CreateSelectMenuOption::new(format!("{} ({})", f.label, f.key), f.key.clone())
                .default_selection(Some(&f.key) == current_font.as_ref())
        })
        .collect();
    if !font_options.is_empty() {
        rows.push(CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "miq_settings:font",
                CreateSelectMenuKind::String {
                    options: font_options,
                },
            )
            .placeholder("フォントを選択"),
        ));
    }
    let theme_options: Vec<CreateSelectMenuOption> = MIQ_THEMES
        .iter()
        .map(|(key, label, emoji, _, _)| {
            let mut opt =
                CreateSelectMenuOption::new(*label, *key).default_selection(*key == prefs.theme);
            if let Some(e) = select_emoji(emoji) {
                opt = opt.emoji(e);
            }
            opt
        })
        .collect();
    rows.push(CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "miq_settings:theme",
            CreateSelectMenuKind::String {
                options: theme_options,
            },
        )
        .placeholder("配色を選択"),
    ));
    rows.push(CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "miq_settings:format",
            CreateSelectMenuKind::String {
                options: format_options(&prefs.format),
            },
        )
        .placeholder("フォーマットを選択"),
    ));
    rows.push(CreateActionRow::Buttons(vec![
        toggle_button(
            "miq_settings:toggle:gif".to_string(),
            "GIF出力",
            prefs.gif,
            false,
        ),
        toggle_button(
            "miq_settings:toggle:refuse".to_string(),
            "引用を拒否",
            prefs.refuse,
            true,
        ),
        CreateButton::new("miq_settings:preview")
            .label("プレビュー")
            .emoji(ReactionType::Unicode("🖼️".to_string()))
            .style(ButtonStyle::Success),
        CreateButton::new("miq_settings:reset")
            .label("見た目を初期化")
            .style(ButtonStyle::Secondary),
    ]));
    (embed, rows)
}

/// 引用拒否パネルの Embed とコンポーネント (MiqRefuseView)。
pub fn refuse_panel(prefs: &MiqPrefs) -> (CreateEmbed, Vec<CreateActionRow>) {
    let embed = CreateEmbed::new()
        .title("MIQ引用拒否設定")
        .description(refuse_summary(prefs.refuse))
        .color(0xFFFFFF);
    let rows = vec![CreateActionRow::Buttons(vec![toggle_button(
        "miq_refuse:toggle".to_string(),
        "引用を拒否",
        prefs.refuse,
        true,
    )])];
    (embed, rows)
}

// ------------------------------------------------------------
// 状態登録の補助
// ------------------------------------------------------------

fn register_output(data: &Data, message_id: u64, output: MiqOutput) {
    let mut feature = data.miq.lock().unwrap();
    // 失効した操作状態は掃除する (3600秒)
    feature
        .outputs
        .retain(|_, o| o.created.elapsed() < Duration::from_secs(MIQ_OUTPUT_TIMEOUT as u64));
    feature.outputs.insert(message_id, output);
}

pub(crate) fn register_panel(data: &Data, message_id: u64, user_id: u64, kind: PanelKind) {
    let mut feature = data.miq.lock().unwrap();
    feature
        .panels
        .retain(|_, p| p.created.elapsed() < Duration::from_secs(300));
    feature.panels.insert(
        message_id,
        PanelOwner {
            user_id,
            kind,
            created: Instant::now(),
        },
    );
}

fn cooldown_ok(data: &Data, user_id: u64) -> bool {
    let now = data.monotonic_now();
    data.miq.lock().unwrap().cooldown.check(user_id as i64, now)
}

fn bot_name(ctx: &serenity::Context) -> Option<String> {
    Some(ctx.cache.current_user().name.clone())
}

/// 生成物を poise の返信として送り、操作状態を登録する。
async fn send_generated(
    ctx: Context<'_>,
    file: BuiltFile,
    requester_id: u64,
    target: &Message,
) -> Result<(), Error> {
    let format = file.resolved_format.clone();
    let handle = ctx
        .send(
            poise::CreateReply::default()
                .attachment(CreateAttachment::bytes(
                    file.bytes,
                    file.filename.to_string(),
                ))
                .components(output_components(&format)),
        )
        .await?;
    let sent = handle.into_message().await?;
    register_output(
        ctx.data(),
        sent.id.get(),
        MiqOutput {
            requester_id,
            target_author_id: Some(target.author.id.get()),
            channel_id: target.channel_id.get(),
            target_message_id: target.id.get(),
            current_format: format,
            created: Instant::now(),
        },
    );
    Ok(())
}

// ------------------------------------------------------------
// コマンド入口 (ContextMenu / /general パネルの代替コマンド)
// ------------------------------------------------------------

/// メッセージの右クリックメニュー「引用画像にする」 (miq_context)。
#[poise::command(context_menu_command = "引用画像にする")]
pub async fn miq_context(ctx: Context<'_>, msg: Message) -> Result<(), Error> {
    let data = ctx.data();
    let http = ctx.serenity_context();
    let requester = ctx.author();
    let requester_id = requester.id.get();
    let author_id = msg.author.id.get();

    if author_id != requester_id && is_refusing(data, Some(author_id)) {
        ctx.send(
            poise::CreateReply::default()
                .content("このユーザーは引用画像(MIQ)を拒否しています。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let prefs = prefs_of(data, requester_id);
    let fmt = resolve_format_str(Some(&prefs.format), &mut rand::thread_rng());
    let text = clean_text(Some(&clean_content(http, &msg).await));
    if fmt == "line" {
        if text.is_empty() && !message_has_media(&msg) {
            ctx.send(
                poise::CreateReply::default()
                    .content("文字・画像・スタンプのあるメッセージを選んでください。")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    } else if text.is_empty() {
        ctx.send(
            poise::CreateReply::default()
                .content("文字のあるメッセージを選んでください(画像や埋め込みだけのメッセージは引用できません)。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    if !cooldown_ok(data, requester_id) {
        ctx.send(
            poise::CreateReply::default()
                .content("少し待ってからもう一度お試しください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    ctx.defer().await?;
    let mut eff = prefs.clone();
    eff.format = fmt.clone();
    let outcome = generate_for_target(
        http,
        data,
        &msg,
        requester_id,
        &eff,
        &fmt,
        bot_name(http).as_deref(),
    )
    .await;
    match outcome {
        ChainOutcome::Refused => {
            ctx.send(
                poise::CreateReply::default()
                    .content("このユーザーは引用画像(MIQ)を拒否しています。"),
            )
            .await?;
        }
        ChainOutcome::Failed => {
            ctx.send(poise::CreateReply::default().content("引用画像を作れませんでした。"))
                .await?;
        }
        ChainOutcome::Built(file) => {
            send_generated(ctx, file, requester_id, &msg).await?;
        }
    }
    Ok(())
}

/// MIQ 作成モーダルを開く (general:miq_create の代替入口)。
#[poise::command(slash_command)]
pub async fn miq_create(ctx: Context<'_>) -> Result<(), Error> {
    let Context::Application(app_ctx) = ctx else {
        return Ok(());
    };
    let http = app_ctx.serenity_context;
    let shard = http.shard.clone();
    let author = app_ctx.interaction.user.id;
    let modal = CreateModal::new("miq:create", "MIQ（メッセージ画像化）").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Paragraph, "画像化するテキスト", "text")
                .max_length(400)
                .placeholder("例: その発言、画像に残しておきます"),
        ),
    ]);
    app_ctx
        .interaction
        .create_response(http, CreateInteractionResponse::Modal(modal))
        .await?;
    let submit = serenity::collector::ModalInteractionCollector::new(&shard)
        .author_id(author)
        .timeout(Duration::from_secs(300))
        .filter(|i| i.data.custom_id == "miq:create")
        .await;
    let Some(submit) = submit else {
        return Ok(());
    };
    let raw = modal_field(&submit, "text");
    let text = raw.trim();
    if text.is_empty() {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("テキストを入力してください。")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    // _miq_create_done
    let data = app_ctx.data;
    let user = &submit.user;
    let user_id = user.id.get();
    let cleaned = clean_text(Some(text));
    if cleaned.is_empty() {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("文字のあるテキストを入力してください。")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    if !cooldown_ok(data, user_id) {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("少し待ってからもう一度お試しください。")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    submit
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    let prefs = prefs_of(data, user_id);
    let member = submit.member.as_ref();
    let info = AuthorInfo {
        display_name: user_display_name(user, member.and_then(|m| m.nick.as_deref())),
        username: user.name.clone(),
        member_avatar: member.and_then(|m| m.avatar).map(|h| h.to_string()),
        guild_id: submit.guild_id.map(|g| g.get()),
        user: user.clone(),
    };
    let file = build_file(
        data,
        &info,
        &cleaned,
        &prefs,
        bot_name(http).as_deref(),
        None,
    )
    .await;
    match file {
        None => {
            submit
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content("引用画像を作れませんでした。時間をおいて再試行してください。"),
                )
                .await?;
        }
        Some(file) => {
            submit
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new().add_file(
                        CreateAttachment::bytes(file.bytes, file.filename.to_string()),
                    ),
                )
                .await?;
        }
    }
    Ok(())
}

/// /general dispatch 用: コンポーネント起点で MIQ 作成モーダルを開く
/// （miq_create スラッシュと同じ後処理）。
pub async fn open_create_modal(
    http: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
) -> Result<(), Error> {
    let shard = http.shard.clone();
    let author = source.user().id;
    let modal = CreateModal::new("miq:create", "MIQ（メッセージ画像化）").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Paragraph, "画像化するテキスト", "text")
                .max_length(400)
                .placeholder("例: その発言、画像に残しておきます"),
        ),
    ]);
    if source.is_message() {
        // メッセージ起点ではモーダルを出せない（Python 版 send_modal の
        // 案内文と同じ扱い）。
        source
            .respond_with(
                http,
                Some(crate::features::action_source::MODAL_REQUIRED_NOTICE.to_string()),
                None,
                Vec::new(),
                Vec::new(),
                false,
            )
            .await;
        return Ok(());
    }
    let modal_response = match source {
        crate::features::action_source::ActionSource::Component(i) => {
            i.create_response(http, CreateInteractionResponse::Modal(modal))
                .await
        }
        crate::features::action_source::ActionSource::Command(i) => {
            i.create_response(http, CreateInteractionResponse::Modal(modal))
                .await
        }
        _ => return Ok(()),
    };
    modal_response?;
    let submit = serenity::collector::ModalInteractionCollector::new(&shard)
        .author_id(author)
        .timeout(Duration::from_secs(300))
        .filter(|i| i.data.custom_id == "miq:create")
        .await;
    let Some(submit) = submit else {
        return Ok(());
    };
    let raw = modal_field(&submit, "text");
    let text = raw.trim();
    if text.is_empty() {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("テキストを入力してください。")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    let user = &submit.user;
    let user_id = user.id.get();
    let cleaned = clean_text(Some(text));
    if cleaned.is_empty() {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("文字のあるテキストを入力してください。")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    if !cooldown_ok(data, user_id) {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("少し待ってからもう一度お試しください。")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    submit
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    let prefs = prefs_of(data, user_id);
    let member = submit.member.as_ref();
    let info = AuthorInfo {
        display_name: user_display_name(user, member.and_then(|m| m.nick.as_deref())),
        username: user.name.clone(),
        member_avatar: member.and_then(|m| m.avatar).map(|h| h.to_string()),
        guild_id: submit.guild_id.map(|g| g.get()),
        user: user.clone(),
    };
    let file = build_file(
        data,
        &info,
        &cleaned,
        &prefs,
        bot_name(http).as_deref(),
        None,
    )
    .await;
    match file {
        None => {
            submit
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content("引用画像を作れませんでした。時間をおいて再試行してください。"),
                )
                .await?;
        }
        Some(file) => {
            submit
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new().add_file(
                        CreateAttachment::bytes(file.bytes, file.filename.to_string()),
                    ),
                )
                .await?;
        }
    }
    Ok(())
}

/// モーダルの入力欄の値を取り出す。
fn modal_field(submit: &serenity::ModalInteraction, custom_id: &str) -> String {
    for row in &submit.data.components {
        for component in &row.components {
            if let serenity::ActionRowComponent::InputText(input) = component {
                if input.custom_id == custom_id {
                    return input.value.clone().unwrap_or_default();
                }
            }
        }
    }
    String::new()
}

/// /general dispatch 用: 設定パネルの (Embed, 部品) を組み立てる。
pub fn settings_panel_for(data: &Data, user_id: u64) -> (CreateEmbed, Vec<CreateActionRow>) {
    let prefs = prefs_of(data, user_id);
    let fonts = data.miq.lock().unwrap().font_options();
    settings_panel(&prefs, &fonts)
}

/// /general dispatch 用: 引用拒否パネルの (Embed, 部品) を組み立てる。
pub fn refuse_panel_for(data: &Data, user_id: u64) -> (CreateEmbed, Vec<CreateActionRow>) {
    let prefs = prefs_of(data, user_id);
    refuse_panel(&prefs)
}

/// MIQ設定パネルを開く (general:miq_settings の代替入口、ephemeral)。
#[poise::command(slash_command)]
pub async fn miq_settings(ctx: Context<'_>) -> Result<(), Error> {
    let data = ctx.data();
    let user_id = ctx.author().id.get();
    let prefs = prefs_of(data, user_id);
    let fonts = data.miq.lock().unwrap().font_options();
    let (embed, rows) = settings_panel(&prefs, &fonts);
    let sent = crate::features::panel_v2::send_panel_initial(ctx, embed, rows, true).await?;
    register_panel(data, sent.id.get(), user_id, PanelKind::Settings);
    Ok(())
}

/// MIQ引用拒否パネルを開く (general:miq_refuse の代替入口、公開)。
#[poise::command(slash_command)]
pub async fn miq_refuse(ctx: Context<'_>) -> Result<(), Error> {
    let data = ctx.data();
    let user_id = ctx.author().id.get();
    let prefs = prefs_of(data, user_id);
    let (embed, rows) = refuse_panel(&prefs);
    let sent = crate::features::panel_v2::send_panel_initial(ctx, embed, rows, false).await?;
    register_panel(data, sent.id.get(), user_id, PanelKind::Refuse);
    Ok(())
}

// ------------------------------------------------------------
// 返信トリガー (on_message の _miq_from_reply)
// ------------------------------------------------------------

/// 8秒後に消える返信を送る (delete_after=8 相当)。
async fn reply_temp(ctx: &serenity::Context, msg: &Message, text: &str) {
    let builder = CreateMessage::new()
        .content(text)
        .reference_message(msg)
        .allowed_mentions(serenity::CreateAllowedMentions::new());
    if let Ok(sent) = msg.channel_id.send_message(ctx, builder).await {
        let http = ctx.http.clone();
        let channel_id = sent.channel_id;
        let message_id = sent.id;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(8)).await;
            let _ = channel_id.delete_message(&http, message_id).await;
        });
    }
}

/// 返信して `@BOT miq` と送られたメッセージの処理。
pub async fn handle_message(ctx: &serenity::Context, msg: &Message, data: &Data) {
    if let Err(error) = handle_message_inner(ctx, msg, data).await {
        tracing::debug!("MIQ: 返信での引用生成に失敗しました: {error}");
    }
}

async fn handle_message_inner(
    ctx: &serenity::Context,
    msg: &Message,
    data: &Data,
) -> Result<(), Error> {
    let bot_id = ctx.cache.current_user().id.get();
    if !is_miq_trigger(
        &msg.content,
        msg.message_reference.is_some(),
        Some(bot_id as i64),
    ) {
        return Ok(());
    }
    let Some(reference) = &msg.message_reference else {
        return Ok(());
    };
    let Some(ref_id) = reference.message_id else {
        return Ok(());
    };
    let target = if let Some(resolved) = &msg.referenced_message {
        (**resolved).clone()
    } else {
        msg.channel_id.message(ctx, ref_id).await?
    };
    let requester_id = msg.author.id.get();
    let author_id = target.author.id.get();
    if author_id != requester_id && is_refusing(data, Some(author_id)) {
        reply_temp(ctx, msg, "このユーザーは引用画像(MIQ)を拒否しています。").await;
        return Ok(());
    }
    let prefs = prefs_of(data, requester_id);
    let fmt = resolve_format_str(Some(&prefs.format), &mut rand::thread_rng());
    let text = clean_text(Some(&clean_content(ctx, &target).await));
    if fmt == "line" {
        if text.is_empty() && !message_has_media(&target) {
            reply_temp(
                ctx,
                msg,
                "文字・画像・スタンプのあるメッセージに返信してください。",
            )
            .await;
            return Ok(());
        }
    } else if text.is_empty() {
        reply_temp(ctx, msg, "文字のあるメッセージに返信してください。").await;
        return Ok(());
    }
    if !cooldown_ok(data, requester_id) {
        return Ok(());
    }
    let mut eff = prefs.clone();
    eff.format = fmt.clone();
    let _typing = msg.channel_id.start_typing(&ctx.http);
    let outcome = generate_for_target(
        ctx,
        data,
        &target,
        requester_id,
        &eff,
        &fmt,
        bot_name(ctx).as_deref(),
    )
    .await;
    match outcome {
        ChainOutcome::Refused => {
            reply_temp(ctx, msg, "このユーザーは引用画像(MIQ)を拒否しています。").await;
        }
        ChainOutcome::Failed => {}
        ChainOutcome::Built(file) => {
            let format = file.resolved_format.clone();
            let builder = CreateMessage::new()
                .reference_message(msg)
                .allowed_mentions(serenity::CreateAllowedMentions::new())
                .add_file(CreateAttachment::bytes(
                    file.bytes,
                    file.filename.to_string(),
                ))
                .components(output_components(&format));
            if let Ok(sent) = msg.channel_id.send_message(ctx, builder).await {
                register_output(
                    data,
                    sent.id.get(),
                    MiqOutput {
                        requester_id,
                        target_author_id: Some(author_id),
                        channel_id: target.channel_id.get(),
                        target_message_id: target.id.get(),
                        current_format: format,
                        created: Instant::now(),
                    },
                );
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------
// 永続コンポーネント (miq_output: / miq_settings: / miq_refuse:)
// ------------------------------------------------------------

async fn respond_ephemeral(
    ctx: &serenity::Context,
    interaction: &ComponentInteraction,
    text: &str,
) {
    let _ = interaction
        .create_response(
            ctx,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(text)
                    .ephemeral(true),
            ),
        )
        .await;
}

async fn followup_ephemeral(
    ctx: &serenity::Context,
    interaction: &ComponentInteraction,
    text: &str,
) {
    let _ = interaction
        .create_followup(
            ctx,
            serenity::CreateInteractionResponseFollowup::new()
                .content(text)
                .ephemeral(true),
        )
        .await;
}

fn select_values(interaction: &ComponentInteraction) -> Vec<String> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.clone(),
        _ => Vec::new(),
    }
}

/// `miq_` で始まる custom_id のコンポーネント処理 (main.rs から呼ばれる)。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) {
    let custom_id = interaction.data.custom_id.as_str();
    let result = if custom_id.starts_with("miq_output:") {
        handle_output_component(ctx, data, interaction).await
    } else if custom_id.starts_with("miq_settings:") {
        handle_settings_component(ctx, data, interaction).await
    } else if custom_id.starts_with("miq_refuse:") {
        handle_refuse_component(ctx, data, interaction).await
    } else {
        Ok(())
    };
    if let Err(error) = result {
        tracing::error!("MIQのコンポーネント処理に失敗しました ({custom_id}): {error}");
    }
}

async fn handle_output_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let message_id = interaction.message.id.get();
    let snapshot = {
        let feature = data.miq.lock().unwrap();
        feature.outputs.get(&message_id).map(|o| {
            (
                o.requester_id,
                o.target_author_id,
                o.channel_id,
                o.target_message_id,
                o.created.elapsed(),
            )
        })
    };
    let Some((requester_id, target_author_id, channel_id, target_message_id, elapsed)) = snapshot
    else {
        respond_ephemeral(ctx, interaction, "この操作は期限切れです。").await;
        return Ok(());
    };
    if elapsed >= Duration::from_secs(MIQ_OUTPUT_TIMEOUT as u64) {
        data.miq.lock().unwrap().outputs.remove(&message_id);
        respond_ephemeral(ctx, interaction, "この操作は期限切れです。").await;
        return Ok(());
    }
    let user_id = interaction.user.id.get();
    let is_delete = interaction.data.custom_id == "miq_output:delete";
    let action_label = if is_delete {
        "削除"
    } else {
        "フォーマット変更"
    };
    if !output_can_manage(
        Some(user_id as i64),
        Some(requester_id as i64),
        target_author_id.map(|v| v as i64),
    ) {
        respond_ephemeral(
            ctx,
            interaction,
            &format!("MIQした人か、MIQされた人だけが{action_label}できます。"),
        )
        .await;
        return Ok(());
    }

    if is_delete {
        interaction
            .create_response(
                ctx,
                CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
            )
            .await?;
        let message = interaction.message.clone();
        let _ = message.delete(ctx).await;
        data.miq.lock().unwrap().outputs.remove(&message_id);
        return Ok(());
    }

    // フォーマット変更して再生成 (MiqOutputView.handle_format)
    let values = select_values(interaction);
    let Some(selected) = values.first() else {
        return Ok(());
    };
    interaction
        .create_response(
            ctx,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    let target = match serenity::ChannelId::new(channel_id)
        .message(ctx, serenity::MessageId::new(target_message_id))
        .await
    {
        Ok(m) => m,
        Err(_) => {
            followup_ephemeral(ctx, interaction, "対象のメッセージが見つかりませんでした。").await;
            return Ok(());
        }
    };
    // _miq_regenerate_file
    let author_id = target.author.id.get();
    if author_id != requester_id && is_refusing(data, Some(author_id)) {
        followup_ephemeral(
            ctx,
            interaction,
            "このユーザーは引用画像(MIQ)を拒否しています。",
        )
        .await;
        return Ok(());
    }
    let prefs = prefs_of(data, requester_id);
    let fmt = resolve_format_str(Some(selected.as_str()), &mut rand::thread_rng());
    let text = clean_text(Some(&clean_content(ctx, &target).await));
    if fmt == "line" {
        if text.is_empty() && !message_has_media(&target) {
            followup_ephemeral(
                ctx,
                interaction,
                "文字・画像・スタンプのあるメッセージではないため、LINE風では再生成できません。",
            )
            .await;
            return Ok(());
        }
    } else if text.is_empty() {
        followup_ephemeral(
            ctx,
            interaction,
            "文字のあるメッセージではないため、このフォーマットでは再生成できません。",
        )
        .await;
        return Ok(());
    }
    let mut eff = prefs.clone();
    eff.format = fmt.clone();
    let outcome = generate_for_target(
        ctx,
        data,
        &target,
        requester_id,
        &eff,
        &fmt,
        bot_name(ctx).as_deref(),
    )
    .await;
    let file = match outcome {
        ChainOutcome::Refused => {
            followup_ephemeral(
                ctx,
                interaction,
                "このユーザーは引用画像(MIQ)を拒否しています。",
            )
            .await;
            return Ok(());
        }
        ChainOutcome::Failed => {
            followup_ephemeral(
                ctx,
                interaction,
                "引用画像を作れませんでした。時間をおいて再試行してください。",
            )
            .await;
            return Ok(());
        }
        ChainOutcome::Built(file) => file,
    };
    let resolved = file.resolved_format.clone();
    {
        let mut feature = data.miq.lock().unwrap();
        if let Some(output) = feature.outputs.get_mut(&message_id) {
            output.current_format = resolved.clone();
        }
    }
    let mut message = interaction.message.clone();
    let edit = EditMessage::new()
        .remove_all_attachments()
        .new_attachment(CreateAttachment::bytes(
            file.bytes,
            file.filename.to_string(),
        ))
        .components(output_components(&resolved));
    if message.edit(ctx, edit).await.is_err() {
        followup_ephemeral(ctx, interaction, "画像の差し替えに失敗しました。").await;
    }
    Ok(())
}

/// パネルの所有者を確認する。所有者でなければ None。
fn panel_owner(data: &Data, message_id: u64, kind: PanelKind) -> Option<u64> {
    let feature = data.miq.lock().unwrap();
    feature
        .panels
        .get(&message_id)
        .filter(|p| p.kind == kind)
        .map(|p| p.user_id)
}

async fn handle_settings_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let message_id = interaction.message.id.get();
    let user_id = interaction.user.id.get();
    // interaction_check: 操作はパネルを開いた本人のみ (不一致は無応答)
    match panel_owner(data, message_id, PanelKind::Settings) {
        Some(owner) if owner == user_id => {}
        _ => return Ok(()),
    }
    let custom_id = interaction.data.custom_id.as_str();

    if custom_id == "miq_settings:preview" {
        return handle_settings_preview(ctx, data, interaction).await;
    }

    let mut prefs = prefs_of(data, user_id);
    if let Some(field) = custom_id.strip_prefix("miq_settings:toggle:") {
        let field = field.to_string();
        let current = prefs_get(&prefs, &field);
        prefs_set(&mut prefs, &field, !current);
    } else if custom_id == "miq_settings:font" {
        if let Some(v) = select_values(interaction).first() {
            prefs.font = Some(v.clone());
        }
    } else if custom_id == "miq_settings:theme" {
        if let Some(v) = select_values(interaction).first() {
            prefs.theme = v.clone();
        }
    } else if custom_id == "miq_settings:format" {
        if let Some(v) = select_values(interaction).first() {
            prefs.format = v.clone();
        }
    } else if custom_id == "miq_settings:reset" {
        let refuse = prefs.refuse;
        prefs = MiqPrefs {
            refuse,
            ..MiqPrefs::default()
        };
    } else {
        return Ok(());
    }
    // commit: 保存してパネルを再描画する
    let ok = data.miq.lock().unwrap().store.save_prefs(user_id, &prefs);
    let fonts = data.miq.lock().unwrap().font_options();
    let (embed, rows) = settings_panel(&prefs, &fonts);
    crate::shared::cv2::respond_update(
        &ctx.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&embed, &rows),
    )
    .await?;
    if !ok {
        followup_ephemeral(
            ctx,
            interaction,
            "設定の保存に失敗しました。時間をおいて再試行してください。",
        )
        .await;
    }
    Ok(())
}

/// 設定パネルのプレビュー (MiqPreviewButton)。
async fn handle_settings_preview(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let user_id = interaction.user.id.get();
    interaction
        .create_response(
            ctx,
            CreateInteractionResponse::Defer(
                CreateInteractionResponseMessage::new().ephemeral(true),
            ),
        )
        .await?;
    let prefs = prefs_of(data, user_id);
    let resolved = resolve_format_str(Some(&prefs.format), &mut rand::thread_rng());
    let (_opts, styles) = render_setup(data, &prefs, bot_name(ctx).as_deref());
    let member = interaction.member.as_ref();
    let self_name = user_display_name(&interaction.user, member.and_then(|m| m.nick.as_deref()));
    let file: Option<BuiltFile> = match resolved.as_str() {
        "line" | "pair" | "versus" => {
            let avatar_size = if resolved == "line" { 128 } else { 256 };
            let (bytes, _) = fetch_avatar(
                &interaction.user,
                member
                    .and_then(|m| m.avatar.as_ref())
                    .map(|h| h.to_string())
                    .as_deref(),
                interaction.guild_id.map(|g| g.get()),
                avatar_size,
                false,
            )
            .await;
            let avatar = bytes.as_deref().and_then(decode_image);
            let sample = |name: &str, username: &str, text: &str, key: u64| LineEntry {
                name: name.to_string(),
                username: username.to_string(),
                text: text.to_string(),
                created_epoch: Some(now_epoch()),
                avatar: None,
                author_key: Some(key),
                segments: None,
                emoji_images: HashMap::new(),
                images: Vec::new(),
                stickers: Vec::new(),
            };
            let mut own = sample(
                &self_name,
                &interaction.user.name,
                if resolved == "line" {
                    "プレビューです。\n見た目の確認ができます。"
                } else {
                    "プレビューです。見た目の確認ができます。"
                },
                user_id,
            );
            own.avatar = avatar;
            let entries = match resolved.as_str() {
                "line" => {
                    let other = sample("サンプル", "", "こんにちは！", u64::MAX - 1);
                    vec![other, own]
                }
                "pair" => {
                    let other = sample("サンプル", "sample", "人間の作り方を教えて", u64::MAX - 1);
                    vec![other, own]
                }
                _ => {
                    let other = sample("サンプル", "sample", "勝負しようぜ", u64::MAX - 1);
                    vec![other, own]
                }
            };
            let route = route_for_format(&resolved);
            let png = match resolved.as_str() {
                "line" => render_line::render_line(&entries, &styles),
                "pair" => render_line::render_pair(&entries, &styles),
                _ => render_line::render_versus(&entries, &styles),
            };
            Some(BuiltFile {
                bytes: apply_ago_overlay(png),
                filename: output_filename(route, false),
                resolved_format: resolved.clone(),
            })
        }
        _ => {
            let mut eff = prefs.clone();
            eff.format = resolved.clone();
            let info = AuthorInfo {
                display_name: self_name,
                username: interaction.user.name.clone(),
                member_avatar: member.and_then(|m| m.avatar).map(|h| h.to_string()),
                guild_id: interaction.guild_id.map(|g| g.get()),
                user: interaction.user.clone(),
            };
            build_file(
                data,
                &info,
                "プレビューです。\n見た目の確認ができます。",
                &eff,
                bot_name(ctx).as_deref(),
                None,
            )
            .await
        }
    };
    match file {
        None => {
            followup_ephemeral(
                ctx,
                interaction,
                "プレビューを作れませんでした。時間をおいて再試行してください。",
            )
            .await;
        }
        Some(file) => {
            let _ = interaction
                .create_followup(
                    ctx,
                    serenity::CreateInteractionResponseFollowup::new()
                        .add_file(CreateAttachment::bytes(
                            file.bytes,
                            file.filename.to_string(),
                        ))
                        .ephemeral(true),
                )
                .await;
        }
    }
    Ok(())
}

async fn handle_refuse_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    if interaction.data.custom_id != "miq_refuse:toggle" {
        return Ok(());
    }
    let message_id = interaction.message.id.get();
    let user_id = interaction.user.id.get();
    match panel_owner(data, message_id, PanelKind::Refuse) {
        Some(owner) if owner == user_id => {}
        Some(_) => {
            respond_ephemeral(
                ctx,
                interaction,
                "この設定画面を開いたユーザーだけ変更できます。",
            )
            .await;
            return Ok(());
        }
        None => return Ok(()),
    }
    let mut prefs = prefs_of(data, user_id);
    prefs.refuse = !prefs.refuse;
    let ok = data.miq.lock().unwrap().store.save_prefs(user_id, &prefs);
    let (embed, rows) = refuse_panel(&prefs);
    crate::shared::cv2::respond_update(
        &ctx.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&embed, &rows),
    )
    .await?;
    if !ok {
        followup_ephemeral(
            ctx,
            interaction,
            "設定の保存に失敗しました。時間をおいて再試行してください。",
        )
        .await;
    }
    Ok(())
}
