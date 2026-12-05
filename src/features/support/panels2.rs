//! support 基盤・運用系の設定画面と永続パネル（バッチ BG）。
//! 元: core/support/ 配下の各設定 View（sticky / honeypot /
//! vc_auto_start / voice_trigger / roles / auth_panel / ticket /
//! muted / globalchat / bot_fixer / quest / sns / person_analysis /
//! server_analytics / earthquake / worldbox link）と、
//! entry.py の dispatch 分岐・on_interaction 受け口。
//!
//! 呼び出し形態は Python 版に合わせる:
//! - /support パネルの dispatch から開く設定画面は、新しい
//!   ephemeral メッセージとして送る（Python 版 send_message と同じ）。
//!   表示状態は `SupportOpsState.ui` にメッセージ ID ごと保持する。
//! - 公開パネル（チケット/ロール/認証）は永続 View の代替として
//!   custom_id を main.rs 経由でここへ振り分ける（ID は Python 版と同一）。
//! - パネルは Components V2 ではなく Embed＋ボタン/セレクト
//!   （AGOBOT の既定方針）。
//!
//! TODO / Python 版との差分:
//! - server_analytics / person_analysis は画像カードで描画する
//!   （フォントが無い環境ではテキスト表へフォールバック）。
//! - earthquake は震度バッジ画像＋ Components V2 で投稿する
//!   （地図画像は Python 版でも未実装のため差分なし）。
//! - quest / sns の通知メッセージは Python 版と同じく
//!   Components V2（Container＋TextDisplay＋MediaGallery）で送る。

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ChannelType, ComponentInteraction, CreateActionRow, CreateButton,
    CreateEmbed, CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    GuildId, InputTextStyle, ModalInteraction, RoleId, UserId,
};

use crate::features::{Data, Error};
use crate::logic::support::common::Json as CommonJson;

use super::ops_state::{ScreenKind, ScreenState};
use super::GuildSettingsStore;

pub const MANAGE_GUILD_REQUIRED: &str = "この設定にはサーバー管理権限が必要です。";
pub const SETTINGS_UPDATE_FAILED: &str =
    "設定の更新に失敗しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";
pub const COLOR: u32 = 0xFFFFFF;

// ---------------------------------------------------------------------
// 共通ヘルパー
// ---------------------------------------------------------------------

/// セクションの生 Json から RawValue 系へ寄せる変換（sticky 用）。
fn raw_value(value: Option<&CommonJson>) -> crate::logic::support::sticky::RawValue {
    use crate::logic::support::sticky::RawValue;
    match value {
        Some(CommonJson::Int(n)) => RawValue::Int(*n),
        Some(CommonJson::Bool(b)) => RawValue::Bool(*b),
        Some(CommonJson::Str(s)) => RawValue::Str(s.clone()),
        Some(_) => RawValue::Other,
        None => RawValue::Missing,
    }
}

pub fn sticky_settings(
    data: &Data,
    guild_id: i64,
) -> crate::logic::support::sticky::StickySettings {
    use crate::logic::support::sticky::{get_sticky_settings, StickyRaw, STICKY_SECTION};
    let section = data
        .guild_settings
        .get_raw_section(guild_id, STICKY_SECTION);
    let raw = StickyRaw {
        channel_id: raw_value(section.get("channel_id")),
        message_id: raw_value(section.get("message_id")),
        enabled: raw_value(section.get("enabled")),
        content: raw_value(section.get("content")),
    };
    get_sticky_settings(&raw)
}

pub fn honeypot_settings(
    data: &Data,
    guild_id: i64,
) -> crate::logic::support::honeypot::HoneypotSettings {
    use crate::logic::support::honeypot::{
        get_honeypot_settings, HoneypotRaw, RawId, HONEYPOT_SECTION,
    };
    let section = data
        .guild_settings
        .get_raw_section(guild_id, HONEYPOT_SECTION);
    let raw_id = |value: Option<&CommonJson>| match value {
        Some(CommonJson::Int(n)) => RawId::Int(*n),
        Some(CommonJson::Bool(b)) => RawId::Bool(*b),
        Some(_) => RawId::Other,
        None => RawId::Missing,
    };
    let raw = HoneypotRaw {
        channel_id: raw_id(section.get("channel_id")),
        message_id: raw_id(section.get("message_id")),
        enabled: match section.get("enabled") {
            Some(CommonJson::Bool(b)) => Some(*b),
            _ => None,
        },
    };
    get_honeypot_settings(&raw)
}

/// セクションへ差分を保存する（戻り値は保存後のセクション）。
pub fn save_section(
    data: &Data,
    guild_id: i64,
    section: &str,
    values: &[(String, Option<CommonJson>)],
) -> CommonJson {
    save_section_store(
        &data.guild_settings,
        data.monotonic_now(),
        guild_id,
        section,
        values,
    )
}

/// save_section の store 直接版（定期ドライバ用）。
pub fn save_section_store(
    store: &GuildSettingsStore,
    now: f64,
    guild_id: i64,
    section: &str,
    values: &[(String, Option<CommonJson>)],
) -> CommonJson {
    store.update_raw_section(guild_id, section, values, now)
}

fn set(key: &str, value: CommonJson) -> (String, Option<CommonJson>) {
    (key.to_string(), Some(value))
}

/// 画面を開く（新しい ephemeral メッセージとして送る）。
pub async fn open_screen(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    kind: ScreenKind,
    configure: impl FnOnce(&mut ScreenState),
) -> Result<(), Error> {
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
    let mut state = ScreenState::new(interaction.user.id.get(), guild_id, kind);
    configure(&mut state);
    // 設定画面は Python 版どおり Components V2（panel_v2）で出す。
    if let Some((embed, components, files)) = render_image_variant(ctx, data, &state).await {
        crate::shared::cv2::respond_message_with_files(
            &ctx.http,
            interaction,
            &crate::shared::cv2::panel_data(&embed, &components),
            true,
            files,
        )
        .await?;
    } else {
        let (embed, components) = render(ctx, data, &state);
        crate::shared::cv2::respond_message(
            &ctx.http,
            interaction,
            &crate::shared::cv2::panel_data(&embed, &components),
            true,
        )
        .await?;
    }
    if let Ok(message) = interaction.get_response(ctx).await {
        data.support_ops
            .ui
            .lock()
            .unwrap()
            .insert(message.id.get(), state);
    }
    Ok(())
}

/// 画面を開く（実行委譲起点版、バッチ BT）。応答は起点へ委ね、
/// 状態は新しいメッセージ ID で登録する。
pub async fn open_screen_source(
    ctx: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    kind: ScreenKind,
    configure: impl FnOnce(&mut ScreenState),
) -> Result<(), Error> {
    let guild_id = source.guild_id().map(|g| g.get()).unwrap_or(0);
    let mut state = ScreenState::new(source.user_id(), guild_id, kind);
    configure(&mut state);
    let (embed, components) = render(ctx, data, &state);
    if let Some(message) = source
        .respond_cv2(
            ctx,
            &crate::shared::cv2::panel_data(&embed, &components),
            true,
        )
        .await
    {
        data.support_ops
            .ui
            .lock()
            .unwrap()
            .insert(message.id.get(), state);
    }
    Ok(())
}

/// 画面の再描画（メッセージ編集）。
pub async fn rerender(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &ScreenState,
) -> Result<(), Error> {
    if let Some((embed, components, files)) = render_image_variant(ctx, data, state).await {
        crate::shared::cv2::respond_update_with_files(
            &ctx.http,
            interaction,
            &crate::shared::cv2::panel_edit_data(&embed, &components),
            files,
        )
        .await?;
        return Ok(());
    }
    let (embed, components) = render(ctx, data, state);
    crate::shared::cv2::respond_update(
        &ctx.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&embed, &components),
    )
    .await?;
    Ok(())
}

/// モーダル応答後の再描画（モーダルはメッセージを編集できないため
/// フォローアップで送り直し、状態は新しいメッセージへ移す）。
pub async fn rerender_after_modal(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
    state: ScreenState,
) -> Result<(), Error> {
    let (embed, components, files) = match render_image_variant(ctx, data, &state).await {
        Some(variant) => variant,
        None => {
            let (embed, components) = render(ctx, data, &state);
            (embed, components, Vec::new())
        }
    };
    let message = crate::shared::cv2::create_followup(
        &ctx.http,
        &interaction.token,
        &crate::shared::cv2::panel_data(&embed, &components),
        files,
    )
    .await?;
    data.support_ops
        .ui
        .lock()
        .unwrap()
        .insert(message.id.get(), state);
    Ok(())
}

/// ISO 日時文字列の先頭10文字（Python の started_at[:10] 相当）。
fn date_head(started_at: &str) -> String {
    started_at.chars().take(10).collect()
}

/// user_names.resolve_display_names 相当。キャッシュのメンバー →
/// キャッシュのユーザー → fetch_user（未解決分を最大25件）の順に
/// 表示名を引き、引けた分だけを返す（呼び出し側で fallback する）。
async fn resolve_display_names(
    ctx: &serenity::Context,
    guild_id: u64,
    ids: &[u64],
) -> std::collections::HashMap<u64, String> {
    let mut result = std::collections::HashMap::new();
    let mut pending = Vec::new();
    for &id in ids {
        let user_id = UserId::new(id);
        let member_name = ctx.cache.guild(GuildId::new(guild_id)).and_then(|guild| {
            guild
                .members
                .get(&user_id)
                .map(|member| member.display_name().to_string())
        });
        let name = match member_name {
            Some(name) => Some(name),
            None => ctx.cache.user(user_id).map(|user| {
                user.global_name
                    .clone()
                    .unwrap_or_else(|| user.name.clone())
            }),
        };
        match name {
            Some(name) => {
                result.insert(id, name);
            }
            None => pending.push(id),
        }
    }
    for id in pending.into_iter().take(25) {
        if let Ok(user) = UserId::new(id).to_user(ctx).await {
            result.insert(id, user.global_name.clone().unwrap_or(user.name));
        }
    }
    result
}

/// 人物分析の対象ユーザーの (表示名, ユーザー名) を引く
/// （person_analysis._resolve_center 相当）。
async fn resolve_center_names(
    ctx: &serenity::Context,
    guild_id: u64,
    center: u64,
) -> (String, String) {
    let user_id = UserId::new(center);
    let member_pair = ctx.cache.guild(GuildId::new(guild_id)).and_then(|guild| {
        guild
            .members
            .get(&user_id)
            .map(|member| (member.display_name().to_string(), member.user.name.clone()))
    });
    let cached = match member_pair {
        Some(pair) => Some(pair),
        None => ctx.cache.user(user_id).map(|user| {
            (
                user.global_name
                    .clone()
                    .unwrap_or_else(|| user.name.clone()),
                user.name.clone(),
            )
        }),
    };
    if let Some(pair) = cached {
        return pair;
    }
    if let Ok(user) = user_id.to_user(ctx).await {
        return (
            user.global_name
                .clone()
                .unwrap_or_else(|| user.name.clone()),
            user.name,
        );
    }
    (
        crate::shared::analytics_image::fallback_name(&center.to_string()),
        String::new(),
    )
}

/// 分析2画面の画像つき描画（Python 版の PIL 画像パネル相当）。
/// 対象外の画面・収集 OFF・フォントが無いときは None を返し、
/// 呼び出し側は従来のテキスト描画へフォールバックする。
async fn render_image_variant(
    ctx: &serenity::Context,
    data: &Data,
    state: &ScreenState,
) -> Option<(
    CreateEmbed,
    Vec<CreateActionRow>,
    Vec<serenity::CreateAttachment>,
)> {
    let font = crate::features::game::board::load_board_font()?;
    match state.kind {
        ScreenKind::PersonAnalysis => person_image_variant(ctx, data, state, &font).await,
        ScreenKind::ServerAnalytics => analytics_image_variant(ctx, data, state, &font).await,
        _ => None,
    }
}

/// 人物分析の画像カード版（person_analysis.cog の prepare + embed）。
async fn person_image_variant(
    ctx: &serenity::Context,
    data: &Data,
    state: &ScreenState,
    font: &crate::shared::image::TextFont,
) -> Option<(
    CreateEmbed,
    Vec<CreateActionRow>,
    Vec<serenity::CreateAttachment>,
)> {
    use crate::logic::support::person_analysis::{analyze, peak_hours};
    use crate::shared::analytics_image::{render_person_card_png, PartnerRow, PersonCard};
    let guild_id = state.guild_id as i64;
    if !person_enabled(data, guild_id) {
        return None;
    }
    let center = state
        .fields
        .get("center")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(state.owner_id);
    let (edges, hours, started_at) = person_snapshot(data, guild_id);
    let metrics = analyze(&edges, center);
    let hist = hours.get(&center).cloned().unwrap_or_default();
    let peaks: Vec<i64> = peak_hours(&hist, 3).into_iter().map(|h| h as i64).collect();
    let (center_name, username) = resolve_center_names(ctx, state.guild_id, center).await;
    let partner_ids: Vec<u64> = metrics.partners.iter().map(|(id, _, _)| *id).collect();
    let names = resolve_display_names(ctx, state.guild_id, &partner_ids).await;
    let mut avatar_ids = vec![center];
    avatar_ids.extend(partner_ids.iter().copied());
    let avatars = crate::features::general::exp::fetch_exp_avatars(ctx, &avatar_ids).await;
    let card = PersonCard {
        name: center_name,
        username,
        user_id: Some(center),
        cluster_label: metrics.cluster_label.clone(),
        cluster_size: metrics.cluster_size as i64,
        received: metrics.received,
        sent: metrics.sent,
        pagerank: metrics.pagerank,
        betweenness: metrics.betweenness,
        hours: hist.clone(),
        peaks,
        partners: metrics
            .partners
            .iter()
            .map(|(id, sent, received)| PartnerRow {
                name: names.get(id).cloned().unwrap_or_else(|| {
                    crate::shared::analytics_image::fallback_name(&id.to_string())
                }),
                user_id: Some(*id),
                sent: *sent,
                received: *received,
            })
            .collect(),
        avatars,
    };
    let png = render_person_card_png(font, &card);
    let mut lines = Vec::new();
    if !started_at.is_empty() {
        lines.push(format!("収集開始: {}", date_head(&started_at)));
    }
    let has_data = metrics.sent > 0 || metrics.received > 0 || hist.iter().any(|v| *v != 0);
    if !has_data {
        lines.push(
            "この人のデータはまだありません。収集 ON 以降の発言から記録されます。".to_string(),
        );
    }
    let (_, rows) = render_person(data, state);
    let mut embed = CreateEmbed::new().title("人物分析").color(COLOR);
    let description = with_notice(state.notice.as_deref(), lines.join("\n"));
    if !description.is_empty() {
        embed = embed.description(description);
    }
    let embed = embed.image("attachment://person_analysis.png");
    let file = serenity::CreateAttachment::bytes(png, "person_analysis.png");
    Some((embed, rows, vec![file]))
}

/// サーバー分析の画像版（server_analytics.cog の prepare + embed）。
async fn analytics_image_variant(
    ctx: &serenity::Context,
    data: &Data,
    state: &ScreenState,
    font: &crate::shared::image::TextFont,
) -> Option<(
    CreateEmbed,
    Vec<CreateActionRow>,
    Vec<serenity::CreateAttachment>,
)> {
    use crate::logic::support::server_analytics::{build_heatmap, build_overview, Date};
    use crate::shared::analytics_image::{
        render_heatmap_png, render_overview_png, HeatmapImage, OverviewImage,
    };
    let guild_id = state.guild_id as i64;
    let (enabled, explicit, ranking_optout) = analytics_setting(data, guild_id);
    if !enabled {
        return None;
    }
    let mode = state
        .fields
        .get("mode")
        .map(|v| v.as_str())
        .unwrap_or("overview");
    let snapshot = analytics_snapshot(data, guild_id);
    let started_at = analytics_started_at(data, guild_id);
    let (year, month, day) = {
        let key = super::ops_state::jst_today_key(super::ops_state::now_unix() as f64);
        let parts: Vec<i64> = key.split('-').filter_map(|p| p.parse().ok()).collect();
        (parts[0], parts[1], parts[2])
    };
    let today = Date {
        year: year as i32,
        month: month as u32,
        day: day as u32,
    };
    let overview = build_overview(&snapshot, today, 14, 5);
    // キャッシュ参照は await をまたぐと Send でなくなるため、先に
    // 所有値へ落としてから API へフォールバックする。
    let cached_guild = ctx
        .cache
        .guild(GuildId::new(state.guild_id))
        .map(|guild| (guild.name.clone(), guild.member_count as i64));
    let (server_name, member_count) = match cached_guild {
        Some((name, count)) => (name, Some(count)),
        None => match GuildId::new(state.guild_id)
            .to_partial_guild(&ctx.http)
            .await
        {
            Ok(guild) => (guild.name, None),
            Err(_) => (String::new(), None),
        },
    };
    let mut lines = vec![if explicit {
        "収集: ON".to_string()
    } else {
        "収集: ON（既定）".to_string()
    }];
    if !started_at.is_empty() {
        lines.push(format!("収集開始: {}", date_head(&started_at)));
    }
    if overview.recorded_days == 0 {
        lines.push("データはまだありません。収集開始以降の活動から記録されます。".to_string());
    }
    let (png, filename) = if mode == "heatmap" {
        let matrix = build_heatmap(&snapshot, today, 14);
        let image = HeatmapImage {
            server_name,
            started_at,
            period_start: format!("{}/{}", overview.start.month, overview.start.day),
            period_end: format!("{}/{}", overview.end.month, overview.end.day),
            matrix: matrix.iter().map(|row| row.to_vec()).collect(),
        };
        (
            render_heatmap_png(font, &image),
            "server_analytics_heatmap.png",
        )
    } else {
        let mut ids: Vec<u64> = Vec::new();
        for pairs in [
            &overview.top_users,
            &overview.top_reacted,
            &overview.top_mentioned,
        ] {
            for (uid, _) in pairs {
                if let Ok(id) = uid.parse::<u64>() {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        let names = resolve_display_names(ctx, state.guild_id, &ids).await;
        let to_map = |pairs: &[(String, i64)]| {
            pairs
                .iter()
                .filter_map(|(uid, _)| {
                    uid.parse::<u64>()
                        .ok()
                        .and_then(|id| names.get(&id).map(|name| (uid.clone(), name.clone())))
                })
                .collect::<std::collections::HashMap<String, String>>()
        };
        let image = OverviewImage {
            server_name,
            member_count,
            started_at,
            top_user_names: to_map(&overview.top_users),
            top_reacted_names: to_map(&overview.top_reacted),
            top_mentioned_names: to_map(&overview.top_mentioned),
            overview,
        };
        (
            render_overview_png(font, &image),
            "server_analytics_overview.png",
        )
    };
    lines.push(if ranking_optout {
        "サーバー対抗ランキング: **不参加**（サーバー名・アイコン・活動量は他サーバーに表示されません）".to_string()
    } else {
        "サーバー対抗ランキング: **参加中**（サーバー名・アイコン・活動量がランキングに表示されます）".to_string()
    });
    let (_, rows) = render_analytics(data, state);
    let embed = CreateEmbed::new()
        .title("サーバー分析")
        .color(COLOR)
        .description(with_notice(state.notice.as_deref(), lines.join("\n")))
        .image(format!("attachment://{filename}"));
    let file = serenity::CreateAttachment::bytes(png, filename);
    Some((embed, rows, vec![file]))
}

/// 画面の状態を取り出す（無ければ custom_id の種別から作り直す）。
pub fn state_for(
    data: &Data,
    message_id: u64,
    user_id: u64,
    guild_id: u64,
    kind: ScreenKind,
) -> ScreenState {
    let mut ui = data.support_ops.ui.lock().unwrap();
    ui.entry(message_id)
        .or_insert_with(|| ScreenState::new(user_id, guild_id, kind))
        .clone()
}

pub fn save_state(data: &Data, message_id: u64, state: ScreenState) {
    data.support_ops
        .ui
        .lock()
        .unwrap()
        .insert(message_id, state);
}

fn kind_prefix(kind: ScreenKind) -> &'static str {
    match kind {
        ScreenKind::Sticky => "sticky",
        ScreenKind::Honeypot => "honeypot",
        ScreenKind::VcAutoStart => "vcauto",
        ScreenKind::VoiceTrigger => "vtrigger",
        ScreenKind::RolePanel => "rolepanel",
        ScreenKind::RoleBulk => "rolebulk",
        ScreenKind::Auth => "auth",
        ScreenKind::AuthQuestions => "authq",
        ScreenKind::Ticket => "ticket",
        ScreenKind::TicketAdvanced => "ticketadv",
        ScreenKind::TicketAssignGuide => "ticketguide",
        ScreenKind::Muted => "muted",
        ScreenKind::GlobalChat => "globalchat",
        ScreenKind::BotFixer => "botfixer",
        ScreenKind::Quest => "quest",
        ScreenKind::QuestManual => "questmanual",
        ScreenKind::Sns => "sns",
        ScreenKind::PersonAnalysis => "person",
        ScreenKind::ServerAnalytics => "analytics",
        ScreenKind::Earthquake => "quake",
        ScreenKind::WorldboxLink => "wblink",
    }
}

fn kind_from_prefix(prefix: &str) -> Option<ScreenKind> {
    Some(match prefix {
        "sticky" => ScreenKind::Sticky,
        "honeypot" => ScreenKind::Honeypot,
        "vcauto" => ScreenKind::VcAutoStart,
        "vtrigger" => ScreenKind::VoiceTrigger,
        "rolepanel" => ScreenKind::RolePanel,
        "rolebulk" => ScreenKind::RoleBulk,
        "auth" => ScreenKind::Auth,
        "authq" => ScreenKind::AuthQuestions,
        "ticket" => ScreenKind::Ticket,
        "ticketadv" => ScreenKind::TicketAdvanced,
        "ticketguide" => ScreenKind::TicketAssignGuide,
        "muted" => ScreenKind::Muted,
        "globalchat" => ScreenKind::GlobalChat,
        "botfixer" => ScreenKind::BotFixer,
        "quest" => ScreenKind::Quest,
        "questmanual" => ScreenKind::QuestManual,
        "sns" => ScreenKind::Sns,
        "person" => ScreenKind::PersonAnalysis,
        "analytics" => ScreenKind::ServerAnalytics,
        "quake" => ScreenKind::Earthquake,
        "wblink" => ScreenKind::WorldboxLink,
        _ => return None,
    })
}

fn cid(kind: ScreenKind, action: &str) -> String {
    format!("support2:{}:{action}", kind_prefix(kind))
}

fn button(kind: ScreenKind, action: &str, label: &str, style: ButtonStyle) -> CreateButton {
    CreateButton::new(cid(kind, action))
        .label(label)
        .style(style)
}

fn embed(title: &str, description: String) -> CreateEmbed {
    CreateEmbed::new()
        .title(title)
        .description(description)
        .color(COLOR)
}

fn with_notice(notice: Option<&str>, body: String) -> String {
    match notice {
        Some(notice) => format!("{notice}\n\n{body}"),
        None => body,
    }
}

/// チャンネルセレクト（テキストチャンネル）を作る。
fn channel_select(custom_id: String, placeholder: &str, default: Option<i64>) -> CreateActionRow {
    let menu = CreateSelectMenu::new(
        custom_id,
        CreateSelectMenuKind::Channel {
            channel_types: Some(vec![ChannelType::Text]),
            default_channels: default.map(|id| vec![ChannelId::new(id as u64)]),
        },
    )
    .placeholder(placeholder)
    .min_values(0)
    .max_values(1);
    CreateActionRow::SelectMenu(menu)
}

/// セレクトのチャンネル値（Channel セレクトの選択 ID）。
fn selected_channels(interaction: &ComponentInteraction) -> Vec<u64> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::ChannelSelect { values } => {
            values.iter().map(|id| id.get()).collect()
        }
        _ => Vec::new(),
    }
}

fn selected_roles(interaction: &ComponentInteraction) -> Vec<u64> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::RoleSelect { values } => {
            values.iter().map(|id| id.get()).collect()
        }
        _ => Vec::new(),
    }
}

fn selected_users(interaction: &ComponentInteraction) -> Vec<u64> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::UserSelect { values } => {
            values.iter().map(|id| id.get()).collect()
        }
        _ => Vec::new(),
    }
}

fn selected_strings(interaction: &ComponentInteraction) -> Vec<String> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.clone(),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------------
// sticky（core/support/sticky.py）
// ---------------------------------------------------------------------

/// Sticky パネルを設置先へ送る（旧パネルは削除して差し替える）。
/// runtime の on_message からも呼ぶ。送信できたらメッセージ ID を返す。
pub async fn send_sticky_panel(ctx: &serenity::Context, data: &Data, guild_id: i64) -> Option<u64> {
    use crate::logic::support::sticky::{should_send, STICKY_SECTION};
    let settings = sticky_settings(data, guild_id);
    if !should_send(&settings) {
        return None;
    }
    let channel_id = ChannelId::new(settings.channel_id? as u64);
    if let Some(old_id) = settings.message_id {
        let _ = channel_id
            .delete_message(ctx, serenity::MessageId::new(old_id as u64))
            .await;
    }
    let message = channel_id
        .send_message(ctx, CreateMessage::new().content(settings.content.clone()))
        .await
        .ok()?;
    save_section(
        data,
        guild_id,
        STICKY_SECTION,
        &[set("message_id", CommonJson::Int(message.id.get() as i64))],
    );
    Some(message.id.get())
}

fn render_sticky(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::sticky::settings_description;
    let settings = sticky_settings(data, state.guild_id as i64);
    let description = settings_description(&settings, state.notice.as_deref());
    let rows = vec![
        channel_select(
            cid(ScreenKind::Sticky, "channel"),
            "設置先チャンネルを選択",
            settings.channel_id,
        ),
        CreateActionRow::Buttons(vec![
            button(
                ScreenKind::Sticky,
                "text",
                "文言を設定・更新",
                ButtonStyle::Primary,
            ),
            button(ScreenKind::Sticky, "on", "オン", ButtonStyle::Success),
            button(ScreenKind::Sticky, "off", "オフ", ButtonStyle::Secondary),
        ]),
    ];
    (
        CreateEmbed::new()
            .title("Stickyパネルの設定")
            .description(description)
            .color(crate::logic::support::sticky::SETTINGS_COLOR),
        rows,
    )
}

async fn sticky_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    use crate::logic::support::sticky::{can_enable, STICKY_SECTION};
    let guild_id = state.guild_id as i64;
    match action {
        "channel" => {
            let values = selected_channels(interaction);
            let value = values.first().map(|id| CommonJson::Int(*id as i64));
            save_section(
                data,
                guild_id,
                STICKY_SECTION,
                &[("channel_id".to_string(), value)],
            );
            state.notice = Some("設置先を更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "text" => {
            let settings = sticky_settings(data, guild_id);
            let modal =
                CreateModal::new("support2m:sticky:text", "Stickyパネルの文言").components(vec![
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Paragraph, "文言", "content")
                            .required(true)
                            .max_length(2000)
                            .value(settings.content.clone()),
                    ),
                ]);
            interaction
                .create_response(ctx, CreateInteractionResponse::Modal(modal))
                .await?;
            Ok(())
        }
        "on" | "off" => {
            let enabled = action == "on";
            let settings = sticky_settings(data, guild_id);
            if enabled && !can_enable(&settings) {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先に設置先と文言を設定してください。",
                )
                .await;
            }
            save_section(
                data,
                guild_id,
                STICKY_SECTION,
                &[set("enabled", CommonJson::Bool(enabled))],
            );
            state.notice = Some(
                if enabled {
                    "Stickyパネルをオンにしました。"
                } else {
                    "Stickyパネルをオフにしました。"
                }
                .to_string(),
            );
            rerender(ctx, data, interaction, state).await?;
            if enabled {
                send_sticky_panel(ctx, data, guild_id).await;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// honeypot（core/support/honeypot.py）
// ---------------------------------------------------------------------

/// ハニーポットの警告パネルを設置先へ送る（旧パネルは削除して差し替える）。
pub async fn send_honeypot_panel(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: i64,
) -> Option<u64> {
    use crate::logic::support::honeypot::{should_send_panel, HONEYPOT_SECTION, PANEL_TEXT};
    let settings = honeypot_settings(data, guild_id);
    if !should_send_panel(&settings) {
        return None;
    }
    let channel_id = ChannelId::new(settings.channel_id? as u64);
    if let Some(old_id) = settings.message_id {
        let _ = channel_id
            .delete_message(ctx, serenity::MessageId::new(old_id as u64))
            .await;
    }
    let message = channel_id
        .send_message(ctx, CreateMessage::new().content(PANEL_TEXT))
        .await
        .ok()?;
    save_section(
        data,
        guild_id,
        HONEYPOT_SECTION,
        &[set("message_id", CommonJson::Int(message.id.get() as i64))],
    );
    Some(message.id.get())
}

fn render_honeypot(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    let settings = honeypot_settings(data, state.guild_id as i64);
    let channel_label = match settings.channel_id {
        Some(id) => format!("<#{id}>"),
        None => "未設定".to_string(),
    };
    let description = with_notice(
        state.notice.as_deref(),
        format!(
            "状態: **{}**\n設置先: {}\n\n設置先のチャンネルに投稿した人は、投稿が削除されソフトバン（7日分のメッセージ削除後に解除）されます。管理系権限を持つメンバーは対象外です。",
            if settings.enabled { "オン" } else { "オフ" },
            channel_label
        ),
    );
    let rows = vec![
        channel_select(
            cid(ScreenKind::Honeypot, "channel"),
            "設置先チャンネルを選択",
            settings.channel_id,
        ),
        CreateActionRow::Buttons(vec![
            button(ScreenKind::Honeypot, "on", "オン", ButtonStyle::Success),
            button(ScreenKind::Honeypot, "off", "オフ", ButtonStyle::Secondary),
            button(
                ScreenKind::Honeypot,
                "send",
                "警告パネルを送信",
                ButtonStyle::Primary,
            ),
        ]),
    ];
    (embed("ハニーポットの設定", description), rows)
}

async fn honeypot_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    use crate::logic::support::honeypot::HONEYPOT_SECTION;
    let guild_id = state.guild_id as i64;
    match action {
        "channel" => {
            let values = selected_channels(interaction);
            let value = values.first().map(|id| CommonJson::Int(*id as i64));
            save_section(
                data,
                guild_id,
                HONEYPOT_SECTION,
                &[("channel_id".to_string(), value)],
            );
            state.notice = Some("設置先を更新しました。".to_string());
            rerender(ctx, data, interaction, state).await?;
            send_honeypot_panel(ctx, data, guild_id).await;
            Ok(())
        }
        "on" | "off" => {
            let enabled = action == "on";
            let settings = honeypot_settings(data, guild_id);
            if enabled && settings.channel_id.is_none() {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先に設置先チャンネルを設定してください。",
                )
                .await;
            }
            save_section(
                data,
                guild_id,
                HONEYPOT_SECTION,
                &[set("enabled", CommonJson::Bool(enabled))],
            );
            state.notice = Some(
                if enabled {
                    "ハニーポットをオンにしました。"
                } else {
                    "ハニーポットをオフにしました。"
                }
                .to_string(),
            );
            rerender(ctx, data, interaction, state).await?;
            if enabled {
                send_honeypot_panel(ctx, data, guild_id).await;
            }
            Ok(())
        }
        "send" => {
            super::defer_component(ctx, interaction, true).await?;
            if send_honeypot_panel(ctx, data, guild_id).await.is_some() {
                super::followup_component(ctx, interaction, "警告パネルを送信しました。", true)
                    .await
            } else {
                super::followup_component(
                    ctx,
                    interaction,
                    "設置先が未設定か、ハニーポットがオフです。",
                    true,
                )
                .await
            }
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// vc_auto_start（core/support/vc_auto_start.py）
// ---------------------------------------------------------------------

pub fn vc_auto_start_settings(
    data: &Data,
    guild_id: i64,
) -> crate::logic::support::vc_auto_start::AutoStartSettings {
    use crate::logic::support::vc_auto_start::{
        get_vc_auto_start_settings, AutoStartRaw, RawScalar, VC_AUTO_START_SECTION,
    };
    let section = data
        .guild_settings
        .get_raw_section(guild_id, VC_AUTO_START_SECTION);
    let raw_scalar = |value: Option<&CommonJson>| match value {
        Some(CommonJson::Bool(b)) => RawScalar::Bool(*b),
        Some(CommonJson::Str(s)) => RawScalar::Text(s.clone()),
        Some(_) => RawScalar::Other,
        None => RawScalar::Missing,
    };
    let raw = AutoStartRaw {
        tts: raw_scalar(section.get("tts")),
        transcribe: raw_scalar(section.get("transcribe")),
        music_panel: raw_scalar(section.get("music_panel")),
        global: raw_scalar(section.get("global")),
        global_room: raw_scalar(section.get("global_room")),
        global_password: raw_scalar(section.get("global_password")),
    };
    get_vc_auto_start_settings(&raw)
}

fn render_vc_auto_start(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::vc_auto_start::{
        panel_head, status_text, toggle_label, AUTO_START_FEATURES,
    };
    let settings = vc_auto_start_settings(data, state.guild_id as i64);
    let description = format!(
        "{}\n\n{}",
        panel_head(state.notice.as_deref()),
        status_text(&settings)
    );
    let mut rows = Vec::new();
    let mut first_row = Vec::new();
    let mut second_row = Vec::new();
    for (index, (key, label, _)) in AUTO_START_FEATURES.iter().enumerate() {
        let enabled = settings.get(key);
        let btn = CreateButton::new(cid(ScreenKind::VcAutoStart, &format!("toggle:{key}")))
            .label(toggle_label(label, enabled))
            .style(if enabled {
                ButtonStyle::Success
            } else {
                ButtonStyle::Secondary
            });
        if index < 2 {
            first_row.push(btn);
        } else {
            second_row.push(btn);
        }
    }
    second_row.push(button(
        ScreenKind::VcAutoStart,
        "room",
        "GVCルーム設定",
        ButtonStyle::Primary,
    ));
    rows.push(CreateActionRow::Buttons(first_row));
    rows.push(CreateActionRow::Buttons(second_row));
    (embed("VC参加時の自動開始", description), rows)
}

async fn vc_auto_start_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    use crate::logic::support::vc_auto_start::{
        feature_label, toggle_notice, VC_AUTO_START_SECTION,
    };
    let guild_id = state.guild_id as i64;
    if action == "room" {
        let settings = vc_auto_start_settings(data, guild_id);
        let modal = CreateModal::new("support2m:vcauto:room", "GVCルーム設定").components(vec![
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Short, "ルーム名", "room")
                    .required(false)
                    .value(settings.global_room.clone().unwrap_or_default()),
            ),
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Short, "パスワード", "password")
                    .required(false)
                    .value(settings.global_password.clone().unwrap_or_default()),
            ),
        ]);
        interaction
            .create_response(ctx, CreateInteractionResponse::Modal(modal))
            .await?;
        return Ok(());
    }
    if let Some(key) = action.strip_prefix("toggle:") {
        let settings = vc_auto_start_settings(data, guild_id);
        let enabled = !settings.get(key);
        save_section(
            data,
            guild_id,
            VC_AUTO_START_SECTION,
            &[set(key, CommonJson::Bool(enabled))],
        );
        let label = feature_label(key).unwrap_or(key);
        state.notice = Some(toggle_notice(
            &crate::logic::support::vc_auto_start::toggle_label(label, enabled),
            enabled,
        ));
        return rerender(ctx, data, interaction, state).await;
    }
    Ok(())
}

// ---------------------------------------------------------------------
// voice_trigger（core/support/voice_trigger.py）
// ---------------------------------------------------------------------

/// 音声トリガーのサーバー設定（permission のみ。未設定は "admin"）。
pub fn voice_trigger_permission(data: &Data, guild_id: i64) -> String {
    let section = data
        .guild_settings
        .get_raw_section(guild_id, "voice_trigger");
    match section.get("permission") {
        Some(CommonJson::Str(s)) if s == "admin" || s == "everyone" => s.clone(),
        _ => "admin".to_string(),
    }
}

fn render_voice_trigger(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::voice_trigger::{panel_head, permission_options, registered_text};
    let permission = voice_trigger_permission(data, state.guild_id as i64);
    // トリガー本体の保存・実行は VC 側（/voice trigger）が未配線のため、
    // 登録一覧は常に空（Python 版で VoiceTriggerCog 未読込の場合と同等）。
    let triggers: Vec<String> = Vec::new();
    let description = format!(
        "{}\n\n{}\n\n操作権限: {}",
        panel_head(state.notice.as_deref()),
        registered_text(&triggers),
        if permission == "everyone" {
            "全員"
        } else {
            "管理者のみ"
        }
    );
    let options: Vec<CreateSelectMenuOption> = permission_options(&permission)
        .iter()
        .map(|(label, value, selected)| {
            let mut option = CreateSelectMenuOption::new(*label, *value);
            if *selected {
                option = option.default_selection(true);
            }
            option
        })
        .collect();
    let rows = vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            cid(ScreenKind::VoiceTrigger, "permission"),
            CreateSelectMenuKind::String { options },
        )
        .placeholder("操作権限を選択"),
    )];
    (
        CreateEmbed::new()
            .title("音声トリガーのサーバー設定")
            .description(description)
            .color(crate::logic::support::voice_trigger::ACCENT_COLOUR),
        rows,
    )
}

async fn voice_trigger_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    if action == "permission" {
        let values = selected_strings(interaction);
        if let Some(value) = values.first() {
            save_section(
                data,
                state.guild_id as i64,
                "voice_trigger",
                &[set("permission", CommonJson::Str(value.clone()))],
            );
            state.notice = Some("操作権限を更新しました。".to_string());
        }
        return rerender(ctx, data, interaction, state).await;
    }
    Ok(())
}

// ---------------------------------------------------------------------
// roles（core/support/roles.py）
// ---------------------------------------------------------------------

pub fn role_panel_settings(
    data: &Data,
    guild_id: i64,
) -> crate::logic::support::roles::RolePanelSettings {
    use crate::logic::support::roles::{get_role_panel_settings, ROLE_PANEL_SECTION};
    let section = data
        .guild_settings
        .get_raw_section(guild_id, ROLE_PANEL_SECTION);
    let converted = super::ops_state::to_roles(&section);
    get_role_panel_settings(Some(&converted))
}

fn role_info_of(
    guild: &serenity::Guild,
    role_id: i64,
) -> Option<crate::logic::support::roles::RoleInfo> {
    guild.roles.get(&RoleId::new(role_id as u64)).map(|role| {
        crate::logic::support::roles::RoleInfo {
            id: role.id.get() as i64,
            position: role.position as i64,
            is_default: role.id.get() == guild.id.get(),
            managed: role.managed,
        }
    })
}

fn me_info_of(
    ctx: &serenity::Context,
    guild: &serenity::Guild,
) -> Option<crate::logic::support::roles::MeInfo> {
    let me_id = ctx.cache.current_user().id;
    let member = guild.members.get(&me_id)?;
    let mut has_manage_roles = false;
    let mut top: Option<(i64, i64)> = None;
    for role_id in &member.roles {
        if let Some(role) = guild.roles.get(role_id) {
            if role
                .permissions
                .contains(serenity::Permissions::MANAGE_ROLES)
                || role
                    .permissions
                    .contains(serenity::Permissions::ADMINISTRATOR)
            {
                has_manage_roles = true;
            }
            let key = (role.position as i64, role.id.get() as i64);
            if top.map(|current| key > current).unwrap_or(true) {
                top = Some(key);
            }
        }
    }
    // @everyone ロールも候補（position 0）。
    if let Some(everyone) = guild.roles.get(&RoleId::new(guild.id.get())) {
        if everyone
            .permissions
            .contains(serenity::Permissions::MANAGE_ROLES)
            || everyone
                .permissions
                .contains(serenity::Permissions::ADMINISTRATOR)
        {
            has_manage_roles = true;
        }
    }
    let (top_position, top_id) = top.unwrap_or((0, guild.id.get() as i64));
    Some(crate::logic::support::roles::MeInfo {
        has_manage_roles,
        top_role_id: top_id,
        top_role_position: top_position,
    })
}

fn role_select_row(custom_id: String, placeholder: &str) -> CreateActionRow {
    CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            custom_id,
            CreateSelectMenuKind::Role {
                default_roles: None,
            },
        )
        .placeholder(placeholder)
        .min_values(1)
        .max_values(1),
    )
}

fn render_role_panel(
    ctx: &serenity::Context,
    data: &Data,
    state: &ScreenState,
) -> (CreateEmbed, Vec<CreateActionRow>) {
    let settings = role_panel_settings(data, state.guild_id as i64);
    let guild = ctx
        .cache
        .guild(GuildId::new(state.guild_id))
        .map(|g| g.clone());
    let mut lines = Vec::new();
    if let Some(notice) = &state.notice {
        lines.push(notice.clone());
        lines.push(String::new());
    }
    let mut role_labels = Vec::new();
    if let Some(guild) = &guild {
        for role_id in &settings.roles {
            if let Some(role) = guild.roles.get(&RoleId::new(*role_id as u64)) {
                role_labels.push(format!("<@&{}>", role.id.get()));
            }
        }
    }
    let panel_label = match settings.panel_channel_id {
        Some(id) => format!("<#{id}>"),
        None => "未選択".to_string(),
    };
    lines.push(format!(
        "状態: **{}**",
        if settings.enabled { "オン" } else { "オフ" }
    ));
    lines.push(format!("パネル送信先: {panel_label}"));
    lines.push(format!(
        "登録ロール数: **{} / {}**",
        settings.roles.len(),
        crate::logic::support::roles::ROLE_PANEL_MAX_ROLES
    ));
    if role_labels.is_empty() {
        lines.push("登録ロール: 未設定".to_string());
    } else {
        lines.push(format!("登録ロール: {}", role_labels.join(", ")));
    }
    let mut rows = vec![role_select_row(
        cid(ScreenKind::RolePanel, "add_role"),
        "パネルに追加するロールを選択",
    )];
    if !settings.roles.is_empty() {
        let options: Vec<CreateSelectMenuOption> = settings
            .roles
            .iter()
            .map(|role_id| {
                let name = guild
                    .as_ref()
                    .and_then(|g| g.roles.get(&RoleId::new(*role_id as u64)))
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| role_id.to_string());
                let mut option = CreateSelectMenuOption::new(name, role_id.to_string());
                if state.fields.get("selected_role").map(|v| v.as_str())
                    == Some(&role_id.to_string())
                {
                    option = option.default_selection(true);
                }
                option
            })
            .collect();
        rows.push(CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::RolePanel, "current"),
                CreateSelectMenuKind::String { options },
            )
            .placeholder("登録済みロールを選択（削除用）"),
        ));
    }
    rows.push(channel_select(
        cid(ScreenKind::RolePanel, "channel"),
        "パネル送信先チャンネルを選択",
        settings.panel_channel_id,
    ));
    rows.push(CreateActionRow::Buttons(vec![
        button(
            ScreenKind::RolePanel,
            "remove_role",
            "選択ロールを削除",
            ButtonStyle::Danger,
        ),
        button(
            ScreenKind::RolePanel,
            "send",
            "パネル送信",
            ButtonStyle::Success,
        ),
        button(
            ScreenKind::RolePanel,
            "toggle",
            if settings.enabled {
                "ロールパネルを無効にする"
            } else {
                "ロールパネルを有効にする"
            },
            if settings.enabled {
                ButtonStyle::Danger
            } else {
                ButtonStyle::Success
            },
        ),
    ]));
    (
        CreateEmbed::new()
            .title("ロールパネル作成")
            .description(lines.join("\n"))
            .color(0x9B59B6),
        rows,
    )
}

/// ロールパネルの公開メッセージ（Embed＋ロールセレクト）を組み立てる。
pub fn role_panel_message(
    guild: &serenity::Guild,
    role_ids: &[i64],
) -> (CreateEmbed, Vec<CreateActionRow>) {
    let mut options = Vec::new();
    let mut mentions = Vec::new();
    for role_id in role_ids.iter().take(25) {
        if let Some(role) = guild.roles.get(&RoleId::new(*role_id as u64)) {
            if role.id.get() == guild.id.get() || role.managed {
                continue;
            }
            mentions.push(format!("• <@&{}>", role.id.get()));
            options.push(CreateSelectMenuOption::new(
                crate::logic::support::server_assist::truncate_chars(&role.name, 100),
                role.id.to_string(),
            ));
        }
    }
    if options.is_empty() {
        options.push(CreateSelectMenuOption::new(
            "ロールが設定されていません",
            "invalid",
        ));
    }
    let role_list = if mentions.is_empty() {
        "（付与・解除できるロールはありません）".to_string()
    } else {
        mentions.join("\n")
    };
    let embed = CreateEmbed::new()
        .title("ロールパネル")
        .description(format!(
            "**このパネルで付与・解除できるロール:**\n{role_list}\n\nまだ持っていないロールは付与され、すでに持っているロールは解除されます。"
        ))
        .color(0x9B59B6);
    let rows = vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "role_panel:assign",
            CreateSelectMenuKind::String { options },
        )
        .placeholder("ロールを選択"),
    )];
    (embed, rows)
}

async fn role_panel_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    use crate::logic::support::roles::{ROLE_PANEL_MAX_ROLES, ROLE_PANEL_SECTION};
    let guild_id = state.guild_id as i64;
    match action {
        "add_role" => {
            let values = selected_roles(interaction);
            let Some(role_id) = values.first().map(|id| *id as i64) else {
                return Ok(());
            };
            let (role, me, role_name) = {
                let guild = ctx.cache.guild(GuildId::new(state.guild_id));
                match &guild {
                    Some(guild) => {
                        let name = guild
                            .roles
                            .get(&RoleId::new(role_id as u64))
                            .map(|r| r.name.clone())
                            .unwrap_or_else(|| role_id.to_string());
                        (role_info_of(guild, role_id), me_info_of(ctx, guild), name)
                    }
                    None => (None, None, role_id.to_string()),
                }
            };
            if let Some(error) = crate::logic::support::roles::assignable_role_error(
                role.as_ref(),
                me.as_ref(),
                "付与",
            ) {
                return super::respond_ephemeral(ctx, interaction, &error).await;
            }
            let settings = role_panel_settings(data, guild_id);
            if settings.roles.contains(&role_id) {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "そのロールはすでに追加されています。",
                )
                .await;
            }
            if settings.roles.len() >= ROLE_PANEL_MAX_ROLES {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    &format!("ロールは最大{ROLE_PANEL_MAX_ROLES}個までです。"),
                )
                .await;
            }
            let mut roles = settings.roles.clone();
            roles.push(role_id);
            save_section(
                data,
                guild_id,
                ROLE_PANEL_SECTION,
                &[set(
                    "roles",
                    CommonJson::Arr(roles.iter().map(|id| CommonJson::Int(*id)).collect()),
                )],
            );
            state.notice = Some(format!("{role_name} を追加しました。"));
            rerender(ctx, data, interaction, state).await
        }
        "current" => {
            let values = selected_strings(interaction);
            if let Some(value) = values.first() {
                state
                    .fields
                    .insert("selected_role".to_string(), value.clone());
            }
            rerender(ctx, data, interaction, state).await
        }
        "remove_role" => {
            let Some(selected) = state
                .fields
                .get("selected_role")
                .and_then(|v| v.parse::<i64>().ok())
            else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "削除するロールを選択してください。",
                )
                .await;
            };
            let settings = role_panel_settings(data, guild_id);
            let roles: Vec<i64> = settings
                .roles
                .iter()
                .copied()
                .filter(|id| *id != selected)
                .collect();
            save_section(
                data,
                guild_id,
                ROLE_PANEL_SECTION,
                &[set(
                    "roles",
                    CommonJson::Arr(roles.iter().map(|id| CommonJson::Int(*id)).collect()),
                )],
            );
            state.fields.remove("selected_role");
            state.notice = Some("ロールを削除しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "channel" => {
            let values = selected_channels(interaction);
            let value = values.first().map(|id| CommonJson::Int(*id as i64));
            save_section(
                data,
                guild_id,
                ROLE_PANEL_SECTION,
                &[("panel_channel_id".to_string(), value)],
            );
            state.notice = Some("パネル送信先を更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "toggle" => {
            let settings = role_panel_settings(data, guild_id);
            let enabled = !settings.enabled;
            save_section(
                data,
                guild_id,
                ROLE_PANEL_SECTION,
                &[set("enabled", CommonJson::Bool(enabled))],
            );
            state.notice = Some(
                if enabled {
                    "ロールパネルを有効にしました。"
                } else {
                    "ロールパネルを無効にしました。"
                }
                .to_string(),
            );
            rerender(ctx, data, interaction, state).await
        }
        "send" => {
            let settings = role_panel_settings(data, guild_id);
            let Some(channel_id) = settings.panel_channel_id else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先にロールパネルを送信するチャンネルを選択してください。",
                )
                .await;
            };
            let valid: Vec<i64> = {
                let guild = ctx.cache.guild(GuildId::new(state.guild_id));
                match &guild {
                    Some(guild) => settings
                        .roles
                        .iter()
                        .copied()
                        .filter(|id| guild.roles.contains_key(&RoleId::new(*id as u64)))
                        .collect(),
                    None => Vec::new(),
                }
            };
            if valid.is_empty() {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "ロールが1つも追加されていません。",
                )
                .await;
            }
            super::defer_component(ctx, interaction, true).await?;
            let Some((embed, rows)) = ({
                let guild = ctx.cache.guild(GuildId::new(state.guild_id));
                guild
                    .as_ref()
                    .map(|guild| role_panel_message(guild, &valid))
            }) else {
                return Ok(());
            };
            match ChannelId::new(channel_id as u64)
                .send_message(ctx, CreateMessage::new().embed(embed).components(rows))
                .await
            {
                Ok(_) => {
                    super::followup_component(
                        ctx,
                        interaction,
                        &format!("<#{channel_id}> にロールパネルを送信しました。"),
                        true,
                    )
                    .await
                }
                Err(_) => {
                    super::followup_component(
                        ctx,
                        interaction,
                        "ロールパネルを送信できませんでした。Botの権限を確認してください。",
                        true,
                    )
                    .await
                }
            }
        }
        _ => Ok(()),
    }
}

/// 公開ロールパネルの選択（custom_id `role_panel:assign`）。
/// 元: entry.py の on_interaction → SupportCog.handle_role_panel_assign。
pub async fn handle_role_panel_assign(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    use crate::logic::support::roles::{assign_decision, AssignDecision};
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let values = selected_strings(interaction);
    let Some(role_id) = values.first().and_then(|v| v.parse::<i64>().ok()) else {
        return Ok(());
    };
    let settings = role_panel_settings(data, guild_id.get() as i64);
    let (role, me, has_role) = {
        let guild = ctx.cache.guild(guild_id);
        match &guild {
            Some(guild) => {
                let member = guild.members.get(&interaction.user.id);
                let has_role = member
                    .map(|m| m.roles.contains(&RoleId::new(role_id as u64)))
                    .unwrap_or(false);
                (
                    role_info_of(guild, role_id),
                    me_info_of(ctx, guild),
                    has_role,
                )
            }
            None => (None, None, false),
        }
    };
    match assign_decision(&settings, role_id, role.as_ref(), me.as_ref(), has_role) {
        AssignDecision::Add => {
            super::defer_component(ctx, interaction, true).await?;
            match guild_id.member(ctx, interaction.user.id).await {
                Ok(member) => {
                    if member
                        .add_role(ctx, RoleId::new(role_id as u64))
                        .await
                        .is_ok()
                    {
                        super::followup_component(
                            ctx,
                            interaction,
                            &format!("<@&{role_id}> を付与しました。"),
                            true,
                        )
                        .await
                    } else {
                        super::followup_component(
                            ctx,
                            interaction,
                            "ロールを付けられませんでした。Botの権限を確認してください。",
                            true,
                        )
                        .await
                    }
                }
                Err(_) => Ok(()),
            }
        }
        AssignDecision::Remove => {
            super::defer_component(ctx, interaction, true).await?;
            match guild_id.member(ctx, interaction.user.id).await {
                Ok(member) => {
                    if member
                        .remove_role(ctx, RoleId::new(role_id as u64))
                        .await
                        .is_ok()
                    {
                        super::followup_component(
                            ctx,
                            interaction,
                            &format!("<@&{role_id}> を解除しました。"),
                            true,
                        )
                        .await
                    } else {
                        super::followup_component(
                            ctx,
                            interaction,
                            "ロールを解除できませんでした。Botの権限を確認してください。",
                            true,
                        )
                        .await
                    }
                }
                Err(_) => Ok(()),
            }
        }
        AssignDecision::Disabled(message)
        | AssignDecision::NotSelectable(message)
        | AssignDecision::RoleNotFound(message)
        | AssignDecision::Blocked(message) => {
            super::respond_ephemeral(ctx, interaction, &message).await
        }
    }
}

// ---------------------------------------------------------------------
// roles 一括（core/support/roles.py の RoleBulkView）
// ---------------------------------------------------------------------

fn render_role_bulk(
    ctx: &serenity::Context,
    data: &Data,
    state: &ScreenState,
) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::roles::{bulk_confirm_description, target_label};
    let _ = data;
    if let Some(confirm) = state.fields.get("confirm") {
        let role_id = state.fields.get("role_id").cloned().unwrap_or_default();
        let target = state
            .fields
            .get("target")
            .map(|v| v.as_str())
            .unwrap_or("humans");
        let adding = confirm == "add";
        let description = bulk_confirm_description(&format!("<@&{role_id}>"), adding, target);
        let rows = vec![CreateActionRow::Buttons(vec![
            button(ScreenKind::RoleBulk, "execute", "実行", ButtonStyle::Danger),
            button(
                ScreenKind::RoleBulk,
                "cancel",
                "キャンセル",
                ButtonStyle::Secondary,
            ),
        ])];
        return (
            CreateEmbed::new()
                .title(format!(
                    "ロール一括{}の確認",
                    if adding { "付与" } else { "剥奪" }
                ))
                .description(description)
                .color(0xE74C3C),
            rows,
        );
    }
    let target = state
        .fields
        .get("target")
        .map(|v| v.as_str())
        .unwrap_or("humans");
    let role_label = match state.fields.get("role_id") {
        Some(id) => format!("<@&{id}>"),
        None => "未選択".to_string(),
    };
    let description = with_notice(
        state.notice.as_deref(),
        format!(
            "対象ロール: {role_label}\n対象アカウント: **{}**\n\nロールと対象を選んでから「付与する」「剥奪する」を押してください。\n※ メンバー一覧は Bot のキャッシュ範囲で処理します。",
            target_label(target).unwrap_or("人間のみ")
        ),
    );
    let target_options: Vec<CreateSelectMenuOption> = ["humans", "all", "bots"]
        .iter()
        .map(|mode| {
            let mut option = CreateSelectMenuOption::new(target_label(mode).unwrap_or(""), *mode);
            if *mode == target {
                option = option.default_selection(true);
            }
            option
        })
        .collect();
    let rows = vec![
        role_select_row(cid(ScreenKind::RoleBulk, "role"), "対象ロールを選択"),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::RoleBulk, "target"),
                CreateSelectMenuKind::String {
                    options: target_options,
                },
            )
            .placeholder("対象アカウントを選択"),
        ),
        CreateActionRow::Buttons(vec![
            button(
                ScreenKind::RoleBulk,
                "add",
                "付与する",
                ButtonStyle::Success,
            ),
            button(
                ScreenKind::RoleBulk,
                "remove",
                "剥奪する",
                ButtonStyle::Danger,
            ),
        ]),
    ];
    let _ = ctx;
    (embed("ロール一括付与・剥奪", description), rows)
}

async fn role_bulk_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    use crate::logic::support::roles::{bulk_result_description, normalize_target_mode};
    match action {
        "role" => {
            let values = selected_roles(interaction);
            if let Some(id) = values.first() {
                state.fields.insert("role_id".to_string(), id.to_string());
            }
            rerender(ctx, data, interaction, state).await
        }
        "target" => {
            let values = selected_strings(interaction);
            if let Some(value) = values.first() {
                state.fields.insert("target".to_string(), value.clone());
            }
            rerender(ctx, data, interaction, state).await
        }
        "add" | "remove" => {
            if !state.fields.contains_key("role_id") {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先に対象ロールを選択してください。",
                )
                .await;
            }
            state.fields.insert(
                "confirm".to_string(),
                if action == "add" { "add" } else { "remove" }.to_string(),
            );
            rerender(ctx, data, interaction, state).await
        }
        "cancel" => {
            state.fields.remove("confirm");
            rerender(ctx, data, interaction, state).await
        }
        "execute" => {
            let Some(role_id) = state
                .fields
                .get("role_id")
                .and_then(|v| v.parse::<i64>().ok())
            else {
                return Ok(());
            };
            let adding = state.fields.get("confirm").map(|v| v.as_str()) == Some("add");
            let target = state
                .fields
                .get("target")
                .map(|v| normalize_target_mode(v))
                .unwrap_or("humans");
            super::defer_component(ctx, interaction, true).await?;
            let guild_id = GuildId::new(state.guild_id);
            let members: Vec<(UserId, bool, bool)> = match ctx.cache.guild(guild_id) {
                Some(guild) => guild
                    .members
                    .values()
                    .map(|m| {
                        (
                            m.user.id,
                            m.user.bot,
                            m.roles.contains(&RoleId::new(role_id as u64)),
                        )
                    })
                    .collect(),
                None => Vec::new(),
            };
            let (mut affected, mut skipped, mut failed) = (0i64, 0i64, 0i64);
            for (user_id, is_bot, has_role) in members {
                if (target == "humans" && is_bot) || (target == "bots" && !is_bot) {
                    skipped += 1;
                    continue;
                }
                if (adding && has_role) || (!adding && !has_role) {
                    skipped += 1;
                    continue;
                }
                let result = match guild_id.member(ctx, user_id).await {
                    Ok(member) => {
                        if adding {
                            member.add_role(ctx, RoleId::new(role_id as u64)).await
                        } else {
                            member.remove_role(ctx, RoleId::new(role_id as u64)).await
                        }
                    }
                    Err(error) => Err(error),
                };
                if result.is_ok() {
                    affected += 1;
                } else {
                    failed += 1;
                }
            }
            state.fields.remove("confirm");
            let description = bulk_result_description(
                &format!("<@&{role_id}>"),
                adding,
                target,
                affected,
                skipped,
                failed,
            );
            super::followup_component(ctx, interaction, &description, true).await
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// auth_panel（core/support/auth_panel.py）
// ---------------------------------------------------------------------

pub fn auth_settings(
    data: &Data,
    guild_id: i64,
) -> crate::logic::support::auth_panel::AuthSettings {
    use crate::logic::support::auth_panel::{get_auth_settings, AUTH_SECTION};
    let section = data.guild_settings.get_raw_section(guild_id, AUTH_SECTION);
    let converted = super::ops_state::to_auth(&section);
    get_auth_settings(Some(&converted))
}

fn auth_question_json(
    question: &crate::logic::support::auth_panel::AuthQuestion,
) -> crate::logic::support::auth_panel::Json {
    use crate::logic::support::auth_panel::Json as AuthJson;
    AuthJson::Obj(vec![
        ("label".to_string(), AuthJson::Str(question.label.clone())),
        (
            "placeholder".to_string(),
            AuthJson::Str(question.placeholder.clone()),
        ),
        ("max_length".to_string(), AuthJson::Int(question.max_length)),
        ("style".to_string(), AuthJson::Str(question.style.clone())),
        ("required".to_string(), AuthJson::Bool(question.required)),
    ])
}

fn save_auth_questions(
    data: &Data,
    guild_id: i64,
    questions: &[crate::logic::support::auth_panel::AuthQuestion],
) {
    use crate::logic::support::auth_panel::AUTH_SECTION;
    let converted = crate::logic::support::auth_panel::Json::Arr(
        questions.iter().map(auth_question_json).collect(),
    );
    save_section(
        data,
        guild_id,
        AUTH_SECTION,
        &[set("questions", super::ops_state::from_auth(&converted))],
    );
}

/// 認証パネルの公開メッセージ（タイトル＋開始ボタン）。
pub fn auth_panel_message() -> (CreateEmbed, Vec<CreateActionRow>) {
    let embed = CreateEmbed::new()
        .title("認証パネル")
        .description("下のボタンから認証を開始してください。")
        .color(0x2ECC71);
    let rows = vec![CreateActionRow::Buttons(vec![CreateButton::new(
        "auth_panel:start",
    )
    .label("認証を開始")
    .style(ButtonStyle::Success)])];
    (embed, rows)
}

fn render_auth(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::auth_panel::{
        settings_description, AUTH_MODE_FORM, AUTH_MODE_SIMPLE,
    };
    let settings = auth_settings(data, state.guild_id as i64);
    let panel_channel_id = state
        .fields
        .get("panel_channel_id")
        .and_then(|v| v.parse::<i64>().ok())
        .or(settings.panel_channel_id);
    let description = settings_description(&settings, panel_channel_id, state.notice.as_deref());
    let mode_options = vec![
        CreateSelectMenuOption::new("クリックだけ（シンプル）", AUTH_MODE_SIMPLE)
            .description("ボタンを押すとロールが付与されます")
            .default_selection(settings.mode == AUTH_MODE_SIMPLE),
        CreateSelectMenuOption::new("自己紹介フォーム（質問あり）", AUTH_MODE_FORM)
            .description("フォーム提出後にロールが付与されます")
            .default_selection(settings.mode == AUTH_MODE_FORM),
    ];
    let rows = vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::Auth, "mode"),
                CreateSelectMenuKind::String {
                    options: mode_options,
                },
            )
            .placeholder("認証モードを選択"),
        ),
        role_select_row(cid(ScreenKind::Auth, "role"), "認証で付与するロールを選択"),
        channel_select(
            cid(ScreenKind::Auth, "intro_channel"),
            "自己紹介の出力先チャンネル",
            settings.intro_channel_id,
        ),
        channel_select(
            cid(ScreenKind::Auth, "panel_channel"),
            "認証パネルを送信するチャンネル",
            panel_channel_id,
        ),
        CreateActionRow::Buttons(vec![
            button(
                ScreenKind::Auth,
                "questions",
                "質問設定",
                ButtonStyle::Primary,
            ),
            button(ScreenKind::Auth, "send", "パネル送信", ButtonStyle::Success),
            button(
                ScreenKind::Auth,
                "toggle",
                if settings.enabled {
                    "認証を無効にする"
                } else {
                    "認証を有効にする"
                },
                if settings.enabled {
                    ButtonStyle::Danger
                } else {
                    ButtonStyle::Success
                },
            ),
        ]),
    ];
    (
        CreateEmbed::new()
            .title("認証パネルの設定")
            .description(description)
            .color(0x2ECC71),
        rows,
    )
}

async fn auth_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    use crate::logic::support::auth_panel::{panel_send_error, AUTH_MODE_FORM, AUTH_SECTION};
    let guild_id = state.guild_id as i64;
    match action {
        "mode" => {
            let values = selected_strings(interaction);
            if let Some(mode) = values.first() {
                save_section(
                    data,
                    guild_id,
                    AUTH_SECTION,
                    &[set("mode", CommonJson::Str(mode.clone()))],
                );
                state.notice = Some("認証モードを更新しました。".to_string());
            }
            rerender(ctx, data, interaction, state).await
        }
        "role" => {
            let values = selected_roles(interaction);
            let Some(role_id) = values.first().map(|id| *id as i64) else {
                return Ok(());
            };
            let (role, me) = {
                let guild = ctx.cache.guild(GuildId::new(state.guild_id));
                match &guild {
                    Some(guild) => (role_info_of(guild, role_id), me_info_of(ctx, guild)),
                    None => (None, None),
                }
            };
            if let Some(error) = crate::logic::support::roles::assignable_role_error(
                role.as_ref(),
                me.as_ref(),
                "付与",
            ) {
                return super::respond_ephemeral(ctx, interaction, &error).await;
            }
            save_section(
                data,
                guild_id,
                AUTH_SECTION,
                &[set("role_id", CommonJson::Int(role_id))],
            );
            state.notice = Some("認証ロールを設定しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "intro_channel" => {
            let values = selected_channels(interaction);
            let value = values.first().map(|id| CommonJson::Int(*id as i64));
            save_section(
                data,
                guild_id,
                AUTH_SECTION,
                &[("intro_channel_id".to_string(), value)],
            );
            state.notice = Some("自己紹介の出力先を設定しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "panel_channel" => {
            let values = selected_channels(interaction);
            if let Some(id) = values.first() {
                state
                    .fields
                    .insert("panel_channel_id".to_string(), id.to_string());
                save_section(
                    data,
                    guild_id,
                    AUTH_SECTION,
                    &[set("panel_channel_id", CommonJson::Int(*id as i64))],
                );
            }
            state.notice = Some("パネル送信先を設定しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "toggle" => {
            let settings = auth_settings(data, guild_id);
            let enabled = !settings.enabled;
            save_section(
                data,
                guild_id,
                AUTH_SECTION,
                &[set("enabled", CommonJson::Bool(enabled))],
            );
            state.notice = Some(
                if enabled {
                    "認証を有効にしました。"
                } else {
                    "認証を無効にしました。"
                }
                .to_string(),
            );
            rerender(ctx, data, interaction, state).await
        }
        "questions" => {
            let settings = auth_settings(data, guild_id);
            if settings.mode != AUTH_MODE_FORM {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "質問設定は自己紹介フォーム方式のときのみ使えます。",
                )
                .await;
            }
            open_screen(ctx, data, interaction, ScreenKind::AuthQuestions, |_| {}).await
        }
        "send" => {
            let settings = auth_settings(data, guild_id);
            let panel_channel_id = state
                .fields
                .get("panel_channel_id")
                .and_then(|v| v.parse::<i64>().ok())
                .or(settings.panel_channel_id);
            let (channel_found, role_error) = {
                let guild = ctx.cache.guild(GuildId::new(state.guild_id));
                let channel_found = match (panel_channel_id, &guild) {
                    (Some(id), Some(guild)) => {
                        guild.channels.contains_key(&ChannelId::new(id as u64))
                    }
                    _ => false,
                };
                let role_error = match (&guild, settings.role_id) {
                    (Some(guild), Some(role_id)) => {
                        let role = role_info_of(guild, role_id);
                        let me = me_info_of(ctx, guild);
                        crate::logic::support::roles::assignable_role_error(
                            role.as_ref(),
                            me.as_ref(),
                            "付与",
                        )
                    }
                    _ => None,
                };
                (channel_found, role_error)
            };
            if let Some(error) = panel_send_error(
                &settings,
                panel_channel_id,
                channel_found,
                role_error.as_deref(),
            ) {
                return super::respond_ephemeral(ctx, interaction, &error).await;
            }
            super::defer_component(ctx, interaction, true).await?;
            let (embed, rows) = auth_panel_message();
            match ChannelId::new(panel_channel_id.unwrap() as u64)
                .send_message(ctx, CreateMessage::new().embed(embed).components(rows))
                .await
            {
                Ok(_) => {
                    super::followup_component(
                        ctx,
                        interaction,
                        &format!(
                            "<#{}> に認証パネルを送信しました。",
                            panel_channel_id.unwrap()
                        ),
                        true,
                    )
                    .await
                }
                Err(_) => {
                    super::followup_component(
                        ctx,
                        interaction,
                        "認証パネルを送信できませんでした。Botの権限を確認してください。",
                        true,
                    )
                    .await
                }
            }
        }
        _ => Ok(()),
    }
}

fn render_auth_questions(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::auth_panel::questions_description;
    let settings = auth_settings(data, state.guild_id as i64);
    let selected = state
        .fields
        .get("selected_question")
        .and_then(|v| v.parse::<usize>().ok());
    let description = questions_description(&settings, selected);
    let mut rows = Vec::new();
    if !settings.questions.is_empty() {
        let options: Vec<CreateSelectMenuOption> = settings
            .questions
            .iter()
            .enumerate()
            .map(|(index, question)| {
                let mut option = CreateSelectMenuOption::new(
                    crate::logic::support::server_assist::truncate_chars(&question.label, 100),
                    index.to_string(),
                );
                if Some(index) == selected {
                    option = option.default_selection(true);
                }
                option
            })
            .collect();
        rows.push(CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::AuthQuestions, "select"),
                CreateSelectMenuKind::String { options },
            )
            .placeholder("削除する質問を選択"),
        ));
    }
    rows.push(CreateActionRow::Buttons(vec![
        button(
            ScreenKind::AuthQuestions,
            "add",
            "質問を追加",
            ButtonStyle::Primary,
        ),
        button(
            ScreenKind::AuthQuestions,
            "delete",
            "選択中の質問を削除",
            ButtonStyle::Danger,
        ),
    ]));
    (
        CreateEmbed::new()
            .title("認証フォームの質問設定")
            .description(with_notice(state.notice.as_deref(), description))
            .color(0x2ECC71),
        rows,
    )
}

async fn auth_questions_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    match action {
        "select" => {
            let values = selected_strings(interaction);
            if let Some(value) = values.first() {
                state
                    .fields
                    .insert("selected_question".to_string(), value.clone());
            }
            rerender(ctx, data, interaction, state).await
        }
        "add" => {
            let modal = CreateModal::new("support2m:authq:add", "質問を追加").components(vec![
                CreateActionRow::InputText(
                    CreateInputText::new(InputTextStyle::Short, "質問文", "label")
                        .required(true)
                        .max_length(45),
                ),
                CreateActionRow::InputText(
                    CreateInputText::new(InputTextStyle::Short, "プレースホルダー", "placeholder")
                        .required(false)
                        .max_length(100),
                ),
                CreateActionRow::InputText(
                    CreateInputText::new(
                        InputTextStyle::Short,
                        "最大文字数（空欄で200）",
                        "max_length",
                    )
                    .required(false)
                    .max_length(5),
                ),
                CreateActionRow::InputText(
                    CreateInputText::new(
                        InputTextStyle::Short,
                        "形式（short / paragraph）",
                        "style",
                    )
                    .required(false)
                    .max_length(10),
                ),
            ]);
            interaction
                .create_response(ctx, CreateInteractionResponse::Modal(modal))
                .await?;
            Ok(())
        }
        "delete" => {
            let Some(index) = state
                .fields
                .get("selected_question")
                .and_then(|v| v.parse::<usize>().ok())
            else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "削除する質問を選択してください。",
                )
                .await;
            };
            let settings = auth_settings(data, state.guild_id as i64);
            let mut questions = settings.questions.clone();
            if index < questions.len() {
                questions.remove(index);
            }
            save_auth_questions(data, state.guild_id as i64, &questions);
            state.fields.remove("selected_question");
            state.notice = Some("質問を削除しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        _ => Ok(()),
    }
}

/// 認証開始（custom_id `auth_panel:start`）。
/// 元: entry.py の on_interaction → SupportCog.handle_auth_start。
pub async fn handle_auth_start(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    use crate::logic::support::auth_panel::{AUTH_MODE_FORM, AUTH_MODE_SIMPLE};
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let settings = auth_settings(data, guild_id.get() as i64);
    if !settings.enabled {
        return super::respond_ephemeral(
            ctx,
            interaction,
            "現在、このサーバーでは認証を停止しています。",
        )
        .await;
    }
    let Some(role_id) = settings.role_id else {
        return super::respond_ephemeral(
            ctx,
            interaction,
            "認証ロールが設定されていません。管理者に連絡してください。",
        )
        .await;
    };
    let has_role = ctx
        .cache
        .guild(guild_id)
        .map(|guild| {
            guild
                .members
                .get(&interaction.user.id)
                .map(|m| m.roles.contains(&RoleId::new(role_id as u64)))
                .unwrap_or(false)
        })
        .unwrap_or(false);
    if has_role {
        return super::respond_ephemeral(ctx, interaction, "すでに認証済みです。").await;
    }
    if settings.mode == AUTH_MODE_SIMPLE
        || settings.mode == AUTH_MODE_FORM && settings.questions.is_empty()
    {
        // シンプル方式（または質問なし）: そのままロール付与。
        let _ = AUTH_MODE_SIMPLE;
        super::defer_component(ctx, interaction, true).await?;
        return finish_auth_grant(ctx, interaction, role_id, None).await;
    }
    // フォーム方式: モーダルを開く（custom_id は Python 版と同じ
    // `auth_panel:form`。提出時に設定を読み直して処理する）。
    let mut rows = Vec::new();
    for (index, question) in settings.questions.iter().take(5).enumerate() {
        let style = if question.style == "paragraph" {
            InputTextStyle::Paragraph
        } else {
            InputTextStyle::Short
        };
        let mut input = CreateInputText::new(style, question.label.clone(), format!("q{index}"))
            .required(question.required)
            .max_length(question.max_length.clamp(1, 4000) as u16);
        if !question.placeholder.is_empty() {
            input = input.placeholder(question.placeholder.clone());
        }
        rows.push(CreateActionRow::InputText(input));
    }
    let modal = CreateModal::new("auth_panel:form", "認証フォーム").components(rows);
    interaction
        .create_response(ctx, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

/// ロール付与＋完了通知（simple 方式とフォーム提出で共用）。
async fn finish_auth_grant(
    ctx: &serenity::Context,
    interaction: &ComponentInteraction,
    role_id: i64,
    intro: Option<(ChannelId, String, String)>,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let member = guild_id.member(ctx, interaction.user.id).await;
    let granted = match member {
        Ok(member) => member
            .add_role(ctx, RoleId::new(role_id as u64))
            .await
            .is_ok(),
        Err(_) => false,
    };
    if !granted {
        return super::followup_component(
            ctx,
            interaction,
            "ロールを付与できませんでした。Botの権限を確認してください。",
            true,
        )
        .await;
    }
    if let Some((channel_id, username, content)) = intro {
        post_intro(ctx, channel_id, &username, &content).await;
    }
    super::followup_component(ctx, interaction, "認証が完了しました。", true).await
}

/// Webhook の表示名に使えない文字列を避ける
/// （元: core/support/auth/cog.py の sanitize_webhook_name）。
pub fn sanitize_webhook_name(name: &str) -> String {
    fn mask_word(text: &str, word: &str, keep: usize) -> String {
        let lower = text.to_lowercase();
        let mut result = String::new();
        let mut rest = text;
        let mut rest_lower = lower.as_str();
        while let Some(pos) = rest_lower.find(word) {
            let byte_pos = rest_lower[..pos].len();
            result.push_str(&rest[..byte_pos]);
            let matched = &rest[byte_pos..byte_pos + word.len()];
            let (head, tail) = matched.split_at(keep);
            result.push_str(head);
            result.push('\u{200b}');
            result.push_str(tail);
            rest = &rest[byte_pos + word.len()..];
            rest_lower = &rest_lower[byte_pos + word.len()..];
        }
        result.push_str(rest);
        result
    }
    let mut text = name.trim().to_string();
    text = mask_word(&text, "discord", 4);
    text = mask_word(&text, "clyde", 3);
    if text.to_lowercase() == "everyone" || text.to_lowercase() == "here" {
        text = format!("{text}さん");
    }
    let text: String = text.chars().take(80).collect();
    let text = text.trim().to_string();
    if text.is_empty() {
        "名無し".to_string()
    } else {
        text
    }
}

/// 自己紹介を Webhook で投稿する（元: get_intro_webhook 経由。
/// Webhook 名は Python 版と同じ "AGOBOT 自己紹介"）。
async fn post_intro(ctx: &serenity::Context, channel_id: ChannelId, username: &str, content: &str) {
    const WEBHOOK_NAME: &str = "AGOBOT 自己紹介";
    let webhooks = match channel_id.webhooks(ctx).await {
        Ok(webhooks) => webhooks,
        Err(_) => return,
    };
    let webhook = match webhooks
        .into_iter()
        .find(|hook| hook.name.as_deref() == Some(WEBHOOK_NAME))
    {
        Some(hook) => hook,
        None => match channel_id
            .create_webhook(ctx, serenity::CreateWebhook::new(WEBHOOK_NAME))
            .await
        {
            Ok(hook) => hook,
            Err(_) => return,
        },
    };
    let _ = webhook
        .execute(
            ctx,
            false,
            serenity::ExecuteWebhook::new()
                .username(sanitize_webhook_name(username))
                .content(content),
        )
        .await;
}

/// 認証フォームの提出（モーダル custom_id `auth_panel:form`）。
pub async fn handle_auth_form_modal(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let settings = auth_settings(data, guild_id.get() as i64);
    let Some(role_id) = settings.role_id else {
        return super::respond_ephemeral_modal(
            ctx,
            interaction,
            "認証ロールが設定されていません。管理者に連絡してください。",
        )
        .await;
    };
    super::defer_modal(ctx, interaction, true).await?;
    let mut lines = Vec::new();
    for (index, question) in settings.questions.iter().take(5).enumerate() {
        let answer = super::modal_value(interaction, &format!("q{index}"));
        lines.push(format!("**{}**\n{}", question.label, answer));
    }
    let member = guild_id.member(ctx, interaction.user.id).await;
    let granted = match member {
        Ok(member) => member
            .add_role(ctx, RoleId::new(role_id as u64))
            .await
            .is_ok(),
        Err(_) => false,
    };
    if !granted {
        return super::followup_modal(
            ctx,
            interaction,
            "ロールを付与できませんでした。Botの権限を確認してください。",
            true,
        )
        .await;
    }
    if let Some(intro_channel_id) = settings.intro_channel_id {
        let username = interaction
            .member
            .as_ref()
            .and_then(|m| m.nick.clone())
            .unwrap_or_else(|| interaction.user.name.clone());
        post_intro(
            ctx,
            ChannelId::new(intro_channel_id as u64),
            &username,
            &lines.join("\n\n"),
        )
        .await;
    }
    super::followup_modal(ctx, interaction, "認証が完了しました。", true).await
}

// ---------------------------------------------------------------------
// ticket（core/support/ticket/cog.py）
// ---------------------------------------------------------------------

use crate::logic::support::ticket::{TicketSettings, TicketType, TICKET_SECTION};

pub fn ticket_settings(data: &Data, guild_id: i64) -> TicketSettings {
    use crate::logic::support::ticket::get_ticket_settings;
    let section = data
        .guild_settings
        .get_raw_section(guild_id, TICKET_SECTION);
    let converted = super::ops_state::to_ticket(&section);
    let mut counter = 0i64;
    get_ticket_settings(Some(&converted), &mut || {
        counter += 1;
        counter.to_string()
    })
}

fn ticket_type_json(item: &TicketType) -> crate::logic::support::ticket::Json {
    use crate::logic::support::ticket::Json as TicketJson;
    TicketJson::Obj(vec![
        ("id".to_string(), TicketJson::Str(item.id.clone())),
        ("name".to_string(), TicketJson::Str(item.name.clone())),
        (
            "category_id".to_string(),
            item.category_id
                .map(TicketJson::Int)
                .unwrap_or(TicketJson::Null),
        ),
        (
            "operator_role_ids".to_string(),
            TicketJson::Arr(
                item.operator_role_ids
                    .iter()
                    .map(|id| TicketJson::Int(*id))
                    .collect(),
            ),
        ),
    ])
}

fn opt_int(value: Option<i64>) -> CommonJson {
    value.map(CommonJson::Int).unwrap_or(CommonJson::Null)
}

fn int_list(values: &[i64]) -> CommonJson {
    CommonJson::Arr(values.iter().map(|id| CommonJson::Int(*id)).collect())
}

/// チケット設定を丸ごと保存する（Python 版 save_settings 相当）。
pub fn save_ticket_settings(data: &Data, guild_id: i64, settings: &TicketSettings) {
    let values: Vec<(String, Option<CommonJson>)> = vec![
        set("enabled", CommonJson::Bool(settings.enabled)),
        set("panel_channel_id", opt_int(settings.panel_channel_id)),
        set("panel_message_id", opt_int(settings.panel_message_id)),
        set("mode", CommonJson::Str(settings.mode.clone())),
        set("category_id", opt_int(settings.category_id)),
        set("viewer_role_ids", int_list(&settings.viewer_role_ids)),
        set("viewer_user_ids", int_list(&settings.viewer_user_ids)),
        set("operator_role_ids", int_list(&settings.operator_role_ids)),
        set("operator_user_ids", int_list(&settings.operator_user_ids)),
        set("delete_after", CommonJson::Int(settings.delete_after)),
        set("user_manage", CommonJson::Bool(settings.user_manage)),
        set(
            "types",
            super::ops_state::from_ticket(&crate::logic::support::ticket::Json::Arr(
                settings.types.iter().map(ticket_type_json).collect(),
            )),
        ),
        set(
            "transcript_channel_id",
            opt_int(settings.transcript_channel_id),
        ),
        set(
            "assignments",
            CommonJson::Obj(
                settings
                    .assignments
                    .iter()
                    .map(|(key, value)| (key.clone(), CommonJson::Int(*value)))
                    .collect(),
            ),
        ),
    ];
    save_section(data, guild_id, TICKET_SECTION, &values);
}

fn ticket_embed(settings: &TicketSettings, notice: Option<&str>) -> CreateEmbed {
    CreateEmbed::new()
        .title("チケットツールの設定")
        .description(crate::logic::support::ticket::settings_description(
            settings, notice,
        ))
        .color(0xFFFFFF)
}

fn render_ticket(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::ticket::{TICKET_MODE_CHANNEL, TICKET_MODE_THREAD};
    let settings = ticket_settings(data, state.guild_id as i64);
    let mode_options = vec![
        CreateSelectMenuOption::new("プライベートスレッド", TICKET_MODE_THREAD)
            .default_selection(settings.mode == TICKET_MODE_THREAD),
        CreateSelectMenuOption::new("専用チャンネル", TICKET_MODE_CHANNEL)
            .default_selection(settings.mode == TICKET_MODE_CHANNEL),
    ];
    let category_row = CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            cid(ScreenKind::Ticket, "category"),
            CreateSelectMenuKind::Channel {
                channel_types: Some(vec![ChannelType::Category]),
                default_channels: settings
                    .category_id
                    .map(|id| vec![ChannelId::new(id as u64)]),
            },
        )
        .placeholder("チケットチャンネルのカテゴリを選択")
        .min_values(0)
        .max_values(1),
    );
    let viewer_roles_row = CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            cid(ScreenKind::Ticket, "viewer_roles"),
            CreateSelectMenuKind::Role {
                default_roles: Some(
                    settings
                        .viewer_role_ids
                        .iter()
                        .map(|id| RoleId::new(*id as u64))
                        .collect(),
                ),
            },
        )
        .placeholder("閲覧を許可するロールを選択")
        .min_values(0)
        .max_values(10),
    );
    let rows = vec![
        channel_select(
            cid(ScreenKind::Ticket, "channel"),
            "公開パネルを設置するチャンネルを選択",
            settings.panel_channel_id,
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::Ticket, "mode"),
                CreateSelectMenuKind::String {
                    options: mode_options,
                },
            )
            .placeholder("設営タイプを選択"),
        ),
        category_row,
        viewer_roles_row,
        CreateActionRow::Buttons(vec![button(
            ScreenKind::Ticket,
            "advanced",
            "詳細設定（ユーザー・期限・操作権限）",
            ButtonStyle::Secondary,
        )]),
    ];
    (ticket_embed(&settings, state.notice.as_deref()), rows)
}

async fn ticket_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    let guild_id = state.guild_id as i64;
    let mut settings = ticket_settings(data, guild_id);
    match action {
        "channel" => {
            let values = selected_channels(interaction);
            settings.panel_channel_id = values.first().map(|id| *id as i64);
            save_ticket_settings(data, guild_id, &settings);
            state.notice = Some("パネル設置先を更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "mode" => {
            let values = selected_strings(interaction);
            if let Some(mode) = values.first() {
                settings.mode = mode.clone();
            }
            save_ticket_settings(data, guild_id, &settings);
            state.notice = Some("設営タイプを更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "category" => {
            let values = selected_channels(interaction);
            settings.category_id = values.first().map(|id| *id as i64);
            save_ticket_settings(data, guild_id, &settings);
            state.notice = Some("チケットカテゴリを更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "viewer_roles" => {
            settings.viewer_role_ids = selected_roles(interaction)
                .iter()
                .map(|id| *id as i64)
                .collect();
            save_ticket_settings(data, guild_id, &settings);
            state.notice = Some("閲覧ロールを更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "advanced" => {
            state.kind = ScreenKind::TicketAdvanced;
            state.notice = None;
            rerender(ctx, data, interaction, state).await
        }
        _ => Ok(()),
    }
}

fn render_ticket_advanced(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    let settings = ticket_settings(data, state.guild_id as i64);
    let notice = state
        .notice
        .clone()
        .unwrap_or_else(|| "詳細設定".to_string());
    let rows = vec![
        CreateActionRow::Buttons(vec![
            button(
                ScreenKind::TicketAdvanced,
                "viewers",
                "閲覧ユーザーを設定",
                ButtonStyle::Secondary,
            ),
            button(
                ScreenKind::TicketAdvanced,
                "viewer_roles",
                "閲覧ロールを設定",
                ButtonStyle::Secondary,
            ),
            button(
                ScreenKind::TicketAdvanced,
                "operators",
                "操作ユーザーを設定",
                ButtonStyle::Secondary,
            ),
            button(
                ScreenKind::TicketAdvanced,
                "operator_roles",
                "操作ロールを設定",
                ButtonStyle::Secondary,
            ),
        ]),
        CreateActionRow::Buttons(vec![
            button(
                ScreenKind::TicketAdvanced,
                "delete_cycle",
                "自動削除期限を変更",
                ButtonStyle::Secondary,
            ),
            button(
                ScreenKind::TicketAdvanced,
                "user_manage",
                "作成者の操作権限を切替",
                ButtonStyle::Secondary,
            ),
            button(
                ScreenKind::TicketAdvanced,
                "types",
                "種別を編集",
                ButtonStyle::Secondary,
            ),
        ]),
        CreateActionRow::Buttons(vec![
            button(
                ScreenKind::TicketAdvanced,
                "send_panel",
                "公開パネルを送信",
                ButtonStyle::Primary,
            ),
            button(
                ScreenKind::TicketAdvanced,
                "back",
                "設定画面に戻る",
                ButtonStyle::Secondary,
            ),
        ]),
        channel_select(
            cid(ScreenKind::TicketAdvanced, "transcript"),
            "記録（トランスクリプト）の保存先",
            settings.transcript_channel_id,
        ),
    ];
    (ticket_embed(&settings, Some(&notice)), rows)
}

async fn ticket_advanced_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    use crate::logic::support::ticket::TICKET_DELETE_OPTIONS;
    let guild_id = state.guild_id as i64;
    let mut settings = ticket_settings(data, guild_id);
    match action {
        "viewers" | "viewer_roles" | "operators" | "operator_roles" => {
            let (title, label, current): (&str, &str, Vec<i64>) = match action {
                "viewers" => (
                    "閲覧ユーザー設定",
                    "ユーザーID（空白・カンマ区切り、最大25人）",
                    settings.viewer_user_ids.clone(),
                ),
                "viewer_roles" => (
                    "閲覧ロール設定",
                    "ロールID（空白・カンマ区切り、最大25個）",
                    settings.viewer_role_ids.clone(),
                ),
                "operators" => (
                    "操作ユーザー設定",
                    "ユーザーID（空白・カンマ区切り、最大25人）",
                    settings.operator_user_ids.clone(),
                ),
                _ => (
                    "操作ロール設定",
                    "ロールID（空白・カンマ区切り、最大25個）",
                    settings.operator_role_ids.clone(),
                ),
            };
            let modal = CreateModal::new(format!("support2m:ticketadv:ids:{action}"), title)
                .components(vec![CreateActionRow::InputText(
                    CreateInputText::new(InputTextStyle::Short, label, "ids")
                        .required(false)
                        .max_length(400)
                        .value(
                            current
                                .iter()
                                .map(|id| id.to_string())
                                .collect::<Vec<_>>()
                                .join(" "),
                        ),
                )]);
            interaction
                .create_response(ctx, CreateInteractionResponse::Modal(modal))
                .await?;
            Ok(())
        }
        "types" => {
            let modal = CreateModal::new("support2m:ticketadv:types", "チケット種別を編集")
                .components(vec![CreateActionRow::InputText(
                    CreateInputText::new(
                        InputTextStyle::Paragraph,
                        "種別（1行に1つ、最大5件）",
                        "types",
                    )
                    .required(false)
                    .max_length(1000)
                    .value(crate::logic::support::ticket::format_ticket_types(
                        &settings.types,
                    ))
                    .placeholder("例: 質問 | カテゴリID | 操作ロールID\n不具合報告\n（IDは開発者モードをオンにして右クリック→「IDをコピー」）"),
                )]);
            interaction
                .create_response(ctx, CreateInteractionResponse::Modal(modal))
                .await?;
            Ok(())
        }
        "delete_cycle" => {
            let index = TICKET_DELETE_OPTIONS
                .iter()
                .position(|value| *value == settings.delete_after)
                .unwrap_or(0);
            settings.delete_after =
                TICKET_DELETE_OPTIONS[(index + 1) % TICKET_DELETE_OPTIONS.len()];
            save_ticket_settings(data, guild_id, &settings);
            state.notice = Some("詳細設定".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "user_manage" => {
            settings.user_manage = !settings.user_manage;
            save_ticket_settings(data, guild_id, &settings);
            state.notice = Some("詳細設定".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "transcript" => {
            let values = selected_channels(interaction);
            settings.transcript_channel_id = values.first().map(|id| *id as i64);
            save_ticket_settings(data, guild_id, &settings);
            state.notice = Some("記録の保存先を更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "send_panel" => {
            super::defer_component(ctx, interaction, true).await?;
            send_ticket_panel(ctx, data, interaction, guild_id).await
        }
        "back" => {
            state.kind = ScreenKind::Ticket;
            state.notice = None;
            rerender(ctx, data, interaction, state).await
        }
        _ => Ok(()),
    }
}

fn render_ticket_guide(_data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    let rows = vec![CreateActionRow::Buttons(vec![button(
        ScreenKind::TicketAssignGuide,
        "advanced",
        "詳細設定を開く",
        ButtonStyle::Primary,
    )])];
    (
        CreateEmbed::new()
            .title("チケット担当アサイン")
            .description(with_notice(
                state.notice.as_deref(),
                "担当者の指定は、開いているチケットルーム内の「担当」ボタンから行います（アサイン画面はルームごとに開くため、設定画面からは直接開けません）。\n閲覧・操作できるユーザー/ロールや種別ごとの操作ロールは、詳細設定で変更できます。".to_string(),
            ))
            .color(0xFFFFFF),
        rows,
    )
}

async fn ticket_guide_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    if action == "advanced" {
        state.kind = ScreenKind::TicketAdvanced;
        state.notice = None;
        return rerender(ctx, data, interaction, state).await;
    }
    Ok(())
}

/// 公開パネル（お問い合わせチケット）を設置先へ送る。
/// 元: TicketCog.send_settings_panel。
pub async fn send_ticket_panel(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    guild_id: i64,
) -> Result<(), Error> {
    use crate::logic::support::ticket::TICKET_MODE_CHANNEL;
    let mut settings = ticket_settings(data, guild_id);
    let Some(panel_channel_id) = settings.panel_channel_id else {
        return super::followup_component(
            ctx,
            interaction,
            "先に公開パネルの設置先を選択してください。",
            true,
        )
        .await;
    };
    if settings.mode == TICKET_MODE_CHANNEL && settings.category_id.is_none() {
        return super::followup_component(
            ctx,
            interaction,
            "専用チャンネル型ではカテゴリを選択してください。",
            true,
        )
        .await;
    }
    let channel_id = ChannelId::new(panel_channel_id as u64);
    if let Some(old_id) = settings.panel_message_id {
        if let Ok(old) = channel_id
            .message(ctx, serenity::MessageId::new(old_id as u64))
            .await
        {
            let _ = old.delete(ctx).await;
        }
    }
    let mut buttons = Vec::new();
    if settings.types.is_empty() {
        buttons.push(
            CreateButton::new("support_ticket:create")
                .label("チケットを作成")
                .style(ButtonStyle::Primary),
        );
    } else {
        for item in settings.types.iter().take(5) {
            buttons.push(
                CreateButton::new(format!("support_ticket:create_type:{}", item.id))
                    .label(crate::logic::support::server_assist::truncate_chars(
                        &format!("チケットを作成（{}）", item.name),
                        80,
                    ))
                    .style(ButtonStyle::Primary),
            );
        }
    }
    let embed = CreateEmbed::new()
        .title("お問い合わせチケット")
        .description("お問い合わせやサポートが必要な場合はこちらから。")
        .color(0xFFFFFF);
    match channel_id
        .send_message(
            ctx,
            CreateMessage::new()
                .embed(embed)
                .components(vec![CreateActionRow::Buttons(buttons)]),
        )
        .await
    {
        Ok(message) => {
            settings.panel_message_id = Some(message.id.get() as i64);
            settings.enabled = true;
            save_ticket_settings(data, guild_id, &settings);
            super::followup_component(ctx, interaction, "チケットパネルを送信しました。", true)
                .await
        }
        Err(_) => {
            super::followup_component(
                ctx,
                interaction,
                "チケットパネルの送信に失敗しました。",
                true,
            )
            .await
        }
    }
}

// ---------------------------------------------------------------------
// ticket ルーム操作（custom_id `support_ticket:*`、
// 元: TicketCog.on_interaction）
// ---------------------------------------------------------------------

fn member_can_operate_ticket(
    ctx: &serenity::Context,
    guild_id: GuildId,
    user_id: UserId,
    settings: &TicketSettings,
    owner_id: Option<i64>,
) -> bool {
    let guild = ctx.cache.guild(guild_id);
    let Some(guild) = guild else {
        return false;
    };
    let Some(member) = guild.members.get(&user_id) else {
        return false;
    };
    for role_id in &member.roles {
        if let Some(role) = guild.roles.get(role_id) {
            if role
                .permissions
                .contains(serenity::Permissions::ADMINISTRATOR)
                || role
                    .permissions
                    .contains(serenity::Permissions::MANAGE_GUILD)
            {
                return true;
            }
        }
    }
    if member
        .roles
        .iter()
        .any(|role| settings.operator_role_ids.contains(&(role.get() as i64)))
        || settings.operator_user_ids.contains(&(user_id.get() as i64))
    {
        return true;
    }
    settings.user_manage && owner_id == Some(user_id.get() as i64)
}

/// ルームの作成者 ID（スレッドは owner_id、チャンネルは topic）。
async fn ticket_room_owner(ctx: &serenity::Context, room_id: ChannelId) -> (Option<i64>, bool) {
    match room_id.to_channel(ctx).await {
        Ok(serenity::Channel::Guild(channel))
            if matches!(
                channel.kind,
                serenity::ChannelType::PublicThread
                    | serenity::ChannelType::PrivateThread
                    | serenity::ChannelType::NewsThread
            ) =>
        {
            (channel.owner_id.map(|id| id.get() as i64), true)
        }
        Ok(serenity::Channel::Guild(channel)) => {
            let topic = channel.topic.clone().unwrap_or_default();
            let owner = topic
                .strip_prefix("support-ticket-owner:")
                .and_then(|rest| rest.trim().parse::<i64>().ok());
            (owner, false)
        }
        _ => (None, false),
    }
}

fn ticket_room_view(room_id: i64, closed: bool, assignable: bool) -> Vec<CreateActionRow> {
    let mut buttons = vec![CreateButton::new(format!(
        "support_ticket:{}:{room_id}",
        if closed { "reopen" } else { "close" }
    ))
    .label(if closed { "再開" } else { "閉じる" })
    .style(if closed {
        ButtonStyle::Success
    } else {
        ButtonStyle::Secondary
    })];
    if assignable && !closed {
        buttons.push(
            CreateButton::new(format!("support_ticket:assign:{room_id}"))
                .label("担当を設定")
                .style(ButtonStyle::Primary),
        );
    }
    buttons.push(
        CreateButton::new(format!("support_ticket:delete:{room_id}"))
            .label("削除")
            .style(ButtonStyle::Danger),
    );
    vec![CreateActionRow::Buttons(buttons)]
}

/// トランスクリプトを設定済みチャンネルへ保存する。
async fn save_ticket_transcript(
    ctx: &serenity::Context,
    data: &Data,
    _guild_id: i64,
    room_id: ChannelId,
    settings: &TicketSettings,
) {
    use crate::logic::support::ticket::{build_transcript, TranscriptMessage, TRANSCRIPT_LIMIT};
    let Some(transcript_channel_id) = settings.transcript_channel_id else {
        return;
    };
    let messages = match room_id
        .messages(
            ctx,
            serenity::GetMessages::new().limit(TRANSCRIPT_LIMIT as u8),
        )
        .await
    {
        Ok(messages) => messages,
        Err(_) => return,
    };
    if messages.is_empty() {
        return;
    }
    let mut items: Vec<TranscriptMessage> = messages
        .iter()
        .rev()
        .map(|message| TranscriptMessage {
            created_epoch: Some(message.timestamp.unix_timestamp()),
            author_display_name: message
                .member
                .as_ref()
                .and_then(|member| member.nick.clone()),
            author_name: Some(message.author.name.clone()),
            author_id: message.author.id.to_string(),
            content: message.content.clone(),
            attachment_urls: message
                .attachments
                .iter()
                .map(|attachment| attachment.url.clone())
                .collect(),
        })
        .collect();
    let _ = &mut items;
    let text = build_transcript(&items, room_id.get() as i64);
    let (owner_id, _) = ticket_room_owner(ctx, room_id).await;
    let assignee = settings
        .assignments
        .iter()
        .find(|(key, _)| key == &room_id.get().to_string())
        .map(|(_, value)| *value);
    let summary = format!(
        "チケット {} の記録\n作成者: {}\n担当: {}",
        room_id.get(),
        owner_id
            .map(|id| format!("<@{id}>"))
            .unwrap_or_else(|| "不明".to_string()),
        assignee
            .map(|id| format!("<@{id}>"))
            .unwrap_or_else(|| "未設定".to_string()),
    );
    let attachment = serenity::CreateAttachment::bytes(
        text.into_bytes(),
        format!("ticket-{}.txt", room_id.get()),
    );
    let _ = ChannelId::new(transcript_channel_id as u64)
        .send_message(
            ctx,
            CreateMessage::new().content(summary).add_file(attachment),
        )
        .await;
    let _ = data;
}

/// チケット作成（support_ticket:create / create_type:<id>）。
pub async fn handle_ticket_create(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    type_id: Option<&str>,
) -> Result<(), Error> {
    use crate::logic::support::ticket::{TICKET_MODE_CHANNEL, TICKET_MODE_THREAD};
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    super::defer_component(ctx, interaction, true).await?;
    let settings = ticket_settings(data, guild_id.get() as i64);
    if !settings.enabled || settings.panel_channel_id.is_none() {
        return super::followup_component(
            ctx,
            interaction,
            "チケット機能が設定されていません。",
            true,
        )
        .await;
    }
    let ticket_type = type_id.and_then(|id| settings.types.iter().find(|item| item.id == id));
    let type_role_ids: &[i64] = ticket_type
        .map(|item| item.operator_role_ids.as_slice())
        .unwrap_or(&[]);
    // 閲覧・操作を許可するユーザー集合（ロール所持者はキャッシュから）。
    let mut allowed: Vec<u64> = Vec::new();
    let mut push_user = |id: u64| {
        if !allowed.contains(&id) {
            allowed.push(id);
        }
    };
    for id in settings
        .viewer_user_ids
        .iter()
        .chain(settings.operator_user_ids.iter())
    {
        push_user(*id as u64);
    }
    if let Some(guild) = ctx.cache.guild(guild_id) {
        let role_set: Vec<i64> = settings
            .viewer_role_ids
            .iter()
            .chain(settings.operator_role_ids.iter())
            .chain(type_role_ids.iter())
            .copied()
            .collect();
        for member in guild.members.values() {
            if member
                .roles
                .iter()
                .any(|role| role_set.contains(&(role.get() as i64)))
            {
                push_user(member.user.id.get());
            }
        }
    }
    push_user(interaction.user.id.get());
    let room_prefix = ticket_type
        .map(|item| format!("ticket-{}-", item.name))
        .unwrap_or_else(|| "ticket-".to_string());
    let room_name = crate::logic::support::server_assist::truncate_chars(
        &format!("{room_prefix}{}", interaction.user.name),
        100,
    );
    let room_id: ChannelId = if settings.mode == TICKET_MODE_THREAD {
        let parent = ChannelId::new(settings.panel_channel_id.unwrap() as u64);
        let thread = parent
            .create_thread(
                ctx,
                serenity::CreateThread::new(room_name.clone())
                    .kind(ChannelType::PrivateThread)
                    .invitable(false),
            )
            .await;
        match thread {
            Ok(thread) => {
                let bot_id = ctx.cache.current_user().id.get();
                for user_id in &allowed {
                    if *user_id != bot_id {
                        let _ = thread
                            .id
                            .add_thread_member(ctx, UserId::new(*user_id))
                            .await;
                    }
                }
                thread.id
            }
            Err(_) => {
                return super::followup_component(
                    ctx,
                    interaction,
                    "チケットの作成に失敗しました。Botの権限を確認してください。",
                    true,
                )
                .await;
            }
        }
    } else if settings.mode == TICKET_MODE_CHANNEL {
        let category_id = ticket_type
            .and_then(|item| item.category_id)
            .or(settings.category_id);
        let Some(category_id) = category_id else {
            return super::followup_component(
                ctx,
                interaction,
                "チケットカテゴリが見つかりません。",
                true,
            )
            .await;
        };
        let mut overwrites = vec![serenity::PermissionOverwrite {
            allow: serenity::Permissions::empty(),
            deny: serenity::Permissions::VIEW_CHANNEL,
            kind: serenity::PermissionOverwriteType::Role(RoleId::new(guild_id.get())),
        }];
        let bot_id = ctx.cache.current_user().id;
        overwrites.push(serenity::PermissionOverwrite {
            allow: serenity::Permissions::VIEW_CHANNEL
                | serenity::Permissions::SEND_MESSAGES
                | serenity::Permissions::MANAGE_CHANNELS
                | serenity::Permissions::MANAGE_THREADS,
            deny: serenity::Permissions::empty(),
            kind: serenity::PermissionOverwriteType::Member(bot_id),
        });
        for user_id in &allowed {
            overwrites.push(serenity::PermissionOverwrite {
                allow: serenity::Permissions::VIEW_CHANNEL
                    | serenity::Permissions::SEND_MESSAGES
                    | serenity::Permissions::READ_MESSAGE_HISTORY,
                deny: serenity::Permissions::empty(),
                kind: serenity::PermissionOverwriteType::Member(UserId::new(*user_id)),
            });
        }
        for role_id in settings
            .viewer_role_ids
            .iter()
            .chain(settings.operator_role_ids.iter())
            .chain(type_role_ids.iter())
        {
            overwrites.push(serenity::PermissionOverwrite {
                allow: serenity::Permissions::VIEW_CHANNEL
                    | serenity::Permissions::SEND_MESSAGES
                    | serenity::Permissions::READ_MESSAGE_HISTORY,
                deny: serenity::Permissions::empty(),
                kind: serenity::PermissionOverwriteType::Role(RoleId::new(*role_id as u64)),
            });
        }
        let builder = serenity::CreateChannel::new(room_name.clone())
            .category(ChannelId::new(category_id as u64))
            .topic(format!(
                "support-ticket-owner:{}",
                interaction.user.id.get()
            ))
            .permissions(overwrites);
        match guild_id.create_channel(ctx, builder).await {
            Ok(channel) => channel.id,
            Err(_) => {
                return super::followup_component(
                    ctx,
                    interaction,
                    "チケットの作成に失敗しました。Botの権限を確認してください。",
                    true,
                )
                .await;
            }
        }
    } else {
        let _ = TICKET_MODE_THREAD;
        return Ok(());
    };
    let type_line = ticket_type
        .map(|item| format!("\n種別: {}", item.name))
        .unwrap_or_default();
    let embed = CreateEmbed::new()
        .title("チケットルーム")
        .description(format!(
            "お問い合わせ内容を送信してください。下のパネルでルームを閉じる・再開・削除できます。{type_line}"
        ))
        .color(0xFFFFFF);
    let _ = room_id
        .send_message(
            ctx,
            CreateMessage::new()
                .embed(embed)
                .components(ticket_room_view(room_id.get() as i64, false, true)),
        )
        .await;
    super::followup_component(
        ctx,
        interaction,
        &format!("チケットを作成しました: <#{room_id}>"),
        true,
    )
    .await
}

/// ルーム操作（close / reopen / delete / assign）。
pub async fn handle_ticket_room_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    action: &str,
    room_id: i64,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let room = ChannelId::new(room_id as u64);
    let settings = ticket_settings(data, guild_id.get() as i64);
    let (owner_id, is_thread) = ticket_room_owner(ctx, room).await;
    if !member_can_operate_ticket(ctx, guild_id, interaction.user.id, &settings, owner_id) {
        return super::respond_ephemeral(
            ctx,
            interaction,
            "このチケットを操作する権限がありません。",
        )
        .await;
    }
    match action {
        "assign" => {
            let current = settings
                .assignments
                .iter()
                .find(|(key, _)| key == &room_id.to_string())
                .map(|(_, value)| *value);
            let note = match current {
                Some(id) => format!("現在の担当: <@{id}>"),
                None => "担当は未設定です。".to_string(),
            };
            interaction
                .create_response(
                    ctx,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content(format!("{note}\n担当にするメンバーを選んでください。"))
                            .components(vec![CreateActionRow::SelectMenu(
                                CreateSelectMenu::new(
                                    format!("support_ticket:assign_pick:{room_id}"),
                                    CreateSelectMenuKind::User {
                                        default_users: None,
                                    },
                                )
                                .placeholder("担当にするメンバー")
                                .min_values(1)
                                .max_values(1),
                            )])
                            .ephemeral(true),
                    ),
                )
                .await?;
            Ok(())
        }
        "close" => {
            super::defer_component(ctx, interaction, true).await?;
            let closed_ok = if is_thread {
                room.edit_thread(ctx, serenity::EditThread::new().archived(true).locked(true))
                    .await
                    .is_ok()
            } else {
                close_channel_overwrites(ctx, room).await
            };
            if !closed_ok {
                return super::followup_component(
                    ctx,
                    interaction,
                    "チケットを閉じられませんでした。",
                    true,
                )
                .await;
            }
            let mut panel_message = interaction.message.clone();
            let _ = panel_message
                .edit(
                    ctx,
                    serenity::EditMessage::new().components(ticket_room_view(room_id, true, true)),
                )
                .await;
            save_ticket_transcript(ctx, data, guild_id.get() as i64, room, &settings).await;
            super::followup_component(ctx, interaction, "チケットを閉じました。", true).await?;
            if settings.delete_after > 0 {
                let http = ctx.http.clone();
                let ops = data.support_ops.clone();
                let delay = settings.delete_after as u64;
                let handle = tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
                    let _ = room.delete(&*http).await;
                    ops.ticket_delete_tasks.lock().unwrap().remove(&room.get());
                });
                data.support_ops
                    .ticket_delete_tasks
                    .lock()
                    .unwrap()
                    .insert(room.get(), handle.abort_handle());
            }
            Ok(())
        }
        "reopen" => {
            if let Some(handle) = data
                .support_ops
                .ticket_delete_tasks
                .lock()
                .unwrap()
                .remove(&room.get())
            {
                handle.abort();
            }
            super::defer_component(ctx, interaction, true).await?;
            let reopened_ok = if is_thread {
                room.edit_thread(
                    ctx,
                    serenity::EditThread::new().archived(false).locked(false),
                )
                .await
                .is_ok()
            } else {
                open_channel_overwrites(ctx, room).await
            };
            if !reopened_ok {
                return super::followup_component(
                    ctx,
                    interaction,
                    "チケットを再開できませんでした。",
                    true,
                )
                .await;
            }
            let mut panel_message = interaction.message.clone();
            let _ = panel_message
                .edit(
                    ctx,
                    serenity::EditMessage::new().components(ticket_room_view(room_id, false, true)),
                )
                .await;
            super::followup_component(ctx, interaction, "チケットを再開しました。", true).await
        }
        "delete" => {
            if let Some(handle) = data
                .support_ops
                .ticket_delete_tasks
                .lock()
                .unwrap()
                .remove(&room.get())
            {
                handle.abort();
            }
            super::defer_component(ctx, interaction, true).await?;
            save_ticket_transcript(ctx, data, guild_id.get() as i64, room, &settings).await;
            if room.delete(ctx).await.is_err() {
                return super::followup_component(
                    ctx,
                    interaction,
                    "チケットを削除できませんでした。",
                    true,
                )
                .await;
            }
            let mut settings = settings;
            let before = settings.assignments.len();
            settings
                .assignments
                .retain(|(key, _)| key != &room_id.to_string());
            if settings.assignments.len() != before {
                save_ticket_settings(data, guild_id.get() as i64, &settings);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// チャンネル型ルームの権限上書きで送信を止める/戻す。
async fn set_channel_send(ctx: &serenity::Context, room: ChannelId, allow_send: bool) -> bool {
    let channel = match room.to_channel(ctx).await {
        Ok(serenity::Channel::Guild(channel)) => channel,
        _ => return false,
    };
    let bot_id = ctx.cache.current_user().id;
    let mut ok = true;
    for overwrite in &channel.permission_overwrites {
        let is_bot = match overwrite.kind {
            serenity::PermissionOverwriteType::Member(id) => id == bot_id,
            serenity::PermissionOverwriteType::Role(id) => id.get() == channel.guild_id.get(),
            _ => false,
        };
        if is_bot {
            continue;
        }
        let mut allow = overwrite.allow;
        let mut deny = overwrite.deny;
        if allow_send {
            allow |= serenity::Permissions::SEND_MESSAGES;
            deny &= !serenity::Permissions::SEND_MESSAGES;
        } else {
            allow &= !serenity::Permissions::SEND_MESSAGES;
            deny |= serenity::Permissions::SEND_MESSAGES;
        }
        let updated = serenity::PermissionOverwrite {
            allow,
            deny,
            kind: overwrite.kind,
        };
        if room.create_permission(ctx, updated).await.is_err() {
            ok = false;
        }
    }
    ok
}

async fn close_channel_overwrites(ctx: &serenity::Context, room: ChannelId) -> bool {
    set_channel_send(ctx, room, false).await
}

async fn open_channel_overwrites(ctx: &serenity::Context, room: ChannelId) -> bool {
    set_channel_send(ctx, room, true).await
}

/// 担当ピック（support_ticket:assign_pick:<room_id>）の確定。
pub async fn handle_ticket_assign_pick(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    room_id: i64,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let values = selected_users(interaction);
    let Some(member_id) = values.first() else {
        return Ok(());
    };
    let mut settings = ticket_settings(data, guild_id.get() as i64);
    let key = room_id.to_string();
    if let Some(entry) = settings
        .assignments
        .iter_mut()
        .find(|(existing, _)| *existing == key)
    {
        entry.1 = *member_id as i64;
    } else {
        settings.assignments.push((key, *member_id as i64));
    }
    save_ticket_settings(data, guild_id.get() as i64, &settings);
    super::respond_ephemeral(
        ctx,
        interaction,
        &format!("担当を <@{member_id}> に設定しました。"),
    )
    .await?;
    let _ = ChannelId::new(room_id as u64)
        .send_message(
            ctx,
            CreateMessage::new().content(format!("担当が <@{member_id}> に設定されました。")),
        )
        .await;
    Ok(())
}

// ---------------------------------------------------------------------
// muted（core/support/muted/cog.py）
// ---------------------------------------------------------------------

/// muted の管理可否（Python 版 is_admin_role の判定部）。
fn muted_allowed(ctx: &serenity::Context, data: &Data, guild_id: GuildId, user_id: UserId) -> bool {
    let state = data.support_ops.muted_state.lock().unwrap();
    let allowed_role = state
        .admin_roles
        .iter()
        .find(|(gid, _)| *gid == guild_id.get() as i64)
        .map(|(_, role)| *role);
    drop(state);
    let guild = ctx.cache.guild(guild_id);
    let (is_admin, role_ids): (bool, Vec<i64>) = match &guild {
        Some(guild) => match guild.members.get(&user_id) {
            Some(member) => {
                let is_admin = member.roles.iter().any(|role_id| {
                    guild
                        .roles
                        .get(role_id)
                        .map(|role| {
                            role.permissions
                                .contains(serenity::Permissions::ADMINISTRATOR)
                        })
                        .unwrap_or(false)
                });
                (
                    is_admin,
                    member.roles.iter().map(|role| role.get() as i64).collect(),
                )
            }
            None => (false, Vec::new()),
        },
        None => (false, Vec::new()),
    };
    crate::logic::support::muted::is_admin_allowed(is_admin, allowed_role, &role_ids)
}

fn member_has_manage_roles(ctx: &serenity::Context, guild_id: GuildId, user_id: UserId) -> bool {
    let guild = ctx.cache.guild(guild_id);
    match &guild {
        Some(guild) => match guild.members.get(&user_id) {
            Some(member) => member.roles.iter().any(|role_id| {
                guild
                    .roles
                    .get(role_id)
                    .map(|role| {
                        role.permissions
                            .contains(serenity::Permissions::MANAGE_ROLES)
                            || role
                                .permissions
                                .contains(serenity::Permissions::ADMINISTRATOR)
                    })
                    .unwrap_or(false)
            }),
            None => false,
        },
        None => false,
    }
}

/// "Muted" ロールを取得または作成する（Python 版 get_or_create_muted_role）。
async fn get_or_create_muted_role(ctx: &serenity::Context, guild_id: GuildId) -> Option<RoleId> {
    if let Some(guild) = ctx.cache.guild(guild_id) {
        if let Some(role) = guild.roles.values().find(|role| role.name == "Muted") {
            return Some(role.id);
        }
    }
    match guild_id
        .create_role(
            ctx,
            serenity::EditRole::new()
                .name("Muted")
                .colour(serenity::Colour::new(0x546E7A)),
        )
        .await
    {
        Ok(role) => Some(role.id),
        Err(_) => None,
    }
}

fn render_muted(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    let state_lock = data.support_ops.muted_state.lock().unwrap();
    let admin_role = state_lock
        .admin_roles
        .iter()
        .find(|(gid, _)| *gid == state.guild_id as i64)
        .map(|(_, role)| *role);
    let active: Vec<String> = state_lock
        .tasks
        .iter()
        .filter(|((gid, _), _)| *gid == state.guild_id as i64)
        .map(|((_, uid), _)| format!("<@{uid}>"))
        .collect();
    drop(state_lock);
    let description = with_notice(
        state.notice.as_deref(),
        format!(
            "管理ロール: {}\nミュート中: {}\n\n「権限同期」「非表示切替」は一度実行すると確定します。対象と分数を指定する個別ミュートは下のユーザー選択＋「ミュート実行」から行えます。",
            admin_role
                .map(|id| format!("<@&{id}>"))
                .unwrap_or_else(|| "未設定".to_string()),
            if active.is_empty() {
                "なし".to_string()
            } else {
                active.join(", ")
            }
        ),
    );
    let op_options = vec![
        CreateSelectMenuOption::new("権限同期", "link").description("全チャンネルを発言不可に設定"),
        CreateSelectMenuOption::new("非表示切替", "hide_toggle")
            .description("全チャンネルの表示/非表示を反転"),
    ];
    let rows = vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::Muted, "op"),
                CreateSelectMenuKind::String {
                    options: op_options,
                },
            )
            .placeholder("操作を選択（一度選択すると実行します）"),
        ),
        role_select_row(
            cid(ScreenKind::Muted, "admin_role"),
            "管理ロールを選択（ロールの管理権限が必要）",
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::Muted, "target"),
                CreateSelectMenuKind::User {
                    default_users: None,
                },
            )
            .placeholder("ミュートするメンバーを選択")
            .min_values(1)
            .max_values(1),
        ),
        channel_select(
            cid(ScreenKind::Muted, "isolation"),
            "隔離チャンネルを選択（任意）",
            None,
        ),
        CreateActionRow::Buttons(vec![
            button(
                ScreenKind::Muted,
                "mute",
                "ミュート実行（分数を指定）",
                ButtonStyle::Danger,
            ),
            button(
                ScreenKind::Muted,
                "isolate",
                "隔離を適用",
                ButtonStyle::Secondary,
            ),
        ]),
    ];
    (
        CreateEmbed::new()
            .title("Muted システム設定")
            .description(description)
            .color(0xFFFFFF),
        rows,
    )
}

async fn muted_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    let guild_id = GuildId::new(state.guild_id);
    let denied = "管理ロールが設定されていないか、権限がありません。管理者による `/support` のパネルから「Muted」 の設定が必要です。";
    match action {
        "admin_role" => {
            if !member_has_manage_roles(ctx, guild_id, interaction.user.id) {
                return super::respond_ephemeral(ctx, interaction, "権限が不足しています。").await;
            }
            let values = selected_roles(interaction);
            let Some(role_id) = values.first() else {
                return Ok(());
            };
            {
                let mut muted_state = data.support_ops.muted_state.lock().unwrap();
                let gid = state.guild_id as i64;
                match muted_state
                    .admin_roles
                    .iter_mut()
                    .find(|(existing, _)| *existing == gid)
                {
                    Some(slot) => slot.1 = *role_id as i64,
                    None => muted_state.admin_roles.push((gid, *role_id as i64)),
                }
            }
            data.support_ops.save_muted_guild(state.guild_id as i64);
            state.notice = Some(format!("管理ロールを <@&{role_id}> に設定しました。"));
            return rerender(ctx, data, interaction, state).await;
        }
        "target" => {
            let values = selected_users(interaction);
            if let Some(id) = values.first() {
                state.fields.insert("target".to_string(), id.to_string());
            }
            return rerender(ctx, data, interaction, state).await;
        }
        "isolation" => {
            let values = selected_channels(interaction);
            if let Some(id) = values.first() {
                state.fields.insert("isolation".to_string(), id.to_string());
            }
            return rerender(ctx, data, interaction, state).await;
        }
        _ => {}
    }
    if !muted_allowed(ctx, data, guild_id, interaction.user.id) {
        return super::respond_ephemeral(ctx, interaction, denied).await;
    }
    match action {
        "op" => {
            let values = selected_strings(interaction);
            let Some(op) = values.first().map(|v| v.as_str()) else {
                return Ok(());
            };
            super::defer_component(ctx, interaction, true).await?;
            let Some(role_id) = get_or_create_muted_role(ctx, guild_id).await else {
                return super::followup_component(
                    ctx,
                    interaction,
                    "Muted ロールを用意できませんでした。",
                    true,
                )
                .await;
            };
            let channels: Vec<(ChannelId, ChannelType)> = match ctx.cache.guild(guild_id) {
                Some(guild) => guild
                    .channels
                    .values()
                    .map(|channel| (channel.id, channel.kind))
                    .collect(),
                None => Vec::new(),
            };
            if op == "link" {
                let (mut success, mut error) = (0, 0);
                for (channel_id, _) in &channels {
                    let overwrite = serenity::PermissionOverwrite {
                        allow: serenity::Permissions::empty(),
                        deny: serenity::Permissions::SEND_MESSAGES
                            | serenity::Permissions::ADD_REACTIONS
                            | serenity::Permissions::CONNECT,
                        kind: serenity::PermissionOverwriteType::Role(role_id),
                    };
                    if channel_id.create_permission(ctx, overwrite).await.is_ok() {
                        success += 1;
                    } else {
                        error += 1;
                    }
                }
                return super::followup_component(
                    ctx,
                    interaction,
                    &format!("同期完了 (成功: {success} / 失敗: {error})"),
                    true,
                )
                .await;
            }
            // hide_toggle: 最初のテキストチャンネルの状態で反転を決める。
            let text_channels: Vec<ChannelId> = channels
                .iter()
                .filter(|(_, kind)| *kind == ChannelType::Text)
                .map(|(id, _)| *id)
                .collect();
            let Some(first) = text_channels.first().copied() else {
                return super::followup_component(
                    ctx,
                    interaction,
                    "対象のテキストチャンネルがありません。",
                    true,
                )
                .await;
            };
            let is_hidden = match first.to_channel(ctx).await {
                Ok(serenity::Channel::Guild(channel)) => channel
                    .permission_overwrites
                    .iter()
                    .find(|ow| ow.kind == serenity::PermissionOverwriteType::Role(role_id))
                    .map(|ow| ow.deny.contains(serenity::Permissions::VIEW_CHANNEL))
                    .unwrap_or(false),
                _ => false,
            };
            for channel_id in &text_channels {
                let overwrite = if is_hidden {
                    // クリア相当: 上書き自体を削除する。
                    let _ = channel_id
                        .delete_permission(ctx, serenity::PermissionOverwriteType::Role(role_id))
                        .await;
                    continue;
                } else {
                    serenity::PermissionOverwrite {
                        allow: serenity::Permissions::empty(),
                        deny: serenity::Permissions::VIEW_CHANNEL
                            | serenity::Permissions::SEND_MESSAGES,
                        kind: serenity::PermissionOverwriteType::Role(role_id),
                    }
                };
                let _ = channel_id.create_permission(ctx, overwrite).await;
            }
            super::followup_component(
                ctx,
                interaction,
                if is_hidden {
                    "非表示設定を解除しました。"
                } else {
                    "全てのチャンネルを非表示にしました。"
                },
                true,
            )
            .await
        }
        "mute" => {
            let Some(target) = state.fields.get("target").cloned() else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先にミュートするメンバーを選択してください。",
                )
                .await;
            };
            let modal =
                CreateModal::new("support2m:muted:mute", "ミュートの分数").components(vec![
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "分数", "minutes")
                            .required(true)
                            .max_length(6)
                            .placeholder("例: 10"),
                    ),
                ]);
            state.fields.insert("mute_target".to_string(), target);
            save_state(data, interaction.message.id.get(), state.clone());
            interaction
                .create_response(ctx, CreateInteractionResponse::Modal(modal))
                .await?;
            Ok(())
        }
        "isolate" => {
            let Some(isolation) = state
                .fields
                .get("isolation")
                .and_then(|v| v.parse::<u64>().ok())
            else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先に隔離チャンネルを選択してください。",
                )
                .await;
            };
            super::defer_component(ctx, interaction, true).await?;
            let Some(role_id) = get_or_create_muted_role(ctx, guild_id).await else {
                return super::followup_component(
                    ctx,
                    interaction,
                    "Muted ロールを用意できませんでした。",
                    true,
                )
                .await;
            };
            let channels: Vec<ChannelId> = match ctx.cache.guild(guild_id) {
                Some(guild) => guild
                    .channels
                    .values()
                    .filter(|channel| channel.kind == ChannelType::Text)
                    .map(|channel| channel.id)
                    .collect(),
                None => Vec::new(),
            };
            for channel_id in channels {
                let is_target = channel_id.get() == isolation;
                let overwrite = serenity::PermissionOverwrite {
                    allow: if is_target {
                        serenity::Permissions::VIEW_CHANNEL | serenity::Permissions::SEND_MESSAGES
                    } else {
                        serenity::Permissions::empty()
                    },
                    deny: if is_target {
                        serenity::Permissions::empty()
                    } else {
                        serenity::Permissions::VIEW_CHANNEL | serenity::Permissions::SEND_MESSAGES
                    },
                    kind: serenity::PermissionOverwriteType::Role(role_id),
                };
                let _ = channel_id.create_permission(ctx, overwrite).await;
            }
            super::followup_component(
                ctx,
                interaction,
                &format!("<#{isolation}> 以外を非表示にしました。"),
                true,
            )
            .await
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// globalchat（core/support/globalchat/）
// ---------------------------------------------------------------------

pub fn globalchat_settings(
    data: &Data,
    guild_id: i64,
) -> crate::logic::support::globalchat::GlobalChatSettings {
    use crate::logic::support::globalchat::{GlobalChatSettings, RawScalar, SECTION};
    let section = data.guild_settings.get_raw_section(guild_id, SECTION);
    let scalars = |key: &str| -> Vec<RawScalar> {
        match section.get(key) {
            Some(CommonJson::Arr(items)) => items
                .iter()
                .map(|item| match item {
                    CommonJson::Str(s) => RawScalar::Str(s.clone()),
                    CommonJson::Int(n) => RawScalar::Int(*n),
                    CommonJson::Bool(b) => RawScalar::Bool(*b),
                    _ => RawScalar::Other,
                })
                .collect(),
            _ => Vec::new(),
        }
    };
    GlobalChatSettings::from_raw(
        &scalars("ng_words"),
        &scalars("blocked_users"),
        &scalars("blocked_guilds"),
    )
}

fn render_globalchat(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    let channel_id = state
        .fields
        .get("channel_id")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let connected = data
        .support_ops
        .globalchat
        .lock()
        .unwrap()
        .channels
        .contains(&channel_id);
    let settings = globalchat_settings(data, state.guild_id as i64);
    let mut description =
        "つないだチャンネルの発言が、ほかのサーバーのつないだチャンネルにも届きます。".to_string();
    if let Some(notice) = &state.notice {
        description = format!("{notice}\n\n{description}");
    }
    let mut embed = CreateEmbed::new()
        .title("🌐 グローバルチャット")
        .description(description)
        .color(0xFFFFFF);
    embed = embed.field(
        format!("<#{channel_id}>"),
        if connected {
            "つないでいます"
        } else {
            "つないでいません"
        },
        false,
    );
    embed = embed.field(
        "荒らし対策",
        format!(
            "NG ワード: 既定 + {} 件／ブロック: ユーザー {} 人・サーバー {} 件／連投: 10 秒に 5 件まで",
            settings.ng_words.len(),
            settings.blocked_users.len(),
            settings.blocked_guilds.len()
        ),
        false,
    );
    let rows = vec![
        CreateActionRow::Buttons(vec![button(
            ScreenKind::GlobalChat,
            "toggle",
            if connected {
                "このチャンネルを外す"
            } else {
                "このチャンネルをつなぐ"
            },
            if connected {
                ButtonStyle::Danger
            } else {
                ButtonStyle::Success
            },
        )]),
        CreateActionRow::Buttons(vec![button(
            ScreenKind::GlobalChat,
            "moderation",
            "荒らし対策（NG ワード・ブロック）",
            ButtonStyle::Secondary,
        )]),
    ];
    (embed, rows)
}

async fn globalchat_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    use crate::logic::support::emojis::SUCCESS;
    match action {
        "toggle" => {
            let channel_id = state
                .fields
                .get("channel_id")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            let connected = {
                let mut store = data.support_ops.globalchat.lock().unwrap();
                let channel_key = channel_id as i64;
                if store.channels.contains(&channel_key) {
                    store.set_connection(channel_key, false);
                    false
                } else {
                    store.set_connection(channel_key, true);
                    true
                }
            };
            state.notice = Some(if connected {
                format!("{SUCCESS} このチャンネルをグローバルチャットにつなぎました。")
            } else {
                format!("{SUCCESS} このチャンネルをグローバルチャットから外しました。")
            });
            rerender(ctx, data, interaction, state).await
        }
        "moderation" => {
            let modal = globalchat_moderation_modal(data, state.guild_id as i64);
            interaction
                .create_response(ctx, CreateInteractionResponse::Modal(modal))
                .await?;
            Ok(())
        }
        _ => Ok(()),
    }
}

/// グローバルチャット荒らし対策モーダル（globalchat_action の
/// moderation 分岐と dispatch 経由で共用）。
pub fn globalchat_moderation_modal(data: &Data, guild_id: i64) -> CreateModal {
    let settings = globalchat_settings(data, guild_id);
    CreateModal::new(
        "support2m:globalchat:moderation",
        "グローバルチャットの荒らし対策",
    )
    .components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Paragraph,
                "NG ワード（改行かカンマ区切り。既定の一覧に追加）",
                "ng_words",
            )
            .required(false)
            .max_length(2000)
            .value(settings.ng_words.join("\n")),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Paragraph,
                "ブロックするユーザー ID",
                "blocked_users",
            )
            .required(false)
            .max_length(2000)
            .value(
                settings
                    .blocked_users
                    .iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Paragraph,
                "ブロックするサーバー ID",
                "blocked_guilds",
            )
            .required(false)
            .max_length(2000)
            .value(
                settings
                    .blocked_guilds
                    .iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        ),
    ])
}

/// /support の「globalchat_mod」入口: 設定画面ではなくモーダルを直接開く
/// （元: show_globalchat_moderation）。
pub async fn open_globalchat_moderation(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
    let mut state = ScreenState::new(interaction.user.id.get(), guild_id, ScreenKind::GlobalChat);
    state.fields.insert(
        "channel_id".to_string(),
        interaction.channel_id.get().to_string(),
    );
    globalchat_action(ctx, data, interaction, &mut state, "moderation").await
}

// ---------------------------------------------------------------------
// bot_fixer（core/support/bot_fixer.py）
// ---------------------------------------------------------------------

/// bot_fixer のアクション一覧（root ごと、(ID, ラベル)）。
/// 元: action_registry.default_registry().by_root(root) から
/// SELF_ACTION_IDS を除いたもの。Rust 側は logic の各ビルダーと
/// 正リストから組み立てる。
/// command_control の設定を bot_fixer の同形型へ写す。
fn to_fixer_settings(
    settings: &crate::logic::support::command_control::CommandControlSettings,
) -> crate::logic::support::bot_fixer::CommandControlSettings {
    crate::logic::support::bot_fixer::CommandControlSettings {
        mode: settings.mode.clone(),
        actions: settings.actions.clone(),
        rates: settings
            .rates
            .iter()
            .map(|(action, rule)| {
                (
                    action.clone(),
                    crate::logic::support::bot_fixer::RateRule {
                        count: rule.count,
                        window_seconds: rule.window_seconds,
                    },
                )
            })
            .collect(),
    }
}

/// to_fixer_settings の逆変換。
fn from_fixer_settings(
    settings: &crate::logic::support::bot_fixer::CommandControlSettings,
) -> crate::logic::support::command_control::CommandControlSettings {
    crate::logic::support::command_control::CommandControlSettings {
        mode: settings.mode.clone(),
        actions: settings.actions.clone(),
        rates: settings
            .rates
            .iter()
            .map(|(action, rule)| {
                (
                    action.clone(),
                    crate::logic::support::command_control::RateRule {
                        count: rule.count,
                        window_seconds: rule.window_seconds,
                    },
                )
            })
            .collect(),
    }
}

/// bot_fixer の RateRule へ写す（rate_minutes_default 用）。
fn to_fixer_rule(
    rule: crate::logic::support::command_control::RateRule,
) -> crate::logic::support::bot_fixer::RateRule {
    crate::logic::support::bot_fixer::RateRule {
        count: rule.count,
        window_seconds: rule.window_seconds,
    }
}

/// command_control 設定を guard 経由で保存する。
fn save_command_settings(
    data: &Data,
    guild_id: i64,
    settings: &crate::logic::support::command_control::CommandControlSettings,
) {
    let rates = CommonJson::Obj(
        settings
            .rates
            .iter()
            .map(|(action, rule)| {
                (
                    action.clone(),
                    CommonJson::Obj(vec![
                        ("count".to_string(), CommonJson::Int(rule.count)),
                        (
                            "window_seconds".to_string(),
                            CommonJson::Int(rule.window_seconds),
                        ),
                    ]),
                )
            })
            .collect(),
    );
    super::guard::save_settings(
        data,
        guild_id,
        &[
            (
                "mode".to_string(),
                Some(CommonJson::Str(settings.mode.clone())),
            ),
            (
                "actions".to_string(),
                Some(CommonJson::Arr(
                    settings
                        .actions
                        .iter()
                        .map(|action| CommonJson::Str(action.clone()))
                        .collect(),
                )),
            ),
            ("rates".to_string(), Some(rates)),
        ],
    );
}

pub fn fixer_actions(root: &str) -> Vec<(String, String)> {
    use crate::logic::support::command_control::SELF_ACTION_IDS;
    let mut out: Vec<(String, String)> = Vec::new();
    match root {
        "general" => {
            for (_, items) in crate::logic::general::common::GENERAL_ACTIONS {
                for (label, value) in *items {
                    out.push((format!("general:{value}"), label.to_string()));
                }
            }
        }
        "vc" => {
            if let Ok(specs) = crate::logic::general::action_registry::build_vc_actions() {
                for spec in specs {
                    out.push((spec.id.clone(), spec.label.clone()));
                }
            }
        }
        "game" => {
            let games: Vec<(&str, &str)> = crate::features::game::hub_guides::GAME_ORDER
                .iter()
                .map(|id| {
                    let name = crate::features::game::hub_guides::guide(id)
                        .map(|guide| guide.name)
                        .unwrap_or(id);
                    (*id, name)
                })
                .collect();
            if let Ok(specs) = crate::logic::general::action_registry::build_game_actions(&games) {
                for spec in specs {
                    out.push((spec.id.clone(), spec.label.clone()));
                }
            }
        }
        "support" => {
            for (label, value) in crate::logic::support::common::SUPPORT_ACTIONS {
                out.push((format!("support:{value}"), label.to_string()));
            }
        }
        "help" => {
            if let Ok(specs) = crate::logic::general::action_registry::build_help_actions() {
                for spec in specs {
                    out.push((spec.id.clone(), spec.label.clone()));
                }
            }
        }
        _ => {}
    }
    out.retain(|(id, _)| !SELF_ACTION_IDS.contains(&id.as_str()));
    out
}

fn fixer_label(action_id: &str) -> Option<String> {
    let (root, _) = action_id.split_once(':')?;
    fixer_actions(root)
        .into_iter()
        .find(|(id, _)| id == action_id)
        .map(|(_, label)| label)
}

pub fn bot_control_settings(
    data: &Data,
    guild_id: i64,
) -> Vec<(String, crate::logic::support::bot_control::BotControlEntry)> {
    use crate::logic::support::bot_control::{normalize_settings, BOT_CONTROL_SECTION};
    let section = data
        .guild_settings
        .get_raw_section(guild_id, BOT_CONTROL_SECTION);
    let converted = super::ops_state::to_bot_control(&section);
    normalize_settings(&converted)
}

fn save_bot_control_entry(
    data: &Data,
    guild_id: i64,
    bot_id: &str,
    entry: Option<&crate::logic::support::bot_control::BotControlEntry>,
) {
    use crate::logic::support::bot_control::BOT_CONTROL_SECTION;
    use crate::logic::support::common::Json as BotJson;
    let value = entry.map(|entry| {
        let rate = match &entry.rate {
            Some(rule) => BotJson::Obj(vec![
                ("count".to_string(), BotJson::Int(rule.count)),
                (
                    "window_seconds".to_string(),
                    BotJson::Int(rule.window_seconds),
                ),
            ]),
            None => BotJson::Null,
        };
        super::ops_state::from_bot_control(&BotJson::Obj(vec![
            (
                "allowed_channel_ids".to_string(),
                BotJson::Arr(
                    entry
                        .allowed_channel_ids
                        .iter()
                        .map(|id| BotJson::Int(*id))
                        .collect(),
                ),
            ),
            ("rate".to_string(), rate),
        ]))
    });
    save_section(
        data,
        guild_id,
        BOT_CONTROL_SECTION,
        &[(bot_id.to_string(), value)],
    );
}

fn render_bot_fixer(
    ctx: &serenity::Context,
    data: &Data,
    state: &ScreenState,
) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::bot_fixer::{
        action_option_description, bot_status_text, mode_button_label, page_window,
        purpose_button_label, status_text, MODES, PAGE_SIZE,
    };
    let guild_id = state.guild_id as i64;
    let area = state
        .fields
        .get("area")
        .map(|v| v.as_str())
        .unwrap_or("command");
    let area_row = CreateActionRow::Buttons(vec![
        CreateButton::new(cid(ScreenKind::BotFixer, "area:command"))
            .label(if area == "command" {
                "コマンド制限（現在）"
            } else {
                "コマンド制限"
            })
            .style(ButtonStyle::Secondary),
        CreateButton::new(cid(ScreenKind::BotFixer, "area:bot"))
            .label(if area == "bot" {
                "他ボット制限（現在）"
            } else {
                "他ボット制限"
            })
            .style(ButtonStyle::Secondary),
    ]);
    if area == "bot" {
        let settings: Vec<(String, crate::logic::support::bot_fixer::BotControlEntry)> =
            bot_control_settings(data, guild_id)
                .iter()
                .map(|(id, entry)| {
                    (
                        id.clone(),
                        crate::logic::support::bot_fixer::BotControlEntry {
                            allowed_channel_ids: entry
                                .allowed_channel_ids
                                .iter()
                                .map(|id| *id as u64)
                                .collect(),
                            rate: entry.rate.map(|rule| {
                                crate::logic::support::bot_fixer::RateRule {
                                    count: rule.count,
                                    window_seconds: rule.window_seconds,
                                }
                            }),
                        },
                    )
                })
                .collect();
        let target = state
            .fields
            .get("bot_target")
            .and_then(|v| v.parse::<u64>().ok());
        let text = bot_status_text(
            &settings,
            &|id: &str| {
                id.parse::<u64>()
                    .ok()
                    .and_then(|uid| ctx.cache.user(UserId::new(uid)))
                    .map(|user| user.name.clone())
            },
            target,
        );
        let mut rows = vec![
            area_row,
            CreateActionRow::SelectMenu(
                CreateSelectMenu::new(
                    cid(ScreenKind::BotFixer, "bot_user"),
                    CreateSelectMenuKind::User {
                        default_users: None,
                    },
                )
                .placeholder("対象のボットを選択")
                .min_values(1)
                .max_values(1),
            ),
        ];
        if target.is_some() {
            rows.push(CreateActionRow::SelectMenu(
                CreateSelectMenu::new(
                    cid(ScreenKind::BotFixer, "bot_channels"),
                    CreateSelectMenuKind::Channel {
                        channel_types: Some(vec![ChannelType::Text]),
                        default_channels: None,
                    },
                )
                .placeholder("許可するチャンネルを選択")
                .min_values(0)
                .max_values(10),
            ));
            let mut buttons = vec![button(
                ScreenKind::BotFixer,
                "bot_rate",
                "レート制限を設定",
                ButtonStyle::Secondary,
            )];
            if settings
                .iter()
                .any(|(id, _)| id == &target.unwrap().to_string())
            {
                buttons.push(button(
                    ScreenKind::BotFixer,
                    "bot_remove",
                    "対象から外す",
                    ButtonStyle::Danger,
                ));
            }
            rows.push(CreateActionRow::Buttons(buttons));
        }
        let description = format!(
            "## BOT fixer\n### 他ボット制限\n\n{}",
            with_notice(state.notice.as_deref(), text)
        );
        return (
            CreateEmbed::new().description(description).color(0xE74C3C),
            rows,
        );
    }
    let settings = super::guard::load_settings(data, guild_id);
    let root = state
        .fields
        .get("root")
        .map(|v| v.as_str())
        .unwrap_or("general");
    let purpose = state
        .fields
        .get("purpose")
        .map(|v| v.as_str())
        .unwrap_or("list");
    let page = state
        .fields
        .get("page")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let specs = fixer_actions(root);
    let (page, pages, start, end) = page_window(specs.len(), page);
    let page_specs = &specs[start..end];
    let mode_row = CreateActionRow::Buttons(
        MODES
            .iter()
            .map(|mode| {
                let (label, _active) = mode_button_label(mode, &settings.mode);
                CreateButton::new(cid(ScreenKind::BotFixer, &format!("mode:{mode}")))
                    .label(label)
                    .style(ButtonStyle::Secondary)
            })
            .collect(),
    );
    let root_options: Vec<CreateSelectMenuOption> =
        crate::logic::general::action_registry::ROOT_ORDER
            .iter()
            .map(|root_name| {
                let label = crate::logic::general::action_registry::root_label(root_name)
                    .unwrap_or(root_name);
                let mut option = CreateSelectMenuOption::new(label, *root_name);
                if *root_name == root {
                    option = option.default_selection(true);
                }
                option
            })
            .collect();
    let action_options: Vec<CreateSelectMenuOption> = if page_specs.is_empty() {
        vec![CreateSelectMenuOption::new(
            "（アクションがありません）",
            "none",
        )]
    } else {
        page_specs
            .iter()
            .map(|(id, label)| {
                CreateSelectMenuOption::new(
                    crate::logic::support::server_assist::truncate_chars(label, 100),
                    id.clone(),
                )
                .description(crate::logic::support::server_assist::truncate_chars(
                    &action_option_description(purpose, &to_fixer_settings(&settings), id, ""),
                    100,
                ))
            })
            .collect()
    };
    let _ = PAGE_SIZE;
    let rows = vec![
        area_row,
        mode_row,
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::BotFixer, "root"),
                CreateSelectMenuKind::String {
                    options: root_options,
                },
            )
            .placeholder("対象の画面を選択"),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::BotFixer, "action"),
                CreateSelectMenuKind::String {
                    options: action_options,
                },
            )
            .placeholder(crate::logic::support::bot_fixer::action_select_placeholder(
                purpose,
            )),
        ),
        CreateActionRow::Buttons(vec![
            CreateButton::new(cid(ScreenKind::BotFixer, "page:-1"))
                .label("前へ")
                .style(ButtonStyle::Secondary)
                .disabled(page <= 0),
            CreateButton::new(cid(ScreenKind::BotFixer, "page:1"))
                .label("次へ")
                .style(ButtonStyle::Secondary)
                .disabled(page >= pages - 1),
            CreateButton::new(cid(ScreenKind::BotFixer, "purpose"))
                .label(purpose_button_label(purpose))
                .style(ButtonStyle::Secondary),
        ]),
    ];
    let description = format!(
        "## BOT fixer\n### コマンド制限\n\n{}",
        status_text(&to_fixer_settings(&settings), &|id: &str| fixer_label(id))
    );
    let description = match &state.notice {
        Some(notice) => format!("{notice}\n\n{description}"),
        None => description,
    };
    (
        CreateEmbed::new().description(description).color(0xE74C3C),
        rows,
    )
}

async fn bot_fixer_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    use crate::logic::support::bot_fixer::toggle_action;
    let guild_id = state.guild_id as i64;
    if let Some(area) = action.strip_prefix("area:") {
        state.fields.insert("area".to_string(), area.to_string());
        state.notice = None;
        return rerender(ctx, data, interaction, state).await;
    }
    if let Some(mode) = action.strip_prefix("mode:") {
        let mut settings = super::guard::load_settings(data, guild_id);
        settings.mode = mode.to_string();
        save_command_settings(data, guild_id, &settings);
        state.notice = Some(format!(
            "モードを「{}」に変更しました。",
            crate::logic::support::bot_fixer::mode_label(mode).unwrap_or(mode)
        ));
        return rerender(ctx, data, interaction, state).await;
    }
    if let Some(delta) = action.strip_prefix("page:") {
        let page = state
            .fields
            .get("page")
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0);
        let delta: i64 = delta.parse().unwrap_or(0);
        state
            .fields
            .insert("page".to_string(), (page + delta).max(0).to_string());
        return rerender(ctx, data, interaction, state).await;
    }
    match action {
        "root" => {
            let values = selected_strings(interaction);
            if let Some(root) = values.first() {
                state.fields.insert("root".to_string(), root.clone());
                state.fields.insert("page".to_string(), "0".to_string());
            }
            rerender(ctx, data, interaction, state).await
        }
        "purpose" => {
            let current = state
                .fields
                .get("purpose")
                .map(|v| v.as_str())
                .unwrap_or("list");
            state.fields.insert(
                "purpose".to_string(),
                if current == "rate" { "list" } else { "rate" }.to_string(),
            );
            rerender(ctx, data, interaction, state).await
        }
        "action" => {
            let values = selected_strings(interaction);
            let Some(action_id) = values.first().cloned() else {
                return Ok(());
            };
            if action_id == "none" {
                return super::respond_ephemeral(ctx, interaction, "対象がありません。").await;
            }
            let purpose = state
                .fields
                .get("purpose")
                .map(|v| v.as_str())
                .unwrap_or("list");
            if purpose == "rate" {
                let settings = super::guard::load_settings(data, guild_id);
                let current = settings.rate_of(&action_id);
                let modal =
                    CreateModal::new(format!("support2m:botfixer:rate:{action_id}"), "レート制限")
                        .components(vec![
                            CreateActionRow::InputText(
                                CreateInputText::new(
                                    InputTextStyle::Short,
                                    "回数（空欄で解除）",
                                    "count",
                                )
                                .required(false)
                                .max_length(5)
                                .value(
                                    current
                                        .map(|rule| rule.count.to_string())
                                        .unwrap_or_default(),
                                ),
                            ),
                            CreateActionRow::InputText(
                                CreateInputText::new(
                                    InputTextStyle::Short,
                                    "期間（分）",
                                    "minutes",
                                )
                                .required(false)
                                .max_length(6)
                                .value(
                                    current
                                        .map(|rule| {
                                            crate::logic::support::bot_fixer::rate_minutes_default(
                                                &to_fixer_rule(rule),
                                            )
                                            .to_string()
                                        })
                                        .unwrap_or_default(),
                                ),
                            ),
                        ]);
                interaction
                    .create_response(ctx, CreateInteractionResponse::Modal(modal))
                    .await?;
                return Ok(());
            }
            let loaded = super::guard::load_settings(data, guild_id);
            let mut settings = to_fixer_settings(&loaded);
            let (_added, notice) =
                toggle_action(&mut settings, &action_id, &|id: &str| fixer_label(id));
            save_command_settings(data, guild_id, &from_fixer_settings(&settings));
            state.notice = Some(notice);
            rerender(ctx, data, interaction, state).await
        }
        "bot_user" => {
            let values = selected_users(interaction);
            if let Some(id) = values.first() {
                state
                    .fields
                    .insert("bot_target".to_string(), id.to_string());
            }
            rerender(ctx, data, interaction, state).await
        }
        "bot_channels" => {
            let Some(target) = state.fields.get("bot_target").cloned() else {
                return Ok(());
            };
            let channels: Vec<i64> = selected_channels(interaction)
                .iter()
                .map(|id| *id as i64)
                .collect();
            let settings = bot_control_settings(data, guild_id);
            let existing = settings
                .iter()
                .find(|(id, _)| *id == target)
                .map(|(_, entry)| entry.clone());
            let entry = crate::logic::support::bot_control::BotControlEntry {
                allowed_channel_ids: channels,
                rate: existing.and_then(|entry| entry.rate),
            };
            save_bot_control_entry(data, guild_id, &target, Some(&entry));
            state.notice = Some("許可チャンネルを更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "bot_rate" => {
            let Some(target) = state.fields.get("bot_target").cloned() else {
                return Ok(());
            };
            let settings = bot_control_settings(data, guild_id);
            let current = settings
                .iter()
                .find(|(id, _)| *id == target)
                .and_then(|(_, entry)| entry.rate);
            let modal = CreateModal::new("support2m:botfixer:bot_rate", "ボットのレート制限")
                .components(vec![
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "回数（空欄で解除）", "count")
                            .required(false)
                            .max_length(5)
                            .value(
                                current
                                    .map(|rule| rule.count.to_string())
                                    .unwrap_or_default(),
                            ),
                    ),
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "期間（分）", "minutes")
                            .required(false)
                            .max_length(6)
                            .value(
                                current
                                    .map(|rule| {
                                        crate::logic::support::bot_fixer::rate_minutes_default(
                                            &to_fixer_rule(rule),
                                        )
                                        .to_string()
                                    })
                                    .unwrap_or_default(),
                            ),
                    ),
                ]);
            interaction
                .create_response(ctx, CreateInteractionResponse::Modal(modal))
                .await?;
            Ok(())
        }
        "bot_remove" => {
            let Some(target) = state.fields.get("bot_target").cloned() else {
                return Ok(());
            };
            save_bot_control_entry(data, guild_id, &target, None);
            state.notice = Some("対象から外しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// quest（core/support/quest.py）
// ---------------------------------------------------------------------

pub fn quest_settings(data: &Data, guild_id: i64) -> crate::logic::support::quest::QuestSettings {
    quest_settings_store(&data.guild_settings, guild_id)
}

/// quest_settings の store 直接版（定期ドライバ用）。
pub fn quest_settings_store(
    store: &GuildSettingsStore,
    guild_id: i64,
) -> crate::logic::support::quest::QuestSettings {
    use crate::logic::support::quest::{get_quest_settings, QUEST_SECTION};
    let section = store.get_raw_section(guild_id, QUEST_SECTION);
    let converted = super::ops_state::to_quest(&section);
    get_quest_settings(Some(&converted))
}

pub fn save_quest_settings(
    data: &Data,
    guild_id: i64,
    settings: &crate::logic::support::quest::QuestSettings,
) {
    save_quest_settings_store(
        &data.guild_settings,
        data.monotonic_now(),
        guild_id,
        settings,
    )
}

/// save_quest_settings の store 直接版（定期ドライバ用）。
pub fn save_quest_settings_store(
    store: &GuildSettingsStore,
    now: f64,
    guild_id: i64,
    settings: &crate::logic::support::quest::QuestSettings,
) {
    use crate::logic::support::quest::QUEST_SECTION;
    save_section_store(
        store,
        now,
        guild_id,
        QUEST_SECTION,
        &[
            set("enabled", CommonJson::Bool(settings.enabled)),
            set("channel_id", opt_int(settings.channel_id)),
            set("role_id", opt_int(settings.role_id)),
            set("orbs_only", CommonJson::Bool(settings.orbs_only)),
            set("primed", CommonJson::Bool(settings.primed)),
            set(
                "seen",
                CommonJson::Arr(
                    settings
                        .seen
                        .iter()
                        .map(|id| CommonJson::Str(id.clone()))
                        .collect(),
                ),
            ),
        ],
    );
}

fn notify_text(content: impl Into<String>) -> serde_json::Value {
    serde_json::json!({ "type": 10, "content": content.into() })
}

fn notify_gallery(urls: &[&str]) -> serde_json::Value {
    let items: Vec<serde_json::Value> = urls
        .iter()
        .map(|url| serde_json::json!({ "media": { "url": url } }))
        .collect();
    serde_json::json!({ "type": 12, "items": items })
}

fn notify_link_row(label: &str, url: &str) -> serde_json::Value {
    serde_json::json!({
        "type": 1,
        "components": [{
            "type": 2,
            "style": 5,
            "label": label,
            "url": url,
        }],
    })
}

fn notify_data(children: Vec<serde_json::Value>, accent_color: u32) -> serde_json::Value {
    serde_json::json!({
        "flags": crate::shared::cv2::IS_COMPONENTS_V2,
        "components": [{
            "type": 17,
            "accent_color": accent_color,
            "components": children,
        }],
    })
}

fn notify_role_child(role_id: Option<i64>, children: &mut Vec<serde_json::Value>) {
    if let Some(role_id) = role_id {
        children.push(notify_text(format!("<@&{role_id}>")));
    }
}

/// Quest 通知メッセージ（Components V2）を組み立てる。
/// 元: QuestNotifyMessage。
pub fn quest_notification(
    item: &crate::logic::support::quest::QuestItem,
    role_id: Option<i64>,
) -> serde_json::Value {
    let mut children = Vec::new();
    notify_role_child(role_id, &mut children);
    children.push(notify_text("### 🎯 新しい Discord Quest"));

    let escaped_title = crate::logic::support::common::escape_markdown(&item.title);
    let title = crate::logic::support::server_assist::truncate_chars(&escaped_title, 200);
    let title = if title.is_empty() {
        "(タイトルなし)".to_string()
    } else {
        title
    };
    let mut lines = vec![format!("**{title}**")];
    if !item.game.is_empty() {
        lines.push(format!(
            "ゲーム: {}",
            crate::logic::support::common::escape_markdown(&item.game)
        ));
    }
    if !item.reward.is_empty() {
        lines.push(format!(
            "報酬: {}",
            crate::logic::support::common::escape_markdown(&item.reward)
        ));
    }
    if let Some(epoch) = crate::logic::support::sns::sns_epoch(item.ends_at.as_deref()) {
        lines.push(format!("期限: <t:{epoch}:f>（<t:{epoch}:R>）"));
    }
    children.push(notify_text(lines.join("\n")));

    if let Some(image) = &item.image {
        children.push(notify_gallery(&[image.as_str()]));
    }
    if !item.url.is_empty() {
        children.push(serde_json::json!({ "type": 14, "divider": true, "spacing": 1 }));
        children.push(notify_link_row("詳細を開く", &item.url));
    }
    notify_data(children, 0x5865F2)
}

/// Quest 通知を送信先へ送る（手動・ポーリング共用）。
pub async fn send_quest_item(
    ctx: &serenity::Context,
    settings: &crate::logic::support::quest::QuestSettings,
    item: &crate::logic::support::quest::QuestItem,
) -> Result<(), String> {
    let Some(channel_id) = settings.channel_id else {
        return Err("送信先が未設定、またはBotが投稿できないチャンネルです。".to_string());
    };
    if item.title.is_empty() {
        return Err("Quest名を入力してください。".to_string());
    }
    crate::shared::cv2::send_message(
        &ctx.http,
        ChannelId::new(channel_id as u64),
        &quest_notification(item, settings.role_id),
    )
    .await
    .map_err(|_| "通知メッセージの送信に失敗しました。Botの権限を確認してください。".to_string())?;
    Ok(())
}

fn render_quest(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::quest::QUEST_POLL_SECONDS;
    let settings = quest_settings(data, state.guild_id as i64);
    let description = format!(
        "状態: **{}**\n送信先: {}\nメンション: {}\n対象: {}\n取得元: Discord Quest 公式フィード\n確認間隔: 約{}分ごと",
        if settings.enabled { "オン" } else { "オフ" },
        settings
            .channel_id
            .map(|id| format!("<#{id}>"))
            .unwrap_or_else(|| "未設定".to_string()),
        settings
            .role_id
            .map(|id| format!("<@&{id}>"))
            .unwrap_or_else(|| "なし".to_string()),
        if settings.orbs_only {
            "Orbs報酬のみ"
        } else {
            "すべてのQuest"
        },
        QUEST_POLL_SECONDS / 60,
    );
    let rows = vec![
        channel_select(
            cid(ScreenKind::Quest, "channel"),
            "送信先チャンネルを選択",
            settings.channel_id,
        ),
        role_select_row(cid(ScreenKind::Quest, "role"), "メンションするロールを選択"),
        CreateActionRow::Buttons(vec![
            button(
                ScreenKind::Quest,
                "toggle",
                if settings.enabled {
                    "オフにする"
                } else {
                    "オンにする"
                },
                if settings.enabled {
                    ButtonStyle::Danger
                } else {
                    ButtonStyle::Success
                },
            ),
            button(
                ScreenKind::Quest,
                "orbs",
                if settings.orbs_only {
                    "対象: Orbs報酬のみ"
                } else {
                    "対象: すべてのQuest"
                },
                ButtonStyle::Secondary,
            ),
            button(
                ScreenKind::Quest,
                "manual",
                "手動で通知を送る",
                ButtonStyle::Primary,
            ),
        ]),
    ];
    (
        CreateEmbed::new()
            .title("🎯 Quest通知")
            .description(with_notice(
                state.notice.as_deref(),
                format!("Discord QuestとOrbs報酬の新着をチャンネルへ通知します。（管理者専用）\n\n{description}"),
            ))
            .color(0x5865F2),
        rows,
    )
}

async fn quest_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    let guild_id = state.guild_id as i64;
    let mut settings = quest_settings(data, guild_id);
    match action {
        "channel" => {
            let values = selected_channels(interaction);
            settings.channel_id = values.first().map(|id| *id as i64);
            save_quest_settings(data, guild_id, &settings);
            state.notice = Some("送信先を更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "role" => {
            let values = selected_roles(interaction);
            settings.role_id = values.first().map(|id| *id as i64);
            save_quest_settings(data, guild_id, &settings);
            state.notice = Some("メンションするロールを更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "toggle" => {
            settings.enabled = !settings.enabled;
            save_quest_settings(data, guild_id, &settings);
            state.notice = Some(
                if settings.enabled {
                    "Quest通知をオンにしました。"
                } else {
                    "Quest通知をオフにしました。"
                }
                .to_string(),
            );
            rerender(ctx, data, interaction, state).await
        }
        "orbs" => {
            settings.orbs_only = !settings.orbs_only;
            save_quest_settings(data, guild_id, &settings);
            state.notice = Some(
                if settings.orbs_only {
                    "対象を Orbs 報酬のみにしました。"
                } else {
                    "対象をすべての Quest にしました。"
                }
                .to_string(),
            );
            rerender(ctx, data, interaction, state).await
        }
        "manual" => {
            let modal = quest_manual_modal();
            interaction
                .create_response(ctx, CreateInteractionResponse::Modal(modal))
                .await?;
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Quest 手動通知モーダル（quest_action の manual 分岐と dispatch
/// 経由で共用）。
pub fn quest_manual_modal() -> CreateModal {
    CreateModal::new("support2m:quest:manual", "Questを手動で通知").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "Quest名", "title")
                .required(true)
                .max_length(100),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "報酬（任意）", "reward")
                .required(false)
                .max_length(100)
                .placeholder("例: 700 Orbs"),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "URL（任意）", "url")
                .required(false)
                .max_length(300),
        ),
    ])
}

/// quest_manual 入口: 手入力モーダルを直接開く（元: show_quest_manual）。
pub async fn open_quest_manual(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
    let mut state = ScreenState::new(interaction.user.id.get(), guild_id, ScreenKind::Quest);
    quest_action(ctx, data, interaction, &mut state, "manual").await
}

// ---------------------------------------------------------------------
// sns（core/support/sns.py）
// ---------------------------------------------------------------------

pub fn sns_settings(data: &Data, guild_id: i64) -> crate::logic::support::sns::SnsSettings {
    sns_settings_store(&data.guild_settings, guild_id)
}

/// sns_settings の store 直接版（定期ドライバ用）。
pub fn sns_settings_store(
    store: &GuildSettingsStore,
    guild_id: i64,
) -> crate::logic::support::sns::SnsSettings {
    use crate::logic::support::sns::{get_sns_settings, SNS_SECTION};
    let section = store.get_raw_section(guild_id, SNS_SECTION);
    let converted = super::ops_state::to_sns(&section);
    get_sns_settings(Some(&converted))
}

fn sns_sub_json(sub: &crate::logic::support::sns::SnsSub) -> crate::logic::support::sns::Json {
    use crate::logic::support::sns::Json as SnsJson;
    SnsJson::Obj(vec![
        ("platform".to_string(), SnsJson::Str(sub.platform.clone())),
        ("key".to_string(), SnsJson::Str(sub.key.clone())),
        ("name".to_string(), SnsJson::Str(sub.name.clone())),
        (
            "uid".to_string(),
            sub.uid.clone().map(SnsJson::Str).unwrap_or(SnsJson::Null),
        ),
        (
            "seen".to_string(),
            SnsJson::Arr(sub.seen.iter().map(|id| SnsJson::Str(id.clone())).collect()),
        ),
        (
            "error".to_string(),
            sub.error.clone().map(SnsJson::Str).unwrap_or(SnsJson::Null),
        ),
        (
            "options".to_string(),
            SnsJson::Obj(vec![
                ("prs".to_string(), SnsJson::Bool(sub.options.prs)),
                ("issues".to_string(), SnsJson::Bool(sub.options.issues)),
                ("commits".to_string(), SnsJson::Bool(sub.options.commits)),
            ]),
        ),
    ])
}

pub fn save_sns_settings(
    data: &Data,
    guild_id: i64,
    settings: &crate::logic::support::sns::SnsSettings,
) {
    save_sns_settings_store(
        &data.guild_settings,
        data.monotonic_now(),
        guild_id,
        settings,
    )
}

/// save_sns_settings の store 直接版（定期ドライバ用）。
pub fn save_sns_settings_store(
    store: &GuildSettingsStore,
    now: f64,
    guild_id: i64,
    settings: &crate::logic::support::sns::SnsSettings,
) {
    use crate::logic::support::sns::SNS_SECTION;
    save_section_store(
        store,
        now,
        guild_id,
        SNS_SECTION,
        &[
            set("enabled", CommonJson::Bool(settings.enabled)),
            set("channel_id", opt_int(settings.channel_id)),
            set("role_id", opt_int(settings.role_id)),
            set("live_role_id", opt_int(settings.live_role_id)),
            set("live_enabled", CommonJson::Bool(settings.live_enabled)),
            set(
                "uploads_enabled",
                CommonJson::Bool(settings.uploads_enabled),
            ),
            set(
                "subs",
                super::ops_state::from_sns(&crate::logic::support::sns::Json::Arr(
                    settings.subs.iter().map(sns_sub_json).collect(),
                )),
            ),
        ],
    );
}

/// SNS 通知メッセージ（Components V2）を組み立てる。
/// 元: SnsNotifyMessage。
pub fn sns_notification(
    sub: &crate::logic::support::sns::SnsSub,
    item: &crate::logic::support::sns::SnsItem,
    role_id: Option<i64>,
) -> serde_json::Value {
    let meta = crate::logic::support::sns::platform_meta(&sub.platform);
    let (emoji, color, noun, open_label) = match &meta {
        Some(meta) => (meta.emoji, meta.color, meta.noun, meta.open),
        None => ("", 0xFFFFFF, "投稿", "開く"),
    };
    let mut children = Vec::new();
    notify_role_child(role_id, &mut children);

    let escaped_name = crate::logic::support::common::escape_markdown(&sub.name);
    let mut header = if item.live && sub.platform == "youtube" {
        format!("### 🔴 {escaped_name} がライブ配信を開始しました")
    } else {
        format!("### {emoji} {escaped_name} の新着{noun}")
    };
    if let Some(epoch) = crate::logic::support::sns::sns_epoch(item.published.as_deref()) {
        header.push_str(&format!("\n-# <t:{epoch}:R>"));
    }
    children.push(notify_text(header));

    if matches!(sub.platform.as_str(), "youtube" | "github" | "rss") {
        let escaped_title = crate::logic::support::common::escape_markdown(&item.title);
        let title = crate::logic::support::server_assist::truncate_chars(&escaped_title, 200);
        let title = if title.is_empty() {
            "(タイトルなし)".to_string()
        } else {
            title
        };
        children.push(notify_text(format!("**{title}**")));
        if let Some(thumbnail) = &item.thumbnail {
            children.push(notify_gallery(&[thumbnail.as_str()]));
        }
    } else {
        let body = if item.title.is_empty() {
            "(本文なし)".to_string()
        } else {
            crate::logic::support::server_assist::truncate_chars(&item.title, 1500)
        };
        children.push(notify_text(body));
        if !item.media.is_empty() {
            let urls: Vec<&str> = item
                .media
                .iter()
                .take(10)
                .map(|media| media.url.as_str())
                .collect();
            children.push(notify_gallery(&urls));
        }
        if let Some(metrics) = crate::logic::support::sns::sns_metrics_text(item) {
            children.push(notify_text(metrics));
        }
    }

    children.push(serde_json::json!({ "type": 14, "divider": true, "spacing": 1 }));
    if !item.url.is_empty() {
        children.push(notify_link_row(open_label, &item.url));
    }
    notify_data(children, color)
}

fn render_sns(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::sns::{platform_meta, GITHUB_KINDS, SNS_MAX_SUBS};
    let settings = sns_settings(data, state.guild_id as i64);
    let platform = state.fields.get("platform").cloned();
    let live = state.fields.get("live").map(|v| v == "1").unwrap_or(false);
    let head = if live {
        "## 📡 YouTubeライブ通知\nYouTubeのライブ開始をチャンネルへ通知します。（管理者専用）"
            .to_string()
    } else if let Some(platform) = &platform {
        let meta = platform_meta(platform);
        let label = meta.as_ref().map(|m| m.label).unwrap_or(platform.as_str());
        format!("## 📡 {label}通知\n{label}の新着をチャンネルへ通知します。（管理者専用）")
    } else {
        "## 📡 SNS新着通知\nX・YouTube・GitHub・RSSの新着をチャンネルへ通知します。（管理者専用）"
            .to_string()
    };
    let status = format!(
        "状態: **{}**\n送信先: {}\nメンション: {}\nYouTube ライブ通知: {} / ライブ用メンション: {}\nYouTube 通常動画の通知: {}\n確認間隔: 約{}分ごと",
        if settings.enabled { "オン" } else { "オフ" },
        settings.channel_id.map(|id| format!("<#{id}>")).unwrap_or_else(|| "未設定".to_string()),
        settings.role_id.map(|id| format!("<@&{id}>")).unwrap_or_else(|| "なし".to_string()),
        if settings.live_enabled { "オン" } else { "オフ" },
        settings.live_role_id.map(|id| format!("<@&{id}>")).unwrap_or_else(|| "通常と同じ".to_string()),
        if settings.uploads_enabled { "オン" } else { "オフ" },
        std::env::var("SNS_POLL_SECONDS")
            .ok()
            .and_then(|value| value.parse::<i64>().ok())
            .map(|value| value.max(60))
            .unwrap_or(300)
            / 60,
    );
    let visible: Vec<&crate::logic::support::sns::SnsSub> = settings
        .subs
        .iter()
        .filter(|sub| {
            platform
                .as_deref()
                .map(|p| sub.platform == p)
                .unwrap_or(true)
        })
        .collect();
    let mut sub_lines = Vec::new();
    if visible.is_empty() {
        sub_lines.push("登録なし。".to_string());
    }
    for (index, sub) in visible.iter().enumerate() {
        let meta = platform_meta(&sub.platform);
        let emoji = meta.as_ref().map(|m| m.emoji).unwrap_or("");
        let mut line = format!("{}. {emoji} **{}**", index + 1, sub.name);
        if sub.platform == "github" {
            let kinds = GITHUB_KINDS
                .iter()
                .map(|(kind, label)| {
                    let on = match *kind {
                        "prs" => sub.options.prs,
                        "issues" => sub.options.issues,
                        _ => sub.options.commits,
                    };
                    format!("{label}: {}", if on { "オン" } else { "オフ" })
                })
                .collect::<Vec<_>>()
                .join(" / ");
            line += &format!("\n-# {kinds}");
        }
        if let Some(error) = &sub.error {
            line += &format!("\n-# <:failed:1490986584676368535> {error}");
        }
        sub_lines.push(line);
    }
    let description = format!(
        "{}\n\n{}\n\n### 登録アカウント ({}/{})\n{}",
        match &state.notice {
            Some(notice) => format!("{notice}\n\n{head}"),
            None => head,
        },
        status,
        visible.len(),
        SNS_MAX_SUBS,
        sub_lines.join("\n")
    );
    let mut rows = vec![channel_select(
        cid(ScreenKind::Sns, "channel"),
        "送信先チャンネルを選択",
        settings.channel_id,
    )];
    if live {
        rows.push(role_select_row(
            cid(ScreenKind::Sns, "live_role"),
            "ライブ用メンションのロールを選択",
        ));
        rows.push(CreateActionRow::Buttons(vec![
            button(
                ScreenKind::Sns,
                "add:youtube",
                "YouTubeを追加",
                ButtonStyle::Primary,
            ),
            button(
                ScreenKind::Sns,
                "toggle",
                if settings.enabled {
                    "オフにする"
                } else {
                    "オンにする"
                },
                ButtonStyle::Secondary,
            ),
            button(
                ScreenKind::Sns,
                "kind:live",
                if settings.live_enabled {
                    "ライブ: オン"
                } else {
                    "ライブ: オフ"
                },
                ButtonStyle::Secondary,
            ),
        ]));
    } else if let Some(platform) = &platform {
        rows.push(role_select_row(
            cid(ScreenKind::Sns, "role"),
            "メンションするロールを選択",
        ));
        if platform == "youtube" {
            rows.push(role_select_row(
                cid(ScreenKind::Sns, "live_role"),
                "ライブ用メンションのロールを選択",
            ));
        }
        let mut buttons = vec![
            button(
                ScreenKind::Sns,
                &format!("add:{platform}"),
                &format!(
                    "{}を追加",
                    platform_meta(platform)
                        .map(|m| m.label)
                        .unwrap_or(platform.as_str())
                ),
                ButtonStyle::Primary,
            ),
            button(
                ScreenKind::Sns,
                "toggle",
                if settings.enabled {
                    "オフにする"
                } else {
                    "オンにする"
                },
                ButtonStyle::Secondary,
            ),
        ];
        if platform == "youtube" {
            buttons.push(button(
                ScreenKind::Sns,
                "kind:live",
                if settings.live_enabled {
                    "ライブ: オン"
                } else {
                    "ライブ: オフ"
                },
                ButtonStyle::Secondary,
            ));
            buttons.push(button(
                ScreenKind::Sns,
                "kind:uploads",
                if settings.uploads_enabled {
                    "通常動画: オン"
                } else {
                    "通常動画: オフ"
                },
                ButtonStyle::Secondary,
            ));
        }
        rows.push(CreateActionRow::Buttons(buttons));
    } else {
        rows.push(role_select_row(
            cid(ScreenKind::Sns, "role"),
            "メンションするロールを選択",
        ));
        rows.push(role_select_row(
            cid(ScreenKind::Sns, "live_role"),
            "ライブ用メンションのロールを選択",
        ));
        rows.push(CreateActionRow::Buttons(vec![
            button(
                ScreenKind::Sns,
                "add:youtube",
                "YouTube",
                ButtonStyle::Primary,
            ),
            button(ScreenKind::Sns, "add:x", "X", ButtonStyle::Primary),
            button(
                ScreenKind::Sns,
                "add:github",
                "GitHub",
                ButtonStyle::Primary,
            ),
            button(ScreenKind::Sns, "add:rss", "RSS", ButtonStyle::Primary),
            button(
                ScreenKind::Sns,
                "toggle",
                if settings.enabled {
                    "オフにする"
                } else {
                    "オンにする"
                },
                ButtonStyle::Secondary,
            ),
        ]));
    }
    if !visible.is_empty() && rows.len() < 5 {
        let options: Vec<CreateSelectMenuOption> = visible
            .iter()
            .enumerate()
            .map(|(index, sub)| {
                CreateSelectMenuOption::new(
                    crate::logic::support::server_assist::truncate_chars(
                        &format!("{} ({})", sub.name, sub.platform),
                        100,
                    ),
                    index.to_string(),
                )
            })
            .collect();
        rows.push(CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::Sns, "remove"),
                CreateSelectMenuKind::String { options },
            )
            .placeholder("解除する登録を選択"),
        ));
    }
    (
        CreateEmbed::new().description(description).color(0xFFFFFF),
        rows,
    )
}

async fn sns_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    let guild_id = state.guild_id as i64;
    let mut settings = sns_settings(data, guild_id);
    if let Some(platform) = action.strip_prefix("add:") {
        let (title, label, placeholder) = match platform {
            "youtube" => (
                "YouTubeチャンネルを追加",
                "チャンネルURL / チャンネルID / ハンドル",
                "例: https://www.youtube.com/@example",
            ),
            "x" => (
                "Xアカウントを追加",
                "ユーザー名 / プロフィールURL",
                "例: @example",
            ),
            "github" => (
                "GitHubリポジトリを追加",
                "owner/repo / リポジトリURL",
                "例: owner/repo",
            ),
            _ => (
                "RSSフィードを追加",
                "フィードURL",
                "例: https://example.com/feed",
            ),
        };
        let modal =
            CreateModal::new(format!("support2m:sns:add:{platform}"), title).components(vec![
                CreateActionRow::InputText(
                    CreateInputText::new(InputTextStyle::Short, label, "input")
                        .required(true)
                        .max_length(300)
                        .placeholder(placeholder),
                ),
            ]);
        interaction
            .create_response(ctx, CreateInteractionResponse::Modal(modal))
            .await?;
        return Ok(());
    }
    if let Some(kind) = action.strip_prefix("kind:") {
        match kind {
            "live" => settings.live_enabled = !settings.live_enabled,
            "uploads" => settings.uploads_enabled = !settings.uploads_enabled,
            _ => {}
        }
        save_sns_settings(data, guild_id, &settings);
        state.notice = Some("設定を更新しました。".to_string());
        return rerender(ctx, data, interaction, state).await;
    }
    match action {
        "channel" => {
            let values = selected_channels(interaction);
            settings.channel_id = values.first().map(|id| *id as i64);
            save_sns_settings(data, guild_id, &settings);
            state.notice = Some("送信先を更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "role" => {
            let values = selected_roles(interaction);
            settings.role_id = values.first().map(|id| *id as i64);
            save_sns_settings(data, guild_id, &settings);
            state.notice = Some("メンションするロールを更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "live_role" => {
            let values = selected_roles(interaction);
            settings.live_role_id = values.first().map(|id| *id as i64);
            save_sns_settings(data, guild_id, &settings);
            state.notice = Some("ライブ用メンションを更新しました。".to_string());
            rerender(ctx, data, interaction, state).await
        }
        "toggle" => {
            settings.enabled = !settings.enabled;
            save_sns_settings(data, guild_id, &settings);
            state.notice = Some(
                if settings.enabled {
                    "SNS通知をオンにしました。"
                } else {
                    "SNS通知をオフにしました。"
                }
                .to_string(),
            );
            rerender(ctx, data, interaction, state).await
        }
        "remove" => {
            let values = selected_strings(interaction);
            let platform = state.fields.get("platform").cloned();
            if let Some(index) = values.first().and_then(|v| v.parse::<usize>().ok()) {
                let visible_indices: Vec<usize> = settings
                    .subs
                    .iter()
                    .enumerate()
                    .filter(|(_, sub)| {
                        platform
                            .as_deref()
                            .map(|p| sub.platform == p)
                            .unwrap_or(true)
                    })
                    .map(|(index, _)| index)
                    .collect();
                if let Some(real_index) = visible_indices.get(index) {
                    let removed = settings.subs.remove(*real_index);
                    save_sns_settings(data, guild_id, &settings);
                    state.notice = Some(format!("「{}」の登録を解除しました。", removed.name));
                }
            }
            rerender(ctx, data, interaction, state).await
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// person_analysis（core/support/person_analysis/）
// ---------------------------------------------------------------------

/// 人物分析の収集トグル（セクション person_analysis、既定 OFF）。
pub fn person_enabled(data: &Data, guild_id: i64) -> bool {
    let section = data
        .guild_settings
        .get_raw_section(guild_id, "person_analysis");
    matches!(section.get("enabled"), Some(CommonJson::Bool(true)))
}

/// DocStore のギルド文書から辺と時間帯ヒストグラムを取り出す。
pub fn person_snapshot(
    data: &Data,
    guild_id: i64,
) -> (
    crate::logic::support::person_analysis::Edges,
    std::collections::BTreeMap<u64, Vec<i64>>,
    String,
) {
    let store = data.support_ops.person.lock().unwrap();
    let empty = CommonJson::Obj(Vec::new());
    let doc = store.guild_view(guild_id).unwrap_or(&empty);
    let mut edges = crate::logic::support::person_analysis::Edges::new();
    let mut hours = std::collections::BTreeMap::new();
    let mut started_at = String::new();
    if let Some(CommonJson::Str(text)) = doc.get("started_at") {
        started_at = text.clone();
    }
    if let Some(CommonJson::Obj(from_map)) = doc.get("edges") {
        for (from, tos) in from_map {
            let Ok(from_id) = from.parse::<u64>() else {
                continue;
            };
            if let CommonJson::Obj(tos) = tos {
                for (to, count) in tos {
                    if let (Ok(to_id), CommonJson::Int(count)) = (to.parse::<u64>(), count) {
                        edges.entry(from_id).or_default().insert(to_id, *count);
                    }
                }
            }
        }
    }
    if let Some(CommonJson::Obj(hours_map)) = doc.get("hours") {
        for (user, values) in hours_map {
            let Ok(user_id) = user.parse::<u64>() else {
                continue;
            };
            if let CommonJson::Arr(values) = values {
                let hist: Vec<i64> = values
                    .iter()
                    .map(|value| match value {
                        CommonJson::Int(n) => *n,
                        _ => 0,
                    })
                    .collect();
                hours.insert(user_id, hist);
            }
        }
    }
    (edges, hours, started_at)
}

fn render_person(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::person_analysis::{analyze, peak_hours};
    let guild_id = state.guild_id as i64;
    let enabled = person_enabled(data, guild_id);
    let center = state
        .fields
        .get("center")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(state.owner_id);
    let mut rows = Vec::new();
    if !enabled {
        let description = with_notice(
            state.notice.as_deref(),
            "人物分析はオフです。オンにすると、このサーバーの返信・メンション関係と時間帯を記録し始めます（管理者のみ切替できます）。".to_string(),
        );
        rows.push(CreateActionRow::Buttons(vec![button(
            ScreenKind::PersonAnalysis,
            "toggle",
            "人物分析をオンにする",
            ButtonStyle::Success,
        )]));
        return (embed("人物分析", description), rows);
    }
    let (edges, hours, started_at) = person_snapshot(data, guild_id);
    let metrics = analyze(&edges, center);
    let hist = hours.get(&center).cloned().unwrap_or_default();
    let peaks = peak_hours(&hist, 3);
    let mut lines = vec![
        format!("対象: <@{center}>"),
        format!("送信: {} 件／受信: {} 件", metrics.sent, metrics.received),
        format!("影響度（PageRank）: {:.4}", metrics.pagerank),
        format!(
            "仲介度: {}",
            metrics
                .betweenness
                .map(|value| format!("{value:.4}"))
                .unwrap_or_else(|| "—".to_string())
        ),
    ];
    if let Some(label) = &metrics.cluster_label {
        lines.push(format!(
            "つながりのグループ: {label}（{}人）",
            metrics.cluster_size
        ));
    }
    if !peaks.is_empty() {
        lines.push(format!(
            "よく活動する時間帯: {}",
            peaks
                .iter()
                .map(|hour| format!("{hour}時"))
                .collect::<Vec<_>>()
                .join("・")
        ));
    }
    if metrics.partners.is_empty() {
        lines.push("よくやり取りする相手: まだデータがありません。".to_string());
    } else {
        lines.push("よくやり取りする相手:".to_string());
        for (partner, sent, received) in &metrics.partners {
            lines.push(format!("• <@{partner}>（送信 {sent}／受信 {received}）"));
        }
    }
    if !started_at.is_empty() {
        lines.push(format!("記録開始: {started_at}"));
    }
    lines.push("-# 画像カードの代わりにテキストで表示しています。".to_string());
    rows.push(CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            cid(ScreenKind::PersonAnalysis, "center"),
            CreateSelectMenuKind::User {
                default_users: None,
            },
        )
        .placeholder("分析するメンバーを選択")
        .min_values(1)
        .max_values(1),
    ));
    rows.push(CreateActionRow::Buttons(vec![button(
        ScreenKind::PersonAnalysis,
        "toggle",
        "人物分析をオフにする",
        ButtonStyle::Danger,
    )]));
    (
        embed(
            "人物分析",
            with_notice(state.notice.as_deref(), lines.join("\n")),
        ),
        rows,
    )
}

async fn person_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    match action {
        "center" => {
            let values = selected_users(interaction);
            if let Some(id) = values.first() {
                state.fields.insert("center".to_string(), id.to_string());
            }
            rerender(ctx, data, interaction, state).await
        }
        "toggle" => {
            // 切替は管理者のみ（Python 版の管理者ボタン相当）。
            if !super::can_manage_member(interaction.member.as_ref()) {
                return super::respond_ephemeral(ctx, interaction, MANAGE_GUILD_REQUIRED).await;
            }
            let enabled = !person_enabled(data, state.guild_id as i64);
            save_section(
                data,
                state.guild_id as i64,
                "person_analysis",
                &[set("enabled", CommonJson::Bool(enabled))],
            );
            state.notice = Some(
                if enabled {
                    "人物分析をオンにしました。"
                } else {
                    "人物分析をオフにしました。"
                }
                .to_string(),
            );
            rerender(ctx, data, interaction, state).await
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// server_analytics（core/support/server_analytics/）
// ---------------------------------------------------------------------

/// サーバー分析の設定（未設定は既定 ON のオプトアウト方式）。
pub fn analytics_setting(data: &Data, guild_id: i64) -> (bool, bool, bool) {
    let section = data
        .guild_settings
        .get_raw_section(guild_id, "server_analytics");
    let explicit = section.get("enabled").is_some();
    let enabled = match section.get("enabled") {
        Some(CommonJson::Bool(b)) => *b,
        _ => true,
    };
    let ranking_optout = matches!(section.get("ranking_optout"), Some(CommonJson::Bool(true)));
    (enabled, explicit, ranking_optout)
}

/// DocStore のギルド文書を GuildSnapshot に変換する。
pub fn analytics_snapshot(
    data: &Data,
    guild_id: i64,
) -> crate::logic::support::server_analytics::GuildSnapshot {
    use crate::logic::support::server_analytics::{DayData, GuildSnapshot};
    let store = data.support_ops.analytics.lock().unwrap();
    let empty = CommonJson::Obj(Vec::new());
    let doc = store.guild_view(guild_id).unwrap_or(&empty);
    let mut days = std::collections::BTreeMap::new();
    if let Some(CommonJson::Obj(days_map)) = doc.get("days") {
        for (key, value) in days_map {
            let counter =
                |value: &CommonJson, name: &str| -> std::collections::BTreeMap<String, i64> {
                    match value.get(name) {
                        Some(CommonJson::Obj(map)) => map
                            .iter()
                            .filter_map(|(k, v)| match v {
                                CommonJson::Int(n) => Some((k.clone(), *n)),
                                _ => None,
                            })
                            .collect(),
                        _ => Default::default(),
                    }
                };
            let hours = match value.get("hours") {
                Some(CommonJson::Arr(items)) => items
                    .iter()
                    .map(|item| match item {
                        CommonJson::Int(n) => *n,
                        _ => 0,
                    })
                    .collect(),
                _ => vec![0; 24],
            };
            let recorded = !matches!(value, CommonJson::Obj(map) if map.is_empty());
            days.insert(
                key.clone(),
                DayData {
                    messages: match value.get("messages") {
                        Some(CommonJson::Int(n)) => *n,
                        _ => 0,
                    },
                    users: counter(value, "users"),
                    vc_seconds: counter(value, "vc_seconds"),
                    emojis: counter(value, "emojis"),
                    reacted: counter(value, "reacted"),
                    mentioned: counter(value, "mentioned"),
                    new_members: match value.get("new_members") {
                        Some(CommonJson::Int(n)) => *n,
                        _ => 0,
                    },
                    hours,
                    recorded,
                },
            );
        }
    }
    GuildSnapshot { days }
}

/// 分析ドキュメントの started_at（収集開始日時、未記録なら空）。
pub fn analytics_started_at(data: &Data, guild_id: i64) -> String {
    let store = data.support_ops.analytics.lock().unwrap();
    let empty = CommonJson::Obj(Vec::new());
    let doc = store.guild_view(guild_id).unwrap_or(&empty);
    match doc.get("started_at") {
        Some(CommonJson::Str(text)) => text.clone(),
        _ => String::new(),
    }
}

fn render_analytics(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::server_analytics::{build_heatmap, build_overview, Date};
    let guild_id = state.guild_id as i64;
    let (enabled, _explicit, ranking_optout) = analytics_setting(data, guild_id);
    let mode = state
        .fields
        .get("mode")
        .map(|v| v.as_str())
        .unwrap_or("overview");
    let mut rows = Vec::new();
    if !enabled {
        rows.push(CreateActionRow::Buttons(vec![button(
            ScreenKind::ServerAnalytics,
            "toggle",
            "サーバー分析をオンにする",
            ButtonStyle::Success,
        )]));
        return (
            embed(
                "サーバー分析",
                with_notice(
                    state.notice.as_deref(),
                    "サーバー分析はオフです。オンにすると発言数や VC 滞在時間などを記録し始めます（管理者のみ切替できます）。".to_string(),
                ),
            ),
            rows,
        );
    }
    let snapshot = analytics_snapshot(data, guild_id);
    let (year, month, day) = {
        let key = super::ops_state::jst_today_key(super::ops_state::now_unix() as f64);
        let parts: Vec<i64> = key.split('-').filter_map(|p| p.parse().ok()).collect();
        (parts[0], parts[1], parts[2])
    };
    let today = Date {
        year: year as i32,
        month: month as u32,
        day: day as u32,
    };
    let body = if mode == "heatmap" {
        let matrix = build_heatmap(&snapshot, today, 28);
        let weekdays = ["月", "火", "水", "木", "金", "土", "日"];
        let mut lines = vec!["曜日 × 時間帯の発言数（直近28日）:".to_string()];
        let max = matrix.iter().flatten().max().copied().unwrap_or(0).max(1);
        for (row, label) in matrix.iter().zip(weekdays.iter()) {
            let cells: Vec<String> = row
                .iter()
                .map(|value| {
                    let level = value * 4 / max;
                    ["·", "░", "▒", "▓", "█"][level as usize].to_string()
                })
                .collect();
            lines.push(format!("{label} {}", cells.join("")));
        }
        lines.push("（0時 → 23時）".to_string());
        lines.join("\n")
    } else {
        let overview = build_overview(&snapshot, today, 7, 5);
        let mut lines = vec![
            format!(
                "期間: {} 〜 {}（記録 {} 日）",
                overview.start.iso_key(),
                overview.end.iso_key(),
                overview.recorded_days
            ),
            format!("総発言数: {}", overview.total_messages),
            format!("発言ユーザー数: {}", overview.active_users),
            format!("VC 滞在: {} 分", overview.voice_seconds / 60),
            format!("新規メンバー: {}", overview.new_members),
        ];
        if !overview.top_users.is_empty() {
            lines.push("発言が多いユーザー:".to_string());
            for (user, count) in &overview.top_users {
                lines.push(format!("• <@{user}>: {count}"));
            }
        }
        if !overview.top_emojis.is_empty() {
            lines.push(format!(
                "よく使う絵文字: {}",
                overview
                    .top_emojis
                    .iter()
                    .map(|(emoji, count)| format!("{emoji}×{count}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
        lines.join("\n")
    };
    rows.push(CreateActionRow::Buttons(vec![
        button(
            ScreenKind::ServerAnalytics,
            "overview",
            "概要",
            ButtonStyle::Primary,
        ),
        button(
            ScreenKind::ServerAnalytics,
            "heatmap",
            "ヒートマップ",
            ButtonStyle::Secondary,
        ),
    ]));
    rows.push(CreateActionRow::Buttons(vec![
        button(
            ScreenKind::ServerAnalytics,
            "ranking",
            if ranking_optout {
                "ランキング: 参加しない"
            } else {
                "ランキング: 参加する"
            },
            ButtonStyle::Secondary,
        ),
        button(
            ScreenKind::ServerAnalytics,
            "toggle",
            "サーバー分析をオフにする",
            ButtonStyle::Danger,
        ),
    ]));
    (
        embed("サーバー分析", with_notice(state.notice.as_deref(), body)),
        rows,
    )
}

async fn analytics_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    match action {
        "overview" | "heatmap" => {
            state.fields.insert("mode".to_string(), action.to_string());
            rerender(ctx, data, interaction, state).await
        }
        "ranking" | "toggle" => {
            if !super::can_manage_member(interaction.member.as_ref()) {
                return super::respond_ephemeral(ctx, interaction, MANAGE_GUILD_REQUIRED).await;
            }
            let guild_id = state.guild_id as i64;
            if action == "ranking" {
                let (_, _, optout) = analytics_setting(data, guild_id);
                save_section(
                    data,
                    guild_id,
                    "server_analytics",
                    &[set("ranking_optout", CommonJson::Bool(!optout))],
                );
                state.notice = Some("ランキング参加設定を更新しました。".to_string());
            } else {
                let (enabled, _, _) = analytics_setting(data, guild_id);
                save_section(
                    data,
                    guild_id,
                    "server_analytics",
                    &[set("enabled", CommonJson::Bool(!enabled))],
                );
                state.notice = Some(
                    if enabled {
                        "サーバー分析をオフにしました。"
                    } else {
                        "サーバー分析をオンにしました。"
                    }
                    .to_string(),
                );
            }
            rerender(ctx, data, interaction, state).await
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// earthquake（core/support/earthquake/）
// ---------------------------------------------------------------------

pub fn earthquake_settings(data: &Data, guild_id: i64) -> (bool, Option<i64>, i64) {
    let section = data.guild_settings.get_raw_section(guild_id, "earthquake");
    let enabled = matches!(section.get("enabled"), Some(CommonJson::Bool(true)));
    let channel_id = match section.get("channel_id") {
        Some(CommonJson::Int(n)) if *n > 0 => Some(*n),
        _ => None,
    };
    let min_scale = match section.get("min_scale") {
        Some(CommonJson::Int(n)) if [10, 20, 30, 40, 45, 50, 55, 60, 70].contains(n) => *n,
        _ => 30,
    };
    (enabled, channel_id, min_scale)
}

fn render_earthquake(data: &Data, state: &ScreenState) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::earthquake::scale_label;
    let (enabled, channel_id, min_scale) = earthquake_settings(data, state.guild_id as i64);
    let (state_text, target) = if let (true, Some(channel_id)) = (enabled, channel_id) {
        ("ON", format!("<#{channel_id}>"))
    } else if enabled {
        (
            "ON（投稿先チャンネル未設定のため投稿されません）",
            "未設定".to_string(),
        )
    } else {
        (
            "OFF",
            channel_id
                .map(|id| format!("<#{id}>"))
                .unwrap_or_else(|| "未設定".to_string()),
        )
    };
    let description = format!(
        "気象庁が発表する地震情報を、このサーバーへ自動投稿します（日本国内向けの情報です）。\n状態: **{state_text}**\n投稿先: {target}\n最低震度: **震度{}** 以上\n\n投稿先チャンネルと最低震度を選んでから ON にしてください。緊急地震速報（EEW）は対象外です。",
        scale_label(min_scale)
    );
    let scale_options: Vec<CreateSelectMenuOption> = [10, 20, 30, 40, 45, 50, 55, 60, 70]
        .iter()
        .map(|scale| {
            let mut option = CreateSelectMenuOption::new(
                format!("震度{}以上", scale_label(*scale)),
                scale.to_string(),
            );
            if *scale == min_scale {
                option = option.default_selection(true);
            }
            option
        })
        .collect();
    let rows = vec![
        channel_select(
            cid(ScreenKind::Earthquake, "channel"),
            "投稿先チャンネル",
            channel_id,
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(ScreenKind::Earthquake, "min_scale"),
                CreateSelectMenuKind::String {
                    options: scale_options,
                },
            )
            .placeholder("最低震度"),
        ),
        CreateActionRow::Buttons(vec![button(
            ScreenKind::Earthquake,
            "toggle",
            if enabled {
                "OFFにする"
            } else {
                "ONにする"
            },
            if enabled {
                ButtonStyle::Secondary
            } else {
                ButtonStyle::Success
            },
        )]),
    ];
    (
        CreateEmbed::new()
            .title("地震情報の設定")
            .description(with_notice(state.notice.as_deref(), description))
            .color(0xFFFFFF),
        rows,
    )
}

async fn earthquake_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    let guild_id = state.guild_id as i64;
    match action {
        "channel" => {
            let values = selected_channels(interaction);
            let value = values.first().map(|id| CommonJson::Int(*id as i64));
            save_section(
                data,
                guild_id,
                "earthquake",
                &[("channel_id".to_string(), value)],
            );
            rerender(ctx, data, interaction, state).await
        }
        "min_scale" => {
            let values = selected_strings(interaction);
            if let Some(value) = values.first().and_then(|v| v.parse::<i64>().ok()) {
                save_section(
                    data,
                    guild_id,
                    "earthquake",
                    &[set("min_scale", CommonJson::Int(value))],
                );
            }
            rerender(ctx, data, interaction, state).await
        }
        "toggle" => {
            let (enabled, _, _) = earthquake_settings(data, guild_id);
            save_section(
                data,
                guild_id,
                "earthquake",
                &[set("enabled", CommonJson::Bool(!enabled))],
            );
            rerender(ctx, data, interaction, state).await
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// worldbox link（core/support/worldbox/link_panel.py）
// ---------------------------------------------------------------------

fn wblink_state(_data: &Data, guild_id: i64) -> (String, Option<String>, bool, bool) {
    use crate::logic::support::worldbox::{
        parse_nation_guild_ids, parse_union_events, parse_union_link, NATIONS_NS, UNION_SETTINGS_NS,
    };
    let settings_store = super::EntryStore::new(UNION_SETTINGS_NS);
    let raw = settings_store
        .get(&guild_id.to_string())
        .unwrap_or(CommonJson::Null);
    let (mode, channel_id) = parse_union_link(&raw);
    let events = parse_union_events(&raw);
    let nations_store = super::EntryStore::new(NATIONS_NS);
    let nations_raw = nations_store.get("nations").unwrap_or(CommonJson::Null);
    let has_nation = parse_nation_guild_ids(&nations_raw)
        .iter()
        .any(|id| id == &guild_id.to_string());
    (mode, channel_id, events, has_nation)
}

fn render_wblink(
    ctx: &serenity::Context,
    data: &Data,
    state: &ScreenState,
) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::worldbox::build_link_status_fields;
    let guild_id = state.guild_id as i64;
    let (mode, channel_id, _events, has_nation) = wblink_state(data, guild_id);
    let guild = ctx.cache.guild(GuildId::new(state.guild_id));
    let channel_name = channel_id
        .as_ref()
        .and_then(|id| id.parse::<u64>().ok())
        .and_then(|id| {
            guild
                .as_ref()
                .and_then(|guild| guild.channels.get(&ChannelId::new(id)))
                .map(|channel| channel.name.clone())
        });
    // このサーバーのグローバルチャット連携チャンネル（最初の1件）。
    let global_channel = {
        let store = data.support_ops.globalchat.lock().unwrap();
        guild.as_ref().and_then(|guild| {
            store
                .channels
                .iter()
                .map(|id| ChannelId::new(*id as u64))
                .find(|id| guild.channels.contains_key(id))
                .and_then(|id| guild.channels.get(&id))
                .map(|channel| (channel.id, channel.name.clone()))
        })
    };
    let global_channel_name = global_channel.as_ref().map(|(_, name)| name.clone());
    let fields = build_link_status_fields(
        &mode,
        channel_name.as_deref(),
        global_channel_name.as_deref(),
        has_nation,
        &[],
    );
    let mut embed = CreateEmbed::new()
        .title("WORLD BOX連携")
        .description(with_notice(
            state.notice.as_deref(),
            "WORLD BOX 内のユニオンチャットと、このサーバーの Discord チャンネルをつなぎます。ゲーム内のギルドボード「掲示」タブと同じ設定です。".to_string(),
        ))
        .color(0xFFFFFF);
    for (name, value) in fields {
        embed = embed.field(name, value, false);
    }
    if global_channel.is_none() && mode != "global" {
        embed = embed.field(
            "グローバルチャット流用",
            "このサーバーにグローバルチャット連携チャンネルがないため使えません（先に「グローバルチャット」で接続してください）",
            false,
        );
    }
    let rows = vec![
        channel_select(
            cid(ScreenKind::WorldboxLink, "channel"),
            "連携先のチャンネルを選択（選ぶと即保存）",
            channel_id.and_then(|id| id.parse::<i64>().ok()),
        ),
        CreateActionRow::Buttons(vec![
            CreateButton::new(cid(ScreenKind::WorldboxLink, "use_global"))
                .label("グローバルチャットを流用")
                .style(ButtonStyle::Primary)
                .disabled(global_channel.is_none() || mode == "global"),
            CreateButton::new(cid(ScreenKind::WorldboxLink, "unlink"))
                .label("連携を解除")
                .style(ButtonStyle::Danger)
                .disabled(mode == "none"),
        ]),
    ];
    (embed, rows)
}

fn save_wblink(_data: &Data, guild_id: i64, mode: &str, channel_id: Option<&str>, events: bool) {
    use crate::logic::support::worldbox::{build_union_settings_record, UNION_SETTINGS_NS};
    let now_ms = super::ops_state::now_unix() as f64 * 1000.0;
    let Ok(record_text) = build_union_settings_record(mode, channel_id, now_ms, Some(events))
    else {
        return;
    };
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&record_text) else {
        return;
    };
    let ai_json = crate::features::general::ai_client::from_serde(&parsed);
    let value = super::ops_state::from_ai_json(&ai_json);
    super::EntryStore::new(UNION_SETTINGS_NS).put(&guild_id.to_string(), value);
}

async fn wblink_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    use crate::logic::support::emojis::SUCCESS;
    let guild_id = state.guild_id as i64;
    let (_mode, _channel, events, _nation) = wblink_state(data, guild_id);
    match action {
        "channel" => {
            let values = selected_channels(interaction);
            let Some(channel_id) = values.first() else {
                return Ok(());
            };
            save_wblink(
                data,
                guild_id,
                "channel",
                Some(&channel_id.to_string()),
                events,
            );
            let name = ctx
                .cache
                .guild(GuildId::new(state.guild_id))
                .and_then(|guild| {
                    guild
                        .channels
                        .get(&ChannelId::new(*channel_id))
                        .map(|channel| channel.name.clone())
                })
                .unwrap_or_else(|| channel_id.to_string());
            state.notice = Some(format!("{SUCCESS} 連携先を #{name} に設定しました。"));
            rerender(ctx, data, interaction, state).await
        }
        "use_global" => {
            save_wblink(data, guild_id, "global", None, events);
            state.notice = Some(format!(
                "{SUCCESS} グローバルチャットを流用する連携に設定しました。"
            ));
            rerender(ctx, data, interaction, state).await
        }
        "unlink" => {
            save_wblink(data, guild_id, "none", None, events);
            state.notice = Some(format!("{SUCCESS} WORLD BOX連携を解除しました。"));
            rerender(ctx, data, interaction, state).await
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// server_setup（core/support/server_setup/）: 導入メッセージの受け口
// ---------------------------------------------------------------------

/// 保存済みロケール（localization セクション）。
/// serenity の Permissions を server_setup の Perms へ写す。
pub fn perms_from_serenity(
    permissions: serenity::Permissions,
) -> crate::logic::support::server_setup::Perms {
    use crate::logic::support::server_setup::Perms;
    if permissions.administrator() {
        return Perms {
            view_channel: true,
            send_messages: true,
            embed_links: true,
            manage_roles: true,
            manage_channels: true,
            manage_messages: true,
            manage_webhooks: true,
            add_reactions: true,
            connect: true,
            speak: true,
        };
    }
    Perms {
        view_channel: permissions.view_channel(),
        send_messages: permissions.send_messages(),
        embed_links: permissions.embed_links(),
        manage_roles: permissions.manage_roles(),
        manage_channels: permissions.manage_channels(),
        manage_messages: permissions.manage_messages(),
        manage_webhooks: permissions.manage_webhooks(),
        add_reactions: permissions.add_reactions(),
        connect: permissions.connect(),
        speak: permissions.speak(),
    }
}

pub fn saved_locale(data: &Data, guild_id: i64) -> String {
    let section = data
        .guild_settings
        .get_raw_section(guild_id, "localization");
    match section.get("locale") {
        Some(CommonJson::Str(s)) => {
            crate::logic::support::localization::normalize_locale(s).to_string()
        }
        _ => "ja".to_string(),
    }
}

/// 導入メッセージを組み立てる（元: build_welcome_view）。
/// Components V2 の単一 Container を Embed＋ボタンで代替する。
/// stats の数字は Python 版 welcome_stats と同じ算出
/// （commands = ルート数+1、actions = レジストリ件数、games = GAME_ORDER）。
pub fn welcome_message(
    data: &Data,
    guild_id: i64,
    permissions_button: bool,
) -> (CreateEmbed, Vec<CreateActionRow>) {
    use crate::logic::support::server_setup::{
        dashboard_url, welcome_texts, SITE_URL, SUPPORT_SERVER_URL,
    };
    let locale = saved_locale(data, guild_id);
    let texts = welcome_texts(&locale);
    let bot_name = "AGOBOT";
    let actions_count = fixer_actions("general").len()
        + fixer_actions("vc").len()
        + fixer_actions("game").len()
        + fixer_actions("support").len()
        + fixer_actions("help").len();
    let stats_line = texts
        .stats
        .replace("{commands}", "6")
        .replace("{actions}", &actions_count.to_string())
        .replace(
            "{games}",
            &crate::features::game::hub_guides::GAME_ORDER
                .len()
                .to_string(),
        );
    let mut description = format!(
        "{}\n{}\n{}\n\n{}",
        texts.title.replace("{bot_name}", bot_name),
        texts.catchphrase,
        stats_line,
        texts.body
    );
    description.push_str(&format!("\n\n{}", texts.footer));
    let label = |key: &str| texts.label(key).unwrap_or(key).to_string();
    let mut rows = vec![CreateActionRow::Buttons(vec![
        CreateButton::new("welcome:game")
            .label(label("game"))
            .style(ButtonStyle::Primary),
        CreateButton::new("welcome:money")
            .label(label("money"))
            .style(ButtonStyle::Primary),
        CreateButton::new("welcome:music")
            .label(label("music"))
            .style(ButtonStyle::Primary),
        CreateButton::new("welcome:help")
            .label(label("help"))
            .style(ButtonStyle::Primary),
    ])];
    let mut admin_row = vec![CreateButton::new("welcome:support")
        .label(label("support"))
        .style(ButtonStyle::Secondary)];
    if permissions_button {
        admin_row.push(
            CreateButton::new("welcome:permissions")
                .label(label("permissions"))
                .style(ButtonStyle::Secondary),
        );
    }
    rows.push(CreateActionRow::Buttons(admin_row));
    let locale_options: Vec<CreateSelectMenuOption> =
        crate::logic::support::localization::SUPPORTED_LOCALES
            .iter()
            .map(|locale_name| {
                let description_key = if *locale_name == "ja" || *locale_name == "en" {
                    *locale_name
                } else {
                    "other"
                };
                let mut option = CreateSelectMenuOption::new(
                    crate::logic::support::localization::locale_label(locale_name)
                        .unwrap_or(locale_name),
                    *locale_name,
                )
                .description(
                    texts
                        .locale_description(description_key)
                        .unwrap_or("")
                        .to_string(),
                );
                if let Some(flag) = crate::logic::support::localization::locale_flag(locale_name) {
                    if let Ok(emoji) = flag.parse::<serenity::ReactionType>() {
                        option = option.emoji(emoji);
                    }
                }
                if *locale_name == locale {
                    option = option.default_selection(true);
                }
                option
            })
            .collect();
    rows.push(CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "welcome:language",
            CreateSelectMenuKind::String {
                options: locale_options,
            },
        )
        .placeholder(texts.placeholder.clone()),
    ));
    rows.push(CreateActionRow::Buttons(vec![
        CreateButton::new_link(SITE_URL).label(label("site")),
        CreateButton::new_link(dashboard_url(Some(guild_id))).label(label("dashboard")),
        CreateButton::new_link(SUPPORT_SERVER_URL).label(label("support_server")),
    ]));
    let embed = CreateEmbed::new().description(description).color(0x5865F2);
    (embed, rows)
}

/// 導入メッセージのボタン（custom_id `welcome:*`）。
/// 元: ServerSetup.on_interaction。
pub async fn handle_welcome_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    action: &str,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    match action {
        "help" => {
            // /help は概要パネルを ephemeral で実際に開く。
            if crate::features::help::open_panel_ephemeral(ctx, data, interaction).await {
                return Ok(());
            }
            super::respond_ephemeral(
                ctx,
                interaction,
                "パネルを再表示できませんでした。お手数ですが、/help コマンドを実行してください。",
            )
            .await
        }
        "game" | "music" | "money" => {
            // 該当ルートのパネルを ephemeral で開き直す（バッチ BT で
            // panel_open の共通入口へ接続）。開けない場合のみ Python
            // 版のフォールバック文で案内する。
            let (root, genre, command) = match action {
                "game" => ("game", None, "/game"),
                "music" => ("vc", None, "/vc"),
                _ => ("general", Some("money"), "/general"),
            };
            if crate::features::panel_open::open_root_panel(ctx, data, interaction, root, genre)
                .await?
            {
                return Ok(());
            }
            super::respond_ephemeral(
                ctx,
                interaction,
                &format!(
                    "パネルを再表示できませんでした。お手数ですが、{command} コマンドを実行してください。"
                ),
            )
            .await
        }
        "support" => {
            // /support パネルはビルダーが公開されているため実際に開く。
            let state = super::panel::state_for(data, 0, interaction.user.id.get());
            interaction
                .create_response(
                    ctx,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .embed(super::panel::panel_embed())
                            .components(super::panel::panel_components(&state))
                            .ephemeral(true),
                    ),
                )
                .await?;
            if let Ok(message) = interaction.get_response(ctx).await {
                super::panel::save_state(data, message.id.get(), state);
            }
            Ok(())
        }
        "permissions" => {
            if !super::can_manage_member(interaction.member.as_ref()) {
                let message = if saved_locale(data, gid) == "en" {
                    "Only server admins can run the permission check."
                } else {
                    "権限チェックはサーバーの管理者だけが使えます。"
                };
                return super::respond_ephemeral(ctx, interaction, message).await;
            }
            let report = onboarding_report(ctx, guild_id, interaction.channel_id);
            super::respond_ephemeral(ctx, interaction, &report).await
        }
        "language" => {
            if !super::can_manage_member(interaction.member.as_ref()) {
                let message = if saved_locale(data, gid) == "en" {
                    "You need the Manage Server permission to change the language."
                } else {
                    "言語の変更にはサーバー管理権限が必要です。"
                };
                return super::respond_ephemeral(ctx, interaction, message).await;
            }
            let values = selected_strings(interaction);
            let Some(locale) = values.first() else {
                return Ok(());
            };
            let locale = crate::logic::support::localization::normalize_locale(locale).to_string();
            save_section(
                data,
                gid,
                "localization",
                &[set("locale", CommonJson::Str(locale.clone()))],
            );
            // 導入メッセージ自体も新しい言語で描き直す。
            let (embed, rows) = welcome_message(data, gid, true);
            interaction
                .create_response(
                    ctx,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .embed(embed)
                            .components(rows),
                    ),
                )
                .await?;
            Ok(())
        }
        _ => Ok(()),
    }
}

/// 権限チェック結果の文面（元: check_onboarding_permissions +
/// format_onboarding_report のうち、Bot のギルド権限と対象チャンネルの
/// 権限から判定できる範囲）。
fn onboarding_report(ctx: &serenity::Context, guild_id: GuildId, channel_id: ChannelId) -> String {
    use crate::logic::support::server_setup::{
        check_onboarding_permissions, format_onboarding_report, ChannelInfo, Perms,
    };
    let guild = ctx.cache.guild(guild_id);
    let (channel_perms, guild_perms) = match &guild {
        Some(guild) => {
            let bot_id = ctx.cache.current_user().id;
            let member = guild.members.get(&bot_id);
            let mut guild_perms = Perms::default();
            if let Some(member) = member {
                for role_id in &member.roles {
                    if let Some(role) = guild.roles.get(role_id) {
                        apply_permissions(&mut guild_perms, role.permissions);
                    }
                }
            }
            if let Some(everyone) = guild.roles.get(&RoleId::new(guild_id.get())) {
                apply_permissions(&mut guild_perms, everyone.permissions);
            }
            let mut channel_perms = guild_perms;
            if let Some(channel) = guild.channels.get(&channel_id) {
                for overwrite in &channel.permission_overwrites {
                    let applies = match overwrite.kind {
                        serenity::PermissionOverwriteType::Member(id) => id == bot_id,
                        serenity::PermissionOverwriteType::Role(id) => {
                            member.map(|m| m.roles.contains(&id)).unwrap_or(false)
                                || id.get() == guild_id.get()
                        }
                        _ => false,
                    };
                    if applies {
                        apply_overwrite(&mut channel_perms, overwrite);
                    }
                }
            }
            (channel_perms, guild_perms)
        }
        None => (Perms::default(), Perms::default()),
    };
    let base = ChannelInfo {
        id: channel_id.get() as i64,
        position: 0,
        name: None,
        perms: channel_perms,
    };
    let results = check_onboarding_permissions(&base, &guild_perms);
    format_onboarding_report(&results)
}

fn apply_permissions(
    perms: &mut crate::logic::support::server_setup::Perms,
    permissions: serenity::Permissions,
) {
    use serenity::Permissions as P;
    // 管理者は全権限ありとして扱う（discord.py の guild_permissions と同じ）。
    let all = permissions.contains(P::ADMINISTRATOR);
    if all || permissions.contains(P::VIEW_CHANNEL) {
        perms.view_channel = true;
    }
    if all || permissions.contains(P::SEND_MESSAGES) {
        perms.send_messages = true;
    }
    if all || permissions.contains(P::EMBED_LINKS) {
        perms.embed_links = true;
    }
    if all || permissions.contains(P::MANAGE_ROLES) {
        perms.manage_roles = true;
    }
    if all || permissions.contains(P::MANAGE_CHANNELS) {
        perms.manage_channels = true;
    }
    if all || permissions.contains(P::MANAGE_MESSAGES) {
        perms.manage_messages = true;
    }
    if all || permissions.contains(P::MANAGE_WEBHOOKS) {
        perms.manage_webhooks = true;
    }
    if all || permissions.contains(P::ADD_REACTIONS) {
        perms.add_reactions = true;
    }
    if all || permissions.contains(P::CONNECT) {
        perms.connect = true;
    }
    if all || permissions.contains(P::SPEAK) {
        perms.speak = true;
    }
}

fn apply_overwrite(
    perms: &mut crate::logic::support::server_setup::Perms,
    overwrite: &serenity::PermissionOverwrite,
) {
    // deny を外してから allow を立てる（Discord の解決順序の近似）。
    let mut current = serenity::Permissions::empty();
    let fields: [(bool, serenity::Permissions); 10] = [
        (perms.view_channel, serenity::Permissions::VIEW_CHANNEL),
        (perms.send_messages, serenity::Permissions::SEND_MESSAGES),
        (perms.embed_links, serenity::Permissions::EMBED_LINKS),
        (perms.manage_roles, serenity::Permissions::MANAGE_ROLES),
        (
            perms.manage_channels,
            serenity::Permissions::MANAGE_CHANNELS,
        ),
        (
            perms.manage_messages,
            serenity::Permissions::MANAGE_MESSAGES,
        ),
        (
            perms.manage_webhooks,
            serenity::Permissions::MANAGE_WEBHOOKS,
        ),
        (perms.add_reactions, serenity::Permissions::ADD_REACTIONS),
        (perms.connect, serenity::Permissions::CONNECT),
        (perms.speak, serenity::Permissions::SPEAK),
    ];
    for (on, flag) in fields {
        if on {
            current |= flag;
        }
    }
    current = (current & !overwrite.deny) | overwrite.allow;
    let mut fresh = crate::logic::support::server_setup::Perms::default();
    apply_permissions(&mut fresh, current);
    *perms = fresh;
}

// ---------------------------------------------------------------------
// ルーター（render / component / modal / dispatch）
// ---------------------------------------------------------------------

fn render(
    ctx: &serenity::Context,
    data: &Data,
    state: &ScreenState,
) -> (CreateEmbed, Vec<CreateActionRow>) {
    match state.kind {
        ScreenKind::Sticky => render_sticky(data, state),
        ScreenKind::Honeypot => render_honeypot(data, state),
        ScreenKind::VcAutoStart => render_vc_auto_start(data, state),
        ScreenKind::VoiceTrigger => render_voice_trigger(data, state),
        ScreenKind::RolePanel => render_role_panel(ctx, data, state),
        ScreenKind::RoleBulk => render_role_bulk(ctx, data, state),
        ScreenKind::Auth => render_auth(data, state),
        ScreenKind::AuthQuestions => render_auth_questions(data, state),
        ScreenKind::Ticket => render_ticket(data, state),
        ScreenKind::TicketAdvanced => render_ticket_advanced(data, state),
        ScreenKind::TicketAssignGuide => render_ticket_guide(data, state),
        ScreenKind::Muted => render_muted(data, state),
        ScreenKind::GlobalChat => render_globalchat(data, state),
        ScreenKind::BotFixer => render_bot_fixer(ctx, data, state),
        ScreenKind::Quest => render_quest(data, state),
        ScreenKind::QuestManual => render_quest(data, state),
        ScreenKind::Sns => render_sns(data, state),
        ScreenKind::PersonAnalysis => render_person(data, state),
        ScreenKind::ServerAnalytics => render_analytics(data, state),
        ScreenKind::Earthquake => render_earthquake(data, state),
        ScreenKind::WorldboxLink => render_wblink(ctx, data, state),
    }
}

async fn dispatch_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut ScreenState,
    action: &str,
) -> Result<(), Error> {
    match state.kind {
        ScreenKind::Sticky => sticky_action(ctx, data, interaction, state, action).await,
        ScreenKind::Honeypot => honeypot_action(ctx, data, interaction, state, action).await,
        ScreenKind::VcAutoStart => {
            vc_auto_start_action(ctx, data, interaction, state, action).await
        }
        ScreenKind::VoiceTrigger => {
            voice_trigger_action(ctx, data, interaction, state, action).await
        }
        ScreenKind::RolePanel => role_panel_action(ctx, data, interaction, state, action).await,
        ScreenKind::RoleBulk => role_bulk_action(ctx, data, interaction, state, action).await,
        ScreenKind::Auth => auth_action(ctx, data, interaction, state, action).await,
        ScreenKind::AuthQuestions => {
            auth_questions_action(ctx, data, interaction, state, action).await
        }
        ScreenKind::Ticket => ticket_action(ctx, data, interaction, state, action).await,
        ScreenKind::TicketAdvanced => {
            ticket_advanced_action(ctx, data, interaction, state, action).await
        }
        ScreenKind::TicketAssignGuide => {
            ticket_guide_action(ctx, data, interaction, state, action).await
        }
        ScreenKind::Muted => muted_action(ctx, data, interaction, state, action).await,
        ScreenKind::GlobalChat => globalchat_action(ctx, data, interaction, state, action).await,
        ScreenKind::BotFixer => bot_fixer_action(ctx, data, interaction, state, action).await,
        ScreenKind::Quest | ScreenKind::QuestManual => {
            quest_action(ctx, data, interaction, state, action).await
        }
        ScreenKind::Sns => sns_action(ctx, data, interaction, state, action).await,
        ScreenKind::PersonAnalysis => person_action(ctx, data, interaction, state, action).await,
        ScreenKind::ServerAnalytics => {
            analytics_action(ctx, data, interaction, state, action).await
        }
        ScreenKind::Earthquake => earthquake_action(ctx, data, interaction, state, action).await,
        ScreenKind::WorldboxLink => wblink_action(ctx, data, interaction, state, action).await,
    }
}

/// support2:* のコンポーネント処理。戻り値 true = 処理した。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<bool, Error> {
    let custom_id = interaction.data.custom_id.as_str();
    if let Some(rest) = custom_id.strip_prefix("support2:") {
        let mut parts = rest.splitn(2, ':');
        let (Some(prefix), Some(action)) = (parts.next(), parts.next()) else {
            return Ok(true);
        };
        let Some(kind) = kind_from_prefix(prefix) else {
            return Ok(true);
        };
        let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
        let mut state = state_for(
            data,
            interaction.message.id.get(),
            interaction.user.id.get(),
            guild_id,
            kind,
        );
        if state.owner_id != interaction.user.id.get() {
            super::respond_ephemeral(
                ctx,
                interaction,
                "このパネルは開いた本人だけが操作できます。",
            )
            .await?;
            return Ok(true);
        }
        // 設定系の画面はサーバー管理権限が必要（Python 版の各コール
        // バックの can_manage チェック相当）。閲覧中心の2画面は除く。
        let manage_required = !matches!(
            kind,
            ScreenKind::PersonAnalysis | ScreenKind::ServerAnalytics
        );
        if manage_required && !super::can_manage_member(interaction.member.as_ref()) {
            super::respond_ephemeral(ctx, interaction, MANAGE_GUILD_REQUIRED).await?;
            return Ok(true);
        }
        dispatch_action(ctx, data, interaction, &mut state, action).await?;
        save_state(data, interaction.message.id.get(), state);
        return Ok(true);
    }
    if custom_id == "support_ticket:create" {
        handle_ticket_create(ctx, data, interaction, None).await?;
        return Ok(true);
    }
    if let Some(type_id) = custom_id.strip_prefix("support_ticket:create_type:") {
        handle_ticket_create(ctx, data, interaction, Some(type_id)).await?;
        return Ok(true);
    }
    if let Some(room) = custom_id.strip_prefix("support_ticket:assign_pick:") {
        if let Ok(room_id) = room.parse::<i64>() {
            handle_ticket_assign_pick(ctx, data, interaction, room_id).await?;
        }
        return Ok(true);
    }
    if let Some(rest) = custom_id.strip_prefix("support_ticket:") {
        let mut parts = rest.splitn(2, ':');
        if let (Some(action), Some(room)) = (parts.next(), parts.next()) {
            if let Ok(room_id) = room.parse::<i64>() {
                handle_ticket_room_action(ctx, data, interaction, action, room_id).await?;
            }
        }
        return Ok(true);
    }
    if custom_id == "auth_panel:start" {
        handle_auth_start(ctx, data, interaction).await?;
        return Ok(true);
    }
    if custom_id == "role_panel:assign" {
        handle_role_panel_assign(ctx, data, interaction).await?;
        return Ok(true);
    }
    if let Some(action) = custom_id.strip_prefix("welcome:") {
        handle_welcome_component(ctx, data, interaction, action).await?;
        return Ok(true);
    }
    if custom_id.starts_with("panel:") {
        // panel_recovery（バッチ BT）: 状態駆動ハンドラが処理しな
        // かった panel: 操作は、生存 View が無いものとして押した
        // 本人へ対象ルートのパネルを開き直す（Python 版
        // PanelRecoveryCog と同じ）。開けない場合のみフォール
        // バック文を返す。support は panel 側の状態で処理される。
        let root = custom_id.split(':').nth(1).unwrap_or("");
        if matches!(root, "general" | "vc" | "game" | "help") {
            if !crate::features::panel_open::open_root_panel(ctx, data, interaction, root, None)
                .await?
            {
                super::respond_ephemeral(
                    ctx,
                    interaction,
                    crate::logic::support::panel_recovery::FALLBACK_MESSAGE,
                )
                .await?;
            }
            return Ok(true);
        }
    }
    Ok(false)
}

/// モーダル応答時に画面状態を取り出す（無ければ作る）。
fn modal_state(data: &Data, interaction: &ModalInteraction, kind: ScreenKind) -> ScreenState {
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
    match &interaction.message {
        Some(message) => state_for(
            data,
            message.id.get(),
            interaction.user.id.get(),
            guild_id,
            kind,
        ),
        None => ScreenState::new(interaction.user.id.get(), guild_id, kind),
    }
}

/// /support の「clear」入口: 件数モーダルを開く
/// （元: panel.py の SupportClearModal）。
pub async fn open_clear_modal(
    ctx: &serenity::Context,
    source: &crate::features::action_source::ActionSource<'_>,
) -> Result<(), Error> {
    let modal = CreateModal::new("support2m:clear", "メッセージを一括削除").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "削除する件数（1〜100）", "amount")
                .required(true)
                .max_length(3),
        ),
    ]);
    source.open_modal(ctx, modal).await;
    Ok(())
}

/// support2m:* / auth_panel:form のモーダル処理。戻り値 true = 処理した。
pub async fn handle_modal(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
) -> Result<bool, Error> {
    let custom_id = interaction.data.custom_id.as_str();
    if custom_id == "auth_panel:form" {
        handle_auth_form_modal(ctx, data, interaction).await?;
        return Ok(true);
    }
    let Some(rest) = custom_id.strip_prefix("support2m:") else {
        return Ok(false);
    };
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
    let gid = guild_id as i64;
    match rest {
        "clear" => {
            let raw = super::modal_value(interaction, "amount");
            let amount: i64 = raw.trim().parse().unwrap_or(0);
            super::defer_modal(ctx, interaction, true).await?;
            match super::ops::purge_channel(
                ctx,
                interaction.channel_id,
                interaction.guild_id,
                amount,
                None,
            )
            .await
            {
                Ok(deleted) => {
                    super::followup_modal(
                        ctx,
                        interaction,
                        &crate::logic::support::clear::result_message(None, deleted),
                        true,
                    )
                    .await?;
                }
                Err(forbidden) => {
                    super::followup_modal(
                        ctx,
                        interaction,
                        crate::logic::support::clear::purge_error_message(forbidden),
                        true,
                    )
                    .await?;
                }
            }
        }
        "sticky:text" => {
            let content = super::modal_value(interaction, "content");
            save_section(
                data,
                gid,
                crate::logic::support::sticky::STICKY_SECTION,
                &[set("content", CommonJson::Str(content))],
            );
            let mut state = modal_state(data, interaction, ScreenKind::Sticky);
            state.notice = Some("文言を更新しました。".to_string());
            rerender_after_modal(ctx, data, interaction, state).await?;
        }
        "vcauto:room" => {
            let room = super::modal_value(interaction, "room");
            let password = super::modal_value(interaction, "password");
            let (room, password) =
                crate::logic::support::vc_auto_start::modal_room_values(&room, &password);
            save_section(
                data,
                gid,
                crate::logic::support::vc_auto_start::VC_AUTO_START_SECTION,
                &[
                    ("global_room".to_string(), room.map(CommonJson::Str)),
                    ("global_password".to_string(), password.map(CommonJson::Str)),
                ],
            );
            let mut state = modal_state(data, interaction, ScreenKind::VcAutoStart);
            state.notice = Some("GVCルーム設定を保存しました。".to_string());
            rerender_after_modal(ctx, data, interaction, state).await?;
        }
        "authq:add" => {
            let label = super::modal_value(interaction, "label");
            let placeholder = super::modal_value(interaction, "placeholder");
            let max_raw = super::modal_value(interaction, "max_length");
            let style_raw = super::modal_value(interaction, "style");
            let settings = auth_settings(data, gid);
            match crate::logic::support::auth_panel::build_question_from_input(
                &label,
                &placeholder,
                &max_raw,
                &style_raw,
                settings.questions.len(),
            ) {
                Ok(question) => {
                    let mut questions = settings.questions.clone();
                    questions.push(question);
                    save_auth_questions(data, gid, &questions);
                    let mut state = modal_state(data, interaction, ScreenKind::AuthQuestions);
                    state.notice = Some("質問を追加しました。".to_string());
                    rerender_after_modal(ctx, data, interaction, state).await?;
                }
                Err(error) => {
                    super::respond_ephemeral_modal(ctx, interaction, &error).await?;
                }
            }
        }
        "globalchat:moderation" => {
            use crate::logic::support::globalchat::{parse_ids, parse_words, SECTION};
            let words = parse_words(&super::modal_value(interaction, "ng_words"));
            let users = parse_ids(&super::modal_value(interaction, "blocked_users"));
            let guilds: Vec<i64> = parse_ids(&super::modal_value(interaction, "blocked_guilds"))
                .into_iter()
                .filter(|id| *id != gid)
                .collect();
            let list_or_none = |values: &[String]| -> Option<CommonJson> {
                if values.is_empty() {
                    None
                } else {
                    Some(CommonJson::Arr(
                        values.iter().map(|v| CommonJson::Str(v.clone())).collect(),
                    ))
                }
            };
            let ids_or_none = |values: &[i64]| -> Option<CommonJson> {
                if values.is_empty() {
                    None
                } else {
                    Some(CommonJson::Arr(
                        values.iter().map(|v| CommonJson::Int(*v)).collect(),
                    ))
                }
            };
            save_section(
                data,
                gid,
                SECTION,
                &[
                    ("ng_words".to_string(), list_or_none(&words)),
                    ("blocked_users".to_string(), ids_or_none(&users)),
                    ("blocked_guilds".to_string(), ids_or_none(&guilds)),
                ],
            );
            let mut state = modal_state(data, interaction, ScreenKind::GlobalChat);
            if !state.fields.contains_key("channel_id") {
                state.fields.insert(
                    "channel_id".to_string(),
                    interaction.channel_id.get().to_string(),
                );
            }
            state.notice = Some(format!(
                "{} 荒らし対策を保存しました（NG ワード {} 件・ブロックしたユーザー {} 人・サーバー {} 件）。",
                crate::logic::support::emojis::SUCCESS,
                words.len(),
                users.len(),
                guilds.len()
            ));
            rerender_after_modal(ctx, data, interaction, state).await?;
        }
        "muted:mute" => {
            let raw = super::modal_value(interaction, "minutes");
            let state = modal_state(data, interaction, ScreenKind::Muted);
            let target = state
                .fields
                .get("mute_target")
                .and_then(|v| v.parse::<u64>().ok());
            let minutes: i64 = raw.trim().parse().unwrap_or(0);
            let (Some(target), true) = (target, minutes > 0) else {
                super::respond_ephemeral_modal(ctx, interaction, "対象と分数を指定してください。")
                    .await?;
                return Ok(true);
            };
            super::defer_modal(ctx, interaction, true).await?;
            let guild = GuildId::new(guild_id);
            let Some(role_id) = get_or_create_muted_role(ctx, guild).await else {
                super::followup_modal(
                    ctx,
                    interaction,
                    "Muted ロールを用意できませんでした。",
                    true,
                )
                .await?;
                return Ok(true);
            };
            let member = guild.member(ctx, UserId::new(target)).await;
            let added = match member {
                Ok(member) => member.add_role(ctx, role_id).await.is_ok(),
                Err(_) => false,
            };
            if !added {
                super::followup_modal(
                    ctx,
                    interaction,
                    "ロールを付与できませんでした。Botの権限を確認してください。",
                    true,
                )
                .await?;
                return Ok(true);
            }
            {
                let mut muted_state = data.support_ops.muted_state.lock().unwrap();
                muted_state.set_mute(
                    gid,
                    target as i64,
                    crate::logic::support::muted::MuteExpiry {
                        epoch: super::ops_state::now_unix() as f64 + (minutes * 60) as f64,
                        offset: 0,
                    },
                );
            }
            data.support_ops.save_muted_guild(gid);
            let name = ctx
                .cache
                .user(UserId::new(target))
                .map(|user| user.name.clone())
                .unwrap_or_else(|| target.to_string());
            super::followup_modal(
                ctx,
                interaction,
                &format!("{name} を {minutes}分間 Mutedにしました。"),
                true,
            )
            .await?;
        }
        "quest:manual" => {
            let title = super::modal_value(interaction, "title");
            let reward = super::modal_value(interaction, "reward");
            let url = super::modal_value(interaction, "url");
            let settings = quest_settings(data, gid);
            let item = crate::logic::support::quest::QuestItem {
                id: format!("manual:{}", super::ops_state::now_unix()),
                title: title.trim().to_string(),
                url: if url.trim().starts_with("http") {
                    url.trim().to_string()
                } else {
                    String::new()
                },
                reward: reward.trim().to_string(),
                reward_type: String::new(),
                game: String::new(),
                ends_at: None,
                image: None,
            };
            super::defer_modal(ctx, interaction, true).await?;
            match send_quest_item(ctx, &settings, &item).await {
                Ok(()) => {
                    let channel = settings
                        .channel_id
                        .map(|id| format!("<#{id}>"))
                        .unwrap_or_default();
                    super::followup_modal(
                        ctx,
                        interaction,
                        &format!("{channel} に通知を送信しました。"),
                        true,
                    )
                    .await?;
                }
                Err(error) => {
                    super::followup_modal(
                        ctx,
                        interaction,
                        &format!("{} {error}", crate::logic::support::emojis::FAILED),
                        true,
                    )
                    .await?;
                }
            }
        }
        _ => {
            if let Some(key) = rest.strip_prefix("ticketadv:ids:") {
                let raw = super::modal_value(interaction, "ids");
                let mut values: Vec<i64> = Vec::new();
                let mut invalid = false;
                for token in raw.replace(',', " ").split_whitespace() {
                    match token.parse::<i64>() {
                        Ok(value) if value > 0 => {
                            if !values.contains(&value) {
                                values.push(value);
                            }
                        }
                        _ => invalid = true,
                    }
                }
                if invalid {
                    super::respond_ephemeral_modal(
                        ctx,
                        interaction,
                        "ユーザーIDは数字で入力してください。",
                    )
                    .await?;
                    return Ok(true);
                }
                if values.len() > 25 {
                    super::respond_ephemeral_modal(
                        ctx,
                        interaction,
                        "ユーザーは最大25人まで設定できます。",
                    )
                    .await?;
                    return Ok(true);
                }
                let mut settings = ticket_settings(data, gid);
                match key {
                    "viewers" => settings.viewer_user_ids = values,
                    "viewer_roles" => settings.viewer_role_ids = values,
                    "operators" => settings.operator_user_ids = values,
                    "operator_roles" => settings.operator_role_ids = values,
                    _ => {}
                }
                save_ticket_settings(data, gid, &settings);
                let mut state = modal_state(data, interaction, ScreenKind::TicketAdvanced);
                state.notice = Some("ユーザー設定を更新しました。".to_string());
                rerender_after_modal(ctx, data, interaction, state).await?;
                return Ok(true);
            }
            if rest == "ticketadv:types" {
                let raw = super::modal_value(interaction, "types");
                let mut counter = 0i64;
                let types =
                    crate::logic::support::ticket::parse_ticket_types(&raw, &mut move || {
                        counter += 1;
                        counter.to_string()
                    });
                let mut settings = ticket_settings(data, gid);
                settings.types = types;
                save_ticket_settings(data, gid, &settings);
                let mut state = modal_state(data, interaction, ScreenKind::TicketAdvanced);
                state.notice =
                    Some("種別を更新しました。パネルは再送信すると反映されます。".to_string());
                rerender_after_modal(ctx, data, interaction, state).await?;
                return Ok(true);
            }
            if let Some(action_id) = rest.strip_prefix("botfixer:rate:") {
                let count_raw = super::modal_value(interaction, "count");
                let minutes_raw = super::modal_value(interaction, "minutes");
                match crate::logic::support::bot_fixer::apply_rate_input(&count_raw, &minutes_raw) {
                    Ok(input) => {
                        let mut settings = super::guard::load_settings(data, gid);
                        match input {
                            crate::logic::support::bot_fixer::RateInput::Remove => {
                                settings.rates.retain(|(id, _)| id != action_id);
                            }
                            crate::logic::support::bot_fixer::RateInput::Set {
                                count,
                                window_seconds,
                                ..
                            } => {
                                let rule = crate::logic::support::command_control::RateRule {
                                    count,
                                    window_seconds,
                                };
                                match settings.rates.iter_mut().find(|(id, _)| id == action_id) {
                                    Some(slot) => slot.1 = rule,
                                    None => settings.rates.push((action_id.to_string(), rule)),
                                }
                            }
                        }
                        save_command_settings(data, gid, &settings);
                        let mut state = modal_state(data, interaction, ScreenKind::BotFixer);
                        state.notice = Some("レート制限を更新しました。".to_string());
                        rerender_after_modal(ctx, data, interaction, state).await?;
                    }
                    Err(error) => {
                        super::respond_ephemeral_modal(ctx, interaction, &error).await?;
                    }
                }
                return Ok(true);
            }
            if rest == "botfixer:bot_rate" {
                let count_raw = super::modal_value(interaction, "count");
                let minutes_raw = super::modal_value(interaction, "minutes");
                let state = modal_state(data, interaction, ScreenKind::BotFixer);
                let Some(target) = state.fields.get("bot_target").cloned() else {
                    return Ok(true);
                };
                match crate::logic::support::bot_fixer::apply_rate_input(&count_raw, &minutes_raw) {
                    Ok(input) => {
                        let settings = bot_control_settings(data, gid);
                        let existing = settings
                            .iter()
                            .find(|(id, _)| *id == target)
                            .map(|(_, entry)| entry.clone());
                        let mut entry = existing.unwrap_or(
                            crate::logic::support::bot_control::BotControlEntry {
                                allowed_channel_ids: Vec::new(),
                                rate: None,
                            },
                        );
                        entry.rate = match input {
                            crate::logic::support::bot_fixer::RateInput::Remove => None,
                            crate::logic::support::bot_fixer::RateInput::Set {
                                count,
                                window_seconds,
                                ..
                            } => Some(crate::logic::support::command_control::RateRule {
                                count,
                                window_seconds,
                            }),
                        };
                        save_bot_control_entry(data, gid, &target, Some(&entry));
                        let mut state = state;
                        state.notice = Some("レート制限を更新しました。".to_string());
                        rerender_after_modal(ctx, data, interaction, state).await?;
                    }
                    Err(error) => {
                        super::respond_ephemeral_modal(ctx, interaction, &error).await?;
                    }
                }
                return Ok(true);
            }
            if let Some(platform) = rest.strip_prefix("sns:add:") {
                let raw = super::modal_value(interaction, "input");
                super::defer_modal(ctx, interaction, true).await?;
                match sns_lookup_add(ctx, data, gid, platform, &raw).await {
                    Ok(notice) => {
                        let mut state = modal_state(data, interaction, ScreenKind::Sns);
                        state.notice = Some(notice);
                        // モーダル後は新規メッセージで画面を出し直す。
                        let (embed, components) = render(ctx, data, &state);
                        let message = interaction
                            .create_followup(
                                ctx,
                                serenity::CreateInteractionResponseFollowup::new()
                                    .embed(embed)
                                    .components(components)
                                    .ephemeral(true),
                            )
                            .await?;
                        save_state(data, message.id.get(), state);
                    }
                    Err(error) => {
                        super::followup_modal(
                            ctx,
                            interaction,
                            &format!("{} {error}", crate::logic::support::emojis::FAILED),
                            true,
                        )
                        .await?;
                    }
                }
                return Ok(true);
            }
            return Ok(false);
        }
    }
    Ok(true)
}

/// SNS 購読の追加（検索して settings へ保存する）。
/// 元: SnsSupportMixin.sns_add_subscription + SnsClient.lookup。
async fn sns_lookup_add(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: i64,
    platform: &str,
    raw: &str,
) -> Result<String, String> {
    use crate::logic::support::sns::{
        parse_github_repo, parse_x_username, platform_meta, SnsSub, SNS_MAX_SEEN, SNS_MAX_SUBS,
    };
    let _ = ctx;
    let mut settings = sns_settings(data, guild_id);
    if settings.subs.len() >= SNS_MAX_SUBS {
        return Err(format!("登録できるのは{SNS_MAX_SUBS}件までです。"));
    }
    let transport = crate::shared::http::ReqwestTransport;
    let (key, name, uid, seen): (String, String, Option<String>, Vec<String>) = match platform {
        "youtube" => {
            let channel_id = resolve_youtube_channel(&transport, raw).await?;
            let feed_url =
                format!("https://www.youtube.com/feeds/videos.xml?channel_id={channel_id}");
            let (title, items) = fetch_feed(&transport, &feed_url, "youtube").await?;
            let seen = items.iter().map(|item| item.id.clone()).collect::<Vec<_>>();
            (channel_id, title, None, seen)
        }
        "x" => {
            let username = parse_x_username(raw).map_err(|error| error.0)?;
            let (uid, name, items) = fetch_x(&transport, &username).await?;
            let seen = items.iter().map(|item| item.id.clone()).collect::<Vec<_>>();
            (
                username.to_lowercase(),
                name,
                Some(uid).filter(|u| !u.is_empty()),
                seen,
            )
        }
        "github" => {
            let repo = parse_github_repo(raw).map_err(|error| error.0)?;
            let items = fetch_github(
                &transport,
                &repo,
                &crate::logic::support::sns::default_github_options(),
            )
            .await?;
            let seen = items.iter().map(|item| item.id.clone()).collect::<Vec<_>>();
            (repo.clone(), repo, None, seen)
        }
        "rss" => {
            let url =
                crate::logic::support::sns::normalize_rss_url(raw).map_err(|error| error.0)?;
            let (title, items) = fetch_feed(&transport, &url, "rss").await?;
            let seen = items.iter().map(|item| item.id.clone()).collect::<Vec<_>>();
            (
                url.clone(),
                if title.is_empty() { url } else { title },
                None,
                seen,
            )
        }
        _ => return Err("対応していないプラットフォームです。".to_string()),
    };
    if settings
        .subs
        .iter()
        .any(|sub| sub.platform == platform && sub.key == key)
    {
        return Err("そのアカウントはすでに登録されています。".to_string());
    }
    let seen: Vec<String> = seen
        .into_iter()
        .rev()
        .take(SNS_MAX_SEEN)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    settings.subs.push(SnsSub {
        platform: platform.to_string(),
        key,
        name: name.clone(),
        uid,
        seen,
        error: None,
        options: crate::logic::support::sns::default_github_options(),
    });
    save_sns_settings(data, guild_id, &settings);
    let label = platform_meta(platform)
        .map(|meta| meta.label)
        .unwrap_or(platform);
    Ok(format!("{label}「{name}」を追加しました。"))
}

/// YouTube の入力（URL / チャンネルID / ハンドル）からチャンネル ID を引く。
async fn resolve_youtube_channel(
    transport: &crate::shared::http::ReqwestTransport,
    raw: &str,
) -> Result<String, String> {
    use crate::shared::http::HttpTransport;
    let raw = raw.trim();
    if let Some(pos) = raw.find("channel/") {
        let rest = &raw[pos + "channel/".len()..];
        let id: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if !id.is_empty() {
            return Ok(id);
        }
    }
    if raw.starts_with("UC") && raw.len() == 24 {
        return Ok(raw.to_string());
    }
    let handle = raw
        .trim_start_matches("https://www.youtube.com/")
        .trim_start_matches("http://www.youtube.com/")
        .trim_start_matches('@');
    let handle: String = handle
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-' || *c == '.')
        .collect();
    if handle.is_empty() {
        return Err("チャンネルを特定できませんでした。".to_string());
    }
    let url = format!("https://www.youtube.com/@{handle}");
    let request = crate::shared::http::HttpRequest::get(&url);
    let response = transport
        .request(request)
        .await
        .map_err(|_| "チャンネル情報の取得に失敗しました。".to_string())?;
    let text = response.text();
    for marker in ["\"channelId\":\"", "\"externalId\":\"", "channel_id="] {
        if let Some(pos) = text.find(marker) {
            let rest = &text[pos + marker.len()..];
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if id.starts_with("UC") {
                return Ok(id);
            }
        }
    }
    Err("チャンネルを特定できませんでした。".to_string())
}

/// フィードを取得して (タイトル, アイテム) を返す。
async fn fetch_feed(
    transport: &crate::shared::http::ReqwestTransport,
    url: &str,
    kind: &str,
) -> Result<(String, Vec<crate::logic::support::sns::SnsItem>), String> {
    use crate::shared::http::HttpTransport;
    let request = crate::shared::http::HttpRequest::get(url);
    let response = transport
        .request(request)
        .await
        .map_err(|_| "フィードの取得に失敗しました。".to_string())?;
    if response.status >= 400 {
        return Err("フィードの取得に失敗しました。".to_string());
    }
    let text = response.text();
    let parsed = if kind == "youtube" {
        crate::logic::support::sns::parse_youtube_feed(&text)
    } else {
        crate::logic::support::sns::parse_generic_feed(&text)
    };
    parsed.map_err(|error| error.0)
}

/// HTTP レスポンスの JSON を sns の Json に変換する。
fn response_sns_json(
    response: &crate::shared::http::HttpResponse,
) -> Option<crate::logic::support::sns::Json> {
    let value = response.json()?;
    let ai_json = crate::features::general::ai_client::from_serde(&value);
    let common = super::ops_state::from_ai_json(&ai_json);
    Some(super::ops_state::to_sns(&common))
}

/// X（FxTwitter API）からプロフィールと投稿を取得する。
/// 元: SnsClient.x_fx_lookup_user / x_fx_posts。
pub async fn fetch_x(
    transport: &crate::shared::http::ReqwestTransport,
    username: &str,
) -> Result<(String, String, Vec<crate::logic::support::sns::SnsItem>), String> {
    use crate::shared::http::HttpTransport;
    let base = std::env::var("FXTWITTER_API_BASE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "https://api.fxtwitter.com".to_string());
    let base = base.trim().trim_end_matches('/');
    let profile_url = format!("{base}/2/profile/{username}");
    let response = transport
        .request(crate::shared::http::HttpRequest::get(&profile_url))
        .await
        .map_err(|_| "Xの取得に失敗しました。".to_string())?;
    if response.status == 404 {
        return Err("Xのアカウントが見つかりませんでした。".to_string());
    }
    if response.status == 429 {
        return Err(
            "FxTwitter APIのレート制限に達しました。しばらく待つと再開します。".to_string(),
        );
    }
    let profile_json = response_sns_json(&response);
    let (uid, name) = crate::logic::support::sns::parse_fx_profile(profile_json.as_ref(), username)
        .map_err(|error| error.0)?;
    let statuses_url = format!("{base}/2/profile/{username}/statuses");
    let response = transport
        .request(crate::shared::http::HttpRequest::get(&statuses_url))
        .await
        .map_err(|_| "Xの取得に失敗しました。".to_string())?;
    let statuses_json = response_sns_json(&response);
    let items = crate::logic::support::sns::parse_fx_statuses(statuses_json.as_ref(), username)
        .map_err(|error| error.0)?;
    Ok((uid, name, items))
}

/// GitHub API から PR / Issue / コミットを取得する。
/// 元: SnsClient.github_items（オンの種類だけ叩く）。
pub async fn fetch_github(
    transport: &crate::shared::http::ReqwestTransport,
    full_name: &str,
    options: &crate::logic::support::sns::GithubOptions,
) -> Result<Vec<crate::logic::support::sns::SnsItem>, String> {
    let mut items = Vec::new();
    if options.prs {
        let json = github_json(
            transport,
            &format!("/repos/{full_name}/pulls?state=all&sort=created&direction=desc&per_page=10"),
        )
        .await?;
        items.extend(crate::logic::support::sns::github_items_from_pulls(
            json.as_ref(),
            full_name,
        ));
    }
    if options.issues {
        let json = github_json(
            transport,
            &format!("/repos/{full_name}/issues?state=all&sort=created&direction=desc&per_page=10"),
        )
        .await?;
        items.extend(crate::logic::support::sns::github_items_from_issues(
            json.as_ref(),
            full_name,
        ));
    }
    if options.commits {
        let json = github_json(
            transport,
            &format!("/repos/{full_name}/commits?per_page=10"),
        )
        .await?;
        items.extend(crate::logic::support::sns::github_items_from_commits(
            json.as_ref(),
            full_name,
        ));
    }
    Ok(items)
}

/// GitHub API の JSON を1本取得する（元: SnsClient._github_json）。
async fn github_json(
    transport: &crate::shared::http::ReqwestTransport,
    path: &str,
) -> Result<Option<crate::logic::support::sns::Json>, String> {
    use crate::shared::http::HttpTransport;
    let url = format!("https://api.github.com{path}");
    let mut request = crate::shared::http::HttpRequest::get(&url)
        .with_header("Accept", "application/vnd.github+json")
        .with_header("X-GitHub-Api-Version", "2022-11-28");
    if let Ok(token) = std::env::var("GITHUB_TOKEN") {
        if !token.is_empty() {
            request = request.with_header("Authorization", format!("Bearer {token}"));
        }
    }
    let response = transport
        .request(request)
        .await
        .map_err(|_| "GitHub APIの取得に失敗しました。".to_string())?;
    if response.status == 404 {
        return Err("リポジトリが見つかりませんでした。".to_string());
    }
    if response.status == 403 {
        return Err("GitHub APIのレート制限に達した可能性があります。GITHUB_TOKEN を設定すると緩和されます。".to_string());
    }
    if response.status != 200 {
        return Err(format!(
            "GitHub APIがHTTP {}を返しました。",
            response.status
        ));
    }
    Ok(response_sns_json(&response))
}

/// 購読1件分の最新アイテムを取得する（ポーリング用）。
/// 元: SnsClient.poll。
pub async fn sns_poll_items(
    transport: &crate::shared::http::ReqwestTransport,
    sub: &crate::logic::support::sns::SnsSub,
) -> Result<Vec<crate::logic::support::sns::SnsItem>, String> {
    match sub.platform.as_str() {
        "youtube" => {
            let feed_url = format!(
                "https://www.youtube.com/feeds/videos.xml?channel_id={}",
                sub.key
            );
            let (_, items) = fetch_feed(transport, &feed_url, "youtube").await?;
            Ok(items)
        }
        "rss" => {
            let (_, items) = fetch_feed(transport, &sub.key, "rss").await?;
            Ok(items)
        }
        "github" => fetch_github(transport, &sub.key, &sub.options).await,
        "x" => {
            let (_, _, items) = fetch_x(transport, &sub.key).await?;
            Ok(items)
        }
        _ => Err("対応していないプラットフォームです。".to_string()),
    }
}

/// /support パネルの dispatch から BG 担当分を開く。
/// 戻り値 true = ここで処理した（panel 側は _missing にしない）。
pub async fn dispatch(
    ctx: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    selected: &str,
) -> Result<bool, Error> {
    let open = |kind: ScreenKind| open_screen_source(ctx, data, source, kind, |_| {});
    match selected {
        "sticky" => open(ScreenKind::Sticky).await?,
        "honeypot" => open(ScreenKind::Honeypot).await?,
        "vc_auto_start" => open(ScreenKind::VcAutoStart).await?,
        "voice_trigger" => open(ScreenKind::VoiceTrigger).await?,
        "role_panel" => open(ScreenKind::RolePanel).await?,
        "role_bulk" => open(ScreenKind::RoleBulk).await?,
        "auth_panel" => open(ScreenKind::Auth).await?,
        "auth_questions" => open(ScreenKind::AuthQuestions).await?,
        "ticket" => open(ScreenKind::Ticket).await?,
        "ticket_types" | "ticket_transcript" => open(ScreenKind::TicketAdvanced).await?,
        "ticket_assign" => open(ScreenKind::TicketAssignGuide).await?,
        "muted" | "muted_settings" => {
            let guild_id = source.guild_id().unwrap_or(serenity::GuildId::new(0));
            if !muted_allowed(ctx, data, guild_id, source.user().id)
                && !member_has_manage_roles(ctx, guild_id, source.user().id)
            {
                source
                    .respond_ephemeral(
                        ctx,
                        "管理ロールが設定されていないか、権限がありません。管理者による `/support` のパネルから「Muted」 の設定が必要です。",
                    )
                    .await?;
                return Ok(true);
            }
            open(ScreenKind::Muted).await?;
        }
        "globalchat" => {
            let channel_id = source.channel_id().get().to_string();
            open_screen_source(ctx, data, source, ScreenKind::GlobalChat, |state| {
                state.fields.insert("channel_id".to_string(), channel_id);
            })
            .await?;
        }
        "globalchat_mod" => match source {
            crate::features::action_source::ActionSource::Component(interaction) => {
                open_globalchat_moderation(ctx, data, interaction).await?;
            }
            _ => {
                let guild_id = source.guild_id().map(|g| g.get()).unwrap_or(0);
                source
                    .open_modal(ctx, globalchat_moderation_modal(data, guild_id as i64))
                    .await;
            }
        },
        "bot_fixer" => open(ScreenKind::BotFixer).await?,
        "bot_fixer_bots" => {
            open_screen_source(ctx, data, source, ScreenKind::BotFixer, |state| {
                state.fields.insert("area".to_string(), "bot".to_string());
            })
            .await?;
        }
        "bot_fixer_rates" => {
            open_screen_source(ctx, data, source, ScreenKind::BotFixer, |state| {
                state
                    .fields
                    .insert("purpose".to_string(), "rate".to_string());
            })
            .await?;
        }
        "quest_notify" => open(ScreenKind::Quest).await?,
        "quest_manual" => match source {
            crate::features::action_source::ActionSource::Component(interaction) => {
                open_quest_manual(ctx, data, interaction).await?;
            }
            _ => {
                source.open_modal(ctx, quest_manual_modal()).await;
            }
        },
        "sns_notify" => open(ScreenKind::Sns).await?,
        "sns_youtube" | "sns_x" | "sns_github" | "sns_rss" | "sns_youtube_live" => {
            let (platform, live) = match selected {
                "sns_youtube" => ("youtube", false),
                "sns_x" => ("x", false),
                "sns_github" => ("github", false),
                "sns_rss" => ("rss", false),
                _ => ("youtube", true),
            };
            open_screen_source(ctx, data, source, ScreenKind::Sns, |state| {
                state
                    .fields
                    .insert("platform".to_string(), platform.to_string());
                if live {
                    state.fields.insert("live".to_string(), "1".to_string());
                }
            })
            .await?;
        }
        "person_analysis" => open(ScreenKind::PersonAnalysis).await?,
        "server_analytics" => open(ScreenKind::ServerAnalytics).await?,
        "earthquake" => open(ScreenKind::Earthquake).await?,
        "worldbox_link" => open(ScreenKind::WorldboxLink).await?,
        "clear" => {
            open_clear_modal(ctx, source).await?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webhook_name_masks_banned_words() {
        assert_eq!(sanitize_webhook_name("discord"), "disc\u{200b}ord");
        assert_eq!(sanitize_webhook_name("Clyde"), "Cly\u{200b}de");
        assert_eq!(sanitize_webhook_name("everyone"), "everyoneさん");
        assert_eq!(sanitize_webhook_name("  "), "名無し");
        assert_eq!(sanitize_webhook_name("たろう"), "たろう");
    }

    #[test]
    fn kind_prefix_roundtrip() {
        for kind in [
            ScreenKind::Sticky,
            ScreenKind::TicketAdvanced,
            ScreenKind::WorldboxLink,
        ] {
            assert_eq!(kind_from_prefix(kind_prefix(kind)), Some(kind));
        }
    }
}
