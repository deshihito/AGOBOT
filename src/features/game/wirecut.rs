//! 爆弾処理班（ワイヤーカット）の Discord 配線。
//! 元: core/game/wirecut/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、自前ロビー
//! （60秒・2〜5人）で集まった参加者で始める協力ゲーム。ここでは
//! `/wirecut` スラッシュコマンドから共通ロビーで同じ進行を行う。
//! 操作は「対象プレイヤー選択（ephemeral セレクト）→モーダルで位置と
//! 数字を入力」の分離方式。自分のタイルは ephemeral 表示のみ。
//! 終了時に参加者全員分を game_records へ記録する。
//!
//! TODO(未移植への依存):
//! - 共有盤面は Python 版が PIL 画像（render_wirecut_board）で描くのに
//!   対し、ここでは公開情報（logic の public_rack）をテキストで列挙する
//!   （公開される情報の範囲は同一）。
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    EditMessage, InputTextStyle, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::wirecut::{DeclareKind, WireCutGame};

use super::lobby::{respond_ephemeral, start_ephemeral};
use super::party::{modal_field, prompt_modal, recruit, respond_modal_ephemeral, run_guarded};

pub const GAME_ID: &str = "wirecut";
const RECRUIT_SECONDS: u64 = 60;
const MIN_PLAYERS: usize = 2;
const MAX_PLAYERS: usize = 5;
const MODAL_WAIT_SECONDS: u64 = 120;

/// プレイヤー番号ラベル（Python 版 player_labels）。
pub fn player_label(game: &WireCutGame, user_id: u64) -> String {
    let index = game.players.iter().position(|p| *p == user_id).unwrap_or(0);
    format!("プレイヤー{}", index + 1)
}

/// 状態テキスト（Python 版 status_text）＋公開盤面のテキスト列挙。
pub fn status_text(game: &WireCutGame) -> String {
    let mut lines = vec![format!(
        "残り数字ワイヤー: **{}本**／ヒューズ: **{}/{}**",
        game.remaining_numbers(),
        game.max_miss - game.misses,
        game.max_miss
    )];
    for uid in &game.players {
        let cut_count = (0..game.rack(*uid).len())
            .filter(|i| game.is_cut(*uid, *i))
            .count();
        lines.push(format!(
            "{} <@{uid}>（情報 {}／カット済み {cut_count}枚）",
            player_label(game, *uid),
            game.info_left.get(uid).copied().unwrap_or(0)
        ));
        let slots = game
            .public_rack(*uid)
            .iter()
            .enumerate()
            .map(|(i, s)| format!("{}:{}", i + 1, s))
            .collect::<Vec<_>>()
            .join(" ");
        lines.push(format!("　{slots}"));
    }
    lines.push(
        "数字は左から小さい順に並んでいます（赤の位置だけ不明）。「自分のタイル」で自分のタイルを確認できます。"
            .to_string(),
    );
    if !game.finished() {
        lines.push(format!(
            "\n手番は {} <@{}> です。",
            player_label(game, game.current()),
            game.current()
        ));
    }
    lines.join("\n")
}

fn panel_embed(game: &WireCutGame) -> CreateEmbed {
    CreateEmbed::new()
        .title("💣 爆弾処理班")
        .description(status_text(game))
}

fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("wirecut:mine")
            .label("自分のタイル")
            .style(ButtonStyle::Secondary),
        CreateButton::new("wirecut:declare")
            .label("カット宣言")
            .style(ButtonStyle::Success),
        CreateButton::new("wirecut:info")
            .label("情報トークン")
            .style(ButtonStyle::Primary),
    ])]
}

/// 爆弾処理班を始めます（元: WireCut.start_recruit）
#[poise::command(slash_command, rename = "wirecut")]
pub async fn wirecut(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let Some(members) = recruit(
        ctx,
        "💣 爆弾処理班 参加者募集",
        "数字ワイヤーを推理でカットしていく協力ゲームです（2〜5名）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let mut rng = rand::rngs::StdRng::from_entropy();
    let Ok(mut game) = WireCutGame::new(&ids, &mut rng) else {
        return Ok(());
    };
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(&game))
                .components(panel_components()),
        )
        .await?;
    {
        let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
        while !game.finished() {
            let Some(interaction) = stream.next().await else {
                break;
            };
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "wirecut:mine" => {
                    if !game.players.contains(&uid) {
                        respond_ephemeral(http, &interaction, "参加者だけが見られます。").await?;
                        continue;
                    }
                    let tiles: Vec<String> = game
                        .rack(uid)
                        .iter()
                        .enumerate()
                        .map(|(i, tile)| {
                            if game.is_cut(uid, i) {
                                format!("{}:済", i + 1)
                            } else if *tile == 0 {
                                format!("{}:赤", i + 1)
                            } else {
                                format!("{}:{}", i + 1, tile)
                            }
                        })
                        .collect();
                    interaction
                        .create_response(
                            http,
                            serenity::CreateInteractionResponse::Message(
                                serenity::CreateInteractionResponseMessage::new()
                                    .embed(
                                        CreateEmbed::new()
                                            .title("あなたのタイル（左から）")
                                            .description(tiles.join(" ")),
                                    )
                                    .ephemeral(true),
                            ),
                        )
                        .await?;
                }
                "wirecut:declare" | "wirecut:info" => {
                    let mode = if interaction.data.custom_id == "wirecut:declare" {
                        "declare"
                    } else {
                        "info"
                    };
                    if uid != game.current() {
                        respond_ephemeral(http, &interaction, "あなたの手番ではありません。")
                            .await?;
                        continue;
                    }
                    if mode == "info" && game.info_left.get(&uid).copied().unwrap_or(0) <= 0 {
                        respond_ephemeral(http, &interaction, "情報トークンはもうありません。")
                            .await?;
                        continue;
                    }
                    let acted = target_flow(ctx, &interaction, &mut game, mode).await?;
                    if acted {
                        refresh_panel(http, &mut panel, &game).await?;
                    }
                }
                _ => {}
            }
        }
    }
    refresh_panel(http, &mut panel, &game).await?;
    let body = if game.cleared {
        format!(
            "🎉 全ての数字ワイヤーをカットしました。ミッション成功です！\n{}",
            status_text(&game)
        )
    } else {
        let reason = if game.misses < game.max_miss {
            "赤ワイヤーに触れてしまいました…"
        } else {
            "ヒューズが尽きました…"
        };
        format!("💥 {reason}ミッション失敗です。\n{}", status_text(&game))
    };
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("💣 爆弾処理班 結果")
                    .description(body),
            ),
        )
        .await?;
    {
        let mut records = ctx.data().game_records.lock().unwrap();
        for uid in &game.players {
            records.record_wirecut(*uid as i64, game.cleared);
        }
    }
    Ok(())
}

async fn refresh_panel(
    http: &serenity::Context,
    panel: &mut Message,
    game: &WireCutGame,
) -> Result<(), Error> {
    panel
        .edit(
            http,
            EditMessage::new()
                .embed(panel_embed(game))
                .components(if game.finished() {
                    vec![]
                } else {
                    panel_components()
                }),
        )
        .await?;
    Ok(())
}

/// 対象選択（ephemeral）→モーダル入力→宣言/情報の適用。
/// 行動が適用されたら true（元: TargetView + apply_declare / apply_info）。
async fn target_flow(
    ctx: Context<'_>,
    interaction: &ComponentInteraction,
    game: &mut WireCutGame,
    mode: &str,
) -> Result<bool, Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let actor = interaction.user.id.get();
    let targets: Vec<u64> = if mode == "declare" {
        game.players.clone()
    } else {
        game.players
            .iter()
            .cloned()
            .filter(|uid| *uid != actor)
            .collect()
    };
    let options: Vec<CreateSelectMenuOption> = targets
        .iter()
        .map(|t| {
            let mut label = player_label(game, *t);
            if *t == actor {
                label += "（自分）";
            }
            CreateSelectMenuOption::new(label, t.to_string())
        })
        .collect();
    let message = start_ephemeral(
        http,
        interaction,
        "対象のプレイヤーを選んでください。",
        vec![
            CreateActionRow::SelectMenu(CreateSelectMenu::new(
                "wirecut:target",
                CreateSelectMenuKind::String { options },
            )),
            CreateActionRow::Buttons(vec![CreateButton::new("wirecut:next")
                .label("入力する")
                .style(ButtonStyle::Primary)]),
        ],
    )
    .await?;
    let mut target: Option<u64> = None;
    let mut next_interaction: Option<ComponentInteraction> = None;
    {
        let mut stream = Box::pin(
            message
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(60))
                .stream(),
        );
        while let Some(item) = stream.next().await {
            if item.user.id.get() != actor {
                continue;
            }
            match item.data.custom_id.as_str() {
                "wirecut:target" => {
                    if let Some(value) = super::board::select_value(&item) {
                        target = value.parse::<u64>().ok();
                    }
                    respond_ephemeral(
                        http,
                        &item,
                        "対象を選びました。続いて「入力する」を押してください。",
                    )
                    .await?;
                }
                "wirecut:next" => {
                    if target.is_none() {
                        respond_ephemeral(http, &item, "先に対象を選んでください。").await?;
                        continue;
                    }
                    next_interaction = Some(item);
                    break;
                }
                _ => {}
            }
        }
    }
    let (Some(target), Some(next)) = (target, next_interaction) else {
        return Ok(false);
    };
    // モーダル（宣言は位置+数字、情報は位置のみ）
    let mut inputs = vec![CreateActionRow::InputText(
        CreateInputText::new(
            InputTextStyle::Short,
            "相手のタイルの位置（左から何番目か）",
            "pos",
        )
        .max_length(3),
    )];
    if mode == "declare" {
        inputs.push(CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Short,
                "そのタイルだと思う数字（1〜12）",
                "number",
            )
            .max_length(3),
        ));
    }
    let title = if mode == "declare" {
        "カット宣言"
    } else {
        "情報トークン"
    };
    let modal = CreateModal::new("wirecut:modal", title).components(inputs);
    let Some(submit) = prompt_modal(
        http,
        &shard,
        &next,
        modal,
        "wirecut:modal",
        actor,
        MODAL_WAIT_SECONDS,
    )
    .await
    else {
        return Ok(false);
    };
    let pos = parse_pos(game, target, &modal_field(&submit, "pos"));
    if mode == "declare" {
        let number: i32 = modal_field(&submit, "number").trim().parse().unwrap_or(-1);
        let Some(pos) = pos.filter(|_| (1..=12).contains(&number)) else {
            respond_modal_ephemeral(http, &submit, "位置または数字が正しくありません。").await?;
            return Ok(false);
        };
        let Some(result) = game.declare(actor, target, pos, number) else {
            respond_modal_ephemeral(
                http,
                &submit,
                "宣言できませんでした（その数字のペアがもう残っていない／カット済みの位置など）。",
            )
            .await?;
            return Ok(false);
        };
        respond_modal_ephemeral(http, &submit, "宣言を受け付けました。").await?;
        let text = match result.result {
            DeclareKind::Cut => format!(
                "✂️ {} <@{actor}> が {} の{}番を **{number}** と宣言してカット成功！",
                player_label(game, actor),
                player_label(game, target),
                pos + 1
            ),
            DeclareKind::Miss => format!(
                "❌ {} <@{actor}> の宣言（{} の{}番＝{number}）は外れでした。ヒューズ残り {}。",
                player_label(game, actor),
                player_label(game, target),
                pos + 1,
                game.max_miss - game.misses
            ),
            DeclareKind::Bomb => format!(
                "💥 {} <@{actor}> が {} の{}番を触りましたが、それは赤ワイヤーでした…",
                player_label(game, actor),
                player_label(game, target),
                pos + 1
            ),
        };
        channel_id
            .send_message(
                http,
                CreateMessage::new()
                    .embed(CreateEmbed::new().title("爆弾処理班").description(text)),
            )
            .await?;
        Ok(true)
    } else {
        let Some(pos) = pos else {
            respond_modal_ephemeral(http, &submit, "位置が正しくありません。").await?;
            return Ok(false);
        };
        let Some(result) = game.use_info(actor, target, pos) else {
            respond_modal_ephemeral(http, &submit, "情報トークンを使えませんでした。").await?;
            return Ok(false);
        };
        respond_modal_ephemeral(http, &submit, "情報トークンを使いました。").await?;
        let parity_text = match result.parity {
            "red" => "赤ワイヤー",
            "even" => "偶数",
            _ => "奇数",
        };
        channel_id
            .send_message(
                http,
                CreateMessage::new().embed(CreateEmbed::new().title("爆弾処理班").description(
                    format!(
                        "🔍 {} <@{actor}> の情報: {} の{}番は **{parity_text}** です。",
                        player_label(game, actor),
                        player_label(game, target),
                        pos + 1
                    ),
                )),
            )
            .await?;
        Ok(true)
    }
}

/// 位置入力のパース（元: _parse_pos）。1始まり→0始まり。
fn parse_pos(game: &WireCutGame, target: u64, text: &str) -> Option<usize> {
    let pos: i64 = text.trim().parse().ok()?;
    let pos = pos - 1;
    if pos < 0 || pos as usize >= game.rack(target).len() {
        return None;
    }
    Some(pos as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_text_header() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(3);
        let game = WireCutGame::new(&[10, 20], &mut rng).unwrap();
        let text = status_text(&game);
        assert!(text.contains("残り数字ワイヤー: **48本**／ヒューズ: **4/4**"));
        assert!(text.contains("プレイヤー1 <@10>（情報 2／カット済み 0枚）"));
        assert!(text.contains("手番は プレイヤー1 <@10> です。"));
    }
}
