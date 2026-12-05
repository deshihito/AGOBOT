//! /help の Discord 配線。
//! 元: src/core/help/help/cog.py（HelpCog / CatalogHelpCommand）と
//!     src/cogs/help.py（入口）。
//!
//! カタログは poise に登録されたコマンド一覧から配線側で組み立てる
//! （Python 版 build_catalog(bot) 相当）。組み立て済みカタログは
//! Data.help_catalog に起動時へ1回だけ入れる（Python 版の
//! registered_commands の署名によるキャッシュと同じく、登録内容が
//! 変わらない限り作り直さない）。
//!
//! 画面遷移（HelpView / CommandView / BackView）は main.rs の
//! InteractionCreate から custom_id `panel:help:*` でここへ振り分ける
//! 永続方式にした（poise には discord.py の View が無いため）。
//! Python 版との差分:
//! - パネルは Components V2 ではなく Embed＋ボタン/セレクト
//!   （AGOBOT の既定方針）。
//! - View のタイムアウト（600秒無操作でメッセージ削除）は
//!   spawn_timeout_watch で再現している。
//! - プレフィックスコマンドの usage は poise が signature を持たない
//!   ため、引数列から `<必須>` / `[任意]` の形で組み立てる。
//!   オプションの型名も取得できないため "string" 固定。
//! - スラッシュ側のオプション型・範囲は type_setter を
//!   CreateCommandOption へ適用し JSON 化して読み取る。

use std::collections::HashMap;
use std::sync::Mutex;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, ReactionType,
};

use crate::features::game::hub_guides::GAME_GUIDES;
use crate::features::{Context, Data, Error};
use crate::logic::general::action_registry::{
    build_game_actions, build_help_actions, build_support_actions, build_vc_actions,
    default_general_specs, SupportChoice,
};
use crate::logic::help::help::{
    build_catalog, category_pages, clip, command_choices, command_embed, command_key, command_meta,
    command_not_found_message, default_categories, find_command, guide_embed, overview_embed,
    panel_action_lines, slash_option, slash_usage, visible_commands, Catalog, CatalogCommand,
    EmbedData, PanelSpec, SlashParam, BOOK, CATEGORY_GUIDE, COLOR, SELECT_OPTIONS,
};
use crate::logic::support::common::{SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, SUPPORT_GENRES};
use crate::logic::support::emojis::{BACK, LEFT, RIGHT};

// ---------------------------------------------------------------------
// カタログの組み立て（registered_commands / _slash_entry / _prefix_entry）
// ---------------------------------------------------------------------

/// poise の Permissions からカタログ用の権限名を引く対応表。
fn permission_names(perms: serenity::Permissions) -> Vec<String> {
    let table: [(serenity::Permissions, &str); 17] = [
        (serenity::Permissions::ADMINISTRATOR, "administrator"),
        (serenity::Permissions::MANAGE_GUILD, "manage_guild"),
        (serenity::Permissions::MANAGE_CHANNELS, "manage_channels"),
        (serenity::Permissions::MANAGE_MESSAGES, "manage_messages"),
        (serenity::Permissions::MANAGE_ROLES, "manage_roles"),
        (serenity::Permissions::MANAGE_WEBHOOKS, "manage_webhooks"),
        (serenity::Permissions::MODERATE_MEMBERS, "moderate_members"),
        (serenity::Permissions::KICK_MEMBERS, "kick_members"),
        (serenity::Permissions::BAN_MEMBERS, "ban_members"),
        (serenity::Permissions::VIEW_CHANNEL, "view_channel"),
        (serenity::Permissions::SEND_MESSAGES, "send_messages"),
        (serenity::Permissions::EMBED_LINKS, "embed_links"),
        (serenity::Permissions::ATTACH_FILES, "attach_files"),
        (serenity::Permissions::ADD_REACTIONS, "add_reactions"),
        (
            serenity::Permissions::READ_MESSAGE_HISTORY,
            "read_message_history",
        ),
        (serenity::Permissions::CONNECT, "connect"),
        (serenity::Permissions::SPEAK, "speak"),
    ];
    table
        .iter()
        .filter(|(flag, _)| perms.contains(*flag))
        .map(|(_, name)| name.to_string())
        .collect()
}

/// type_setter を適用した CreateCommandOption の JSON から
/// (型名, 最小値, 最大値) を読む。読めなければ string 扱い。
fn param_type_info(
    param: &poise::CommandParameter<Data, Error>,
) -> (String, Option<f64>, Option<f64>) {
    let Some(setter) = param.type_setter else {
        return ("string".to_string(), None, None);
    };
    let builder = setter(serenity::CreateCommandOption::new(
        serenity::CommandOptionType::String,
        param.name.clone(),
        param.description.clone().unwrap_or_default(),
    ));
    let Ok(value) = serde_json::to_value(&builder) else {
        return ("string".to_string(), None, None);
    };
    let type_name = match value.get("type").and_then(|v| v.as_i64()) {
        Some(3) => "string",
        Some(4) => "integer",
        Some(5) => "boolean",
        Some(6) => "user",
        Some(7) => "channel",
        Some(8) => "role",
        Some(9) => "mentionable",
        Some(10) => "number",
        Some(11) => "attachment",
        _ => "string",
    }
    .to_string();
    let min_value = value.get("min_value").and_then(|v| v.as_f64());
    let max_value = value.get("max_value").and_then(|v| v.as_f64());
    (type_name, min_value, max_value)
}

fn slash_entry(command: &poise::Command<Data, Error>, qualified_name: &str) -> CatalogCommand {
    let options = command
        .parameters
        .iter()
        .map(|param| {
            let (type_name, min_value, max_value) = param_type_info(param);
            slash_option(&SlashParam {
                display_name: param.name.clone(),
                type_name,
                required: param.required,
                description: param.description.clone(),
                min_value,
                max_value,
                choices: param.choices.iter().map(|c| c.name.clone()).collect(),
            })
        })
        .collect::<Vec<_>>();
    CatalogCommand {
        name: qualified_name.to_string(),
        kind: "slash".to_string(),
        category: None,
        summary: crate::logic::help::help::clean_description(command.description.as_deref()),
        usage: slash_usage(qualified_name, &options),
        options,
        permissions: permission_names(command.default_member_permissions),
        guild_only: command.guild_only,
        aliases: Vec::new(),
        hidden: command.hide_in_help,
        guide: None,
    }
}

fn prefix_entry(command: &poise::Command<Data, Error>, qualified_name: &str) -> CatalogCommand {
    let options = command
        .parameters
        .iter()
        .map(|param| crate::logic::help::help::CommandOption {
            name: param.name.clone(),
            type_name: "string".to_string(),
            required: param.required,
            description: param
                .description
                .clone()
                .unwrap_or_default()
                .trim()
                .to_string(),
        })
        .collect::<Vec<_>>();
    let signature = options
        .iter()
        .map(|option| {
            if option.required {
                format!("<{}>", option.name)
            } else {
                format!("[{}]", option.name)
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let usage = if signature.is_empty() {
        format!("!{qualified_name}")
    } else {
        format!("!{qualified_name} {signature}")
    };
    CatalogCommand {
        name: qualified_name.to_string(),
        kind: "prefix".to_string(),
        category: None,
        summary: crate::logic::help::help::prefix_summary(
            command.description.as_deref(),
            None,
            command.help_text.as_deref(),
        ),
        usage,
        options,
        permissions: Vec::new(),
        guild_only: command.guild_only,
        aliases: command.aliases.clone(),
        // Python 版 _prefix_entry は常に hidden=True（公開ヘルプに載せない）。
        hidden: true,
        guide: None,
    }
}

fn walk_commands(
    commands: &[poise::Command<Data, Error>],
    parent: &str,
    entries: &mut Vec<CatalogCommand>,
) {
    for command in commands {
        let qualified = if parent.is_empty() {
            command.name.clone()
        } else {
            format!("{parent} {}", command.name)
        };
        if !command.subcommands.is_empty() {
            // Group はエントリにせず、葉コマンドだけを辿る（Python 版
            // walk_commands が Group を除くのと同じ）。
            walk_commands(&command.subcommands, &qualified, entries);
            continue;
        }
        if command.slash_action.is_some() {
            entries.push(slash_entry(command, &qualified));
        }
        if command.prefix_action.is_some() {
            entries.push(prefix_entry(command, &qualified));
        }
    }
}

/// 登録コマンド全体からカタログを組み立てる（build_catalog 相当）。
pub fn build_catalog_from(commands: &[poise::Command<Data, Error>]) -> Catalog {
    let mut entries = Vec::new();
    walk_commands(commands, "", &mut entries);
    let game_guides: Vec<(&str, Option<&str>)> = GAME_GUIDES
        .iter()
        .map(|guide| (guide.id, Some(guide.guide)))
        .collect();
    let generated_at = crate::features::general::econ::iso_from_epoch(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0),
    );
    build_catalog(
        entries,
        &command_meta,
        default_categories(),
        &generated_at,
        &game_guides,
    )
}

/// 起動時に main.rs の setup からカタログを1回だけ入れる。
pub fn install_catalog(data: &Data, commands: &[poise::Command<Data, Error>]) {
    let catalog = build_catalog_from(commands);
    let _ = data.help_catalog.set(catalog);
}

/// パネル機能の一覧（panel_action_lines の入力）。
fn panel_specs() -> Vec<PanelSpec> {
    let mut specs: Vec<PanelSpec> = Vec::new();
    let mut push = |result: Result<Vec<crate::logic::general::quick::ActionSpec>, String>| {
        if let Ok(list) = result {
            specs.extend(list.into_iter().map(|spec| PanelSpec {
                root: spec.root,
                genre: spec.genre,
                genre_label: spec.genre_label,
                label: spec.label,
            }));
        }
    };
    push(default_general_specs());
    push(build_vc_actions());
    push(build_help_actions());
    let games: Vec<(&str, &str)> = GAME_GUIDES.iter().map(|g| (g.id, g.name)).collect();
    push(build_game_actions(&games));
    let support_actions: Vec<SupportChoice> = SUPPORT_ACTIONS
        .iter()
        .map(|(name, value)| SupportChoice {
            name: name.to_string(),
            value: value.to_string(),
        })
        .collect();
    let support_genres: Vec<(&str, (&str, &str))> = SUPPORT_GENRES
        .iter()
        .map(|(id, label, desc)| (*id, (*label, *desc)))
        .collect();
    push(build_support_actions(
        &support_actions,
        SUPPORT_ACTIONS_BY_GENRE,
        &support_genres,
        &std::collections::BTreeMap::new(),
    ));
    specs
}

// ---------------------------------------------------------------------
// 画面状態と描画（HelpView / CommandView / BackView）
// ---------------------------------------------------------------------

/// パネルの画面種別と「戻る」先。
#[derive(Debug, Clone, PartialEq)]
pub enum HelpScreen {
    Overview,
    Category {
        category_id: String,
        page: usize,
    },
    Command {
        key: String,
    },
    Guide {
        category_id: Option<String>,
        page: usize,
        embed: EmbedData,
    },
}

/// メッセージ単位のパネル状態（Python 版 View の保持分）。
#[derive(Debug, Clone)]
pub struct HelpPanelState {
    pub owner_id: u64,
    pub screen: HelpScreen,
    /// 最終操作時刻（Python 版 View の timeout=600 判定用）。
    pub last_activity: std::time::Instant,
    /// パネルのあるチャンネル（タイムアウト時のメッセージ削除用）。
    pub channel_id: u64,
}

/// /help の実行時状態（カタログは Data.help_catalog 側）。
pub struct HelpFeature {
    pub panels: std::sync::Arc<Mutex<HashMap<u64, HelpPanelState>>>,
}

impl HelpFeature {
    pub fn new() -> Self {
        HelpFeature {
            panels: std::sync::Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

/// Python 版 HelpView の timeout=600 + delete_message_on_timeout 相当:
/// 600 秒間操作が無ければパネルメッセージを削除して状態を破棄する。
fn spawn_timeout_watch(ctx: &serenity::Context, data: &Data, channel_id: u64, message_id: u64) {
    let http = ctx.http.clone();
    let panels = data.help.panels.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            let idle = {
                let guard = panels.lock().unwrap();
                guard
                    .get(&message_id)
                    .map(|state| state.last_activity.elapsed())
            };
            match idle {
                None => break,
                Some(elapsed) if elapsed >= std::time::Duration::from_secs(600) => {
                    let channel = serenity::ChannelId::new(channel_id);
                    let _ = channel
                        .delete_message(&http, serenity::MessageId::new(message_id))
                        .await;
                    panels.lock().unwrap().remove(&message_id);
                    break;
                }
                Some(_) => {}
            }
        }
    });
}

impl Default for HelpFeature {
    fn default() -> Self {
        Self::new()
    }
}

fn embed_from(data: &EmbedData) -> CreateEmbed {
    let mut embed = CreateEmbed::new().color(data.color);
    if let Some(title) = &data.title {
        embed = embed.title(title.clone());
    }
    if let Some(description) = &data.description {
        embed = embed.description(description.clone());
    }
    for (name, value, inline) in &data.fields {
        embed = embed.field(name.clone(), value.clone(), *inline);
    }
    if let Some(footer) = &data.footer {
        embed = embed.footer(serenity::CreateEmbedFooter::new(footer.clone()));
    }
    embed
}

/// "<:Name:123>" 形式のカスタム絵文字文字列を ReactionType へ。
fn custom_emoji(text: &str) -> ReactionType {
    let inner = text.trim_start_matches("<:").trim_end_matches('>');
    match inner.rsplit_once(':') {
        Some((name, id)) => match id.parse::<u64>() {
            Ok(id) => ReactionType::Custom {
                animated: false,
                id: serenity::EmojiId::new(id),
                name: Some(name.to_string()),
            },
            Err(_) => ReactionType::Unicode(text.to_string()),
        },
        None => ReactionType::Unicode(text.to_string()),
    }
}

fn category_select(catalog: &Catalog, current: Option<&str>) -> CreateSelectMenu {
    let options: Vec<CreateSelectMenuOption> = catalog
        .categories
        .iter()
        .filter(|category| !visible_commands(catalog, Some(&category.id)).is_empty())
        .take(SELECT_OPTIONS)
        .map(|category| {
            CreateSelectMenuOption::new(
                clip(Some(&category.label), crate::logic::help::help::OPTION_TEXT),
                category.id.clone(),
            )
            .default_selection(Some(category.id.as_str()) == current)
        })
        .collect();
    CreateSelectMenu::new(
        "panel:help:category",
        CreateSelectMenuKind::String { options },
    )
    .placeholder("カテゴリを選択してください")
}

fn function_select(catalog: &Catalog, category_id: &str) -> Option<CreateSelectMenu> {
    let options: Vec<CreateSelectMenuOption> = visible_commands(catalog, Some(category_id))
        .iter()
        .take(SELECT_OPTIONS)
        .map(|entry| {
            let key = command_key(&entry.kind, &entry.name);
            CreateSelectMenuOption::new(
                clip(Some(&key), crate::logic::help::help::OPTION_TEXT),
                clip(Some(&key), crate::logic::help::help::OPTION_TEXT),
            )
            .description(clip(
                Some(&entry.summary),
                crate::logic::help::help::OPTION_TEXT,
            ))
        })
        .collect();
    if options.is_empty() {
        return None;
    }
    Some(
        CreateSelectMenu::new(
            "panel:help:function",
            CreateSelectMenuKind::String { options },
        )
        .placeholder("機能（コマンド）を選択してください"),
    )
}

fn guide_select(catalog: &Catalog, category_id: &str) -> Option<CreateSelectMenu> {
    let mut options: Vec<CreateSelectMenuOption> = Vec::new();
    if let Some(category) = catalog.categories.iter().find(|c| c.id == category_id) {
        if category.guide.is_some() {
            options.push(CreateSelectMenuOption::new(
                "このカテゴリの説明",
                CATEGORY_GUIDE,
            ));
        }
    }
    for entry in visible_commands(catalog, Some(category_id)) {
        if entry.guide.is_some() {
            let key = command_key(&entry.kind, &entry.name);
            options.push(
                CreateSelectMenuOption::new(
                    clip(
                        Some(&format!("{key} のガイド")),
                        crate::logic::help::help::OPTION_TEXT,
                    ),
                    clip(Some(&key), crate::logic::help::help::OPTION_TEXT),
                )
                .description(clip(
                    Some(&entry.summary),
                    crate::logic::help::help::OPTION_TEXT,
                )),
            );
        }
    }
    if options.is_empty() {
        return None;
    }
    Some(
        CreateSelectMenu::new("panel:help:guide", CreateSelectMenuKind::String { options })
            .placeholder("ガイド（くわしい説明）を読む"),
    )
}

fn category_pages_for(catalog: &Catalog, category_id: &str) -> Vec<EmbedData> {
    let lines = panel_action_lines(category_id, &panel_specs());
    category_pages(catalog, category_id, &lines, BOOK)
}

/// 画面状態から (Embed, 部品) を組み立てる。
fn render(catalog: &Catalog, screen: &HelpScreen) -> (CreateEmbed, Vec<CreateActionRow>) {
    match screen {
        HelpScreen::Overview => {
            let embed = embed_from(&overview_embed(catalog, BOOK));
            let rows = vec![CreateActionRow::SelectMenu(category_select(catalog, None))];
            (embed, rows)
        }
        HelpScreen::Category { category_id, page } => {
            let pages = category_pages_for(catalog, category_id);
            let page = (*page).min(pages.len().saturating_sub(1));
            let embed = pages.get(page).map(embed_from).unwrap_or_else(|| {
                CreateEmbed::new()
                    .title("カテゴリが見つかりません")
                    .color(COLOR)
            });
            let mut rows = vec![CreateActionRow::SelectMenu(category_select(
                catalog,
                Some(category_id),
            ))];
            if let Some(select) = function_select(catalog, category_id) {
                rows.push(CreateActionRow::SelectMenu(select));
            }
            rows.push(CreateActionRow::Buttons(vec![
                CreateButton::new("panel:help:prev")
                    .label("前へ")
                    .emoji(custom_emoji(LEFT))
                    .style(ButtonStyle::Secondary)
                    .disabled(page == 0),
                CreateButton::new("panel:help:next")
                    .label("次へ")
                    .emoji(custom_emoji(RIGHT))
                    .style(ButtonStyle::Secondary)
                    .disabled(page + 1 >= pages.len()),
                CreateButton::new("panel:help:top")
                    .label("カテゴリ一覧")
                    .style(ButtonStyle::Primary),
            ]));
            if let Some(select) = guide_select(catalog, category_id) {
                rows.push(CreateActionRow::SelectMenu(select));
            }
            (embed, rows)
        }
        HelpScreen::Command { key } => {
            let entry = find_command(catalog, key, false);
            let embed = match entry {
                Some(entry) => embed_from(&command_embed(entry, Some(catalog), BOOK)),
                None => CreateEmbed::new()
                    .description("コマンドが見つかりませんでした。")
                    .color(COLOR),
            };
            let mut buttons = Vec::new();
            if let Some(entry) = entry {
                if entry.guide.is_some() {
                    buttons.push(
                        CreateButton::new("panel:help:read_guide")
                            .label("ガイドを読む")
                            .emoji(custom_emoji(BOOK))
                            .style(ButtonStyle::Success),
                    );
                }
            }
            buttons.push(
                CreateButton::new("panel:help:open_category")
                    .label("カテゴリの一覧を見る")
                    .style(ButtonStyle::Primary),
            );
            (embed, vec![CreateActionRow::Buttons(buttons)])
        }
        HelpScreen::Guide { embed, .. } => {
            let rows = vec![CreateActionRow::Buttons(vec![CreateButton::new(
                "panel:help:back",
            )
            .label("一覧に戻る")
            .emoji(custom_emoji(BACK))
            .style(ButtonStyle::Primary)])];
            (embed_from(embed), rows)
        }
    }
}

fn register_panel(data: &Data, message_id: u64, state: HelpPanelState) {
    data.help.panels.lock().unwrap().insert(message_id, state);
}

// ---------------------------------------------------------------------
// コマンド
// ---------------------------------------------------------------------

fn catalog_of(data: &Data) -> Option<Catalog> {
    data.help_catalog.get().cloned()
}

/// BOT fixer のコマンド制限（Python 版 HelpCog.help の guard）。
fn guard_denied(ctx: &Context<'_>, action_id: &str) -> Option<String> {
    let guild_id = ctx.guild_id()?;
    // 管理者判定はスラッシュ側の Member で行う（プレフィックス版は
    // Python 版 CatalogHelpCommand と同様にガード対象外）。
    let manager = match ctx {
        poise::Context::Application(app) => {
            crate::features::support::guard::is_manager(app.interaction.member.as_deref())
        }
        poise::Context::Prefix(_) => return None,
    };
    crate::features::support::guard::verdict_message(
        ctx.data(),
        guild_id.get() as i64,
        ctx.author().id.get() as i64,
        manager,
        action_id,
    )
}

async fn autocomplete_command(
    ctx: Context<'_>,
    partial: &str,
) -> Vec<serenity::AutocompleteChoice> {
    let Some(catalog) = catalog_of(ctx.data()) else {
        return Vec::new();
    };
    command_choices(&catalog, partial)
        .into_iter()
        .map(|(name, value)| serenity::AutocompleteChoice::new(name, value))
        .collect()
}

/// コマンドの一覧と使い方を表示します
///
/// （元: HelpCog.help）
#[poise::command(slash_command, rename = "help")]
pub async fn help(
    ctx: Context<'_>,
    #[description = "使い方を見たいコマンド（入力すると候補が出ます）"]
    #[autocomplete = "autocomplete_command"]
    command: Option<String>,
) -> Result<(), Error> {
    let data = ctx.data();
    if let Some(message) = guard_denied(&ctx, "help:overview") {
        ctx.send(CreateReply::default().content(message).ephemeral(true))
            .await?;
        return Ok(());
    }
    let Some(catalog) = catalog_of(data) else {
        ctx.send(
            CreateReply::default()
                .content("ヘルプの準備ができていません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let owner = ctx.author().id.get();
    if let Some(query) = command {
        let entry = find_command(&catalog, &query, false);
        match entry {
            None => {
                ctx.send(
                    CreateReply::default()
                        .content(command_not_found_message(&query))
                        .ephemeral(true),
                )
                .await?;
            }
            Some(entry) => {
                let key = command_key(&entry.kind, &entry.name);
                let screen = HelpScreen::Command { key };
                let (embed, rows) = render(&catalog, &screen);
                let message =
                    crate::features::panel_v2::send_panel_initial(ctx, embed, rows, false).await?;
                register_panel(
                    data,
                    message.id.get(),
                    HelpPanelState {
                        owner_id: owner,
                        screen,
                        last_activity: std::time::Instant::now(),
                        channel_id: message.channel_id.get(),
                    },
                );
                spawn_timeout_watch(
                    ctx.serenity_context(),
                    data,
                    message.channel_id.get(),
                    message.id.get(),
                );
            }
        }
        return Ok(());
    }
    let screen = HelpScreen::Overview;
    let (embed, rows) = render(&catalog, &screen);
    let message = crate::features::panel_v2::send_panel_initial(ctx, embed, rows, false).await?;
    register_panel(
        data,
        message.id.get(),
        HelpPanelState {
            owner_id: owner,
            screen,
            last_activity: std::time::Instant::now(),
            channel_id: message.channel_id.get(),
        },
    );
    spawn_timeout_watch(
        ctx.serenity_context(),
        data,
        message.channel_id.get(),
        message.id.get(),
    );
    Ok(())
}

/// !help: カタログに合わせたプレフィックス版（元: CatalogHelpCommand）。
/// 引数があればそのコマンドの説明、無ければ概要を返す。
#[poise::command(prefix_command, rename = "help")]
pub async fn help_prefix(ctx: Context<'_>, #[rest] command: Option<String>) -> Result<(), Error> {
    let data = ctx.data();
    let Some(catalog) = catalog_of(data) else {
        return Ok(());
    };
    if let Some(query) = command {
        let query = query.trim();
        if !query.is_empty() {
            match find_command(&catalog, query, false) {
                Some(entry) => {
                    let embed = embed_from(&command_embed(entry, Some(&catalog), BOOK));
                    ctx.send(CreateReply::default().embed(embed)).await?;
                }
                None => {
                    ctx.say(command_not_found_message(query)).await?;
                }
            }
            return Ok(());
        }
    }
    let mut embed_data = overview_embed(&catalog, BOOK);
    embed_data.description = Some(format!(
        "カテゴリごとの一覧と使い方は `/help` で見られます。\n個別の使い方は `!help コマンド名` で確認できます。\n{}",
        crate::logic::help::help::HIDDEN_FEATURE_LINE
    ));
    ctx.send(CreateReply::default().embed(embed_from(&embed_data)))
        .await?;
    Ok(())
}

pub fn commands() -> Vec<poise::Command<Data, Error>> {
    vec![help(), help_prefix()]
}

// ---------------------------------------------------------------------
// コンポーネント処理（main.rs の InteractionCreate から）
// ---------------------------------------------------------------------

/// Embed パネルをインタラクション応答として出し、メッセージを返す。
async fn respond_panel(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    embed: CreateEmbed,
    components: Vec<CreateActionRow>,
    ephemeral: bool,
) -> Option<serenity::Message> {
    crate::shared::cv2::respond_message(
        &http.http,
        interaction,
        &crate::shared::cv2::panel_data(&embed, &components),
        ephemeral,
    )
    .await
    .ok()?;
    interaction.get_response(http).await.ok()
}

fn select_value(interaction: &ComponentInteraction) -> Option<String> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.first().cloned(),
        _ => None,
    }
}

/// panel:help:* のコンポーネントを処理する。処理したら true。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> bool {
    if !interaction.data.custom_id.starts_with("panel:help:") {
        return false;
    }
    let Some(catalog) = catalog_of(data) else {
        return true;
    };
    let message_id = interaction.message.id.get();
    let existing = {
        let panels = data.help.panels.lock().unwrap();
        panels.get(&message_id).cloned()
    };
    let Some(mut state) = existing else {
        // panel_recovery 相当: 再起動で状態が消えたパネルは、
        // 押した本人へ新しい概要パネルを ephemeral で開き直す
        // （Python 版 panel_recovery の再表示フォールバック）。
        let screen = HelpScreen::Overview;
        let (embed, rows) = render(&catalog, &screen);
        if let Some(message) = respond_panel(ctx, interaction, embed, rows, true).await {
            let new_id = message.id.get();
            register_panel(
                data,
                new_id,
                HelpPanelState {
                    owner_id: interaction.user.id.get(),
                    screen,
                    last_activity: std::time::Instant::now(),
                    channel_id: message.channel_id.get(),
                },
            );
            spawn_timeout_watch(ctx, data, message.channel_id.get(), new_id);
        }
        return true;
    };
    // 公開パネル化: 操作は開いた本人のみ（Python 版 interaction_check）。
    if interaction.user.id.get() != state.owner_id {
        return true;
    }
    let custom_id = interaction.data.custom_id.as_str();
    match custom_id {
        "panel:help:category" => {
            if let Some(value) = select_value(interaction) {
                state.screen = HelpScreen::Category {
                    category_id: value,
                    page: 0,
                };
            }
        }
        "panel:help:function" => {
            if let Some(value) = select_value(interaction) {
                if find_command(&catalog, &value, false).is_some() {
                    state.screen = HelpScreen::Command { key: value };
                } else {
                    let _ = interaction
                        .create_response(
                            ctx,
                            CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new()
                                    .content("コマンドが見つかりませんでした。")
                                    .ephemeral(true),
                            ),
                        )
                        .await;
                    return true;
                }
            }
        }
        "panel:help:guide" => {
            if let Some(value) = select_value(interaction) {
                let (category_id, page) = match &state.screen {
                    HelpScreen::Category { category_id, page } => {
                        (Some(category_id.clone()), *page)
                    }
                    _ => (None, 0),
                };
                if value == CATEGORY_GUIDE {
                    if let Some(category) = catalog
                        .categories
                        .iter()
                        .find(|c| Some(&c.id) == category_id.as_ref())
                    {
                        let embed = guide_embed(
                            &format!("{}の説明", category.label),
                            category.guide.as_deref().unwrap_or(""),
                        );
                        state.screen = HelpScreen::Guide {
                            category_id,
                            page,
                            embed,
                        };
                    }
                } else if let Some(entry) = find_command(&catalog, &value, false) {
                    let embed = match &entry.guide {
                        Some(guide) => guide_embed(&format!("{value} のガイド"), guide),
                        None => EmbedData {
                            title: None,
                            description: Some("ガイドが見つかりませんでした。".to_string()),
                            color: COLOR,
                            fields: Vec::new(),
                            footer: None,
                        },
                    };
                    state.screen = HelpScreen::Guide {
                        category_id,
                        page,
                        embed,
                    };
                }
            }
        }
        "panel:help:prev" | "panel:help:next" => {
            if let HelpScreen::Category { category_id, page } = &state.screen {
                let pages = category_pages_for(&catalog, category_id);
                let delta: i64 = if custom_id.ends_with("prev") { -1 } else { 1 };
                let next = (*page as i64 + delta).clamp(0, pages.len().saturating_sub(1) as i64);
                state.screen = HelpScreen::Category {
                    category_id: category_id.clone(),
                    page: next as usize,
                };
            }
        }
        "panel:help:top" => {
            state.screen = HelpScreen::Overview;
        }
        "panel:help:back" => {
            if let HelpScreen::Guide {
                category_id, page, ..
            } = &state.screen
            {
                state.screen = match category_id {
                    Some(category_id) => HelpScreen::Category {
                        category_id: category_id.clone(),
                        page: *page,
                    },
                    None => HelpScreen::Overview,
                };
            }
        }
        "panel:help:read_guide" => {
            if let HelpScreen::Command { key } = &state.screen {
                if let Some(entry) = find_command(&catalog, key, false) {
                    if let Some(guide) = &entry.guide {
                        let embed = guide_embed(&format!("{key} のガイド"), guide);
                        state.screen = HelpScreen::Guide {
                            category_id: entry.category.clone(),
                            page: 0,
                            embed,
                        };
                    }
                }
            }
        }
        "panel:help:open_category" => {
            if let HelpScreen::Command { key } = &state.screen {
                if let Some(entry) = find_command(&catalog, key, false) {
                    if let Some(category_id) = &entry.category {
                        state.screen = HelpScreen::Category {
                            category_id: category_id.clone(),
                            page: 0,
                        };
                    }
                }
            }
        }
        _ => return true,
    }
    let (embed, rows) = render(&catalog, &state.screen);
    let _ = crate::shared::cv2::respond_update(
        &ctx.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&embed, &rows),
    )
    .await;
    state.last_activity = std::time::Instant::now();
    register_panel(data, message_id, state);
    true
}

/// 他パネル（welcome パネル等）から /help の概要パネルを ephemeral で
/// 開く（Python 版 server_setup の help ボタン相当）。
pub async fn open_panel_ephemeral(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> bool {
    let Some(catalog) = catalog_of(data) else {
        return false;
    };
    let screen = HelpScreen::Overview;
    let (embed, rows) = render(&catalog, &screen);
    match respond_panel(ctx, interaction, embed, rows, true).await {
        Some(message) => {
            let new_id = message.id.get();
            register_panel(
                data,
                new_id,
                HelpPanelState {
                    owner_id: interaction.user.id.get(),
                    screen,
                    last_activity: std::time::Instant::now(),
                    channel_id: message.channel_id.get(),
                },
            );
            spawn_timeout_watch(ctx, data, message.channel_id.get(), new_id);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_emoji_parses() {
        match custom_emoji(LEFT) {
            ReactionType::Custom { id, name, .. } => {
                assert_eq!(id.get(), 1561698207757500537);
                assert_eq!(name.as_deref(), Some("Left"));
            }
            _ => panic!("custom emoji expected"),
        }
    }

    #[test]
    fn catalog_from_empty_commands() {
        let catalog = build_catalog_from(&[]);
        // コマンドが無くてもカテゴリ定義は入り、other は生えない。
        assert!(catalog.commands.is_empty());
        assert!(!catalog.categories.is_empty());
    }
}
