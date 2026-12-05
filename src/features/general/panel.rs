//! /general パネル配線（原本: src/core/general/entry.py の
//! GeneralPanelView + dispatch_general）。
//!
//! ジャンルセレクト＋アクションセレクト（25件ページング）の統合パネル。
//! dispatch は原本の分岐順に倣い、各機能の既存パネル/実行関数へ接続する。
//! weather / garden / fujo_* / role_shop* / translation_settings /
//! server_ranking / shortcut_manage / meme 系 / fast_html / bg_cutout は
//! バッチ BF で接続済み。未配線の値は
//! 「この機能は現在利用できません。」を返す。ギャンブル系も入口が
//! poise Context 前提のパネルとは別形態のため据え置き（/game で利用可能）。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateModal,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, InputTextStyle, Message,
};

use super::econ::{disable_components, now_secs, wait_owner_action};
use super::{
    ai, ai_ui, bg_cutout, circulation, exp, fast_html, garden, items, market, meme, miq,
    money_panel, omikuji, optout, pay, role_shop, seizon, server_ranking, shortcuts, translation,
    weather, workshop,
};
use crate::features::game::lobby::respond_ephemeral;
use crate::features::game::party::{modal_field, prompt_modal};
use crate::features::game::{clan, gacha, hub, prison_block, rta, zeta};
use crate::features::{Context, Data, Error};
use crate::logic::general::common::{genre_label, is_money_prison_blocked, money_panel_category};
use crate::logic::general::items::PRISON_MINER_ITEM;
use crate::logic::general::panel::{
    general_action_pages, general_panel_genres, genre_option_description, GeneralPanelState,
};
use crate::logic::general::story54::{char_count, count_feedback, normalize_text};

const PANEL_TIMEOUT: Duration = Duration::from_secs(600);
const UNAVAILABLE: &str = "この機能は現在利用できません。";

/// 旧 RTA ボード ID 互換プリセット（Python 版 RTA_BOARD_PRESETS）。
fn rta_preset(value: &str) -> Option<(bool, rta::BoardScope)> {
    match value {
        "bump_leaderboard" | "up_leaderboard" => Some((false, rta::BoardScope::Local)),
        "bump_global_leaderboard" | "up_global_leaderboard" => {
            Some((false, rta::BoardScope::Global))
        }
        "bump_slowest" | "up_slowest" => Some((true, rta::BoardScope::Local)),
        "bump_global_slowest" | "up_global_slowest" => Some((true, rta::BoardScope::Global)),
        _ => None,
    }
}

fn panel_embed(state: &GeneralPanelState) -> CreateEmbed {
    let description = match &state.genre {
        Some(genre) => {
            let (label, _) = genre_label(genre).unwrap_or(("", ""));
            format!("ジャンル: **{label}**\n機能を選んでください。")
        }
        None => "ジャンルを選んでください。".to_string(),
    };
    CreateEmbed::new()
        .title("一般機能")
        .description(description)
        .color(0xFFFFFF)
}

fn panel_components(state: &GeneralPanelState) -> Vec<CreateActionRow> {
    let genre_options: Vec<CreateSelectMenuOption> = general_panel_genres(false)
        .iter()
        .map(|genre| {
            let (label, _) = genre_label(genre).unwrap_or(("", ""));
            CreateSelectMenuOption::new(label, *genre)
                .description(genre_option_description(genre, false))
                .default_selection(state.genre.as_deref() == Some(*genre))
        })
        .collect();
    let mut rows = vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "general:genre",
            CreateSelectMenuKind::String {
                options: genre_options,
            },
        )
        .placeholder("ジャンルを選択してください"),
    )];
    let pages = match &state.genre {
        Some(genre) => general_action_pages(genre, false),
        None => vec![Vec::new()],
    };
    let page = state.clamped_page();
    let actions = pages.get(page).cloned().unwrap_or_default();
    let action_options: Vec<CreateSelectMenuOption> = if actions.is_empty() {
        vec![CreateSelectMenuOption::new(
            "ジャンルを選んでください",
            "none",
        )]
    } else {
        actions
            .iter()
            .map(|(label, value)| CreateSelectMenuOption::new(*label, *value))
            .collect()
    };
    rows.push(CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "general:action",
            CreateSelectMenuKind::String {
                options: action_options,
            },
        )
        .placeholder("機能を選択してください")
        .disabled(actions.is_empty()),
    ));
    rows.push(CreateActionRow::Buttons(vec![
        CreateButton::new("general:prev")
            .label("前へ")
            .style(ButtonStyle::Secondary)
            .disabled(page == 0),
        CreateButton::new("general:next")
            .label("次へ")
            .style(ButtonStyle::Secondary)
            .disabled(page + 1 >= pages.len()),
    ]));
    rows
}

/// 一般機能パネル。
#[poise::command(slash_command)]
pub async fn general(
    ctx: Context<'_>,
    #[description = "ジャンル（任意）"] genre: Option<String>,
) -> Result<(), Error> {
    let data = ctx.data();
    let http = ctx.serenity_context();
    let shard = http.shard.clone();
    let owner = ctx.author().id.get();
    let mut state = GeneralPanelState::new(genre.as_deref(), None, None, false);
    let message = ctx
        .send(
            CreateReply::default()
                .embed(panel_embed(&state))
                .components(panel_components(&state))
                .ephemeral(true),
        )
        .await?
        .into_message()
        .await?;
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "general:genre" => {
                if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &interaction.data.kind
                {
                    if let Some(value) = values.first() {
                        state.genre = Some(value.clone());
                        state.action_page = 0;
                    }
                }
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(panel_embed(&state))
                                .components(panel_components(&state)),
                        ),
                    )
                    .await?;
            }
            "general:prev" | "general:next" => {
                if interaction.data.custom_id == "general:prev" {
                    state.action_page = state.action_page.saturating_sub(1);
                } else {
                    state.action_page += 1;
                }
                state.action_page = state.clamped_page();
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(panel_embed(&state))
                                .components(panel_components(&state)),
                        ),
                    )
                    .await?;
            }
            "general:action" => {
                let value = match &interaction.data.kind {
                    serenity::ComponentInteractionDataKind::StringSelect { values } => {
                        values.first().cloned()
                    }
                    _ => None,
                };
                if let Some(value) = value {
                    if value != "none" {
                        dispatch(&ctx, data, &interaction, &value).await?;
                    }
                }
            }
            _ => {}
        }
    }
}

/// Embed パネルをインタラクション応答として出し、メッセージを返す。
async fn respond_panel(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    embed: CreateEmbed,
    components: Vec<CreateActionRow>,
    ephemeral: bool,
) -> Option<Message> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .components(components)
                    .ephemeral(ephemeral),
            ),
        )
        .await
        .ok()?;
    interaction.get_response(http).await.ok()
}

/// パネル開設前の Defer（Python 版の ACK 先行に相当）。
async fn defer(http: &serenity::Context, interaction: &ComponentInteraction) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    Ok(())
}

/// dispatch_general（Python 版 entry.py の分岐順）。
async fn dispatch(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    value: &str,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let owner = interaction.user.id.get();
    let channel_id = interaction.channel_id;
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);

    // ---- ZetaModoki ----
    match value {
        "zetamodoki" => return zeta::open_start(ctx, data, interaction, owner).await,
        "zeta_register" => return zeta::open_register(ctx, data, interaction, owner).await,
        "zeta_manage" => return zeta::open_manage(ctx, data, interaction, owner).await,
        "zeta_reset" => return zeta::do_reset(http, data, interaction).await,
        _ => {}
    }
    // ---- おみくじ ----
    if value == "omikuji" {
        let fortune = omikuji::draw_for(guild_id, owner, &omikuji::jst_today());
        omikuji::check_and_mark(data, guild_id, owner);
        let name = interaction
            .member
            .as_ref()
            .and_then(|member| member.nick.clone())
            .unwrap_or_else(|| interaction.user.name.clone());
        interaction
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(omikuji::fortune_embed(&fortune, &name))
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    // ---- MIQ ----
    if value == "miq_settings" {
        let (embed, rows) = miq::settings_panel_for(data, owner);
        if let Some(message) = respond_panel(http, interaction, embed, rows, true).await {
            miq::register_panel(data, message.id.get(), owner, miq::PanelKind::Settings);
        }
        return Ok(());
    }
    if value == "miq_refuse" {
        let (embed, rows) = miq::refuse_panel_for(data, owner);
        if let Some(message) = respond_panel(http, interaction, embed, rows, false).await {
            miq::register_panel(data, message.id.get(), owner, miq::PanelKind::Refuse);
        }
        return Ok(());
    }
    if value == "miq_create" {
        return miq::open_create_modal(http, data, interaction).await;
    }
    // ---- 54字の物語（モーダル） ----
    if value == "story54" {
        let modal = CreateModal::new("general:story54", "54字の物語").components(vec![
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Paragraph, "文章（54字ぴったり）", "text")
                    .max_length(200)
                    .required(true),
            ),
        ]);
        let shard = http.shard.clone();
        if let Some(submit) = prompt_modal(
            http,
            &shard,
            interaction,
            modal,
            "general:story54",
            owner,
            300,
        )
        .await
        {
            let text = modal_field(&submit, "text");
            let normalized = normalize_text(&text);
            if let Some(feedback) = count_feedback(char_count(&text)) {
                let _ =
                    crate::features::game::party::respond_modal_ephemeral(http, &submit, &feedback)
                        .await;
            } else {
                let _ = submit
                    .create_response(
                        http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new().content(format!(
                                "```\n{}\n```",
                                super::story54::render_grid(&normalized)
                            )),
                        ),
                    )
                    .await;
            }
        }
        return Ok(());
    }
    // ---- AI チャット（モーダルでプロンプト入力） ----
    if value == "ai_chat" {
        let modal = CreateModal::new("general:ai_chat", "AIチャット").components(vec![
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Paragraph, "プロンプト", "prompt")
                    .max_length(2000)
                    .required(true),
            ),
        ]);
        let shard = http.shard.clone();
        if let Some(submit) = prompt_modal(
            http,
            &shard,
            interaction,
            modal,
            "general:ai_chat",
            owner,
            300,
        )
        .await
        {
            let prompt = modal_field(&submit, "prompt");
            let _ = submit
                .create_response(
                    http,
                    CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                )
                .await;
            match ai::panel_chat(&data.ai, owner, &prompt).await {
                Ok((embed, attachment)) => {
                    let mut followup =
                        serenity::CreateInteractionResponseFollowup::new().embed(embed);
                    if let Some(attachment) = attachment {
                        followup = followup.add_file(attachment);
                    }
                    let _ = submit.create_followup(http, followup).await;
                }
                Err(message) => {
                    let _ = submit
                        .create_followup(
                            http,
                            serenity::CreateInteractionResponseFollowup::new()
                                .content(message)
                                .ephemeral(true),
                        )
                        .await;
                }
            }
        }
        return Ok(());
    }
    // ---- EXP ----
    if value == "exp_status" {
        let user_exp = data.exp.lock().unwrap().get(guild_id, owner);
        interaction
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(exp::status_embed(&user_exp))
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    if value == "exp_ranking" {
        let rows = {
            let store = data.exp.lock().unwrap();
            exp::build_rows(&store, "general", Some(guild_id))
        };
        let body = if rows.is_empty() {
            "まだ記録がありません。".to_string()
        } else {
            rows.iter()
                .take(15)
                .map(|row| {
                    format!(
                        "{}. <@{}> — Lv{}（{} EXP）",
                        row.rank, row.user_id, row.level, row.value
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        interaction
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("EXPランキング")
                                .description(body)
                                .color(0xFFFFFF),
                        )
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    // ---- 日報トグルとランキング（バッチ BI、元: entry.py） ----
    if value == "daily_report" {
        let enabled = crate::features::support::runtime::toggle_daily_report(data, owner);
        respond_ephemeral(http, interaction, daily_report_message(enabled)).await?;
        return Ok(());
    }
    if value == "coin_leaderboard" {
        let embed = coin_leaderboard_embed(http, data).await;
        interaction
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(embed)
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    if value == "asset_leaderboard" {
        let embed = asset_leaderboard_embed(http, data).await;
        interaction
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(embed)
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    if value == "rankings" {
        return open_rankings(ctx, data, interaction, owner).await;
    }
    // ---- 逮捕中ブロック（マネー系実行アクション） ----
    if is_money_prison_blocked(value) {
        if let Some(block) = prison_block(data, owner) {
            let mining_exception = value == "mining" && {
                let mut items_store = data.items.lock().unwrap();
                items_store.count(&owner.to_string(), PRISON_MINER_ITEM, now_secs()) > 0
            };
            if !mining_exception {
                respond_ephemeral(http, interaction, &block).await?;
                return Ok(());
            }
        }
    }
    // ---- マネーパネル（カテゴリ指定） ----
    if let Some(category) = money_panel_category(value) {
        return money_panel::open_panel(ctx, data, interaction, category).await;
    }
    // ---- 直接実行系 ----
    match value {
        "starter_claim" => {
            respond_ephemeral(http, interaction, &money_panel::claim_starter(data, owner)).await?;
            return Ok(());
        }
        "daily_bonus_claim" => {
            respond_ephemeral(
                http,
                interaction,
                &money_panel::claim_daily_bonus(data, owner),
            )
            .await?;
            return Ok(());
        }
        "jailbreak" => {
            respond_ephemeral(http, interaction, &hub::jailbreak_message(data, owner)).await?;
            return Ok(());
        }
        "box_open" => {
            respond_ephemeral(http, interaction, &items::execute_open_boxes(data, owner)).await?;
            return Ok(());
        }
        "workshop_claim" => {
            respond_ephemeral(http, interaction, &workshop::execute_claim(data, owner)).await?;
            return Ok(());
        }
        "status" => {
            let status = money_panel::collect_status(data, owner);
            interaction
                .create_response(
                    http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .embed(money_panel::status_embed(&status))
                            .ephemeral(true),
                    ),
                )
                .await?;
            return Ok(());
        }
        "pay" => return pay::open_pay_modal(ctx, data, interaction).await,
        _ => {}
    }
    // ---- パネルを開く系（Defer → チャンネルへ新規メッセージ） ----
    match value {
        "gacha" => {
            defer(http, interaction).await?;
            if let Ok(sub) = channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(gacha::summary_embed(data, owner))
                        .components(gacha::gacha_components()),
                )
                .await
            {
                gacha::drive_gacha_panel(ctx, data, sub, owner).await?;
            }
        }
        "gacha_party" => {
            gacha::drive_party_panel(ctx, data, interaction, owner).await?;
        }
        "clan" | "clan_manage" => {
            defer(http, interaction).await?;
            if let Ok(sub) = channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(clan::clan_embed(data, owner))
                        .components(clan::clan_components(data, owner)),
                )
                .await
            {
                clan::drive_clan_panel(ctx, data, sub, owner).await?;
            }
        }
        "items" => {
            defer(http, interaction).await?;
            if let Ok(sub) = channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(items::items_embed(&data.items, owner, now_secs()))
                        .components(items::items_components()),
                )
                .await
            {
                items::drive_items_panel(ctx, data, sub, owner).await?;
            }
        }
        "item_buy" => {
            items::run_pick_flow(ctx, data, interaction, "buy").await?;
        }
        "item_use" => {
            items::run_pick_flow(ctx, data, interaction, "use").await?;
        }
        "item_sell" => {
            items::run_sell_modal(ctx, data, interaction).await?;
        }
        "workshop" => {
            defer(http, interaction).await?;
            if let Ok(sub) = channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(workshop::workshop_embed(data, owner, now_secs()))
                        .components(workshop::workshop_components()),
                )
                .await
            {
                workshop::drive_workshop_panel(ctx, data, sub, owner).await?;
            }
        }
        "machine_buy" => {
            defer(http, interaction).await?;
            workshop::drive_buy_machine(ctx, data, owner).await?;
        }
        "craft" | "craft_commission" => {
            defer(http, interaction).await?;
            let commission = value == "craft_commission";
            let owned = workshop::craftable_inventory(data, owner, now_secs());
            if let Ok(sub) = channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(workshop::craft_embed(data, owner, now_secs(), commission))
                        .components(workshop::craft_components(&owned)),
                )
                .await
            {
                workshop::drive_craft_panel(ctx, data, sub, owner, commission).await?;
            }
        }
        "mining" => {
            defer(http, interaction).await?;
            if let Ok(sub) = channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(super::mining::mining_embed(data, owner, None))
                        .components(super::mining::mining_components()),
                )
                .await
            {
                super::mining::drive_mining_panel(ctx, data, sub, owner).await?;
            }
        }
        "lottery" => {
            super::lottery::settle_lottery(data);
            defer(http, interaction).await?;
            if let Ok(sub) = channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(super::lottery::lottery_embed(data, owner))
                        .components(super::lottery::lottery_components()),
                )
                .await
            {
                super::lottery::drive_lottery_panel(ctx, data, sub, owner).await?;
            }
        }
        "lottery_buy" => {
            super::lottery::open_buy_panel(ctx, data, interaction, owner).await?;
        }
        "steal" => {
            defer(http, interaction).await?;
            if let Ok(sub) = channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(circulation::steal_embed(data, owner))
                        .components(circulation::steal_components()),
                )
                .await
            {
                circulation::drive_steal_panel(ctx, data, sub, owner, ctx.guild_id()).await?;
            }
        }
        "market" => {
            defer(http, interaction).await?;
            let embed = {
                let mut market = data.market.lock().unwrap();
                market::market_embed(&mut market, &data.wallet, owner)
            };
            if let Ok(sub) = channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(embed)
                        .components(market::market_components()),
                )
                .await
            {
                market::drive_market_panel(ctx, data, sub, owner).await?;
            }
        }
        "token_buy" => {
            market::run_trade_modal(ctx, data, interaction, true).await?;
        }
        "token_sell" => {
            market::run_trade_modal(ctx, data, interaction, false).await?;
        }
        "rta_board" => {
            rta::open_board(
                http,
                data,
                interaction,
                rta::BoardKind::Rta,
                false,
                rta::BoardScope::Local,
            )
            .await;
        }
        "sokunuke_board" => {
            rta::open_board(
                http,
                data,
                interaction,
                rta::BoardKind::Sokunuke,
                false,
                rta::BoardScope::Local,
            )
            .await;
        }
        "nurupo_board" => {
            rta::open_board(
                http,
                data,
                interaction,
                rta::BoardKind::Nurupo,
                false,
                rta::BoardScope::Local,
            )
            .await;
        }
        // ---- バッチ BF で接続した各機能（入口側で応答する） ----
        "weather" => {
            weather::open_panel(ctx, data, interaction, owner).await?;
        }
        "garden" => {
            garden::open_panel(ctx, data, interaction, owner).await?;
        }
        "role_shop" => {
            role_shop::open_panel(ctx, data, interaction, owner).await?;
        }
        "role_shop_manage" => {
            role_shop::open_manage_panel(ctx, data, interaction, owner).await?;
        }
        "fast_html" => {
            fast_html::open_panel(ctx, data, interaction, owner).await?;
        }
        "bg_cutout" => {
            bg_cutout::open_panel(ctx, data, interaction, owner).await?;
        }
        "meme_create" => {
            meme::open_panel(ctx, data, interaction, owner).await?;
        }
        "meme_help" => {
            meme::open_help_panel(ctx, data, interaction, owner).await?;
        }
        "translation_settings" => {
            translation::open_panel(ctx, data, interaction, owner).await?;
        }
        // ---- バッチ BI で接続（AI 既定・思考強度・オプトアウト） ----
        "ai_default" => {
            ai_ui::open_ai_default(ctx, data, interaction, owner).await?;
        }
        "reasoning_default" => {
            ai_ui::open_reasoning(ctx, data, interaction, owner).await?;
        }
        "optout_settings" => {
            optout::open_panel(ctx, data, interaction, owner).await?;
        }
        "server_ranking" => {
            server_ranking::open_panel(ctx, data, interaction, owner).await?;
        }
        "shortcut_manage" => {
            shortcuts::open_panel(ctx, data, interaction, owner).await?;
        }
        v if v.starts_with("fujo_") => {
            seizon::open_panel_for(ctx, data, interaction, owner, v).await?;
        }
        _ => {
            if let Some((slowest, scope)) = rta_preset(value) {
                rta::open_board(http, data, interaction, rta::BoardKind::Rta, slowest, scope).await;
            } else {
                respond_ephemeral(http, interaction, UNAVAILABLE).await?;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------
// 日報・ランキング（バッチ BI、元: entry.py の daily_report /
// coin_leaderboard / asset_leaderboard / rankings 分岐）
// ---------------------------------------------------------------------

/// 日報トグルの結果文（money パネル側のボタンと共用）。
pub fn daily_report_message(enabled: bool) -> &'static str {
    if enabled {
        "📬 日報DMを **ON** にしました。毎晩、その日の経済サマリをDMで送ります。止めるときはもう一度押してください。"
    } else {
        "📬 日報DMを **OFF** にしました。"
    }
}

/// ランキング表示名の解決（キャッシュ → API → 末尾4桁表記）。
async fn ranking_display_name(http: &serenity::Context, user_id: u64) -> String {
    let id = serenity::UserId::new(user_id);
    if let Some(user) = http.cache.user(id) {
        return user.name.clone();
    }
    if let Ok(user) = id.to_user(http).await {
        return user.name;
    }
    crate::logic::general::user_names::fallback_name(&user_id.to_string())
}

/// コイン保有ランキング（元: _coin_leaderboard）。
/// Python 版は PNG 画像を返すが、Rust 版はテキスト Embed で代替する
/// （他ランキングと同じ扱い）。
pub async fn coin_leaderboard_embed(http: &serenity::Context, data: &Data) -> CreateEmbed {
    let mut entries = data.wallet.all_balances();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    entries.truncate(10);
    let mut lines = Vec::new();
    for (index, (user_id, balance)) in entries.iter().enumerate() {
        let name = ranking_display_name(http, *user_id).await;
        lines.push(format!(
            "{}. {} — {} コイン",
            index + 1,
            name,
            crate::logic::general::wallet::fmt_thousands(*balance)
        ));
    }
    let body = if lines.is_empty() {
        "まだランキングに載っている人がいません。".to_string()
    } else {
        lines.join("\n")
    };
    CreateEmbed::new()
        .title("コイン保有ランキング（TOP 10）")
        .description(body)
        .color(0xf1c40f)
}

/// 総合資産ランキング（元: _asset_leaderboard、テキスト版で代替）。
pub async fn asset_leaderboard_embed(http: &serenity::Context, data: &Data) -> CreateEmbed {
    let balances: std::collections::BTreeMap<String, i64> = data
        .wallet
        .all_balances()
        .into_iter()
        .map(|(id, balance)| (id.to_string(), balance))
        .collect();
    let (tokens, rate) = {
        let market = data.market.lock().unwrap();
        (market.state.balances.clone(), market.rate())
    };
    let rows = crate::logic::general::wallet::compute_asset_ranking(&balances, &tokens, rate, 10);
    let mut lines = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let user_id: u64 = row.user_id.parse().unwrap_or(0);
        let name = ranking_display_name(http, user_id).await;
        lines.push(format!(
            "{}. {} — {} コイン相当\n　（残高 {} / トークン評価 {}）",
            index + 1,
            name,
            crate::logic::general::wallet::fmt_thousands(row.total),
            crate::logic::general::wallet::fmt_thousands(row.balance),
            crate::logic::general::wallet::fmt_thousands(row.token_value),
        ));
    }
    let body = if lines.is_empty() {
        "まだランキングに載っている人がいません。".to_string()
    } else {
        lines.join("\n")
    };
    CreateEmbed::new()
        .title("総合資産ランキング（TOP 10）")
        .description(body)
        .color(0x9b59b6)
}

/// ランキング統合画面（元: RankingsView）。
/// Python 版の生存確認ボタン値 "fujo_status_ranking" は fujo 側に無い
/// アクション名だったため、実在する "fujo_ranking" を使う。
async fn open_rankings(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let buttons: [(&str, &str, ButtonStyle); 8] = [
        (
            "コイン保有ランキング",
            "coin_leaderboard",
            ButtonStyle::Primary,
        ),
        (
            "総合資産ランキング",
            "asset_leaderboard",
            ButtonStyle::Primary,
        ),
        (
            "boardNotify RTAランキング",
            "rta_board",
            ButtonStyle::Secondary,
        ),
        (
            "即抜けRTAランキング",
            "sokunuke_board",
            ButtonStyle::Secondary,
        ),
        (
            "ぬるぽRTAランキング",
            "nurupo_board",
            ButtonStyle::Secondary,
        ),
        ("生存確認ランキング", "fujo_ranking", ButtonStyle::Secondary),
        ("EXPランキング", "exp_ranking", ButtonStyle::Secondary),
        (
            "サーバー対抗ランキング",
            "server_ranking",
            ButtonStyle::Secondary,
        ),
    ];
    let rows: Vec<CreateActionRow> = buttons
        .chunks(4)
        .map(|chunk| {
            CreateActionRow::Buttons(
                chunk
                    .iter()
                    .map(|(label, value, style)| {
                        CreateButton::new(format!("general:rankings:{value}"))
                            .label(*label)
                            .style(*style)
                    })
                    .collect(),
            )
        })
        .collect();
    let Some(message) = respond_panel(
        http,
        interaction,
        CreateEmbed::new()
            .title("ランキング")
            .description("見たいランキングを選んでください。")
            .color(0xFFFFFF),
        rows,
        true,
    )
    .await
    else {
        return Ok(());
    };
    let shard = http.shard.clone();
    loop {
        let Some(action) =
            wait_owner_action(http, &shard, &message, owner, Duration::from_secs(300)).await
        else {
            break;
        };
        let Some(value) = action.data.custom_id.strip_prefix("general:rankings:") else {
            continue;
        };
        let value = value.to_string();
        Box::pin(dispatch(ctx, data, &action, &value)).await?;
    }
    Ok(())
}
