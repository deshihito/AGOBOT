//! 暗号バトルの Discord 配線。
//! 元: core/game/cipher/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、自前ロビー
//! （60秒・4〜8人）で集まった参加者を参加順の交互で2チームに分ける。
//! ここでは `/cipher` スラッシュコマンドから共通ロビーで同じ進行を行う。
//! 各ラウンドはヒント作成（150秒、暗号担当がモーダルで3つ）→
//! 回答（120秒、傍受/解読コードを24通りセレクトで提出）。
//! 勝ちチーム全員を party_ranking へ記録する（引き分けは記録しない）。
//!
//! TODO(未移植への依存):
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    InputTextStyle, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::cipher::{
    all_codes, code_label, CipherGame, ResolveEvents, MAX_ROUNDS, WORDS,
};

use super::lobby::{respond_ephemeral, start_ephemeral};
use super::party::{
    modal_field, prompt_modal, record_wins, recruit, respond_modal_ephemeral, run_guarded,
};

pub const GAME_ID: &str = "cipher";
const RECRUIT_SECONDS: u64 = 60;
const HINT_SECONDS: u64 = 150;
const GUESS_SECONDS: u64 = 120;
const MIN_PLAYERS: usize = 4;
const MAX_PLAYERS: usize = 8;
const TEAM_NAMES: [&str; 2] = ["🔴 レッド", "🔵 ブルー"];
const MODAL_WAIT_SECONDS: u64 = 120;

/// 蓄積ヒントの表示（Python 版 history_text）。
pub fn history_text(game: &CipherGame) -> String {
    let mut lines = Vec::new();
    for team in 0..2 {
        let slots = game.hints_by_slot(team);
        lines.push(format!(
            "**{}チーム**（傍受 {}・失敗 {}）",
            TEAM_NAMES[team], game.intercept_tokens[team], game.miscom_tokens[team]
        ));
        for digit in 1..=4u8 {
            let hints = slots.get(&digit).cloned().unwrap_or_default();
            lines.push(format!(
                "　{digit}番: {}",
                if hints.is_empty() {
                    "―".to_string()
                } else {
                    hints
                        .iter()
                        .map(|h| format!("「{h}」"))
                        .collect::<Vec<_>>()
                        .join("、")
                }
            ));
        }
    }
    lines.join("\n")
}

fn keywords_text(game: &CipherGame, team: usize) -> String {
    game.keywords[team]
        .iter()
        .enumerate()
        .map(|(i, w)| format!("{}番: **{w}**", i + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

async fn send_keywords(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    game: &CipherGame,
) -> Result<(), Error> {
    let uid = interaction.user.id.get();
    let Some(team) = game.team_of(uid) else {
        respond_ephemeral(http, interaction, "参加者だけが見られます。").await?;
        return Ok(());
    };
    interaction
        .create_response(
            http,
            serenity::CreateInteractionResponse::Message(
                serenity::CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("{}チームの合言葉", TEAM_NAMES[team]))
                            .description(keywords_text(game, team)),
                    )
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// 暗号バトルを始めます（元: Cipher.start_recruit）
#[poise::command(slash_command, rename = "cipher")]
pub async fn cipher(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let Some(members) = recruit(
        ctx,
        "🔐 暗号バトル 参加者募集",
        "合言葉へのヒントで暗号を伝え合う2チーム対抗ゲームです（4〜8名）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let teams: [Vec<u64>; 2] = [
        ids.iter().step_by(2).cloned().collect(),
        ids.iter().skip(1).step_by(2).cloned().collect(),
    ];
    let mut rng = rand::rngs::StdRng::from_entropy();
    let sampled: Vec<String> = WORDS
        .choose_multiple(&mut rng, 8)
        .map(|s| s.to_string())
        .collect();
    let keywords: [Vec<String>; 2] = [sampled[..4].to_vec(), sampled[4..].to_vec()];
    let Ok(mut game) = CipherGame::new(teams, keywords) else {
        return Ok(());
    };
    let team_lines = (0..2)
        .map(|i| {
            format!(
                "{}チーム: {}",
                TEAM_NAMES[i],
                game.teams[i]
                    .iter()
                    .map(|p| format!("<@{p}>"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new().title("🔐 暗号バトル 開始").description(format!(
                    "{team_lines}\n「自チームの合言葉」で自分のチームの合言葉を確認してください。合言葉は相手チームには秘密です。"
                )),
            ),
        )
        .await?;

    while !game.finished() {
        if !game.start_round(&mut rng) {
            break;
        }
        let number = game.round_index + 1;
        // ---- ヒントフェーズ
        let hint_timeout = hint_phase(ctx, &mut game, number).await?;
        if hint_timeout {
            for hints in game.hints.iter_mut() {
                if hints.is_none() {
                    *hints = Some(vec![
                        "（時間切れ）".to_string(),
                        "（時間切れ）".to_string(),
                        "（時間切れ）".to_string(),
                    ]);
                }
            }
            game.phase = crate::logic::game::cipher::Phase::Guesses;
        }
        // ---- 回答フェーズ
        guess_phase(ctx, &mut game, number).await?;
        if let Some(events) = game.resolve_round() {
            announce_round(ctx, &game, &events, hint_timeout).await?;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }

    // ---- 終了
    if let Some(winner) = game.winner {
        if winner == -1 {
            channel_id
                .send_message(
                    http,
                    CreateMessage::new().embed(
                        CreateEmbed::new()
                            .title("🏆 暗号バトル 結果")
                            .description(format!("引き分けでした。\n{}", history_text(&game))),
                    ),
                )
                .await?;
        } else {
            let team = winner as usize;
            let winners = game.teams[team].clone();
            record_wins(ctx.data(), guild_id, GAME_ID, &winners);
            let body = format!(
                "勝者は **{}チーム** です！\n勝者: {}\n\n{}\n\n合言葉の答え合わせ:\n{}",
                TEAM_NAMES[team],
                winners
                    .iter()
                    .map(|p| format!("<@{p}>"))
                    .collect::<Vec<_>>()
                    .join(" "),
                history_text(&game),
                (0..2)
                    .map(|i| {
                        format!(
                            "{}: {}",
                            TEAM_NAMES[i],
                            game.keywords[i]
                                .iter()
                                .enumerate()
                                .map(|(j, w)| format!("{}番「{w}」", j + 1))
                                .collect::<Vec<_>>()
                                .join("、")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            channel_id
                .send_message(
                    http,
                    CreateMessage::new().embed(
                        CreateEmbed::new()
                            .title("🏆 暗号バトル 結果")
                            .description(body),
                    ),
                )
                .await?;
        }
    }
    Ok(())
}

/// ヒントフェーズ。時間切れなら true（Python 版 hint_timeout）。
async fn hint_phase(ctx: Context<'_>, game: &mut CipherGame, number: i32) -> Result<bool, Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title(format!("第{number}ラウンド / {MAX_ROUNDS} ヒント作成"))
                        .description(format!(
                            "{}\n\n暗号担当は {}: <@{}>、{}: <@{}> です。\n暗号担当は「暗号を作る」からコードを確認し、ヒントを3つ入力してください（{HINT_SECONDS}秒）。",
                            history_text(game),
                            TEAM_NAMES[0],
                            game.encryptor(0),
                            TEAM_NAMES[1],
                            game.encryptor(1)
                        )),
                )
                .components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new("cipher:keywords")
                        .label("自チームの合言葉")
                        .style(ButtonStyle::Secondary),
                    CreateButton::new("cipher:create")
                        .label("暗号を作る")
                        .style(ButtonStyle::Primary),
                ])]),
        )
        .await?;
    collect_phase(
        ctx,
        &panel,
        HINT_SECONDS,
        game,
        &["cipher:keywords", "cipher:create"],
    )
    .await?;
    Ok(!game.all_hints_in())
}

/// 回答フェーズ。
async fn guess_phase(ctx: Context<'_>, game: &mut CipherGame, number: i32) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let hint_lines = (0..2)
        .map(|team| {
            format!(
                "{}のヒント: {}",
                TEAM_NAMES[team],
                game.hints[team]
                    .clone()
                    .unwrap_or_default()
                    .iter()
                    .map(|h| format!("「{h}」"))
                    .collect::<Vec<_>>()
                    .join("、")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title(format!("第{number}ラウンド 回答フェーズ"))
                        .description(format!(
                            "{hint_lines}\n\n{}各チームはコードを回答してください（{GUESS_SECONDS}秒）。チームの誰か1人の回答で確定します。",
                            if game.round_index > 0 {
                                ""
                            } else {
                                "初ラウンドは傍受がありません。"
                            }
                        )),
                )
                .components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new("cipher:keywords")
                        .label("自チームの合言葉")
                        .style(ButtonStyle::Secondary),
                    CreateButton::new("cipher:intercept")
                        .label("傍受コードを選ぶ")
                        .style(ButtonStyle::Primary),
                    CreateButton::new("cipher:decode")
                        .label("解読コードを選ぶ")
                        .style(ButtonStyle::Success),
                ])]),
        )
        .await?;
    collect_phase(
        ctx,
        &panel,
        GUESS_SECONDS,
        game,
        &["cipher:keywords", "cipher:intercept", "cipher:decode"],
    )
    .await?;
    Ok(())
}

/// フェーズ共通のボタン受付ループ（制限時間 or 完了条件で抜ける）。
async fn collect_phase(
    ctx: Context<'_>,
    panel: &Message,
    seconds: u64,
    game: &mut CipherGame,
    buttons: &[&str],
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        panel
            .await_component_interactions(&shard)
            .timeout(Duration::from_secs(seconds))
            .stream(),
    );
    while let Some(interaction) = stream.next().await {
        let uid = interaction.user.id.get();
        match interaction.data.custom_id.as_str() {
            id if id == buttons[0] => {
                send_keywords(http, &interaction, game).await?;
            }
            "cipher:create" => {
                let Some(team) = game.team_of(uid) else {
                    respond_ephemeral(http, &interaction, "暗号を作れるのは暗号担当だけです。")
                        .await?;
                    continue;
                };
                if uid != game.encryptor(team) {
                    respond_ephemeral(http, &interaction, "暗号を作れるのは暗号担当だけです。")
                        .await?;
                    continue;
                }
                if game.hints[team].is_some() {
                    respond_ephemeral(http, &interaction, "すでにヒント済みです。").await?;
                    continue;
                }
                let code = game.codes[team].unwrap_or((1, 2, 3));
                let digits = [code.0, code.1, code.2];
                let mut rows = Vec::new();
                for (pos, digit) in digits.iter().enumerate() {
                    let word = &game.keywords[team][(*digit - 1) as usize];
                    let label: String = format!("{}つ目: {}番「{}」のヒント", pos + 1, digit, word)
                        .chars()
                        .take(45)
                        .collect();
                    rows.push(CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, label, format!("hint{pos}"))
                            .max_length(30)
                            .placeholder("連想させる言葉"),
                    ));
                }
                let modal = CreateModal::new("cipher:modal", "暗号を作る").components(rows);
                let Some(submit) = prompt_modal(
                    http,
                    &shard,
                    &interaction,
                    modal,
                    "cipher:modal",
                    uid,
                    MODAL_WAIT_SECONDS,
                )
                .await
                else {
                    continue;
                };
                let hints: Vec<String> = (0..3)
                    .map(|i| modal_field(&submit, &format!("hint{i}")))
                    .collect();
                if game.submit_hints(team, uid, &hints) {
                    respond_modal_ephemeral(http, &submit, "ヒントを受け付けました。").await?;
                } else {
                    respond_modal_ephemeral(http, &submit, "受け付けできませんでした。").await?;
                }
                if game.all_hints_in() {
                    break;
                }
            }
            "cipher:intercept" | "cipher:decode" => {
                let kind = if interaction.data.custom_id == "cipher:intercept" {
                    "intercept"
                } else {
                    "decode"
                };
                let Some(team) = game.team_of(uid) else {
                    respond_ephemeral(http, &interaction, "参加者だけが回答できます。").await?;
                    continue;
                };
                if kind == "intercept" && game.round_index <= 0 {
                    respond_ephemeral(http, &interaction, "初ラウンドは傍受がありません。").await?;
                    continue;
                }
                pick_code(http, &shard, &interaction, game, team, kind).await?;
                if game.guesses_complete() {
                    break;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// 傍受/解読コードの ephemeral セレクト（元: CodeSelectView）。
async fn pick_code(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    game: &mut CipherGame,
    team: usize,
    kind: &str,
) -> Result<(), Error> {
    let uid = interaction.user.id.get();
    let options: Vec<CreateSelectMenuOption> = all_codes()
        .iter()
        .map(|c| CreateSelectMenuOption::new(code_label(*c), code_label(*c)))
        .collect();
    let placeholder = if kind == "intercept" {
        "相手のコード（傍受）"
    } else {
        "自チームのコード（解読）"
    };
    let message = start_ephemeral(
        http,
        interaction,
        placeholder,
        vec![CreateActionRow::SelectMenu(
            CreateSelectMenu::new("cipher:code", CreateSelectMenuKind::String { options })
                .placeholder(placeholder),
        )],
    )
    .await?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(60))
            .stream(),
    );
    while let Some(select) = stream.next().await {
        if select.user.id.get() != uid {
            continue;
        }
        let Some(value) = super::board::select_value(&select) else {
            continue;
        };
        let parts: Vec<u8> = value
            .split('-')
            .filter_map(|p| p.parse::<u8>().ok())
            .collect();
        if parts.len() != 3 {
            continue;
        }
        let code = (parts[0], parts[1], parts[2]);
        let ok = if kind == "intercept" {
            game.submit_intercept(team, uid, code)
        } else {
            game.submit_decode(team, uid, code)
        };
        respond_ephemeral(
            http,
            &select,
            if ok {
                "受け付けました。"
            } else {
                "受け付けできませんでした（提出済み・対象外など）。"
            },
        )
        .await?;
        break;
    }
    Ok(())
}

/// ラウンド結果の発表（元: _announce_round）。
async fn announce_round(
    ctx: Context<'_>,
    game: &CipherGame,
    events: &ResolveEvents,
    hint_timeout: bool,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let mut lines = Vec::new();
    if hint_timeout {
        lines.push(
            "⏰ ヒント作成で時間切れがありました（そのチームのヒントは空欄で進みました）。"
                .to_string(),
        );
    }
    for team in 0..2 {
        let code = game.history[team]
            .last()
            .map(|h| h.code)
            .or(game.codes[team]);
        lines.push(format!(
            "{}のコードは **{}** でした。解読: {}／傍受: {}",
            TEAM_NAMES[team],
            code.map(code_label).unwrap_or_default(),
            if events.decoded[team] {
                "✅ 成功"
            } else {
                "❌ 失敗"
            },
            if events.intercepted[team] {
                "😱 された"
            } else {
                "されなかった"
            }
        ));
    }
    lines.push(format!(
        "現在: {} 傍受{}・失敗{} ／ {} 傍受{}・失敗{}",
        TEAM_NAMES[0],
        game.intercept_tokens[0],
        game.miscom_tokens[0],
        TEAM_NAMES[1],
        game.intercept_tokens[1],
        game.miscom_tokens[1]
    ));
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title(format!("第{}ラウンド 結果", game.round_index + 1))
                    .description(lines.join("\n")),
            ),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> CipherGame {
        CipherGame::new(
            [vec![1, 2], vec![3, 4]],
            [
                vec!["a".into(), "b".into(), "c".into(), "d".into()],
                vec!["w".into(), "x".into(), "y".into(), "z".into()],
            ],
        )
        .unwrap()
    }

    #[test]
    fn history_text_shape() {
        let text = history_text(&game());
        assert!(text.contains("**🔴 レッドチーム**（傍受 0・失敗 0）"));
        assert!(text.contains("　1番: ―"));
    }

    #[test]
    fn keywords_text_numbered() {
        assert_eq!(
            keywords_text(&game(), 0),
            "1番: **a**\n2番: **b**\n3番: **c**\n4番: **d**"
        );
    }
}
