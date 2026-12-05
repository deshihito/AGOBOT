//! 花札こいこいの Discord 配線。
//! 元: core/game/koikoi/cog.py ＋ core/game/koikoi/koikoi.py
//!
//! Python 版は /game ハブから対人募集（30秒・2人）か CPU 対戦を始める。
//! ここでは `/koikoi` スラッシュコマンドから募集し、2人集まれば対人、
//! 1人だけなら Python 版にもある CPU 対戦（CPU_ID=0）に切り替える。
//! 手札と取り札の選択は本人だけが見える ephemeral セレクトで行い、
//! こいこい判断はパネルのボタンで行う。CPU の手はロジック側の
//! cpu_choose_play / cpu_choose_capture / cpu_decide を使う。
//!
//! TODO(未移植への依存):
//! - 札の画像描画は未配線で、札はテキストラベル表示。
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。
//! - 手番の制限時間と時間切れ時の CPU 代行は Python 版どおり
//!   （TURN_SECONDS=120 秒、_auto_action 相当）。

use std::time::Duration;

use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, EditMessage, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::koikoi::{
    card_label, cpu_choose_capture, cpu_choose_play, cpu_decide, evaluate, Event, KoikoiMatch,
    Phase, CARDS, TOTAL_ROUNDS,
};
use crate::logic::support::messages::recruit_join_prompt;

use super::lobby::{respond_ephemeral, run_lobby, start_ephemeral, LobbyMember};
use super::mentions;

/// 募集時間（Python 版 RECRUIT_SECONDS）。
const RECRUIT_SECONDS: u64 = 30;
/// CPU のユーザー ID（Python 版 CPU_ID）。
const CPU_ID: u64 = 0;
/// 手番の制限時間（Python 版 TURN_SECONDS。過ぎたら CPU が代行）。
const TURN_SECONDS: u64 = 120;
/// ephemeral 操作の制限時間（Python 版 HandView / CaptureSelectView の
/// timeout=55 秒）。
const EPHEMERAL_SECONDS: u64 = 55;

pub fn lobby_note(host_id: u64, members: &[LobbyMember]) -> String {
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    format!(
        "<@{host_id}> さんが募集中です。\n{}\n参加者（{}名）: {}",
        recruit_join_prompt(RECRUIT_SECONDS as i64),
        members.len(),
        mentions(&ids)
    )
}

/// 表示名（CPU は "CPU"、それ以外はメンション）。
fn name_of(uid: u64) -> String {
    if uid == CPU_ID {
        "CPU".to_string()
    } else {
        format!("<@{uid}>")
    }
}

/// 札列のラベル表示。
pub fn cards_text(cards: &[usize]) -> String {
    if cards.is_empty() {
        return "なし".to_string();
    }
    cards
        .iter()
        .map(|c| card_label(*c))
        .collect::<Vec<_>>()
        .join("、")
}

/// 状態本文。
pub fn status_text(game: &KoikoiMatch, note: &str) -> String {
    let mut lines = vec![format!(
        "第{}局（全{}局）／ 山札: {}枚",
        game.round_no,
        TOTAL_ROUNDS,
        game.deck.len()
    )];
    for uid in game.players {
        let (points, yaku) = evaluate(&game.captured[&uid]);
        lines.push(format!(
            "{}: 合計{}点（この局の役 {}点{}）",
            name_of(uid),
            game.scores.get(&uid).copied().unwrap_or(0),
            points,
            if yaku.is_empty() {
                String::new()
            } else {
                format!("／ {}", yaku.join("・"))
            }
        ));
        lines.push(format!("　取り札: {}", cards_text(&game.captured[&uid])));
    }
    lines.push(format!("場札: {}", cards_text(&game.field)));
    if game.phase != Phase::MatchEnd && game.phase != Phase::RoundEnd {
        lines.push(format!("\n{} さんの番です。", name_of(game.current)));
    }
    if !note.is_empty() {
        lines.push(note.to_string());
    }
    lines.join("\n")
}

fn panel_embed(game: &KoikoiMatch, note: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title("花札こいこい")
        .description(status_text(game, note))
}

fn panel_components(game: &KoikoiMatch) -> Vec<CreateActionRow> {
    match game.phase {
        Phase::Play => vec![CreateActionRow::Buttons(vec![CreateButton::new(
            "koikoi:play",
        )
        .label("手札から出す（手番の人）")
        .style(ButtonStyle::Primary)])],
        Phase::Decision => vec![CreateActionRow::Buttons(vec![
            CreateButton::new("koikoi:koikoi")
                .label("こいこい")
                .style(ButtonStyle::Primary),
            CreateButton::new("koikoi:shobu")
                .label("勝負（局を終わる）")
                .style(ButtonStyle::Success),
        ])],
        Phase::RoundEnd => vec![CreateActionRow::Buttons(vec![CreateButton::new(
            "koikoi:next",
        )
        .label("次の局へ")
        .style(ButtonStyle::Primary)])],
        _ => vec![],
    }
}

/// こいこいの募集と対戦を進行します（元: Koikoi.start_recruit）
#[poise::command(slash_command, rename = "koikoi")]
pub async fn koikoi(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx, false, 5).await
}

/// ハブからの開始。対戦モード（CPU対戦か）と難易度はハブの詳細画面で
/// 選んだ値が反映される（Python 版 start_game の引数渡しどおり）。
/// 難易度は Python 版でも start_recruit が受け取るだけで対局には
/// 使われないため、ここでも受け取るだけにする。
pub async fn start_from_hub(ctx: Context<'_>, cpu: bool, _difficulty: i64) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().koikoi_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にこいこいが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = if cpu {
        run_cpu_start(ctx).await
    } else {
        run_recruit(ctx).await
    };
    ctx.data()
        .koikoi_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

/// CPU 対戦モードの即時開始（Python 版 start_recruit の mode="cpu" 分岐）。
/// 募集は行わず、開始者と CPU だけですぐに対局を始める。
async fn run_cpu_start(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let host_id = ctx.author().id.get();
    channel_id
        .send_message(
            http,
            CreateMessage::new().content("こいこいCPU対戦を開始します。"),
        )
        .await?;
    run_game(ctx, vec![host_id, CPU_ID], true, None).await
}

async fn run_recruit(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let host = LobbyMember {
        user_id: ctx.author().id.get(),
        name: ctx.author().name.clone(),
    };
    let host_id = host.user_id;
    let note = move |members: &[LobbyMember]| lobby_note(host_id, members);
    let no_hook = |_: u64| None;
    let (outcome, lobby_msg) = run_lobby(
        http,
        &shard,
        channel_id,
        host,
        "こいこい 参加者募集",
        &note,
        RECRUIT_SECONDS,
        2,
        &no_hook,
    )
    .await?;
    if outcome.cancelled {
        return Ok(());
    }
    let mut players: Vec<u64> = outcome.members.iter().map(|m| m.user_id).collect();
    let cpu_match = players.len() < 2;
    if cpu_match {
        players.push(CPU_ID);
    }
    run_game(ctx, players, cpu_match, Some(lobby_msg)).await
}

async fn run_game(
    ctx: Context<'_>,
    players: Vec<u64>,
    cpu_match: bool,
    lobby_msg: Option<Message>,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let mut rng = rand::rngs::StdRng::from_entropy();
    let mut game = KoikoiMatch::new([players[0], players[1]], &mut rng);
    if let Some(lobby_msg) = lobby_msg {
        let _ = lobby_msg.delete(http).await;
    }
    let start_note = if cpu_match {
        "参加者が1人だったため、CPU対戦を開始します。"
    } else {
        "対戦を開始します。"
    };
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(&game, start_note))
                .components(panel_components(&game)),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut note = String::new();
    // 時間切れ通知（Python 版 session["last_notice"]）。次の手番パネルを
    // 出すタイミングで片付けるため、最新1通だけ保持する。
    let mut timeout_notice: Option<Message> = None;
    while game.phase != Phase::MatchEnd {
        if let Some(old) = timeout_notice.take() {
            let _ = old.delete(http).await;
        }
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(panel_embed(&game, &note))
                    .components(panel_components(&game)),
            )
            .await?;
        match game.phase {
            Phase::RoundEnd => {
                // 次の局へ進む（どちらかがボタンを押すまで待つ）。
                let advanced = wait_next_round(ctx, &mut stream).await;
                if !advanced {
                    break;
                }
                game.start_round(&mut rng);
                note = format!("第{}局を開始します。", game.round_no);
            }
            _ if game.current == CPU_ID => {
                tokio::time::sleep(Duration::from_secs(1)).await;
                note = cpu_turn(&mut game);
            }
            _ => {
                let turn = tokio::time::timeout(
                    Duration::from_secs(TURN_SECONDS),
                    take_turn(ctx, &mut game, &mut stream, &mut rng),
                )
                .await;
                match turn {
                    Ok(text) => note = text,
                    Err(_) => {
                        // Python 版どおり、通知は別メッセージで出し、
                        // 代行結果はパネル側に残す。
                        let current_name = name_of(game.current);
                        note = cpu_turn(&mut game);
                        if let Ok(sent) = channel_id
                            .send_message(
                                http,
                                CreateMessage::new().content(format!(
                                    "{current_name} さんは時間切れのため、自動でプレイしました。"
                                )),
                            )
                            .await
                        {
                            timeout_notice = Some(sent);
                        }
                    }
                }
            }
        }
    }
    finish(ctx, &game, &mut panel).await
}

/// 次の局ボタンを待つ。
async fn wait_next_round(
    ctx: Context<'_>,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
) -> bool {
    let http = ctx.serenity_context();
    // Python 版 KoikoiPanel の timeout（TURN_SECONDS + 30 = 150 秒）。
    let wait = tokio::time::timeout(Duration::from_secs(TURN_SECONDS + 30), async {
        while let Some(interaction) = stream.next().await {
            if interaction.data.custom_id == "koikoi:next" {
                let _ = respond_ephemeral(http, &interaction, "次の局を開始します。").await;
                return true;
            }
            let _ = respond_ephemeral(http, &interaction, "「次の局へ」を押してください。").await;
        }
        false
    })
    .await;
    wait.unwrap_or(false)
}

/// CPU の手番を最後まで進める。
fn cpu_turn(game: &mut KoikoiMatch) -> String {
    let cpu = game.current;
    let mut lines: Vec<String> = Vec::new();
    if game.phase == Phase::Decision {
        // 判断対象の点は現在の取り札の評価点そのもの。
        let (points, _) = evaluate(&game.captured[&cpu]);
        let event = decide_cpu(game, points);
        lines.push(event_text(game, &event));
        return lines.join("\n");
    }
    let card = cpu_choose_play(game, cpu);
    match game.play_hand(cpu, card) {
        Ok(mut event) => {
            lines.push(format!("CPU が {} を出しました。", card_label(card)));
            if let Some(drawn) = event.drawn {
                lines.push(format!("山から {} を引きました。", card_label(drawn)));
            }
            // 取り札の選択が要る場合は CPU が選ぶ。
            while matches!(
                game.phase,
                Phase::ChooseHandCapture | Phase::ChooseDrawCapture
            ) {
                let source = if game.phase == Phase::ChooseHandCapture {
                    event.played
                } else {
                    event.drawn
                };
                let Some(source) = source else { break };
                let candidates = capture_candidates(game, source);
                if candidates.is_empty() {
                    break;
                }
                let pick = cpu_choose_capture(game, cpu, &candidates);
                match game.choose_capture(cpu, pick) {
                    Ok(ev) => {
                        lines.push(format!("CPU が {} を取りました。", card_label(pick)));
                        event = ev;
                        if let Some(drawn) = event.drawn {
                            lines.push(format!("山から {} を引きました。", card_label(drawn)));
                        }
                    }
                    Err(_) => break,
                }
            }
            if game.phase == Phase::Decision {
                let points = event.points.unwrap_or(0);
                let ev = decide_cpu(game, points);
                lines.push(event_text(game, &ev));
            }
        }
        Err(e) => lines.push(e),
    }
    lines.join("\n")
}

/// CPU のこいこい判断。
fn decide_cpu(game: &mut KoikoiMatch, points: i32) -> Event {
    let cpu = game.current;
    let koikoi = cpu_decide(game, cpu, points);
    game.decide(cpu, koikoi).unwrap_or_else(|_| Event {
        played: None,
        drawn: None,
        phase: game.phase,
        points: Some(points),
        yaku: Vec::new(),
        round_result: None,
        next: None,
        koikoi: Some(koikoi),
    })
}

/// 取り札の候補（出した/引いた札と同月の場札）。
pub fn capture_candidates(game: &KoikoiMatch, source: usize) -> Vec<usize> {
    let month = CARDS[source].month;
    game.field
        .iter()
        .copied()
        .filter(|c| CARDS[*c].month == month)
        .collect()
}

/// イベントの文面（役・点数・局結果）。
pub fn event_text(game: &KoikoiMatch, event: &Event) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(koikoi) = event.koikoi {
        lines.push(if koikoi {
            format!("{} は「こいこい」しました。", name_of(game.current))
        } else {
            "勝負しました。".to_string()
        });
    }
    if !event.yaku.is_empty() {
        if let Some(points) = event.points {
            lines.push(format!("役: {}（{}点）", event.yaku.join("・"), points));
        }
    }
    if let Some(result) = &event.round_result {
        match result.winner {
            Some(winner) => lines.push(format!(
                "第{}局は {} が {}点×{}倍＝{}点を取りました。",
                game.round_no,
                name_of(winner),
                result.base_points,
                result.multiplier,
                result.gained
            )),
            None => lines.push(format!("第{}局は流局です。", game.round_no)),
        }
    }
    lines.join("\n")
}

/// 人の手番（出す→取る選択→こいこい判断まで）。
async fn take_turn(
    ctx: Context<'_>,
    game: &mut KoikoiMatch,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    rng: &mut rand::rngs::StdRng,
) -> String {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let _ = rng;
    loop {
        if game.phase == Phase::Decision {
            // こいこい判断はパネルのボタンで受ける。
            let Some(interaction) = stream.next().await else {
                return String::new();
            };
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "koikoi:koikoi" | "koikoi:shobu" => {
                    if uid != game.current {
                        let _ = respond_ephemeral(http, &interaction, "あなたの番ではありません。")
                            .await;
                        continue;
                    }
                    let koikoi = interaction.data.custom_id == "koikoi:koikoi";
                    let _ = respond_ephemeral(
                        http,
                        &interaction,
                        if koikoi {
                            "こいこい！"
                        } else {
                            "勝負！"
                        },
                    )
                    .await;
                    return match game.decide(uid, koikoi) {
                        Ok(event) => event_text(game, &event),
                        Err(e) => e,
                    };
                }
                _ => {
                    let _ = respond_ephemeral(http, &interaction, "こいこい判断中です。").await;
                }
            }
            continue;
        }
        if game.phase != Phase::Play {
            return String::new();
        }
        let Some(interaction) = stream.next().await else {
            return String::new();
        };
        if interaction.data.custom_id != "koikoi:play" {
            continue;
        }
        let uid = interaction.user.id.get();
        if uid != game.current {
            let _ = respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
            continue;
        }
        if let Some(text) = play_flow(http, &shard, &interaction, game).await {
            return text;
        }
    }
}

/// 手札セレクト→（必要なら）取り札セレクトの ephemeral フロー。
async fn play_flow(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    game: &mut KoikoiMatch,
) -> Option<String> {
    let uid = interaction.user.id.get();
    let hand = game.hands.get(&uid).cloned().unwrap_or_default();
    let options: Vec<CreateSelectMenuOption> = hand
        .iter()
        .map(|c| CreateSelectMenuOption::new(card_label(*c), c.to_string()))
        .collect();
    let message = start_ephemeral(
        http,
        interaction,
        "出す札を選んでください。",
        vec![CreateActionRow::SelectMenu(CreateSelectMenu::new(
            "koikoi:card",
            CreateSelectMenuKind::String { options },
        ))],
    )
    .await
    .ok()?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(EPHEMERAL_SECONDS))
            .stream(),
    );
    let mut lines: Vec<String> = Vec::new();
    // 取り札の選択待ちのとき、その対象（出した札 or 引いた札）。
    let mut capture_source: Option<usize> = None;
    while let Some(select) = stream.next().await {
        if select.user.id.get() != uid {
            continue;
        }
        let serenity::ComponentInteractionDataKind::StringSelect { values } = &select.data.kind
        else {
            continue;
        };
        let Some(card) = values.first().and_then(|v| v.parse::<usize>().ok()) else {
            continue;
        };
        if capture_source.is_some() {
            // 取り札の選択。
            match game.choose_capture(uid, card) {
                Ok(event) => {
                    lines.push(format!("{} を取りました。", card_label(card)));
                    if let Some(drawn) = event.drawn {
                        lines.push(format!("山から {} を引きました。", card_label(drawn)));
                    }
                    if game.phase == Phase::ChooseDrawCapture {
                        capture_source = event.drawn;
                        let _ = select
                            .create_response(
                                http,
                                CreateInteractionResponse::UpdateMessage(capture_prompt(
                                    game,
                                    capture_source.unwrap_or(0),
                                )),
                            )
                            .await;
                        continue;
                    }
                    let _ = select
                        .create_response(
                            http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .content(lines.join("\n"))
                                    .components(vec![]),
                            ),
                        )
                        .await;
                    return Some(lines.join("\n"));
                }
                Err(e) => {
                    let _ = respond_ephemeral(http, &select, &e).await;
                    return None;
                }
            }
        }
        match game.play_hand(uid, card) {
            Ok(event) => {
                lines.push(format!("<@{uid}> が {} を出しました。", card_label(card)));
                if let Some(drawn) = event.drawn {
                    lines.push(format!("山から {} を引きました。", card_label(drawn)));
                }
                if game.phase == Phase::ChooseHandCapture {
                    capture_source = Some(card);
                    let _ = select
                        .create_response(
                            http,
                            CreateInteractionResponse::UpdateMessage(capture_prompt(game, card)),
                        )
                        .await;
                    continue;
                }
                if game.phase == Phase::ChooseDrawCapture {
                    capture_source = event.drawn;
                    let _ = select
                        .create_response(
                            http,
                            CreateInteractionResponse::UpdateMessage(capture_prompt(
                                game,
                                capture_source.unwrap_or(0),
                            )),
                        )
                        .await;
                    continue;
                }
                let _ = select
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content(lines.join("\n"))
                                .components(vec![]),
                        ),
                    )
                    .await;
                return Some(lines.join("\n"));
            }
            Err(e) => {
                let _ = respond_ephemeral(http, &select, &e).await;
                return None;
            }
        }
    }
    // 時間切れで取り札の選択待ちだった場合は CPU の選び方で自動決定する。
    if let Some(source) = capture_source {
        let candidates = capture_candidates(game, source);
        if !candidates.is_empty() {
            let pick = cpu_choose_capture(game, uid, &candidates);
            if game.choose_capture(uid, pick).is_ok() {
                lines.push(format!(
                    "時間切れのため {} を取りました。",
                    card_label(pick)
                ));
                return Some(lines.join("\n"));
            }
        }
    }
    None
}

/// 取り札セレクトへの差し替えメッセージ。
fn capture_prompt(game: &KoikoiMatch, source: usize) -> CreateInteractionResponseMessage {
    let candidates = capture_candidates(game, source);
    let options: Vec<CreateSelectMenuOption> = candidates
        .iter()
        .map(|c| CreateSelectMenuOption::new(card_label(*c), c.to_string()))
        .collect();
    CreateInteractionResponseMessage::new()
        .content(format!(
            "{} と同じ月の場札が2枚あります。取る札を選んでください。",
            card_label(source)
        ))
        .components(vec![CreateActionRow::SelectMenu(CreateSelectMenu::new(
            "koikoi:capture",
            CreateSelectMenuKind::String { options },
        ))])
}

async fn finish(ctx: Context<'_>, game: &KoikoiMatch, panel: &mut Message) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    panel
        .edit(
            http,
            EditMessage::new()
                .embed(panel_embed(game, ""))
                .components(vec![]),
        )
        .await?;
    let scores: Vec<String> = game
        .players
        .iter()
        .map(|uid| {
            format!(
                "{}: {}点",
                name_of(*uid),
                game.scores.get(uid).copied().unwrap_or(0)
            )
        })
        .collect();
    let result = match game.match_winner {
        Some(winner) => format!("🏆 {} の勝ちです！", name_of(winner)),
        None => "引き分けです。".to_string(),
    };
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("こいこい 終了")
                    .description(format!("{}\n{}", scores.join("\n"), result)),
            ),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn lobby_note_format() {
        let members = vec![LobbyMember {
            user_id: 1,
            name: "host".into(),
        }];
        assert!(lobby_note(1, &members).contains("参加者（1名）: <@1>"));
    }

    #[test]
    fn status_and_cpu_turn() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(21);
        let mut game = KoikoiMatch::new([10, CPU_ID], &mut rng);
        let text = status_text(&game, "");
        assert!(text.contains("第1局（全3局）"));
        assert!(text.contains("場札: "));
        // CPU の番が来たら手が進む（手札が減るか局が進む）。
        game.current = CPU_ID;
        let before = game.hands[&CPU_ID].len();
        let note = cpu_turn(&mut game);
        assert!(!note.is_empty());
        assert!(game.hands[&CPU_ID].len() < before || game.round_over);
    }

    #[test]
    fn capture_candidates_by_month() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(21);
        let game = KoikoiMatch::new([10, 20], &mut rng);
        let source = game.field[0];
        let candidates = capture_candidates(&game, source);
        assert!(candidates
            .iter()
            .all(|c| CARDS[*c].month == CARDS[source].month));
    }
}
