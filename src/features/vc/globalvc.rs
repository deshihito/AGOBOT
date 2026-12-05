//! グローバルVCの Discord 配線。
//! 元: core/vc/globalvc/entry.py（GlobalVCCog）と配下の
//!     connect.py / rooms.py / manage.py / chat.py / audio.py /
//!     textlink.py / themes.py / lang.py / ui.py
//!
//! 仕組み: ルームは Bot 全体で共有し、参加中の各サーバーの受信音声を
//! GlobalAudioSource（logic::vc::globalvc）でミックスして、他の参加
//! サーバーのライブフィード（live.rs、キー "gvc"）へ中継する。
//! テキストチャットは Python 版どおりチャンネル↔ルームの連携
//! （TextLink）で中継する: 接続時に Webhook を作り、発言は投稿者の
//! 名前とアイコンで他サーバーの Webhook へ投稿する（handle_message、
//! 元: chat.py / textlink.py）。連携は data/gvc_state.json の
//! text_links セクションに保存する（元: voice_restore ストアの
//! gvc_text_links セクションと同じ形）。
//! ルームと参加状態も同じファイルに保存する
//! （元: voice_restore ストアの gvc_rooms / gvc_joins セクション）。
//!
//! 既知の差分:
//! - 参加状態の保存には、復旧に要る詳細（VC チャンネル・開始者）も
//!   同じファイルの join_details に併せて保存する（Python 版の
//!   gvc_joins エントリ相当）。
//! - 中継時の表示名/アイコンは PartialMember から組み立てるため、
//!   サーバー固有アバターは使わずユーザー標準のアバターになる。
//! - パネルは Components V2 ではなく Embed＋ボタン/セレクト（既定方針）。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, CreateActionRow, CreateAttachment, CreateButton, CreateEmbed, CreateInputText,
    CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, CreateWebhook,
    ExecuteWebhook, GuildId, InputTextStyle, Webhook,
};

use crate::features::{Context, Data, Error};
use crate::logic::support::common::Json as CommonJson;
use crate::logic::vc::globalvc::{
    can_delete_room, effective_filter_lang, ensure_official_rooms, room_visible,
    rotate_room_themes, safe_webhook_username, GlobalAudioSource, Json as GvcJson, RoomConfig,
    GVC_SETTINGS_SECTION, LANG_OVERRIDE_KEY, LOCALE_LABELS,
};

/// テキスト中継の連携1件（元: textlink.py の TextLink）。
/// Webhook 本体は保持できないので id と URL に分解して持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextLink {
    pub guild_id: u64,
    pub channel_id: u64,
    pub webhook_id: u64,
    pub webhook_url: String,
}

/// 参加の詳細（元: voice_restore の gvc_joins エントリ）。
/// 再起動復旧（restore.py）が接続先と開始者を引き直すために使う。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JoinDetail {
    pub voice_channel_id: u64,
    pub text_channel_id: u64,
    pub user_id: u64,
    pub user_name: String,
}

/// グローバルVC全体の状態（Bot 全体で1つ）。
pub struct GvcState {
    pub rooms: HashMap<String, RoomConfig>,
    /// ギルド → 参加中ルーム名。
    pub joins: HashMap<u64, String>,
    /// ギルド → 参加の詳細（復旧用）。
    pub join_details: HashMap<u64, JoinDetail>,
    /// ギルド → 参加通知に使うテキストチャンネル（参加記録の一部）。
    pub text_channels: HashMap<u64, u64>,
    /// ルーム名 → テキスト中継の連携（元: ROOM_TEXT_LINKS）。
    pub text_links: HashMap<String, Vec<TextLink>>,
    /// チャンネル → 連携中ルーム名（元: CHANNEL_TO_ROOM）。
    pub channel_to_room: HashMap<u64, String>,
    /// (送信元ギルド, 宛先ギルド) → ミキサー（受信基盤が使う）。
    pub mixers: HashMap<(u64, u64), GlobalAudioSource>,
    loaded: bool,
}

impl GvcState {
    pub fn new() -> Self {
        Self {
            rooms: HashMap::new(),
            joins: HashMap::new(),
            join_details: HashMap::new(),
            text_channels: HashMap::new(),
            text_links: HashMap::new(),
            channel_to_room: HashMap::new(),
            mixers: HashMap::new(),
            loaded: false,
        }
    }

    /// 保存ファイルから読み込み、公式ルームの用意とテーマ回転を行う。
    fn ensure_loaded(&mut self, now: f64) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Some(saved) = load_state_file() {
            if let Some(rooms) = saved.get("rooms").and_then(|v| v.as_object()) {
                for data in rooms.values() {
                    if let Some(room) = RoomConfig::from_dict(&to_gvc_json(data), now) {
                        self.rooms.insert(room.name.clone(), room);
                    }
                }
            }
            if let Some(joins) = saved.get("joins").and_then(|v| v.as_object()) {
                for (guild_id, room) in joins {
                    if let (Ok(guild_id), Some(room)) = (guild_id.parse::<u64>(), room.as_str()) {
                        self.joins.insert(guild_id, room.to_string());
                    }
                }
            }
            if let Some(details) = saved.get("join_details").and_then(|v| v.as_object()) {
                for (guild_id, detail) in details {
                    let Ok(guild_id) = guild_id.parse::<u64>() else {
                        continue;
                    };
                    let get_id = |key: &str| detail.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
                    self.join_details.insert(
                        guild_id,
                        JoinDetail {
                            voice_channel_id: get_id("voice_channel_id"),
                            text_channel_id: get_id("text_channel_id"),
                            user_id: get_id("user_id"),
                            user_name: detail
                                .get("user_name")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string(),
                        },
                    );
                }
            }
            // テキスト連携の復旧（元: textlink.py の _restore_text_links）。
            let (text_links, channel_to_room) = parse_text_links(&saved);
            self.text_links = text_links;
            self.channel_to_room = channel_to_room;
        }
        let existing: HashSet<String> = self.rooms.keys().cloned().collect();
        for room in ensure_official_rooms(&existing, now) {
            self.rooms.insert(room.name.clone(), room);
        }
        let today = crate::logic::vc::globalvc::theme_day(now);
        let ordinal = crate::logic::vc::globalvc::date_ordinal(today.0, today.1, today.2);
        let mut rooms: Vec<RoomConfig> = self.rooms.values().cloned().collect();
        rotate_room_themes(&mut rooms, ordinal);
        for room in rooms {
            self.rooms.insert(room.name.clone(), room);
        }
        self.save();
    }

    /// 状態を保存する（元: rooms.py の _save_rooms / _save_join）。
    fn save(&self) {
        let mut rooms = serde_json::Map::new();
        for room in self.rooms.values() {
            rooms.insert(room.name.clone(), from_gvc_json(&room.to_dict()));
        }
        let mut joins = serde_json::Map::new();
        for (guild_id, room) in &self.joins {
            joins.insert(
                guild_id.to_string(),
                serde_json::Value::String(room.clone()),
            );
        }
        // 参加の詳細（元: gvc_joins エントリの形。復旧用）。
        let mut join_details = serde_json::Map::new();
        for (guild_id, detail) in &self.join_details {
            let Some(room) = self.joins.get(guild_id) else {
                continue;
            };
            join_details.insert(
                guild_id.to_string(),
                serde_json::json!({
                    "room_name": room,
                    "voice_channel_id": detail.voice_channel_id,
                    "text_channel_id": detail.text_channel_id,
                    "user_id": detail.user_id,
                    "user_name": detail.user_name,
                }),
            );
        }
        let value = serde_json::json!({
            "rooms": rooms,
            "joins": joins,
            "join_details": join_details,
            "text_links": text_links_json(&self.text_links),
        });
        let path = state_file_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, value.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    /// ルームに参加中の他ギルド一覧。
    pub fn room_peers(&self, guild_id: u64) -> Vec<u64> {
        let Some(room) = self.joins.get(&guild_id) else {
            return Vec::new();
        };
        self.joins
            .iter()
            .filter(|(gid, r)| *r == room && **gid != guild_id)
            .map(|(gid, _)| *gid)
            .collect()
    }
}

impl Default for GvcState {
    fn default() -> Self {
        Self::new()
    }
}

fn state_file_path() -> PathBuf {
    std::env::var("GVC_STATE_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/gvc_state.json"))
}

fn load_state_file() -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(state_file_path()).ok()?;
    serde_json::from_str(&text).ok()
}

/// serde_json::Value → グローバルVC用 Json。
fn to_gvc_json(value: &serde_json::Value) -> GvcJson {
    match value {
        serde_json::Value::Null => GvcJson::Null,
        serde_json::Value::Bool(b) => GvcJson::Bool(*b),
        serde_json::Value::Number(n) => match n.as_i64() {
            Some(i) => GvcJson::Int(i),
            None => GvcJson::Num(n.as_f64().unwrap_or(0.0)),
        },
        serde_json::Value::String(s) => GvcJson::Str(s.clone()),
        serde_json::Value::Array(items) => GvcJson::Arr(items.iter().map(to_gvc_json).collect()),
        serde_json::Value::Object(map) => GvcJson::Obj(
            map.iter()
                .map(|(k, v)| (k.clone(), to_gvc_json(v)))
                .collect(),
        ),
    }
}

/// グローバルVC用 Json → serde_json::Value。
fn from_gvc_json(value: &GvcJson) -> serde_json::Value {
    match value {
        GvcJson::Null => serde_json::Value::Null,
        GvcJson::Bool(b) => serde_json::Value::Bool(*b),
        GvcJson::Int(n) => serde_json::json!(*n),
        GvcJson::Num(n) => serde_json::json!(*n),
        GvcJson::Str(s) => serde_json::Value::String(s.clone()),
        GvcJson::Arr(items) => serde_json::Value::Array(items.iter().map(from_gvc_json).collect()),
        GvcJson::Obj(pairs) => serde_json::Value::Object(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), from_gvc_json(v)))
                .collect(),
        ),
    }
}

/// テキスト連携の保存形（元: textlink.py の _persist_text_links と同じ形）。
fn text_links_json(text_links: &HashMap<String, Vec<TextLink>>) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for (room_name, links) in text_links {
        if links.is_empty() {
            continue;
        }
        let items: Vec<serde_json::Value> = links
            .iter()
            .map(|link| {
                serde_json::json!({
                    "guild_id": link.guild_id,
                    "channel_id": link.channel_id,
                    "webhook_id": link.webhook_id,
                    "webhook_url": link.webhook_url,
                })
            })
            .collect();
        out.insert(room_name.clone(), serde_json::json!({ "links": items }));
    }
    serde_json::Value::Object(out)
}

/// 保存済みテキスト連携の復旧（元: textlink.py の _restore_text_links）。
/// Webhook URL の形でない・チャンネル ID が無い・重複するリンクは読み込まない。
fn parse_text_links(
    saved: &serde_json::Value,
) -> (HashMap<String, Vec<TextLink>>, HashMap<u64, String>) {
    let mut text_links: HashMap<String, Vec<TextLink>> = HashMap::new();
    let mut channel_to_room: HashMap<u64, String> = HashMap::new();
    let Some(section) = saved.get("text_links").and_then(|v| v.as_object()) else {
        return (text_links, channel_to_room);
    };
    for (room_name, entry) in section {
        let Some(links) = entry.get("links").and_then(|v| v.as_array()) else {
            continue;
        };
        for item in links {
            let guild_id = item.get("guild_id").and_then(|v| v.as_u64());
            let channel_id = item.get("channel_id").and_then(|v| v.as_u64());
            let webhook_id = item.get("webhook_id").and_then(|v| v.as_u64());
            let webhook_url = item.get("webhook_url").and_then(|v| v.as_str());
            let (Some(guild_id), Some(channel_id), Some(webhook_url)) =
                (guild_id, channel_id, webhook_url)
            else {
                continue;
            };
            if channel_id == 0 || channel_to_room.contains_key(&channel_id) {
                continue;
            }
            if !webhook_url.contains("/api/webhooks/") {
                continue;
            }
            text_links
                .entry(room_name.clone())
                .or_default()
                .push(TextLink {
                    guild_id,
                    channel_id,
                    webhook_id: webhook_id.unwrap_or(0),
                    webhook_url: webhook_url.to_string(),
                });
            channel_to_room.insert(channel_id, room_name.clone());
        }
    }
    (text_links, channel_to_room)
}

fn now_unix() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// ギルドの言語フィルタ（guild_settings の gvc セクション）。
fn guild_filter_lang(ctx: Context<'_>, guild_id: GuildId) -> Option<String> {
    let raw = ctx
        .data()
        .guild_settings
        .get_raw_section(guild_id.get() as i64, GVC_SETTINGS_SECTION);
    let override_lang = match raw.get(LANG_OVERRIDE_KEY) {
        Some(CommonJson::Str(s)) => Some(s.as_str()),
        _ => None,
    };
    let locale = ctx
        .guild()
        .map(|g| g.preferred_locale.clone())
        .unwrap_or_else(|| "ja".to_string());
    effective_filter_lang(override_lang, &locale)
}

/// ルームへ参加する本体（コマンド/パネル/自動接続の共通処理）。
#[allow(clippy::too_many_arguments)]
pub async fn join_room(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    voice_channel_id: u64,
    text_channel_id: u64,
    room_name: &str,
    password: Option<&str>,
    user_id: u64,
    user_name: &str,
) -> Result<String, String> {
    let now = now_unix();
    let room = {
        let mut state = data.vc.gvc.lock().unwrap();
        state.ensure_loaded(now);
        state.rooms.get(room_name).cloned()
    };
    let Some(room) = room else {
        return Err("そのルームは見つかりませんでした。".to_string());
    };
    if !room.password.is_empty() && password != Some(room.password.as_str()) {
        return Err("パスワードが違います。".to_string());
    }
    {
        let state = data.vc.gvc.lock().unwrap();
        if state.joins.get(&guild_id) == Some(&room.name) {
            return Err("既にそのルームに参加しています。".to_string());
        }
        if room.max_servers > 0 {
            let count = state.joins.values().filter(|r| *r == &room.name).count();
            if count >= room.max_servers as usize {
                return Err("そのルームは満員です。".to_string());
            }
        }
    }
    // 既に別のルームにいる場合は抜けてから入り直す。
    if data.vc.gvc.lock().unwrap().joins.contains_key(&guild_id) {
        let _ = leave_room(ctx, data, guild_id).await;
    }
    super::acquire_connection(
        ctx,
        data,
        guild_id,
        voice_channel_id,
        "global",
        user_id,
        user_name,
        text_channel_id,
    )
    .await?;
    let peers = {
        let mut state = data.vc.gvc.lock().unwrap();
        state.joins.insert(guild_id, room.name.clone());
        state.join_details.insert(
            guild_id,
            JoinDetail {
                voice_channel_id,
                text_channel_id,
                user_id,
                user_name: user_name.to_string(),
            },
        );
        state.text_channels.insert(guild_id, text_channel_id);
        let peers = state.room_peers(guild_id);
        state.save();
        peers
    };
    // ルームの設定が有効なら、このテキストチャンネルもグロチャへ自動接続する
    // （元: connect.py の _auto_link_text_chat 呼び出し）。
    if room.text_chat && text_channel_id != 0 {
        auto_link_text_chat(ctx, data, guild_id, text_channel_id, &room).await;
    }
    super::live::start_feed(ctx, &data.vc, guild_id, "gvc").await;
    // 参加を他サーバーへ知らせる。
    let my_name = ctx
        .cache
        .guild(GuildId::new(guild_id))
        .map(|g| g.name.clone())
        .unwrap_or_else(|| format!("サーバー {guild_id}"));
    for peer in &peers {
        let peer_text = data.vc.gvc.lock().unwrap().text_channels.get(peer).copied();
        if let Some(peer_text) = peer_text {
            let _ = ChannelId::new(peer_text)
                .send_message(
                    ctx,
                    serenity::CreateMessage::new().content(format!(
                        "🌐 **{my_name}** がルーム「{}」に参加しました。",
                        room.name
                    )),
                )
                .await;
        }
    }
    Ok(format!(
        "🌐 ルーム「{}」に参加しました（{} サーバー接続中）。",
        room.name,
        peers.len() + 1
    ))
}

/// Bot 再起動後にルーム参加を自動復旧する（元: globalvc/restore.py の
/// restore_after_restart）。保存済みの参加状態があれば常に reconcile
/// し、復旧できないギルド（ルーム・チャンネル消滅、人がいない、
/// 再接続失敗）は参加スナップショットを掃除する。通知は送らない。
/// テキスト連携は ensure_loaded で読み込み直し済みの前提。
/// main.rs の起動フックから呼ばれる想定。
pub async fn restore_after_restart(ctx: &serenity::Context, data: &Data) {
    let joins: Vec<(u64, String)> = {
        let mut state = data.vc.gvc.lock().unwrap();
        state.ensure_loaded(now_unix());
        state
            .joins
            .iter()
            .map(|(guild_id, room)| (*guild_id, room.clone()))
            .collect()
    };
    for (guild_id, room_name) in joins {
        if !restore_join(ctx, data, guild_id, &room_name).await {
            let mut state = data.vc.gvc.lock().unwrap();
            state.joins.remove(&guild_id);
            state.join_details.remove(&guild_id);
            state.text_channels.remove(&guild_id);
            state.save();
        }
    }
}

/// 1ギルド分の参加復旧（元: _restore_join）。
async fn restore_join(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    room_name: &str,
) -> bool {
    let (room, detail) = {
        let state = data.vc.gvc.lock().unwrap();
        (
            state.rooms.get(room_name).cloned(),
            state.join_details.get(&guild_id).cloned(),
        )
    };
    let Some(room) = room else {
        return false;
    };
    let Some(detail) = detail else {
        return false;
    };
    if detail.voice_channel_id == 0 {
        return false;
    }
    // キャッシュ参照（NotSend）は await を跨がせないため、このブロックの
    // 中で必要な判定だけを済ませる。
    let (channel_exists, has_humans) = {
        let Some(guild) = ctx.cache.guild(GuildId::new(guild_id)) else {
            return false;
        };
        let channel_exists = guild
            .channels
            .contains_key(&ChannelId::new(detail.voice_channel_id));
        // VC に Bot 以外の人がいなければ復旧しない。
        let has_humans = guild.voice_states.values().any(|state| {
            state.channel_id == Some(ChannelId::new(detail.voice_channel_id))
                && state
                    .member
                    .as_ref()
                    .map(|member| !member.user.bot)
                    .unwrap_or(false)
        });
        (channel_exists, has_humans)
    };
    if !channel_exists {
        return false;
    }
    if !has_humans {
        return false;
    }
    let text_channel_id = if detail.text_channel_id != 0 {
        detail.text_channel_id
    } else {
        detail.voice_channel_id
    };
    let user_name = if detail.user_name.is_empty() {
        "だれか".to_string()
    } else {
        detail.user_name.clone()
    };
    // _connect_room 相当: 接続して登録する。参加通知は送らない。
    if super::acquire_connection(
        ctx,
        data,
        guild_id,
        detail.voice_channel_id,
        "global",
        detail.user_id,
        &user_name,
        text_channel_id,
    )
    .await
    .is_err()
    {
        return false;
    }
    {
        let mut state = data.vc.gvc.lock().unwrap();
        state.joins.insert(guild_id, room.name.clone());
        state.text_channels.insert(guild_id, text_channel_id);
        state.save();
    }
    if room.text_chat && text_channel_id != 0 {
        auto_link_text_chat(ctx, data, guild_id, text_channel_id, &room).await;
    }
    super::live::start_feed(ctx, &data.vc, guild_id, "gvc").await;
    true
}

/// ルームから退出する本体。
pub async fn leave_room(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
) -> Result<String, String> {
    let (room_name, peers) = {
        let mut state = data.vc.gvc.lock().unwrap();
        state.ensure_loaded(now_unix());
        let room = state.joins.remove(&guild_id);
        let peers = state.room_peers(guild_id);
        state.join_details.remove(&guild_id);
        state.text_channels.remove(&guild_id);
        state
            .mixers
            .retain(|(src, dest), _| *src != guild_id && *dest != guild_id);
        state.save();
        (room, peers)
    };
    let Some(room_name) = room_name else {
        return Err("グローバルVCに参加していません。".to_string());
    };
    super::live::stop_feed(&data.vc, guild_id, "gvc");
    super::release_connection(ctx, data, guild_id, Some("global")).await;
    let my_name = ctx
        .cache
        .guild(GuildId::new(guild_id))
        .map(|g| g.name.clone())
        .unwrap_or_else(|| format!("サーバー {guild_id}"));
    for peer in &peers {
        let peer_text = data.vc.gvc.lock().unwrap().text_channels.get(peer).copied();
        if let Some(peer_text) = peer_text {
            let _ = ChannelId::new(peer_text)
                .send_message(
                    ctx,
                    serenity::CreateMessage::new().content(format!(
                        "🌐 **{my_name}** がルーム「{room_name}」から退出しました。"
                    )),
                )
                .await;
        }
    }
    Ok(format!("🌐 ルーム「{room_name}」から退出しました。"))
}

// ---------------------------------------------------------------- テキスト連携
// 元: textlink.py（連携の保持・保存・解除）と chat.py（接続・自動接続・中継）。

/// HTTP エラーが 404（Not Found）かどうか。
fn is_not_found(error: &serenity::Error) -> bool {
    match error {
        serenity::Error::Http(http) => {
            matches!(http.status_code(), Some(code) if code.as_u16() == 404)
        }
        _ => false,
    }
}

/// Bot がそのチャンネルで Webhook を管理できるか（権限が判定できない場合は
/// 作成を試みる前提で true を返す。Python 版は permissions_for で判定する）。
async fn bot_can_manage_webhooks(ctx: &serenity::Context, channel_id: u64) -> bool {
    let Ok(channel) = ChannelId::new(channel_id).to_channel(ctx).await else {
        return true;
    };
    let serenity::Channel::Guild(channel) = channel else {
        return false;
    };
    let me = ctx.cache.current_user().id;
    let Some(guild) = ctx.cache.guild(channel.guild_id) else {
        return true;
    };
    let Some(member) = guild.members.get(&me) else {
        return true;
    };
    guild
        .user_permissions_in(&channel, member)
        .contains(serenity::Permissions::MANAGE_WEBHOOKS)
}

/// ルーム用 Webhook を作る（名前と監査ログ理由は Python 版どおり）。
async fn create_room_webhook(
    ctx: &serenity::Context,
    channel_id: u64,
    room_name: &str,
    reason: &str,
) -> Result<Webhook, serenity::Error> {
    ctx.http
        .create_webhook(
            ChannelId::new(channel_id),
            &CreateWebhook::new(format!("グロチャ: {room_name}")),
            Some(reason),
        )
        .await
}

/// 連携を1件追加して保存する（元: ROOM_TEXT_LINKS への追加＋ _persist_text_links）。
fn push_text_link(state: &mut GvcState, room_name: &str, link: TextLink) {
    state
        .channel_to_room
        .insert(link.channel_id, room_name.to_string());
    state
        .text_links
        .entry(room_name.to_string())
        .or_default()
        .push(link);
    state.save();
}

/// 指定チャンネルの連携を解除する（元: _remove_text_link）。
/// 所属していたルーム名を返す。delete_webhook=false のときは Webhook を消さない。
async fn remove_text_link(
    ctx: &serenity::Context,
    data: &Data,
    channel_id: u64,
    delete_webhook: bool,
) -> Option<String> {
    let (room_name, link) = {
        let mut state = data.vc.gvc.lock().unwrap();
        state.ensure_loaded(now_unix());
        let room_name = state.channel_to_room.remove(&channel_id)?;
        let link = state.text_links.get_mut(&room_name).and_then(|links| {
            let index = links.iter().position(|l| l.channel_id == channel_id)?;
            Some(links.remove(index))
        });
        if state
            .text_links
            .get(&room_name)
            .map(|links| links.is_empty())
            .unwrap_or(false)
        {
            state.text_links.remove(&room_name);
        }
        state.save();
        (room_name, link)
    };
    if delete_webhook {
        if let Some(link) = link {
            if let Ok(webhook) = Webhook::from_url(ctx, &link.webhook_url).await {
                let _ = webhook.delete(ctx).await;
            }
        }
    }
    Some(room_name)
}

/// グロチャ接続の本体（元: chat.py の _chat_connect_impl）。
/// Ok は公開で送る成功文、Err は ephemeral で送る失敗文。
async fn chat_connect_core(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    channel_id: u64,
    room_name: &str,
    password: Option<&str>,
) -> Result<String, String> {
    use crate::logic::support::emojis::FAILED;
    let room = {
        let mut state = data.vc.gvc.lock().unwrap();
        state.ensure_loaded(now_unix());
        state.rooms.get(room_name).cloned()
    };
    let Some(room) = room else {
        return Err(format!(
            "{FAILED} ルーム **{room_name}** は存在しません。先に `/vc` →「グローバルVCルーム」→「ルーム作成」で作成してください。"
        ));
    };
    if room.private && password != Some(room.password.as_str()) {
        return Err("🔒 このルームは非公開です。正しいパスワードを指定してください。".to_string());
    }
    {
        let state = data.vc.gvc.lock().unwrap();
        if let Some(current) = state.channel_to_room.get(&channel_id) {
            return Err(format!(
                "{FAILED} このチャンネルはすでにルーム **{current}** のグロチャに接続されています。先にグロチャの接続解除をしてください。"
            ));
        }
        if state
            .text_links
            .get(room_name)
            .map(|links| links.iter().any(|link| link.guild_id == guild_id))
            .unwrap_or(false)
        {
            return Err(format!(
                "{FAILED} このサーバーはすでに別のチャンネルでルーム **{room_name}** のグロチャに接続済みです。"
            ));
        }
    }
    if !bot_can_manage_webhooks(ctx, channel_id).await {
        return Err(format!(
            "{FAILED} このチャンネルで Webhook を管理する権限がボットにありません。"
        ));
    }
    let webhook = create_room_webhook(ctx, channel_id, room_name, "グローバルチャット連携")
        .await
        .map_err(|e| format!("{FAILED} Webhook の作成に失敗しました: `{e}`"))?;
    let url = webhook
        .url()
        .map_err(|e| format!("{FAILED} Webhook の作成に失敗しました: `{e}`"))?;
    let link = TextLink {
        guild_id,
        channel_id,
        webhook_id: webhook.id.get(),
        webhook_url: url,
    };
    {
        let mut state = data.vc.gvc.lock().unwrap();
        push_text_link(&mut state, room_name, link);
    }
    Ok(format!(
        "🌐 このチャンネルをルーム **{room_name}** のグロチャに接続しました！\n以降、このチャンネルの発言は同ルームに接続中の他サーバーへ、送信者の名前とアイコンで中継されます。"
    ))
}

/// VC 参加時のグロチャ自動接続（元: chat.py の _auto_link_text_chat）。
/// 接続済み・権限なしは黙ってスキップし、失敗しても VC 参加は止めない。
async fn auto_link_text_chat(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    channel_id: u64,
    room: &RoomConfig,
) {
    {
        let state = data.vc.gvc.lock().unwrap();
        if state.channel_to_room.contains_key(&channel_id) {
            return;
        }
        if state
            .text_links
            .get(&room.name)
            .map(|links| links.iter().any(|link| link.guild_id == guild_id))
            .unwrap_or(false)
        {
            return;
        }
    }
    if !bot_can_manage_webhooks(ctx, channel_id).await {
        return;
    }
    let Ok(webhook) = create_room_webhook(
        ctx,
        channel_id,
        &room.name,
        "グローバルチャット連携（自動接続）",
    )
    .await
    else {
        return;
    };
    let Ok(url) = webhook.url() else {
        return;
    };
    let link = TextLink {
        guild_id,
        channel_id,
        webhook_id: webhook.id.get(),
        webhook_url: url,
    };
    {
        let mut state = data.vc.gvc.lock().unwrap();
        push_text_link(&mut state, &room.name, link);
    }
    let _ = ChannelId::new(channel_id)
        .send_message(
            ctx,
            serenity::CreateMessage::new().embed(CreateEmbed::new().description(format!(
                "🌐 ルーム **{}** のグロチャに接続しました。",
                room.name
            ))),
        )
        .await;
}

/// チャンネル削除時の連携解除（元: chat.py の on_guild_channel_delete）。
/// チャンネル自体が消えているので Webhook 削除は試みない。
pub async fn handle_channel_delete(ctx: &serenity::Context, data: &Data, channel_id: u64) {
    let linked = data
        .vc
        .gvc
        .lock()
        .unwrap()
        .channel_to_room
        .contains_key(&channel_id);
    if linked {
        remove_text_link(ctx, data, channel_id, false).await;
    }
}

// ---------------------------------------------------------------- 入口

/// /voice community（global）の入口（元: _global_impl）。
pub async fn global_impl(ctx: Context<'_>, action: &str) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    match action {
        "leave" => match leave_room(ctx.serenity_context(), ctx.data(), guild_id.get()).await {
            Ok(message) | Err(message) => {
                ctx.say(message).await?;
            }
        },
        _ => {
            // ルーム名の指定が無い入口では一覧パネルを開く。
            room_list_panel(ctx).await?;
        }
    }
    Ok(())
}

/// ルームを指定して参加する（/voice community の room 引数用）。
pub async fn join_impl(
    ctx: Context<'_>,
    room_name: &str,
    password: Option<String>,
) -> Result<(), Error> {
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
    ctx.defer().await?;
    match join_room(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        user_channel.get(),
        ctx.channel_id().get(),
        room_name,
        password.as_deref(),
        ctx.author().id.get(),
        &ctx.author().name,
    )
    .await
    {
        Ok(message) | Err(message) => {
            ctx.say(message).await?;
        }
    }
    Ok(())
}

/// 表示可能なルーム一覧（言語フィルタ適用済み）。
fn visible_rooms(ctx: Context<'_>, guild_id: GuildId) -> Vec<RoomConfig> {
    let filter = guild_filter_lang(ctx, guild_id);
    let mut state = ctx.data().vc.gvc.lock().unwrap();
    state.ensure_loaded(now_unix());
    let mut rooms: Vec<RoomConfig> = state
        .rooms
        .values()
        .filter(|room| room_visible(&room.language, filter.as_deref()))
        .cloned()
        .collect();
    rooms.sort_by(|a, b| {
        b.permanent
            .cmp(&a.permanent)
            .then_with(|| a.name.cmp(&b.name))
    });
    rooms
}

fn room_embed(room: &RoomConfig, member_count: usize) -> CreateEmbed {
    let mut embed = CreateEmbed::new()
        .title(format!("🌐 {}", room.name))
        .color(if room.permanent { 0xF1C40F } else { 0x3498DB })
        .field("接続中", format!("{member_count} サーバー"), true)
        .field("種別", if room.permanent { "常設" } else { "一般" }, true);
    if !room.theme.is_empty() {
        embed = embed.field("テーマ", room.theme.clone(), true);
    }
    if !room.language.is_empty() {
        embed = embed.field(
            "言語",
            crate::logic::vc::globalvc::locale_label(&room.language).to_string(),
            true,
        );
    }
    if room.private || !room.password.is_empty() {
        embed = embed.field("公開", "🔒 パスワードあり", true);
    }
    if !room.description.is_empty() {
        embed = embed.description(room.description.clone());
    }
    embed
}

/// ルーム一覧パネル（参加ボタン付き。元: gvc_room_list）。
pub async fn room_list_panel(ctx: Context<'_>) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let rooms = visible_rooms(ctx, guild_id);
    if rooms.is_empty() {
        ctx.send(
            poise::CreateReply::default()
                .content("表示できるルームがありません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let counts: HashMap<String, usize> = {
        let state = ctx.data().vc.gvc.lock().unwrap();
        let mut counts = HashMap::new();
        for room in state.joins.values() {
            *counts.entry(room.clone()).or_insert(0) += 1;
        }
        counts
    };
    let mut embeds = Vec::new();
    let mut buttons = Vec::new();
    for (index, room) in rooms.iter().take(10).enumerate() {
        embeds.push(room_embed(room, *counts.get(&room.name).unwrap_or(&0)));
        buttons.push(
            CreateButton::new(format!("gvc:join:{index}"))
                .label(format!("「{}」に参加", room.name)),
        );
    }
    let rows: Vec<CreateActionRow> = buttons
        .chunks(5)
        .map(|chunk| CreateActionRow::Buttons(chunk.to_vec()))
        .collect();
    let create_reply = poise::CreateReply {
        embeds,
        ..Default::default()
    };
    let reply = ctx.send(create_reply.components(rows)).await?;
    let message = reply.into_message().await?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .timeout(Duration::from_secs(900))
            .stream(),
    );
    while let Some(interaction) = stream.next().await {
        if interaction.user.id != ctx.author().id {
            continue;
        }
        let Some(index) = interaction
            .data
            .custom_id
            .strip_prefix("gvc:join:")
            .and_then(|s| s.parse::<usize>().ok())
        else {
            continue;
        };
        let Some(room) = rooms.get(index).cloned() else {
            continue;
        };
        // パスワード付きルームはモーダルで聞く。
        if !room.password.is_empty() {
            let modal = CreateModal::new("gvc:password", "パスワードを入力").components(vec![
                CreateActionRow::InputText(
                    CreateInputText::new(InputTextStyle::Short, "パスワード", "password")
                        .required(true),
                ),
            ]);
            let Some(submit) = crate::features::game::lobby::prompt_modal(
                ctx.serenity_context(),
                &shard,
                &interaction,
                modal,
                "gvc:password",
                ctx.author().id.get(),
                Duration::from_secs(300),
            )
            .await
            else {
                continue;
            };
            let _ = submit
                .create_response(
                    ctx.serenity_context(),
                    serenity::CreateInteractionResponse::Acknowledge,
                )
                .await;
            let password = match &submit.data.components[0].components[0] {
                serenity::ActionRowComponent::InputText(input) => input.value.clone(),
                _ => None,
            };
            let _ = join_from_panel(ctx, &room.name, password.as_deref()).await;
        } else {
            let _ = interaction
                .create_response(
                    ctx.serenity_context(),
                    serenity::CreateInteractionResponse::Acknowledge,
                )
                .await;
            let _ = join_from_panel(ctx, &room.name, None).await;
        }
    }
    Ok(())
}

/// パネル経由の参加（押した人の VC へ接続する）。
async fn join_from_panel(
    ctx: Context<'_>,
    room_name: &str,
    password: Option<&str>,
) -> Result<(), Error> {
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
    match join_room(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        user_channel.get(),
        ctx.channel_id().get(),
        room_name,
        password,
        ctx.author().id.get(),
        &ctx.author().name,
    )
    .await
    {
        Ok(message) | Err(message) => {
            ctx.say(message).await?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- ルーム管理

/// /voice global_rooms と /vc パネルの gvc 系の振り分け。
pub async fn global_rooms_impl(ctx: Context<'_>, operation: &str) -> Result<(), Error> {
    match operation {
        "gvc_room_list" | "list" => room_list_panel(ctx).await,
        "gvc_members" | "members" => members_impl(ctx).await,
        "gvc_room_create" | "create" => create_room_flow(ctx).await,
        "gvc_room_theme" | "theme" => theme_impl(ctx).await,
        "gvc_room_info" | "info" => info_impl(ctx).await,
        "gvc_room_delete" | "delete" => delete_impl(ctx).await,
        "gvc_lang_setting" | "lang" => lang_impl(ctx).await,
        "gvc_chat_connect" | "chat_connect" => chat_connect_impl(ctx).await,
        "gvc_chat_disconnect" | "chat_disconnect" => chat_disconnect_impl(ctx).await,
        "gvc_auto_connect" | "auto_connect" => auto_connect_impl(ctx).await,
        _ => room_list_panel(ctx).await,
    }
}

/// ルームを選ぶセレクトを出し、選ばれたルーム名を返す共通処理。
/// 戻り値の2つ目は、モーダルを開くのに使えるインタラクション。
async fn pick_room(
    ctx: Context<'_>,
    placeholder: &str,
    permanent_only: bool,
) -> Result<Option<(RoomConfig, serenity::ComponentInteraction)>, Error> {
    use poise::futures_util::StreamExt;
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let mut rooms = visible_rooms(ctx, guild_id);
    if permanent_only {
        rooms.retain(|room| room.permanent);
    }
    if rooms.is_empty() {
        ctx.send(
            poise::CreateReply::default()
                .content("対象のルームがありません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(None);
    }
    let menu = CreateSelectMenu::new(
        "gvc:pick",
        CreateSelectMenuKind::String {
            options: rooms
                .iter()
                .take(25)
                .map(|room| CreateSelectMenuOption::new(room.name.clone(), room.name.clone()))
                .collect(),
        },
    )
    .placeholder(placeholder.to_string());
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .components(vec![CreateActionRow::SelectMenu(menu)])
                .ephemeral(true),
        )
        .await?;
    let message = reply.into_message().await?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(300))
            .stream(),
    );
    let Some(interaction) = stream.next().await else {
        return Ok(None);
    };
    let serenity::ComponentInteractionDataKind::StringSelect { values } = &interaction.data.kind
    else {
        let _ = interaction
            .create_response(
                ctx.serenity_context(),
                serenity::CreateInteractionResponse::Acknowledge,
            )
            .await;
        return Ok(None);
    };
    let Some(name) = values.first() else {
        return Ok(None);
    };
    let room = rooms.into_iter().find(|room| &room.name == name);
    Ok(room.map(|room| (room, interaction)))
}

/// メンバー確認（元: gvc_members）。
pub async fn members_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let (room_name, peers) = {
        let mut state = ctx.data().vc.gvc.lock().unwrap();
        state.ensure_loaded(now_unix());
        (
            state.joins.get(&guild_id.get()).cloned(),
            state.room_peers(guild_id.get()),
        )
    };
    let Some(room_name) = room_name else {
        ctx.send(
            poise::CreateReply::default()
                .content("グローバルVCに参加していません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let mut lines = vec![format!(
        "🌐 ルーム「{room_name}」の接続中サーバー（{}）:",
        peers.len() + 1
    )];
    let my_name = ctx
        .guild()
        .map(|g| g.name.clone())
        .unwrap_or_else(|| format!("サーバー {}", guild_id.get()));
    lines.push(format!("- {my_name}（このサーバー）"));
    for peer in &peers {
        let name = ctx
            .serenity_context()
            .cache
            .guild(GuildId::new(*peer))
            .map(|g| g.name.clone())
            .unwrap_or_else(|| format!("サーバー {peer}"));
        lines.push(format!("- {name}"));
    }
    ctx.say(lines.join("\n")).await?;
    Ok(())
}

/// ルーム作成（元: gvc_room_create）。
async fn create_room_flow(ctx: Context<'_>) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .content("ルーム作成フォームを開きます。")
                .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                    "gvc:create_open",
                )
                .label("📝 ルームを作成")])])
                .ephemeral(true),
        )
        .await?;
    let message = reply.into_message().await?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(300))
            .stream(),
    );
    let Some(interaction) = stream.next().await else {
        return Ok(());
    };
    let modal = CreateModal::new("gvc:create", "ルームを作成").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "ルーム名", "name")
                .required(true)
                .max_length(50),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Paragraph, "説明", "description")
                .required(false)
                .max_length(200),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "パスワード（任意）", "password")
                .required(false)
                .max_length(50),
        ),
    ]);
    let Some(submit) = crate::features::game::lobby::prompt_modal(
        ctx.serenity_context(),
        &shard,
        &interaction,
        modal,
        "gvc:create",
        ctx.author().id.get(),
        Duration::from_secs(300),
    )
    .await
    else {
        return Ok(());
    };
    let _ = submit
        .create_response(
            ctx.serenity_context(),
            serenity::CreateInteractionResponse::Acknowledge,
        )
        .await;
    let field = |index: usize| -> String {
        match &submit.data.components[index].components[0] {
            serenity::ActionRowComponent::InputText(input) => {
                input.value.clone().unwrap_or_default()
            }
            _ => String::new(),
        }
    };
    let name = field(0).trim().to_string();
    let description = field(1);
    let password = field(2);
    if name.is_empty() {
        ctx.say("ルーム名を入力してください。").await?;
        return Ok(());
    }
    let now = now_unix();
    let created = {
        let mut state = ctx.data().vc.gvc.lock().unwrap();
        state.ensure_loaded(now);
        if state.rooms.contains_key(&name) {
            false
        } else {
            state.rooms.insert(
                name.clone(),
                RoomConfig {
                    name: name.clone(),
                    owner_id: ctx.author().id.get() as i64,
                    owner_guild_id: guild_id.get() as i64,
                    max_servers: 0,
                    private: !password.is_empty(),
                    password,
                    description,
                    created_at: now,
                    permanent: false,
                    theme: String::new(),
                    theme_auto: false,
                    text_chat: true,
                    language: String::new(),
                },
            );
            state.save();
            true
        }
    };
    if created {
        ctx.say(format!("🌐 ルーム「{name}」を作成しました。"))
            .await?;
    } else {
        ctx.say("その名前のルームは既にあります。").await?;
    }
    Ok(())
}

/// 常設ルームのテーマ変更（元: gvc_room_theme）。
pub async fn theme_impl(ctx: Context<'_>) -> Result<(), Error> {
    let Some((room, interaction)) = pick_room(ctx, "テーマを変更する常設ルーム", true).await?
    else {
        return Ok(());
    };
    let shard = ctx.serenity_context().shard.clone();
    let modal =
        CreateModal::new("gvc:theme", "テーマを変更").components(vec![CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "テーマ", "theme")
                .required(true)
                .max_length(100),
        )]);
    let Some(submit) = crate::features::game::lobby::prompt_modal(
        ctx.serenity_context(),
        &shard,
        &interaction,
        modal,
        "gvc:theme",
        ctx.author().id.get(),
        Duration::from_secs(300),
    )
    .await
    else {
        return Ok(());
    };
    let _ = submit
        .create_response(
            ctx.serenity_context(),
            serenity::CreateInteractionResponse::Acknowledge,
        )
        .await;
    let theme = match &submit.data.components[0].components[0] {
        serenity::ActionRowComponent::InputText(input) => input.value.clone().unwrap_or_default(),
        _ => String::new(),
    };
    {
        let mut state = ctx.data().vc.gvc.lock().unwrap();
        if let Some(saved) = state.rooms.get_mut(&room.name) {
            saved.theme = theme.clone();
            saved.theme_auto = false;
        }
        state.save();
    }
    ctx.say(format!(
        "🌐 ルーム「{}」のテーマを「{}」に変更しました。",
        room.name, theme
    ))
    .await?;
    Ok(())
}

/// ルーム情報（元: gvc_room_info）。
pub async fn info_impl(ctx: Context<'_>) -> Result<(), Error> {
    let Some((room, interaction)) = pick_room(ctx, "情報を見るルーム", false).await? else {
        return Ok(());
    };
    let _ = interaction
        .create_response(
            ctx.serenity_context(),
            serenity::CreateInteractionResponse::Acknowledge,
        )
        .await;
    let count = {
        let state = ctx.data().vc.gvc.lock().unwrap();
        state.joins.values().filter(|r| *r == &room.name).count()
    };
    ctx.send(
        poise::CreateReply::default()
            .embed(room_embed(&room, count))
            .ephemeral(true),
    )
    .await?;
    Ok(())
}

/// ルーム削除（元: gvc_room_delete）。
pub async fn delete_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let Some((room, interaction)) = pick_room(ctx, "削除するルーム", false).await? else {
        return Ok(());
    };
    let _ = interaction
        .create_response(
            ctx.serenity_context(),
            serenity::CreateInteractionResponse::Acknowledge,
        )
        .await;
    if room.permanent {
        ctx.send(
            poise::CreateReply::default()
                .content("常設ルームは削除できません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let member = ctx.author_member().await;
    let manage_guild = member
        .as_ref()
        .and_then(|m| m.permissions)
        .map(|p| p.manage_guild() || p.administrator())
        .unwrap_or(false);
    if !can_delete_room(
        &room,
        ctx.author().id.get() as i64,
        Some((guild_id.get(), manage_guild)),
    ) {
        ctx.send(
            poise::CreateReply::default()
                .content("そのルームを削除できるのは作成者か、作成サーバーの管理者だけです。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    {
        let mut state = ctx.data().vc.gvc.lock().unwrap();
        state.rooms.remove(&room.name);
        state.save();
    }
    ctx.say(format!("🌐 ルーム「{}」を削除しました。", room.name))
        .await?;
    Ok(())
}

/// 言語設定（元: gvc_lang_setting）。
pub async fn lang_impl(ctx: Context<'_>) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let mut options = vec![CreateSelectMenuOption::new("指定なし（全言語）", "")];
    for (code, label) in LOCALE_LABELS {
        options.push(CreateSelectMenuOption::new(label, code));
    }
    let menu = CreateSelectMenu::new("gvc:lang", CreateSelectMenuKind::String { options })
        .placeholder("ルーム一覧の言語フィルタ");
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .components(vec![CreateActionRow::SelectMenu(menu)])
                .ephemeral(true),
        )
        .await?;
    let message = reply.into_message().await?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(300))
            .stream(),
    );
    if let Some(interaction) = stream.next().await {
        let _ = interaction
            .create_response(
                ctx.serenity_context(),
                serenity::CreateInteractionResponse::Acknowledge,
            )
            .await;
        if let serenity::ComponentInteractionDataKind::StringSelect { values } =
            &interaction.data.kind
        {
            if let Some(code) = values.first() {
                let value = if code.is_empty() {
                    None
                } else {
                    Some(CommonJson::Str(code.clone()))
                };
                ctx.data().guild_settings.update_raw_section(
                    guild_id.get() as i64,
                    GVC_SETTINGS_SECTION,
                    &[(LANG_OVERRIDE_KEY.to_string(), value)],
                    ctx.data().monotonic_now(),
                );
                ctx.say(if code.is_empty() {
                    "言語フィルタを解除しました。".to_string()
                } else {
                    format!(
                        "言語フィルタを「{}」に設定しました。",
                        crate::logic::vc::globalvc::locale_label(code)
                    )
                })
                .await?;
            }
        }
    }
    Ok(())
}

/// グロチャ接続（元: gvc_chat_connect）。/vc パネルではフォーム（モーダル）で
/// ルーム名とパスワードを聞いてから _chat_connect_impl を実行する。
pub async fn chat_connect_impl(ctx: Context<'_>) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .content("グロチャ接続フォームを開きます。")
                .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                    "gvc:chat_open",
                )
                .label("🌐 グロチャに接続")])])
                .ephemeral(true),
        )
        .await?;
    let message = reply.into_message().await?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(300))
            .stream(),
    );
    let Some(interaction) = stream.next().await else {
        return Ok(());
    };
    if interaction.data.custom_id != "gvc:chat_open" {
        return Ok(());
    }
    let modal = CreateModal::new("gvc:chat_connect", "グロチャに接続（このチャンネル）")
        .components(vec![
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Short, "ルーム名", "name")
                    .required(true)
                    .max_length(100),
            ),
            CreateActionRow::InputText(
                CreateInputText::new(
                    InputTextStyle::Short,
                    "パスワード（非公開ルームのみ）",
                    "password",
                )
                .required(false)
                .max_length(100),
            ),
        ]);
    let Some(submit) = crate::features::game::lobby::prompt_modal(
        ctx.serenity_context(),
        &shard,
        &interaction,
        modal,
        "gvc:chat_connect",
        ctx.author().id.get(),
        Duration::from_secs(300),
    )
    .await
    else {
        return Ok(());
    };
    let _ = submit
        .create_response(
            ctx.serenity_context(),
            serenity::CreateInteractionResponse::Acknowledge,
        )
        .await;
    let field = |index: usize| -> String {
        match &submit.data.components[index].components[0] {
            serenity::ActionRowComponent::InputText(input) => {
                input.value.clone().unwrap_or_default()
            }
            _ => String::new(),
        }
    };
    let name = field(0).trim().to_string();
    let password_raw = field(1);
    let password = if password_raw.is_empty() {
        None
    } else {
        Some(password_raw.as_str())
    };
    match chat_connect_core(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        ctx.channel_id().get(),
        &name,
        password,
    )
    .await
    {
        Ok(message) => {
            ctx.say(message).await?;
        }
        Err(message) => {
            ctx.send(
                poise::CreateReply::default()
                    .content(message)
                    .ephemeral(true),
            )
            .await?;
        }
    }
    Ok(())
}

/// グロチャ接続解除（元: gvc_chat_disconnect / _chat_disconnect_impl）。
pub async fn chat_disconnect_impl(ctx: Context<'_>) -> Result<(), Error> {
    let _guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    match remove_text_link(
        ctx.serenity_context(),
        ctx.data(),
        ctx.channel_id().get(),
        true,
    )
    .await
    {
        Some(room_name) => {
            ctx.say(format!(
                "🌐 ルーム **{room_name}** のグロチャ接続を解除しました。"
            ))
            .await?;
        }
        None => {
            ctx.send(
                poise::CreateReply::default()
                    .content("このチャンネルはグロチャに接続されていません。")
                    .ephemeral(true),
            )
            .await?;
        }
    }
    Ok(())
}

/// グロチャ自動接続設定（元: gvc_auto_connect）。
pub async fn auto_connect_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let raw = ctx
        .data()
        .guild_settings
        .get_raw_section(guild_id.get() as i64, GVC_SETTINGS_SECTION);
    let current = matches!(raw.get("auto_connect"), Some(CommonJson::Bool(true)));
    let next = !current;
    ctx.data().guild_settings.update_raw_section(
        guild_id.get() as i64,
        GVC_SETTINGS_SECTION,
        &[("auto_connect".to_string(), Some(CommonJson::Bool(next)))],
        ctx.data().monotonic_now(),
    );
    ctx.say(format!(
        "🌐 グローバルVCの自動接続を **{}** にしました{}。",
        if next { "ON" } else { "OFF" },
        if next {
            "（参加状態が保存されているルームへ、VC に人が入ったときに自動でつなぎます）"
        } else {
            ""
        }
    ))
    .await?;
    Ok(())
}

/// 自動接続の発動（VoiceStateUpdate から。元: manage.py の自動接続）。
/// 保存済みルームがあり、自動接続が ON で、Bot が未接続のときだけ動く。
pub async fn try_auto_connect(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    voice_channel_id: u64,
    user_id: u64,
    user_name: &str,
) {
    let raw = data
        .guild_settings
        .get_raw_section(guild_id as i64, GVC_SETTINGS_SECTION);
    if !matches!(raw.get("auto_connect"), Some(CommonJson::Bool(true))) {
        return;
    }
    if data.vc.sessions.lock().unwrap().contains_key(&guild_id) {
        return;
    }
    let room = {
        let mut state = data.vc.gvc.lock().unwrap();
        state.ensure_loaded(now_unix());
        state.joins.get(&guild_id).cloned()
    };
    let Some(room) = room else {
        return;
    };
    let text_channel = data
        .vc
        .gvc
        .lock()
        .unwrap()
        .text_channels
        .get(&guild_id)
        .copied()
        .unwrap_or(0);
    let _ = join_room(
        ctx,
        data,
        guild_id,
        voice_channel_id,
        text_channel,
        &room,
        None,
        user_id,
        user_name,
    )
    .await;
}

/// テキスト中継（元: chat.py の on_message）。main.rs の Message フックから。
/// Webhook 経由の投稿には反応しない（無限ループ防止）。発言は投稿者の
/// 名前とアイコンで、同じルームに連携中の他チャンネルの Webhook へ送る。
pub async fn handle_message(ctx: &serenity::Context, msg: &serenity::Message, data: &Data) {
    if msg.webhook_id.is_some() || msg.author.bot {
        return;
    }
    if msg.guild_id.is_none() {
        return;
    }
    let links: Vec<TextLink> = {
        let mut state = data.vc.gvc.lock().unwrap();
        state.ensure_loaded(now_unix());
        let Some(room_name) = state.channel_to_room.get(&msg.channel_id.get()) else {
            return;
        };
        let links = state.text_links.get(room_name).cloned().unwrap_or_default();
        if links.len() <= 1 {
            return; // 他に接続チャンネルがなければ中継不要
        }
        links
            .into_iter()
            .filter(|link| link.channel_id != msg.channel_id.get())
            .collect()
    };
    if links.is_empty() {
        return;
    }
    if msg.content.is_empty() && msg.attachments.is_empty() {
        return;
    }
    // 添付ファイルは一度だけ読み込み、送信先ごとに使い回す。
    let mut payloads: Vec<(Vec<u8>, String)> = Vec::new();
    for attachment in &msg.attachments {
        if let Ok(bytes) = attachment.download().await {
            payloads.push((bytes, attachment.filename.clone()));
        }
    }
    let content: String = msg.content.chars().take(2000).collect();
    let display_name = msg
        .member
        .as_ref()
        .and_then(|member| member.nick.clone())
        .unwrap_or_else(|| msg.author.display_name().to_string());
    let guild_name = msg
        .guild_id
        .and_then(|gid| ctx.cache.guild(gid))
        .map(|guild| guild.name.clone())
        .unwrap_or_else(|| format!("サーバー {}", msg.guild_id.map(|g| g.get()).unwrap_or(0)));
    let username = safe_webhook_username(&format!("{display_name} [{guild_name}]"));
    let avatar_url = msg.author.face();
    // 1サーバーの遅延や失敗が他サーバーへの中継を止めないよう、並行して送る。
    let mut tasks = Vec::new();
    for link in links {
        let http = ctx.http.clone();
        let content = content.clone();
        let username = username.clone();
        let avatar_url = avatar_url.clone();
        let files: Vec<CreateAttachment> = payloads
            .iter()
            .map(|(bytes, name)| CreateAttachment::bytes(bytes.clone(), name.clone()))
            .collect();
        tasks.push(tokio::spawn(async move {
            let Ok(webhook) = Webhook::from_url(&http, &link.webhook_url).await else {
                return None;
            };
            let mut builder = ExecuteWebhook::new()
                .username(username)
                .avatar_url(avatar_url)
                .allowed_mentions(serenity::CreateAllowedMentions::new());
            if !content.is_empty() {
                builder = builder.content(content);
            }
            if !files.is_empty() {
                builder = builder.files(files);
            }
            match webhook.execute(&http, false, builder).await {
                Err(error) if is_not_found(&error) => Some(link.channel_id),
                _ => None,
            }
        }));
    }
    for task in tasks {
        if let Ok(Some(dead_channel)) = task.await {
            // Webhook が手動で削除された等 → このチャンネルの連携を自動解除
            // （Webhook 自体はもう無いので削除は試みない）。
            remove_text_link(ctx, data, dead_channel, false).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gvc_json_roundtrip_room() {
        let room = RoomConfig {
            name: "テスト".into(),
            owner_id: 1,
            owner_guild_id: 2,
            max_servers: 0,
            private: true,
            password: "pw".into(),
            description: "説明".into(),
            created_at: 123.0,
            permanent: false,
            theme: "お題".into(),
            theme_auto: false,
            text_chat: true,
            language: "ja".into(),
        };
        let value = from_gvc_json(&room.to_dict());
        let back = RoomConfig::from_dict(&to_gvc_json(&value), 0.0).unwrap();
        assert_eq!(back, room);
    }

    #[test]
    fn join_details_saved_in_python_join_shape() {
        // オラクル: rooms.py の _persist_join（gvc_joins エントリの形）
        let path =
            std::env::temp_dir().join(format!("agobot-gvc-test-{}.json", std::process::id()));
        std::env::set_var("GVC_STATE_PATH", &path);
        let mut state = GvcState::new();
        state.joins.insert(42, "room-a".into());
        state.join_details.insert(
            42,
            JoinDetail {
                voice_channel_id: 100,
                text_channel_id: 200,
                user_id: 7,
                user_name: "alice".into(),
            },
        );
        state.save();
        let text = std::fs::read_to_string(&path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let detail = &value["join_details"]["42"];
        assert_eq!(detail["room_name"], "room-a");
        assert_eq!(detail["voice_channel_id"], 100);
        assert_eq!(detail["text_channel_id"], 200);
        assert_eq!(detail["user_id"], 7);
        assert_eq!(detail["user_name"], "alice");
        std::env::remove_var("GVC_STATE_PATH");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn room_peers_excludes_self() {
        let mut state = GvcState::new();
        state.joins.insert(1, "r".into());
        state.joins.insert(2, "r".into());
        state.joins.insert(3, "other".into());
        assert_eq!(state.room_peers(1), vec![2]);
        assert!(state.room_peers(3).is_empty());
    }

    #[test]
    fn text_links_json_roundtrip() {
        let mut links: HashMap<String, Vec<TextLink>> = HashMap::new();
        links.insert(
            "room-a".into(),
            vec![
                TextLink {
                    guild_id: 11,
                    channel_id: 101,
                    webhook_id: 201,
                    webhook_url: "https://discord.com/api/webhooks/201/token-a".into(),
                },
                TextLink {
                    guild_id: 12,
                    channel_id: 102,
                    webhook_id: 202,
                    webhook_url: "https://discord.com/api/webhooks/202/token-b".into(),
                },
            ],
        );
        links.insert("room-empty".into(), vec![]);
        let saved = serde_json::json!({ "text_links": text_links_json(&links) });
        let (restored, channel_to_room) = parse_text_links(&saved);
        assert_eq!(restored.len(), 1);
        assert_eq!(restored["room-a"].len(), 2);
        assert_eq!(restored["room-a"][0].guild_id, 11);
        assert_eq!(channel_to_room.get(&101), Some(&"room-a".to_string()));
        assert_eq!(channel_to_room.get(&102), Some(&"room-a".to_string()));
    }

    #[test]
    fn text_links_restore_drops_invalid() {
        let saved = serde_json::json!({
            "text_links": {
                "room-a": { "links": [
                    { "guild_id": 11, "channel_id": 0, "webhook_url": "https://discord.com/api/webhooks/1/t" },
                    { "guild_id": 11, "channel_id": 101, "webhook_url": "not-a-webhook-url" },
                    { "guild_id": 11, "channel_id": 101, "webhook_url": "https://discord.com/api/webhooks/1/t" },
                    { "guild_id": 12, "channel_id": 101, "webhook_url": "https://discord.com/api/webhooks/2/t" }
                ] },
                "room-b": { "links": "broken" }
            }
        });
        let (restored, channel_to_room) = parse_text_links(&saved);
        assert_eq!(restored["room-a"].len(), 1);
        assert_eq!(restored["room-a"][0].webhook_id, 0);
        assert!(!restored.contains_key("room-b"));
        assert_eq!(channel_to_room.len(), 1);
    }
}
