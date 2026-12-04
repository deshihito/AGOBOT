//! EXP 配線（原本: src/core/general/exp/exp.py / levelup.py / exp_ui.py /
//! exp_board.py、入口は src/core/general/entry.py の on_message /
//! on_voice_state_update / exp_vc_tick）。
//!
//! 保存は data/exp.json（環境変数 EXP_DATA_PATH で変更可）に Python 版と
//! 同形式 {gid: {uid: {chat_exp, vc_exp, last_chat_grant, vc_accum_sec,
//! vc_last_tick}}} で持つ。レベルアップ通知はテキストのみ
//! （レベルアップカード画像・ステータスカード画像・ランキングボード画像は
//! 未移植、TODO）。活動ボードも未移植（TODO）。
//!
//! Python 版との差分:
//! - 旧パスずれファイル（core/data/exp.json）の最大値マージ引き継ぎは未対応。
//! - 通知先チャンネルの投稿可否は Python 版の権限チェックの代わりに
//!   「設定チャンネルへ送信を試み、失敗したら EXP が入った場所へ送る」
//!   ことで近似する。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use serenity::{
    ButtonStyle, ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, GuildId, Message, RoleId, UserId, VoiceState,
};

use super::econ::{disable_components, followup_text_ephemeral, now_epoch, wait_owner_action};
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
use crate::shared::json_store::{DirtyFlush, JsonStore};

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
const PAGE_SIZE: usize = 10;
const LEVELUP_SECTION: &str = "levelup_notify";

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
        let configured = settings
            .channel_id
            .filter(|id| *id > 0)
            .map(|id| ChannelId::new(id as u64));
        let mut sent = false;
        for channel in configured.iter().chain(fallback_channel.iter()) {
            let message = CreateMessage::new()
                .content(content.clone())
                .allowed_mentions(serenity::CreateAllowedMentions::new().empty_users());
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
            exp.sync();
            Some((before, after))
        } else {
            None
        }
    };
    if let Some((before, after)) = outcome {
        if after > before {
            notify_levelup(
                ctx,
                &data.guild_settings,
                guild_id,
                user_id,
                before,
                after,
                Some(msg.channel_id),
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
    let mut levelup: Option<(i64, i64)> = None;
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
                levelup = Some((before, after));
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
    if let Some((before, after)) = levelup {
        let fallback = old.and_then(|state| state.channel_id);
        notify_levelup(
            ctx,
            &data.guild_settings,
            guild_id,
            user_id,
            before,
            after,
            fallback,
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
    let mut levelups: Vec<(u64, u64, i64, i64, ChannelId)> = Vec::new();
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
                levelups.push((*gid, *uid, before, after, *channel));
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
    for (gid, uid, before, after, channel) in levelups {
        notify_levelup(
            ctx,
            guild_settings,
            GuildId::new(gid),
            UserId::new(uid),
            before,
            after,
            Some(channel),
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

fn status_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        "exp:share",
    )
    .label("公開で出す")
    .style(ButtonStyle::Primary)])]
}

/// /exp: 自分の EXP ステータス（既定は本人のみ表示、公開ボタン付き）。
#[poise::command(slash_command)]
pub async fn exp(ctx: Context<'_>) -> Result<(), Error> {
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let user = {
        let store = data.exp.lock().unwrap();
        store.get(guild_id, owner)
    };
    let reply = ctx
        .send(
            CreateReply::default()
                .embed(status_embed(&user))
                .components(status_components())
                .ephemeral(true),
        )
        .await?;
    let message = reply.message().await?.into_owned();
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        if interaction.data.custom_id == "exp:share" {
            let user = {
                let store = data.exp.lock().unwrap();
                store.get(guild_id, owner)
            };
            match ctx
                .channel_id()
                .send_message(http, CreateMessage::new().embed(status_embed(&user)))
                .await
            {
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
            let (level, value) = match axis {
                "chat" => (
                    level_from_exp(chat_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO).0,
                    chat_exp,
                ),
                "vc" => (level_from_exp(vc_exp, VC_EXP_BASE, VC_EXP_RATIO).0, vc_exp),
                _ => (gl, chat_exp + vc_exp),
            };
            RankRow {
                user_id,
                chat_exp,
                vc_exp,
                general_level: gl,
                level,
                value,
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

fn ranking_components(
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

async fn ranking_embed(
    http: &serenity::Context,
    data: &Data,
    axis: &str,
    scope_guild: bool,
    guild_id: Option<u64>,
    page: usize,
    rival_text: Option<&str>,
) -> (CreateEmbed, usize, usize) {
    let rows = {
        let store = data.exp.lock().unwrap();
        build_rows(&store, axis, if scope_guild { guild_id } else { None })
    };
    let total_pages = rows.len().div_ceil(PAGE_SIZE).max(1);
    let page = page.min(total_pages - 1);
    let start = page * PAGE_SIZE;
    let page_rows = &rows[start.min(rows.len())..(start + PAGE_SIZE).min(rows.len())];
    let mut lines = vec![format!(
        "{}ランキング／{}（全{}人）",
        axis_label(axis),
        if scope_guild {
            "サーバー内"
        } else {
            "全体"
        },
        rows.len()
    )];
    if let Some(text) = rival_text {
        lines.push(text.to_string());
    }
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
    (
        CreateEmbed::new()
            .title("EXPランキング")
            .description(lines.join("\n"))
            .colour(0x9B59B6),
        total_pages,
        page,
    )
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
    let (embed, total_pages, _) =
        ranking_embed(http, data, &axis, scope_guild, guild_id, page, None).await;
    let reply = ctx
        .send(
            CreateReply::default()
                .embed(embed)
                .components(ranking_components(&axis, scope_guild, page, total_pages)),
        )
        .await?;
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
            }
            "exp_rank:scope_guild" => {
                scope_guild = true;
                rival_text = None;
            }
            "exp_rank:scope_all" => {
                scope_guild = false;
                rival_text = None;
            }
            "exp_rank:prev" => {
                page = page.saturating_sub(1);
            }
            "exp_rank:next" => {
                page += 1;
            }
            "exp_rank:my_rank" => {
                let uid = interaction.user.id.get();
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
        let (embed, total_pages, fixed_page) = ranking_embed(
            http,
            data,
            &axis,
            scope_guild,
            guild_id,
            page,
            rival_text.as_deref(),
        )
        .await;
        page = fixed_page;
        interaction
            .create_response(
                http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .embed(embed)
                        .components(ranking_components(&axis, scope_guild, page, total_pages)),
                ),
            )
            .await?;
    }
    disable_components(http, &message).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
