//! 四目並べの Discord 配線。
//! 元: core/game/connect4/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction, mode, difficulty)`
//! が呼ばれ、対人戦は募集ロビー（30秒・2人）、CPU 戦は即開始する。
//! ここでは `/connect4` スラッシュコマンドから同じ進行を行い、
//! 引数 `cpu` / `difficulty` でモードと難易度を受ける。
//! 盤面は PIL 版と同じ 468×434 の PNG を shared/image 基盤で描き、
//! 移動は列セレクト。手番は60秒で、時間切れはランダムな列に落とす。
//! 対人戦の結果は party_ranking の勝数と Elo レートに記録する。
//!
//! TODO(未移植への依存):
//! - 再起動復旧（restore_after_restart）は未配線。ただしチェックポイント
//!   の保存と終了時の掃除は Python 版と同じ形式
//!   （data/game_restore.json の "connect4" セクション）で行う。
//! - パネルは Components V2 の代替として Embed＋セレクトで送る。

use std::collections::HashMap;
use std::time::Duration;

use image::RgbaImage;
use imageproc::drawing::{draw_filled_circle_mut, draw_hollow_circle_mut};
use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use serenity::{
    ComponentInteraction, CreateActionRow, CreateEmbed, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, Message,
};

use crate::features::{Context, Error, RestoreCtx};
use crate::logic::game::connect4::{
    choose_ai_move_with_depth, drop, drop_row, is_full, legal_moves, new_board, winner, Board,
    Cell, COLS, ROWS,
};
use crate::logic::game::hub::elo::{format_draw_line, format_match_line};
use crate::logic::support::common::Json;
use crate::shared::image::{draw_text_centered, rgba, to_png_bytes, TextFont};

use super::board::{
    board_attachment, clear_session, defer_update, edit_board_panel, load_board_font,
    member_ref_json, save_session, select_value,
};
use super::current_month_key;
use super::lobby::{respond_ephemeral, run_lobby, LobbyMember};

pub const GAME_ID: &str = "connect4";
const RECRUIT_SECONDS: u64 = 30;
const TURN_SECONDS: u64 = 60;
const CELL_PX: u32 = 64;
const WIDTH: u32 = CELL_PX * COLS as u32 + 20;
const HEIGHT: u32 = CELL_PX * ROWS as u32 + 50;
const BOARD_FILE: &str = "connect4_board.png";
const ONLY_CURRENT: &str = "現在の手番のプレイヤーだけが選択できます。";

// ---------------------------------------------------------------------------
// 盤面描画（元: render_board_image）
// ---------------------------------------------------------------------------

fn cell_char(cell: Cell) -> char {
    match cell {
        Cell::Empty => '.',
        Cell::Red => 'R',
        Cell::Yellow => 'Y',
    }
}

/// 盤面を Python 版の文字列表現にする（復旧保存用）。
pub fn board_rows(board: &Board) -> Vec<String> {
    board
        .iter()
        .map(|row| row.iter().map(|&c| cell_char(c)).collect())
        .collect()
}

fn cell_center(row: usize, col: usize) -> (i32, i32) {
    (
        20 + col as i32 * CELL_PX as i32 + CELL_PX as i32 / 2,
        40 + row as i32 * CELL_PX as i32 + CELL_PX as i32 / 2,
    )
}

/// 盤面 PNG（468×434）。座標系・色は Python 版どおり。
pub fn render_board(
    board: &Board,
    last: Option<(usize, usize)>,
    font: Option<&TextFont>,
) -> Vec<u8> {
    // 背景は縦グラデーション。
    let mut img = RgbaImage::new(WIDTH, HEIGHT);
    for y in 0..HEIGHT {
        let t = y as f32 / (HEIGHT - 1) as f32;
        let color = rgba((
            (52.0 - 20.0 * t) as u8,
            (102.0 - 34.0 * t) as u8,
            (205.0 - 45.0 * t) as u8,
        ));
        for x in 0..WIDTH {
            img.put_pixel(x, y, color);
        }
    }
    if let Some(font) = font {
        for c in 0..COLS {
            let (cx, _) = cell_center(0, c);
            draw_text_centered(
                &mut img,
                cx,
                12,
                &(c + 1).to_string(),
                font,
                20.0,
                rgba((255, 255, 255)),
            );
        }
    }
    for (r, row) in board.iter().enumerate() {
        for (c, &cell) in row.iter().enumerate() {
            let (cx, cy) = cell_center(r, c);
            match cell {
                Cell::Empty => {
                    draw_filled_circle_mut(&mut img, (cx, cy), 26, rgba((19, 38, 92)));
                    draw_hollow_circle_mut(&mut img, (cx, cy), 26, rgba((16, 34, 84)));
                }
                cell => {
                    let (base, dark) = if cell == Cell::Red {
                        (rgba((228, 52, 52)), rgba((150, 26, 26)))
                    } else {
                        (rgba((250, 205, 55)), rgba((176, 138, 20)))
                    };
                    draw_filled_circle_mut(&mut img, (cx, cy + 2), 26, dark);
                    draw_filled_circle_mut(&mut img, (cx, cy), 26, base);
                    draw_hollow_circle_mut(&mut img, (cx, cy), 26, dark);
                }
            }
            if last == Some((r, c)) {
                draw_hollow_circle_mut(&mut img, (cx, cy), 29, rgba((255, 255, 255)));
                draw_filled_circle_mut(&mut img, (cx, cy), 5, rgba((30, 30, 30)));
            }
        }
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------------
// 純粋ヘルパー（文面・状態）
// ---------------------------------------------------------------------------

/// プレイヤー表示（Python 版 player_label）。
pub fn player_label(user_id: Option<u64>) -> String {
    match user_id {
        Some(id) => format!("<@{id}>"),
        None => "CPU".to_string(),
    }
}

/// 手番本文（Python 版 _play_loop の body）。
pub fn turn_body(session: &Session) -> String {
    let (label, mark) = if session.turn == Cell::Red {
        (player_label(Some(session.red)), "赤 🔴")
    } else {
        (player_label(session.yellow), "黄 🟡")
    };
    format!("{label} さんの番（{mark}）。\n落とす列 X をセレクトで選んでください。")
}

/// CPU の探索深さ（Python 版 _play_loop: 難易度で 2 / 4 / 6）。
pub fn cpu_depth(difficulty: i64) -> i32 {
    if difficulty <= 3 {
        2
    } else if difficulty <= 7 {
        4
    } else {
        6
    }
}

/// 対局状態。
pub struct Session {
    pub board: Board,
    /// 先手（赤）のユーザー ID。
    pub red: u64,
    /// 後手（黄）のユーザー ID。None は CPU。
    pub yellow: Option<u64>,
    pub turn: Cell,
    pub last_move: Option<(usize, usize)>,
    pub difficulty: i64,
    pub host_id: u64,
    pub names: HashMap<u64, String>,
}

impl Session {
    pub fn cpu_mode(&self) -> bool {
        self.yellow.is_none()
    }

    fn current_user(&self) -> Option<u64> {
        if self.turn == Cell::Red {
            Some(self.red)
        } else {
            self.yellow
        }
    }
}

/// 復旧スナップショットの state（Python 版 _save_snapshot の形式）。
pub fn state_json(session: &Session) -> Json {
    let player_ref = |uid: Option<u64>| match uid {
        Some(id) => member_ref_json(id, session.names.get(&id).map(String::as_str).unwrap_or("")),
        None => Json::Null,
    };
    Json::Obj(vec![
        (
            "mode".to_string(),
            Json::Str(if session.cpu_mode() { "cpu" } else { "human" }.to_string()),
        ),
        ("difficulty".to_string(), Json::Int(session.difficulty)),
        ("host_id".to_string(), Json::Int(session.host_id as i64)),
        (
            "players".to_string(),
            Json::Obj(vec![
                ("red".to_string(), player_ref(Some(session.red))),
                ("yellow".to_string(), player_ref(session.yellow)),
            ]),
        ),
        (
            "board".to_string(),
            Json::Arr(
                board_rows(&session.board)
                    .into_iter()
                    .map(Json::Str)
                    .collect(),
            ),
        ),
        (
            "turn".to_string(),
            Json::Str(
                if session.turn == Cell::Red {
                    "red"
                } else {
                    "yellow"
                }
                .to_string(),
            ),
        ),
        (
            "last_move".to_string(),
            match session.last_move {
                Some((r, c)) => Json::Arr(vec![Json::Int(r as i64), Json::Int(c as i64)]),
                None => Json::Null,
            },
        ),
    ])
}

/// 対人戦の結果記録（元: record_result）。付け加えるレート行を返す。
fn record_result(data: &RestoreCtx, guild_id: u64, session: &Session) -> String {
    let Some(yellow) = session.yellow else {
        return String::new();
    };
    let red = session.red;
    match winner(&session.board) {
        None => {
            let result = data.elo.lock().unwrap().record_draw(
                guild_id as i64,
                GAME_ID,
                red as i64,
                yellow as i64,
            );
            format_draw_line(red as i64, yellow as i64, result.as_ref())
        }
        Some(cell) => {
            let (w, l) = if cell == Cell::Red {
                (red, yellow)
            } else {
                (yellow, red)
            };
            data.party_ranking.lock().unwrap().record_win(
                guild_id as i64,
                w as i64,
                GAME_ID,
                &current_month_key(),
            );
            let result =
                data.elo
                    .lock()
                    .unwrap()
                    .record_match(guild_id as i64, GAME_ID, w as i64, l as i64);
            format_match_line(w as i64, l as i64, result.as_ref())
        }
    }
}

/// 終了本文（Python 版 _play_loop の outcome）。
pub fn outcome_text(data: &RestoreCtx, guild_id: u64, session: &Session) -> String {
    let mut outcome = match winner(&session.board) {
        None => "引き分けです。".to_string(),
        Some(cell) => {
            let label = if cell == Cell::Red {
                player_label(Some(session.red))
            } else {
                player_label(session.yellow)
            };
            let mark = if cell == Cell::Red {
                "赤 🔴"
            } else {
                "黄 🟡"
            };
            format!("勝者: {label}（{mark}）")
        }
    };
    let rating_line = record_result(data, guild_id, session);
    if !rating_line.is_empty() {
        outcome += &format!("\n{rating_line}");
    }
    if session.cpu_mode() {
        outcome += "\n（CPU戦はランキングに記録されません）";
    }
    outcome
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

fn panel_embed(body: &str, title: Option<&str>) -> CreateEmbed {
    let mut embed = CreateEmbed::new()
        .description(body)
        .image(format!("attachment://{BOARD_FILE}"));
    if let Some(title) = title {
        embed = embed.title(title);
    }
    embed
}

fn move_components(board: &Board) -> Vec<CreateActionRow> {
    let options = legal_moves(board)
        .into_iter()
        .map(|c| CreateSelectMenuOption::new(format!("X={}", c + 1), c.to_string()))
        .collect::<Vec<_>>();
    vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new("connect4:col", CreateSelectMenuKind::String { options })
            .placeholder("落とす列 X を選んでください"),
    )]
}

/// 四目並べの募集と対戦を進行します（元: Connect4.start_recruit）
#[poise::command(slash_command, rename = "connect4")]
pub async fn connect4(
    ctx: Context<'_>,
    #[description = "CPU対戦にするかどうか"] cpu: Option<bool>,
    #[description = "CPUの難易度（1〜10、既定5）"] difficulty: Option<i64>,
) -> Result<(), Error> {
    start_from_hub(
        ctx,
        cpu.unwrap_or(false),
        difficulty.unwrap_or(5).clamp(1, 10),
    )
    .await
}

/// ハブからの開始（元: start_recruit）
pub async fn start_from_hub(
    ctx: Context<'_>,
    cpu_mode: bool,
    difficulty: i64,
) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().connect4_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にゲーム中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx, cpu_mode, difficulty).await;
    ctx.data()
        .connect4_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

async fn run_recruit(ctx: Context<'_>, cpu_mode: bool, difficulty: i64) -> Result<(), Error> {
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let host = LobbyMember {
        user_id: ctx.author().id.get(),
        name: ctx.author().name.clone(),
    };
    let host_id = host.user_id;
    let mut names = HashMap::new();
    names.insert(host_id, host.name.clone());

    let (red, yellow) = if cpu_mode {
        ctx.send(poise::CreateReply::default().content(format!(
            "四目並べCPU対戦（難易度 {difficulty}/10）を開始します。"
        )))
        .await?;
        (host_id, None)
    } else {
        let http = ctx.serenity_context();
        let shard = ctx.serenity_context().shard.clone();
        let note = move |members: &[LobbyMember]| {
            format!(
                "<@{host_id}> さんが募集中です。\n{RECRUIT_SECONDS}秒以内に参加してください（2人対戦）。\n参加者（{}名）: {}",
                members.len(),
                members
                    .iter()
                    .map(|m| format!("<@{}>", m.user_id))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        };
        let no_hook = |_: u64| None;
        let (outcome, lobby_msg) = run_lobby(
            http,
            &shard,
            channel_id,
            host,
            "四目並べ 参加者募集",
            &note,
            RECRUIT_SECONDS,
            2,
            &no_hook,
        )
        .await?;
        if outcome.cancelled {
            return Ok(());
        }
        if outcome.members.len() != 2 {
            channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .content("参加者が2人集まらなかったため、四目並べを開始できませんでした。"),
                )
                .await?;
            return Ok(());
        }
        let _ = lobby_msg.delete(http).await;
        for member in &outcome.members {
            names.insert(member.user_id, member.name.clone());
        }
        (outcome.members[0].user_id, Some(outcome.members[1].user_id))
    };

    let session = Session {
        board: new_board(),
        red,
        yellow,
        turn: Cell::Red,
        last_move: None,
        difficulty,
        host_id,
        names,
    };
    run_game(ctx, guild_id, session).await
}

async fn run_game(ctx: Context<'_>, guild_id: u64, mut session: Session) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let font = load_board_font();
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(
                    "四目並べを開始します。赤（🔴）が先手です。先に4つ並べた方が勝ちです。",
                    None,
                ))
                .add_file(board_attachment(
                    render_board(&session.board, None, font.as_ref()),
                    BOARD_FILE,
                )),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    play_loop(ctx, guild_id, &mut session, &mut panel, &mut stream, &font).await?;
    let outcome = outcome_text(&ctx.data().restore_ctx(), guild_id, &session);
    edit_board_panel(
        http,
        &mut panel,
        panel_embed(&outcome, Some("四目並べ 終了")),
        vec![],
        Some(board_attachment(
            render_board(&session.board, session.last_move, font.as_ref()),
            BOARD_FILE,
        )),
    )
    .await?;
    clear_session(&ctx.data().restore_ctx(), GAME_ID, channel_id.get());
    Ok(())
}

enum TurnResult {
    Moved(usize),
    StreamEnd,
}

#[allow(clippy::too_many_arguments)]
async fn play_loop(
    ctx: Context<'_>,
    guild_id: u64,
    session: &mut Session,
    panel: &mut Message,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    font: &Option<TextFont>,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    loop {
        if winner(&session.board).is_some() || is_full(&session.board) {
            break;
        }
        save_session(
            &ctx.data().restore_ctx(),
            GAME_ID,
            channel_id.get(),
            guild_id,
            state_json(session),
        );
        // CPU の番。
        if session.turn == Cell::Yellow && session.cpu_mode() {
            let Some(col) = choose_ai_move_with_depth(
                &session.board,
                Cell::Yellow,
                cpu_depth(session.difficulty),
            ) else {
                break;
            };
            let row = drop_row(&session.board, col);
            drop(&mut session.board, col, Cell::Yellow);
            session.last_move = row.map(|r| (r, col));
            session.turn = Cell::Red;
            continue;
        }
        let uid = session.current_user().unwrap_or(0);
        edit_board_panel(
            http,
            panel,
            panel_embed(&turn_body(session), None),
            move_components(&session.board),
            Some(board_attachment(
                render_board(&session.board, session.last_move, font.as_ref()),
                BOARD_FILE,
            )),
        )
        .await?;
        let turn = tokio::time::timeout(
            Duration::from_secs(TURN_SECONDS),
            take_turn(http, session, stream),
        )
        .await;
        let col = match turn {
            Ok(TurnResult::Moved(col)) => col,
            Ok(TurnResult::StreamEnd) => break,
            Err(_) => {
                // 時間切れはランダムな列に落とす（Python 版どおり）。
                let moves = legal_moves(&session.board);
                let Some(&col) = moves.choose(&mut rand::thread_rng()) else {
                    break;
                };
                channel_id
                    .send_message(
                        http,
                        CreateMessage::new().content(format!(
                            "<@{uid}> さんは時間切れのため、ランダムな列（X={}）に落としました。",
                            col + 1
                        )),
                    )
                    .await?;
                col
            }
        };
        let row = drop_row(&session.board, col);
        drop(&mut session.board, col, session.turn);
        session.last_move = row.map(|r| (r, col));
        session.turn = session.turn.opponent();
    }
    Ok(())
}

/// 1 人の手番（列セレクト）。
async fn take_turn(
    http: &serenity::Context,
    session: &Session,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
) -> TurnResult {
    let uid = session.current_user().unwrap_or(0);
    loop {
        let Some(interaction) = stream.next().await else {
            return TurnResult::StreamEnd;
        };
        if interaction.user.id.get() != uid {
            let _ = respond_ephemeral(http, &interaction, ONLY_CURRENT).await;
            continue;
        }
        if interaction.data.custom_id != "connect4:col" {
            let _ = defer_update(http, &interaction).await;
            continue;
        }
        let col = select_value(&interaction).and_then(|v| v.parse::<usize>().ok());
        let _ = defer_update(http, &interaction).await;
        if let Some(col) = col {
            if drop_row(&session.board, col).is_some() {
                return TurnResult::Moved(col);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 再起動復旧（元: game_restore.restore_after_restart の connect4 分）
// ---------------------------------------------------------------------------

/// 保存 state から対局を組み直す（形式は [`state_json`] と対）。
pub fn session_from_state(state: &Json) -> Option<Session> {
    let players = state.get("players")?;
    let member = |v: &Json| -> Option<(u64, String)> {
        Some((
            j_int(v.get("id"))? as u64,
            j_str(v.get("name"))?.to_string(),
        ))
    };
    let (red, red_name) = member(players.get("red")?)?;
    let (yellow, yellow_name) = match players.get("yellow")? {
        Json::Null => (None, String::new()),
        v => {
            let (id, name) = member(v)?;
            (Some(id), name)
        }
    };
    let mut names = HashMap::new();
    names.insert(red, red_name);
    if let Some(y) = yellow {
        names.insert(y, yellow_name);
    }
    let mut board = new_board();
    for (r, row) in j_arr(state.get("board"))?.iter().enumerate() {
        for (c, ch) in j_str(Some(row))?.chars().enumerate() {
            board[r][c] = match ch {
                'R' => Cell::Red,
                'Y' => Cell::Yellow,
                _ => Cell::Empty,
            };
        }
    }
    let turn = if j_str(state.get("turn"))? == "yellow" {
        Cell::Yellow
    } else {
        Cell::Red
    };
    let last_move = match state.get("last_move")? {
        Json::Null => None,
        v => {
            let a = j_arr(Some(v))?;
            Some((j_int(a.first())? as usize, j_int(a.get(1))? as usize))
        }
    };
    Some(Session {
        board,
        red,
        yellow,
        turn,
        last_move,
        difficulty: j_int(state.get("difficulty"))?,
        host_id: j_int(state.get("host_id"))? as u64,
        names,
    })
}

fn j_int(v: Option<&Json>) -> Option<i64> {
    match v {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(n)) => Some(*n as i64),
        _ => None,
    }
}

fn j_str(v: Option<&Json>) -> Option<&str> {
    match v {
        Some(Json::Str(s)) => Some(s.as_str()),
        _ => None,
    }
}

fn j_arr(v: Option<&Json>) -> Option<&Vec<Json>> {
    match v {
        Some(Json::Arr(items)) => Some(items),
        _ => None,
    }
}

/// 復旧した四目並べセッション。対話は hub のステップ駆動で進める。
pub struct RestoredConnect4 {
    pub session: Session,
    pub guild_id: u64,
    pub panel: Message,
    font: Option<TextFont>,
}

impl RestoredConnect4 {
    fn board_png(&self) -> Vec<u8> {
        render_board(
            &self.session.board,
            self.session.last_move,
            self.font.as_ref(),
        )
    }
}

/// 復旧開始: 盤面パネルを出し直して手番を進める。
pub async fn restore_start(
    http: &serenity::Context,
    data: &RestoreCtx,
    guild_id: u64,
    channel_id: u64,
    state: &Json,
) -> Result<Option<RestoredConnect4>, Error> {
    let Some(session) = session_from_state(state) else {
        return Ok(None);
    };
    let font = load_board_font();
    let panel = serenity::ChannelId::new(channel_id)
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(&turn_body(&session), None))
                .components(move_components(&session.board))
                .add_file(board_attachment(
                    render_board(&session.board, session.last_move, font.as_ref()),
                    BOARD_FILE,
                )),
        )
        .await?;
    let mut restored = RestoredConnect4 {
        session,
        guild_id,
        panel,
        font,
    };
    restore_advance(http, data, &mut restored).await?;
    Ok(Some(restored))
}

/// 終了表示にしてスナップショットを消す（run_game の後段）。
async fn restore_finish(
    http: &serenity::Context,
    data: &RestoreCtx,
    restored: &mut RestoredConnect4,
) -> Result<(), Error> {
    let outcome = outcome_text(data, restored.guild_id, &restored.session);
    let png = restored.board_png();
    edit_board_panel(
        http,
        &mut restored.panel,
        panel_embed(&outcome, Some("四目並べ 終了")),
        vec![],
        Some(board_attachment(png, BOARD_FILE)),
    )
    .await?;
    clear_session(data, GAME_ID, restored.panel.channel_id.get());
    Ok(())
}

/// 手番を進められるだけ進める（CPU 手番・終了判定）。
/// true = 人間の手番待ちで継続、false = 終了した。
async fn restore_advance(
    http: &serenity::Context,
    data: &RestoreCtx,
    restored: &mut RestoredConnect4,
) -> Result<bool, Error> {
    let channel_id = restored.panel.channel_id.get();
    loop {
        if winner(&restored.session.board).is_some() || is_full(&restored.session.board) {
            restore_finish(http, data, restored).await?;
            return Ok(false);
        }
        save_session(
            data,
            GAME_ID,
            channel_id,
            restored.guild_id,
            state_json(&restored.session),
        );
        if restored.session.turn == Cell::Yellow && restored.session.cpu_mode() {
            let Some(col) = choose_ai_move_with_depth(
                &restored.session.board,
                Cell::Yellow,
                cpu_depth(restored.session.difficulty),
            ) else {
                restore_finish(http, data, restored).await?;
                return Ok(false);
            };
            let row = drop_row(&restored.session.board, col);
            drop(&mut restored.session.board, col, Cell::Yellow);
            restored.session.last_move = row.map(|r| (r, col));
            restored.session.turn = Cell::Red;
            continue;
        }
        let png = restored.board_png();
        edit_board_panel(
            http,
            &mut restored.panel,
            panel_embed(&turn_body(&restored.session), None),
            move_components(&restored.session.board),
            Some(board_attachment(png, BOARD_FILE)),
        )
        .await?;
        return Ok(true);
    }
}

/// 復旧セッションへの1インタラクション（take_turn の対話側）。
/// true = 継続、false = 終了した。
pub async fn restore_step(
    http: &serenity::Context,
    data: &RestoreCtx,
    restored: &mut RestoredConnect4,
    interaction: &ComponentInteraction,
) -> Result<bool, Error> {
    let uid = restored.session.current_user().unwrap_or(0);
    if interaction.user.id.get() != uid {
        respond_ephemeral(http, interaction, ONLY_CURRENT).await?;
        return Ok(true);
    }
    if interaction.data.custom_id != "connect4:col" {
        defer_update(http, interaction).await?;
        return Ok(true);
    }
    let col = select_value(interaction).and_then(|v| v.parse::<usize>().ok());
    defer_update(http, interaction).await?;
    let Some(col) = col else {
        return Ok(true);
    };
    if drop_row(&restored.session.board, col).is_none() {
        return Ok(true);
    }
    let row = drop_row(&restored.session.board, col);
    drop(&mut restored.session.board, col, restored.session.turn);
    restored.session.last_move = row.map(|r| (r, col));
    restored.session.turn = restored.session.turn.opponent();
    restore_advance(http, data, restored).await
}

/// 復旧セッションの手番時間切れ（run_game の時間切れ処理のステップ版）。
/// ランダムな列に落として手番を進める。true = 継続、false = 終了した。
pub async fn restore_timeout_step(
    http: &serenity::Context,
    data: &RestoreCtx,
    restored: &mut RestoredConnect4,
) -> Result<bool, Error> {
    let uid = restored.session.current_user().unwrap_or(0);
    let moves = legal_moves(&restored.session.board);
    let Some(&col) = moves.choose(&mut rand::thread_rng()) else {
        return restore_advance(http, data, restored).await;
    };
    let row = drop_row(&restored.session.board, col);
    drop(&mut restored.session.board, col, restored.session.turn);
    restored.session.last_move = row.map(|r| (r, col));
    restored.session.turn = restored.session.turn.opponent();
    restored
        .panel
        .channel_id
        .send_message(
            http,
            CreateMessage::new().content(format!(
                "<@{uid}> さんは時間切れのため、ランダムな列（X={}）に落としました。",
                col + 1
            )),
        )
        .await?;
    restore_advance(http, data, restored).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        let mut names = HashMap::new();
        names.insert(1u64, "host".to_string());
        names.insert(2u64, "guest".to_string());
        Session {
            board: new_board(),
            red: 1,
            yellow: Some(2),
            turn: Cell::Red,
            last_move: None,
            difficulty: 5,
            host_id: 1,
            names,
        }
    }

    #[test]
    fn board_rows_chars() {
        let mut board = new_board();
        drop(&mut board, 3, Cell::Red);
        drop(&mut board, 3, Cell::Yellow);
        let rows = board_rows(&board);
        assert_eq!(rows[5], "...R...");
        assert_eq!(rows[4], "...Y...");
        assert_eq!(rows[0], ".......");
    }

    #[test]
    fn turn_body_text() {
        let mut s = session();
        assert_eq!(
            turn_body(&s),
            "<@1> さんの番（赤 🔴）。\n落とす列 X をセレクトで選んでください。"
        );
        s.turn = Cell::Yellow;
        assert!(turn_body(&s).starts_with("<@2> さんの番（黄 🟡）。"));
    }

    #[test]
    fn cpu_depth_table() {
        assert_eq!(cpu_depth(1), 2);
        assert_eq!(cpu_depth(3), 2);
        assert_eq!(cpu_depth(4), 4);
        assert_eq!(cpu_depth(7), 4);
        assert_eq!(cpu_depth(8), 6);
        assert_eq!(cpu_depth(10), 6);
    }

    #[test]
    fn state_json_shape() {
        let s = session();
        let Json::Obj(pairs) = state_json(&s) else {
            panic!("object expected");
        };
        let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        assert_eq!(get("mode"), Some(&Json::Str("human".to_string())));
        assert_eq!(get("turn"), Some(&Json::Str("red".to_string())));
        let Some(Json::Arr(rows)) = get("board") else {
            panic!("board expected");
        };
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0], Json::Str(".......".to_string()));
    }

    #[test]
    fn render_board_png() {
        let mut board = new_board();
        drop(&mut board, 3, Cell::Red);
        let bytes = render_board(&board, Some((5, 3)), None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (468, 434));
    }

    #[test]
    fn move_components_only_legal_columns() {
        let mut board = new_board();
        for _ in 0..ROWS {
            drop(&mut board, 0, Cell::Red);
        }
        let rows = move_components(&board);
        let debug = format!("{:?}", rows[0]);
        // 満杯の列 X=1 は選択肢に入らない。
        assert!(!debug.contains("X=1"));
        assert!(debug.contains("X=2"));
    }
}
