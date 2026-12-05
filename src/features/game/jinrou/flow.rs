//! 人狼の進行（設定 → 募集 → 対局ループ → 再戦）。
//! 元: core/game/jinrou/lifecycle.py（open_setup / start_recruit）/
//! views.py（SetupView / AdvancedSetupView / RecruitView /
//! NightActionView / ActionSelectView / PublicVoteView /
//! ChairmanVoteView / ReplayView）/ gameloop.py（_start_game_loop /
//! run_discussion / run_night_phase / process_night_results /
//! check_victory）/ results.py（run_voting_phase /
//! run_chairman_vote_phase / _execute_player）/ jinrou_review.py
//!
//! 差分メモ:
//! - パネルは Components V2 でなく Embed＋ボタン/セレクト（AGOBOT の既定）。
//! - 原本のフェーズパネルは game_panels.replace で差し替わる（旧パネルが
//!   消える）。ここではフェーズ終了時にパネルメッセージを削除して近似。
//! - 夜アクションの対象セレクトは、本人の ephemeral に出したあと別タスクで
//!   待つ（原本の ActionSelectView と同じく、確定はセレクト時点の検証で
//!   行う）。夜フェーズの時計はその間も進む。
//! - 強制終了が投票・夜の最中に来た場合は、そのフェーズの確定処理に入らず
//!   終了処理へ進む（原本は集計まで進むことがある）。
//! - 実況ログの順序は原本に合わせたが、夜の役職ログは参加順で安定させる
//!   （原本は dict の挿入順＝クリック順）。
//! - グローバル対局（バッチ BY）: 単一の共有セッションを
//!   Data.jinrou_global に保持し、送信は参加全チャンネルへ配信する
//!   （元: GlobalChannelProxy）。パネルは全チャンネルにコピーを置き、
//!   操作は全コピーから集める。発言中継は mod.rs の Webhook 中継。
//!   原本との差分: 再戦ボタンは発信チャンネルのコピーでのみ待つ
//!   （原本は全コピーの View が同じコールバックを受ける）。
//! - スナップショット復旧（バッチ BY）: フェーズ境界で snapshot.rs が
//!   game_restore へ保存し、起動時に restore_session が再開パネルを
//!   送って resume_loop を回す（元: gameloop.restore_jinrou_sessions）。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, EditMessage, Message,
};

use crate::features::{Context, Data, Error};
use crate::logic::game::jinrou as logic;

use super::ai_fill;
use super::autoplay;
use super::snapshot;
use super::{
    jinrou_deps, record_team_result, record_team_result_ai, send_dm, JinrouDeps, JinrouSession,
    ReviewEntry, GAME_ID,
};
use crate::features::game::board;
use crate::features::game::party;
use crate::logic::game::jinrou::night as night_consts;

// ---------------------------------------------------------------------------
// 共通部品
// ---------------------------------------------------------------------------

/// 進行一式の共有参照。
/// Data 本体でなく JinrouDeps（Arc の束）を持つので、復旧タスクが
/// 所有権を持って組み立てられる（from_parts）。
pub struct Run<'a> {
    http: &'a serenity::Context,
    shard: serenity::ShardMessenger,
    deps: JinrouDeps,
    channel_id: serenity::ChannelId,
    guild_id: u64,
    session: Arc<JinrouSession>,
    rng: Mutex<rand::rngs::StdRng>,
}

impl<'a> Run<'a> {
    fn new(ctx: Context<'a>, session: Arc<JinrouSession>, guild_id: u64) -> Self {
        Self::from_parts(
            ctx.serenity_context(),
            jinrou_deps(ctx.data()),
            ctx.channel_id(),
            guild_id,
            session,
        )
    }

    /// poise の Context を介さず組み立てる（復旧タスク用）。
    pub fn from_parts(
        http: &'a serenity::Context,
        deps: JinrouDeps,
        channel_id: serenity::ChannelId,
        guild_id: u64,
        session: Arc<JinrouSession>,
    ) -> Self {
        Self {
            http,
            shard: http.shard.clone(),
            deps,
            channel_id,
            guild_id,
            session,
            rng: Mutex::new(
                rand::rngs::StdRng::from_rng(&mut rand::thread_rng()).expect("StdRng seed"),
            ),
        }
    }

    fn with_rng<R>(&self, f: impl FnOnce(&mut rand::rngs::StdRng) -> R) -> R {
        let mut rng = self.rng.lock().expect("jinrou rng lock");
        f(&mut rng)
    }

    fn name(&self, user_id: u64) -> String {
        self.session.name_of(user_id)
    }

    /// 配信先チャンネル（元: GlobalChannelProxy。グローバル対局では
    /// 参加全チャンネル、ローカル対局では発信チャンネルのみ）。
    fn broadcast_channels(&self) -> Vec<serenity::ChannelId> {
        if self.session.with_game(|g| g.is_global) {
            let channels = self.session.channels.lock().unwrap().clone();
            if !channels.is_empty() {
                return channels
                    .iter()
                    .map(|&c| serenity::ChannelId::new(c))
                    .collect();
            }
        }
        vec![self.channel_id]
    }

    /// 全配信先へ送り、発信チャンネルの Message を返す
    /// （元: GlobalChannelProxy.send。発信以外への失敗は無視する）。
    async fn send_builder(&self, builder: CreateMessage) -> Result<Message, Error> {
        let channels = self.broadcast_channels();
        let mut origin = None;
        for (index, channel) in channels.iter().enumerate() {
            match channel.send_message(self.http, builder.clone()).await {
                Ok(message) => {
                    if index == 0 {
                        origin = Some(message);
                    }
                }
                Err(error) => {
                    if index == 0 {
                        return Err(error.into());
                    }
                }
            }
        }
        Ok(origin.expect("発信チャンネルへの送信結果"))
    }

    /// 全配信先へ送り、成功したコピーを全部返す（パネル用）。
    async fn send_builder_multi(&self, builder: CreateMessage) -> Result<Vec<Message>, Error> {
        let channels = self.broadcast_channels();
        let mut out = Vec::new();
        for (index, channel) in channels.iter().enumerate() {
            match channel.send_message(self.http, builder.clone()).await {
                Ok(message) => out.push(message),
                Err(error) => {
                    if index == 0 {
                        return Err(error.into());
                    }
                }
            }
        }
        Ok(out)
    }

    async fn send(&self, content: &str) -> Result<Message, Error> {
        self.send_builder(CreateMessage::new().content(content))
            .await
    }

    async fn send_panel(
        &self,
        title: &str,
        body: &str,
        components: Vec<CreateActionRow>,
    ) -> Result<Message, Error> {
        self.send_builder(
            CreateMessage::new()
                .embed(CreateEmbed::new().title(title).description(body))
                .components(components),
        )
        .await
    }

    /// パネルを全配信先へ送り、コピーを全部返す。
    async fn send_panel_multi(
        &self,
        title: &str,
        body: &str,
        components: Vec<CreateActionRow>,
    ) -> Result<Vec<Message>, Error> {
        self.send_builder_multi(
            CreateMessage::new()
                .embed(CreateEmbed::new().title(title).description(body))
                .components(components),
        )
        .await
    }

    /// 終了すべき状態か（強制終了の要求、または対局の停止）。
    fn stop(&self) -> bool {
        self.session.end_requested() || !self.session.with_game(|g| g.is_running)
    }
}

/// パネルのコピー全部からコンポーネント操作を集める受け口。
/// 転送タスクが各コピーのコレクタを回して1つのチャネルへ流す。
/// ローカル対局ではコピーは1枚で、従来のコレクタと等価に動く。
struct PanelInbox {
    rx: tokio::sync::mpsc::Receiver<ComponentInteraction>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

fn panel_inbox(shard: &serenity::ShardMessenger, panels: &[Message]) -> PanelInbox {
    let (tx, rx) = tokio::sync::mpsc::channel(64);
    let mut tasks = Vec::new();
    for panel in panels {
        let tx = tx.clone();
        let mut stream = Box::pin(panel.await_component_interactions(shard).stream());
        tasks.push(tokio::spawn(async move {
            while let Some(interaction) = stream.next().await {
                if tx.send(interaction).await.is_err() {
                    break;
                }
            }
        }));
    }
    PanelInbox { rx, tasks }
}

impl PanelInbox {
    /// 次の操作を最大 wait まで待つ。時間切れ・全送信側終了で None。
    async fn next_in(&mut self, wait: Duration) -> Option<ComponentInteraction> {
        tokio::time::timeout(wait, self.rx.recv())
            .await
            .ok()
            .flatten()
    }

    /// 1スライス（最大2秒）の残り時間を返すための締切。
    fn slice_deadline() -> tokio::time::Instant {
        tokio::time::Instant::now() + Duration::from_secs(2)
    }

    fn close(self) {
        for task in self.tasks {
            task.abort();
        }
    }
}

/// スライスの残り時間（切れていれば None）。
fn slice_remaining(deadline: tokio::time::Instant) -> Option<Duration> {
    let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
    if remaining.is_zero() {
        None
    } else {
        Some(remaining)
    }
}

/// パネルのコピーを全部消す。
async fn delete_panels(http: &serenity::Context, panels: &[Message]) {
    for panel in panels {
        let _ = panel.delete(http).await;
    }
}

/// インタラクションから表示名を取る（lobby と同じ優先順位）。
fn display_name(interaction: &ComponentInteraction) -> String {
    interaction
        .member
        .as_ref()
        .and_then(|m| m.nick.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| interaction.user.name.clone())
}

/// ボタン押下へ ephemeral テキストで応答する。
async fn ephemeral_text(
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

/// ボタン押下へ ephemeral メッセージ（コンポーネント付き）で応答する。
async fn ephemeral_panel(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
    components: Vec<CreateActionRow>,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .components(components)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// パネルをその場で差し替える応答（Python 版 refresh_panel 相当）。
async fn update_panel(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    embed: CreateEmbed,
    components: Vec<CreateActionRow>,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .components(components),
            ),
        )
        .await?;
    Ok(())
}

/// セレクトの選択値を取り出す。
fn select_values(interaction: &ComponentInteraction) -> Vec<String> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.clone(),
        _ => Vec::new(),
    }
}

/// セッションを登録する。既にあれば None。
fn register_session(
    data: &Data,
    guild_id: u64,
    channel_id: u64,
    host_id: u64,
) -> Option<Arc<JinrouSession>> {
    let mut map = data.jinrou_sessions.lock().unwrap();
    if map.contains_key(&channel_id) {
        return None;
    }
    let session = Arc::new(JinrouSession::new(guild_id, channel_id, host_id));
    map.insert(channel_id, session.clone());
    Some(session)
}

fn unregister_session(data: &Data, channel_id: u64) {
    data.jinrou_sessions.lock().unwrap().remove(&channel_id);
}

// ---------------------------------------------------------------------------
// 設定パネル（元: views.py の SetupView / AdvancedSetupView）
// ---------------------------------------------------------------------------

/// 設定の確定内容。
struct SetupDone {
    mode: &'static str,
    required: Vec<&'static str>,
    excluded: Vec<&'static str>,
}

/// 設定途中の状態。
#[derive(Default)]
struct SetupState {
    /// 選択値そのまま（"プロ" / "ベーシック"）。
    mode_value: Option<String>,
    required: Vec<&'static str>,
    excluded_a: Vec<String>,
    excluded_b: Vec<String>,
}

impl SetupState {
    fn mode(&self) -> &'static str {
        match self.mode_value.as_deref() {
            Some("ベーシック") => logic::state::MODE_BASIC,
            _ => logic::state::MODE_PRO,
        }
    }

    /// 除外役職（A+B を Python 版 _sync_excluded_roles と同じ規則で統合）。
    fn excluded(&self) -> Vec<&'static str> {
        let mut merged: Vec<&str> = self.excluded_a.iter().map(|s| s.as_str()).collect();
        for value in &self.excluded_b {
            if !merged.contains(&value.as_str()) {
                merged.push(value.as_str());
            }
        }
        merged
            .iter()
            .take(4)
            .filter_map(|name| canonical_role(name))
            .collect()
    }
}

/// 役職名をロジック側の正規名（&'static str）へ寄せる。
fn canonical_role(name: &str) -> Option<&'static str> {
    logic::help_role(name).map(|row| row.0)
}

/// 設定セレクト（役職名がそのまま値）。
fn role_select(
    custom_id: &str,
    placeholder: &str,
    roles: &[&'static str],
    max_values: u8,
) -> CreateSelectMenu {
    CreateSelectMenu::new(
        custom_id,
        CreateSelectMenuKind::String {
            options: roles
                .iter()
                .map(|r| CreateSelectMenuOption::new(*r, *r))
                .collect(),
        },
    )
    .placeholder(placeholder)
    .min_values(0)
    .max_values(max_values)
}

/// 設定パネル第1段階の (Embed, 部品)。
fn setup_stage1() -> (CreateEmbed, Vec<CreateActionRow>) {
    let base: [&'static str; 15] = [
        logic::VILLAGER,
        logic::SEER,
        logic::KNIGHT,
        logic::MEDIUM,
        logic::BAKER,
        logic::MAASAI,
        logic::NYUROU,
        logic::CHAIRMAN,
        logic::MARBLE_BREAKER,
        logic::PARTY_PERSON,
        logic::MADMAN,
        logic::HAGE,
        logic::MENHERA,
        logic::CANNON,
        logic::AHO,
    ];
    let advanced: [&'static str; 11] = [
        logic::TOUGH_MUNI,
        logic::GREAT_MEDIUM,
        logic::TRAPPER,
        logic::MUSICIAN,
        logic::BIG_WOLF,
        logic::FANATIC,
        logic::BAT_MUNI,
        logic::WANKORO,
        logic::MOKUMOKU,
        logic::NETIZEN,
        logic::YANDERE,
    ];
    let all: Vec<&'static str> = base.iter().chain(advanced.iter()).copied().collect();
    let mode_select = CreateSelectMenu::new(
        "jinrou:setup:mode",
        CreateSelectMenuKind::String {
            options: vec![
                CreateSelectMenuOption::new("ベーシック（発展職なし）", "ベーシック"),
                CreateSelectMenuOption::new("プロ（従来の発展職あり）", "プロ"),
            ],
        },
    )
    .placeholder("ゲームモードを選択（デフォルト: プロ）")
    .min_values(1)
    .max_values(1);
    let embed = CreateEmbed::new()
.title("人狼ゲーム設定 (1/2)")
.description("必須役職・除外役職を設定してください。（各最大4つ）\n設定が終わったら「次へ進む」を押してください。");
    let components = vec![
        CreateActionRow::SelectMenu(mode_select),
        CreateActionRow::SelectMenu(role_select(
            "jinrou:setup:req",
            "必須のを選択（最大4つ）",
            &base,
            4,
        )),
        CreateActionRow::SelectMenu(role_select(
            "jinrou:setup:exc_a",
            "除外役職を選択（1/2・合計最大4つ）",
            &all[..13],
            4,
        )),
        CreateActionRow::SelectMenu(role_select(
            "jinrou:setup:exc_b",
            "除外役職を選択（2/2・合計最大4つ）",
            &all[13..],
            4,
        )),
        CreateActionRow::Buttons(vec![CreateButton::new("jinrou:setup:next")
            .label("次へ進む")
            .style(ButtonStyle::Primary)]),
    ];
    (embed, components)
}

/// 設定パネル第2段階（発展職の必須指定）の (Embed, 部品)。
fn setup_stage2(required_count: usize) -> (CreateEmbed, Vec<CreateActionRow>) {
    let advanced: [&'static str; 11] = [
        logic::TOUGH_MUNI,
        logic::GREAT_MEDIUM,
        logic::TRAPPER,
        logic::MUSICIAN,
        logic::BIG_WOLF,
        logic::FANATIC,
        logic::BAT_MUNI,
        logic::WANKORO,
        logic::MOKUMOKU,
        logic::NETIZEN,
        logic::YANDERE,
    ];
    let max_selectable = 4usize.saturating_sub(required_count) as u8;
    let embed = CreateEmbed::new()
        .title("人狼ゲーム設定 (2/2)")
        .description(format!(
            "現在の指定数: {required_count}/4\n残りの枠で必須とするを選んでください。"
        ));
    let mut components = Vec::new();
    if max_selectable > 0 {
        components.push(CreateActionRow::SelectMenu(role_select(
            "jinrou:setup:adv",
            &format!("必須のを選択（最大{max_selectable}つ）"),
            &advanced,
            max_selectable,
        )));
    }
    components.push(CreateActionRow::Buttons(vec![CreateButton::new(
        "jinrou:setup:confirm",
    )
    .label("確定してパネルを送信")
    .style(ButtonStyle::Success)]));
    (embed, components)
}

/// 設定完了表示の Embed（元: _complete_setup の確定表示）。
fn setup_done_embed(done: &SetupDone) -> CreateEmbed {
    let req = if done.required.is_empty() {
        "なし".to_string()
    } else {
        done.required.join("、")
    };
    let exc = if done.excluded.is_empty() {
        "なし".to_string()
    } else {
        done.excluded.join("、")
    };
    CreateEmbed::new()
        .title("人狼ゲーム設定")
        .description(format!(
            "設定完了（モード: **{}**）\n必須: **{req}**\n除外: **{exc}**",
            done.mode
        ))
}

/// 設定パネルを回す。タイムアウト・強制終了なら None。
/// `message_id` は ephemeral な設定パネルメッセージの ID。
async fn setup_phase(
    run: &Run<'_>,
    message_id: serenity::MessageId,
    host_id: u64,
) -> Option<SetupDone> {
    let mut state = SetupState::default();
    let mut stage = 1u8;
    let mut elapsed = 0u64;
    // 段階ごとに120秒（Python 版 SetupView / AdvancedSetupView の timeout）。
    while elapsed < 120 {
        if run.session.end_requested() {
            return None;
        }
        let mut stream = Box::pin(
            serenity::ComponentInteractionCollector::new(&run.shard)
                .filter(move |i| i.message.id == message_id && i.user.id.get() == host_id)
                .timeout(Duration::from_secs(2))
                .stream(),
        );
        let mut advance = false;
        while let Some(interaction) = stream.next().await {
            match interaction.data.custom_id.as_str() {
                "jinrou:setup:mode" => {
                    state.mode_value = select_values(&interaction).into_iter().next();
                    let _ = board::defer_update(run.http, &interaction).await;
                }
                "jinrou:setup:req" => {
                    state.required = select_values(&interaction)
                        .iter()
                        .filter_map(|v| canonical_role(v))
                        .collect();
                    let _ = board::defer_update(run.http, &interaction).await;
                }
                "jinrou:setup:exc_a" => {
                    state.excluded_a = select_values(&interaction);
                    let _ = board::defer_update(run.http, &interaction).await;
                }
                "jinrou:setup:exc_b" => {
                    state.excluded_b = select_values(&interaction);
                    let _ = board::defer_update(run.http, &interaction).await;
                }
                "jinrou:setup:adv" => {
                    // Python 版 AdvancedSetupView は選択のたびに extend する。
                    state.required.extend(
                        select_values(&interaction)
                            .iter()
                            .filter_map(|v| canonical_role(v)),
                    );
                    let _ = board::defer_update(run.http, &interaction).await;
                }
                "jinrou:setup:next" if stage == 1 => {
                    if state.mode() == logic::state::MODE_BASIC || state.required.len() >= 4 {
                        let done = SetupDone {
                            mode: state.mode(),
                            required: std::mem::take(&mut state.required),
                            excluded: state.excluded(),
                        };
                        let _ =
                            update_panel(run.http, &interaction, setup_done_embed(&done), vec![])
                                .await;
                        return Some(done);
                    }
                    let (embed, components) = setup_stage2(state.required.len());
                    let _ = update_panel(run.http, &interaction, embed, components).await;
                    stage = 2;
                    advance = true;
                    break;
                }
                "jinrou:setup:confirm" if stage == 2 => {
                    let done = SetupDone {
                        mode: state.mode(),
                        required: std::mem::take(&mut state.required),
                        excluded: state.excluded(),
                    };
                    let _ =
                        update_panel(run.http, &interaction, setup_done_embed(&done), vec![]).await;
                    return Some(done);
                }
                _ => {}
            }
        }
        if advance {
            elapsed = 0;
        } else {
            elapsed += 2;
        }
    }
    None
}

/// 設定をゲーム状態へ反映する。
fn apply_setup(run: &Run<'_>, done: &SetupDone) {
    run.session.with_game(|game| {
        game.game_mode = done.mode;
        game.required_roles = done.required.clone();
        game.excluded_roles = done.excluded.clone();
    });
}

// ---------------------------------------------------------------------------
// 募集（元: views.py の RecruitView）
// ---------------------------------------------------------------------------

fn recruit_components(session: &JinrouSession) -> Vec<CreateActionRow> {
    let ai_enabled = session.ai.lock().unwrap().enabled;
    vec![
        CreateActionRow::Buttons(vec![
            CreateButton::new("jinrou:recruit:join")
                .label("参加する")
                .style(ButtonStyle::Success),
            CreateButton::new("jinrou:recruit:leave")
                .label("退出")
                .style(ButtonStyle::Secondary),
        ]),
        CreateActionRow::Buttons(vec![
            CreateButton::new("jinrou:recruit:start")
                .label("開始する（主催者）")
                .style(ButtonStyle::Primary),
            CreateButton::new("jinrou:recruit:cancel")
                .label("募集をやめる（主催者）")
                .style(ButtonStyle::Danger),
        ]),
        CreateActionRow::Buttons(vec![CreateButton::new("jinrou:recruit:ai")
            .label(format!("AI補完: {}", if ai_enabled { "ON" } else { "OFF" }))
            .style(ButtonStyle::Secondary)]),
    ]
}

/// 募集パネルの本文（元: RecruitView._sync_body）。
fn recruit_body(session: &JinrouSession, note: Option<&str>) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(note) = note {
        lines.push(note.to_string());
    }
    let ai_enabled = session.ai.lock().unwrap().enabled;
    session.with_game(|game| {
        let req = if game.required_roles.is_empty() {
            String::new()
        } else {
            format!(" {}", game.required_roles.join("、"))
        };
        lines.push(format!("モード：{}{req}", game.game_mode));
        if ai_enabled {
            lines.push(format!(
                "AI補完: **ON**（{}人になるようAIが入ります。人間{}人から開始できます）",
                ai_fill::TARGET_PLAYERS,
                ai_fill::MIN_HUMANS
            ));
            lines.push(format!(
                "参加者（{}人／{}人まで）:",
                game.players.len(),
                ai_fill::TARGET_PLAYERS
            ));
        } else {
            lines.push(format!(
                "参加者（{}人／{}〜{}人）:",
                game.players.len(),
                logic::MIN_PLAYERS,
                logic::MAX_PLAYERS
            ));
        }
        for &p in &game.players {
            let mark = if game.host_id == Some(p) {
                "（主催者）"
            } else {
                ""
            };
            lines.push(format!("- <@{p}>{mark}"));
        }
    });
    lines.join("\n")
}

fn recruit_embed(session: &JinrouSession, note: Option<&str>) -> CreateEmbed {
    CreateEmbed::new()
        .title("人狼ゲーム募集開始！")
        .description(recruit_body(session, note))
}

/// 募集を回す。開始されたら参加者 ID 列、取り消し・強制終了なら None。
/// 募集に時間制限は無い（Python 版 RecruitView は timeout=None）。
async fn recruit_phase(run: &Run<'_>, note: Option<&str>) -> Result<Option<Vec<u64>>, Error> {
    let panels = run
        .send_builder_multi(
            CreateMessage::new()
                .embed(recruit_embed(&run.session, note))
                .components(recruit_components(&run.session)),
        )
        .await?;
    let panel = panels[0].clone();
    let mut inbox = panel_inbox(&run.shard, &panels);
    let host_id = run.session.with_game(|g| g.host_id).unwrap_or(0);
    loop {
        if run.session.end_requested() {
            let mut panel = panel.clone();
            let _ = panel
                .edit(run.http, EditMessage::new().components(vec![]))
                .await;
            inbox.close();
            return Ok(None);
        }
        // 2秒スライスで回し、強制終了（end_request）への反応を速くする。
        // グローバル対局では全チャンネルのコピーから操作を集める。
        let deadline = PanelInbox::slice_deadline();
        let mut started = false;
        while let Some(remaining) = slice_remaining(deadline) {
            let Some(interaction) = inbox.next_in(remaining).await else {
                break;
            };
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "jinrou:recruit:join" => {
                    enum Join {
                        Already,
                        Full,
                        Joined,
                    }
                    let ai_enabled = run.session.ai.lock().unwrap().enabled;
                    let limit = if ai_enabled {
                        ai_fill::TARGET_PLAYERS
                    } else {
                        logic::MAX_PLAYERS
                    };
                    let result = run.session.with_game(|game| {
                        if game.players.contains(&uid) {
                            Join::Already
                        } else if game.players.len() >= limit {
                            Join::Full
                        } else {
                            game.players.push(uid);
                            Join::Joined
                        }
                    });
                    match result {
                        Join::Already => {
                            ephemeral_text(run.http, &interaction, "すでに参加しています。")
                                .await?;
                        }
                        Join::Full => {
                            ephemeral_text(
                                run.http,
                                &interaction,
                                &format!("定員（{}人）に達しました。", limit),
                            )
                            .await?;
                        }
                        Join::Joined => {
                            run.session.set_name(uid, display_name(&interaction));
                            update_panel(
                                run.http,
                                &interaction,
                                recruit_embed(&run.session, note),
                                recruit_components(&run.session),
                            )
                            .await?;
                        }
                    }
                }
                "jinrou:recruit:leave" => {
                    if uid == host_id {
                        ephemeral_text(run.http, &interaction, "主催者は退出できません。募集をやめる場合は「募集をやめる」を押してください。").await?;
                    } else {
                        let left = run.session.with_game(|game| {
                            let before = game.players.len();
                            game.players.retain(|&p| p != uid);
                            game.players.len() != before
                        });
                        if left {
                            update_panel(
                                run.http,
                                &interaction,
                                recruit_embed(&run.session, note),
                                recruit_components(&run.session),
                            )
                            .await?;
                        } else {
                            ephemeral_text(run.http, &interaction, "参加していません。").await?;
                        }
                    }
                }
                "jinrou:recruit:start" => {
                    if uid != host_id {
                        ephemeral_text(run.http, &interaction, "開始できるのは主催者だけです。")
                            .await?;
                    } else {
                        let count = run.session.with_game(|g| g.players.len());
                        let ai_enabled = run.session.ai.lock().unwrap().enabled;
                        let min_players = if ai_enabled {
                            ai_fill::MIN_HUMANS
                        } else {
                            logic::MIN_PLAYERS
                        };
                        if count < min_players {
                            ephemeral_text(
                                run.http,
                                &interaction,
                                &format!(
                                    "参加者が足りません（{}人以上必要です）。現在 {count}人です。",
                                    min_players
                                ),
                            )
                            .await?;
                        } else {
                            if ai_enabled {
                                // 不足分を AI 席で埋めてから開始する。
                                run.with_rng(|rng| {
                                    ai_fill::fill_seats(&run.session, rng);
                                });
                            }
                            update_panel(
                                run.http,
                                &interaction,
                                CreateEmbed::new()
                                    .title("人狼ゲーム募集開始！")
                                    .description("開始します！"),
                                vec![],
                            )
                            .await?;
                            started = true;
                            break;
                        }
                    }
                }
                "jinrou:recruit:cancel" => {
                    if uid != host_id {
                        ephemeral_text(run.http, &interaction, "取り消せるのは主催者だけです。")
                            .await?;
                    } else {
                        run.session.with_game(|g| g.is_running = false);
                        update_panel(
                            run.http,
                            &interaction,
                            CreateEmbed::new()
                                .title("人狼ゲーム募集開始！")
                                .description("募集は取り消されました。"),
                            vec![],
                        )
                        .await?;
                        inbox.close();
                        return Ok(None);
                    }
                }
                "jinrou:recruit:ai" => {
                    // AI 補完トグル（元: RecruitView._on_toggle_ai、主催者専用）。
                    if uid != host_id {
                        ephemeral_text(run.http, &interaction, "開始できるのは主催者だけです。")
                            .await?;
                    } else if run.session.with_game(|g| g.is_global) {
                        ephemeral_text(run.http, &interaction, "AI補完はローカルの対局だけです。")
                            .await?;
                    } else {
                        {
                            let mut ai = run.session.ai.lock().unwrap();
                            ai.enabled = !ai.enabled;
                        }
                        update_panel(
                            run.http,
                            &interaction,
                            recruit_embed(&run.session, note),
                            recruit_components(&run.session),
                        )
                        .await?;
                    }
                }
                _ => {}
            }
        }
        if started {
            break;
        }
    }
    inbox.close();
    Ok(Some(run.session.with_game(|g| g.players.clone())))
}

// ---------------------------------------------------------------------------
// 議論フェーズ（元: gameloop.py の run_discussion）
// ---------------------------------------------------------------------------

async fn discussion(run: &Run<'_>, seconds: u64, title: &str) -> Result<(), Error> {
    if !run.session.with_game(|g| g.is_running) {
        return Ok(());
    }
    run.session.with_game(|game| {
        game.in_night_phase = false;
        game.in_discussion = true;
        game.silenced_players.clear();
    });
    run.session.chairman_skip.store(false, Ordering::SeqCst);
    let minutes = if !seconds.is_multiple_of(60) {
        format!("{}分{}秒", seconds / 60, seconds % 60)
    } else {
        format!("{}分", seconds / 60)
    };
    let panels = run
        .send_panel_multi(
            &format!("{title}（{minutes}）"),
            "",
            vec![CreateActionRow::Buttons(vec![CreateButton::new(
                "jinrou:help:day",
            )
            .label("？")
            .style(ButtonStyle::Secondary)])],
        )
        .await?;
    let baker_alive = run
        .session
        .with_game(|g| g.alive_with_role(logic::BAKER) > 0);
    if baker_alive {
        run.send("パン屋がパンを焼きました").await?;
    }
    // AI 補完戦: 議論の半分と 3/4 の時点で AI が1回ずつ発言する
    // （元: gameloop.run_discussion の ai_round_at。生成は裏で並行）。
    let has_ai = run.session.ai.lock().unwrap().has_seats();
    let ai_round_at: HashMap<u64, u32> = if has_ai && seconds >= 60 {
        HashMap::from([(seconds / 2, 1), ((seconds * 3) / 4, 2)])
    } else {
        HashMap::new()
    };
    let mut interrupted = false;
    for elapsed in 0..seconds {
        if run.session.chairman_skip.load(Ordering::SeqCst) {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        if run.stop() {
            interrupted = true;
            break;
        }
        if ai_round_at.contains_key(&(elapsed + 1)) {
            let session = run.session.clone();
            let clients = run.deps.ai_clients.clone();
            let http = run.http.clone();
            let channel_id = run.channel_id.get();
            tokio::spawn(async move {
                ai_fill::ai_discussion_round(session, clients, http, channel_id).await;
            });
        }
    }
    run.session.with_game(|g| g.in_discussion = false);
    delete_panels(run.http, &panels).await;
    if !interrupted {
        run.send(&format!("ーー {title}終了 ーー")).await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 夜フェーズ（元: gameloop.py の run_night_phase / process_night_results、
// views.py の NightActionView / ActionSelectView）
// ---------------------------------------------------------------------------

async fn night_phase(run: &Run<'_>) -> Result<(), Error> {
    if !run.session.with_game(|g| g.is_running) {
        return Ok(());
    }
    // フェーズ境界スナップショット（元: run_night_phase 冒頭、
    // day_count 加算前）。
    snapshot::save_boundary(&run.deps.game_restore, &run.session, "night_start");
    let day = run.session.with_game(|game| {
        game.in_night_phase = true;
        game.day_count += 1;
        game.silenced_players.clear();
        let non_netizen: Vec<u64> = game
            .alive_players
            .iter()
            .copied()
            .filter(|&p| game.role_of(p) != Some(logic::NETIZEN))
            .collect();
        for p in non_netizen {
            game.silenced_players.insert(p);
        }
        game.night_actions.clear();
        game.day_count
    });
    run.send(&format!("ーー 第{day}夜（1分） ーー")).await?;
    let panels = run
        .send_panel_multi(
            "夜フェーズ",
            "アクションを選択してください",
            vec![CreateActionRow::Buttons(vec![
                CreateButton::new("jinrou:night:act")
                    .label("夜のアクション")
                    .style(ButtonStyle::Success),
                CreateButton::new("jinrou:help:night")
                    .label("？")
                    .style(ButtonStyle::Secondary),
            ])],
        )
        .await?;
    let mut inbox = panel_inbox(&run.shard, &panels);
    // AI 補完戦: AI 席の夜行動は人間の入力待ちと並行して生成しておく
    // （元: gameloop.run_night_phase の ai_night_task）。
    let ai_night_task = if run.session.ai.lock().unwrap().has_seats() {
        let session = run.session.clone();
        let clients = run.deps.ai_clients.clone();
        Some(tokio::spawn(async move {
            ai_fill::ai_night_actions(session, clients).await;
        }))
    } else {
        None
    };
    let mut elapsed = 0u64;
    while elapsed < night_consts::NIGHT_SECONDS {
        if run.stop() {
            break;
        }
        let done = run
            .session
            .with_game(|g| g.night_actions.len() >= logic::required_night_actions(g));
        if done {
            break;
        }
        let deadline = PanelInbox::slice_deadline();
        while let Some(remaining) = slice_remaining(deadline) {
            let Some(interaction) = inbox.next_in(remaining).await else {
                break;
            };
            if interaction.data.custom_id == "jinrou:night:act" {
                night_act_click(run, &interaction).await?;
            }
        }
        elapsed += 2;
    }
    inbox.close();
    delete_panels(run.http, &panels).await;
    if !run.stop() {
        // 放置した人間の夜行動を代打ちし、AI の生成が残っていれば
        // 最大20秒待ち、間に合わなければ定型処理で埋める（原本どおり）。
        autoplay::autoplay_night(
            run.http,
            run.channel_id,
            &run.deps.guild_settings,
            &run.session,
            run.guild_id,
        )
        .await;
        if let Some(task) = ai_night_task {
            let abort = task.abort_handle();
            match tokio::time::timeout(Duration::from_secs(20), task).await {
                Ok(Ok(())) => {}
                Ok(Err(_)) => ai_fill::apply_night_fallbacks(&run.session),
                Err(_) => {
                    abort.abort();
                    ai_fill::apply_night_fallbacks(&run.session);
                }
            }
        }
    }
    run.session.with_game(|game| {
        game.in_night_phase = false;
        game.silenced_players.clear();
    });
    if !run.stop() {
        process_night_results(run).await?;
    }
    Ok(())
}

/// 「夜のアクション」ボタンの処理（元: NightActionView._on_action）。
async fn night_act_click(run: &Run<'_>, interaction: &ComponentInteraction) -> Result<(), Error> {
    let uid = interaction.user.id.get();
    enum Verdict {
        /// 応答しない（Python 版が黙って return するケース）。
        Silent,
        Text(String),
        Select {
            role: &'static str,
            options: Vec<u64>,
            prompt: &'static str,
        },
    }
    let verdict = run.session.with_game(|game| {
        if !game.alive_players.contains(&uid) {
            return Verdict::Silent;
        }
        if game.night_actions.contains_key(&uid) {
            return Verdict::Text("アクションは既に完了しています。".to_string());
        }
        let role = game.role_of(uid);
        match role {
            Some(logic::CANNON) if game.day_count < night_consts::HADOUHOU_MIN_DAY => {
                Verdict::Text(format!(
                    "あごむに破道砲は第3夜からしか使用できません。(現在は第{}夜)",
                    game.day_count
                ))
            }
            Some(logic::GREAT_MEDIUM) => {
                let dead: Vec<u64> = game
                    .players
                    .iter()
                    .copied()
                    .filter(|&p| p != uid && !game.alive_players.contains(&p))
                    .collect();
                if dead.is_empty() {
                    Verdict::Text("調べられる死者がいません。今夜は待機です。".to_string())
                } else {
                    Verdict::Select {
                        role: logic::GREAT_MEDIUM,
                        options: dead,
                        prompt: "調べる死者を選択してください：",
                    }
                }
            }
            Some(logic::MUSICIAN) => {
                if game.musician_party_used {
                    Verdict::Text(
                        "パーティは既に開催済みです。今夜は待機してください。".to_string(),
                    )
                } else {
                    game.night_actions.insert(uid, logic::NO_TARGET);
                    Verdict::Text("パーティを開催します！ランダムに4人を招待します。".to_string())
                }
            }
            Some(role) if logic::PASSIVE_NIGHT_ROLES.contains(&role) => {
                Verdict::Text("この役職に夜のアクションはありません。".to_string())
            }
            Some(role) => {
                let targets: Vec<u64> = game
                    .alive_players
                    .iter()
                    .copied()
                    .filter(|&p| p != uid)
                    .collect();
                if targets.is_empty() {
                    Verdict::Text("対象がいません。".to_string())
                } else {
                    Verdict::Select {
                        role,
                        options: targets,
                        prompt: "対象を選択してください：",
                    }
                }
            }
            None => Verdict::Silent,
        }
    });
    match verdict {
        Verdict::Silent => Ok(()),
        Verdict::Text(text) => ephemeral_text(run.http, interaction, &text).await,
        Verdict::Select {
            role,
            options,
            prompt,
        } => {
            let select = CreateSelectMenu::new(
                "jinrou:night:select",
                CreateSelectMenuKind::String {
                    options: options
                        .iter()
                        .map(|&t| CreateSelectMenuOption::new(run.name(t), t.to_string()))
                        .collect(),
                },
            )
            .placeholder(prompt);
            ephemeral_panel(
                run.http,
                interaction,
                prompt,
                vec![CreateActionRow::SelectMenu(select)],
            )
            .await?;
            // 対象の確定は別タスクで待つ（夜の時計と他の人の操作を止めない）。
            let http = run.http.clone();
            let shard = run.shard.clone();
            let session = run.session.clone();
            tokio::spawn(async move {
                night_select_task(http, shard, session, uid, role).await;
            });
            Ok(())
        }
    }
}

/// 夜アクションの対象セレクトを待ち、検証して確定する
/// （元: ActionSelectView.callback）。結果は本人の ephemeral で返す。
async fn night_select_task(
    http: serenity::Context,
    shard: serenity::ShardMessenger,
    session: Arc<JinrouSession>,
    actor: u64,
    role: &'static str,
) {
    let picked = serenity::ComponentInteractionCollector::new(&shard)
        .author_id(serenity::UserId::new(actor))
        .filter(|i| i.data.custom_id == "jinrou:night:select")
        .timeout(Duration::from_secs(60))
        .await;
    let Some(interaction) = picked else {
        return;
    };
    let Some(value) = select_values(&interaction).into_iter().next() else {
        return;
    };
    let Ok(target) = value.parse::<u64>() else {
        return;
    };
    let message = session.with_game(|game| {
        if !game.alive_players.contains(&actor) {
            return "生存者だけが夜のアクションを行えます。".to_string();
        }
        if game.role_of(actor) != Some(role) {
            return "あなたの役職と一致しないアクションです。".to_string();
        }
        if !game.in_night_phase {
            return "今は夜フェーズではありません。".to_string();
        }
        if game.night_actions.contains_key(&actor) {
            return "既にアクションは受理されています。".to_string();
        }
        game.night_actions.insert(actor, target);
        match role {
            logic::SEER => {
                let mut rng = rand::thread_rng();
                let res = logic::divine_result(game, game.role_of(target), &mut rng);
                session
                    .review
                    .lock()
                    .unwrap()
                    .divines
                    .insert(actor, (target, res));
                format!("占い結果: 【{res}】")
            }
            logic::GREAT_MEDIUM => match night_consts::great_medium_result(game, target) {
                Some((color, r)) => format!("大霊媒師の結果: 【{color}】 役職: 【{r}】"),
                None => "大霊媒師の結果: 対象がいません。".to_string(),
            },
            logic::MAASAI => {
                night_consts::observe_target(game, actor, target);
                "対象の観察を完了しました。人狼であれば回避の準備を整える。".to_string()
            }
            logic::TRAPPER => {
                "対象に罠を設置しました。狼が攻撃した場合、返り討ちにします。".to_string()
            }
            logic::WANKORO if game.day_count == 1 => format!(
                "飼い主を **{}** に決めました。飼い主が生きている間はあなたも村人陣営です。",
                session.name_of(target)
            ),
            logic::PARTY_PERSON => {
                format!("🎉 {} をℳ𝓎𝒽ℴ𝓂ℯに誘います。", session.name_of(target))
            }
            _ => "完了。".to_string(),
        }
    });
    let _ = ephemeral_text(&http, &interaction, &message).await;
}

/// 夜の結果処理（元: gameloop.py の process_night_results の送信部）。
/// もくもくマスク付きの実況ログ送信（原本の send_log）。
async fn send_log(run: &Run<'_>, masked: bool, text: &str) -> Result<Message, Error> {
    if masked {
        run.send("もくもく").await
    } else {
        run.send(text).await
    }
}

async fn process_night_results(run: &Run<'_>) -> Result<(), Error> {
    let (masked, snapshot, alive_before) = run.session.with_game(|game| {
        (
            logic::mokumoku_active(
                game.alive_with_role(logic::MOKUMOKU) > 0,
                game.mokumoku_turns,
            ),
            game.night_actions.clone(),
            game.alive_players.clone(),
        )
    });
    let res = run.with_rng(|rng| run.session.with_game(|g| logic::resolve_night(g, rng)));
    // もくもく効果中は実況ログがすべて「もくもく」になる（原本の send_log）。
    // ミュージシャンのパーティ
    if let Some(party_members) = &res.musician_party {
        let names = party_members
            .iter()
            .map(|&p| run.name(p))
            .collect::<Vec<_>>()
            .join(", ");
        send_log(
            run,
            masked,
            &format!("ミュージシャンがパーティを開催！ {names} が招待されました！"),
        )
        .await?;
        if let Some(victim) = res.musician_victim {
            send_log(
                run,
                masked,
                &format!(
                    "パーティに人狼が紛れ込んでいた！ {} が犠牲になりました...",
                    run.name(victim)
                ),
            )
            .await?;
        }
    }
    // 陽キャ（Python 版どおり night_actions の挿入順＝クリック順に実況する）
    for (&actor, &target) in snapshot.iter() {
        if run.session.with_game(|g| g.role_of(actor)) != Some(logic::PARTY_PERSON) {
            continue;
        }
        if res.cancelled.contains(&actor) {
            continue;
        }
        let a = run.name(actor);
        let t = run.name(target);
        let text = if res.youkya_countered == Some(actor) {
            format!("{a} が {t} をℳ𝓎𝒽ℴ𝓂ℯに誘ったが人狼に返り討ちにあった...")
        } else if res.lovers_formed == Some((actor, target)) {
            format!("{a} が {t}（メンヘラ）を堕とした！ 2人はリア充へと変化しました！")
        } else {
            format!("{a} が {t} をℳ𝓎𝒽ℴ𝓂ℯに誘って酔い潰した！ {t} の夜のアクションはキャンセルされました。")
        };
        send_log(run, masked, &text).await?;
    }
    // 破道砲・メンヘラ返り討ち
    if res.hadouhou_fired {
        send_log(run, masked, "あごむに破道砲が火を噴きました。").await?;
    }
    if res.menhera_triggered {
        send_log(
            run,
            masked,
            "誰かがメンヘラ（またはヤンデレの呪い）に返り討ちにされました。",
        )
        .await?;
    }
    // 襲撃の内訳（罠・回避だけ実況する。順序は night_actions の挿入順）
    for &wolf in snapshot.keys() {
        if let Some((_, outcome)) = res.attack_results.get(&wolf) {
            match outcome {
                night_consts::AttackOutcome::Trapped => {
                    send_log(run, masked, "罠師の罠が発動！ 狼が罠にかかりました。").await?;
                }
                night_consts::AttackOutcome::Evaded => {
                    send_log(run, masked, "マサイ族は襲撃を回避しました。").await?;
                }
                _ => {}
            }
        }
    }
    // 貴族の肩代わり
    for _ in &res.noble_substitutions {
        send_log(run, masked, "貴族の死亡判定が奴隷に肩代わりされました。").await?;
    }
    // 犠牲者
    let mut reveal_sent = false;
    if res.deaths.is_empty() {
        send_log(run, masked, "夜の結果: 昨晩の犠牲者はいないようです。").await?;
    } else {
        for &dead in &res.deaths {
            if Some(dead) == res.tough_counter_kill {
                continue; // 道連れの犠牲はタフむにの反撃ログで伝える
            }
            send_log(
                run,
                masked,
                &format!("夜の結果: {} さんが犠牲になりました。", run.name(dead)),
            )
            .await?;
            if run.session.with_game(|g| g.role_of(dead)) == Some(logic::TOUGH_MUNI) {
                if let Some(killer) = res.tough_counter_kill {
                    send_log(
                        run,
                        masked,
                        &format!("タフむにの反撃。 {} を道連れにしました。", run.name(killer)),
                    )
                    .await?;
                }
            }
            // もくもくが全滅したら役職構成を公開する（この送信はマスクされない）
            if !reveal_sent {
                if let Some(roles) = &res.mokumoku_reveal {
                    if run.session.with_game(|g| g.role_of(dead)) == Some(logic::MOKUMOKU) {
                        run.send(&format!(
                            "もくもくが姿を消した。役職構成が明らかになります！\n{}",
                            roles.join(" / ")
                        ))
                        .await?;
                        reveal_sent = true;
                    }
                }
            }
        }
    }
    record_night_review(run, &snapshot, &res, &alive_before);
    // 夜明けの生存者発表
    let alive = run.session.with_game(|g| g.alive_players.clone());
    if !alive.is_empty() {
        let mentions = alive
            .iter()
            .map(|p| format!("<@{p}>"))
            .collect::<Vec<_>>()
            .join(" ");
        run.send_panel(
            "夜が明けました",
            &format!("生存者（{}人）: {mentions}", alive.len()),
            vec![],
        )
        .await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 投票・追放（元: results.py）
// ---------------------------------------------------------------------------

/// 追放の実行（投票・議長強制投票の共通部）。ハゲ勝利なら true。
async fn execute(run: &Run<'_>, target: u64) -> Result<bool, Error> {
    let Some(out) = run.session.with_game(|g| logic::execute_player(g, target)) else {
        return Ok(false);
    };
    // 霊媒結果の DM（原本はサマリーより先に送る）
    let ex_name = run.name(out.actual_target);
    let mediums = run.session.with_game(|g| {
        g.alive_players
            .iter()
            .copied()
            .filter(|&p| {
                matches!(
                    g.role_of(p),
                    Some(logic::MEDIUM) | Some(logic::GREAT_MEDIUM)
                )
            })
            .collect::<Vec<_>>()
    });
    for p in mediums {
        let role = run.session.with_game(|g| g.role_of(p));
        // AI 席の霊媒結果は DM ではなく私的情報へ（元: results.py）。
        let is_ai = run.session.ai.lock().unwrap().is_ai(p);
        if is_ai {
            let day = run.session.with_game(|g| g.day_count);
            let mut ai = run.session.ai.lock().unwrap();
            if let Some(private) = ai.private.get_mut(&p) {
                private.reibai.push(ai_fill::ReibaiEntry {
                    day,
                    target: ex_name.clone(),
                    result: out.reibai_color.to_string(),
                    role: if role == Some(logic::GREAT_MEDIUM) {
                        Some(out.executed_role.to_string())
                    } else {
                        None
                    },
                });
            }
            continue;
        }
        let text = if role == Some(logic::GREAT_MEDIUM) {
            format!(
                "大霊媒師の霊媒結果：**{ex_name}** は{}（役職：**{}**）でした。",
                out.reibai_color, out.executed_role
            )
        } else {
            format!("霊媒結果：**{ex_name}** は{}でした。", out.reibai_color)
        };
        send_dm(run.http, p, &text).await;
    }
    // もくもくの役職構成公開（サマリーより先に出る）
    if let Some(roles) = &out.mokumoku_reveal {
        run.send(&format!(
            "もくもくが姿を消した。役職構成が明らかになります！\n{}",
            roles.join(" / ")
        ))
        .await?;
    }
    let mut lines: Vec<String> = Vec::new();
    if out.substituted_from.is_some() {
        lines.push(format!(
            "貴族の処刑判定が奴隷 {} に肩代わりされました。",
            ex_name
        ));
    }
    lines.push(format!("{ex_name} さんが追放されました。"));
    if out.hage_win {
        lines.push("ハゲが追放された。ハゲの勝利です。".to_string());
    } else if out.executed_role == logic::BAT_MUNI {
        lines.push(
            "コウモリむにが追放された。しかし追放ではコウモリむには勝利できない...".to_string(),
        );
    }
    if let Some(partner) = out.partner_died {
        lines.push(format!(
            "リア充のパートナー {} も道連れになりました。",
            run.name(partner)
        ));
    }
    run.send_panel("追放結果", &lines.join("\n"), vec![])
        .await?;
    if out.hage_win {
        // AI 席は戦績に記録しない（元: results.py の _record_wins）。
        let target_is_ai = run.session.ai.lock().unwrap().is_ai(out.actual_target);
        if !target_is_ai {
            party::record_wins_ranking(
                &run.deps.party_ranking,
                run.guild_id,
                GAME_ID,
                &[out.actual_target],
            );
        }
    }
    Ok(out.hage_win)
}

/// 投票フェーズ（元: results.py の run_voting_phase）。ハゲ勝利なら true。
async fn voting_phase(run: &Run<'_>) -> Result<bool, Error> {
    if !run.session.with_game(|g| g.is_running) {
        return Ok(false);
    }
    let alive = run.session.with_game(|game| {
        game.in_night_phase = false;
        for p in game.alive_players.clone() {
            game.silenced_players.insert(p);
        }
        game.voted_count.clear();
        game.alive_players.clone()
    });
    run.send("ーー 投票フェーズ（40秒） ーー").await?;
    let mut options: Vec<CreateSelectMenuOption> = alive
        .iter()
        .map(|&p| CreateSelectMenuOption::new(run.name(p), p.to_string()))
        .collect();
    options.push(CreateSelectMenuOption::new("スキップ", "skip"));
    let panels = run
        .send_panel_multi(
            "投票フェーズ",
            "生存者は投票してください",
            vec![
                CreateActionRow::SelectMenu(CreateSelectMenu::new(
                    "jinrou:vote:select",
                    CreateSelectMenuKind::String { options },
                )),
                CreateActionRow::Buttons(vec![CreateButton::new("jinrou:help:vote")
                    .label("？")
                    .style(ButtonStyle::Secondary)]),
            ],
        )
        .await?;
    let mut inbox = panel_inbox(&run.shard, &panels);
    // AI 補完戦: AI 席の投票は人間の投票待ちと並行して生成しておく
    // （元: results.run_voting_phase の ai_vote_task）。
    let ai_vote_task = if run.session.ai.lock().unwrap().has_seats() {
        let session = run.session.clone();
        let clients = run.deps.ai_clients.clone();
        Some(tokio::spawn(async move {
            ai_fill::ai_votes(session, clients).await;
        }))
    } else {
        None
    };
    let mut elapsed = 0u64;
    while elapsed < night_consts::VOTE_SECONDS {
        if run.stop() {
            break;
        }
        let deadline = PanelInbox::slice_deadline();
        while let Some(remaining) = slice_remaining(deadline) {
            let Some(interaction) = inbox.next_in(remaining).await else {
                break;
            };
            if interaction.data.custom_id != "jinrou:vote:select" {
                continue;
            }
            let uid = interaction.user.id.get();
            let Some(value) = select_values(&interaction).into_iter().next() else {
                continue;
            };
            enum Vote {
                Dead,
                Already,
                Done,
            }
            let result = run.session.with_game(|game| {
                if !game.alive_players.contains(&uid) {
                    Vote::Dead
                } else {
                    match game.voted_count.entry(uid) {
                        std::collections::hash_map::Entry::Occupied(_) => Vote::Already,
                        std::collections::hash_map::Entry::Vacant(entry) => {
                            entry.insert(value);
                            Vote::Done
                        }
                    }
                }
            });
            match result {
                Vote::Dead => {
                    ephemeral_text(run.http, &interaction, "死亡しているため投票できません。")
                        .await?;
                }
                Vote::Already => {
                    ephemeral_text(run.http, &interaction, "既に投票済みです。").await?;
                }
                Vote::Done => {
                    ephemeral_text(
                        run.http,
                        &interaction,
                        &format!("{} さんが投票を完了しました。", run.name(uid)),
                    )
                    .await?;
                }
            }
        }
        elapsed += 2;
    }
    inbox.close();
    delete_panels(run.http, &panels).await;
    run.session.with_game(|game| {
        let alive: HashSet<u64> = game.alive_players.iter().copied().collect();
        game.silenced_players.retain(|p| !alive.contains(p));
    });
    if run.stop() {
        return Ok(false);
    }
    // 放置した人間の投票を代打ちし、AI の生成が残っていれば最大15秒
    // 待ち、間に合わなければ定型処理で埋める（原本どおり）。
    autoplay::autoplay_votes(
        run.http,
        run.channel_id,
        &run.deps.guild_settings,
        &run.session,
        run.guild_id,
    )
    .await;
    if let Some(task) = ai_vote_task {
        let abort = task.abort_handle();
        match tokio::time::timeout(Duration::from_secs(15), task).await {
            Ok(Ok(())) => {}
            Ok(Err(_)) => ai_fill::apply_vote_fallbacks(&run.session),
            Err(_) => {
                abort.abort();
                ai_fill::apply_vote_fallbacks(&run.session);
            }
        }
    }
    match run.session.with_game(|g| logic::tally_votes(g)) {
        logic::VoteOutcome::NoVotes => {
            run.send("投票なし。追放はありません。").await?;
            Ok(false)
        }
        logic::VoteOutcome::Tie => {
            run.send("同数票のためスキップされました。追放はありません。")
                .await?;
            Ok(false)
        }
        logic::VoteOutcome::Skip => {
            run.send("投票の結果、スキップされました。追放はありません。")
                .await?;
            Ok(false)
        }
        logic::VoteOutcome::Execute(target) => execute(run, target).await,
    }
}

/// 議長の強制投票（元: results.py の run_chairman_vote_phase）。
/// ハゲ勝利なら true。
async fn chairman_vote_phase(run: &Run<'_>) -> Result<bool, Error> {
    if !run.session.with_game(|g| g.is_running) {
        return Ok(false);
    }
    let options_ids = run.session.with_game(|game| {
        game.chairman_ketsugu_target = None;
        game.alive_players
            .iter()
            .copied()
            .filter(|&p| game.role_of(p) != Some(logic::CHAIRMAN))
            .collect::<Vec<_>>()
    });
    if options_ids.is_empty() {
        run.send("追放できる対象がいません。").await?;
        return Ok(false);
    }
    run.session.with_game(|game| {
        let targets: Vec<u64> = game
            .alive_players
            .iter()
            .copied()
            .filter(|&p| game.role_of(p) != Some(logic::CHAIRMAN))
            .collect();
        for p in targets {
            game.silenced_players.insert(p);
        }
    });
    let options: Vec<CreateSelectMenuOption> = options_ids
        .iter()
        .map(|&p| CreateSelectMenuOption::new(run.name(p), p.to_string()))
        .collect();
    let panels = run
        .send_panel_multi(
            "強制投票（60秒）",
            "**議長のみ**が投票できます。追放する対象を選んでください。",
            vec![
                CreateActionRow::SelectMenu(
                    CreateSelectMenu::new(
                        "jinrou:chairman:select",
                        CreateSelectMenuKind::String { options },
                    )
                    .placeholder("追放する対象を選んでください"),
                ),
                CreateActionRow::Buttons(vec![CreateButton::new("jinrou:help:vote")
                    .label("？")
                    .style(ButtonStyle::Secondary)]),
            ],
        )
        .await?;
    let mut inbox = panel_inbox(&run.shard, &panels);
    let mut voted = false;
    let mut elapsed = 0u64;
    while elapsed < night_consts::CHAIRMAN_VOTE_SECONDS && !voted {
        if run.stop() {
            break;
        }
        let deadline = PanelInbox::slice_deadline();
        while let Some(remaining) = slice_remaining(deadline) {
            let Some(interaction) = inbox.next_in(remaining).await else {
                break;
            };
            if voted {
                break;
            }
            if interaction.data.custom_id != "jinrou:chairman:select" {
                continue;
            }
            let uid = interaction.user.id.get();
            let is_chairman = run.session.with_game(|g| g.role_of(uid)) == Some(logic::CHAIRMAN);
            if !is_chairman {
                ephemeral_text(run.http, &interaction, "この投票は議長のみ行えます。").await?;
                continue;
            }
            if voted {
                ephemeral_text(run.http, &interaction, "既に投票済みです。").await?;
                continue;
            }
            let Some(value) = select_values(&interaction).into_iter().next() else {
                continue;
            };
            let Ok(target) = value.parse::<u64>() else {
                continue;
            };
            voted = true;
            run.session
                .with_game(|g| g.chairman_ketsugu_target = Some(target));
            interaction
                .create_response(
                    run.http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content(format!(
                            "議長が **{}** を選びました。強制投票完了。",
                            run.name(target)
                        )),
                    ),
                )
                .await?;
            break;
        }
        elapsed += 2;
    }
    inbox.close();
    delete_panels(run.http, &panels).await;
    run.session.with_game(|game| {
        let alive: HashSet<u64> = game.alive_players.iter().copied().collect();
        game.silenced_players.retain(|p| !alive.contains(p));
    });
    if run.stop() {
        return Ok(false);
    }
    let target = run.session.with_game(|g| g.chairman_ketsugu_target.take());
    match target {
        Some(target) if run.session.with_game(|g| g.alive_players.contains(&target)) => {
            execute(run, target).await
        }
        _ => {
            run.send("議長が時間内に投票しなかった。追放はありません。")
                .await?;
            Ok(false)
        }
    }
}

// ---------------------------------------------------------------------------
// 勝敗判定（元: gameloop.py の check_victory）
// ---------------------------------------------------------------------------

/// 勝敗が確定したら記録まで済ませて true を返す。
async fn check_victory(run: &Run<'_>, recorded: &mut bool) -> Result<bool, Error> {
    enum State {
        AlreadyEnded,
        Ongoing,
        Ended(logic::Victory),
    }
    let state = run.session.with_game(|game| {
        if !game.is_running {
            return State::AlreadyEnded;
        }
        match logic::check_victory(game) {
            None => State::Ongoing,
            Some(v) => State::Ended(v),
        }
    });
    match state {
        State::AlreadyEnded => Ok(true),
        State::Ongoing => Ok(false),
        State::Ended(victory) => {
            let winner_is_wolf = victory == logic::Victory::Wolf;
            let line = if winner_is_wolf {
                "人狼が支配した。人狼陣営の勝利です。"
            } else {
                "人狼全滅。村人陣営の勝利です。"
            };
            run.send_panel("勝敗確定", line, vec![]).await?;
            let koumori = run.session.with_game(|g| logic::koumori_winners(g));
            if !koumori.is_empty() {
                let names = koumori
                    .iter()
                    .map(|&p| run.name(p))
                    .collect::<Vec<_>>()
                    .join("、");
                run.send(&format!(
                    "さらに、{names} は最後まで生き残り個人勝利しました！"
                ))
                .await?;
            }
            // AI 補完戦は勝利記録から AI 席を除き、レート対象外にする。
            let ai_enabled = run.session.ai.lock().unwrap().enabled;
            if ai_enabled {
                let ai = run.session.ai.lock().unwrap().clone();
                run.session.with_game(|g| {
                    record_team_result_ai(&run.deps, run.guild_id, g, winner_is_wolf, &ai)
                });
            } else {
                run.session
                    .with_game(|g| record_team_result(&run.deps, run.guild_id, g, winner_is_wolf));
            }
            run.session.with_game(|g| g.is_running = false);
            *recorded = true;
            Ok(true)
        }
    }
}

// ---------------------------------------------------------------------------
// 振り返り表の記録（元: jinrou_review.py）
// ---------------------------------------------------------------------------

/// 夜の行動表記（jinrou_review.ACTION_TEXT）。
fn action_text(role: &str) -> Option<&'static str> {
    match role {
        "騎士" => Some("🛡 {a} が {t} を護衛"),
        "罠師" => Some("🪤 {a} が {t} に罠"),
        "マサイ族" => Some("👀 {a} が {t} を観察"),
        "陽キャ" => Some("🎉 {a} が {t} を誘う"),
        "あごむに破道砲" => Some("💥 {a} が {t} に破道砲"),
        "ワンころ" => Some("🐶 {a} が {t} を飼い主に"),
        "大霊媒師" => Some("🔮 {a} が {t} を霊視"),
        _ => None,
    }
}

fn attack_text(outcome: night_consts::AttackOutcome) -> &'static str {
    match outcome {
        night_consts::AttackOutcome::Success => "成功",
        night_consts::AttackOutcome::Guarded => "護衛で失敗",
        night_consts::AttackOutcome::PartyProtected => "パーティで失敗",
        night_consts::AttackOutcome::Trapped => "罠で返り討ち",
        night_consts::AttackOutcome::Evaded => "マサイ族が回避",
        night_consts::AttackOutcome::AttackerDead => "襲撃者が先に死亡",
    }
}

fn record_night_review(
    run: &Run<'_>,
    actions: &indexmap::IndexMap<u64, u64>,
    res: &logic::NightResolution,
    alive_before: &[u64],
) {
    let divines = {
        let mut review = run.session.review.lock().unwrap();
        std::mem::take(&mut review.divines)
    };
    let (day, lines) = run.session.with_game(|game| {
        let mut lines: Vec<String> = Vec::new();
        for &actor in &game.players {
            let Some(&target) = actions.get(&actor) else {
                continue;
            };
            let role = game.role_of(actor).unwrap_or("");
            let cancel = if res.cancelled.contains(&actor) {
                "（取り消し）"
            } else {
                ""
            };
            let a = run.session.name_of(actor);
            if role == logic::SEER {
                if let Some(&(divined_target, result)) = divines.get(&actor) {
                    lines.push(format!(
                        "🔍 {a} が {} を占い →【{result}】{cancel}",
                        run.session.name_of(divined_target)
                    ));
                }
            } else if role == logic::MUSICIAN && target == logic::NO_TARGET {
                lines.push(format!("🎵 {a} がパーティを開催{cancel}"));
            } else if let Some(template) = action_text(role) {
                if target != logic::NO_TARGET {
                    lines.push(format!(
                        "{}{cancel}",
                        template
                            .replace("{a}", &a)
                            .replace("{t}", &run.session.name_of(target))
                    ));
                }
            } else if (role == logic::WEREWOLF || role == logic::BIG_WOLF)
                && target != logic::NO_TARGET
                && res.cancelled.contains(&actor)
            {
                lines.push(format!(
                    "🐺 {a} が {} を襲撃（取り消し）",
                    run.session.name_of(target)
                ));
            }
        }
        for &wolf in &game.players {
            if let Some((target, outcome)) = res.attack_results.get(&wolf) {
                lines.push(format!(
                    "🐺 {} が {} を襲撃 → {}",
                    run.session.name_of(wolf),
                    run.session.name_of(*target),
                    attack_text(*outcome)
                ));
            }
        }
        let died: Vec<u64> = alive_before
            .iter()
            .copied()
            .filter(|p| !game.alive_players.contains(p))
            .collect();
        if died.is_empty() {
            lines.push("🌙 犠牲者なし".to_string());
        } else {
            lines.push(format!(
                "💀 犠牲: {}",
                died.iter()
                    .map(|&p| run.session.name_of(p))
                    .collect::<Vec<_>>()
                    .join("、")
            ));
        }
        (game.day_count, lines)
    });
    run.session
        .review
        .lock()
        .unwrap()
        .entries
        .push(ReviewEntry {
            kind: "night",
            number: day,
            lines,
        });
}

fn record_day_review(run: &Run<'_>, executed: &[u64]) {
    let day = run.session.with_game(|g| g.day_count);
    let text = if executed.is_empty() {
        "🗳 追放なし".to_string()
    } else {
        format!(
            "🗳 追放: {}",
            executed
                .iter()
                .map(|&p| run.session.name_of(p))
                .collect::<Vec<_>>()
                .join("、")
        )
    };
    run.session
        .review
        .lock()
        .unwrap()
        .entries
        .push(ReviewEntry {
            kind: "day",
            number: day,
            lines: vec![text],
        });
}

/// 振り返り表の本文（元: jinrou_review.build_view）。
fn build_review_body(run: &Run<'_>) -> Option<String> {
    let entries: Vec<ReviewEntry> = {
        let review = run.session.review.lock().unwrap();
        review.entries.clone()
    };
    if entries.is_empty() {
        return None;
    }
    let mut trimmed = false;
    let entries: &[ReviewEntry] = if entries.len() > 24 {
        trimmed = true;
        &entries[entries.len() - 24..]
    } else {
        &entries
    };
    let mut sections: Vec<String> = entries
        .iter()
        .map(|entry| {
            let title = if entry.kind == "night" {
                format!("第{}夜", entry.number)
            } else {
                format!("第{}日 投票", entry.number)
            };
            let body = if entry.lines.is_empty() {
                "-".to_string()
            } else {
                entry.lines.join("\n")
            };
            format!("**{title}**\n{body}")
        })
        .collect();
    let role_lines = run.session.with_game(|game| {
        game.players
            .iter()
            .map(|&p| {
                let status = if game.alive_players.contains(&p) {
                    "✅"
                } else {
                    "💀"
                };
                format!(
                    "{status} {}: {}",
                    run.session.name_of(p),
                    game.role_of(p).unwrap_or("不明")
                )
            })
            .collect::<Vec<_>>()
    });
    sections.push(format!("**役職**\n{}", role_lines.join("\n")));
    let mut body = sections.join("\n\n");
    while body.chars().count() > 3900 && sections.len() > 1 {
        sections.remove(0);
        trimmed = true;
        body = sections.join("\n\n");
    }
    if trimmed {
        body = format!("（長いので一部の記録を省いています）\n\n{body}");
    }
    Some(body)
}

// ---------------------------------------------------------------------------
// 対局ループ（元: gameloop.py の _start_game_loop）
// ---------------------------------------------------------------------------

/// リア充・貴族・奴隷のペア情報を DM する（元: _start_game_loop の DM 部）。
async fn send_pair_dms(run: &Run<'_>) {
    let dms: Vec<(u64, String)> = run.session.with_game(|game| {
        let mut out = Vec::new();
        for &p in &game.players {
            match game.role_of(p) {
                Some(logic::LOVERS) => {
                    for &(a, b) in &game.riacchu_pairs {
                        if a == p || b == p {
                            let other = if a == p { b } else { a };
                            out.push((
                                p,
                                format!("あなたの相方は {} さんです。", run.session.name_of(other)),
                            ));
                        }
                    }
                }
                Some(logic::NOBLE) => {
                    if let Some(&slave) = game.kizoku_slave.get(&p) {
                        out.push((
                            p,
                            format!("あなたの奴隷は {} さんです。", run.session.name_of(slave)),
                        ));
                    }
                }
                Some(logic::SLAVE) => {
                    for (&kizoku, &slave) in &game.kizoku_slave {
                        if slave == p {
                            out.push((
                                p,
                                format!(
                                    "あなたのご主人様（貴族）は {} さんです。",
                                    run.session.name_of(kizoku)
                                ),
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        out
    });
    for (user_id, text) in dms {
        send_dm(run.http, user_id, &text).await;
    }
}

/// 最終役職開示パネル（元: results.py の _announce_final_roles）。
/// 再戦ボタンの付いたパネルメッセージを返す。
async fn announce_final_roles(run: &Run<'_>) -> Result<Message, Error> {
    let lines = run.session.with_game(|game| {
        let ids: Vec<u64> = game.players.clone();
        for &p in &ids {
            game.check_and_reveal_ura(p, logic::RevealEvent::End);
        }
        ids.iter()
            .map(|&p| {
                let status = if game.alive_players.contains(&p) {
                    "✅"
                } else {
                    "💀"
                };
                format!(
                    "{status} **{}**: {}",
                    run.session.name_of(p),
                    game.role_of(p).unwrap_or("不明")
                )
            })
            .collect::<Vec<_>>()
    });
    run.send_builder(
        CreateMessage::new()
            .embed(
                CreateEmbed::new()
                    .title("最終役職開示")
                    .description(lines.join("\n")),
            )
            .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                "jinrou:replay",
            )
            .label("再戦")
            .style(ButtonStyle::Primary)])]),
    )
    .await
}

/// 対局本体。終了後は再戦パネルを返す（対局が始まらなかったら None）。
async fn game_loop(run: &Run<'_>) -> Result<Option<Message>, Error> {
    let player_count = run.session.with_game(|g| g.players.len());
    if player_count < logic::MIN_PLAYERS {
        run.send("参加者が5人未満のため、ゲームを中止します。")
            .await?;
        run.session.with_game(|g| g.is_running = false);
        return Ok(None);
    }
    run.session.with_game(|game| {
        game.alive_players = game.players.clone();
        game.started = true;
    });
    // AI 補完戦は固定プリセットで配る（元: lifecycle.assign_roles）。
    let ai_enabled = run.session.ai.lock().unwrap().enabled;
    if ai_enabled {
        run.with_rng(|rng| {
            run.session
                .with_game(|g| ai_fill::assign_preset_roles(g, rng))
        });
    } else {
        run.with_rng(|rng| run.session.with_game(|g| logic::assign_roles(g, rng)));
    }
    let ai_state = run.session.ai.lock().unwrap().clone();
    let (roles_list, mentions) = run.session.with_game(|game| {
        let mentions = game
            .players
            .iter()
            .map(|&p| {
                if ai_state.is_ai(p) {
                    format!("🤖{}", run.name(p))
                } else {
                    format!("<@{p}>")
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        let list = if logic::mokumoku_active(
            game.alive_with_role(logic::MOKUMOKU) > 0,
            game.mokumoku_turns,
        ) {
            "（もくもくにより非公開）".to_string()
        } else {
            let mut seen: Vec<&str> = Vec::new();
            for &p in &game.players {
                let shown = game.display_role(p, false);
                if !seen.contains(&shown) {
                    seen.push(shown);
                }
            }
            seen.join(" / ")
        };
        (list, mentions)
    });
    run.send_builder(
        CreateMessage::new()
            .embed(CreateEmbed::new().title("ゲーム開始").description(format!(
                "{mentions}\n今回の役職内訳: {roles_list}\n下のボタンで自分の役職確認を行ってください。"
            )))
            .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                "jinrou:rolecheck",
            )
            .label("役職確認")
            .style(ButtonStyle::Primary)])]),
    )
    .await?;
    // フェーズ境界スナップショット（元: assign_roles 直後）。
    snapshot::save_boundary(&run.deps.game_restore, &run.session, "roles_assigned");
    send_pair_dms(run).await;
    discussion(
        run,
        night_consts::DISCUSSION_SECONDS,
        "特別ディスカッション",
    )
    .await?;
    let mut recorded = false;
    let mut hage_recorded = false;
    play_loop(run, &mut recorded, &mut hage_recorded).await?;
    finish_game(run, recorded, hage_recorded).await
}

/// 昼の進行（議長リセット→議論→投票→記録→vote_done 保存）。
/// 元: gameloop.py の昼パート。対局を終える事情があれば Ended。
enum DayFlow {
    Continue,
    Ended,
}

async fn day_segment(run: &Run<'_>, hage_recorded: &mut bool) -> Result<DayFlow, Error> {
    run.session.with_game(|game| {
        game.chairman_ketsugu_target = None;
        game.chairman_forced_vote = false;
    });
    discussion(
        run,
        night_consts::DISCUSSION_SECONDS,
        "昼のディスカッション",
    )
    .await?;
    if run.stop() {
        return Ok(DayFlow::Ended);
    }
    let before_vote: HashSet<u64> = run
        .session
        .with_game(|g| g.alive_players.iter().copied().collect());
    let forced = run.session.with_game(|g| g.chairman_forced_vote);
    let hage = if forced {
        run.session.with_game(|g| g.chairman_forced_vote = false);
        chairman_vote_phase(run).await?
    } else {
        voting_phase(run).await?
    };
    let executed: Vec<u64> = run.session.with_game(|game| {
        game.players
            .iter()
            .copied()
            .filter(|p| before_vote.contains(p) && !game.alive_players.contains(p))
            .collect()
    });
    record_day_review(run, &executed);
    // フェーズ境界スナップショット（元: record_day の直後）。
    snapshot::save_boundary(&run.deps.game_restore, &run.session, "vote_done");
    if hage {
        *hage_recorded = true;
        return Ok(DayFlow::Ended);
    }
    if run.stop() {
        return Ok(DayFlow::Ended);
    }
    Ok(DayFlow::Continue)
}

/// 夜→勝敗判定→day_start 保存→昼→勝敗判定の主ループ
/// （元: gameloop.py の run_game_loop の while 部）。
async fn play_loop(
    run: &Run<'_>,
    recorded: &mut bool,
    hage_recorded: &mut bool,
) -> Result<(), Error> {
    loop {
        if run.stop() {
            break;
        }
        night_phase(run).await?;
        if run.stop() {
            break;
        }
        if check_victory(run, recorded).await? {
            break;
        }
        // フェーズ境界スナップショット（元: 夜が明けて昼に入る時点）。
        snapshot::save_boundary(&run.deps.game_restore, &run.session, "day_start");
        match day_segment(run, hage_recorded).await? {
            DayFlow::Ended => break,
            DayFlow::Continue => {}
        }
        if check_victory(run, recorded).await? {
            break;
        }
    }
    Ok(())
}

/// 終了処理（元: gameloop.py の finally 相当＋最終開示）。
/// 再戦パネルを返す（役職が配られていなければ None）。
async fn finish_game(
    run: &Run<'_>,
    recorded: bool,
    hage_recorded: bool,
) -> Result<Option<Message>, Error> {
    let end_user = run.session.end_request.lock().unwrap().take();
    if let Some(user) = end_user {
        if !recorded && !hage_recorded {
            let winner = run
                .session
                .with_game(|g| logic::surrender_winner_is_wolf(g, user));
            if let Some(winner_is_wolf) = winner {
                let ai_enabled = run.session.ai.lock().unwrap().enabled;
                if ai_enabled {
                    let ai = run.session.ai.lock().unwrap().clone();
                    run.session.with_game(|g| {
                        record_team_result_ai(&run.deps, run.guild_id, g, winner_is_wolf, &ai)
                    });
                } else {
                    run.session.with_game(|g| {
                        record_team_result(&run.deps, run.guild_id, g, winner_is_wolf)
                    });
                }
            }
        }
    }
    run.session.with_game(|game| {
        game.silenced_players.clear();
        game.in_discussion = false;
        game.in_night_phase = false;
        game.started = false;
    });
    // 対局が終わったらスナップショットは消す（元: clear_safely）。
    snapshot::clear_snapshot(&run.deps.game_restore, &run.session);
    let has_roles = run.session.with_game(|g| !g.roles.is_empty());
    let mut replay_panel = None;
    if has_roles {
        replay_panel = Some(announce_final_roles(run).await?);
        if let Some(body) = build_review_body(run) {
            run.send_panel("振り返り表", &body, vec![]).await?;
        }
    }
    run.session.with_game(|g| g.is_running = false);
    Ok(replay_panel)
}

/// スナップショットからの再開ループ（元: gameloop.resume_game_loop）。
/// 境界ごとに開始フェーズが変わる以外は通常対局と同じ部品で回す。
async fn resume_loop(run: &Run<'_>, boundary: &str) -> Result<Option<Message>, Error> {
    let mut recorded = false;
    let mut hage_recorded = false;
    match boundary {
        "roles_assigned" => {
            // 役職を配った直後: 特別ディスカッションから。
            discussion(
                run,
                night_consts::DISCUSSION_SECONDS,
                "特別ディスカッション",
            )
            .await?;
        }
        "day_start" => {
            // 夜が明けて昼に入る時点: 昼の議論から。
            match day_segment(run, &mut hage_recorded).await? {
                DayFlow::Ended => return finish_game(run, recorded, hage_recorded).await,
                DayFlow::Continue => {}
            }
            if check_victory(run, &mut recorded).await? {
                return finish_game(run, recorded, hage_recorded).await;
            }
        }
        "vote_done" => {
            // 投票が確定した直後: 勝敗判定から。
            if check_victory(run, &mut recorded).await? {
                return finish_game(run, recorded, hage_recorded).await;
            }
        }
        _ => {
            // night_start: そのまま夜から（night_phase 冒頭で境界を
            // 保存し直す。原本の run_night_phase も同じ）。
        }
    }
    play_loop(run, &mut recorded, &mut hage_recorded).await?;
    finish_game(run, recorded, hage_recorded).await
}

/// スナップショットからの対局復旧（元: gameloop.restore_jinrou_sessions /
/// _restore_jinrou_session）。成功したら再開パネルを送り、対局タスクを
/// 起動して true。失敗時は false（呼び出し側がエントリを破棄する）。
pub async fn restore_session(
    http: &serenity::Context,
    data: &Data,
    channel_id: u64,
    guild_id: u64,
    state: &crate::logic::support::common::Json,
) -> bool {
    use crate::logic::support::common::Json;
    let boundary = match state.get("boundary") {
        Some(Json::Str(text)) => text.clone(),
        _ => return false,
    };
    if !snapshot::BOUNDARIES.contains(&boundary.as_str()) {
        return false;
    }
    if data
        .jinrou_sessions
        .lock()
        .unwrap()
        .contains_key(&channel_id)
    {
        return false;
    }
    let host_id = match state.get("host_id") {
        Some(Json::Int(n)) if *n > 0 => *n as u64,
        _ => 0,
    };
    let session = Arc::new(JinrouSession::new(guild_id, channel_id, host_id));
    if !snapshot::apply_state(&session, state) {
        return false;
    }
    {
        let mut map = data.jinrou_sessions.lock().unwrap();
        if map.contains_key(&channel_id) {
            return false;
        }
        map.insert(channel_id, session.clone());
    }
    // 再開パネル（元: _restore_jinrou_session の RoleCheckView 付き送信）。
    let ai_state = session.ai.lock().unwrap().clone();
    let (mentions, day_count) = session.with_game(|game| {
        let mentions = game
            .players
            .iter()
            .map(|&p| {
                if ai_state.is_ai(p) {
                    format!("🤖{}", session.name_of(p))
                } else {
                    format!("<@{p}>")
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        (mentions, game.day_count)
    });
    let body = format!(
        "{mentions}\n{} 再起動前に進行中だった人狼を、{}（第{day_count}日）から再開します。\n※ フェーズの途中経過（その夜のアクションや発言）は失われ、直近の境界まで巻き戻っています。役職は「役職確認」ボタンで確認し直してください。",
        crate::logic::support::emojis::RESTART,
        snapshot::boundary_label(&boundary),
    );
    let sent = serenity::ChannelId::new(channel_id)
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("人狼を再開します")
                        .description(body),
                )
                .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                    "jinrou:rolecheck",
                )
                .label("役職確認")
                .style(ButtonStyle::Primary)])]),
        )
        .await;
    if sent.is_err() {
        data.jinrou_sessions.lock().unwrap().remove(&channel_id);
        return false;
    }
    // 対局タスク（Deps を所有して回す）。
    let deps = jinrou_deps(data);
    let http = http.clone();
    tokio::spawn(async move {
        let run = Run::from_parts(
            &http,
            deps.clone(),
            serenity::ChannelId::new(channel_id),
            guild_id,
            session,
        );
        if let Ok(Some(panel)) = resume_loop(&run, &boundary).await {
            let _ = continue_replays(&run, panel).await;
        }
        deps.sessions.lock().unwrap().remove(&channel_id);
    });
    true
}

/// 再戦ボタンを待つ（元: views.py の ReplayView、timeout=300）。
/// ホストが押したら true。
async fn wait_replay(run: &Run<'_>, panel: &Message) -> Result<bool, Error> {
    let host_id = run.session.with_game(|g| g.host_id).unwrap_or(0);
    let mut elapsed = 0u64;
    while elapsed < 300 {
        let mut stream = Box::pin(
            panel
                .await_component_interactions(&run.shard)
                .timeout(Duration::from_secs(10))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            if interaction.data.custom_id != "jinrou:replay" {
                continue;
            }
            if interaction.user.id.get() != host_id {
                ephemeral_text(
                    run.http,
                    &interaction,
                    "再戦を開始できるのはゲームを起動した人のみです。",
                )
                .await?;
                continue;
            }
            board::defer_update(run.http, &interaction).await?;
            let mut panel = panel.clone();
            let _ = panel
                .edit(run.http, EditMessage::new().components(vec![]))
                .await;
            return Ok(true);
        }
        elapsed += 10;
    }
    Ok(false)
}

/// 再戦時の募集ノート（元: ReplayView の note）。
fn replay_note(run: &Run<'_>) -> String {
    run.session.with_game(|game| {
        let req = if game.required_roles.is_empty() {
            "なし".to_string()
        } else {
            game.required_roles.join("、")
        };
        let exc = if game.excluded_roles.is_empty() {
            "なし".to_string()
        } else {
            game.excluded_roles.join("、")
        };
        format!("再戦開始！ 必須: {req} / 除外: {exc}")
    })
}

/// 再戦の準備（前回と同じ設定で新しいゲームを用意する。
/// 元: ReplayView._on_replay の game 作り直し）。
fn reset_for_replay(run: &Run<'_>) {
    run.session.with_game(|game| {
        let mode = game.game_mode;
        let required = game.required_roles.clone();
        let excluded = game.excluded_roles.clone();
        let host_id = game.host_id;
        game.reset_for_new_game();
        game.is_running = true;
        game.game_mode = mode;
        game.required_roles = required;
        game.excluded_roles = excluded;
        game.host_id = host_id;
    });
    {
        let mut review = run.session.review.lock().unwrap();
        review.entries.clear();
        review.divines.clear();
    }
    // AI 補完の状態も作り直す（Python 版は新しい game になる）。
    run.session.ai.lock().unwrap().reset();
}

/// 再戦ボタン→募集→対局を繰り返す。
async fn continue_replays(run: &Run<'_>, panel: Message) -> Result<(), Error> {
    let mut panel = panel;
    loop {
        if !wait_replay(run, &panel).await? {
            return Ok(());
        }
        reset_for_replay(run);
        let note = replay_note(run);
        let Some(_members) = recruit_phase(run, Some(&note)).await? else {
            return Ok(());
        };
        let Some(next) = game_loop(run).await? else {
            return Ok(());
        };
        panel = next;
    }
}

/// 募集→対局→再戦の全体を回す。
async fn run_all(run: &Run<'_>, first_note: Option<String>) -> Result<(), Error> {
    let Some(_members) = recruit_phase(run, first_note.as_deref()).await? else {
        return Ok(());
    };
    let Some(panel) = game_loop(run).await? else {
        return Ok(());
    };
    continue_replays(run, panel).await
}

// ---------------------------------------------------------------------------
// 入口（スラッシュコマンド / ハブ）
// ---------------------------------------------------------------------------

/// ハブからの開始結果。
pub enum HubStart {
    /// 対局まで進んだのでハブを閉じる。
    Started,
    /// 設定の中止などでハブに戻る。
    Continue,
}

/// 人狼を始めます（元: JinrouCog.start_recruit のローカル対局）
#[poise::command(slash_command, rename = "jinrou")]
pub async fn jinrou(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let host_id = ctx.author().id.get();
    let Some(session) = register_session(ctx.data(), guild_id, channel_id, host_id) else {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にゲームが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    session.set_name(host_id, ctx.author().name.clone());
    let run = Run::new(ctx, session, guild_id);
    let result = async {
        let (embed, components) = setup_stage1();
        let handle = ctx
            .send(
                poise::CreateReply::default()
                    .embed(embed)
                    .components(components)
                    .ephemeral(true),
            )
            .await?;
        let message_id = handle.message().await?.id;
        let Some(done) = setup_phase(&run, message_id, host_id).await else {
            return Ok(());
        };
        apply_setup(&run, &done);
        run_all(&run, None).await
    }
    .await;
    unregister_session(ctx.data(), channel_id);
    result
}

/// ハブの人狼詳細画面「募集する」から呼ばれる開始処理。
/// 設定パネルは押した本人への ephemeral 応答として出す（原本どおり）。
pub async fn start_from_hub(
    ctx: Context<'_>,
    hub_message: &Message,
    interaction: &ComponentInteraction,
    mode: &str,
) -> Result<HubStart, Error> {
    let http = ctx.serenity_context();
    let channel_id = interaction.channel_id.get();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let host_id = interaction.user.id.get();
    let is_global = mode == "global";
    if is_global {
        // 進行中のグローバル対局があれば、このチャンネルを参加
        // チャンネルへ加えて合流パネルを出す（元: start_recruit の
        // グローバル分岐。参加ボタンは永続ハンドラが受ける）。
        let existing = ctx
            .data()
            .jinrou_global
            .lock()
            .unwrap()
            .clone()
            .filter(|session| session.with_game(|g| g.is_running));
        if let Some(session) = existing {
            {
                let mut channels = session.channels.lock().unwrap();
                if !channels.contains(&channel_id) {
                    channels.push(channel_id);
                }
            }
            let origin = session.channel_id;
            serenity::ChannelId::new(channel_id)
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("グローバル人狼ゲーム（合流）")
                                .description("既に他サーバーで起動中のグローバル人狼ゲームがあります。\n参加ボタンを押して合流してください。"),
                        )
                        .components(vec![CreateActionRow::Buttons(vec![
                            CreateButton::new(format!("jinrou:global:join:{origin}"))
                                .label("参加する")
                                .style(ButtonStyle::Success),
                        ])]),
                )
                .await?;
            return Ok(HubStart::Started);
        }
    }
    let Some(session) = register_session(ctx.data(), guild_id, channel_id, host_id) else {
        ephemeral_text(
            http,
            interaction,
            "このチャンネルでは既にゲームが進行中です。",
        )
        .await?;
        return Ok(HubStart::Continue);
    };
    if is_global {
        session.with_game(|g| g.is_global = true);
        *ctx.data().jinrou_global.lock().unwrap() = Some(session.clone());
    }
    let session_ref = session.clone();
    session.set_name(host_id, display_name(interaction));
    let run = Run::new(ctx, session, guild_id);
    let (embed, components) = setup_stage1();
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .components(components)
                    .ephemeral(true),
            ),
        )
        .await?;
    let message_id = interaction.get_response(http).await?.id;
    let Some(done) = setup_phase(&run, message_id, host_id).await else {
        unregister_session(ctx.data(), channel_id);
        clear_global_registration(ctx.data(), &session_ref);
        return Ok(HubStart::Continue);
    };
    apply_setup(&run, &done);
    // ハブはここで閉じる（他のゲームの recruit と同じ）。
    let mut hub_message = hub_message.clone();
    let _ = hub_message
        .edit(http, EditMessage::new().components(vec![]))
        .await;
    let result = run_all(&run, None).await;
    unregister_session(ctx.data(), channel_id);
    clear_global_registration(ctx.data(), &session_ref);
    result?;
    Ok(HubStart::Started)
}

/// グローバル対局の登録を（自分が登録したものなら）外す。
fn clear_global_registration(data: &Data, session: &Arc<JinrouSession>) {
    let mut global = data.jinrou_global.lock().unwrap();
    if global
        .as_ref()
        .is_some_and(|current| Arc::ptr_eq(current, session))
    {
        *global = None;
    }
}
