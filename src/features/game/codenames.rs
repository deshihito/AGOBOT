//! コードネームの Discord 配線。
//! 元: core/game/codenames/cog.py ＋ core/game/codenames/codenames.py
//!
//! Python 版は `/codenames` で専用の募集パネルを出し、
//! 赤/青チーム参加ボタンでチーム分けする（各チーム最初の参加者が
//! リーダー）。開始条件は両チーム2人以上、募集は45秒。
//! 盤面は 5×5 の単語ボタン、リーダーのヒントはモーダル、
//! キーの確認はリーダー本人だけの ephemeral 表示で行う。
//! 終了時は勝ちチーム全員を party_ranking に記録する
//! （cog.py の _record_party_winners と同じ）。
//!
//! TODO(未移植への依存):
//! - 盤面の画像描画は未配線で、単語ボタン＋テキスト表示。
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。

use std::collections::HashMap;
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateMessage, CreateModal, EditMessage, InputTextStyle, Message, ModalInteraction,
};

use crate::features::{Context, Error};
use crate::logic::game::codenames::{
    status_text, CodenamesGame, GuessEvent, KeyKind, Phase, RECRUIT_SECONDS,
};

/// チーム ID（ロジック側の文字列表現）。
const TEAM_RED: &str = "red";
const TEAM_BLUE: &str = "blue";
/// party_ranking のゲーム ID。
pub const GAME_ID: &str = "codenames";

use super::lobby::{prompt_modal, respond_ephemeral};

/// 全体の無操作タイムアウト（配線側の目安）。
const IDLE_SECONDS: u64 = 900;

/// セッション状態（チーム分けとリーダー）。
struct Session {
    red: Vec<u64>,
    blue: Vec<u64>,
    red_leader: u64,
    blue_leader: u64,
    names: HashMap<u64, String>,
}

impl Session {
    fn team_of(&self, uid: u64) -> Option<&'static str> {
        if self.red.contains(&uid) {
            Some(TEAM_RED)
        } else if self.blue.contains(&uid) {
            Some(TEAM_BLUE)
        } else {
            None
        }
    }

    fn is_leader(&self, uid: u64) -> bool {
        uid == self.red_leader || uid == self.blue_leader
    }

    fn members_text(&self) -> String {
        let fmt = |ids: &[u64], leader: u64| -> String {
            if ids.is_empty() {
                return "なし".to_string();
            }
            ids.iter()
                .map(|u| {
                    if *u == leader {
                        format!("<@{u}>（リーダー）")
                    } else {
                        format!("<@{u}>")
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        format!(
            "🔴 赤チーム: {}\n🔵 青チーム: {}",
            fmt(&self.red, self.red_leader),
            fmt(&self.blue, self.blue_leader)
        )
    }
}

/// 募集パネルの本文。
fn recruit_text(session: &Session, seconds_left: u64) -> String {
    format!(
        "各チームのリーダーがヒントを出し、チームが単語を当てます。\n各チーム最初の参加者がリーダーになります。\n{}\n\n残り時間: {seconds_left}秒\n開始条件: 両チーム2人以上",
        session.members_text()
    )
}

/// コードネームの募集と対戦を進行します（元: CodenamesCog.codenames）
#[poise::command(slash_command, rename = "codenames")]
pub async fn codenames(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().codenames_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にコードネームが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx).await;
    ctx.data()
        .codenames_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

fn recruit_components() -> Vec<CreateActionRow> {
    vec![
        CreateActionRow::Buttons(vec![
            CreateButton::new("codenames:join:red")
                .label("🔴 赤チーム参加")
                .style(ButtonStyle::Danger),
            CreateButton::new("codenames:join:blue")
                .label("🔵 青チーム参加")
                .style(ButtonStyle::Primary),
        ]),
        CreateActionRow::Buttons(vec![
            CreateButton::new("codenames:start")
                .label("開始（ホスト）")
                .style(ButtonStyle::Success),
            CreateButton::new("codenames:cancel")
                .label("中止（ホスト）")
                .style(ButtonStyle::Secondary),
        ]),
    ]
}

async fn run_recruit(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let host_id = ctx.author().id.get();
    let mut session = Session {
        red: Vec::new(),
        blue: Vec::new(),
        red_leader: 0,
        blue_leader: 0,
        names: HashMap::new(),
    };
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("コードネーム 参加者募集")
                        .description(recruit_text(&session, RECRUIT_SECONDS)),
                )
                .components(recruit_components()),
        )
        .await?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(RECRUIT_SECONDS);
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let started = loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break session.red.len() >= 2 && session.blue.len() >= 2;
        }
        let next = tokio::time::timeout(remaining, stream.next()).await;
        let Ok(Some(interaction)) = next else {
            break session.red.len() >= 2 && session.blue.len() >= 2;
        };
        let uid = interaction.user.id.get();
        match interaction.data.custom_id.as_str() {
            "codenames:join:red" | "codenames:join:blue" => {
                let red_team = interaction.data.custom_id == "codenames:join:red";
                session.names.insert(uid, interaction.user.name.clone());
                session.red.retain(|u| *u != uid);
                session.blue.retain(|u| *u != uid);
                if red_team {
                    if session.red.is_empty() {
                        session.red_leader = uid;
                    }
                    session.red.push(uid);
                } else {
                    if session.blue.is_empty() {
                        session.blue_leader = uid;
                    }
                    session.blue.push(uid);
                }
                let _ = respond_ephemeral(
                    http,
                    &interaction,
                    if red_team {
                        "🔴 赤チームに参加しました。"
                    } else {
                        "🔵 青チームに参加しました。"
                    },
                )
                .await;
                let left = deadline
                    .saturating_duration_since(tokio::time::Instant::now())
                    .as_secs();
                panel
                    .edit(
                        http,
                        EditMessage::new()
                            .embed(
                                CreateEmbed::new()
                                    .title("コードネーム 参加者募集")
                                    .description(recruit_text(&session, left)),
                            )
                            .components(recruit_components()),
                    )
                    .await?;
            }
            "codenames:start" => {
                if uid != host_id {
                    let _ = respond_ephemeral(http, &interaction, "開始できるのはホストだけです。")
                        .await;
                    continue;
                }
                if session.red.len() < 2 || session.blue.len() < 2 {
                    let _ = respond_ephemeral(
                        http,
                        &interaction,
                        "両チーム2人以上そろうまで開始できません。",
                    )
                    .await;
                    continue;
                }
                let _ = respond_ephemeral(http, &interaction, "ゲームを開始します。").await;
                break true;
            }
            "codenames:cancel" => {
                if uid != host_id {
                    let _ = respond_ephemeral(http, &interaction, "中止できるのはホストだけです。")
                        .await;
                    continue;
                }
                let _ = respond_ephemeral(http, &interaction, "募集を中止しました。").await;
                break false;
            }
            _ => {}
        }
    };
    if !started {
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title("コードネーム 参加者募集")
                            .description("募集を終了しました（開始条件を満たしませんでした）。"),
                    )
                    .components(vec![]),
            )
            .await?;
        return Ok(());
    }
    run_game(ctx, session, panel).await
}

/// ヒント入力モーダル。
fn hint_modal() -> CreateModal {
    CreateModal::new("codenames:hint_modal", "ヒントを出す").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "ヒントの単語", "word")
                .required(true)
                .max_length(30),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "個数（0〜9）", "count")
                .required(true)
                .max_length(1),
        ),
    ])
}

fn board_components(game: &CodenamesGame, session: &Session) -> Vec<CreateActionRow> {
    let mut rows: Vec<CreateActionRow> = Vec::new();
    for r in 0..5 {
        let mut buttons = Vec::new();
        for c in 0..5 {
            let i = r * 5 + c;
            let word = &game.words[i];
            if game.revealed[i] {
                let mark = game.key[i].mark();
                buttons.push(
                    CreateButton::new(format!("codenames:w:{i}"))
                        .label(format!("{mark}{word}"))
                        .style(ButtonStyle::Secondary)
                        .disabled(true),
                );
            } else {
                buttons.push(
                    CreateButton::new(format!("codenames:w:{i}"))
                        .label(word.clone())
                        .style(ButtonStyle::Secondary),
                );
            }
        }
        rows.push(CreateActionRow::Buttons(buttons));
    }
    let mut actions = vec![
        CreateButton::new("codenames:hint")
            .label("ヒントを出す（リーダー）")
            .style(ButtonStyle::Primary)
            .disabled(game.phase != Phase::Hint),
        CreateButton::new("codenames:key")
            .label("キーを見る（リーダー）")
            .style(ButtonStyle::Secondary),
    ];
    if game.phase == Phase::Guess {
        actions.push(
            CreateButton::new("codenames:pass")
                .label("パス")
                .style(ButtonStyle::Secondary),
        );
    }
    let _ = session;
    rows.push(CreateActionRow::Buttons(actions));
    rows
}

/// キーのグリッド（リーダー用）。
pub fn key_text(game: &CodenamesGame) -> String {
    let mut lines: Vec<String> = Vec::new();
    for r in 0..5 {
        let mut cells = Vec::new();
        for c in 0..5 {
            let i = r * 5 + c;
            cells.push(format!("{}{}", game.key[i].mark(), game.words[i]));
        }
        lines.push(cells.join(" "));
    }
    lines.join("\n")
}

async fn run_game(ctx: Context<'_>, session: Session, mut panel: Message) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let mut rng = rand::rngs::StdRng::from_entropy();
    // 先攻は Python 版どおりランダム。
    let first = if rand::random::<bool>() {
        TEAM_RED
    } else {
        TEAM_BLUE
    };
    let mut game = CodenamesGame::new(first, &mut rng);
    let mut note = format!(
        "{} チームの先攻で開始します。リーダーは「キーを見る」で正解を確認できます。",
        if first == TEAM_RED {
            "🔴 赤"
        } else {
            "🔵 青"
        }
    );
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    while game.phase != Phase::Done {
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title("コードネーム")
                            .description(status_text(
                                &game,
                                &format!("<@{}>", session.red_leader),
                                &format!("<@{}>", session.blue_leader),
                                &note,
                            )),
                    )
                    .components(board_components(&game, &session)),
            )
            .await?;
        note = String::new();
        let next = tokio::time::timeout(Duration::from_secs(IDLE_SECONDS), stream.next()).await;
        let Ok(Some(interaction)) = next else {
            panel
                .edit(
                    http,
                    EditMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("コードネーム")
                                .description("長時間操作がなかったため終了しました。"),
                        )
                        .components(vec![]),
                )
                .await?;
            return Ok(());
        };
        let uid = interaction.user.id.get();
        let custom_id = interaction.data.custom_id.clone();
        if let Some(index) = custom_id.strip_prefix("codenames:w:") {
            let Some(index) = index.parse::<usize>().ok() else {
                continue;
            };
            note = handle_guess(http, &interaction, &mut game, &session, index).await;
            continue;
        }
        match custom_id.as_str() {
            "codenames:key" => {
                if !session.is_leader(uid) {
                    let _ = respond_ephemeral(
                        http,
                        &interaction,
                        "キーを見られるのはリーダーだけです。",
                    )
                    .await;
                } else {
                    let _ = respond_ephemeral(http, &interaction, &key_text(&game)).await;
                }
            }
            "codenames:hint" => {
                note = handle_hint(ctx, &interaction, &mut game, &session).await;
            }
            "codenames:pass" => {
                let Some(team) = session.team_of(uid) else {
                    let _ =
                        respond_ephemeral(http, &interaction, "参加者だけが操作できます。").await;
                    continue;
                };
                if session.is_leader(uid) {
                    let _ =
                        respond_ephemeral(http, &interaction, "リーダーはパスできません。").await;
                    continue;
                }
                match game.pass_turn(team) {
                    Ok(()) => {
                        let _ = respond_ephemeral(http, &interaction, "パスしました。").await;
                        note = format!(
                            "{} チームがパスしました。",
                            if team == TEAM_RED {
                                "🔴 赤"
                            } else {
                                "🔵 青"
                            }
                        );
                    }
                    Err(e) => {
                        let _ = respond_ephemeral(http, &interaction, e).await;
                    }
                }
            }
            _ => {}
        }
    }
    // 終了処理。
    panel
        .edit(
            http,
            EditMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("コードネーム")
                        .description(status_text(
                            &game,
                            &format!("<@{}>", session.red_leader),
                            &format!("<@{}>", session.blue_leader),
                            "",
                        )),
                )
                .components(vec![]),
        )
        .await?;
    if let Some(winner) = game.winner.clone() {
        let members: &[u64] = if winner == TEAM_RED {
            &session.red
        } else {
            &session.blue
        };
        // cog.py の _record_party_winners と同じく勝ちチーム全員を記録。
        let guild_id = ctx.guild_id().map(|g| g.get() as i64).unwrap_or(0);
        let month = super::current_month_key();
        {
            let mut ranking = ctx.data().party_ranking.lock().unwrap();
            ranking.register(GAME_ID);
            for uid in members {
                ranking.record_win(guild_id, *uid as i64, GAME_ID, &month);
            }
        }
        channel_id
            .send_message(
                http,
                CreateMessage::new().embed(
                    CreateEmbed::new()
                        .title("コードネーム 終了")
                        .description(format!(
                            "🏆 {} チームの勝ちです！（{}）",
                            if winner == TEAM_RED {
                                "🔴 赤"
                            } else {
                                "🔵 青"
                            },
                            members
                                .iter()
                                .map(|u| format!("<@{u}>"))
                                .collect::<Vec<_>>()
                                .join(" ")
                        )),
                ),
            )
            .await?;
    }
    Ok(())
}

/// 単語ボタンの推測処理。
async fn handle_guess(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    game: &mut CodenamesGame,
    session: &Session,
    index: usize,
) -> String {
    let uid = interaction.user.id.get();
    let Some(team) = session.team_of(uid) else {
        let _ = respond_ephemeral(http, interaction, "参加者だけが操作できます。").await;
        return String::new();
    };
    if session.is_leader(uid) {
        let _ = respond_ephemeral(http, interaction, "リーダーは推測できません。").await;
        return String::new();
    }
    let word = game.words[index].clone();
    match game.guess(team, index) {
        Ok(event) => {
            let _ =
                respond_ephemeral(http, interaction, &format!("「{word}」を選びました。")).await;
            guess_note(game, &event, team, &word)
        }
        Err(e) => {
            let _ = respond_ephemeral(http, interaction, e).await;
            String::new()
        }
    }
}

/// 推測イベントの文面。
pub fn guess_note(game: &CodenamesGame, event: &GuessEvent, team: &str, word: &str) -> String {
    let team_label = if team == TEAM_RED {
        "🔴 赤"
    } else {
        "🔵 青"
    };
    let base = match event.kind {
        KeyKind::Red | KeyKind::Blue if event.kind.as_str() == team => format!(
            "{team_label} チーム: 「{word}」は自チームの単語でした（残り{}回推測可）。",
            game.guesses_left
        ),
        KeyKind::Red | KeyKind::Blue => {
            format!("{team_label} チーム: 「{word}」は相手チームの単語でした。")
        }
        KeyKind::Neutral => format!("{team_label} チーム: 「{word}」は中立でした。"),
        KeyKind::Assassin => format!("{team_label} チーム: 「{word}」は暗殺者でした…"),
    };
    if game.phase == Phase::Done {
        format!("{base}\nゲーム終了です。")
    } else {
        base
    }
}

/// ヒントのモーダル処理。
async fn handle_hint(
    ctx: Context<'_>,
    interaction: &ComponentInteraction,
    game: &mut CodenamesGame,
    session: &Session,
) -> String {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let uid = interaction.user.id.get();
    let Some(team) = session.team_of(uid) else {
        let _ = respond_ephemeral(http, interaction, "参加者だけが操作できます。").await;
        return String::new();
    };
    let leader = if team == TEAM_RED {
        session.red_leader
    } else {
        session.blue_leader
    };
    if uid != leader {
        let _ = respond_ephemeral(http, interaction, "ヒントを出せるのはリーダーだけです。").await;
        return String::new();
    }
    if game.phase != Phase::Hint || game.turn != team {
        let _ = respond_ephemeral(
            http,
            interaction,
            "今はあなたのチームのヒントの番ではありません。",
        )
        .await;
        return String::new();
    }
    let Some(modal) = prompt_modal(
        http,
        &shard,
        interaction,
        hint_modal(),
        "codenames:hint_modal",
        uid,
        Duration::from_secs(120),
    )
    .await
    else {
        return String::new();
    };
    let (word, count) = modal_fields(&modal);
    let Some(count) = count else {
        return "ヒントの個数は0〜9の数字で入力してください。".to_string();
    };
    match game.give_hint(team, &word, count) {
        Ok(()) => format!(
            "{} チームのヒント: 「{}」×{}（{}回まで推測できます）",
            if team == TEAM_RED {
                "🔴 赤"
            } else {
                "🔵 青"
            },
            word,
            count,
            count + 1
        ),
        Err(e) => e.to_string(),
    }
}

/// モーダルの入力を取り出す。
fn modal_fields(modal: &ModalInteraction) -> (String, Option<i64>) {
    let mut word = String::new();
    let mut count = None;
    for row in &modal.data.components {
        for component in &row.components {
            if let serenity::ActionRowComponent::InputText(input) = component {
                match input.custom_id.as_str() {
                    "word" => word = input.value.clone().unwrap_or_default(),
                    "count" => {
                        count = input
                            .value
                            .as_deref()
                            .and_then(|v| v.trim().parse::<i64>().ok())
                    }
                    _ => {}
                }
            }
        }
    }
    (word, count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn recruit_text_format() {
        let session = Session {
            red: vec![1, 2],
            blue: vec![3],
            red_leader: 1,
            blue_leader: 3,
            names: HashMap::new(),
        };
        let text = recruit_text(&session, 45);
        assert!(text.contains("🔴 赤チーム: <@1>（リーダー） <@2>"));
        assert!(text.contains("残り時間: 45秒"));
    }

    #[test]
    fn key_text_grid() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let game = CodenamesGame::new(TEAM_RED, &mut rng);
        let text = key_text(&game);
        assert_eq!(text.lines().count(), 5);
    }

    #[test]
    fn guess_note_own() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let mut game = CodenamesGame::new(TEAM_RED, &mut rng);
        game.give_hint(TEAM_RED, "ほのお", 1).unwrap();
        let index = (0..25)
            .find(|i| game.key[*i] == KeyKind::Red)
            .expect("red card exists");
        let word = game.words[index].clone();
        let event = game.guess(TEAM_RED, index).unwrap();
        let note = guess_note(&game, &event, TEAM_RED, &word);
        assert!(note.contains("自チームの単語でした"));
    }
}
