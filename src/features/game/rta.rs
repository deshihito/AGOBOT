//! RTA 系配線（原本: src/core/game/rta/ + nurupo_rta/cog.py + sokunuke_rta/cog.py）。
//!
//! Python 版は Supabase + NTP 時計 + リマインダーワーカーの構成だが、
//! ここでは記録を data/rta.json（ローカル JSON）に保存し、経過時間は
//! 自ストアの前回イベント + クールダウンから推定する簡易方式に倒す
//! （DB/NTP は使わない。ボード画像はテキスト Embed で代替）。
//! ぬるぽ/即抜けの記録は Python 版どおり guild_settings の各セクションに置く。

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateMessage,
    CreateSelectMenu, CreateSelectMenuKind, Message, Permissions,
};

use super::lobby::respond_ephemeral;
use crate::features::general::econ::{iso_from_epoch, now_epoch};
use crate::features::{Context, Data, Error};
use crate::logic::game::nurupo_rta::{
    fmt_time, global_pair_records, is_ga, is_new_pair_record, is_nurupo, pair_best_ms,
    pair_records, rank_of as nurupo_rank_of, PairRecord, PendingNurupo, SECTION as NURUPO_SECTION,
};
use crate::logic::game::rta::{
    cooldown_seconds, detect_event, ChannelType as RtaChannelType, ComponentNode, DateTime,
    EmbedField, EmbedSection, InteractionMeta, RtaEmbed, RtaMessage,
};
use crate::logic::game::sokunuke_rta::{
    duration as soku_duration, global_best_records, global_worst_records, measure_on_leave,
    rank_of as soku_rank_of, rank_of_records, SokuRecord, SokuSettings, RECORDS_CAP as SOKU_CAP,
    SECTION as SOKU_SECTION,
};
use crate::logic::support::common::Json;
use crate::shared::json_store::{DirtyFlush, JsonStore};

// ---------------------------------------------------------------------------
// ストア
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct RtaRecord {
    pub guild_id: u64,
    pub channel_id: u64,
    pub user_id: u64,
    pub kind: String,
    pub elapsed_ms: i64,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuildRtaSettings {
    pub notify: bool,
    pub role_id: Option<u64>,
}

impl Default for GuildRtaSettings {
    /// Python 版の初期状態は boardNotify オン。
    fn default() -> Self {
        Self {
            notify: true,
            role_id: None,
        }
    }
}

pub struct RtaFeature {
    file: JsonStore,
    pub records: Vec<RtaRecord>,
    pub settings: HashMap<u64, GuildRtaSettings>,
    /// "guild:user:kind" → 前回成功イベントのエポック秒（available 推定用）。
    pub last_events: HashMap<String, i64>,
    pub nurupo_pending: PendingNurupo,
}

fn json_str(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(text)) => Some(text.clone()),
        _ => None,
    }
}

fn json_i64(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(n)) => Some(*n as i64),
        Some(Json::Str(s)) => s.parse().ok(),
        _ => None,
    }
}

impl RtaFeature {
    pub fn load_default() -> Self {
        Self::load_from(PathBuf::from("data/rta.json"))
    }

    pub fn load_from(path: PathBuf) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let root = file.state().clone();
        let mut records = Vec::new();
        if let Some(Json::Arr(items)) = root.get("records") {
            for item in items {
                let (Some(guild_id), Some(user_id), Some(kind)) = (
                    json_i64(item.get("guild_id")),
                    json_i64(item.get("user_id")),
                    json_str(item.get("kind")),
                ) else {
                    continue;
                };
                records.push(RtaRecord {
                    guild_id: guild_id as u64,
                    channel_id: json_i64(item.get("channel_id")).unwrap_or(0) as u64,
                    user_id: user_id as u64,
                    kind,
                    elapsed_ms: json_i64(item.get("elapsed_ms")).unwrap_or(0),
                    at: json_i64(item.get("at")).unwrap_or(0),
                });
            }
        }
        let mut settings = HashMap::new();
        if let Some(Json::Obj(pairs)) = root.get("settings") {
            for (key, value) in pairs {
                let Ok(guild_id) = key.parse::<u64>() else {
                    continue;
                };
                settings.insert(
                    guild_id,
                    GuildRtaSettings {
                        notify: value.get("notify").map(|v| v.truthy()).unwrap_or(true),
                        role_id: json_i64(value.get("role_id")).map(|v| v as u64),
                    },
                );
            }
        }
        let mut last_events = HashMap::new();
        if let Some(Json::Obj(pairs)) = root.get("last") {
            for (key, value) in pairs {
                if let Some(at) = json_i64(Some(value)) {
                    last_events.insert(key.clone(), at);
                }
            }
        }
        Self {
            file,
            records,
            settings,
            last_events,
            nurupo_pending: PendingNurupo::new(),
        }
    }

    fn sync(&mut self) {
        let records = Json::Arr(
            self.records
                .iter()
                .map(|record| {
                    Json::Obj(vec![
                        ("guild_id".to_string(), Json::Int(record.guild_id as i64)),
                        (
                            "channel_id".to_string(),
                            Json::Int(record.channel_id as i64),
                        ),
                        ("user_id".to_string(), Json::Int(record.user_id as i64)),
                        ("kind".to_string(), Json::Str(record.kind.clone())),
                        ("elapsed_ms".to_string(), Json::Int(record.elapsed_ms)),
                        ("at".to_string(), Json::Int(record.at)),
                    ])
                })
                .collect(),
        );
        let settings = Json::Obj(
            self.settings
                .iter()
                .map(|(guild_id, setting)| {
                    (
                        guild_id.to_string(),
                        Json::Obj(vec![
                            ("notify".to_string(), Json::Bool(setting.notify)),
                            (
                                "role_id".to_string(),
                                match setting.role_id {
                                    Some(id) => Json::Int(id as i64),
                                    None => Json::Null,
                                },
                            ),
                        ]),
                    )
                })
                .collect(),
        );
        let last = Json::Obj(
            self.last_events
                .iter()
                .map(|(key, at)| (key.clone(), Json::Int(*at)))
                .collect(),
        );
        let root = Json::Obj(vec![
            ("records".to_string(), records),
            ("settings".to_string(), settings),
            ("last".to_string(), last),
        ]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }

    pub fn settings_for(&self, guild_id: u64) -> GuildRtaSettings {
        self.settings.get(&guild_id).cloned().unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// メッセージ変換（serenity → logic の RtaMessage）
// ---------------------------------------------------------------------------

#[allow(deprecated)] // legacy interaction は interaction_metadata の無い旧メッセージ用フォールバック
async fn to_rta_message(ctx: &serenity::Context, msg: &Message) -> RtaMessage {
    let channel_type = match msg.channel_id.to_channel(&ctx.http).await {
        Ok(serenity::Channel::Guild(channel)) => Some(match channel.kind {
            serenity::ChannelType::Text => RtaChannelType::Text,
            serenity::ChannelType::News => RtaChannelType::News,
            serenity::ChannelType::PublicThread => RtaChannelType::PublicThread,
            serenity::ChannelType::PrivateThread => RtaChannelType::PrivateThread,
            serenity::ChannelType::NewsThread => RtaChannelType::NewsThread,
            _ => RtaChannelType::Other(-1),
        }),
        _ => None,
    };
    let embeds = msg
        .embeds
        .iter()
        .map(|embed| RtaEmbed {
            title: embed.title.clone(),
            description: embed.description.clone(),
            url: embed.url.clone(),
            embed_type: embed.kind.clone(),
            author: embed.author.as_ref().map(|author| EmbedSection {
                name: Some(author.name.clone()),
                url: author.url.clone(),
                proxy_url: author.proxy_icon_url.clone(),
                ..Default::default()
            }),
            footer: embed.footer.as_ref().map(|footer| EmbedSection {
                text: Some(footer.text.clone()),
                url: footer.icon_url.clone(),
                proxy_url: footer.proxy_icon_url.clone(),
                ..Default::default()
            }),
            provider: embed.provider.as_ref().map(|provider| EmbedSection {
                name: provider.name.clone(),
                url: provider.url.clone(),
                ..Default::default()
            }),
            image: embed.image.as_ref().map(|image| EmbedSection {
                url: Some(image.url.clone()),
                proxy_url: image.proxy_url.clone(),
                ..Default::default()
            }),
            thumbnail: embed.thumbnail.as_ref().map(|thumb| EmbedSection {
                url: Some(thumb.url.clone()),
                proxy_url: thumb.proxy_url.clone(),
                ..Default::default()
            }),
            video: embed.video.as_ref().map(|video| EmbedSection {
                url: Some(video.url.clone()),
                ..Default::default()
            }),
            fields: embed
                .fields
                .iter()
                .map(|field| EmbedField {
                    name: field.name.clone(),
                    value: field.value.clone(),
                })
                .collect(),
        })
        .collect();
    let components = msg
        .components
        .iter()
        .map(|row| ComponentNode {
            children: row
                .components
                .iter()
                .map(|component| match component {
                    serenity::ActionRowComponent::Button(button) => ComponentNode {
                        content: button.label.clone(),
                        ..Default::default()
                    },
                    _ => ComponentNode::default(),
                })
                .collect(),
            ..Default::default()
        })
        .collect();
    let interaction_metadata = msg.interaction_metadata.as_ref().map(|meta| {
        let (user_id, id) = match meta.as_ref() {
            serenity::MessageInteractionMetadata::Command(meta) => {
                (Some(meta.user.id.get()), Some(meta.id.get()))
            }
            serenity::MessageInteractionMetadata::Component(meta) => {
                (Some(meta.user.id.get()), Some(meta.id.get()))
            }
            serenity::MessageInteractionMetadata::ModalSubmit(meta) => {
                (Some(meta.user.id.get()), Some(meta.id.get()))
            }
            _ => (None, None),
        };
        InteractionMeta {
            interaction_type: Some(2),
            user_id,
            id,
        }
    });
    RtaMessage {
        id: Some(msg.id.get()),
        in_guild: msg.guild_id.is_some(),
        channel_type,
        author_id: Some(msg.author.id.get()),
        application_id: msg.application_id.map(|id| id.get()),
        webhook_id: msg.webhook_id.map(|id| id.get()),
        content: msg.content.clone(),
        embeds,
        components,
        interaction_metadata,
        legacy_interaction_user_id: msg
            .interaction
            .as_ref()
            .map(|interaction| interaction.user.id.get()),
        legacy_interaction_id: msg
            .interaction
            .as_ref()
            .map(|interaction| interaction.id.get()),
        edited_at: msg.edited_timestamp.map(|ts| DateTime {
            epoch_seconds: ts.unix_timestamp(),
            nanos: 0,
        }),
    }
}

// ---------------------------------------------------------------------------
// メッセージ処理（ぬるぽ + bump 系検知）
// ---------------------------------------------------------------------------

/// main.rs の Message 分岐から全メッセージに対して呼ぶ。
pub async fn handle_message(ctx: &serenity::Context, msg: &Message, data: &Data) {
    let Some(guild_id) = msg.guild_id.map(|g| g.get()) else {
        return;
    };
    // ---- ぬるぽRTA（非 Bot・非 Webhook・日本語ギルドのみ） ----
    if !msg.author.bot && msg.webhook_id.is_none() {
        let locale_is_ja = ctx
            .cache
            .guild(serenity::GuildId::new(guild_id))
            .map(|guild| guild.preferred_locale.starts_with("ja"))
            .unwrap_or(false);
        if locale_is_ja {
            handle_nurupo(ctx, msg, data, guild_id).await;
        }
    }
    // ---- bump 系 RTA ----
    let rta_message = to_rta_message(ctx, msg).await;
    let Some(event) = detect_event(&rta_message) else {
        return;
    };
    let Some(user_id) = event.user_id else {
        return;
    };
    let kind = event.kind.to_string();
    let event_at = event.event_at.epoch_seconds;
    let channel_id = msg.channel_id.get();
    let (elapsed_ms, due_at) = {
        let mut rta = data.rta.lock().unwrap();
        let key = format!("{guild_id}:{user_id}:{kind}");
        let cooldown = cooldown_seconds(&kind).unwrap_or(0);
        let available = rta
            .last_events
            .get(&key)
            .map(|last| *last + cooldown)
            .unwrap_or(event_at);
        let elapsed_ms = ((event_at - available).max(0) * 1000).max(0);
        let due = event
            .due_at
            .map(|dt| dt.epoch_seconds)
            .unwrap_or(event_at + cooldown);
        rta.records.push(RtaRecord {
            guild_id,
            channel_id,
            user_id,
            kind: kind.clone(),
            elapsed_ms,
            at: event_at,
        });
        if rta.records.len() > 5000 {
            let excess = rta.records.len() - 5000;
            rta.records.drain(..excess);
        }
        rta.last_events.insert(key, event_at);
        rta.sync();
        (elapsed_ms, due)
    };
    let _ = elapsed_ms;
    // リマインダー（通知オンのギルドのみ、due_at に同チャンネルへ通知）。
    let settings = data.rta.lock().unwrap().settings_for(guild_id);
    if settings.notify && (due_at as f64) > now_epoch() {
        let http = ctx.http.clone();
        let wait = ((due_at as f64) - now_epoch()).max(0.0) as u64;
        let role_id = settings.role_id;
        let kind_label = kind.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(wait)).await;
            let mention = role_id.map(|id| format!("<@&{id}> ")).unwrap_or_default();
            let _ = ChannelId::new(channel_id)
                .send_message(
                    &http,
                    CreateMessage::new()
                        .content(format!(
                            "{mention}⏰ {kind_label} の実行可能時間になりました。"
                        ))
                        .allowed_mentions(
                            serenity::CreateAllowedMentions::new().roles(
                                role_id
                                    .map(serenity::RoleId::new)
                                    .into_iter()
                                    .collect::<Vec<_>>(),
                            ),
                        ),
                )
                .await;
        });
    }
}

async fn handle_nurupo(ctx: &serenity::Context, msg: &Message, data: &Data, guild_id: u64) {
    let now = msg.timestamp.unix_timestamp() as f64;
    let channel_id = msg.channel_id.get();
    let author = msg.author.id.get();
    if is_ga(&msg.content) {
        let matched = data
            .rta
            .lock()
            .unwrap()
            .nurupo_pending
            .match_pending(channel_id, author, now);
        if let Some((nurupo_user, elapsed_ms)) = matched {
            record_nurupo(ctx, msg, data, guild_id, nurupo_user, author, elapsed_ms).await;
            return;
        }
    }
    if is_nurupo(&msg.content) {
        data.rta
            .lock()
            .unwrap()
            .nurupo_pending
            .add(channel_id, author, now);
    }
}

fn nurupo_records_of(section: &Json) -> Vec<PairRecord> {
    let mut rows = Vec::new();
    if let Some(Json::Arr(items)) = section.get("records") {
        for item in items {
            rows.push(PairRecord {
                nurupo_user_id: json_str(item.get("nurupo_user_id")),
                ga_user_id: json_str(item.get("ga_user_id")),
                elapsed_ms: json_i64(item.get("elapsed_ms")),
            });
        }
    }
    rows
}

#[allow(clippy::too_many_arguments)]
async fn record_nurupo(
    ctx: &serenity::Context,
    msg: &Message,
    data: &Data,
    guild_id: u64,
    nurupo_user: u64,
    ga_user: u64,
    elapsed_ms: i64,
) {
    let pair = (nurupo_user.to_string(), ga_user.to_string());
    let section = data
        .guild_settings
        .get_raw_section(guild_id as i64, NURUPO_SECTION);
    let mut rows = nurupo_records_of(&section);
    let previous_best = pair_best_ms(&rows, (&pair.0, &pair.1));
    let is_new = is_new_pair_record(previous_best, elapsed_ms);
    rows.push(PairRecord {
        nurupo_user_id: Some(pair.0.clone()),
        ga_user_id: Some(pair.1.clone()),
        elapsed_ms: Some(elapsed_ms),
    });
    if rows.len() > 1000 {
        let excess = rows.len() - 1000;
        rows.drain(..excess);
    }
    let records_json = Json::Arr(
        rows.iter()
            .map(|row| {
                Json::Obj(vec![
                    (
                        "nurupo_user_id".to_string(),
                        Json::Str(row.nurupo_user_id.clone().unwrap_or_default()),
                    ),
                    (
                        "ga_user_id".to_string(),
                        Json::Str(row.ga_user_id.clone().unwrap_or_default()),
                    ),
                    (
                        "elapsed_ms".to_string(),
                        Json::Int(row.elapsed_ms.unwrap_or(0)),
                    ),
                    ("at".to_string(), Json::Str(iso_from_epoch(now_epoch()))),
                ])
            })
            .collect(),
    );
    data.guild_settings.update_raw_section(
        guild_id as i64,
        NURUPO_SECTION,
        &[("records".to_string(), Some(records_json))],
        now_epoch(),
    );
    // 順位（ペアベスト基準・最速側）。
    let pair_best = pair_best_ms(&rows, (&pair.0, &pair.1)).unwrap_or(elapsed_ms);
    let local_rank = nurupo_rank_of(pair_best, &pair_records(&rows, false), false);
    let all_sections = data.guild_settings.all_raw_sections(NURUPO_SECTION);
    let global_rank = nurupo_rank_of(
        pair_best,
        &global_pair_records(&all_sections_map(&all_sections), false),
        false,
    );
    let ga_name = msg
        .member
        .as_ref()
        .and_then(|member| member.nick.clone())
        .unwrap_or_else(|| msg.author.name.clone());
    let nurupo_name = serenity::GuildId::new(guild_id)
        .member(&ctx.http, serenity::UserId::new(nurupo_user))
        .await
        .map(|member| {
            member
                .nick
                .clone()
                .unwrap_or_else(|| member.user.name.clone())
        })
        .unwrap_or_else(|_| nurupo_user.to_string());
    let mut description = format!(
        "**{nurupo_name}** のぬるぽに **{ga_name}** がｶﾞｯ！\n記録 **{}**！",
        fmt_time(elapsed_ms)
    );
    if is_new {
        description += " コンビ新記録！";
    }
    description +=
        &format!("\nランキング このサーバー **{local_rank}位** / 全サーバー **{global_rank}位**");
    let embed = CreateEmbed::new()
        .title("ぬるぽRTA")
        .description(description)
        .color(0xFFFFFF);
    let _ = msg
        .channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .embed(embed)
                .allowed_mentions(serenity::CreateAllowedMentions::new()),
        )
        .await;
}

/// all_raw_sections の戻り値を logic の global_pair_records 向けに直す。
fn all_sections_map(
    sections: &[(String, Json)],
) -> std::collections::HashMap<String, Vec<PairRecord>> {
    let mut map = std::collections::HashMap::new();
    for (guild_id, section) in sections {
        map.insert(guild_id.clone(), nurupo_records_of(section));
    }
    map
}

// ---------------------------------------------------------------------------
// ボード（/general から開く。誰でも切替できる公開パネル）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardScope {
    Local,
    Global,
    Me,
}

fn board_buttons(prefix: &str) -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(format!("{prefix}:fast"))
            .label("最速")
            .style(ButtonStyle::Primary),
        CreateButton::new(format!("{prefix}:slow"))
            .label("最遅")
            .style(ButtonStyle::Secondary),
        CreateButton::new(format!("{prefix}:local"))
            .label("このサーバー")
            .style(ButtonStyle::Secondary),
        CreateButton::new(format!("{prefix}:global"))
            .label("全サーバー")
            .style(ButtonStyle::Secondary),
        CreateButton::new(format!("{prefix}:me"))
            .label("自分")
            .style(ButtonStyle::Secondary),
    ])]
}

fn fmt_ms(ms: i64) -> String {
    if ms < 60_000 {
        format!("{:.3}秒", ms as f64 / 1000.0)
    } else {
        format!("{}分{:.1}秒", ms / 60_000, (ms % 60_000) as f64 / 1000.0)
    }
}

/// bump 系 RTA ボード（ユーザー×種類単位の代表記録）。
fn rta_board_embed(
    data: &Data,
    guild_id: u64,
    viewer: u64,
    slowest: bool,
    scope: BoardScope,
) -> CreateEmbed {
    let rta = data.rta.lock().unwrap();
    let kind_word = if slowest {
        "最遅ランキング"
    } else {
        "RTAランキング"
    };
    let title = match scope {
        BoardScope::Global => format!("全サーバー {kind_word}"),
        _ => format!("このサーバー {kind_word}"),
    };
    // (user, kind) ごとの代表値。
    let mut best: HashMap<(u64, String), i64> = HashMap::new();
    for record in &rta.records {
        if scope != BoardScope::Global && record.guild_id != guild_id {
            continue;
        }
        if scope == BoardScope::Me && record.user_id != viewer {
            continue;
        }
        let key = (record.user_id, record.kind.clone());
        best.entry(key)
            .and_modify(|current| {
                if (slowest && record.elapsed_ms > *current)
                    || (!slowest && record.elapsed_ms < *current)
                {
                    *current = record.elapsed_ms;
                }
            })
            .or_insert(record.elapsed_ms);
    }
    let mut rows: Vec<((u64, String), i64)> = best.into_iter().collect();
    rows.sort_by(|a, b| {
        if slowest {
            b.1.cmp(&a.1)
        } else {
            a.1.cmp(&b.1)
        }
    });
    let body = if rows.is_empty() {
        "まだ記録がありません。".to_string()
    } else {
        rows.iter()
            .take(15)
            .enumerate()
            .map(|(index, ((user_id, kind), ms))| {
                format!("{}. <@{user_id}>（{kind}）— {}", index + 1, fmt_ms(*ms))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    CreateEmbed::new()
        .title(title)
        .description(body)
        .color(0xFFFFFF)
}

/// ぬるぽ RTA ボード。
fn nurupo_board_embed(
    data: &Data,
    guild_id: u64,
    slowest: bool,
    scope: BoardScope,
    viewer: u64,
) -> CreateEmbed {
    let kind_word = if slowest {
        "最遅ランキング"
    } else {
        "RTAランキング"
    };
    let mut rows: Vec<(String, String, i64)> = Vec::new();
    match scope {
        BoardScope::Global => {
            let all = data.guild_settings.all_raw_sections(NURUPO_SECTION);
            for best in global_pair_records(&all_sections_map(&all), slowest) {
                rows.push((best.nurupo_user_id, best.ga_user_id, best.elapsed_ms));
            }
        }
        _ => {
            let section = data
                .guild_settings
                .get_raw_section(guild_id as i64, NURUPO_SECTION);
            let records = nurupo_records_of(&section);
            for best in pair_records(&records, slowest) {
                if scope == BoardScope::Me
                    && best.nurupo_user_id != viewer.to_string()
                    && best.ga_user_id != viewer.to_string()
                {
                    continue;
                }
                rows.push((best.nurupo_user_id, best.ga_user_id, best.elapsed_ms));
            }
        }
    }
    let title = match scope {
        BoardScope::Global => format!("全サーバー ぬるぽ{kind_word}"),
        _ => format!("このサーバー ぬるぽ{kind_word}"),
    };
    let body = if rows.is_empty() {
        "まだ記録がありません。".to_string()
    } else {
        rows.iter()
            .take(15)
            .enumerate()
            .map(|(index, (nurupo, ga, ms))| {
                format!("{}. <@{nurupo}> × <@{ga}> — {}", index + 1, fmt_time(*ms))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    CreateEmbed::new()
        .title(title)
        .description(body)
        .color(0xFFFFFF)
}

fn soku_settings_of(section: &Json) -> (SokuSettings, HashMap<String, f64>) {
    let settings = SokuSettings {
        measurement_enabled: section.get("measurement_enabled").map(|v| v.truthy()),
        vc_auto_join_enabled: section.get("vc_auto_join_enabled").map(|v| v.truthy()),
        notify_channel_id: json_i64(section.get("notify_channel_id")),
        records: match section.get("records") {
            Some(Json::Arr(items)) => items
                .iter()
                .map(|item| SokuRecord {
                    user_id: json_str(item.get("user_id")),
                    elapsed: match item.get("elapsed") {
                        Some(Json::Num(n)) => Some(*n),
                        Some(Json::Int(n)) => Some(*n as f64),
                        _ => None,
                    },
                })
                .collect(),
            _ => Vec::new(),
        },
    };
    let mut joins = HashMap::new();
    if let Some(Json::Obj(pairs)) = section.get("joins") {
        for (key, value) in pairs {
            if let Some(Json::Str(text)) = Some(value) {
                if let Some(epoch) = crate::features::general::econ::epoch_from_iso(text) {
                    joins.insert(key.clone(), epoch);
                }
            }
        }
    }
    (settings, joins)
}

/// 即抜け RTA ボード。
fn sokunuke_board_embed(
    data: &Data,
    guild_id: u64,
    slowest: bool,
    scope: BoardScope,
    viewer: u64,
) -> CreateEmbed {
    let kind_word = if slowest {
        "最遅ランキング"
    } else {
        "RTAランキング"
    };
    let mut rows: Vec<(String, f64)> = Vec::new();
    match scope {
        BoardScope::Global => {
            let all = data.guild_settings.all_raw_sections(SOKU_SECTION);
            let mut map: HashMap<String, Vec<SokuRecord>> = HashMap::new();
            for (gid, section) in &all {
                map.insert(gid.clone(), soku_settings_of(section).0.records);
            }
            let bests = if slowest {
                global_worst_records(&map)
            } else {
                global_best_records(&map)
            };
            for best in bests {
                rows.push((best.user_id, best.elapsed));
            }
        }
        _ => {
            let section = data
                .guild_settings
                .get_raw_section(guild_id as i64, SOKU_SECTION);
            let (settings, _) = soku_settings_of(&section);
            let mut best: HashMap<String, f64> = HashMap::new();
            for record in &settings.records {
                let (Some(user_id), Some(elapsed)) = (&record.user_id, record.elapsed) else {
                    continue;
                };
                if scope == BoardScope::Me && *user_id != viewer.to_string() {
                    continue;
                }
                best.entry(user_id.clone())
                    .and_modify(|current| {
                        if (slowest && elapsed > *current) || (!slowest && elapsed < *current) {
                            *current = elapsed;
                        }
                    })
                    .or_insert(elapsed);
            }
            rows = best.into_iter().collect();
            rows.sort_by(|a, b| {
                if slowest {
                    b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
                } else {
                    a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)
                }
            });
        }
    }
    let title = match scope {
        BoardScope::Global => format!("全サーバー 即抜け{kind_word}"),
        _ => format!("このサーバー 即抜け{kind_word}"),
    };
    let body = if rows.is_empty() {
        "まだ記録がありません。".to_string()
    } else {
        rows.iter()
            .take(15)
            .enumerate()
            .map(|(index, (user_id, elapsed))| {
                format!("{}. <@{user_id}> — {}", index + 1, soku_duration(*elapsed))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    CreateEmbed::new()
        .title(title)
        .description(body)
        .color(0xFFFFFF)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardKind {
    Rta,
    Nurupo,
    Sokunuke,
}

fn board_embed(
    data: &Data,
    kind: BoardKind,
    guild_id: u64,
    viewer: u64,
    slowest: bool,
    scope: BoardScope,
) -> CreateEmbed {
    match kind {
        BoardKind::Rta => rta_board_embed(data, guild_id, viewer, slowest, scope),
        BoardKind::Nurupo => nurupo_board_embed(data, guild_id, slowest, scope, viewer),
        BoardKind::Sokunuke => sokunuke_board_embed(data, guild_id, slowest, scope, viewer),
    }
}

/// ボードを開く（/general dispatch から）。切替は誰でもできる。
/// slowest / scope は旧ボード ID 互換プリセットの初期状態。
pub async fn open_board(
    http: &serenity::Context,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    kind: BoardKind,
    slowest: bool,
    scope: BoardScope,
) {
    let prefix = match kind {
        BoardKind::Rta => "rtaboard",
        BoardKind::Nurupo => "nurupoboard",
        BoardKind::Sokunuke => "sokuboard",
    };
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
    let viewer = interaction.user.id.get();
    let mut slowest = slowest;
    let mut scope = scope;
    let render = |data: &Data, slowest: bool, scope: BoardScope| {
        board_embed(data, kind, guild_id, viewer, slowest, scope)
    };
    let responded = interaction
        .create_response(
            http,
            serenity::CreateInteractionResponse::Message(
                serenity::CreateInteractionResponseMessage::new()
                    .embed(render(data, slowest, scope))
                    .components(board_buttons(prefix))
                    .ephemeral(true),
            ),
        )
        .await;
    if responded.is_err() {
        return;
    }
    let Ok(mut message) = interaction.get_response(http).await else {
        return;
    };
    let shard = http.shard.clone();
    let mut collector = message
        .await_component_interactions(&shard)
        .timeout(Duration::from_secs(300))
        .stream();
    while let Some(action) = collector.next().await {
        match action.data.custom_id.as_str() {
            id if id.ends_with(":fast") => slowest = false,
            id if id.ends_with(":slow") => slowest = true,
            id if id.ends_with(":local") => scope = BoardScope::Local,
            id if id.ends_with(":global") => scope = BoardScope::Global,
            id if id.ends_with(":me") => scope = BoardScope::Me,
            _ => continue,
        }
        let _ = action
            .create_response(
                http,
                serenity::CreateInteractionResponse::UpdateMessage(
                    serenity::CreateInteractionResponseMessage::new()
                        .embed(render(data, slowest, scope))
                        .components(board_buttons(prefix)),
                ),
            )
            .await;
    }
    let _ = message
        .edit(http, serenity::EditMessage::new().components(Vec::new()))
        .await;
}

// ---------------------------------------------------------------------------
// /bumprta 設定コマンド
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, poise::ChoiceParameter)]
pub enum BumpAction {
    #[name = "status"]
    Status,
    #[name = "on"]
    On,
    #[name = "off"]
    Off,
    #[name = "role"]
    Role,
}

/// Bump RTA の通知設定。
#[poise::command(slash_command)]
pub async fn bumprta(
    ctx: Context<'_>,
    #[description = "操作"] action: BumpAction,
) -> Result<(), Error> {
    let data = ctx.data();
    let Some(guild_id) = ctx.guild_id().map(|g| g.get()) else {
        ctx.send(
            poise::CreateReply::default()
                .content("このコマンドはサーバー内でのみ使えます。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let manage = ctx
        .author_member()
        .await
        .map(|member| {
            member
                .permissions
                .map(|p| p.contains(Permissions::MANAGE_GUILD))
                .unwrap_or(false)
        })
        .unwrap_or(false);
    match action {
        BumpAction::Status => {
            let settings = data.rta.lock().unwrap().settings_for(guild_id);
            let role_text = settings
                .role_id
                .map(|id| format!("<@&{id}>"))
                .unwrap_or_else(|| "なし".to_string());
            ctx.send(
                poise::CreateReply::default()
                    .content(format!(
                        "boardNotify: **{}**（初期状態: オン）\n通知メンションロール: {role_text}",
                        if settings.notify { "オン" } else { "オフ" }
                    ))
                    .ephemeral(true),
            )
            .await?;
        }
        BumpAction::On | BumpAction::Off => {
            if !manage {
                ctx.send(
                    poise::CreateReply::default()
                        .content("この操作にはサーバー管理権限が必要です。")
                        .ephemeral(true),
                )
                .await?;
                return Ok(());
            }
            let enabled = matches!(action, BumpAction::On);
            {
                let mut rta = data.rta.lock().unwrap();
                rta.settings.entry(guild_id).or_default().notify = enabled;
                rta.sync();
            }
            ctx.send(
                poise::CreateReply::default()
                    .content(format!(
                        "boardNotifyを **{}** にしました。",
                        if enabled { "オン" } else { "オフ" }
                    ))
                    .ephemeral(true),
            )
            .await?;
        }
        BumpAction::Role => {
            if !manage {
                ctx.send(
                    poise::CreateReply::default()
                        .content("この操作にはサーバー管理権限が必要です。")
                        .ephemeral(true),
                )
                .await?;
                return Ok(());
            }
            let http: &serenity::Context = ctx.serenity_context();
            let reply = ctx
                .send(
                    poise::CreateReply::default()
                        .content(
                            "通知時にメンションするロールを選んでください（選択を外すと解除）。",
                        )
                        .components(vec![CreateActionRow::SelectMenu(
                            CreateSelectMenu::new(
                                "bumprta:role",
                                CreateSelectMenuKind::Role {
                                    default_roles: None,
                                },
                            )
                            .min_values(0)
                            .max_values(1),
                        )])
                        .ephemeral(true),
                )
                .await?;
            let message = reply.into_message().await?;
            let owner = ctx.author().id.get();
            let Some(action) = crate::features::general::econ::wait_owner_action(
                http,
                &http.shard.clone(),
                &message,
                owner,
                Duration::from_secs(300),
            )
            .await
            else {
                return Ok(());
            };
            let role_id = match &action.data.kind {
                serenity::ComponentInteractionDataKind::RoleSelect { values } => {
                    values.first().map(|id| id.get())
                }
                _ => None,
            };
            if let Some(role_id) = role_id {
                if role_id == guild_id {
                    let _ = respond_ephemeral(
                        http,
                        &action,
                        "@everyone や連携サービス用のロールは指定できません。",
                    )
                    .await;
                    return Ok(());
                }
                let managed = serenity::GuildId::new(guild_id)
                    .roles(&http.http)
                    .await
                    .map(|roles| {
                        roles
                            .values()
                            .find(|role| role.id.get() == role_id)
                            .map(|role| role.managed)
                            .unwrap_or(false)
                    })
                    .unwrap_or(false);
                if managed {
                    let _ = respond_ephemeral(
                        http,
                        &action,
                        "@everyone や連携サービス用のロールは指定できません。",
                    )
                    .await;
                    return Ok(());
                }
            }
            {
                let mut rta = data.rta.lock().unwrap();
                rta.settings.entry(guild_id).or_default().role_id = role_id;
                rta.sync();
            }
            let _ = action
                .create_response(
                    http,
                    serenity::CreateInteractionResponse::UpdateMessage(
                        serenity::CreateInteractionResponseMessage::new()
                            .content(match role_id {
                                Some(id) => {
                                    format!("通知メンションロールを <@&{id}> に設定しました。")
                                }
                                None => "通知メンションロールを解除しました。".to_string(),
                            })
                            .components(Vec::new()),
                    ),
                )
                .await;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 即抜け RTA（参加/退出フック）
// ---------------------------------------------------------------------------

/// メンバー参加（main.rs の GuildMemberAddition から）。
pub fn on_member_join(data: &Data, guild_id: u64, user_id: u64, is_bot: bool) {
    if is_bot {
        return;
    }
    let store = &data.guild_settings;
    let section = store.get_raw_section(guild_id as i64, SOKU_SECTION);
    let mut joins: Vec<(String, Json)> = match section.get("joins") {
        Some(Json::Obj(pairs)) => pairs.clone(),
        _ => Vec::new(),
    };
    let key = user_id.to_string();
    let value = Json::Str(iso_from_epoch(now_epoch()));
    if let Some(slot) = joins.iter_mut().find(|(k, _)| *k == key) {
        slot.1 = value;
    } else {
        joins.push((key, value));
    }
    store.update_raw_section(
        guild_id as i64,
        SOKU_SECTION,
        &[("joins".to_string(), Some(Json::Obj(joins)))],
        now_epoch(),
    );
}

/// メンバー退出（main.rs の GuildMemberRemoval から）。記録できたら告知する。
pub async fn on_member_leave(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    user_id: u64,
    is_bot: bool,
    display_name: &str,
) {
    if is_bot {
        return;
    }
    let now = now_epoch();
    let (elapsed, settings_snapshot) = {
        let store = &data.guild_settings;
        let section = store.get_raw_section(guild_id as i64, SOKU_SECTION);
        let (settings, mut joins) = soku_settings_of(&section);
        let Some(joined) = joins.remove(&user_id.to_string()) else {
            return;
        };
        // joins の書き戻し（Python 版は enabled 判定より前に保存する）。
        let joins_json = Json::Obj(
            joins
                .iter()
                .map(|(key, at)| (key.clone(), Json::Str(iso_from_epoch(*at))))
                .collect(),
        );
        store.update_raw_section(
            guild_id as i64,
            SOKU_SECTION,
            &[("joins".to_string(), Some(joins_json))],
            now,
        );
        if !settings.enabled("measurement_enabled") {
            return;
        }
        let Some(elapsed) = measure_on_leave(joined, now) else {
            return;
        };
        let mut records = settings.records.clone();
        records.push(SokuRecord {
            user_id: Some(user_id.to_string()),
            elapsed: Some(elapsed),
        });
        if records.len() > SOKU_CAP {
            let excess = records.len() - SOKU_CAP;
            records.drain(..excess);
        }
        let records_json = Json::Arr(
            records
                .iter()
                .map(|record| {
                    Json::Obj(vec![
                        (
                            "user_id".to_string(),
                            Json::Str(record.user_id.clone().unwrap_or_default()),
                        ),
                        (
                            "elapsed".to_string(),
                            Json::Num(record.elapsed.unwrap_or(0.0)),
                        ),
                        ("at".to_string(), Json::Str(iso_from_epoch(now))),
                    ])
                })
                .collect(),
        );
        store.update_raw_section(
            guild_id as i64,
            SOKU_SECTION,
            &[("records".to_string(), Some(records_json))],
            now,
        );
        (elapsed, records)
    };
    // 告知先: notify_channel_id → システムチャンネル。
    let section = data
        .guild_settings
        .get_raw_section(guild_id as i64, SOKU_SECTION);
    let (settings, _) = soku_settings_of(&section);
    let channel_id = settings
        .notify_channel_id
        .map(|id| id as u64)
        .filter(|id| *id > 0)
        .or_else(|| {
            ctx.cache
                .guild(serenity::GuildId::new(guild_id))
                .and_then(|guild| guild.system_channel_id.map(|id| id.get()))
        });
    let Some(channel_id) = channel_id else {
        return;
    };
    let local_rank = soku_rank_of(elapsed, &settings_snapshot, false);
    let all = data.guild_settings.all_raw_sections(SOKU_SECTION);
    let mut map: HashMap<String, Vec<SokuRecord>> = HashMap::new();
    for (gid, section) in &all {
        map.insert(gid.clone(), soku_settings_of(section).0.records);
    }
    let global_rank = rank_of_records(elapsed, &global_best_records(&map), false);
    let embed = CreateEmbed::new()
        .title("即抜けRTA")
        .description(format!(
            "おっ、**{display_name}** さんが即抜け！\n記録 **{}**！\nランキング このサーバー **{local_rank}位** / 全サーバー **{global_rank}位**",
            soku_duration(elapsed)
        ))
        .color(0xFFFFFF);
    let _ = ChannelId::new(channel_id)
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .embed(embed)
                .allowed_mentions(serenity::CreateAllowedMentions::new()),
        )
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rta_store_round_trip() {
        let dir = std::env::temp_dir().join(format!("agobot-rta-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("rta.json");
        {
            let mut feature = RtaFeature::load_from(path.clone());
            feature.records.push(RtaRecord {
                guild_id: 1,
                channel_id: 2,
                user_id: 3,
                kind: "bump".to_string(),
                elapsed_ms: 1234,
                at: 100,
            });
            feature.settings.insert(
                1,
                GuildRtaSettings {
                    notify: false,
                    role_id: Some(9),
                },
            );
            feature.sync();
        }
        let reloaded = RtaFeature::load_from(path);
        assert_eq!(reloaded.records.len(), 1);
        assert_eq!(reloaded.records[0].elapsed_ms, 1234);
        assert_eq!(reloaded.settings_for(1).role_id, Some(9));
        assert!(reloaded.settings_for(2).notify);
    }

    #[test]
    fn service_types_cover_detect_kinds() {
        for kind in crate::logic::game::rta::RTA_SERVICE_TYPES {
            assert!(cooldown_seconds(kind).is_some(), "{kind}");
        }
    }
}
