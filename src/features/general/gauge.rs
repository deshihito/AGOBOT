//! 価値観ゲージ（Wavelength 系チーム対戦）の Discord 配線。
//! 元: core/general/gauge/cog.py
//!
//! Python 版は /general パネルから `start_recruit(interaction)` が呼ばれ、
//! 募集パネル（参加/開始ボタン）→ チーム分け → ラウンド繰り返し
//! （出題パネル → ヒントモーダル → 目盛りボタンで予想 → 相手の左右当て →
//! 結果発表）をチャンネル内で進行する。配線ではスラッシュコマンド
//! `/gauge` から同じ流れをコンポーネントコレクタで進行する。
//! 時間制限も Python 版どおり（募集60秒/ヒント90秒/予想90秒/左右当て20秒）。
//!
//! TODO(未移植への依存):
//! - ゲージ盤面の PNG 描画（core/board_image.render_gauge）は未移植のため、
//!   パネルはテキスト（軸名・目盛り数値）のみで代替する。
//! - 勝者の party_ranking 記録（hub 連携）は保存層の配線待ち。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateModal,
    InputTextStyle,
};

use crate::features::{Context, Error};
use crate::logic::general::gauge::{Counter, GaugeGame, Team, SCALE, TARGET_SCORE};

/// 募集の制限時間（秒、Python 版 RECRUIT_SECONDS）。
pub const RECRUIT_SECONDS: u64 = 60;
/// ヒント待ちの制限時間（秒、Python 版 HINT_SECONDS）。
pub const HINT_SECONDS: u64 = 90;
/// 予想待ちの制限時間（秒、Python 版 GUESS_SECONDS）。
pub const GUESS_SECONDS: u64 = 90;
/// 左右当て（カウンター）の制限時間（秒、Python 版 COUNTER_SECONDS）。
pub const COUNTER_SECONDS: u64 = 20;
/// 最少人数（Python 版 MIN_PLAYERS）。
pub const MIN_PLAYERS: usize = 4;
/// 最大人数（Python 版 MAX_PLAYERS）。
pub const MAX_PLAYERS: usize = 12;

// ---------------------------------------------------------------------------
// 純粋ヘルパー（文面組み立て）
// ---------------------------------------------------------------------------

/// メンション列（Python 版 `" ".join(f"<@{p}>")`）。
pub fn mentions(players: &[u64]) -> String {
    players
        .iter()
        .map(|p| format!("<@{p}>"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// チーム表示名（Python 版の "A" / "B"）。
pub fn team_name(team: Team) -> &'static str {
    match team {
        Team::A => "A",
        Team::B => "B",
    }
}

/// 募集パネルの本文（Python 版 start_recruit / on_join の文面）。
pub fn recruit_body(players: &[u64]) -> String {
    format!(
        "軸の上の正解位置を読み合うチーム対戦です（{MIN_PLAYERS}〜{MAX_PLAYERS}名、2チーム）。\n\
         ホストが「開始する」を押すか、{RECRUIT_SECONDS}秒たつと開始します。\n\
         参加者（{}名）: {}",
        players.len(),
        mentions(players)
    )
}

/// 参加者を交互に振り分ける（Python 版: A = players[0::2], B = players[1::2]）。
/// 先に重複を取り除く（Python 版 `dict.fromkeys`）。
pub fn team_split(players: &[u64]) -> (Vec<u64>, Vec<u64>) {
    let mut unique: Vec<u64> = Vec::new();
    for &p in players {
        if !unique.contains(&p) {
            unique.push(p);
        }
    }
    (
        unique.iter().step_by(2).copied().collect(),
        unique.iter().skip(1).step_by(2).copied().collect(),
    )
}

/// 出題パネルの本文（Python 版 _psychic_panel の文面）。
pub fn psychic_body(game: &GaugeGame) -> String {
    format!(
        "出題者はチーム{} の <@{}> です。\n\
         「ターゲットを見る」で中心位置を自分だけ確認し、「ヒントを出す」から例えを1つ出してください。\n\
         現在のスコア: A {}点 / B {}点（先に{TARGET_SCORE}点で勝ち）",
        team_name(game.turn_team()),
        game.psychic(),
        game.score_a,
        game.score_b,
    )
}

/// 予想パネルの本文（Python 版 begin_guess の文面）。
pub fn guess_body(game: &GaugeGame) -> String {
    format!(
        "チーム{} のみんなで議論し、目盛りボタンで予想位置を決めてください（{GUESS_SECONDS}秒）。\n\
         押した人の予想がそのままチームの予想になります。",
        team_name(game.turn_team())
    )
}

/// 左右当てパネルの本文（Python 版 _counter_phase の文面）。
pub fn counter_body(game: &GaugeGame) -> String {
    format!(
        "予想は目盛り {} でした。正解の中心は予想より「左寄り」か「右寄り」か、\
         チーム{} の誰かが {COUNTER_SECONDS}秒以内に押してください（当たれば +1点）。",
        game.guess.unwrap_or_default(),
        team_name(game.other_team())
    )
}

/// 結果発表の本文（Python 版 _reveal の文面）。
pub fn reveal_body(game: &GaugeGame, points: i32, counter_point: i32) -> String {
    let counter_text = if counter_point > 0 {
        format!("／相手チームの左右当て +{counter_point}点")
    } else {
        String::new()
    };
    format!(
        "チーム{} の得点 +{points}点{counter_text}\nスコア: A {}点 / B {}点",
        team_name(game.turn_team()),
        game.score_a,
        game.score_b,
    )
}

/// 最終結果の本文（Python 版 _finish の文面）。
pub fn finish_body(game: &GaugeGame) -> String {
    use crate::logic::general::gauge::Winner;
    match game.winner {
        Some(Winner::Draw) | None => format!(
            "引き分けです。スコア: A {}点 / B {}点",
            game.score_a, game.score_b
        ),
        Some(winner) => {
            let (name, members) = match winner {
                Winner::A => ("A", &game.team_a),
                Winner::B => ("B", &game.team_b),
                Winner::Draw => unreachable!(),
            };
            format!(
                "🏆 チーム{name} の勝ち！ スコア: A {}点 / B {}点\nメンバー: {}",
                game.score_a,
                game.score_b,
                mentions(members)
            )
        }
    }
}

// ---------------------------------------------------------------------------
// インタラクション応答の小物
// ---------------------------------------------------------------------------

/// ボタン押下へ ephemeral テキストで応答する。
async fn respond_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// テキストパネル（タイトル＋本文の Embed）をチャンネルへ送る。
async fn send_panel(ctx: Context<'_>, title: &str, body: &str) -> Result<serenity::Message, Error> {
    let embed = CreateEmbed::new().title(title).description(body);
    let msg = ctx
        .channel_id()
        .send_message(ctx.serenity_context(), CreateMessage::new().embed(embed))
        .await?;
    Ok(msg)
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

/// 価値観ゲージの募集と対戦を進行します
#[poise::command(slash_command, rename = "gauge")]
pub async fn gauge(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let inserted = ctx
        .data()
        .gauge_active_channels
        .lock()
        .unwrap()
        .insert(channel_id);
    if !inserted {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルではすでに開催中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_game(ctx).await;
    ctx.data()
        .gauge_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

/// 募集 → 対戦 → 終了までの一連の進行（Python 版 start_recruit + _run + _play）。
async fn run_game(ctx: Context<'_>) -> Result<(), Error> {
    let shard = ctx.serenity_context().shard.clone();
    let http = ctx.serenity_context();
    let host = ctx.author().id.get();
    let mut players: Vec<u64> = vec![host];

    // ---- 募集フェーズ ----
    let buttons = CreateActionRow::Buttons(vec![
        CreateButton::new("gauge:join")
            .label("参加する")
            .style(ButtonStyle::Success),
        CreateButton::new("gauge:start")
            .label("開始する（ホスト）")
            .style(ButtonStyle::Primary),
    ]);
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .embed(
                    CreateEmbed::new()
                        .title("🎚️ 価値観ゲージ 参加者募集")
                        .description(recruit_body(&players)),
                )
                .components(vec![buttons.clone()]),
        )
        .await?;
    let recruit_msg = reply.message().await?.into_owned();
    {
        let mut stream = recruit_msg
            .await_component_interactions(&shard)
            .timeout(Duration::from_secs(RECRUIT_SECONDS))
            .stream();
        while let Some(interaction) = stream.next().await {
            match interaction.data.custom_id.as_str() {
                "gauge:join" => {
                    let uid = interaction.user.id.get();
                    if players.contains(&uid) {
                        respond_ephemeral(http, &interaction, "すでに参加しています。").await?;
                    } else if players.len() >= MAX_PLAYERS {
                        respond_ephemeral(http, &interaction, "満員です。").await?;
                    } else {
                        players.push(uid);
                        interaction
                            .create_response(
                                http,
                                CreateInteractionResponse::UpdateMessage(
                                    CreateInteractionResponseMessage::new()
                                        .embed(
                                            CreateEmbed::new()
                                                .title("🎚️ 価値観ゲージ 参加者募集")
                                                .description(recruit_body(&players)),
                                        )
                                        .components(vec![buttons.clone()]),
                                ),
                            )
                            .await?;
                    }
                }
                "gauge:start" => {
                    if interaction.user.id.get() != host {
                        respond_ephemeral(http, &interaction, "開始できるのはホストだけです。")
                            .await?;
                    } else {
                        respond_ephemeral(http, &interaction, "開始します！").await?;
                        break;
                    }
                }
                _ => {}
            }
        }
    }

    // ---- チーム分け ----
    let (team_a, team_b) = team_split(&players);
    let total = team_a.len() + team_b.len();
    if total < MIN_PLAYERS {
        send_panel(
            ctx,
            "価値観ゲージ",
            &format!("人数不足（{MIN_PLAYERS}名以上必要）のため、開始できませんでした。"),
        )
        .await?;
        return Ok(());
    }
    send_panel(
        ctx,
        "チーム分け",
        &format!(
            "チームA: {}\nチームB: {}",
            mentions(&team_a),
            mentions(&team_b)
        ),
    )
    .await?;

    let mut game = match GaugeGame::new(team_a, team_b) {
        Ok(game) => game,
        Err(_) => return Ok(()),
    };
    let mut rng = rand::rngs::StdRng::from_entropy();

    // ---- ラウンド繰り返し ----
    while !game.finished {
        if !game.next_round(&mut rng) {
            break;
        }
        let (left, right) = game.axis.unwrap_or_default();
        let psychic = game.psychic();

        // 出題パネル（ターゲット確認 / ヒントモーダル）
        let panel = ctx
            .channel_id()
            .send_message(
                ctx.serenity_context(),
                CreateMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!(
                                "ラウンド{} 軸: {} ⇔ {}",
                                game.round_index + 1,
                                left,
                                right
                            ))
                            .description(psychic_body(&game)),
                    )
                    .components(vec![CreateActionRow::Buttons(vec![
                        CreateButton::new("gauge:target")
                            .label("ターゲットを見る")
                            .style(ButtonStyle::Secondary),
                        CreateButton::new("gauge:hint")
                            .label("ヒントを出す")
                            .style(ButtonStyle::Primary),
                    ])]),
            )
            .await?;
        let hint_deadline = tokio::time::Instant::now() + Duration::from_secs(HINT_SECONDS);
        {
            let mut stream = panel
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(HINT_SECONDS))
                .stream();
            while game.hint.is_none() {
                let Some(interaction) = stream.next().await else {
                    break;
                };
                match interaction.data.custom_id.as_str() {
                    "gauge:target" => {
                        if interaction.user.id.get() != psychic {
                            respond_ephemeral(http, &interaction, "見られるのは出題者だけです。")
                                .await?;
                        } else {
                            interaction
                                .create_response(
                                    http,
                                    CreateInteractionResponse::Message(
                                        CreateInteractionResponseMessage::new()
                                            .embed(
                                                CreateEmbed::new()
                                                    .title("あなたのターゲット")
                                                    .description(format!(
                                                    "中心は目盛り **{}**（黄色の帯が得点圏）です。",
                                                    game.center.unwrap_or_default()
                                                )),
                                            )
                                            .ephemeral(true),
                                    ),
                                )
                                .await?;
                        }
                    }
                    "gauge:hint" => {
                        if interaction.user.id.get() != psychic {
                            respond_ephemeral(
                                http,
                                &interaction,
                                "ヒントを出せるのは出題者だけです。",
                            )
                            .await?;
                            continue;
                        }
                        let modal = CreateModal::new("gauge:hint_modal", "ヒントを出す")
                            .components(vec![CreateActionRow::InputText(
                                serenity::CreateInputText::new(
                                    InputTextStyle::Short,
                                    "ターゲットの位置にふさわしい例え（1つ）",
                                    "hint",
                                )
                                .max_length(80),
                            )]);
                        interaction
                            .create_response(http, CreateInteractionResponse::Modal(modal))
                            .await?;
                        let remaining =
                            hint_deadline.saturating_duration_since(tokio::time::Instant::now());
                        let submit = serenity::collector::ModalInteractionCollector::new(&shard)
                            .author_id(serenity::UserId::new(psychic))
                            .timeout(remaining)
                            .filter(|i| i.data.custom_id == "gauge:hint_modal")
                            .await;
                        if let Some(submit) = submit {
                            let value = submit
                                .data
                                .components
                                .iter()
                                .flat_map(|row| row.components.iter())
                                .find_map(|c| match c {
                                    serenity::ActionRowComponent::InputText(it) => it.value.clone(),
                                    _ => None,
                                })
                                .unwrap_or_default();
                            if game.set_hint(psychic, &value) {
                                submit
                                    .create_response(
                                        http,
                                        CreateInteractionResponse::Message(
                                            CreateInteractionResponseMessage::new()
                                                .content("ヒントを受け付けました。")
                                                .ephemeral(true),
                                        ),
                                    )
                                    .await?;
                            } else {
                                submit
                                    .create_response(
                                        http,
                                        CreateInteractionResponse::Message(
                                            CreateInteractionResponseMessage::new()
                                                .content("出題者だけがヒントを出せます。")
                                                .ephemeral(true),
                                        ),
                                    )
                                    .await?;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if game.hint.is_none() {
            send_panel(
                ctx,
                "価値観ゲージ",
                "ヒントが出なかったため、このラウンドは流れました。",
            )
            .await?;
            continue;
        }

        // 予想フェーズ（目盛りボタン 00〜10）
        let hint = game.hint.clone().unwrap_or_default();
        let mut pos_buttons: Vec<CreateButton> = (0..=SCALE)
            .map(|pos| {
                CreateButton::new(format!("gauge:pos:{pos}"))
                    .label(format!("{pos:02}"))
                    .style(ButtonStyle::Primary)
            })
            .collect();
        let row3 = pos_buttons.split_off(10);
        let row2 = pos_buttons.split_off(5);
        let guess_msg = ctx
            .channel_id()
            .send_message(
                ctx.serenity_context(),
                CreateMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("ヒント: 「{hint}」"))
                            .description(guess_body(&game)),
                    )
                    .components(vec![
                        CreateActionRow::Buttons(pos_buttons),
                        CreateActionRow::Buttons(row2),
                        CreateActionRow::Buttons(row3),
                    ]),
            )
            .await?;
        {
            let mut stream = guess_msg
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(GUESS_SECONDS))
                .stream();
            while game.guess.is_none() {
                let Some(interaction) = stream.next().await else {
                    break;
                };
                let Some(pos_str) = interaction.data.custom_id.strip_prefix("gauge:pos:") else {
                    continue;
                };
                let Ok(pos) = pos_str.parse::<i32>() else {
                    continue;
                };
                if game.team_of(interaction.user.id.get()) != Some(game.turn_team()) {
                    respond_ephemeral(http, &interaction, "予想できるのは出題チームだけです。")
                        .await?;
                } else if game.set_guess(pos) {
                    interaction
                        .create_response(
                            http,
                            CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new()
                                    .content(format!("予想を目盛り {pos} に決めました。")),
                            ),
                        )
                        .await?;
                } else {
                    respond_ephemeral(http, &interaction, "すでに予想が決まっています。").await?;
                }
            }
        }
        if game.guess.is_none() {
            send_panel(
                ctx,
                "価値観ゲージ",
                "予想が決まらなかったため、このラウンドは流れました。",
            )
            .await?;
            continue;
        }

        // 左右当て（カウンター）フェーズ: 完全的中のときは行わない
        let mut counter: Option<Counter> = None;
        if game.guess != game.center {
            let counter_msg = ctx
                .channel_id()
                .send_message(
                    ctx.serenity_context(),
                    CreateMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("相手チームのチャンス")
                                .description(counter_body(&game)),
                        )
                        .components(vec![CreateActionRow::Buttons(vec![
                            CreateButton::new("gauge:counter:left")
                                .label("左寄り")
                                .style(ButtonStyle::Primary),
                            CreateButton::new("gauge:counter:right")
                                .label("右寄り")
                                .style(ButtonStyle::Primary),
                        ])]),
                )
                .await?;
            let mut stream = counter_msg
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(COUNTER_SECONDS))
                .stream();
            while counter.is_none() {
                let Some(interaction) = stream.next().await else {
                    break;
                };
                let direction = match interaction.data.custom_id.as_str() {
                    "gauge:counter:left" => Some(Counter::Left),
                    "gauge:counter:right" => Some(Counter::Right),
                    _ => None,
                };
                let Some(direction) = direction else { continue };
                if game.team_of(interaction.user.id.get()) != Some(game.other_team()) {
                    respond_ephemeral(http, &interaction, "押せるのは相手チームだけです。").await?;
                } else {
                    counter = Some(direction);
                    respond_ephemeral(http, &interaction, "受け付けました。").await?;
                }
            }
        }

        // 精算と結果発表
        let Ok(result) = game.settle(counter) else {
            continue;
        };
        send_panel(
            ctx,
            &format!("結果: 中心は {} でした", result.center),
            &reveal_body(&game, result.points, result.counter_point),
        )
        .await?;
        tokio::time::sleep(Duration::from_secs(2)).await;
    }

    // TODO: 勝者の party_ranking 記録（hub.rankings）は保存層の配線待ち。
    send_panel(ctx, "価値観ゲージ 最終結果", &finish_body(&game)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> GaugeGame {
        GaugeGame::new(vec![1, 2], vec![3, 4]).unwrap()
    }

    #[test]
    fn team_split_alternates_and_dedups() {
        let (a, b) = team_split(&[10, 20, 30, 40, 50]);
        assert_eq!(a, vec![10, 30, 50]);
        assert_eq!(b, vec![20, 40]);
        let (a, b) = team_split(&[10, 10, 20, 30]);
        assert_eq!(a, vec![10, 30]);
        assert_eq!(b, vec![20]);
    }

    #[test]
    fn recruit_body_lists_players() {
        let body = recruit_body(&[1, 2]);
        assert!(body.contains("参加者（2名）: <@1> <@2>"));
        assert!(body.contains("60秒たつと開始します"));
    }

    #[test]
    fn finish_body_for_winner_and_draw() {
        let mut g = game();
        g.score_a = 10;
        g.winner = Some(crate::logic::general::gauge::Winner::A);
        let body = finish_body(&g);
        assert!(body.starts_with("🏆 チームA の勝ち！"));
        assert!(body.contains("メンバー: <@1> <@2>"));

        let mut g = game();
        g.winner = Some(crate::logic::general::gauge::Winner::Draw);
        assert!(finish_body(&g).starts_with("引き分けです。"));
    }

    #[test]
    fn reveal_body_includes_counter_point() {
        let mut g = game();
        g.round_index = 0; // ラウンド0の攻撃チームは A
        assert_eq!(
            reveal_body(&g, 3, 1),
            "チームA の得点 +3点／相手チームの左右当て +1点\nスコア: A 0点 / B 0点"
        );
        assert_eq!(
            reveal_body(&g, 4, 0),
            "チームA の得点 +4点\nスコア: A 0点 / B 0点"
        );
    }
}
