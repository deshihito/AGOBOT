//! server_assist 各機能の設定画面（SettingsView 群）の Discord 配線。
//! 元: core/support/server_assist/ui.py
//!     core/support/server_assist/features/*.py（各 SettingsView）
//!
//! custom_id 体系（永続 View の代替）:
//! - チャンネル選択: `assist:cfg:{key}:ch:{field}`
//! - トグル: `assist:cfg:{key}:toggle:{field}`
//! - 循環ボタン: `assist:cfg:{key}:cycle:{field}`
//! - 文字列セレクト: `assist:cfg:{key}:sel:{field}`
//! - アクションボタン: `assist:cfg:{key}:act:{name}`
//! - ロールセレクト（customreplies）: `assist:cfg:{key}:rolesel:{which}`
//! - パネルへ戻る: `assist:cfg:back`
//! - モーダル: `assist:cfgm:{key}:{name}`
//!
//! 設定の読み書きは GuildSettingsStore のセクション（機能キー）へ接続する。
//! 選択中アイテムなどの画面状態は panel::PanelUiState に持つ。

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ChannelType, ComponentInteraction, CreateActionRow, CreateButton,
    CreateEmbed, CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    GuildId, InputTextStyle, ModalInteraction, Permissions, ReactionType, RoleId,
};

use super::followup_component;
use super::panel::PanelUiState;
use crate::features::{Data, Error};
use crate::logic::support::common::Json as CommonJson;
use crate::logic::support::server_assist::welcome as welcome_logic;
use crate::logic::support::server_assist::Json;

const COLOR: u32 = 0xFFFFFF;

// ---------------------------------------------------------------------
// 機能メタ（Python 版 FEATURE の label / description）
// ---------------------------------------------------------------------

/// 機能の表示名（Python 版 FEATURE.label）。
pub fn feature_label(key: &str) -> &'static str {
    match key {
        "welcome" => "参加・退出メッセージ",
        "autorole" => "自動ロール",
        "starboard" => "Starboard",
        "leveling" => "レベル報酬",
        "tempvoice" => "一時VC",
        "suggestions" => "提案箱",
        "polls" => "投票",
        "automod" => "AutoMod",
        "autothread" => "自動スレッド",
        "serverlog" => "サーバーログ",
        "embed" => "埋め込みビルダー",
        "stats" => "サーバースタッツ",
        "webhook" => "Webhookビルダー",
        "timed" => "タイマー告知",
        "warnings" => "警告",
        "autoreact" => "自動リアクション",
        "invites" => "招待トラッカー",
        "reactionroles" => "リアクションロール",
        "events" => "イベント",
        "stickyroles" => "ロール復元",
        "customreplies" => "カスタム返信",
        "shiritori_resident" => "常駐しりとり",
        "luna_ai" => "Luna AI",
        "applications" => "応募フォーム",
        _ => "機能",
    }
}

/// 設定画面を持つ機能キーか（panel の dispatch が使う）。
pub fn is_feature(key: &str) -> bool {
    matches!(
        key,
        "welcome"
            | "autorole"
            | "starboard"
            | "leveling"
            | "tempvoice"
            | "suggestions"
            | "polls"
            | "automod"
            | "autothread"
            | "serverlog"
            | "embed"
            | "stats"
            | "webhook"
            | "timed"
            | "warnings"
            | "autoreact"
            | "invites"
            | "reactionroles"
            | "events"
            | "stickyroles"
            | "customreplies"
            | "shiritori_resident"
            | "luna_ai"
            | "applications"
    )
}

/// 機能の説明（Python 版 FEATURE.description）。
fn feature_description(key: &str) -> &'static str {
    match key {
        "welcome" => "メンバーの参加・退出を、選んだチャンネルへお知らせします。",
        "autorole" => "メンバーが参加したときに、指定したロールを自動で付与します。",
        "starboard" => "リアクションが集まったメッセージを、Starboardチャンネルへ転載します。",
        "leveling" => "既存EXPのレベルに応じて、ロールを自動付与します。",
        "tempvoice" => "参加すると専用のボイスチャンネルを自動作成し、名前変更やロックができます。",
        "suggestions" => "サーバーへの提案を募集し、賛成・反対の票を集めます。",
        "polls" => "質問と選択肢から投票を作り、結果をその場で集計します。",
        "automod" => "招待リンク・外部リンク・メンションスパム・大文字スパム・連投・チャンネル横断のコピペ荒らしを自動削除します。",
        "autothread" => "指定したチャンネルの各メッセージにスレッドを作ります。",
        "serverlog" => "参加・退出、メッセージ削除、ロール/チャンネルの作成削除を記録します。",
        "embed" => "タイトル・本文・色・フッター・画像・フィールドを指定してEmbedを投稿します。",
        "stats" => "メンバー数・オンライン数・ブースト数をVC名に反映します。",
        "webhook" => "Webhookを使って、名前とアイコンを変えたメッセージを投稿します。",
        "timed" => "毎日決まった時刻の告知と、「10分後」などの一回限りのリマインダーを投稿します。",
        "warnings" => "メンバーへの警告を記録し、ログとDMで通知します。",
        "autoreact" => "指定チャンネルのメッセージに自動でリアクションを付けます。",
        "invites" => "新しいメンバーがどの招待リンクから参加したかを記録します。",
        "reactionroles" => "対象メッセージの絵文字リアクションでロールを付与・解除します。",
        "events" => "日時と場所を添えて、参加・不参加・未定を受け付けます。",
        "stickyroles" => "退出したメンバーのロールを保存し、再参加時に戻します。",
        "customreplies" => "言葉に反応して、Botが返信・リアクション・ロール付与をします。",
        "shiritori_resident" => "指定チャンネルの発言がそのまましりとりの手になる常駐モードです。",
        "luna_ai" => "指定チャンネルの会話に応答する常駐AIです。",
        "applications" => "スタッフ応募を受け付け、レビュー担当が承認・不承認を選べます。",
        _ => "",
    }
}

// ---------------------------------------------------------------------
// 共通ヘルパー
// ---------------------------------------------------------------------

/// 描画結果（Embed＋コンポーネント）。
pub struct Screen {
    pub embed: CreateEmbed,
    pub components: Vec<CreateActionRow>,
}

fn raw_section(data: &Data, guild_id: i64, key: &str) -> Json {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    data.guild_settings.get_section(guild_id, key)
}

/// 現在時刻（Unix 秒）。
fn now_epoch_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// 設定セクションへ項目を保存する（None は項目削除）。
fn save_pairs(data: &Data, guild_id: i64, key: &str, pairs: Vec<(String, Option<Json>)>) {
    let converted: Vec<(String, Option<CommonJson>)> = pairs
        .into_iter()
        .map(|(k, v)| (k, v.map(|j| super::from_assist(&j))))
        .collect();
    data.guild_settings
        .update_section(guild_id, key, &converted, data.monotonic_now());
}

fn save_one(data: &Data, guild_id: i64, key: &str, field: &str, value: Option<Json>) {
    save_pairs(data, guild_id, key, vec![(field.to_string(), value)]);
}

fn on_off(value: bool) -> &'static str {
    if value {
        "オン"
    } else {
        "オフ"
    }
}

/// チャンネルの表示（Python 版 channel_label）。
fn ch_label(channel_id: Option<i64>) -> String {
    match channel_id {
        Some(id) => format!("<#{}>", id),
        None => "未設定".to_string(),
    }
}

/// 説明文＋通知行（Python 版 notice_line）。
fn with_notice(description: String, notice: Option<&str>) -> String {
    match notice {
        Some(notice) if !notice.is_empty() => format!("{}\n\n**{}**", description, notice),
        _ => description,
    }
}

fn base_embed(key: &str, description: String, notice: Option<&str>) -> CreateEmbed {
    CreateEmbed::new()
        .title(feature_label(key))
        .description(with_notice(description, notice))
        .color(COLOR)
}

fn button(id: impl Into<String>, label: impl Into<String>, style: ButtonStyle) -> CreateButton {
    CreateButton::new(id.into())
        .label(label.into())
        .style(style)
}

fn toggle_button(id: String, label: &str, on: bool) -> CreateButton {
    let style = if on {
        ButtonStyle::Success
    } else {
        ButtonStyle::Secondary
    };
    button(id, format!("{}: {}", label, on_off(on)), style)
}

fn back_row() -> CreateActionRow {
    CreateActionRow::Buttons(vec![button(
        "assist:cfg:back",
        "サポートへ戻る",
        ButtonStyle::Secondary,
    )])
}

/// チャンネルセレクト行。current があれば既定選択にする。
fn channel_row(
    key: &str,
    field: &str,
    types: Vec<ChannelType>,
    current: Option<i64>,
    allow_empty: bool,
) -> CreateActionRow {
    let menu = CreateSelectMenu::new(
        format!("assist:cfg:{key}:ch:{field}"),
        CreateSelectMenuKind::Channel {
            channel_types: Some(types),
            default_channels: current.map(|id| vec![ChannelId::new(id as u64)]),
        },
    )
    .placeholder("チャンネルを選択")
    .min_values(if allow_empty { 0 } else { 1 })
    .max_values(1);
    CreateActionRow::SelectMenu(menu)
}

fn text_channel_row(
    key: &str,
    field: &str,
    current: Option<i64>,
    allow_empty: bool,
) -> CreateActionRow {
    channel_row(
        key,
        field,
        vec![ChannelType::Text, ChannelType::News, ChannelType::Forum],
        current,
        allow_empty,
    )
}

/// 文字列セレクト行。
fn string_row(
    key: &str,
    field: &str,
    placeholder: &str,
    options: Vec<CreateSelectMenuOption>,
) -> CreateActionRow {
    CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            format!("assist:cfg:{key}:sel:{field}"),
            CreateSelectMenuKind::String { options },
        )
        .placeholder(placeholder)
        .min_values(1)
        .max_values(1),
    )
}

/// Bot のそのチャンネルでの権限（キャッシュのギルド情報から計算）。
async fn bot_channel_permissions(ctx: &serenity::Context, channel_id: i64) -> Option<Permissions> {
    let channel = ctx
        .http
        .get_channel(ChannelId::new(channel_id as u64))
        .await
        .ok()?;
    let serenity::Channel::Guild(guild_channel) = channel else {
        return None;
    };
    let guild = ctx.cache.guild(guild_channel.guild_id)?;
    let bot_id = ctx.cache.current_user().id;
    let bot_member = guild.members.get(&bot_id)?;
    Some(guild.user_permissions_in(&guild_channel, bot_member))
}

/// Bot がそのチャンネルへ送信できるか（Python 版 AssistChannelSelect の
/// check="send"）。チャンネルが取れない場合は false。
async fn bot_can_send(ctx: &serenity::Context, channel_id: i64) -> bool {
    bot_channel_permissions(ctx, channel_id)
        .await
        .map(|p| p.send_messages())
        .unwrap_or(false)
}

/// Bot がそのチャンネルで Webhook を管理できるか。
async fn bot_can_manage_webhooks(ctx: &serenity::Context, channel_id: i64) -> bool {
    bot_channel_permissions(ctx, channel_id)
        .await
        .map(|p| p.manage_webhooks())
        .unwrap_or(false)
}

/// Bot がその VC を管理できるか（stats 用）。
async fn bot_can_manage_channel(ctx: &serenity::Context, channel_id: i64) -> bool {
    bot_channel_permissions(ctx, channel_id)
        .await
        .map(|p| p.manage_channels())
        .unwrap_or(false)
}

/// Bot 自身がロールを付与できるか（Python 版 can_assign_roles）。
/// Bot の最上位ロールより下で、Bot にロール管理権限があるロールだけ。
fn assignable_role_ids(ctx: &serenity::Context, guild_id: GuildId) -> Vec<i64> {
    let Some(guild) = ctx.cache.guild(guild_id) else {
        return Vec::new();
    };
    let bot_id = ctx.cache.current_user().id;
    let Some(bot_member) = guild.members.get(&bot_id) else {
        return Vec::new();
    };
    let bot_top = bot_member
        .roles
        .iter()
        .filter_map(|r| guild.roles.get(r))
        .map(|r| r.position)
        .max()
        .unwrap_or(0);
    // Bot にロール管理（または管理者）権限があるか。@everyone ロールも見る。
    let role_grants_manage =
        |role: &serenity::Role| role.permissions.manage_roles() || role.permissions.administrator();
    let can_manage = bot_member
        .roles
        .iter()
        .any(|r| guild.roles.get(r).map(role_grants_manage).unwrap_or(false))
        || guild
            .roles
            .get(&RoleId::new(guild_id.get()))
            .map(role_grants_manage)
            .unwrap_or(false);
    if !can_manage {
        return Vec::new();
    }
    guild
        .roles
        .values()
        .filter(|role| !role.managed && role.id.get() != guild_id.get() && role.position < bot_top)
        .map(|role| role.id.get() as i64)
        .collect()
}

/// ロール ID が Bot に付与可能か（Python 版 can_assign_roles の対象判定）。
fn can_assign(ctx: &serenity::Context, guild_id: GuildId, role_ids: &[i64]) -> bool {
    let assignable = assignable_role_ids(ctx, guild_id);
    role_ids.iter().all(|id| assignable.contains(id))
}

// ---------------------------------------------------------------------
// 画面の描画ディスパッチ
// ---------------------------------------------------------------------

/// 設定画面を開く/再描画する（Python 版 AssistFeatureView の表示）。
pub async fn open_feature(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut PanelUiState,
    key: &str,
    notice: Option<String>,
) -> Result<(), Error> {
    state.feature = Some(key.to_string());
    let Some(guild_id) = interaction.guild_id else {
        return super::respond_ephemeral(ctx, interaction, "サーバー内で実行してください。").await;
    };
    let screen = render(ctx, data, guild_id, state, key, notice.as_deref()).await;
    crate::shared::cv2::respond_update(
        &ctx.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&screen.embed, &screen.components),
    )
    .await?;
    Ok(())
}

/// 設定画面を実行委譲起点で開く（バッチ BT）。パネルメッセージを
/// 編集できない起点では、新しい ephemeral メッセージとして出し、
/// 状態はそのメッセージ ID で登録する（Python 版 dispatch 経由の
/// show_feature が新しい View を送るのと同じ結果）。
pub async fn open_feature_new(
    ctx: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    state: &mut super::panel::PanelUiState,
    key: &str,
    notice: Option<String>,
) -> Result<(), Error> {
    state.feature = Some(key.to_string());
    let Some(guild_id) = source.guild_id() else {
        return source
            .respond_ephemeral(ctx, "サーバー内で実行してください。")
            .await;
    };
    let screen = render(ctx, data, guild_id, state, key, notice.as_deref()).await;
    if let Some(message) = source
        .respond_cv2(
            ctx,
            &crate::shared::cv2::panel_data(&screen.embed, &screen.components),
            true,
        )
        .await
    {
        super::panel::save_state(data, message.id.get(), state.clone());
    }
    Ok(())
}

/// 現在開いている設定画面を再描画する（モーダル送信後など）。
pub async fn refresh_screen(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &PanelUiState,
    notice: Option<String>,
) -> Result<(), Error> {
    let Some(key) = state.feature.clone() else {
        return Ok(());
    };
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let screen = render(ctx, data, guild_id, state, &key, notice.as_deref()).await;
    crate::shared::cv2::respond_update(
        &ctx.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&screen.embed, &screen.components),
    )
    .await?;
    Ok(())
}

async fn render(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    state: &PanelUiState,
    key: &str,
    notice: Option<&str>,
) -> Screen {
    let gid = guild_id.get() as i64;
    match key {
        "welcome" => render_welcome(data, gid, notice),
        "autorole" => render_autorole(ctx, data, guild_id, notice),
        "starboard" => render_starboard(data, gid, notice),
        "leveling" => render_leveling(data, gid, notice),
        "tempvoice" => render_tempvoice(data, gid, notice),
        "suggestions" => render_suggestions(data, gid, notice),
        "polls" => render_polls(data, gid, notice),
        "events" => render_events(data, gid, notice),
        "applications" => render_applications(data, gid, notice),
        "automod" => render_automod(data, gid, notice),
        "autothread" => render_autothread(data, gid, notice),
        "autoreact" => render_autoreact(data, gid, notice),
        "invites" => render_invites(data, gid, notice),
        "serverlog" => render_serverlog(data, gid, notice),
        "stats" => render_stats(data, gid, notice),
        "stickyroles" => render_stickyroles(data, gid, notice),
        "reactionroles" => render_reactionroles(data, gid, notice),
        "warnings" => render_warnings(ctx, data, guild_id, notice),
        "timed" => render_timed(data, gid, state, notice),
        "customreplies" => render_customreplies(ctx, data, guild_id, state, notice),
        "embed" => render_embedbuilder(data, gid, notice),
        "webhook" => render_webhookbuilder(data, gid, notice),
        "shiritori_resident" => render_shiritori(data, gid, state, notice),
        "luna_ai" => render_luna(data, gid, notice),
        _ => Screen {
            embed: base_embed(key, feature_description(key).to_string(), notice),
            components: vec![back_row()],
        },
    }
}

// ---------------------------------------------------------------------
// 各機能の設定画面（Python 版 SettingsView 群の embed + 項目配置）
// ---------------------------------------------------------------------

use crate::logic::support::server_assist::{
    applications as applications_logic, automod, autoreact, autorole, autothread, customreplies,
    embedbuilder, events as events_logic, invites, leveling, luna_ai, polls, reactionroles,
    serverlog, shiritori_resident, starboard, stats, stickyroles, suggestions, tempvoice, timed,
    truncate_chars, warnings as warnings_logic, webhookbuilder,
};

fn cid(key: &str, kind: &str, name: &str) -> String {
    format!("assist:cfg:{key}:{kind}:{name}")
}

fn render_welcome(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = welcome_logic::KEY;
    let s = welcome_logic::settings(&raw_section(data, gid, key));
    let theme_label = welcome_logic::CARD_THEMES
        .iter()
        .find(|t| t.key == s.welcome_image_theme)
        .map(|t| t.label)
        .unwrap_or("");
    let description = format!(
        "メンバーが参加・退出したときに、設定したチャンネルへお知らせします。\
         \n\n**参加メッセージ**: {} / 送信先: {}\
         \n**退出メッセージ**: {} / 送信先: {}\
         \n**画像カード**: {} / テーマ: {}\
         \n\n使える置き換え: {{user}} / {{name}} / {{server}} / {{count}} / {{id}}",
        on_off(s.welcome_enabled),
        ch_label(s.welcome_channel_id),
        on_off(s.goodbye_enabled),
        ch_label(s.goodbye_channel_id),
        on_off(s.welcome_image_enabled),
        theme_label,
    );
    let mut embed = base_embed(key, description, notice);
    embed = embed
        .field(
            "参加メッセージの文面",
            truncate_chars(&s.welcome_message, 400),
            false,
        )
        .field(
            "退出メッセージの文面",
            truncate_chars(&s.goodbye_message, 400),
            false,
        );
    Screen {
        embed,
        components: vec![
            text_channel_row(key, "welcome_channel_id", s.welcome_channel_id, true),
            text_channel_row(key, "goodbye_channel_id", s.goodbye_channel_id, true),
            CreateActionRow::Buttons(vec![
                toggle_button(
                    cid(key, "toggle", "welcome_enabled"),
                    "参加メッセージ",
                    s.welcome_enabled,
                ),
                toggle_button(
                    cid(key, "toggle", "goodbye_enabled"),
                    "退出メッセージ",
                    s.goodbye_enabled,
                ),
                button(
                    cid(key, "act", "edit_welcome"),
                    "参加の文面",
                    ButtonStyle::Primary,
                ),
                button(
                    cid(key, "act", "edit_goodbye"),
                    "退出の文面",
                    ButtonStyle::Primary,
                ),
                button(
                    cid(key, "act", "test"),
                    "テスト送信",
                    ButtonStyle::Secondary,
                ),
            ]),
            CreateActionRow::Buttons(vec![
                toggle_button(
                    cid(key, "toggle", "welcome_image_enabled"),
                    "画像カード",
                    s.welcome_image_enabled,
                ),
                button(
                    cid(key, "cycle", "welcome_image_theme"),
                    format!("画像テーマ切替: {}", theme_label),
                    ButtonStyle::Secondary,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_autorole(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    notice: Option<&str>,
) -> Screen {
    let key = autorole::KEY;
    let gid = guild_id.get() as i64;
    let s = autorole::settings(&raw_section(data, gid, key));
    let role_text = if s.role_ids.is_empty() {
        "未設定".to_string()
    } else {
        s.role_ids
            .iter()
            .map(|id| format!("<@&{}>", id))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let description = format!(
        "メンバーが参加したときに、選んだロールを自動で付与します。\
         \n\n**状態**: {}\n**BOTにも付与**: {}\n**付与するロール**: {}\
         \n\nBotの最上位ロールより下のロールだけ選べます。管理者専用ロールなど、意図しない権限は付与しないでください。",
        on_off(s.enabled),
        on_off(s.include_bots),
        role_text,
    );
    // 付与可能ロールの候補（最大25件）。
    let assignable = assignable_role_ids(ctx, guild_id);
    let guild = ctx.cache.guild(guild_id);
    let mut options: Vec<CreateSelectMenuOption> = Vec::new();
    if let Some(guild) = &guild {
        for role_id in assignable.iter().take(25) {
            if let Some(role) = guild.roles.get(&RoleId::new(*role_id as u64)) {
                let mut option = CreateSelectMenuOption::new(&role.name, role_id.to_string());
                if s.role_ids.contains(role_id) {
                    option = option.default_selection(true);
                }
                options.push(option);
            }
        }
    }
    let select_row = if options.is_empty() {
        CreateActionRow::Buttons(vec![button(
            "assist:cfg:autorole:sel:role_ids",
            "設定できるロールがありません",
            ButtonStyle::Secondary,
        )
        .disabled(true)])
    } else {
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                cid(key, "sel", "role_ids"),
                CreateSelectMenuKind::String { options },
            )
            .placeholder("自動付与するロール（最大10個）")
            .min_values(0)
            .max_values(10),
        )
    };
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            select_row,
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "自動ロール", s.enabled),
                toggle_button(
                    cid(key, "toggle", "include_bots"),
                    "BOTにも付与",
                    s.include_bots,
                ),
                button(
                    cid(key, "act", "test"),
                    "自分に適用して確認",
                    ButtonStyle::Secondary,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_starboard(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = starboard::KEY;
    let s = starboard::settings(&raw_section(data, gid, key));
    let description = format!(
        "リアクションが集まったメッセージを、別のチャンネルへ転載します。\
         \n\n**状態**: {}\n**送信先**: {}\n**絵文字**: {}\n**しきい値**: {} 個\
         \n**自分のメッセージへのリアクション**: {}",
        on_off(s.enabled),
        ch_label(s.channel_id),
        s.emoji,
        s.threshold,
        if s.allow_self { "許可" } else { "無視" },
    );
    let mut emoji_options: Vec<CreateSelectMenuOption> = starboard::EMOJIS
        .iter()
        .map(|e| {
            let mut o = CreateSelectMenuOption::new(*e, *e);
            if *e == s.emoji {
                o = o.default_selection(true);
            }
            o
        })
        .collect();
    if !starboard::EMOJIS.contains(&s.emoji.as_str()) {
        emoji_options.insert(
            0,
            CreateSelectMenuOption::new(&s.emoji, &s.emoji).default_selection(true),
        );
    }
    let threshold_options: Vec<CreateSelectMenuOption> = (1..=10)
        .map(|n| {
            let mut o = CreateSelectMenuOption::new(format!("{} 個", n), n.to_string());
            if n == s.threshold {
                o = o.default_selection(true);
            }
            o
        })
        .collect();
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, true),
            string_row(key, "emoji", "絵文字を選択", emoji_options),
            string_row(key, "threshold", "しきい値を選択", threshold_options),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "Starboard", s.enabled),
                toggle_button(
                    cid(key, "toggle", "allow_self"),
                    "自己リアクション",
                    s.allow_self,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_leveling(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = leveling::KEY;
    let s = leveling::settings(&raw_section(data, gid, key));
    let description = format!(
        "既存のEXPレベルアップに合わせて、ロールを自動付与します。\
         \n\n**状態**: {}\n**レベル報酬**: {}\
         \n\n到達したレベル以下で一番高い報酬を1つ付与します。レベルアップ通知の送信先や画像は、/support の「レベルアップ通知（EXP）」で設定してください。",
        on_off(s.enabled),
        leveling::rewards_summary(&s.role_rewards),
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "レベル報酬", s.enabled),
                button(
                    cid(key, "act", "edit_rewards"),
                    "レベル報酬を設定",
                    ButtonStyle::Primary,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_tempvoice(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = tempvoice::KEY;
    let s = tempvoice::settings(&raw_section(data, gid, key));
    let limit_text = if s.user_limit == 0 {
        "無制限".to_string()
    } else {
        s.user_limit.to_string()
    };
    let description = format!(
        "指定したVCに参加すると、専用のVCを作成して移動します。\
         \n\n**状態**: {}\n**作成用VC**: {}\n**名前**: {}\n**既定の人数上限**: {}\
         \n\n作成されたVCのパネルから、名前変更・人数制限・ロック・削除ができます。",
        on_off(s.enabled),
        ch_label(s.join_channel_id),
        s.name_template,
        limit_text,
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            channel_row(
                key,
                "join_channel_id",
                vec![ChannelType::Voice, ChannelType::Stage],
                s.join_channel_id,
                true,
            ),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "一時VC", s.enabled),
                button(
                    cid(key, "act", "edit_template"),
                    "名前テンプレート",
                    ButtonStyle::Primary,
                ),
                button(
                    cid(key, "act", "edit_limit"),
                    "既定人数上限",
                    ButtonStyle::Primary,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_suggestions(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = suggestions::KEY;
    let s = suggestions::settings(&raw_section(data, gid, key));
    let description = format!(
        "サーバーへの提案を募集するパネルを設置します。\
         \n\n**状態**: {}\n**提案先**: {}\
         \n\n投稿された提案は、誰でも賛成・反対に投票できます。",
        on_off(s.enabled),
        ch_label(s.channel_id),
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, true),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "提案箱", s.enabled),
                button(
                    cid(key, "act", "post_panel"),
                    "パネルを送信",
                    ButtonStyle::Primary,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_polls(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = polls::KEY;
    let s = polls::settings(&raw_section(data, gid, key));
    let description = format!(
        "投票パネルを設置し、質問と選択肢から投票を作れるようにします。\
         \n\n**状態**: {}\n**投稿先**: {}\n**選択方式**: {}\
         \n\n結果は投票メッセージにその場で表示されます。",
        on_off(s.enabled),
        ch_label(s.channel_id),
        if s.multiple {
            "複数選択"
        } else {
            "1つ選択"
        },
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, false),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "multiple"), "複数選択", s.multiple),
                toggle_button(cid(key, "toggle", "enabled"), "投票", s.enabled),
                button(
                    cid(key, "act", "post_panel"),
                    "パネルを送信",
                    ButtonStyle::Primary,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_events(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = events_logic::KEY;
    let s = events_logic::settings(&raw_section(data, gid, key));
    let description = format!(
        "イベントパネルを設置し、参加・不参加・未定を受け付けます。\
         \n\n**状態**: {}\n**投稿先**: {}\n**公式イベント連携**: {}\
         \n\n連携オンでは、日時が読めるイベントをDiscordの予定イベントにも作成し、終了時に削除します。終了は作成者か「サーバーの管理」権限を持つ人が操作できます。",
        on_off(s.enabled),
        ch_label(s.channel_id),
        on_off(s.sync_scheduled),
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, false),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "イベント", s.enabled),
                toggle_button(
                    cid(key, "toggle", "sync_scheduled"),
                    "公式イベント連携",
                    s.sync_scheduled,
                ),
                button(
                    cid(key, "act", "post_panel"),
                    "パネルを送信",
                    ButtonStyle::Primary,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_applications(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = applications_logic::KEY;
    let s = applications_logic::settings(&raw_section(data, gid, key));
    let description = format!(
        "スタッフ応募のパネルとレビュー導線を設定します。\
         \n\n**状態**: {}\n**応募パネル**: {}\n**レビュー先**: {}\
         \n\n応募はレビュー先へ届き、承認・保留・不承認を選べます。",
        on_off(s.enabled),
        ch_label(s.panel_channel_id),
        ch_label(s.review_channel_id),
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "panel_channel_id", s.panel_channel_id, false),
            text_channel_row(key, "review_channel_id", s.review_channel_id, false),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "応募フォーム", s.enabled),
                button(
                    cid(key, "act", "post_panel"),
                    "パネルを送信",
                    ButtonStyle::Primary,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_automod(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = automod::KEY;
    let s = automod::settings(&raw_section(data, gid, key));
    let spam_text = if s.spam_count > 0 {
        format!(
            "{}秒間に{}件以上 / 同一内容{}回",
            automod::SPAM_WINDOW_SECONDS as i64,
            s.spam_count,
            automod::SPAM_DUP_COUNT
        )
    } else {
        "オフ".to_string()
    };
    let cross_text = if s.cross_count > 0 {
        format!(
            "{}秒間に同一内容{}件（複数チャンネル）",
            automod::CROSS_WINDOW_SECONDS as i64,
            s.cross_count
        )
    } else {
        "オフ".to_string()
    };
    let raid_text = if s.raid_users > 0 {
        format!("同一内容を{}人以上", s.raid_users)
    } else {
        "オフ".to_string()
    };
    let description = format!(
        "荒らし対策のフィルターです。管理者と「メッセージの管理」権限を持つ人は対象外です。\
         \n\n**状態**: {}\n**ログ**: {}\n**招待リンク**: {}\n**外部リンク**: {}\
         \n**メンション**: {}\n**大文字**: {}\n**連投検知**: {}\n**横断連投**: {}\
         \n**コピペ荒らし**: {}\n**タイムアウト**: {}",
        on_off(s.enabled),
        ch_label(s.log_channel_id),
        if s.block_invites { "削除" } else { "許可" },
        if s.block_links { "削除" } else { "許可" },
        if s.max_mentions == 0 {
            "制限なし".to_string()
        } else {
            s.max_mentions.to_string()
        },
        if s.caps_percent == 0 {
            "チェックなし".to_string()
        } else {
            format!("{}%", s.caps_percent)
        },
        spam_text,
        cross_text,
        raid_text,
        if s.timeout_minutes == 0 {
            "なし".to_string()
        } else {
            format!("{}分", s.timeout_minutes)
        },
    );
    let mention_options = [
        (0, "制限なし"),
        (3, "3件まで"),
        (5, "5件まで"),
        (10, "10件まで"),
    ]
    .iter()
    .map(|(v, label)| {
        let mut o = CreateSelectMenuOption::new(*label, v.to_string());
        if *v == s.max_mentions {
            o = o.default_selection(true);
        }
        o
    })
    .collect();
    let caps_options = [
        (0, "チェックなし"),
        (50, "50%以上"),
        (70, "70%以上"),
        (90, "90%以上"),
    ]
    .iter()
    .map(|(v, label)| {
        let mut o = CreateSelectMenuOption::new(*label, v.to_string());
        if *v == s.caps_percent {
            o = o.default_selection(true);
        }
        o
    })
    .collect();
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "log_channel_id", s.log_channel_id, true),
            string_row(key, "max_mentions", "メンション制限", mention_options),
            string_row(key, "caps_percent", "大文字チェック", caps_options),
            CreateActionRow::Buttons(vec![
                button(
                    cid(key, "cycle", "timeout_minutes"),
                    format!(
                        "タイムアウト: {}",
                        if s.timeout_minutes == 0 {
                            "なし".into()
                        } else {
                            format!("{}分", s.timeout_minutes)
                        }
                    ),
                    ButtonStyle::Secondary,
                ),
                button(
                    cid(key, "cycle", "spam_count"),
                    format!(
                        "連投検知: {}",
                        if s.spam_count == 0 {
                            "オフ".into()
                        } else {
                            format!("{}件", s.spam_count)
                        }
                    ),
                    ButtonStyle::Secondary,
                ),
                button(
                    cid(key, "cycle", "cross_count"),
                    format!(
                        "横断連投: {}",
                        if s.cross_count == 0 {
                            "オフ".into()
                        } else {
                            format!("{}件", s.cross_count)
                        }
                    ),
                    ButtonStyle::Secondary,
                ),
                button(
                    cid(key, "cycle", "raid_users"),
                    format!(
                        "コピペ荒らし: {}",
                        if s.raid_users == 0 {
                            "オフ".into()
                        } else {
                            format!("{}人", s.raid_users)
                        }
                    ),
                    ButtonStyle::Secondary,
                ),
            ]),
            CreateActionRow::Buttons(vec![
                toggle_button(
                    cid(key, "toggle", "block_invites"),
                    "招待リンクの削除",
                    s.block_invites,
                ),
                toggle_button(
                    cid(key, "toggle", "block_links"),
                    "外部リンクの削除",
                    s.block_links,
                ),
                toggle_button(cid(key, "toggle", "enabled"), "AutoMod", s.enabled),
            ]),
            back_row(),
        ],
    }
}

fn render_autothread(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = autothread::KEY;
    let s = autothread::settings(&raw_section(data, gid, key));
    let archive_label = autothread::ARCHIVE_CHOICES
        .iter()
        .find(|(m, _)| *m == s.archive_minutes)
        .map(|(_, label)| *label)
        .unwrap_or("");
    let description = format!(
        "指定したチャンネルにメッセージが投稿されると、自動でスレッドを作ります。\
         \n\n**状態**: {}\n**対象チャンネル**: {}\n**自動アーカイブ**: {}\
         \n\nBotのメッセージは対象外です。Botに「公開スレッドを作成」権限が必要です。",
        on_off(s.enabled),
        ch_label(s.channel_id),
        archive_label,
    );
    let options: Vec<CreateSelectMenuOption> = autothread::ARCHIVE_CHOICES
        .iter()
        .map(|(minutes, label)| {
            let mut o = CreateSelectMenuOption::new(*label, minutes.to_string());
            if *minutes == s.archive_minutes {
                o = o.default_selection(true);
            }
            o
        })
        .collect();
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, false),
            string_row(key, "archive_minutes", "自動アーカイブの時間", options),
            CreateActionRow::Buttons(vec![toggle_button(
                cid(key, "toggle", "enabled"),
                "自動スレッド",
                s.enabled,
            )]),
            back_row(),
        ],
    }
}

fn render_autoreact(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = autoreact::KEY;
    let s = autoreact::settings(&raw_section(data, gid, key));
    let emojis = if s.emojis.is_empty() {
        "未設定".to_string()
    } else {
        s.emojis.join(" ")
    };
    let description = format!(
        "指定したチャンネルのユーザー投稿へ、自動でリアクションを付けます。\
         \n\n**状態**: {}\n**対象チャンネル**: {}\n**リアクション**: {}\
         \n\n最大{}個まで。Botの投稿は対象外です。",
        on_off(s.enabled),
        ch_label(s.channel_id),
        truncate_chars(&emojis, 1000),
        autoreact::MAX_EMOJIS,
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, false),
            CreateActionRow::Buttons(vec![
                button(
                    cid(key, "act", "edit_emojis"),
                    "リアクションを設定",
                    ButtonStyle::Primary,
                ),
                toggle_button(cid(key, "toggle", "enabled"), "自動リアクション", s.enabled),
            ]),
            back_row(),
        ],
    }
}

fn render_invites(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = invites::KEY;
    let s = invites::settings(&raw_section(data, gid, key));
    let description = format!(
        "新しいメンバーがどの招待リンクから参加したかをログに残します。\
         \n\n**状態**: {}\n**送信先**: {}\
         \n\nBotに「サーバーの管理」権限が必要です。",
        on_off(s.enabled),
        ch_label(s.channel_id),
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, true),
            CreateActionRow::Buttons(vec![toggle_button(
                cid(key, "toggle", "enabled"),
                "招待トラッカー",
                s.enabled,
            )]),
            back_row(),
        ],
    }
}

fn render_serverlog(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = serverlog::KEY;
    let s = serverlog::settings(&raw_section(data, gid, key));
    let description = format!(
        "サーバー内の出来事をログチャンネルへ記録します。\
         \n\n**状態**: {}\n**送信先**: {}\n**参加**: {}\n**退出**: {}\
         \n**メッセージ削除**: {}\n**ロール**: {}\n**チャンネル**: {}",
        on_off(s.enabled),
        ch_label(s.channel_id),
        on_off(s.log_joins),
        on_off(s.log_leaves),
        on_off(s.log_message_delete),
        on_off(s.log_roles),
        on_off(s.log_channels),
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, true),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "サーバーログ", s.enabled),
                toggle_button(cid(key, "toggle", "log_joins"), "参加", s.log_joins),
                toggle_button(cid(key, "toggle", "log_leaves"), "退出", s.log_leaves),
            ]),
            CreateActionRow::Buttons(vec![
                toggle_button(
                    cid(key, "toggle", "log_message_delete"),
                    "削除",
                    s.log_message_delete,
                ),
                toggle_button(cid(key, "toggle", "log_roles"), "ロール", s.log_roles),
                toggle_button(
                    cid(key, "toggle", "log_channels"),
                    "チャンネル",
                    s.log_channels,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_stats(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = stats::KEY;
    let s = stats::settings(&raw_section(data, gid, key));
    let description = format!(
        "既存のボイスチャンネル名を、定期的にサーバー統計へ更新します。\
         \n\n**状態**: {}\n**メンバー数**: {}\n**オンライン数**: {}\n**ブースト数**: {}\
         \n\n更新間隔は10分です。チャンネル名の変更には「チャンネルの管理」権限が必要です。",
        on_off(s.enabled),
        ch_label(s.member_channel_id),
        ch_label(s.online_channel_id),
        ch_label(s.boost_channel_id),
    );
    let vc_types = vec![ChannelType::Voice, ChannelType::Stage];
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            channel_row(
                key,
                "member_channel_id",
                vc_types.clone(),
                s.member_channel_id,
                true,
            ),
            channel_row(
                key,
                "online_channel_id",
                vc_types.clone(),
                s.online_channel_id,
                true,
            ),
            channel_row(key, "boost_channel_id", vc_types, s.boost_channel_id, true),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "サーバースタッツ", s.enabled),
                button(
                    cid(key, "act", "update_now"),
                    "今すぐ更新",
                    ButtonStyle::Success,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_stickyroles(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = stickyroles::KEY;
    let s = stickyroles::settings(&raw_section(data, gid, key));
    let description = format!(
        "退出したメンバーのロールを保存し、再参加時に戻します。\
         \n\n**状態**: {}\n**BOTを除外**: {}\
         \n\nBotの最上位ロール以上、managedロール、@everyoneは復元しません。ロールを戻すには「ロールの管理」権限が必要です。",
        on_off(s.enabled),
        on_off(s.ignore_bots),
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "ロール復元", s.enabled),
                toggle_button(
                    cid(key, "toggle", "ignore_bots"),
                    "BOTを除外",
                    s.ignore_bots,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_reactionroles(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = reactionroles::KEY;
    let s = reactionroles::settings(&raw_section(data, gid, key));
    let message = match (s.channel_id, s.message_id) {
        (Some(c), Some(m)) => format!("https://discord.com/channels/{}/{}/{}", gid, c, m),
        _ => "未設定".to_string(),
    };
    let lines = if s.mappings.is_empty() {
        "マッピングはありません。".to_string()
    } else {
        s.mappings
            .iter()
            .map(|(emoji, role_id)| format!("{} → <@&{}>", emoji, role_id))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let description = format!(
        "対象メッセージに絵文字リアクションすると、対応するロールを付与します。リアクションを外すとロールも外れます。\
         \n\n**状態**: {}\n**対象メッセージ**: {}\n**マッピング**: {}件\n\n{}",
        on_off(s.enabled),
        message,
        s.mappings.len(),
        lines,
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, true),
            CreateActionRow::Buttons(vec![
                button(
                    cid(key, "act", "edit_message"),
                    "対象メッセージ",
                    ButtonStyle::Primary,
                ),
                button(
                    cid(key, "act", "edit_mappings"),
                    "絵文字とロール",
                    ButtonStyle::Primary,
                ),
                button(
                    cid(key, "act", "apply"),
                    "リアクションを反映",
                    ButtonStyle::Secondary,
                ),
            ]),
            CreateActionRow::Buttons(vec![toggle_button(
                cid(key, "toggle", "enabled"),
                "リアクションロール",
                s.enabled,
            )]),
            back_row(),
        ],
    }
}

fn render_warnings(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    notice: Option<&str>,
) -> Screen {
    let key = warnings_logic::KEY;
    let gid = guild_id.get() as i64;
    let s = warnings_logic::settings(&raw_section(data, gid, key));
    let role_label = match s.mod_role_id {
        Some(id) => format!("<@&{}>", id),
        None => "なし".to_string(),
    };
    let description = format!(
        "警告パネルを設置し、メンバーへの警告を記録します。\
         \n\n**状態**: {}\n**パネル**: {}\n**ログ**: {}\n**モデレーターロール**: {}\
         \n**エスカレーション**: {}（{}件ごとに{}）\
         \n\nエスカレーションは既定オフです。オンにすると、警告が閾値の倍数に達するたび処罰を自動適用します。",
        on_off(s.enabled),
        ch_label(s.panel_channel_id),
        ch_label(s.log_channel_id),
        role_label,
        on_off(s.escalation_enabled),
        s.escalation_threshold,
        warnings_logic::escalation_label(&s),
    );
    // モデレーターロールの候補（@everyone と managed を除く先頭24件＋なし）。
    let mut role_options = vec![{
        let mut o = CreateSelectMenuOption::new("なし", "__none__");
        if s.mod_role_id.is_none() {
            o = o.default_selection(true);
        }
        o
    }];
    if let Some(guild) = ctx.cache.guild(guild_id) {
        let mut roles: Vec<&serenity::Role> = guild
            .roles
            .values()
            .filter(|r| !r.managed && r.id.get() != guild_id.get())
            .collect();
        roles.sort_by_key(|r| std::cmp::Reverse(r.position));
        for role in roles.into_iter().take(24) {
            let mut o = CreateSelectMenuOption::new(&role.name, role.id.get().to_string());
            if s.mod_role_id == Some(role.id.get() as i64) {
                o = o.default_selection(true);
            }
            role_options.push(o);
        }
    }
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "panel_channel_id", s.panel_channel_id, false),
            text_channel_row(key, "log_channel_id", s.log_channel_id, false),
            string_row(key, "mod_role_id", "モデレーターロール", role_options),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "警告", s.enabled),
                button(
                    cid(key, "act", "post_panel"),
                    "パネルを送信",
                    ButtonStyle::Primary,
                ),
                toggle_button(
                    cid(key, "toggle", "escalation_enabled"),
                    "エスカレーション",
                    s.escalation_enabled,
                ),
            ]),
            CreateActionRow::Buttons(vec![
                button(
                    cid(key, "cycle", "escalation_threshold"),
                    format!("エスカレーション閾値: {}件", s.escalation_threshold),
                    ButtonStyle::Secondary,
                ),
                button(
                    cid(key, "cycle", "escalation_action"),
                    format!(
                        "エスカレーション処罰: {}",
                        warnings_logic::escalation_label(&s)
                    ),
                    ButtonStyle::Secondary,
                ),
            ]),
            back_row(),
        ],
    }
}

/// JST（UTC+9）で「MM/DD HH:MM」にする（chrono 依存なし）。
fn jst_md_hm(epoch_seconds: f64) -> String {
    let t = epoch_seconds as i64 + 9 * 3600;
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    // civil-from-days（Howard Hinnant の変換式）。
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let _year = if month <= 2 { y + 1 } else { y };
    format!(
        "{:02}/{:02} {:02}:{:02}",
        month,
        day,
        secs / 3600,
        (secs % 3600) / 60
    )
}

fn timed_settings(data: &Data, gid: i64) -> timed::TimedSettings {
    let raw = raw_section(data, gid, timed::KEY);
    let mut gen = || super::gen_id(12);
    timed::settings(&raw, &mut gen)
}

/// タイマー告知の設定を丸ごと保存し直す（Python 版 _save_settings）。
fn save_timed(data: &Data, gid: i64, s: &timed::TimedSettings) {
    let schedules: Vec<Json> = s
        .schedules
        .iter()
        .map(|sc| {
            Json::Obj(vec![
                ("id".into(), Json::Str(sc.id.clone())),
                ("time".into(), Json::Str(sc.time.clone())),
                ("message".into(), Json::Str(sc.message.clone())),
                ("last_sent".into(), Json::Str(sc.last_sent.clone())),
            ])
        })
        .collect();
    let reminders: Vec<Json> = s
        .reminders
        .iter()
        .map(|r| {
            Json::Obj(vec![
                ("id".into(), Json::Str(r.id.clone())),
                ("user_id".into(), Json::Int(r.user_id)),
                (
                    "channel_id".into(),
                    r.channel_id.map(Json::Int).unwrap_or(Json::Null),
                ),
                ("message".into(), Json::Str(r.message.clone())),
                ("due_at".into(), Json::Str(r.due_at.clone())),
            ])
        })
        .collect();
    save_pairs(
        data,
        gid,
        timed::KEY,
        vec![
            ("enabled".into(), Some(Json::Bool(s.enabled))),
            (
                "channel_id".into(),
                Some(s.channel_id.map(Json::Int).unwrap_or(Json::Null)),
            ),
            ("schedules".into(), Some(Json::Arr(schedules))),
            ("reminders".into(), Some(Json::Arr(reminders))),
        ],
    );
}

fn render_timed(data: &Data, gid: i64, state: &PanelUiState, notice: Option<&str>) -> Screen {
    let key = timed::KEY;
    let s = timed_settings(data, gid);
    let mut lines: Vec<String> = Vec::new();
    for sc in &s.schedules {
        let mark = if state.selected_id.as_deref() == Some(sc.id.as_str()) {
            "▶ "
        } else {
            ""
        };
        lines.push(format!(
            "{}{} — {}",
            mark,
            sc.time,
            truncate_chars(&sc.message, 80)
        ));
    }
    let mut reminder_lines: Vec<String> = Vec::new();
    for r in s.reminders.iter().take(10) {
        reminder_lines.push(format!(
            "{} — <@{}> {}",
            jst_md_hm(r.due_epoch),
            r.user_id,
            truncate_chars(&r.message, 60)
        ));
    }
    let mut description = format!(
        "毎日決まった時刻に、設定したメッセージを投稿します。\
         \n\n**状態**: {}\n**送信先**: {}\n**登録数**: {}/{}\n\n{}\
         \n\n**リマインダー**: {}/{}件",
        on_off(s.enabled),
        ch_label(s.channel_id),
        s.schedules.len(),
        timed::MAX_SCHEDULES,
        if lines.is_empty() {
            "告知はありません。".to_string()
        } else {
            lines.join("\n")
        },
        s.reminders.len(),
        timed::MAX_REMINDERS,
    );
    if !reminder_lines.is_empty() {
        description.push('\n');
        description.push_str(&reminder_lines.join("\n"));
    }
    let schedule_options: Vec<CreateSelectMenuOption> = if s.schedules.is_empty() {
        vec![CreateSelectMenuOption::new("告知はありません", "__none__")]
    } else {
        s.schedules
            .iter()
            .map(|sc| {
                let mut o = CreateSelectMenuOption::new(
                    format!("{} — {}", sc.time, truncate_chars(&sc.message, 40)),
                    &sc.id,
                );
                if state.selected_id.as_deref() == Some(sc.id.as_str()) {
                    o = o.default_selection(true);
                }
                o
            })
            .collect()
    };
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, true),
            string_row(key, "schedules", "告知を選択", schedule_options),
            CreateActionRow::Buttons(vec![
                button(
                    cid(key, "act", "schedule_new"),
                    "告知を追加",
                    ButtonStyle::Primary,
                ),
                button(
                    cid(key, "act", "schedule_edit"),
                    "告知を編集",
                    ButtonStyle::Secondary,
                ),
                button(
                    cid(key, "act", "schedule_delete"),
                    "告知を削除",
                    ButtonStyle::Danger,
                ),
                toggle_button(cid(key, "toggle", "enabled"), "タイマー告知", s.enabled),
            ]),
            CreateActionRow::Buttons(vec![
                button(
                    cid(key, "act", "reminder_new"),
                    "リマインダーを追加",
                    ButtonStyle::Primary,
                ),
                button(
                    cid(key, "act", "reminder_delete"),
                    "リマインダーを削除",
                    ButtonStyle::Secondary,
                ),
            ]),
            back_row(),
        ],
    }
}

fn replies_settings(data: &Data, gid: i64) -> customreplies::CustomRepliesSettings {
    let raw = raw_section(data, gid, customreplies::KEY);
    let mut gen = || super::gen_id(12);
    customreplies::settings(&raw, &mut gen)
}

/// カスタム返信の設定を丸ごと保存し直す（Python 版 _save_settings）。
fn save_replies(data: &Data, gid: i64, s: &customreplies::CustomRepliesSettings) {
    let replies: Vec<Json> = s
        .replies
        .iter()
        .map(|r| {
            Json::Obj(vec![
                ("id".into(), Json::Str(r.id.clone())),
                ("trigger".into(), Json::Str(r.trigger.clone())),
                ("response".into(), Json::Str(r.response.clone())),
                (
                    "role_id".into(),
                    r.role_id.map(Json::Int).unwrap_or(Json::Null),
                ),
                (
                    "match".into(),
                    Json::Str(match r.mode {
                        customreplies::MatchMode::Exact => "exact".into(),
                        customreplies::MatchMode::Contains => "contains".into(),
                    }),
                ),
                (
                    "reaction".into(),
                    r.reaction.clone().map(Json::Str).unwrap_or(Json::Null),
                ),
            ])
        })
        .collect();
    save_pairs(
        data,
        gid,
        customreplies::KEY,
        vec![
            ("enabled".into(), Some(Json::Bool(s.enabled))),
            ("replies".into(), Some(Json::Arr(replies))),
            (
                "min_role_id".into(),
                Some(s.min_role_id.map(Json::Int).unwrap_or(Json::Null)),
            ),
        ],
    );
}

fn render_customreplies(
    _ctx: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    state: &PanelUiState,
    notice: Option<&str>,
) -> Screen {
    let key = customreplies::KEY;
    let gid = guild_id.get() as i64;
    let s = replies_settings(data, gid);
    let mut lines: Vec<String> = Vec::new();
    for reply in &s.replies {
        let mark = if state.selected_id.as_deref() == Some(reply.id.as_str()) {
            "▶ "
        } else {
            ""
        };
        let mut suffix = String::new();
        if let Some(role_id) = reply.role_id {
            suffix.push_str(&format!("（ロール付与: <@&{}>）", role_id));
        }
        if reply.mode == customreplies::MatchMode::Contains {
            suffix.push_str("（部分一致）");
        }
        if let Some(reaction) = &reply.reaction {
            suffix.push_str(&format!("（リアクション: {}）", reaction));
        }
        lines.push(format!(
            "{}{} → {}{}",
            mark,
            reply.trigger,
            truncate_chars(&reply.response, 60),
            suffix
        ));
    }
    let description = format!(
        "決まった言葉に、Botが決まった返信をします。返信では {{user}} {{name}} {{id}} {{server}} {{count}} が使えます。\
         \n\n**状態**: {}\n**登録数**: {}/{}\n**使える人**: {}\n\n{}",
        on_off(s.enabled),
        s.replies.len(),
        customreplies::MAX_REPLIES,
        match s.min_role_id {
            Some(id) => format!("<@&{}>", id),
            None => "全員".to_string(),
        },
        if lines.is_empty() {
            "返信はありません。".to_string()
        } else {
            lines.join("\n")
        },
    );
    let reply_options: Vec<CreateSelectMenuOption> = if s.replies.is_empty() {
        vec![CreateSelectMenuOption::new("返信はありません", "__none__")]
    } else {
        s.replies
            .iter()
            .map(|r| {
                let mut o = CreateSelectMenuOption::new(truncate_chars(&r.trigger, 100), &r.id);
                if state.selected_id.as_deref() == Some(r.id.as_str()) {
                    o = o.default_selection(true);
                }
                o
            })
            .collect()
    };
    let selected = s
        .replies
        .iter()
        .find(|r| state.selected_id.as_deref() == Some(r.id.as_str()));
    let grant_role_menu = CreateSelectMenu::new(
        cid(key, "rolesel", "grant"),
        CreateSelectMenuKind::Role {
            default_roles: selected
                .and_then(|r| r.role_id)
                .map(|id| vec![RoleId::new(id as u64)]),
        },
    )
    .placeholder("選択中の返信で付与するロール")
    .min_values(0)
    .max_values(1);
    let min_role_menu = CreateSelectMenu::new(
        cid(key, "rolesel", "min"),
        CreateSelectMenuKind::Role {
            default_roles: s.min_role_id.map(|id| vec![RoleId::new(id as u64)]),
        },
    )
    .placeholder("使えるロール（未選択で全員）")
    .min_values(0)
    .max_values(1);
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            string_row(key, "replies", "返信を選択", reply_options),
            CreateActionRow::SelectMenu(grant_role_menu),
            CreateActionRow::Buttons(vec![
                button(
                    cid(key, "act", "reply_new"),
                    "返信を追加",
                    ButtonStyle::Primary,
                ),
                button(
                    cid(key, "act", "reply_edit"),
                    "返信を編集",
                    ButtonStyle::Secondary,
                ),
                button(
                    cid(key, "act", "reply_delete"),
                    "返信を削除",
                    ButtonStyle::Danger,
                ),
                toggle_button(cid(key, "toggle", "enabled"), "カスタム返信", s.enabled),
            ]),
            CreateActionRow::SelectMenu(min_role_menu),
            CreateActionRow::Buttons(vec![
                button(
                    cid(key, "act", "reply_match"),
                    "マッチ切替",
                    ButtonStyle::Secondary,
                ),
                button(
                    cid(key, "act", "reply_reaction"),
                    "リアクション",
                    ButtonStyle::Secondary,
                ),
                button("assist:cfg:back", "サポートへ戻る", ButtonStyle::Secondary),
            ]),
        ],
    }
}

/// EmbedSpec → 保存形式 JSON（Python 版の dict 形式）。
fn spec_to_json(spec: &embedbuilder::EmbedSpec) -> Json {
    let fields: Vec<Json> = spec
        .fields
        .iter()
        .map(|f| {
            Json::Obj(vec![
                ("name".into(), Json::Str(f.name.clone())),
                ("value".into(), Json::Str(f.value.clone())),
                ("inline".into(), Json::Bool(f.inline)),
            ])
        })
        .collect();
    Json::Obj(vec![
        ("title".into(), Json::Str(spec.title.clone())),
        ("description".into(), Json::Str(spec.description.clone())),
        (
            "color".into(),
            spec.color.map(Json::Int).unwrap_or(Json::Null),
        ),
        ("footer".into(), Json::Str(spec.footer.clone())),
        ("image_url".into(), Json::Str(spec.image_url.clone())),
        (
            "thumbnail_url".into(),
            Json::Str(spec.thumbnail_url.clone()),
        ),
        ("fields".into(), Json::Arr(fields)),
    ])
}

/// BuiltEmbed → 実際に送る CreateEmbed。
fn built_to_embed(built: &embedbuilder::BuiltEmbed) -> CreateEmbed {
    let mut embed = CreateEmbed::new().color(built.color as u32);
    if let Some(title) = &built.title {
        embed = embed.title(title.clone());
    }
    if let Some(description) = &built.description {
        embed = embed.description(description.clone());
    }
    if let Some(footer) = &built.footer {
        embed = embed.footer(serenity::CreateEmbedFooter::new(footer.clone()));
    }
    if let Some(url) = &built.image_url {
        embed = embed.image(url.clone());
    }
    if let Some(url) = &built.thumbnail_url {
        embed = embed.thumbnail(url.clone());
    }
    for field in &built.fields {
        embed = embed.field(field.name.clone(), field.value.clone(), field.inline);
    }
    embed
}

fn render_embedbuilder(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = embedbuilder::KEY;
    let s = embedbuilder::settings(&raw_section(data, gid, key));
    let names = if s.templates.is_empty() {
        "なし".to_string()
    } else {
        s.templates
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>()
            .join("、")
    };
    let description = format!(
        "タイトル・本文・色・フッター・画像・フィールドを指定して、Embedを投稿します。\
         \n\n**状態**: {}\n**投稿先**: {}\n**テンプレ**: {}\
         \n\n色は #RRGGBB 形式（空欄は白）です。追加要素: 「画像: URL」「サムネ: URL」「F: 見出し | 内容 | inline」を1行ずつ書けます。",
        on_off(s.enabled),
        ch_label(s.channel_id),
        names,
    );
    let mut components = vec![text_channel_row(key, "channel_id", s.channel_id, false)];
    if !s.templates.is_empty() {
        let options: Vec<CreateSelectMenuOption> = s
            .templates
            .iter()
            .map(|(name, _)| CreateSelectMenuOption::new(name.clone(), name.clone()))
            .collect();
        components.push(string_row(
            key,
            "templates",
            "保存済みテンプレを投稿",
            options,
        ));
    }
    components.push(CreateActionRow::Buttons(vec![
        toggle_button(cid(key, "toggle", "enabled"), "埋め込みビルダー", s.enabled),
        button(
            cid(key, "act", "create"),
            "埋め込みを作成",
            ButtonStyle::Primary,
        ),
        button(
            cid(key, "act", "save_template"),
            "テンプレとして保存",
            ButtonStyle::Secondary,
        ),
        button(
            cid(key, "act", "delete_template"),
            "テンプレを削除",
            ButtonStyle::Danger,
        ),
    ]));
    components.push(back_row());
    Screen {
        embed: base_embed(key, description, notice),
        components,
    }
}

fn render_webhookbuilder(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = webhookbuilder::KEY;
    let s = webhookbuilder::settings(&raw_section(data, gid, key));
    let description = format!(
        "Webhookを使って、名前とアイコンを変えたメッセージを投稿します。\
         \n\n**状態**: {}\n**投稿先**: {}\
         \n\n投稿にはBotの「ウェブフックの管理」権限が必要です。メンションは無効化されます。",
        on_off(s.enabled),
        ch_label(s.channel_id),
    );
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, true),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "Webhookビルダー", s.enabled),
                button(
                    cid(key, "act", "post"),
                    "Webhookで投稿",
                    ButtonStyle::Primary,
                ),
            ]),
            back_row(),
        ],
    }
}

fn render_shiritori(data: &Data, gid: i64, state: &PanelUiState, notice: Option<&str>) -> Screen {
    let key = shiritori_resident::KEY;
    let s = shiritori_resident::settings(&raw_section(data, gid, key));
    let mut lines: Vec<String> = Vec::new();
    for (channel_id, st) in &s.channels {
        let mark = if state.selected_channel_id == Some(*channel_id) {
            "▶ "
        } else {
            ""
        };
        let last = match &st.last_word {
            Some(word) => format!("最終: 「{}」", word),
            None => "チェーン未開始".to_string(),
        };
        lines.push(format!(
            "{}<#{channel_id}> — {last} / 現在 {} 連 / 最長 {} 連",
            mark, st.chain, st.best
        ));
    }
    let mut ranking = String::new();
    if let Some(selected_id) = state.selected_channel_id {
        if let Some((_, st)) = s.channels.iter().find(|(id, _)| *id == selected_id) {
            if !st.players.is_empty() {
                let mut players = st.players.clone();
                players.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
                let rows: Vec<String> = players
                    .iter()
                    .take(5)
                    .enumerate()
                    .map(|(i, (user_id, count))| format!("{}. {} — {}回", i + 1, user_id, count))
                    .collect();
                ranking = format!(
                    "\n\n**参加者ランキング（選択中チャンネル）**\n{}",
                    rows.join("\n")
                );
            }
        }
    }
    let description = format!(
        "指定チャンネルでは、かなの言葉の発言がそのまましりとりの手になります。つながっている間は静かに記録し、途切れた時だけお知らせします。\
         \n\n**状態**: {}\n**対象チャンネル**: {}/{}\n\n{}{}",
        on_off(s.enabled),
        s.channels.len(),
        shiritori_resident::MAX_CHANNELS,
        if lines.is_empty() {
            "対象チャンネルは未登録です。".to_string()
        } else {
            lines.join("\n")
        },
        ranking,
    );
    let menu = CreateSelectMenu::new(
        cid(key, "ch", "pick"),
        CreateSelectMenuKind::Channel {
            channel_types: Some(vec![
                ChannelType::Text,
                ChannelType::News,
                ChannelType::Forum,
            ]),
            default_channels: state
                .selected_channel_id
                .map(|id| vec![ChannelId::new(id as u64)]),
        },
    )
    .placeholder("対象チャンネルを選ぶ")
    .min_values(1)
    .max_values(1);
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            CreateActionRow::SelectMenu(menu),
            CreateActionRow::Buttons(vec![
                button(
                    cid(key, "act", "toggle_channel"),
                    "登録 / 解除",
                    ButtonStyle::Primary,
                ),
                button(
                    cid(key, "act", "reset_chain"),
                    "チェーンをリセット",
                    ButtonStyle::Secondary,
                ),
                toggle_button(cid(key, "toggle", "enabled"), "常駐しりとり", s.enabled),
            ]),
            back_row(),
        ],
    }
}

fn render_luna(data: &Data, gid: i64, notice: Option<&str>) -> Screen {
    let key = luna_ai::KEY;
    let s = luna_ai::normalize_settings(&raw_section(data, gid, key));
    let persona_line = match &s.custom {
        Some(custom) => format!("カスタム「{}」", custom.name),
        None => "既定（Luna）".to_string(),
    };
    let description = format!(
        "設置したチャンネルで人が話すと、Luna が会話に応答します。\
         \n\n**状態**: {}\n**設置チャンネル**: {}\n**人格**: {}\n**返信確率**: {}%",
        on_off(s.enabled),
        ch_label(s.channel_id),
        persona_line,
        s.reply_probability,
    );
    let probability_options: Vec<CreateSelectMenuOption> = [0, 10, 25, 50, 75, 90, 100]
        .iter()
        .map(|v| {
            let mut o = CreateSelectMenuOption::new(format!("{}%", v), v.to_string());
            if *v == s.reply_probability {
                o = o.default_selection(true);
            }
            o
        })
        .collect();
    Screen {
        embed: base_embed(key, description, notice),
        components: vec![
            text_channel_row(key, "channel_id", s.channel_id, true),
            string_row(
                key,
                "reply_probability",
                &format!("返信確率を選ぶ（現在 {}%）", s.reply_probability),
                probability_options,
            ),
            CreateActionRow::Buttons(vec![
                toggle_button(cid(key, "toggle", "enabled"), "Luna AI", s.enabled),
                button(
                    cid(key, "act", "reset"),
                    "会話リセット",
                    ButtonStyle::Secondary,
                ),
                button(
                    cid(key, "act", "edit_persona"),
                    "カスタム人格",
                    ButtonStyle::Primary,
                ),
                button(
                    cid(key, "act", "delete_persona"),
                    "カスタム削除",
                    ButtonStyle::Danger,
                )
                .disabled(s.custom.is_none()),
            ]),
            back_row(),
        ],
    }
}

// ---------------------------------------------------------------------
// コンポーネント操作（assist:cfg:*）
// ---------------------------------------------------------------------

/// 設定画面のコンポーネント操作の入口（mod.rs から呼ばれる）。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let message_id = interaction.message.id.get();
    let mut state = super::panel::state_for(data, message_id, interaction.user.id.get());
    if state.owner_id != interaction.user.id.get() {
        return Ok(());
    }
    let result = handle_component_inner(ctx, data, interaction, &mut state).await;
    super::panel::save_state(data, message_id, state);
    result
}

async fn handle_component_inner(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut PanelUiState,
) -> Result<(), Error> {
    let custom_id = interaction.data.custom_id.clone();
    // パネルへ戻る。
    if custom_id == "assist:cfg:back" {
        let genre = state
            .feature
            .as_deref()
            .and_then(super::panel::genre_for_feature);
        state.feature = None;
        state.genre = genre;
        state.action_page = 0;
        return super::panel::edit_panel(ctx, interaction, state).await;
    }
    let Some(rest) = custom_id.strip_prefix("assist:cfg:") else {
        return Ok(());
    };
    let parts: Vec<&str> = rest.splitn(3, ':').collect();
    if parts.len() < 3 {
        return Ok(());
    }
    let (key, kind, name) = (parts[0], parts[1], parts[2]);
    // 画面を開いていないメッセージ（リマインダー削除セレクト等）では
    // custom_id のキーを正とする。
    if state.feature.is_none() {
        state.feature = Some(key.to_string());
    }
    match kind {
        "ch" => handle_channel_select(ctx, data, interaction, state, key, name).await,
        "toggle" => handle_toggle(ctx, data, interaction, state, key, name).await,
        "cycle" => handle_cycle(ctx, data, interaction, state, key, name).await,
        "sel" => handle_string_select(ctx, data, interaction, state, key, name).await,
        "rolesel" => handle_role_select(ctx, data, interaction, state, key, name).await,
        "act" => handle_action(ctx, data, interaction, state, key, name).await,
        _ => Ok(()),
    }
}

/// 画面の再描画（UpdateMessage）。
async fn refresh(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut PanelUiState,
    notice: Option<String>,
) -> Result<(), Error> {
    let key = state.feature.clone().unwrap_or_default();
    open_feature(ctx, data, interaction, state, &key, notice).await
}

fn selected_channel(interaction: &ComponentInteraction) -> Option<i64> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::ChannelSelect { values } => {
            values.first().map(|c| c.get() as i64)
        }
        _ => None,
    }
}

fn selected_strings(interaction: &ComponentInteraction) -> Vec<String> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.clone(),
        _ => Vec::new(),
    }
}

fn selected_roles(interaction: &ComponentInteraction) -> Vec<i64> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::RoleSelect { values } => {
            values.iter().map(|r| r.get() as i64).collect()
        }
        _ => Vec::new(),
    }
}

/// チャンネルセレクトの保存（Python 版 AssistChannelSelect）。
async fn handle_channel_select(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut PanelUiState,
    key: &str,
    field: &str,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    // shiritori のチャンネル選択は保存せず画面状態にだけ持つ。
    if key == shiritori_resident::KEY && field == "pick" {
        state.selected_channel_id = selected_channel(interaction);
        return refresh(ctx, data, interaction, state, None).await;
    }
    let value = selected_channel(interaction);
    // チェック種別とエラー文（check="send" / VC 管理 / Webhook 管理）。
    let (check, check_error): (&str, &str) = match (key, field) {
        ("welcome", _)
        | ("starboard", _)
        | ("polls", _)
        | ("events", _)
        | ("applications", _)
        | ("autothread", _)
        | ("autoreact", _)
        | ("warnings", _)
        | ("luna_ai", _)
        | ("embed", _) => (
            "send",
            "そのチャンネルにはBotがメッセージを送信できません。",
        ),
        ("timed", _) => ("send", "そのチャンネルにはBotが送信できません。"),
        ("stats", _) => ("manage", "そのVCを管理する権限がありません。"),
        ("webhook", _) => (
            "webhooks",
            "そのチャンネルではBotに「ウェブフックの管理」権限がありません。",
        ),
        _ => ("", ""),
    };
    if let Some(channel_id) = value {
        let ok = match check {
            "send" => bot_can_send(ctx, channel_id).await,
            "manage" => bot_can_manage_channel(ctx, channel_id).await,
            "webhooks" => bot_can_manage_webhooks(ctx, channel_id).await,
            _ => true,
        };
        if !ok {
            return super::respond_ephemeral(ctx, interaction, check_error).await;
        }
    }
    // reactionroles はチャンネル変更で対象メッセージとマッピングを消す。
    if key == reactionroles::KEY && field == "channel_id" {
        save_pairs(
            data,
            gid,
            key,
            vec![
                (
                    "channel_id".into(),
                    Some(value.map(Json::Int).unwrap_or(Json::Null)),
                ),
                ("message_id".into(), Some(Json::Null)),
                ("mappings".into(), Some(Json::Obj(Vec::new()))),
            ],
        );
        return refresh(
            ctx,
            data,
            interaction,
            state,
            Some("リアクションロールのチャンネルを保存しました。".into()),
        )
        .await;
    }
    save_one(
        data,
        gid,
        key,
        field,
        Some(value.map(Json::Int).unwrap_or(Json::Null)),
    );
    let notice = channel_notice(key, field, value);
    refresh(ctx, data, interaction, state, notice).await
}

/// チャンネル保存時の通知文（Python 版 AssistChannelSelect の notice）。
fn channel_notice(key: &str, field: &str, value: Option<i64>) -> Option<String> {
    let text = match (key, field) {
        ("welcome", "welcome_channel_id") => {
            if value.is_some() {
                "参加メッセージの送信先を設定しました。"
            } else {
                "参加メッセージの送信先を未設定に戻しました。"
            }
        }
        ("welcome", "goodbye_channel_id") => {
            if value.is_some() {
                "退出メッセージの送信先を設定しました。"
            } else {
                "退出メッセージの送信先を未設定に戻しました。"
            }
        }
        ("starboard", _) => "Starboardの送信先を保存しました。",
        ("tempvoice", _) => "作成用VCを保存しました。",
        ("suggestions", _) => "提案先のチャンネルを保存しました。",
        ("polls", _) => "投票の投稿先を保存しました。",
        ("events", _) => "イベントの投稿先を保存しました。",
        ("applications", _) => "応募フォームのチャンネルを保存しました。",
        ("automod", _) => "AutoModのログ送信先を保存しました。",
        ("autothread", _) => "自動スレッドのチャンネルを保存しました。",
        ("autoreact", _) => "自動リアクションのチャンネルを保存しました。",
        ("invites", _) => "招待ログの送信先を保存しました。",
        ("serverlog", _) => "サーバーログの送信先を保存しました。",
        ("stats", _) => "スタッツの表示先を保存しました。",
        ("warnings", _) => "警告のチャンネルを保存しました。",
        ("timed", _) => "タイマー告知の送信先を保存しました。",
        ("embed", _) => "投稿先のチャンネルを保存しました。",
        ("webhook", _) => "Webhook投稿先を保存しました。",
        ("luna_ai", _) => {
            return Some(match value {
                Some(id) => format!("<#{}> を Luna の設置チャンネルにしました。", id),
                None => "Luna の設置を取り消しました。".to_string(),
            });
        }
        _ => "保存しました。",
    };
    Some(text.to_string())
}

/// トグルのラベル（通知文の「{label}をオン/オフにしました。」用）。
fn toggle_label(key: &str, field: &str) -> &'static str {
    match (key, field) {
        ("welcome", "welcome_enabled") => "参加メッセージ",
        ("welcome", "goodbye_enabled") => "退出メッセージ",
        ("welcome", "welcome_image_enabled") => "画像カード",
        ("autorole", "enabled") => "自動ロール",
        ("starboard", "enabled") => "Starboard",
        ("leveling", "enabled") => "レベル報酬",
        ("tempvoice", "enabled") => "一時VC",
        ("suggestions", "enabled") => "提案箱",
        ("polls", "enabled") => "投票",
        ("events", "enabled") => "イベント",
        ("events", "sync_scheduled") => "公式イベント連携",
        ("applications", "enabled") => "応募フォーム",
        ("automod", "enabled") => "AutoMod",
        ("autothread", "enabled") => "自動スレッド",
        ("autoreact", "enabled") => "自動リアクション",
        ("invites", "enabled") => "招待トラッカー",
        ("stats", "enabled") => "サーバースタッツ",
        ("stickyroles", "enabled") => "ロール復元",
        ("stickyroles", "ignore_bots") => "BOTを除外",
        ("reactionroles", "enabled") => "リアクションロール",
        ("warnings", "enabled") => "警告",
        ("warnings", "escalation_enabled") => "エスカレーション",
        ("timed", "enabled") => "タイマー告知",
        ("customreplies", "enabled") => "カスタム返信",
        ("embed", "enabled") => "埋め込みビルダー",
        ("webhook", "enabled") => "Webhookビルダー",
        ("shiritori_resident", "enabled") => "常駐しりとり",
        ("luna_ai", "enabled") => "Luna AI",
        _ => "設定",
    }
}

/// トグルをオンにする際の前提チェック（Python 版 AssistToggleButton の
/// require）。ブロック理由があれば Some。
fn toggle_blocker(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    key: &str,
    field: &str,
) -> Option<String> {
    let gid = guild_id.get() as i64;
    let raw = raw_section(data, gid, key);
    let channel_missing = |name: &str| raw.get(name).and_then(|v| v.as_int()).is_none();
    match (key, field) {
        ("autorole", "enabled") => {
            let s = autorole::settings(&raw);
            if !s.role_ids.is_empty() && !can_assign(ctx, guild_id, &s.role_ids) {
                return Some(
                    "ロールの管理権限、または自分より上のロールが設定されています。".into(),
                );
            }
            None
        }
        ("leveling", "enabled") => {
            let s = leveling::settings(&raw);
            let role_ids: Vec<i64> = s.role_rewards.values().copied().collect();
            if !role_ids.is_empty() && !can_assign(ctx, guild_id, &role_ids) {
                return Some(
                    "ロールの管理権限、または自分より上のロールが設定されています。".into(),
                );
            }
            None
        }
        ("tempvoice", "enabled") if channel_missing("join_channel_id") => {
            Some("先に作成用VCを選んでください。".into())
        }
        ("suggestions", "enabled") if channel_missing("channel_id") => {
            Some("先に提案先のチャンネルを選んでください。".into())
        }
        ("polls", "enabled") if channel_missing("channel_id") => {
            Some("先に投稿先を選んでください。".into())
        }
        ("events", "enabled") if channel_missing("channel_id") => {
            Some("先に投稿先を選んでください。".into())
        }
        ("applications", "enabled") if channel_missing("review_channel_id") => {
            Some("先にレビュー先を選んでください。".into())
        }
        ("autothread", "enabled") if channel_missing("channel_id") => {
            Some("先にチャンネルを選んでください。".into())
        }
        ("autoreact", "enabled") => {
            let s = autoreact::settings(&raw);
            autoreact::enable_blocker(&s).map(str::to_string)
        }
        ("invites", "enabled") if channel_missing("channel_id") => {
            Some("先に送信先を選んでください。".into())
        }
        ("serverlog", "enabled") if channel_missing("channel_id") => {
            Some("先に送信先を選んでください。".into())
        }
        ("stats", "enabled") => {
            let s = stats::settings(&raw);
            if s.member_channel_id.is_none()
                && s.online_channel_id.is_none()
                && s.boost_channel_id.is_none()
            {
                return Some("先に表示先のVCを選んでください。".into());
            }
            None
        }
        ("reactionroles", "enabled") => {
            let s = reactionroles::settings(&raw);
            if s.channel_id.is_none() || s.message_id.is_none() || s.mappings.is_empty() {
                return Some(
                    "チャンネル・メッセージ・絵文字マッピングを先に設定してください。".into(),
                );
            }
            let role_ids: Vec<i64> = s.mappings.iter().map(|(_, id)| *id).collect();
            if !can_assign(ctx, guild_id, &role_ids) {
                return Some(
                    "ロールの管理権限、または自分より上のロールを設定しようとしています。".into(),
                );
            }
            None
        }
        ("warnings", "enabled") if channel_missing("panel_channel_id") => {
            Some("先に警告パネルのチャンネルを選んでください。".into())
        }
        ("timed", "enabled") if channel_missing("channel_id") => {
            Some("先に送信先を選んでください。".into())
        }
        ("embed", "enabled") if channel_missing("channel_id") => {
            Some("先に投稿先を選んでください。".into())
        }
        ("webhook", "enabled") if channel_missing("channel_id") => {
            Some("先に投稿先を選んでください。".into())
        }
        _ => None,
    }
}

/// トグルボタン（Python 版 AssistToggleButton）。
async fn handle_toggle(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut PanelUiState,
    key: &str,
    field: &str,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    let raw = raw_section(data, gid, key);
    let current = raw.get(field).map(|v| v.truthy()).unwrap_or(false);
    let new_value = !current;
    if new_value {
        if let Some(reason) = toggle_blocker(ctx, data, guild_id, key, field) {
            return super::respond_ephemeral(ctx, interaction, &reason).await;
        }
    }
    save_one(data, gid, key, field, Some(Json::Bool(new_value)));
    let notice = match (key, field) {
        ("autorole", "include_bots") => format!("BOTへの付与を{}にしました。", on_off(new_value)),
        ("starboard", "allow_self") => {
            if new_value {
                "自分のメッセージへのリアクションを許可します。".to_string()
            } else {
                "自分のメッセージへのリアクションを無視します。".to_string()
            }
        }
        ("polls", "multiple") => format!("複数選択を{}にしました。", on_off(new_value)),
        ("automod", "block_invites") => {
            format!("招待リンクの削除を{}にしました。", on_off(new_value))
        }
        ("automod", "block_links") => {
            format!("外部リンクの削除を{}にしました。", on_off(new_value))
        }
        ("serverlog", _) => "サーバーログの設定を更新しました。".to_string(),
        _ => format!(
            "{}を{}にしました。",
            toggle_label(key, field),
            on_off(new_value)
        ),
    };
    refresh(ctx, data, interaction, state, Some(notice)).await
}

/// 循環ボタン（Python 版の選択肢を順に切り替えるボタン群）。
async fn handle_cycle(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut PanelUiState,
    key: &str,
    field: &str,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    let raw = raw_section(data, gid, key);
    let notice = match (key, field) {
        ("welcome", "welcome_image_theme") => {
            let s = welcome_logic::settings(&raw);
            let themes = welcome_logic::CARD_THEMES;
            let index = themes
                .iter()
                .position(|t| t.key == s.welcome_image_theme)
                .unwrap_or(0);
            let next = themes[(index + 1) % themes.len()];
            save_one(data, gid, key, field, Some(Json::Str(next.key.to_string())));
            format!("画像テーマを「{}」にしました。", next.label)
        }
        ("automod", "timeout_minutes") => {
            let s = automod::settings(&raw);
            let next = cycle_i64(&automod::TIMEOUT_CHOICES, s.timeout_minutes);
            save_one(data, gid, key, field, Some(Json::Int(next)));
            if next == 0 {
                "タイムアウトをなしにしました。".to_string()
            } else {
                format!("タイムアウトを{}分にしました。", next)
            }
        }
        ("automod", "spam_count") => {
            let s = automod::settings(&raw);
            let next = cycle_i64(&[0, 3, 5, 8], s.spam_count);
            save_one(data, gid, key, field, Some(Json::Int(next)));
            if next == 0 {
                "連投検知をオフにしました。".to_string()
            } else {
                format!("連投検知を{}件にしました。", next)
            }
        }
        ("automod", "cross_count") => {
            let s = automod::settings(&raw);
            let next = cycle_i64(&[0, 3, 5], s.cross_count);
            save_one(data, gid, key, field, Some(Json::Int(next)));
            if next == 0 {
                "横断連投検知をオフにしました。".to_string()
            } else {
                format!("横断連投検知を{}件にしました。", next)
            }
        }
        ("automod", "raid_users") => {
            let s = automod::settings(&raw);
            let next = cycle_i64(&[0, 3, 5, 10], s.raid_users);
            save_one(data, gid, key, field, Some(Json::Int(next)));
            if next == 0 {
                "コピペ荒らし検知をオフにしました。".to_string()
            } else {
                format!("コピペ荒らし検知を{}人にしました。", next)
            }
        }
        ("warnings", "escalation_threshold") => {
            let s = warnings_logic::settings(&raw);
            let choices = warnings_logic::ESCALATION_THRESHOLDS;
            let index = choices
                .iter()
                .position(|v| *v == s.escalation_threshold)
                .unwrap_or(1);
            let next = choices[(index + 1) % choices.len()];
            save_one(data, gid, key, field, Some(Json::Int(next)));
            format!("エスカレーション閾値を{}件にしました。", next)
        }
        ("warnings", "escalation_action") => {
            let s = warnings_logic::settings(&raw);
            let presets = warnings_logic::ESCALATION_PRESETS;
            let index = presets
                .iter()
                .position(|(action, minutes)| {
                    *action == s.escalation_action && *minutes == s.escalation_timeout_minutes
                })
                .unwrap_or(0);
            let (action, minutes) = presets[(index + 1) % presets.len()];
            save_pairs(
                data,
                gid,
                key,
                vec![
                    (
                        "escalation_action".into(),
                        Some(Json::Str(action.to_string())),
                    ),
                    (
                        "escalation_timeout_minutes".into(),
                        Some(Json::Int(minutes)),
                    ),
                ],
            );
            if action == "kick" {
                "エスカレーション処罰をキックにしました。".to_string()
            } else {
                format!(
                    "エスカレーション処罰をタイムアウト{}分にしました。",
                    minutes
                )
            }
        }
        _ => "保存しました。".to_string(),
    };
    refresh(ctx, data, interaction, state, Some(notice)).await
}

/// 選択肢リストの中で現在値の次を返す（無ければ先頭）。
fn cycle_i64(choices: &[i64], current: i64) -> i64 {
    let index = choices.iter().position(|v| *v == current).unwrap_or(0);
    choices[(index + 1) % choices.len()]
}

/// 文字列セレクト（Python 版の各種 Select / AssistSelect）。
async fn handle_string_select(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut PanelUiState,
    key: &str,
    field: &str,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    let values = selected_strings(interaction);
    let Some(value) = values.first().cloned() else {
        return Ok(());
    };
    match (key, field) {
        ("autorole", "role_ids") => {
            let role_ids: Vec<i64> = values.iter().filter_map(|v| v.parse().ok()).collect();
            if !can_assign(ctx, guild_id, &role_ids) {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "ロールの管理権限、または自分より上のロールを付与しようとしています。",
                )
                .await;
            }
            save_one(
                data,
                gid,
                key,
                "role_ids",
                Some(Json::Arr(role_ids.into_iter().map(Json::Int).collect())),
            );
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("自動付与するロールを保存しました。".into()),
            )
            .await
        }
        ("starboard", "emoji") => {
            save_one(data, gid, key, "emoji", Some(Json::Str(value)));
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("Starboardの絵文字を保存しました。".into()),
            )
            .await
        }
        ("starboard", "threshold") => {
            if let Ok(n) = value.parse::<i64>() {
                save_one(data, gid, key, "threshold", Some(Json::Int(n)));
            }
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("Starboardのしきい値を保存しました。".into()),
            )
            .await
        }
        ("automod", "max_mentions") => {
            if let Ok(n) = value.parse::<i64>() {
                save_one(data, gid, key, "max_mentions", Some(Json::Int(n)));
            }
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("メンション制限を保存しました。".into()),
            )
            .await
        }
        ("automod", "caps_percent") => {
            if let Ok(n) = value.parse::<i64>() {
                save_one(data, gid, key, "caps_percent", Some(Json::Int(n)));
            }
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("大文字チェックを保存しました。".into()),
            )
            .await
        }
        ("autothread", "archive_minutes") => {
            if let Ok(n) = value.parse::<i64>() {
                save_one(data, gid, key, "archive_minutes", Some(Json::Int(n)));
            }
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("自動アーカイブの時間を保存しました。".into()),
            )
            .await
        }
        ("warnings", "mod_role_id") => {
            let parsed = if value == "__none__" {
                None
            } else {
                value.parse::<i64>().ok()
            };
            save_one(
                data,
                gid,
                key,
                "mod_role_id",
                Some(parsed.map(Json::Int).unwrap_or(Json::Null)),
            );
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("モデレーターロールを保存しました。".into()),
            )
            .await
        }
        ("timed", "schedules") => {
            if value == "__none__" {
                return super::respond_ephemeral(ctx, interaction, "告知がありません。").await;
            }
            state.selected_id = Some(value);
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("告知を選択しました。".into()),
            )
            .await
        }
        ("timed", "reminder_delete") => {
            delete_reminder_via_select(ctx, data, interaction, gid, &value).await
        }
        ("customreplies", "replies") => {
            if value == "__none__" {
                return super::respond_ephemeral(ctx, interaction, "返信がありません。").await;
            }
            state.selected_id = Some(value);
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("返信を選択しました。".into()),
            )
            .await
        }
        ("embed", "templates") => post_template(ctx, data, interaction, &value).await,
        ("luna_ai", "reply_probability") => {
            if let Ok(n) = value.parse::<i64>() {
                save_one(data, gid, key, "reply_probability", Some(Json::Int(n)));
                return refresh(
                    ctx,
                    data,
                    interaction,
                    state,
                    Some(format!("返信確率を {}% にしました。", n)),
                )
                .await;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// リマインダー削除セレクトの処理（別メッセージ上のセレクト）。
async fn delete_reminder_via_select(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    gid: i64,
    reminder_id: &str,
) -> Result<(), Error> {
    let mut s = timed_settings(data, gid);
    let Some(reminder) = s.reminders.iter().find(|r| r.id == reminder_id).cloned() else {
        return super::respond_ephemeral(ctx, interaction, "そのリマインダーは既にありません。")
            .await;
    };
    let is_owner = reminder.user_id == interaction.user.id.get() as i64;
    if !is_owner && !super::can_manage_member(interaction.member.as_ref()) {
        return super::respond_ephemeral(ctx, interaction, "他人のリマインダーは削除できません。")
            .await;
    }
    s.reminders.retain(|r| r.id != reminder_id);
    save_timed(data, gid, &s);
    interaction
        .create_response(
            ctx,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .content("リマインダーを削除しました。")
                    .embeds(Vec::new())
                    .components(Vec::new()),
            ),
        )
        .await?;
    Ok(())
}

/// テンプレの即時投稿（embedbuilder の templates セレクト）。
async fn post_template(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    name: &str,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    let s = embedbuilder::settings(&raw_section(data, gid, embedbuilder::KEY));
    if !s.enabled || s.channel_id.is_none() {
        return super::respond_ephemeral(ctx, interaction, "埋め込みビルダーは現在オフです。")
            .await;
    }
    let Some((_, spec)) = s.templates.iter().find(|(n, _)| n == name) else {
        return super::respond_ephemeral(ctx, interaction, "そのテンプレは削除されています。")
            .await;
    };
    let channel_id = s.channel_id.unwrap();
    let acquired = {
        let mut cooldowns = data.assist.embed_post_cooldowns.lock().unwrap();
        cooldowns.try_acquire(
            (gid, interaction.user.id.get() as i64),
            data.monotonic_now(),
            embedbuilder::POST_COOLDOWN,
        )
    };
    if !acquired {
        return super::respond_ephemeral(
            ctx,
            interaction,
            "連続で投稿できません。少し待ってください。",
        )
        .await;
    }
    let built = match embedbuilder::build_embed(spec) {
        Ok(built) => built,
        Err(error) => return super::respond_ephemeral(ctx, interaction, &error).await,
    };
    super::defer_component(ctx, interaction, true).await?;
    let channel = ChannelId::new(channel_id as u64);
    match channel
        .send_message(ctx, CreateMessage::new().embed(built_to_embed(&built)))
        .await
    {
        Ok(_) => {
            followup_component(
                ctx,
                interaction,
                &format!("<#{}> に送信しました。", channel_id),
                true,
            )
            .await
        }
        Err(_) => followup_component(ctx, interaction, "Embedを送信できませんでした。", true).await,
    }
}

/// ロールセレクト（customreplies の付与ロール／使えるロール）。
async fn handle_role_select(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut PanelUiState,
    key: &str,
    which: &str,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    if key != customreplies::KEY {
        return Ok(());
    }
    let role_id = selected_roles(interaction).first().copied();
    // @everyone と managed ロールは指定できない。
    if let Some(role_id) = role_id {
        let invalid = role_id == gid
            || ctx
                .cache
                .guild(guild_id)
                .and_then(|g| g.roles.get(&RoleId::new(role_id as u64)).map(|r| r.managed))
                .unwrap_or(false);
        if invalid {
            return super::respond_ephemeral(
                ctx,
                interaction,
                "@everyone や連携サービス用のロールは指定できません。",
            )
            .await;
        }
    }
    match which {
        "grant" => {
            let Some(selected_id) = state.selected_id.clone() else {
                return super::respond_ephemeral(ctx, interaction, "先に返信を選んでください。")
                    .await;
            };
            let mut s = replies_settings(data, gid);
            let Some(reply) = s.replies.iter_mut().find(|r| r.id == selected_id) else {
                return super::respond_ephemeral(ctx, interaction, "その返信は既にありません。")
                    .await;
            };
            reply.role_id = role_id;
            save_replies(data, gid, &s);
            let notice = match role_id {
                Some(id) => format!("付与ロールを <@&{}> にしました。", id),
                None => "付与ロールをなしにしました。".to_string(),
            };
            refresh(ctx, data, interaction, state, Some(notice)).await
        }
        "min" => {
            save_one(
                data,
                gid,
                key,
                "min_role_id",
                Some(role_id.map(Json::Int).unwrap_or(Json::Null)),
            );
            let notice = match role_id {
                Some(id) => format!("使えるロールを <@&{}> にしました。", id),
                None => "使えるロールを全員にしました。".to_string(),
            };
            refresh(ctx, data, interaction, state, Some(notice)).await
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// アクションボタン（assist:cfg:{key}:act:{name}）
// ---------------------------------------------------------------------

fn modal_input(
    id: &str,
    label: &str,
    style: InputTextStyle,
    max: u16,
    required: bool,
    value: Option<String>,
) -> CreateActionRow {
    let mut input = CreateInputText::new(style, label, id)
        .max_length(max)
        .required(required);
    if let Some(value) = value {
        if !value.is_empty() {
            input = input.value(value);
        }
    }
    CreateActionRow::InputText(input)
}

async fn open_modal(
    ctx: &serenity::Context,
    interaction: &ComponentInteraction,
    modal: CreateModal,
) -> Result<(), Error> {
    interaction
        .create_response(ctx, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

fn cfgm(key: &str, name: &str) -> String {
    format!("assist:cfgm:{key}:{name}")
}

async fn handle_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut PanelUiState,
    key: &str,
    name: &str,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    match (key, name) {
        // ---- welcome ----
        ("welcome", "edit_welcome") | ("welcome", "edit_goodbye") => {
            let s = welcome_logic::settings(&raw_section(data, gid, key));
            let (modal_name, title, current) = if name == "edit_welcome" {
                (
                    "message_welcome",
                    "参加メッセージを編集",
                    s.welcome_message.clone(),
                )
            } else {
                (
                    "message_goodbye",
                    "退出メッセージを編集",
                    s.goodbye_message.clone(),
                )
            };
            let modal =
                CreateModal::new(cfgm(key, modal_name), title).components(vec![modal_input(
                    "message",
                    "メッセージ",
                    InputTextStyle::Paragraph,
                    1500,
                    false,
                    Some(truncate_chars(&current, 1500)),
                )]);
            open_modal(ctx, interaction, modal).await
        }
        ("welcome", "test") => {
            let s = welcome_logic::settings(&raw_section(data, gid, key));
            if s.welcome_channel_id.is_none() {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先に参加メッセージの送信先を選んでください。",
                )
                .await;
            }
            super::defer_component(ctx, interaction, true).await?;
            let member = guild_id.member(ctx, interaction.user.id).await;
            let ok = match member {
                Ok(member) => super::welcome::send_test(ctx, data, guild_id, &member)
                    .await
                    .unwrap_or(false),
                Err(_) => false,
            };
            let text = if ok {
                "テストメッセージを送信しました。"
            } else {
                "テスト送信に失敗しました。チャンネルの権限を確認してください。"
            };
            followup_component(ctx, interaction, text, true).await
        }
        // ---- autorole ----
        ("autorole", "test") => {
            let s = autorole::settings(&raw_section(data, gid, key));
            let member = match guild_id.member(ctx, interaction.user.id).await {
                Ok(member) => member,
                Err(_) => {
                    return super::respond_ephemeral(
                        ctx,
                        interaction,
                        "付与できませんでした。ロールの位置とBotの権限を確認してください。",
                    )
                    .await;
                }
            };
            let mut applied = 0usize;
            let mut failed = false;
            for role_id in &s.role_ids {
                if member
                    .add_role(ctx, RoleId::new(*role_id as u64))
                    .await
                    .is_ok()
                {
                    applied += 1;
                } else {
                    failed = true;
                }
            }
            if failed {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "付与できませんでした。ロールの位置とBotの権限を確認してください。",
                )
                .await;
            }
            super::respond_ephemeral(
                ctx,
                interaction,
                &format!("{} 個のロールを付与しました。", applied),
            )
            .await
        }
        // ---- leveling ----
        ("leveling", "edit_rewards") => {
            let s = leveling::settings(&raw_section(data, gid, key));
            let modal =
                CreateModal::new(cfgm(key, "rewards"), "レベル報酬を設定").components(vec![
                    modal_input(
                        "rewards",
                        "レベル=ロールID（1行1個・空欄で解除）",
                        InputTextStyle::Paragraph,
                        2000,
                        false,
                        Some(leveling::format_rewards_input(&s.role_rewards)),
                    ),
                ]);
            open_modal(ctx, interaction, modal).await
        }
        // ---- tempvoice ----
        ("tempvoice", "edit_template") => {
            let s = tempvoice::settings(&raw_section(data, gid, key));
            let modal =
                CreateModal::new(cfgm(key, "template"), "名前テンプレート").components(vec![
                    modal_input(
                        "template",
                        "名前テンプレート",
                        InputTextStyle::Short,
                        100,
                        false,
                        Some(s.name_template.clone()),
                    ),
                ]);
            open_modal(ctx, interaction, modal).await
        }
        ("tempvoice", "edit_limit") => {
            let s = tempvoice::settings(&raw_section(data, gid, key));
            let modal = CreateModal::new(cfgm(key, "limit"), "既定の人数上限").components(vec![
                modal_input(
                    "limit",
                    "人数上限（0〜99、0は無制限）",
                    InputTextStyle::Short,
                    3,
                    true,
                    Some(s.user_limit.to_string()),
                ),
            ]);
            open_modal(ctx, interaction, modal).await
        }
        // ---- パネル送信系 ----
        ("suggestions", "post_panel") => {
            let s = suggestions::settings(&raw_section(data, gid, key));
            let Some(channel_id) = s.channel_id else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先に提案先のチャンネルを選んでください。",
                )
                .await;
            };
            let channel = ChannelId::new(channel_id as u64);
            match channel
                .send_message(
                    ctx,
                    CreateMessage::new()
                        .embed(super::suggestions::panel_embed())
                        .components(super::suggestions::panel_components()),
                )
                .await
            {
                Ok(_) => {
                    super::respond_ephemeral(ctx, interaction, "提案パネルを送信しました。").await
                }
                Err(_) => {
                    super::respond_ephemeral(ctx, interaction, "パネルを送信できませんでした。")
                        .await
                }
            }
        }
        ("polls", "post_panel") => {
            let s = polls::settings(&raw_section(data, gid, key));
            let Some(channel_id) = s.channel_id else {
                return super::respond_ephemeral(ctx, interaction, "先に投稿先を選んでください。")
                    .await;
            };
            super::defer_component(ctx, interaction, false).await?;
            let channel = ChannelId::new(channel_id as u64);
            match channel
                .send_message(
                    ctx,
                    CreateMessage::new()
                        .embed(super::polls::panel_embed())
                        .components(super::polls::panel_components()),
                )
                .await
            {
                Ok(_) => {
                    followup_component(ctx, interaction, "投票パネルを送信しました。", false).await
                }
                Err(_) => {
                    followup_component(ctx, interaction, "パネルを送信できませんでした。", true)
                        .await
                }
            }
        }
        ("events", "post_panel") => {
            let s = events_logic::settings(&raw_section(data, gid, key));
            let Some(channel_id) = s.channel_id else {
                return super::respond_ephemeral(ctx, interaction, "先に投稿先を選んでください。")
                    .await;
            };
            super::defer_component(ctx, interaction, false).await?;
            let channel = ChannelId::new(channel_id as u64);
            match channel
                .send_message(
                    ctx,
                    CreateMessage::new()
                        .embed(super::events::panel_embed())
                        .components(super::events::panel_components()),
                )
                .await
            {
                Ok(_) => {
                    followup_component(ctx, interaction, "イベントパネルを送信しました。", false)
                        .await
                }
                Err(_) => {
                    followup_component(ctx, interaction, "パネルを送信できませんでした。", true)
                        .await
                }
            }
        }
        ("applications", "post_panel") => {
            let s = applications_logic::settings(&raw_section(data, gid, key));
            let Some(channel_id) = s.panel_channel_id else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先に応募パネルの送信先を選んでください。",
                )
                .await;
            };
            super::defer_component(ctx, interaction, true).await?;
            let channel = ChannelId::new(channel_id as u64);
            match channel
                .send_message(
                    ctx,
                    CreateMessage::new()
                        .embed(super::applications::panel_embed())
                        .components(super::applications::panel_components()),
                )
                .await
            {
                Ok(_) => {
                    followup_component(ctx, interaction, "応募パネルを送信しました。", true).await
                }
                Err(_) => {
                    followup_component(ctx, interaction, "パネルを送信できませんでした。", true)
                        .await
                }
            }
        }
        ("warnings", "post_panel") => {
            let s = warnings_logic::settings(&raw_section(data, gid, key));
            let Some(channel_id) = s.panel_channel_id else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先に警告パネルのチャンネルを選んでください。",
                )
                .await;
            };
            super::defer_component(ctx, interaction, true).await?;
            let channel = ChannelId::new(channel_id as u64);
            match channel
                .send_message(
                    ctx,
                    CreateMessage::new()
                        .embed(super::warnings::panel_embed())
                        .components(super::warnings::panel_components()),
                )
                .await
            {
                Ok(_) => {
                    followup_component(ctx, interaction, "警告パネルを送信しました。", true).await
                }
                Err(_) => {
                    followup_component(ctx, interaction, "パネルを送信できませんでした。", true)
                        .await
                }
            }
        }
        // ---- autoreact ----
        ("autoreact", "edit_emojis") => {
            let s = autoreact::settings(&raw_section(data, gid, key));
            let modal =
                CreateModal::new(cfgm(key, "emojis"), "リアクションを設定").components(vec![
                    modal_input(
                        "emojis",
                        "リアクション（カンマや改行で区切る）",
                        InputTextStyle::Paragraph,
                        1000,
                        false,
                        Some(s.emojis.join(", ")),
                    ),
                ]);
            open_modal(ctx, interaction, modal).await
        }
        // ---- stats ----
        ("stats", "update_now") => {
            let s = stats::settings(&raw_section(data, gid, key));
            if !s.enabled {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先にサーバースタッツをオンにしてください。",
                )
                .await;
            }
            update_stats_now(ctx, data, guild_id, &s).await;
            interaction
                .create_response(
                    ctx,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content("スタッツを更新しました。"),
                    ),
                )
                .await?;
            Ok(())
        }
        // ---- reactionroles ----
        ("reactionroles", "edit_message") => {
            let s = reactionroles::settings(&raw_section(data, gid, key));
            let modal = CreateModal::new(cfgm(key, "message"), "対象メッセージ").components(vec![
                modal_input(
                    "message_id",
                    "メッセージID",
                    InputTextStyle::Short,
                    25,
                    true,
                    s.message_id.map(|id| id.to_string()),
                ),
            ]);
            open_modal(ctx, interaction, modal).await
        }
        ("reactionroles", "edit_mappings") => {
            let s = reactionroles::settings(&raw_section(data, gid, key));
            if s.message_id.is_none() {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先に対象メッセージを設定してください。",
                )
                .await;
            }
            let current = s
                .mappings
                .iter()
                .map(|(emoji, role_id)| format!("{} = {}", emoji, role_id))
                .collect::<Vec<_>>()
                .join("\n");
            let modal = CreateModal::new(cfgm(key, "mappings"), "絵文字とロール").components(vec![
                modal_input(
                    "mappings",
                    "絵文字 = ロールID（1行1個）",
                    InputTextStyle::Paragraph,
                    2000,
                    false,
                    Some(current),
                ),
            ]);
            open_modal(ctx, interaction, modal).await
        }
        ("reactionroles", "apply") => {
            let s = reactionroles::settings(&raw_section(data, gid, key));
            let (Some(channel_id), Some(message_id)) = (s.channel_id, s.message_id) else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先に対象メッセージを設定してください。",
                )
                .await;
            };
            let channel = ChannelId::new(channel_id as u64);
            let message = match channel
                .message(ctx, serenity::MessageId::new(message_id as u64))
                .await
            {
                Ok(message) => message,
                Err(_) => {
                    return super::respond_ephemeral(
                        ctx,
                        interaction,
                        "対象メッセージを取得できませんでした。",
                    )
                    .await;
                }
            };
            let mut applied = 0usize;
            for (emoji, _) in &s.mappings {
                if message
                    .react(ctx, ReactionType::Unicode(emoji.clone()))
                    .await
                    .is_ok()
                {
                    applied += 1;
                }
            }
            super::respond_ephemeral(
                ctx,
                interaction,
                &format!("{}件のリアクションを追加しました。", applied),
            )
            .await
        }
        // ---- timed ----
        ("timed", "schedule_new") => {
            let s = timed_settings(data, gid);
            if s.schedules.len() >= timed::MAX_SCHEDULES {
                return super::respond_ephemeral(ctx, interaction, "告知は最大10件です。").await;
            }
            let modal = CreateModal::new(cfgm(key, "schedule_new"), "タイマー告知を追加")
                .components(vec![
                    modal_input(
                        "time",
                        "時刻（HH:MM）",
                        InputTextStyle::Short,
                        5,
                        true,
                        None,
                    ),
                    modal_input(
                        "message",
                        "メッセージ",
                        InputTextStyle::Paragraph,
                        1500,
                        true,
                        None,
                    ),
                ]);
            open_modal(ctx, interaction, modal).await
        }
        ("timed", "schedule_edit") => {
            let s = timed_settings(data, gid);
            let Some(selected_id) = state.selected_id.clone() else {
                return super::respond_ephemeral(ctx, interaction, "先に告知を選んでください。")
                    .await;
            };
            let Some(schedule) = s.schedules.iter().find(|sc| sc.id == selected_id) else {
                return super::respond_ephemeral(ctx, interaction, "先に告知を選んでください。")
                    .await;
            };
            let modal = CreateModal::new(cfgm(key, "schedule_edit"), "タイマー告知を編集")
                .components(vec![
                    modal_input(
                        "time",
                        "時刻（HH:MM）",
                        InputTextStyle::Short,
                        5,
                        true,
                        Some(schedule.time.clone()),
                    ),
                    modal_input(
                        "message",
                        "メッセージ",
                        InputTextStyle::Paragraph,
                        1500,
                        true,
                        Some(schedule.message.clone()),
                    ),
                ]);
            open_modal(ctx, interaction, modal).await
        }
        ("timed", "schedule_delete") => {
            let Some(selected_id) = state.selected_id.clone() else {
                return super::respond_ephemeral(ctx, interaction, "先に告知を選んでください。")
                    .await;
            };
            let mut s = timed_settings(data, gid);
            s.schedules.retain(|sc| sc.id != selected_id);
            save_timed(data, gid, &s);
            state.selected_id = None;
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("告知を削除しました。".into()),
            )
            .await
        }
        ("timed", "reminder_new") => {
            let s = timed_settings(data, gid);
            if s.channel_id.is_none() {
                return super::respond_ephemeral(ctx, interaction, "先に送信先を選んでください。")
                    .await;
            }
            if s.reminders.len() >= timed::MAX_REMINDERS {
                return super::respond_ephemeral(ctx, interaction, "リマインダーは最大25件です。")
                    .await;
            }
            let modal = CreateModal::new(cfgm(key, "reminder_new"), "リマインダーを追加")
                .components(vec![
                    modal_input(
                        "when",
                        "いつ（例: 10分 / 2時間 / 1日 / 30m）",
                        InputTextStyle::Short,
                        20,
                        true,
                        None,
                    ),
                    modal_input(
                        "message",
                        "メッセージ",
                        InputTextStyle::Paragraph,
                        500,
                        true,
                        None,
                    ),
                ]);
            open_modal(ctx, interaction, modal).await
        }
        ("timed", "reminder_delete") => {
            let s = timed_settings(data, gid);
            if s.reminders.is_empty() {
                return super::respond_ephemeral(ctx, interaction, "リマインダーがありません。")
                    .await;
            }
            let options: Vec<CreateSelectMenuOption> = s
                .reminders
                .iter()
                .map(|r| {
                    CreateSelectMenuOption::new(
                        format!(
                            "{} — {}",
                            jst_md_hm(r.due_epoch),
                            truncate_chars(&r.message, 40)
                        ),
                        &r.id,
                    )
                })
                .collect();
            interaction
                .create_response(
                    ctx,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content("削除するリマインダーを選んでください。")
                            .ephemeral(true)
                            .components(vec![string_row(
                                key,
                                "reminder_delete",
                                "リマインダーを選択",
                                options,
                            )]),
                    ),
                )
                .await?;
            Ok(())
        }
        // ---- customreplies ----
        ("customreplies", "reply_new") => {
            let s = replies_settings(data, gid);
            if s.replies.len() >= customreplies::MAX_REPLIES {
                return super::respond_ephemeral(ctx, interaction, "返信は最大25件です。").await;
            }
            let modal =
                CreateModal::new(cfgm(key, "reply_new"), "カスタム返信を追加").components(vec![
                    modal_input(
                        "trigger",
                        "言葉（トリガー）",
                        InputTextStyle::Short,
                        100,
                        true,
                        None,
                    ),
                    modal_input(
                        "response",
                        "返信内容",
                        InputTextStyle::Paragraph,
                        1500,
                        true,
                        None,
                    ),
                ]);
            open_modal(ctx, interaction, modal).await
        }
        ("customreplies", "reply_edit") => {
            let Some(selected_id) = state.selected_id.clone() else {
                return super::respond_ephemeral(ctx, interaction, "先に返信を選んでください。")
                    .await;
            };
            let s = replies_settings(data, gid);
            let Some(reply) = s.replies.iter().find(|r| r.id == selected_id) else {
                return super::respond_ephemeral(ctx, interaction, "先に返信を選んでください。")
                    .await;
            };
            let modal =
                CreateModal::new(cfgm(key, "reply_edit"), "カスタム返信を編集").components(vec![
                    modal_input(
                        "trigger",
                        "言葉（トリガー）",
                        InputTextStyle::Short,
                        100,
                        true,
                        Some(reply.trigger.clone()),
                    ),
                    modal_input(
                        "response",
                        "返信内容",
                        InputTextStyle::Paragraph,
                        1500,
                        true,
                        Some(reply.response.clone()),
                    ),
                ]);
            open_modal(ctx, interaction, modal).await
        }
        ("customreplies", "reply_delete") => {
            let Some(selected_id) = state.selected_id.clone() else {
                return super::respond_ephemeral(ctx, interaction, "先に返信を選んでください。")
                    .await;
            };
            let mut s = replies_settings(data, gid);
            s.replies.retain(|r| r.id != selected_id);
            save_replies(data, gid, &s);
            state.selected_id = None;
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("返信を削除しました。".into()),
            )
            .await
        }
        ("customreplies", "reply_match") => {
            let Some(selected_id) = state.selected_id.clone() else {
                return super::respond_ephemeral(ctx, interaction, "先に返信を選んでください。")
                    .await;
            };
            let mut s = replies_settings(data, gid);
            let Some(reply) = s.replies.iter_mut().find(|r| r.id == selected_id) else {
                return super::respond_ephemeral(ctx, interaction, "その返信は既にありません。")
                    .await;
            };
            reply.mode = match reply.mode {
                customreplies::MatchMode::Exact => customreplies::MatchMode::Contains,
                customreplies::MatchMode::Contains => customreplies::MatchMode::Exact,
            };
            let notice = match reply.mode {
                customreplies::MatchMode::Contains => "マッチ方式を部分一致（含む）にしました。",
                customreplies::MatchMode::Exact => "マッチ方式を完全一致にしました。",
            };
            save_replies(data, gid, &s);
            refresh(ctx, data, interaction, state, Some(notice.into())).await
        }
        ("customreplies", "reply_reaction") => {
            let Some(selected_id) = state.selected_id.clone() else {
                return super::respond_ephemeral(ctx, interaction, "先に返信を選んでください。")
                    .await;
            };
            let s = replies_settings(data, gid);
            let current = s
                .replies
                .iter()
                .find(|r| r.id == selected_id)
                .and_then(|r| r.reaction.clone());
            let modal = CreateModal::new(cfgm(key, "reaction"), "リアクション").components(vec![
                modal_input(
                    "reaction",
                    "リアクション（空欄で解除）",
                    InputTextStyle::Short,
                    100,
                    false,
                    current,
                ),
            ]);
            open_modal(ctx, interaction, modal).await
        }
        // ---- embed ----
        ("embed", "create") => {
            let modal = CreateModal::new(cfgm(key, "create"), "埋め込みを作成").components(vec![
                modal_input("title", "タイトル", InputTextStyle::Short, 256, true, None),
                modal_input(
                    "description",
                    "本文",
                    InputTextStyle::Paragraph,
                    4000,
                    true,
                    None,
                ),
                modal_input(
                    "color",
                    "色（#RRGGBB）",
                    InputTextStyle::Short,
                    7,
                    false,
                    None,
                ),
                modal_input(
                    "footer",
                    "フッター",
                    InputTextStyle::Short,
                    2048,
                    false,
                    None,
                ),
                modal_input(
                    "extra",
                    "追加要素（画像: URL / サムネ: URL / F: 見出し | 内容 | inline）",
                    InputTextStyle::Paragraph,
                    1500,
                    false,
                    None,
                ),
            ]);
            open_modal(ctx, interaction, modal).await
        }
        ("embed", "save_template") => {
            let has_spec = {
                let specs = data.assist.embed_last_specs.lock().unwrap();
                specs.contains_key(&(gid, interaction.user.id.get() as i64))
            };
            if !has_spec {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "このセッションでまだEmbedを作成していません。先に「埋め込みを作成」で投稿してください。",
                )
                .await;
            }
            let modal = CreateModal::new(cfgm(key, "template_name"), "テンプレとして保存")
                .components(vec![modal_input(
                    "name",
                    "テンプレ名",
                    InputTextStyle::Short,
                    30,
                    true,
                    None,
                )]);
            open_modal(ctx, interaction, modal).await
        }
        ("embed", "delete_template") => {
            let s = embedbuilder::settings(&raw_section(data, gid, key));
            if s.templates.is_empty() {
                return super::respond_ephemeral(ctx, interaction, "テンプレがありません。").await;
            }
            let mut names: Vec<String> = s.templates.iter().map(|(n, _)| n.clone()).collect();
            names.sort();
            let target = names[0].clone();
            // テンプレは {名前: spec} の dict として保存する。
            let pairs: Vec<(String, Json)> = s
                .templates
                .iter()
                .filter(|(n, _)| *n != target)
                .map(|(n, spec)| (n.clone(), spec_to_json(spec)))
                .collect();
            save_one(data, gid, key, "templates", Some(Json::Obj(pairs)));
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some(format!("テンプレ「{}」を削除しました。", target)),
            )
            .await
        }
        // ---- webhook ----
        ("webhook", "post") => {
            let s = webhookbuilder::settings(&raw_section(data, gid, key));
            if !s.enabled || s.channel_id.is_none() {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "Webhookビルダーは現在オフです。",
                )
                .await;
            }
            let modal = CreateModal::new(cfgm(key, "post"), "Webhookで投稿").components(vec![
                modal_input("username", "表示名", InputTextStyle::Short, 80, false, None),
                modal_input(
                    "avatar_url",
                    "アイコンURL",
                    InputTextStyle::Short,
                    1000,
                    false,
                    None,
                ),
                modal_input(
                    "content",
                    "本文",
                    InputTextStyle::Paragraph,
                    2000,
                    true,
                    None,
                ),
            ]);
            open_modal(ctx, interaction, modal).await
        }
        // ---- shiritori ----
        ("shiritori_resident", "toggle_channel") => {
            let Some(channel_id) = state.selected_channel_id else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "先にチャンネルを選んでください。",
                )
                .await;
            };
            let mut s = shiritori_resident::settings(&raw_section(data, gid, key));
            let notice = if s.channels.iter().any(|(id, _)| *id == channel_id) {
                s.channels.retain(|(id, _)| *id != channel_id);
                format!("<#{}> の常駐しりとりを解除しました。", channel_id)
            } else {
                if s.channels.len() >= shiritori_resident::MAX_CHANNELS {
                    return super::respond_ephemeral(
                        ctx,
                        interaction,
                        "対象チャンネルは最大5件です。",
                    )
                    .await;
                }
                s.channels.push((
                    channel_id,
                    shiritori_resident::ShiritoriState {
                        last_word: None,
                        used: Vec::new(),
                        chain: 0,
                        best: 0,
                        breaks: 0,
                        players: Vec::new(),
                    },
                ));
                format!("<#{}> を常駐しりとりの対象にしました。", channel_id)
            };
            save_shiritori(data, gid, &s);
            refresh(ctx, data, interaction, state, Some(notice)).await
        }
        ("shiritori_resident", "reset_chain") => {
            let Some(channel_id) = state.selected_channel_id else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "そのチャンネルは登録されていません。",
                )
                .await;
            };
            let mut s = shiritori_resident::settings(&raw_section(data, gid, key));
            let Some((_, st)) = s.channels.iter_mut().find(|(id, _)| *id == channel_id) else {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "そのチャンネルは登録されていません。",
                )
                .await;
            };
            st.last_word = None;
            st.used = Vec::new();
            st.chain = 0;
            save_shiritori(data, gid, &s);
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("チェーンをリセットしました（記録と参加者数は残ります）。".into()),
            )
            .await
        }
        // ---- luna_ai ----
        ("luna_ai", "reset") => {
            let s = luna_ai::normalize_settings(&raw_section(data, gid, key));
            let Some(channel_id) = s.channel_id else {
                return super::respond_ephemeral(ctx, interaction, "設置チャンネルが未設定です。")
                    .await;
            };
            // 会話リセットの実処理（バッチ BA）: ランタイム・ターン・記憶を消す。
            super::luna_ai::reset_conversation(data, gid, channel_id).await;
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some("Luna の記憶と直近の会話をリセットしました。".into()),
            )
            .await
        }
        ("luna_ai", "edit_persona") => {
            let s = luna_ai::normalize_settings(&raw_section(data, gid, key));
            let title = if s.custom.is_some() {
                "カスタム人格を編集"
            } else {
                "カスタム人格を登録"
            };
            let (name, persona, icon) = match &s.custom {
                Some(custom) => (
                    Some(custom.name.clone()),
                    Some(custom.persona.clone()),
                    Some(custom.icon_url.clone()),
                ),
                None => (None, None, None),
            };
            let modal = CreateModal::new(cfgm(key, "persona"), title).components(vec![
                modal_input("name", "名前", InputTextStyle::Short, 32, true, name),
                modal_input(
                    "persona",
                    "人格",
                    InputTextStyle::Paragraph,
                    2000,
                    true,
                    persona,
                ),
                modal_input(
                    "icon_url",
                    "アイコンURL",
                    InputTextStyle::Short,
                    500,
                    false,
                    icon,
                ),
            ]);
            open_modal(ctx, interaction, modal).await
        }
        ("luna_ai", "delete_persona") => {
            // その人格の記憶も一緒に消す（バッチ BA。Python 版 delete_custom_persona）。
            super::luna_ai::clear_persona_memory(data, gid).await;
            save_one(data, gid, key, "custom", Some(Json::Null));
            refresh(
                ctx,
                data,
                interaction,
                state,
                Some(
                    "カスタム人格を削除しました（その人格の記憶も削除）。既定の Luna に戻ります。"
                        .into(),
                ),
            )
            .await
        }
        _ => Ok(()),
    }
}

/// サーバースタッツの即時更新（Python 版 _update_all(force=True)）。
/// 対象 VC の名前を現在の統計へ書き換え、改名記録を保存する。
async fn update_stats_now(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    s: &stats::StatsSettings,
) {
    let gid = guild_id.get() as i64;
    let (member_count, snapshots, boosts) = {
        let guild = ctx.cache.guild(guild_id);
        match &guild {
            Some(guild) => {
                let snapshots: Vec<stats::MemberSnapshot> = guild
                    .members
                    .values()
                    .map(|m| {
                        let offline = guild
                            .presences
                            .get(&m.user.id)
                            .map(|p| p.status == serenity::OnlineStatus::Offline)
                            .unwrap_or(true);
                        stats::MemberSnapshot {
                            bot: m.user.bot,
                            offline,
                        }
                    })
                    .collect();
                (
                    Some(guild.member_count as i64),
                    snapshots,
                    guild.premium_subscription_count.unwrap_or(0) as i64,
                )
            }
            None => (None, Vec::new(), 0),
        }
    };
    let (members, online, boost) = stats::counts(member_count, &snapshots, boosts);
    let targets: [(&str, Option<i64>, i64); 3] = [
        ("member", s.member_channel_id, members),
        ("online", s.online_channel_id, online),
        ("boost", s.boost_channel_id, boost),
    ];
    let raw = raw_section(data, gid, stats::KEY);
    let mut renames = stats::last_renames_by_channel(&raw);
    let now = now_epoch_seconds();
    for (kind, channel_id, count) in targets {
        let Some(channel_id) = channel_id else {
            continue;
        };
        let Some(label) = stats::label_for(kind) else {
            continue;
        };
        let name = stats::channel_name(label, count);
        let channel = ChannelId::new(channel_id as u64);
        if channel
            .edit(ctx, serenity::EditChannel::new().name(name))
            .await
            .is_ok()
        {
            renames.insert(channel_id, now);
        }
    }
    let pruned = stats::prune_renames(&renames, now);
    let obj: Vec<(String, Json)> = pruned.into_iter().map(|(k, v)| (k, Json::Num(v))).collect();
    save_one(
        data,
        gid,
        stats::KEY,
        "last_rename_channels",
        Some(Json::Obj(obj)),
    );
}

/// 常駐しりとりの設定（channels）を丸ごと保存する。
fn save_shiritori(data: &Data, gid: i64, s: &shiritori_resident::ShiritoriResidentSettings) {
    let channels: Vec<(String, Json)> = s
        .channels
        .iter()
        .map(|(channel_id, st)| {
            let players: Vec<(String, Json)> = st
                .players
                .iter()
                .map(|(user_id, count)| (user_id.clone(), Json::Int(*count)))
                .collect();
            (
                channel_id.to_string(),
                Json::Obj(vec![
                    (
                        "last_word".into(),
                        st.last_word.clone().map(Json::Str).unwrap_or(Json::Null),
                    ),
                    (
                        "used".into(),
                        Json::Arr(st.used.iter().cloned().map(Json::Str).collect()),
                    ),
                    ("chain".into(), Json::Int(st.chain)),
                    ("best".into(), Json::Int(st.best)),
                    ("breaks".into(), Json::Int(st.breaks)),
                    ("players".into(), Json::Obj(players)),
                ]),
            )
        })
        .collect();
    save_pairs(
        data,
        gid,
        shiritori_resident::KEY,
        vec![
            ("enabled".into(), Some(Json::Bool(s.enabled))),
            ("channels".into(), Some(Json::Obj(channels))),
        ],
    );
}

// ---------------------------------------------------------------------
// モーダル送信（assist:cfgm:{key}:{name}）
// ---------------------------------------------------------------------

/// 設定画面のモーダル送信の入口（mod.rs から呼ばれる）。
pub async fn handle_modal(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
) -> Result<(), Error> {
    let Some(message) = &interaction.message else {
        return Ok(());
    };
    let message_id = message.id.get();
    let mut state = super::panel::state_for(data, message_id, interaction.user.id.get());
    if state.owner_id != interaction.user.id.get() {
        return Ok(());
    }
    let result = handle_modal_inner(ctx, data, interaction, &mut state).await;
    super::panel::save_state(data, message_id, state);
    result
}

/// モーダル送信後に設定画面を再描画する（UpdateMessage）。
async fn modal_refresh(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
    state: &PanelUiState,
    notice: Option<String>,
) -> Result<(), Error> {
    let (Some(guild_id), Some(key)) = (interaction.guild_id, state.feature.clone()) else {
        return Ok(());
    };
    let screen = render(ctx, data, guild_id, state, &key, notice.as_deref()).await;
    crate::shared::cv2::respond_update_modal(
        &ctx.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&screen.embed, &screen.components),
    )
    .await?;
    Ok(())
}

async fn handle_modal_inner(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
    state: &mut PanelUiState,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    let custom_id = interaction.data.custom_id.clone();
    let Some(rest) = custom_id.strip_prefix("assist:cfgm:") else {
        return Ok(());
    };
    let mut parts = rest.splitn(2, ':');
    let (key, name) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if state.feature.is_none() {
        state.feature = Some(key.to_string());
    }
    let value = |id: &str| super::modal_value(interaction, id);
    match (key, name) {
        ("welcome", "message_welcome") | ("welcome", "message_goodbye") => {
            let field = if name == "message_welcome" {
                "welcome_message"
            } else {
                "goodbye_message"
            };
            let text = value("message");
            let text = text.trim().to_string();
            let stored = if text.is_empty() {
                if name == "message_welcome" {
                    welcome_logic::DEFAULT_WELCOME.to_string()
                } else {
                    welcome_logic::DEFAULT_GOODBYE.to_string()
                }
            } else {
                text
            };
            save_one(data, gid, key, field, Some(Json::Str(stored)));
            modal_refresh(
                ctx,
                data,
                interaction,
                state,
                Some("メッセージを保存しました。".into()),
            )
            .await
        }
        ("leveling", "rewards") => {
            let text = value("rewards");
            match leveling::parse_rewards(&text) {
                Err(error) => {
                    super::respond_ephemeral_modal(
                        ctx,
                        interaction,
                        &format!("保存できませんでした: {}", error),
                    )
                    .await
                }
                Ok(rewards) => {
                    let role_ids: Vec<i64> = rewards.values().copied().collect();
                    if !role_ids.is_empty() && !can_assign(ctx, guild_id, &role_ids) {
                        return super::respond_ephemeral_modal(
                            ctx,
                            interaction,
                            "ロールの管理権限、または自分より上のロールを設定しようとしています。",
                        )
                        .await;
                    }
                    let obj: Vec<(String, Json)> = rewards
                        .iter()
                        .map(|(level, role_id)| (level.to_string(), Json::Int(*role_id)))
                        .collect();
                    save_one(data, gid, key, "role_rewards", Some(Json::Obj(obj)));
                    modal_refresh(
                        ctx,
                        data,
                        interaction,
                        state,
                        Some("レベル報酬を保存しました。".into()),
                    )
                    .await
                }
            }
        }
        ("tempvoice", "template") => {
            let text = value("template");
            let text = text.trim().to_string();
            let stored = if text.is_empty() {
                tempvoice::DEFAULT_TEMPLATE.to_string()
            } else {
                text
            };
            save_one(data, gid, key, "name_template", Some(Json::Str(stored)));
            modal_refresh(
                ctx,
                data,
                interaction,
                state,
                Some("名前テンプレートを保存しました。".into()),
            )
            .await
        }
        ("tempvoice", "limit") => {
            let text = value("limit");
            match text.trim().parse::<i64>() {
                Ok(n) if (0..=99).contains(&n) => {
                    save_one(data, gid, key, "user_limit", Some(Json::Int(n)));
                    modal_refresh(
                        ctx,
                        data,
                        interaction,
                        state,
                        Some("既定の人数上限を保存しました。".into()),
                    )
                    .await
                }
                _ => {
                    super::respond_ephemeral_modal(
                        ctx,
                        interaction,
                        "0〜99の数字を入力してください。",
                    )
                    .await
                }
            }
        }
        ("autoreact", "emojis") => {
            let text = value("emojis");
            let emojis = autoreact::parse_emojis(&text);
            if emojis.is_empty() {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "絵文字を1つ以上入力してください。",
                )
                .await;
            }
            let count = emojis.len();
            save_one(
                data,
                gid,
                key,
                "emojis",
                Some(Json::Arr(emojis.into_iter().map(Json::Str).collect())),
            );
            // Python 版は画面を更新せず ephemeral で知らせる。
            super::respond_ephemeral_modal(
                ctx,
                interaction,
                &format!("自動リアクションを{}個保存しました。", count),
            )
            .await
        }
        ("reactionroles", "message") => {
            let text = value("message_id");
            match text.trim().parse::<i64>() {
                Ok(message_id) => {
                    save_pairs(
                        data,
                        gid,
                        key,
                        vec![
                            ("message_id".into(), Some(Json::Int(message_id))),
                            ("mappings".into(), Some(Json::Obj(Vec::new()))),
                        ],
                    );
                    modal_refresh(
                        ctx,
                        data,
                        interaction,
                        state,
                        Some("対象メッセージを保存しました。".into()),
                    )
                    .await
                }
                Err(_) => {
                    super::respond_ephemeral_modal(
                        ctx,
                        interaction,
                        "メッセージIDが正しくありません。",
                    )
                    .await
                }
            }
        }
        ("reactionroles", "mappings") => {
            let text = value("mappings");
            match reactionroles::parse_mappings(&text) {
                Err(error) => {
                    super::respond_ephemeral_modal(
                        ctx,
                        interaction,
                        &format!("保存できませんでした: {}", error),
                    )
                    .await
                }
                Ok(mappings) => {
                    let role_ids: Vec<i64> = mappings.iter().map(|(_, id)| *id).collect();
                    if !role_ids.is_empty() && !can_assign(ctx, guild_id, &role_ids) {
                        return super::respond_ephemeral_modal(
                            ctx,
                            interaction,
                            "ロールの管理権限、または自分より上のロールを設定しようとしています。",
                        )
                        .await;
                    }
                    let obj: Vec<(String, Json)> = mappings
                        .iter()
                        .map(|(emoji, role_id)| (emoji.clone(), Json::Int(*role_id)))
                        .collect();
                    save_one(data, gid, key, "mappings", Some(Json::Obj(obj)));
                    // 対象メッセージへリアクションを反映する。
                    let s = reactionroles::settings(&raw_section(data, gid, key));
                    if let (Some(channel_id), Some(message_id)) = (s.channel_id, s.message_id) {
                        if let Ok(message) = ChannelId::new(channel_id as u64)
                            .message(ctx, serenity::MessageId::new(message_id as u64))
                            .await
                        {
                            for (emoji, _) in &s.mappings {
                                let _ = message
                                    .react(ctx, ReactionType::Unicode(emoji.clone()))
                                    .await;
                            }
                        }
                    }
                    modal_refresh(
                        ctx,
                        data,
                        interaction,
                        state,
                        Some("絵文字とロールを保存しました。".into()),
                    )
                    .await
                }
            }
        }
        ("timed", "schedule_new") | ("timed", "schedule_edit") => {
            let time_text = value("time");
            let Some((hour, minute)) = timed::parse_time(time_text.trim()) else {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "時刻は HH:MM（例: 20:00）で入力してください。",
                )
                .await;
            };
            let message = value("message");
            let message = message.trim().to_string();
            if message.is_empty() {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "メッセージを入力してください。",
                )
                .await;
            }
            let time = format!("{:02}:{:02}", hour, minute);
            let mut s = timed_settings(data, gid);
            if name == "schedule_new" {
                let id = super::gen_id(12);
                s.schedules.push(timed::Schedule {
                    id: id.clone(),
                    time,
                    message,
                    last_sent: String::new(),
                });
                state.selected_id = Some(id);
            } else {
                let Some(selected_id) = state.selected_id.clone() else {
                    return super::respond_ephemeral_modal(
                        ctx,
                        interaction,
                        "先に告知を選んでください。",
                    )
                    .await;
                };
                let Some(schedule) = s.schedules.iter_mut().find(|sc| sc.id == selected_id) else {
                    return super::respond_ephemeral_modal(
                        ctx,
                        interaction,
                        "その告知は既にありません。",
                    )
                    .await;
                };
                schedule.time = time;
                schedule.message = message;
            }
            save_timed(data, gid, &s);
            modal_refresh(
                ctx,
                data,
                interaction,
                state,
                Some("タイマー告知を保存しました。".into()),
            )
            .await
        }
        ("timed", "reminder_new") => {
            let when_text = value("when");
            let Some(seconds) = timed::parse_relative_time(when_text.trim()) else {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "時間は「10分」「2時間」「1日」「30m」のように入力してください（30秒〜30日）。",
                )
                .await;
            };
            let message = value("message");
            let message = message.trim().to_string();
            if message.is_empty() {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "メッセージを入力してください。",
                )
                .await;
            }
            let mut s = timed_settings(data, gid);
            let due_epoch = now_epoch_seconds() + seconds as f64;
            s.reminders.push(timed::Reminder {
                id: super::gen_id(12),
                user_id: interaction.user.id.get() as i64,
                channel_id: s.channel_id,
                message,
                due_at: crate::logic::support::server_assist::timed::format_iso_utc(due_epoch),
                due_epoch,
            });
            save_timed(data, gid, &s);
            modal_refresh(
                ctx,
                data,
                interaction,
                state,
                Some(format!(
                    "リマインダーを登録しました（{}）。",
                    jst_md_hm(due_epoch)
                )),
            )
            .await
        }
        ("customreplies", "reply_new") | ("customreplies", "reply_edit") => {
            let trigger = value("trigger");
            let trigger = trigger.trim().to_string();
            let response = value("response");
            let response = response.trim().to_string();
            if trigger.is_empty() || response.is_empty() {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "言葉と返信内容を入力してください。",
                )
                .await;
            }
            let mut s = replies_settings(data, gid);
            let editing_id = if name == "reply_edit" {
                state.selected_id.clone()
            } else {
                None
            };
            if name == "reply_edit" && !s.replies.iter().any(|r| Some(&r.id) == editing_id.as_ref())
            {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "この返信はすでに削除されています。",
                )
                .await;
            }
            // 重複チェック（トリガー＋マッチ方式の組）。
            let new_key = customreplies::trigger_key(&trigger);
            let duplicate = s.replies.iter().any(|r| {
                Some(&r.id) != editing_id.as_ref()
                    && customreplies::trigger_key(&r.trigger) == new_key
                    && r.mode
                        == editing_id
                            .as_ref()
                            .and_then(|id| s.replies.iter().find(|x| &x.id == id))
                            .map(|x| x.mode)
                            .unwrap_or(customreplies::MatchMode::Exact)
            });
            if duplicate {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    &format!(
                        "同じトリガー `{}` は既に登録されています。別の言葉を指定してください。",
                        trigger
                    ),
                )
                .await;
            }
            if let Some(editing_id) = &editing_id {
                let reply = s
                    .replies
                    .iter_mut()
                    .find(|r| &r.id == editing_id)
                    .expect("存在確認済み");
                reply.trigger = trigger;
                reply.response = response;
            } else {
                let id = super::gen_id(12);
                s.replies.push(customreplies::CustomReply {
                    id: id.clone(),
                    trigger,
                    response,
                    role_id: None,
                    mode: customreplies::MatchMode::Exact,
                    reaction: None,
                });
                state.selected_id = Some(id);
            }
            save_replies(data, gid, &s);
            modal_refresh(
                ctx,
                data,
                interaction,
                state,
                Some("カスタム返信を保存しました。".into()),
            )
            .await
        }
        ("customreplies", "reaction") => {
            let Some(selected_id) = state.selected_id.clone() else {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "先に返信を選んでください。",
                )
                .await;
            };
            let text = value("reaction");
            let text = text.trim().to_string();
            let mut s = replies_settings(data, gid);
            let Some(reply) = s.replies.iter_mut().find(|r| r.id == selected_id) else {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "その返信は既にありません。",
                )
                .await;
            };
            let notice = if text.is_empty() {
                reply.reaction = None;
                "リアクションを解除しました。".to_string()
            } else {
                reply.reaction = Some(text.clone());
                format!("リアクションを {} にしました。", text)
            };
            save_replies(data, gid, &s);
            modal_refresh(ctx, data, interaction, state, Some(notice)).await
        }
        ("embed", "create") => submit_embed_create(ctx, data, interaction).await,
        ("embed", "template_name") => {
            let name = value("name");
            let name = name.trim().to_string();
            if name.is_empty() {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "テンプレ名を入力してください。",
                )
                .await;
            }
            let spec = {
                let specs = data.assist.embed_last_specs.lock().unwrap();
                specs.get(&(gid, interaction.user.id.get() as i64)).cloned()
            };
            let Some(spec) = spec else {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "このセッションでまだEmbedを作成していません。先に「埋め込みを作成」で投稿してください。",
                )
                .await;
            };
            let s = embedbuilder::settings(&raw_section(data, gid, key));
            let is_new = !s.templates.iter().any(|(n, _)| n == &name);
            if is_new && s.templates.len() >= embedbuilder::MAX_TEMPLATES {
                return super::respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "テンプレは最大5件です。先に削除してください。",
                )
                .await;
            }
            let mut pairs: Vec<(String, Json)> = s
                .templates
                .iter()
                .filter(|(n, _)| n != &name)
                .map(|(n, sp)| (n.clone(), spec_to_json(sp)))
                .collect();
            pairs.push((name.clone(), spec_to_json(&spec)));
            save_one(data, gid, key, "templates", Some(Json::Obj(pairs)));
            modal_refresh(
                ctx,
                data,
                interaction,
                state,
                Some(format!("テンプレ「{}」を保存しました。", name)),
            )
            .await
        }
        ("webhook", "post") => submit_webhook_post(ctx, data, interaction).await,
        ("luna_ai", "persona") => {
            let cleaned = luna_ai::validate_custom(
                &Json::Str(value("name")),
                &Json::Str(value("persona")),
                &Json::Str(value("icon_url")),
            );
            let cleaned = match cleaned {
                Ok(cleaned) => cleaned,
                Err(error) => {
                    return super::respond_ephemeral_modal(ctx, interaction, &error).await;
                }
            };
            let cleaned_json = Json::Obj(vec![
                ("name".into(), Json::Str(cleaned.name.clone())),
                ("persona".into(), Json::Str(cleaned.persona.clone())),
                ("icon_url".into(), Json::Str(cleaned.icon_url.clone())),
            ]);
            let raw = raw_section(data, gid, key);
            let existing = raw.get("custom").cloned().unwrap_or(Json::Null);
            let with_id = luna_ai::with_persona_id(&cleaned_json, &existing, &super::gen_id(12));
            save_one(data, gid, key, "custom", Some(with_id));
            // Python 版は画面を更新せず ephemeral で知らせる。
            super::respond_ephemeral_modal(
                ctx,
                interaction,
                &format!("カスタム人格「{}」を保存しました。", cleaned.name),
            )
            .await
        }
        _ => Ok(()),
    }
}

/// 埋め込み作成モーダルの送信（Python 版 EmbedCreateModal.on_submit）。
async fn submit_embed_create(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    let permissions = interaction
        .member
        .as_ref()
        .and_then(|m| m.permissions)
        .unwrap_or_default();
    if !permissions.manage_guild() {
        return super::respond_ephemeral_modal(
            ctx,
            interaction,
            "この操作には「サーバーの管理」権限が必要です。",
        )
        .await;
    }
    let s = embedbuilder::settings(&raw_section(data, gid, embedbuilder::KEY));
    let value = |id: &str| super::modal_value(interaction, id);
    let color = match embedbuilder::parse_color(&Json::Str(value("color"))) {
        Ok(color) => color,
        Err(_) => {
            return super::respond_ephemeral_modal(
                ctx,
                interaction,
                "色は #RRGGBB の形式で指定してください。",
            )
            .await;
        }
    };
    let extra = embedbuilder::parse_extra_lines(&value("extra"));
    let spec = embedbuilder::EmbedSpec {
        title: value("title"),
        description: value("description"),
        color,
        footer: value("footer"),
        image_url: extra.image_url,
        thumbnail_url: extra.thumbnail_url,
        fields: extra.fields,
    };
    let built = match embedbuilder::build_embed(&spec) {
        Ok(built) => built,
        Err(error) => return super::respond_ephemeral_modal(ctx, interaction, &error).await,
    };
    let Some(channel_id) = s.channel_id else {
        return super::respond_ephemeral_modal(
            ctx,
            interaction,
            "投稿先のチャンネルが見つかりません。",
        )
        .await;
    };
    {
        let mut specs = data.assist.embed_last_specs.lock().unwrap();
        specs.insert((gid, interaction.user.id.get() as i64), spec);
    }
    let acquired = {
        let mut cooldowns = data.assist.embed_post_cooldowns.lock().unwrap();
        cooldowns.try_acquire(
            (gid, interaction.user.id.get() as i64),
            data.monotonic_now(),
            embedbuilder::POST_COOLDOWN,
        )
    };
    if !acquired {
        return super::respond_ephemeral_modal(
            ctx,
            interaction,
            "連続で投稿できません。少し待ってください。",
        )
        .await;
    }
    super::defer_modal(ctx, interaction, true).await?;
    let channel = ChannelId::new(channel_id as u64);
    match channel
        .send_message(ctx, CreateMessage::new().embed(built_to_embed(&built)))
        .await
    {
        Ok(_) => {
            super::followup_modal(
                ctx,
                interaction,
                &format!("<#{}> に送信しました。", channel_id),
                true,
            )
            .await
        }
        Err(_) => {
            super::followup_modal(ctx, interaction, "Embedを送信できませんでした。", true).await
        }
    }
}

/// Webhook 投稿モーダルの送信（Python 版 WebhookPostModal.on_submit）。
async fn submit_webhook_post(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return Ok(());
    };
    let gid = guild_id.get() as i64;
    let value = |id: &str| super::modal_value(interaction, id);
    let content = value("content");
    if content.trim().is_empty() {
        return super::respond_ephemeral_modal(ctx, interaction, "本文を入力してください。").await;
    }
    let s = webhookbuilder::settings(&raw_section(data, gid, webhookbuilder::KEY));
    if !s.enabled || s.channel_id.is_none() {
        return super::respond_ephemeral_modal(ctx, interaction, "Webhookビルダーは現在オフです。")
            .await;
    }
    let channel_id = s.channel_id.unwrap();
    let acquired = {
        let mut cooldowns = data.assist.webhook_post_cooldowns.lock().unwrap();
        cooldowns.try_acquire(
            (gid, interaction.user.id.get() as i64),
            data.monotonic_now(),
            webhookbuilder::POST_COOLDOWN,
        )
    };
    if !acquired {
        return super::respond_ephemeral_modal(
            ctx,
            interaction,
            "連続で投稿できません。少し待ってください。",
        )
        .await;
    }
    super::defer_modal(ctx, interaction, true).await?;
    let channel = ChannelId::new(channel_id as u64);
    // 既存の専用 Webhook を探し、無ければ作る。
    let webhook = async {
        let existing = channel.webhooks(ctx).await.ok().and_then(|hooks| {
            hooks
                .into_iter()
                .find(|h| h.name.as_deref() == Some(webhookbuilder::WEBHOOK_NAME))
        });
        match existing {
            Some(hook) => Some(hook),
            None => channel
                .create_webhook(
                    ctx,
                    serenity::CreateWebhook::new(webhookbuilder::WEBHOOK_NAME),
                )
                .await
                .ok(),
        }
    }
    .await;
    let Some(webhook) = webhook else {
        return super::followup_modal(ctx, interaction, "Webhookで投稿できませんでした。", true)
            .await;
    };
    let mut builder = serenity::ExecuteWebhook::new()
        .content(content)
        .allowed_mentions(
            serenity::CreateAllowedMentions::new()
                .everyone(false)
                .empty_users()
                .empty_roles(),
        );
    if let Some(username) = webhookbuilder::sanitize_username(Some(&value("username"))) {
        builder = builder.username(username);
    }
    if let Some(avatar) = webhookbuilder::valid_avatar_url(Some(&value("avatar_url"))) {
        builder = builder.avatar_url(avatar);
    }
    match webhook.execute(ctx, false, builder).await {
        Ok(_) => {
            super::followup_modal(
                ctx,
                interaction,
                &format!("<#{}> に投稿しました。", channel_id),
                true,
            )
            .await
        }
        Err(error) => {
            tracing::warn!("Webhook投稿に失敗しました: guild={gid}: {error}");
            super::followup_modal(ctx, interaction, "Webhookで投稿できませんでした。", true).await
        }
    }
}
