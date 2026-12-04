//! よつば合わせの Discord 配線。
//! 元: core/game/yotsuba/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、自前ロビー
//! （60秒・3〜6人）で集まった参加者で始める協力ゲーム。ここでは
//! `/yotsuba` スラッシュコマンドから共通ロビーで同じ進行を行う。
//! ヒントフェーズ（180秒、全員がモーダルで4ペア分のヒントを提出、
//! 未提出は「なし」で補完）→配置フェーズ（各盤120秒、出題者以外が
//! 候補カードと向きを選ぶ。最初に置いた人の回答が採用）。
//! 終了時に参加者全員分を game_records へ記録する。
//!
//! TODO(未移植への依存):
//! - ヒント盤は Python 版が PIL 画像（render_yotsuba）で描くのに対し、
//!   ここではヒントと配置をテキストで表示する（情報の範囲は同一）。
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。

use std::collections::HashMap;
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    InputTextStyle,
};

use crate::features::{Context, Error};
use crate::logic::game::yotsuba::{
    placed_words, YotsubaGame, EDGES, PAIRS, PAIR_NAMES, ROTATION_LABELS, WORDS,
};

use super::lobby::{respond_ephemeral, start_ephemeral};
use super::party::{modal_field, prompt_modal, recruit, respond_modal_ephemeral, run_guarded};

pub const GAME_ID: &str = "yotsuba";
const RECRUIT_SECONDS: u64 = 60;
const HINT_SECONDS: u64 = 180;
const SOLVE_SECONDS: u64 = 120;
const MIN_PLAYERS: usize = 3;
const MAX_PLAYERS: usize = 6;
const MODAL_WAIT_SECONDS: u64 = 120;

/// プレイヤー番号ラベル（Python 版 player_label）。
pub fn player_label(game: &YotsubaGame, user_id: u64) -> String {
    let index = game.players.iter().position(|p| *p == user_id).unwrap_or(0);
    format!("プレイヤー{}", index + 1)
}

/// 自分のカード表示（元: on_mine の lines）。
pub fn my_card_text(game: &YotsubaGame, user_id: u64) -> String {
    let words = &game.boards[&user_id];
    let mut lines: Vec<String> = (0..4)
        .map(|i| format!("{}: **{}**", EDGES[i], words[i]))
        .collect();
    lines.push(String::new());
    for (i, (a, b)) in PAIRS.iter().enumerate() {
        lines.push(format!(
            "{}ペア: 「{}」と「{}」",
            PAIR_NAMES[i], words[*a], words[*b]
        ));
    }
    lines.join("\n")
}

/// ヒント盤のテキスト（Python 版 _send_board の画像の代替）。
pub fn board_text(game: &YotsubaGame, owner: u64, placed: bool) -> String {
    let mut lines = vec![format!(
        "{} <@{owner}> のヒント盤です。",
        player_label(game, owner)
    )];
    if let Some(hints) = game.hints.get(&owner) {
        for (i, hint) in hints.iter().enumerate() {
            let (a, b) = PAIRS[i];
            lines.push(format!(
                "{}ペア（{}×{}）のヒント: 「{hint}」",
                PAIR_NAMES[i], EDGES[a], EDGES[b]
            ));
        }
    }
    if placed {
        if let Some(&(card_index, rotation)) = game.placements.get(&owner) {
            let words = placed_words(&game.pool[card_index].1, rotation);
            lines.push(format!(
                "配置: 上=「{}」 右=「{}」 下=「{}」 左=「{}」",
                words[0], words[1], words[2], words[3]
            ));
        }
    } else {
        lines.push(format!(
            "出題者以外の人は「カードを置く」から候補カードと向きを選んでください（{SOLVE_SECONDS}秒）。最初に置いた人の回答が採用されます。"
        ));
    }
    lines.join("\n")
}

/// よつば合わせを始めます（元: Yotsuba.start_recruit）
#[poise::command(slash_command, rename = "yotsuba")]
pub async fn yotsuba(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let Some(members) = recruit(
        ctx,
        "🍀 よつば合わせ 参加者募集",
        "4つの単語カードにヒントを出し合い、みんなで配置を当てる協力ゲームです（3〜6名）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let n = ids.len();
    let mut rng = rand::rngs::StdRng::from_entropy();
    let sampled: Vec<String> = WORDS
        .choose_multiple(&mut rng, 4 * (n + 1))
        .map(|s| s.to_string())
        .collect();
    let mut boards: HashMap<u64, [String; 4]> = HashMap::new();
    for (i, uid) in ids.iter().enumerate() {
        boards.insert(
            *uid,
            [
                sampled[4 * i].clone(),
                sampled[4 * i + 1].clone(),
                sampled[4 * i + 2].clone(),
                sampled[4 * i + 3].clone(),
            ],
        );
    }
    let dummy: [String; 4] = [
        sampled[4 * n].clone(),
        sampled[4 * n + 1].clone(),
        sampled[4 * n + 2].clone(),
        sampled[4 * n + 3].clone(),
    ];
    let Ok(mut game) = YotsubaGame::new(&ids, &boards, dummy, &mut rng) else {
        return Ok(());
    };

    hint_phase(ctx, &mut game).await?;
    solve_phase(ctx, &mut game).await?;

    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("🏆 よつば合わせ 結果")
                    .description(format!(
                        "チームスコア: **{} / {} 点**\n参加者: {}",
                        game.total_score(),
                        game.max_score(),
                        ids.iter()
                            .map(|p| format!("<@{p}>"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    )),
            ),
        )
        .await?;
    {
        let total = game.total_score() as i64;
        let mut records = ctx.data().game_records.lock().unwrap();
        for uid in &game.players {
            records.record_yotsuba(*uid as i64, total);
        }
    }
    Ok(())
}

/// ヒントフェーズ（元: _hint_phase）。
async fn hint_phase(ctx: Context<'_>, game: &mut YotsubaGame) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new().title("🍀 ヒントを書こう").description(format!(
                        "「自分のカード」で自分の単語配置を確認し、「ヒントを書く」から4ペア分のヒントを入力してください（{HINT_SECONDS}秒）。\nヒントは隣り合う2語に共通する言葉を1語で書きます。"
                    )),
                )
                .components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new("yotsuba:mine")
                        .label("自分のカード")
                        .style(ButtonStyle::Secondary),
                    CreateButton::new("yotsuba:hint")
                        .label("ヒントを書く")
                        .style(ButtonStyle::Primary),
                ])]),
        )
        .await?;
    {
        let mut stream = Box::pin(
            panel
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(HINT_SECONDS))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "yotsuba:mine" => {
                    if !game.boards.contains_key(&uid) {
                        respond_ephemeral(http, &interaction, "参加者だけが見られます。").await?;
                        continue;
                    }
                    interaction
                        .create_response(
                            http,
                            serenity::CreateInteractionResponse::Message(
                                serenity::CreateInteractionResponseMessage::new()
                                    .embed(
                                        CreateEmbed::new()
                                            .title("あなたのカード")
                                            .description(my_card_text(game, uid)),
                                    )
                                    .ephemeral(true),
                            ),
                        )
                        .await?;
                }
                "yotsuba:hint" => {
                    if !game.boards.contains_key(&uid) {
                        respond_ephemeral(http, &interaction, "参加者だけが書けます。").await?;
                        continue;
                    }
                    if game.hints.contains_key(&uid) {
                        respond_ephemeral(http, &interaction, "すでに提出済みです。").await?;
                        continue;
                    }
                    let words = game.boards[&uid].clone();
                    let mut rows = Vec::new();
                    for (i, (a, b)) in PAIRS.iter().enumerate() {
                        let label: String = format!(
                            "{}ペア: 「{}」と「{}」",
                            PAIR_NAMES[i], words[*a], words[*b]
                        )
                        .chars()
                        .take(45)
                        .collect();
                        rows.push(CreateActionRow::InputText(
                            CreateInputText::new(InputTextStyle::Short, label, format!("hint{i}"))
                                .max_length(20)
                                .placeholder("共通する言葉を1語"),
                        ));
                    }
                    let modal = CreateModal::new("yotsuba:modal", "ヒントを書く（各ペア1語）")
                        .components(rows);
                    let Some(submit) = prompt_modal(
                        http,
                        &shard,
                        &interaction,
                        modal,
                        "yotsuba:modal",
                        uid,
                        MODAL_WAIT_SECONDS,
                    )
                    .await
                    else {
                        continue;
                    };
                    let hints: Vec<String> = (0..4)
                        .map(|i| modal_field(&submit, &format!("hint{i}")))
                        .collect();
                    if game.submit_hints(uid, &hints) {
                        respond_modal_ephemeral(http, &submit, "ヒントを受け付けました。").await?;
                    } else {
                        respond_modal_ephemeral(
                            http,
                            &submit,
                            "受け付けできませんでした（空白を含む・提出済みなど）。",
                        )
                        .await?;
                    }
                    if game.all_hints_in() {
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    for uid in game.players.clone() {
        game.hints.entry(uid).or_insert_with(|| {
            vec![
                "なし".to_string(),
                "なし".to_string(),
                "なし".to_string(),
                "なし".to_string(),
            ]
        });
    }
    Ok(())
}

/// 配置フェーズ（元: _solve_phase）。
async fn solve_phase(ctx: Context<'_>, game: &mut YotsubaGame) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    while !game.finished() {
        let Some(owner) = game.current_board_owner() else {
            break;
        };
        let index_before = game.solve_index;
        let panel = channel_id
            .send_message(
                http,
                CreateMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title("🍀 よつば合わせ")
                            .description(board_text(game, owner, false)),
                    )
                    .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                        "yotsuba:place",
                    )
                    .label("カードを置く")
                    .style(ButtonStyle::Success)])]),
            )
            .await?;
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(SOLVE_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                if game.solve_index != index_before {
                    break;
                }
                let uid = interaction.user.id.get();
                if interaction.data.custom_id != "yotsuba:place" {
                    continue;
                }
                if !game.players.contains(&uid) || uid == owner {
                    respond_ephemeral(http, &interaction, "出題者以外が置けます。").await?;
                    continue;
                }
                if game.current_board_owner() != Some(owner) {
                    respond_ephemeral(http, &interaction, "この盤はもう終わっています。").await?;
                    continue;
                }
                place_flow(ctx, &interaction, game).await?;
            }
        }
        if game.solve_index == index_before {
            game.skip_board();
            channel_id
                .send_message(
                    http,
                    CreateMessage::new().embed(
                        CreateEmbed::new().title("🍀 時間切れ").description(format!(
                            "{} <@{owner}> の盤は配置されませんでした。",
                            player_label(game, owner)
                        )),
                    ),
                )
                .await?;
            continue;
        }
        let score = game.score_board(owner);
        channel_id
            .send_message(
                http,
                CreateMessage::new().embed(
                    CreateEmbed::new()
                        .title("🍀 よつば合わせ")
                        .description(board_text(game, owner, true)),
                ),
            )
            .await?;
        channel_id
            .send_message(
                http,
                CreateMessage::new().embed(CreateEmbed::new().title("🍀 配置結果").description(
                    format!(
                        "{} <@{owner}> の盤: **{score} / 4 点**\n現在のチームスコア: {} / {}",
                        player_label(game, owner),
                        game.total_score(),
                        game.max_score()
                    ),
                )),
            )
            .await?;
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    Ok(())
}

/// カードと向きの ephemeral 選択（元: PlaceView + apply_place）。
async fn place_flow(
    ctx: Context<'_>,
    interaction: &ComponentInteraction,
    game: &mut YotsubaGame,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let uid = interaction.user.id.get();
    let card_options: Vec<CreateSelectMenuOption> = game
        .available_cards()
        .iter()
        .map(|idx| {
            let words = &game.pool[*idx].1;
            let label: String = words.join("、").chars().take(100).collect();
            CreateSelectMenuOption::new(label, idx.to_string())
        })
        .collect();
    let rotation_options: Vec<CreateSelectMenuOption> = ROTATION_LABELS
        .iter()
        .enumerate()
        .map(|(r, label)| CreateSelectMenuOption::new(*label, r.to_string()))
        .collect();
    let message = start_ephemeral(
        http,
        interaction,
        "置くカードと向きを選んで「この配置で置く」を押してください。",
        vec![
            CreateActionRow::SelectMenu(
                CreateSelectMenu::new(
                    "yotsuba:card",
                    CreateSelectMenuKind::String {
                        options: card_options,
                    },
                )
                .placeholder("置くカード"),
            ),
            CreateActionRow::SelectMenu(
                CreateSelectMenu::new(
                    "yotsuba:rotation",
                    CreateSelectMenuKind::String {
                        options: rotation_options,
                    },
                )
                .placeholder("向き（回転）"),
            ),
            CreateActionRow::Buttons(vec![CreateButton::new("yotsuba:confirm")
                .label("この配置で置く")
                .style(ButtonStyle::Success)]),
        ],
    )
    .await?;
    let mut card_index: Option<usize> = None;
    let mut rotation: Option<i32> = None;
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .timeout(Duration::from_secs(60))
            .stream(),
    );
    while let Some(item) = stream.next().await {
        if item.user.id.get() != uid {
            continue;
        }
        match item.data.custom_id.as_str() {
            "yotsuba:card" => {
                if let Some(value) = super::board::select_value(&item) {
                    card_index = value.parse::<usize>().ok();
                }
                respond_ephemeral(http, &item, "カードを選びました。").await?;
            }
            "yotsuba:rotation" => {
                if let Some(value) = super::board::select_value(&item) {
                    rotation = value.parse::<i32>().ok();
                }
                let label = rotation.map(|r| ROTATION_LABELS[r as usize]).unwrap_or("");
                respond_ephemeral(http, &item, &format!("向き: {label}")).await?;
            }
            "yotsuba:confirm" => {
                let (Some(card), Some(rot)) = (card_index, rotation) else {
                    respond_ephemeral(http, &item, "カードと向きを選んでください。").await?;
                    continue;
                };
                if game.place(uid, card, rot).is_some() {
                    respond_ephemeral(http, &item, "配置を受け付けました。").await?;
                } else {
                    respond_ephemeral(http, &item, "置けませんでした。").await?;
                }
                break;
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> YotsubaGame {
        let boards: HashMap<u64, [String; 4]> = HashMap::from([
            (1, ["a".into(), "b".into(), "c".into(), "d".into()]),
            (2, ["e".into(), "f".into(), "g".into(), "h".into()]),
            (3, ["i".into(), "j".into(), "k".into(), "l".into()]),
        ]);
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        YotsubaGame::new(
            &[1, 2, 3],
            &boards,
            ["w".into(), "x".into(), "y".into(), "z".into()],
            &mut rng,
        )
        .unwrap()
    }

    #[test]
    fn my_card_text_pairs() {
        let text = my_card_text(&game(), 1);
        assert!(text.contains("上: **a**"));
        assert!(text.contains("右上ペア: 「a」と「b」"));
    }

    #[test]
    fn board_text_unplaced() {
        let mut g = game();
        g.submit_hints(1, &["h1".into(), "h2".into(), "h3".into(), "h4".into()]);
        let text = board_text(&g, 1, false);
        assert!(text.contains("プレイヤー1 <@1> のヒント盤です。"));
        assert!(text.contains("右上ペア（上×右）のヒント: 「h1」"));
    }
}
