//! にょっきゲームの Discord 配線。
//! 元: core/game/nyokki/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、CPU 追加ボタン
//! つきの自前ロビー（60秒・2〜8人、CPU追加可）で集まった参加者で始める。
//! ここでは `/nyokki` スラッシュコマンドから同じ形のロビーを行う。
//! 宣言はボタンではなくチャット発言で受け付ける（main.rs の Message
//! イベントから handle_message が呼ばれ、Data の共有セッションへ
//! logic の declare を適用し、イベントキューへ積む）。
//! 進行ドライバは 0.25 秒ポーリングで CPU 宣言・tick・キュー済み
//! イベントの反映（リアクション・通知・パネル更新）を行う。
//!
//! TODO(未移植への依存):
//! - CPU の仮ユーザー ID は Python 版が負数（-1001, ...）を使うのに
//!   対し、Rust の u64 では u64::MAX - n を使う（表示は CPU1, CPU2… で同一）。
//! - パネルは Components V2 の代替として Embed で送る。
//! - Python 版は勝敗を party_ranking に記録しない（本ゲームは記録対象外）。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, EditMessage, Message,
    ReactionType,
};

use crate::features::{Context, Data, Error};
use crate::logic::game::nyokki::{
    parse_declaration, NyokkiEvent, NyokkiSession, MAX_PLAYERS, MAX_ROUNDS, MIN_PLAYERS,
    WINDOW_SECONDS,
};

use super::lobby::{respond_ephemeral, LobbyMember};

pub const GAME_ID: &str = "nyokki";
const RECRUIT_SECONDS: u64 = 60;
const POLL_MS: u64 = 250;
const ROUND_NOTICE_SECONDS: u64 = 4;
const CHANT: &str = "たけのこ、たけのこ、ニョッキッキ！";
const REACTION_FIRST: &str = "🌱";
const REACTION_COLLISION: &str = "💥";
const REACTION_WRONG: &str = "❌";

/// CPU の仮ユーザー ID（Python 版 CPU_ID_BASE=-1000 の u64 版）。
pub fn cpu_id(index: usize) -> u64 {
    u64::MAX - index as u64
}

/// 1チャンネル分の対戦状態（元: _Match）。
pub struct NyokkiMatch {
    pub session: NyokkiSession,
    /// CPU の仮 ID（追加順。表示名 CPU{i+1} の対応）。
    pub cpu_ids: Vec<u64>,
    /// 発言宣言で生じたイベント（ドライバが反映する）。
    pub queued: Vec<(NyokkiEvent, Option<Message>)>,
    /// パネル更新が必要（発言宣言の反映で立つ）。
    pub needs_refresh: bool,
    /// 最初の宣言のメッセージ（カブり時の 💥 用）。
    pub pending_message: Option<Message>,
    pub forced_end: bool,
    pub eliminated_now: Vec<u64>,
    pub over: bool,
}

impl NyokkiMatch {
    /// 表示ラベル（元: _label）。
    pub fn label(&self, user_id: u64) -> String {
        if self.session.is_cpu(user_id) {
            let index = self.cpu_ids.iter().position(|c| *c == user_id).unwrap_or(0);
            format!("🤖 CPU{}", index + 1)
        } else {
            format!("<@{user_id}>")
        }
    }

    /// 状態行（元: _state_lines）。
    pub fn state_lines(&self) -> Vec<String> {
        let session = &self.session;
        let mut lines = Vec::new();
        for uid in &session.active {
            let label = self.label(*uid);
            let outs = session.outs.get(uid).copied().unwrap_or(0);
            let outs_text = if outs > 0 {
                format!("（アウト{outs}）")
            } else {
                String::new()
            };
            if session.escaped.contains(uid) {
                lines.push(format!("✅ {label} — 勝ち抜け{outs_text}"));
            } else if session.round_out.contains(uid) {
                lines.push(format!("❌ {label} — ラウンド退場{outs_text}"));
            } else {
                lines.push(format!("🌱 {label}{outs_text}"));
            }
        }
        for uid in &session.players {
            if session.eliminated.contains(uid) && !session.active.contains(uid) {
                lines.push(format!("💀 {} — 脱落", self.label(*uid)));
            }
        }
        lines
    }

    /// ラウンドパネル本文（元: _round_panel）。
    pub fn round_panel_body(&self, opening: bool) -> String {
        let session = &self.session;
        let mut lines = Vec::new();
        if opening {
            lines.push(format!("**{CHANT}**"));
        }
        if let Some((uid, _)) = session.pending {
            lines.push(format!(
                "⏳ {} が {}ニョッキ！ カブり判定中…",
                self.label(uid),
                session.target
            ));
        } else {
            let extend = if session.extended {
                "（延長中）"
            } else {
                ""
            };
            lines.push(format!(
                "次の番号: **{}ニョッキ！**（{}秒以内にチャットで宣言）{extend}",
                session.target, WINDOW_SECONDS as i64
            ));
        }
        lines.extend(self.state_lines());
        lines.join("\n")
    }
}

/// にょっきゲームを始めます（元: Nyokki.start_recruit）
#[poise::command(slash_command, rename = "nyokki")]
pub async fn nyokki(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    if !super::party::try_begin(ctx.data(), channel_id, GAME_ID) {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルではすでににょっきゲームが開催中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_lobby_and_match(ctx).await;
    ctx.data()
        .nyokki_matches
        .lock()
        .unwrap()
        .remove(&channel_id);
    super::party::finish(ctx.data(), channel_id, GAME_ID);
    result
}

/// ロビー（CPU 追加ボタンつき）→対戦。
async fn run_lobby_and_match(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let host = LobbyMember {
        user_id: ctx.author().id.get(),
        name: ctx.author().name.clone(),
    };
    let host_id = host.user_id;
    let mut players: Vec<LobbyMember> = vec![host];
    let mut cpu_count = 0usize;
    let body_of = |players: &[LobbyMember], cpu_count: usize| -> String {
        let mut entries: Vec<String> = players
            .iter()
            .map(|m| {
                format!(
                    "<@{}>{}",
                    m.user_id,
                    if m.user_id == host_id {
                        "（ホスト）"
                    } else {
                        ""
                    }
                )
            })
            .collect();
        for i in 0..cpu_count {
            entries.push(format!("🤖 CPU{}", i + 1));
        }
        format!(
            "宣言はボタンではなく、このチャンネルで「1ニョッキ！」のように実際に発言して行います（{MIN_PLAYERS}〜{MAX_PLAYERS}人、CPU追加可）。\nホストが「開始する」を押すか、{RECRUIT_SECONDS}秒たつと開始します。\n参加者（{}人）: {}",
            players.len() + cpu_count,
            entries.join("、")
        )
    };
    let components = vec![CreateActionRow::Buttons(vec![
        CreateButton::new("nyokki:join")
            .label("参加する")
            .style(ButtonStyle::Success),
        CreateButton::new("nyokki:cpu")
            .label("CPUを追加（ホスト）")
            .style(ButtonStyle::Secondary),
        CreateButton::new("nyokki:start")
            .label("開始する（ホスト）")
            .style(ButtonStyle::Primary),
    ])];
    let lobby_msg = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("🌱 にょっきゲーム 参加者募集")
                        .description(body_of(&players, cpu_count)),
                )
                .components(components.clone()),
        )
        .await?;
    {
        let mut stream = Box::pin(
            lobby_msg
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(RECRUIT_SECONDS))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "nyokki:join" => {
                    if players.iter().any(|m| m.user_id == uid) {
                        respond_ephemeral(http, &interaction, "すでに参加しています。").await?;
                    } else if players.len() + cpu_count >= MAX_PLAYERS {
                        respond_ephemeral(http, &interaction, "満員です。").await?;
                    } else {
                        players.push(LobbyMember {
                            user_id: uid,
                            name: interaction.user.name.clone(),
                        });
                        interaction
                            .create_response(
                                http,
                                serenity::CreateInteractionResponse::UpdateMessage(
                                    serenity::CreateInteractionResponseMessage::new()
                                        .embed(
                                            CreateEmbed::new()
                                                .title("🌱 にょっきゲーム 参加者募集")
                                                .description(body_of(&players, cpu_count)),
                                        )
                                        .components(components.clone()),
                                ),
                            )
                            .await?;
                    }
                }
                "nyokki:cpu" => {
                    if uid != host_id {
                        respond_ephemeral(
                            http,
                            &interaction,
                            "CPUを追加できるのはホストだけです。",
                        )
                        .await?;
                    } else if players.len() + cpu_count >= MAX_PLAYERS {
                        respond_ephemeral(http, &interaction, "満員です。").await?;
                    } else {
                        cpu_count += 1;
                        interaction
                            .create_response(
                                http,
                                serenity::CreateInteractionResponse::UpdateMessage(
                                    serenity::CreateInteractionResponseMessage::new()
                                        .embed(
                                            CreateEmbed::new()
                                                .title("🌱 にょっきゲーム 参加者募集")
                                                .description(body_of(&players, cpu_count)),
                                        )
                                        .components(components.clone()),
                                ),
                            )
                            .await?;
                    }
                }
                "nyokki:start" => {
                    if uid != host_id {
                        respond_ephemeral(http, &interaction, "開始できるのはホストだけです。")
                            .await?;
                    } else if players.len() + cpu_count < MIN_PLAYERS {
                        respond_ephemeral(
                            http,
                            &interaction,
                            &format!("人数不足（{MIN_PLAYERS}名以上必要）です。"),
                        )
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
    let _ = lobby_msg.delete(http).await;

    let cpu_ids: Vec<u64> = (0..cpu_count).map(cpu_id).collect();
    let mut everyone: Vec<u64> = players.iter().map(|m| m.user_id).collect();
    everyone.extend(cpu_ids.iter().cloned());
    if everyone.len() < MIN_PLAYERS {
        channel_id
            .send_message(
                http,
                CreateMessage::new().embed(
                    CreateEmbed::new()
                        .title("🌱 にょっきゲーム")
                        .description(format!(
                            "参加者が{MIN_PLAYERS}人集まらなかったため、開始できませんでした。"
                        )),
                ),
            )
            .await?;
        return Ok(());
    }
    let session = NyokkiSession::new(&everyone, &cpu_ids);
    let shared = Arc::new(Mutex::new(NyokkiMatch {
        session,
        cpu_ids,
        queued: Vec::new(),
        needs_refresh: false,
        pending_message: None,
        forced_end: false,
        eliminated_now: Vec::new(),
        over: false,
    }));
    ctx.data()
        .nyokki_matches
        .lock()
        .unwrap()
        .insert(channel_id.get(), shared.clone());
    run_match(ctx, &shared).await
}

/// 対戦の進行（元: _run_match）。
async fn run_match(ctx: Context<'_>, shared: &Arc<Mutex<NyokkiMatch>>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let mut rng = rand::rngs::StdRng::from_entropy();
    let mut panel: Option<Message> = None;
    loop {
        {
            let mut m = shared.lock().unwrap();
            if m.session.finished {
                break;
            }
            m.forced_end = false;
            m.eliminated_now = Vec::new();
            m.pending_message = None;
            let now = ctx.data().monotonic_now();
            m.session.start_round(now, &mut rng);
        }
        // ラウンドパネルを出す（前のは消す。元: game_panels.replace）
        if let Some(old) = panel.take() {
            let _ = old.delete(http).await;
        }
        let panel_title_text = panel_title(shared);
        let panel_body = shared.lock().unwrap().round_panel_body(true);
        panel = Some(
            channel_id
                .send_message(
                    http,
                    CreateMessage::new().embed(
                        CreateEmbed::new()
                            .title(panel_title_text)
                            .description(panel_body),
                    ),
                )
                .await?,
        );
        // ラウンド内ループ（0.25秒ポーリング）
        loop {
            tokio::time::sleep(Duration::from_millis(POLL_MS)).await;
            // CPU 宣言（発言を出してから declare する。元: _cpu_declare）
            let due: Vec<u64> = {
                let mut m = shared.lock().unwrap();
                let now = ctx.data().monotonic_now();
                m.session.due_cpu(now)
            };
            for uid in due {
                let (number, label) = {
                    let m = shared.lock().unwrap();
                    (m.session.cpu_number(&mut rng), m.label(uid))
                };
                let cpu_msg = channel_id
                    .send_message(
                        http,
                        CreateMessage::new().content(format!(
                            "🤖 **{}**: {number}ニョッキ！",
                            label.trim_start_matches("🤖 ")
                        )),
                    )
                    .await?;
                let mut reactions: Vec<(Message, ReactionType)> = Vec::new();
                let mut notices: Vec<String> = Vec::new();
                {
                    let mut m = shared.lock().unwrap();
                    let now = ctx.data().monotonic_now();
                    let events = m.session.declare(uid, number, now, &mut rng);
                    collect_reactions(&m, &events, &cpu_msg, &mut reactions);
                    let (refresh, mut msgs) = apply_events(&mut m, &events, Some(cpu_msg.clone()));
                    notices.append(&mut msgs);
                    if refresh {
                        m.needs_refresh = true;
                    }
                }
                for (target, reaction) in reactions {
                    let _ = target.react(http, reaction).await;
                }
                for notice in notices {
                    channel_id
                        .send_message(http, CreateMessage::new().content(notice))
                        .await?;
                }
            }
            // tick とパネル更新判定
            let mut tick_notices: Vec<String> = Vec::new();
            let (round_over, refresh) = {
                let mut m = shared.lock().unwrap();
                let now = ctx.data().monotonic_now();
                let events = m.session.tick(now, &mut rng);
                if !events.is_empty() {
                    let (r, mut msgs) = apply_events(&mut m, &events, None);
                    tick_notices.append(&mut msgs);
                    if r {
                        m.needs_refresh = true;
                    }
                }
                let refresh = m.needs_refresh && !m.session.round_over;
                if refresh {
                    m.needs_refresh = false;
                }
                (m.session.round_over, refresh)
            };
            for notice in tick_notices {
                channel_id
                    .send_message(http, CreateMessage::new().content(notice))
                    .await?;
            }
            if refresh {
                if let Some(p) = panel.as_mut() {
                    let body = shared.lock().unwrap().round_panel_body(false);
                    p.edit(
                        http,
                        EditMessage::new().embed(
                            CreateEmbed::new()
                                .title(panel_title(shared))
                                .description(body),
                        ),
                    )
                    .await?;
                }
            }
            if round_over {
                break;
            }
        }
        // ラウンド結果
        panel = show_round_result(ctx, panel.take(), shared).await?;
        let finished = shared.lock().unwrap().session.finished;
        if !finished {
            tokio::time::sleep(Duration::from_secs(ROUND_NOTICE_SECONDS)).await;
        }
    }
    {
        let mut m = shared.lock().unwrap();
        m.over = true;
    }
    if let Some(p) = panel.take() {
        let _ = p.delete(http).await;
    }
    // 最終結果
    let body = {
        let m = shared.lock().unwrap();
        let medals = ["🥇", "🥈", "🥉"];
        let mut lines: Vec<String> = m
            .session
            .result_rows()
            .iter()
            .enumerate()
            .map(|(i, (uid, outs, eliminated))| {
                let mark = medals.get(i).copied().unwrap_or("");
                let mark = if mark.is_empty() {
                    format!("{}.", i + 1)
                } else {
                    mark.to_string()
                };
                let state = if *eliminated {
                    "脱落".to_string()
                } else {
                    format!("アウト{outs}")
                };
                format!("{mark} {} — {state}", m.label(*uid))
            })
            .collect();
        let head = if m.session.draw {
            "🤝 引き分けです（勝者はいません）".to_string()
        } else {
            let champs = m
                .session
                .champions
                .iter()
                .map(|uid| m.label(*uid))
                .collect::<Vec<_>>()
                .join("、");
            format!("🏆 優勝: {champs}")
        };
        lines.insert(0, head);
        lines.join("\n")
    };
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("🌱 にょっきゲーム 最終結果")
                    .description(body),
            ),
        )
        .await?;
    Ok(())
}

fn panel_title(shared: &Arc<Mutex<NyokkiMatch>>) -> String {
    let m = shared.lock().unwrap();
    format!(
        "🌱 にょっきゲーム 第{}ラウンド / {MAX_ROUNDS}",
        m.session.round_no
    )
}

/// ラウンド結果パネル（元: _show_round_result）。
async fn show_round_result(
    ctx: Context<'_>,
    old: Option<Message>,
    shared: &Arc<Mutex<NyokkiMatch>>,
) -> Result<Option<Message>, Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    if let Some(old) = old {
        let _ = old.delete(http).await;
    }
    let (title, body) = {
        let m = shared.lock().unwrap();
        let session = &m.session;
        let mut lines = Vec::new();
        if m.forced_end {
            lines.push("宣言が無かったため、このラウンドはここで終了します。".to_string());
        }
        let escaped: Vec<u64> = session
            .active
            .iter()
            .cloned()
            .filter(|uid| session.escaped.contains(uid))
            .collect();
        if !escaped.is_empty() {
            lines.push(format!(
                "勝ち抜け: {}",
                escaped
                    .iter()
                    .map(|uid| m.label(*uid))
                    .collect::<Vec<_>>()
                    .join("、")
            ));
        }
        let outed: Vec<u64> = session
            .active
            .iter()
            .cloned()
            .filter(|uid| session.round_out.contains(uid))
            .collect();
        if !outed.is_empty() {
            lines.push(format!(
                "アウト: {}",
                outed
                    .iter()
                    .map(|uid| format!(
                        "{}（{}つ）",
                        m.label(*uid),
                        session.outs.get(uid).copied().unwrap_or(0)
                    ))
                    .collect::<Vec<_>>()
                    .join("、")
            ));
        }
        if !m.eliminated_now.is_empty() {
            lines.push(format!(
                "💀 脱落: {}",
                m.eliminated_now
                    .iter()
                    .map(|uid| m.label(*uid))
                    .collect::<Vec<_>>()
                    .join("、")
            ));
        }
        if !session.finished {
            let alive = session
                .players
                .iter()
                .filter(|uid| !session.eliminated.contains(uid))
                .count();
            lines.push(format!(
                "残り{alive}人で第{}ラウンドへ進みます。",
                session.round_no + 1
            ));
        }
        (
            format!("第{}ラウンドの結果", session.round_no),
            if lines.is_empty() {
                "（記録なし）".to_string()
            } else {
                lines.join("\n")
            },
        )
    };
    let msg = channel_id
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().title(title).description(body)),
        )
        .await?;
    Ok(Some(msg))
}

/// イベント列に対するリアクションを集める（元: _apply_events の _react 部分）。
/// apply_events の前に呼ぶ（カブり時は保留中の最初の宣言にも 💥 を付ける）。
fn collect_reactions(
    m: &NyokkiMatch,
    events: &[NyokkiEvent],
    source: &Message,
    out: &mut Vec<(Message, ReactionType)>,
) {
    for event in events {
        match event {
            NyokkiEvent::First { .. } => {
                out.push((
                    source.clone(),
                    ReactionType::Unicode(REACTION_FIRST.to_string()),
                ));
            }
            NyokkiEvent::Collision { .. } => {
                out.push((
                    source.clone(),
                    ReactionType::Unicode(REACTION_COLLISION.to_string()),
                ));
                if let Some(pending) = &m.pending_message {
                    out.push((
                        pending.clone(),
                        ReactionType::Unicode(REACTION_COLLISION.to_string()),
                    ));
                }
            }
            NyokkiEvent::WrongNumber { .. } => {
                out.push((
                    source.clone(),
                    ReactionType::Unicode(REACTION_WRONG.to_string()),
                ));
            }
            _ => {}
        }
    }
}

/// イベントの反映（元: _apply_events）。(パネル更新が要るか, 通知文) を返す。
fn apply_events(
    m: &mut NyokkiMatch,
    events: &[NyokkiEvent],
    source: Option<Message>,
) -> (bool, Vec<String>) {
    let mut refresh = false;
    let mut notices = Vec::new();
    for event in events {
        match event {
            NyokkiEvent::First { .. } => {
                refresh = true;
                m.pending_message = source.clone();
            }
            NyokkiEvent::Escape { .. } => {
                refresh = true;
                m.pending_message = None;
            }
            NyokkiEvent::Collision { users, number } => {
                refresh = true;
                m.pending_message = None;
                let names = users
                    .iter()
                    .map(|uid| m.label(*uid))
                    .collect::<Vec<_>>()
                    .join(" と ");
                notices.push(format!(
                    "💥 カブり！ {names} が同時に {number}ニョッキ！ 両者とも1アウトで、このラウンドは終了です。"
                ));
            }
            NyokkiEvent::WrongNumber {
                user,
                number,
                target,
            } => {
                refresh = true;
                notices.push(format!(
                    "❌ {} の {number}ニョッキ は番号違い（対象は {target}ニョッキ）。1アウトで、このラウンドは退場です。",
                    m.label(*user)
                ));
            }
            NyokkiEvent::Extended { .. } => {
                refresh = true;
            }
            NyokkiEvent::ForcedEnd { .. } => {
                m.forced_end = true;
            }
            NyokkiEvent::RoundEnd { eliminated, .. } => {
                m.eliminated_now = eliminated.clone();
            }
            NyokkiEvent::LastOneOut { .. } => {
                refresh = true;
            }
            NyokkiEvent::MatchEnd { .. } => {}
        }
    }
    (refresh, notices)
}

/// チャット宣言の受付（元: Nyokki.on_message）。
/// main.rs の Message イベントから呼ばれる。
pub async fn handle_message(
    ctx: &serenity::Context,
    msg: &Message,
    data: &Data,
) -> Result<(), Error> {
    let Some(number) = parse_declaration(&msg.content) else {
        return Ok(());
    };
    let shared = {
        let matches = data.nyokki_matches.lock().unwrap();
        matches.get(&msg.channel_id.get()).cloned()
    };
    let Some(shared) = shared else {
        return Ok(());
    };
    let mut rng = rand::rngs::StdRng::from_entropy();
    let now = data.monotonic_now();
    let mut reactions: Vec<(Message, ReactionType)> = Vec::new();
    let mut notices: Vec<String> = Vec::new();
    {
        let mut m = shared.lock().unwrap();
        if m.over {
            return Ok(());
        }
        let events = m
            .session
            .declare(msg.author.id.get(), number, now, &mut rng);
        collect_reactions(&m, &events, msg, &mut reactions);
        let (refresh, mut msgs) = apply_events(&mut m, &events, Some(msg.clone()));
        notices.append(&mut msgs);
        if refresh {
            m.needs_refresh = true;
        }
    }
    for (target, reaction) in reactions {
        let _ = target.react(ctx, reaction).await;
    }
    for notice in notices {
        let _ = msg
            .channel_id
            .send_message(ctx, CreateMessage::new().content(notice))
            .await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_labels() {
        let ids = [cpu_id(0), cpu_id(1)];
        let session = NyokkiSession::new(&[10, ids[0], ids[1]], &ids);
        let m = NyokkiMatch {
            session,
            cpu_ids: ids.to_vec(),
            queued: Vec::new(),
            needs_refresh: false,
            pending_message: None,
            forced_end: false,
            eliminated_now: Vec::new(),
            over: false,
        };
        assert_eq!(m.label(10), "<@10>");
        assert_eq!(m.label(ids[0]), "🤖 CPU1");
        assert_eq!(m.label(ids[1]), "🤖 CPU2");
    }
}
