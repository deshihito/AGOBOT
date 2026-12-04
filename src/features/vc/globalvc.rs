//! グローバルVCの Discord 配線。
//! 元: core/vc/globalvc/entry.py（GlobalVCCog）と配下の
//!     connect.py / rooms.py / manage.py / chat.py / audio.py /
//!     textlink.py / themes.py / lang.py / ui.py
//!
//! 仕組み: ルームは Bot 全体で共有し、参加中の各サーバーの受信音声を
//! GlobalAudioSource（logic::vc::globalvc）でミックスして、他の参加
//! サーバーのライブフィード（live.rs、キー "gvc"）へ中継する。
//! テキストチャットも参加サーバー間で中継する（handle_message）。
//! ルームと参加状態は data/gvc_state.json に保存する
//! （元: voice_restore ストアの gvc_rooms / gvc_joins セクション）。
//!
//! 既知の差分:
//! - Python 版のテキスト中継は Webhook で投稿者名・アイコンを再現する。
//!   Rust 版は通常メッセージ（名前を前に付けた形式）で代替する。
//! - Bot 再起動後の接続復旧（restore.py）は未配線。参加状態の保存と
//!   自動接続設定（gvc_auto_connect）の発動のみ行う。
//! - パネルは Components V2 ではなく Embed＋ボタン/セレクト（既定方針）。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateInputText, CreateModal,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, GuildId, InputTextStyle,
};

use crate::features::{Context, Data, Error};
use crate::logic::support::common::Json as CommonJson;
use crate::logic::vc::globalvc::{
    can_delete_room, effective_filter_lang, ensure_official_rooms, room_visible,
    rotate_room_themes, safe_webhook_username, GlobalAudioSource, Json as GvcJson, RoomConfig,
    GVC_SETTINGS_SECTION, LANG_OVERRIDE_KEY, LOCALE_LABELS,
};

/// グローバルVC全体の状態（Bot 全体で1つ）。
pub struct GvcState {
    pub rooms: HashMap<String, RoomConfig>,
    /// ギルド → 参加中ルーム名。
    pub joins: HashMap<u64, String>,
    /// ギルド → テキスト中継に使うチャンネル。
    pub text_channels: HashMap<u64, u64>,
    /// テキスト中継を切っているギルド。
    pub chat_disabled: HashSet<u64>,
    /// (送信元ギルド, 宛先ギルド) → ミキサー（受信基盤が使う）。
    pub mixers: HashMap<(u64, u64), GlobalAudioSource>,
    loaded: bool,
}

impl GvcState {
    pub fn new() -> Self {
        Self {
            rooms: HashMap::new(),
            joins: HashMap::new(),
            text_channels: HashMap::new(),
            chat_disabled: HashSet::new(),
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
        let value = serde_json::json!({ "rooms": rooms, "joins": joins });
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
        state.text_channels.insert(guild_id, text_channel_id);
        state.chat_disabled.remove(&guild_id);
        let peers = state.room_peers(guild_id);
        state.save();
        peers
    };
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

/// グロチャ接続（元: gvc_chat_connect）。このチャンネルを中継先にする。
pub async fn chat_connect_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let joined = {
        let mut state = ctx.data().vc.gvc.lock().unwrap();
        state.ensure_loaded(now_unix());
        if state.joins.contains_key(&guild_id.get()) {
            state
                .text_channels
                .insert(guild_id.get(), ctx.channel_id().get());
            state.chat_disabled.remove(&guild_id.get());
            true
        } else {
            false
        }
    };
    if joined {
        ctx.say("💬 このチャンネルをグローバルチャットに接続しました。")
            .await?;
    } else {
        ctx.send(
            poise::CreateReply::default()
                .content("先にグローバルVCのルームへ参加してください。")
                .ephemeral(true),
        )
        .await?;
    }
    Ok(())
}

/// グロチャ接続解除（元: gvc_chat_disconnect）。
pub async fn chat_disconnect_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    {
        let mut state = ctx.data().vc.gvc.lock().unwrap();
        state.chat_disabled.insert(guild_id.get());
    }
    ctx.say("💬 グローバルチャットの中継を止めました。").await?;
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

/// テキスト中継（元: textlink.py / chat.py）。main.rs の Message フックから。
pub async fn handle_message(ctx: &serenity::Context, msg: &serenity::Message, data: &Data) {
    if msg.author.bot {
        return;
    }
    let Some(guild_id) = msg.guild_id else {
        return;
    };
    let dest_channels: Vec<u64> = {
        let state = data.vc.gvc.lock().unwrap();
        if state.chat_disabled.contains(&guild_id.get()) {
            return;
        }
        if state.text_channels.get(&guild_id.get()) != Some(&msg.channel_id.get()) {
            return;
        }
        state
            .room_peers(guild_id.get())
            .into_iter()
            .filter(|peer| !state.chat_disabled.contains(peer))
            .filter_map(|peer| state.text_channels.get(&peer).copied())
            .collect()
    };
    if dest_channels.is_empty() {
        return;
    }
    let guild_name = ctx
        .cache
        .guild(guild_id)
        .map(|g| g.name.clone())
        .unwrap_or_else(|| format!("サーバー {}", guild_id.get()));
    let author = safe_webhook_username(&msg.author.name);
    let mut lines = vec![format!("**{author}**（{guild_name}）")];
    if !msg.content.is_empty() {
        lines.push(msg.content.clone());
    }
    for attachment in &msg.attachments {
        lines.push(attachment.url.clone());
    }
    let text: String = lines.join("\n").chars().take(2000).collect();
    for dest in dest_channels {
        let _ = ChannelId::new(dest)
            .send_message(ctx, serenity::CreateMessage::new().content(text.clone()))
            .await;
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
    fn room_peers_excludes_self() {
        let mut state = GvcState::new();
        state.joins.insert(1, "r".into());
        state.joins.insert(2, "r".into());
        state.joins.insert(3, "other".into());
        assert_eq!(state.room_peers(1), vec![2]);
        assert!(state.room_peers(3).is_empty());
    }
}
