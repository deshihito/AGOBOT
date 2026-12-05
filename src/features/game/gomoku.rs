//! 五目並べの Discord 配線。
//! 元: core/game/gomoku/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction, mode, difficulty)`
//! が呼ばれ、対人戦は募集ロビー（30秒・2人）、CPU 戦は即開始する。
//! ここでは `/gomoku` スラッシュコマンドから同じ進行を行い、
//! 引数 `cpu` / `difficulty` でモードと難易度を受ける。
//! 盤面は PIL 版と同じ 640×640 の PNG（木目調・座標・最終手マーカー）を
//! shared/image 基盤で描き、移動は X（横）→Y（縦）の2段セレクト。
//! 手番は60秒で、時間切れはランダムなマスに置く（Python 版どおり）。
//! 対人戦の結果は party_ranking の勝数と Elo レートに記録する。
//!
//! TODO(未移植への依存):
//! - 再起動復旧（restore_after_restart）は未配線。ただしチェックポイント
//!   の保存と終了時の掃除は Python 版と同じ形式
//!   （data/game_restore.json の "gomoku" セクション）で行う。
//! - 木目の生成（決定的乱数の横線）は簡略化し、板の継ぎ目と枠だけを
//!   描く。座標系・サイズ・石の見た目は Python 版どおり。
//! - パネルは Components V2 の代替として Embed＋セレクトで送る。

use std::collections::HashMap;
use std::time::Duration;

use image::RgbaImage;
use imageproc::drawing::{draw_filled_circle_mut, draw_hollow_circle_mut, draw_line_segment_mut};
use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use serenity::{
    ComponentInteraction, CreateActionRow, CreateEmbed, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, Message,
};

use crate::features::{Context, Error, RestoreCtx};
use crate::logic::game::gomoku::{
    candidates, choose_ai_move, is_full, legal_moves, new_board, winner, Board, Stone, SIZE,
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

pub const GAME_ID: &str = "gomoku";
const RECRUIT_SECONDS: u64 = 30;
const TURN_SECONDS: u64 = 60;
const IMG_SIZE: u32 = 640;
const MARGIN: f32 = 40.0;
const BOARD_FILE: &str = "gomoku_board.png";
const ONLY_CURRENT: &str = "現在の手番のプレイヤーだけが選択できます。";

// ---------------------------------------------------------------------------
// 盤面描画（元: render_board_image）
// ---------------------------------------------------------------------------

fn stone_glyph(stone: Stone) -> char {
    match stone {
        Stone::Empty => '.',
        Stone::Black => '●',
        Stone::White => '○',
    }
}

/// 盤面を Python 版の文字列表現（行ごとの文字列）にする（復旧保存用）。
pub fn board_rows(board: &Board) -> Vec<String> {
    board
        .iter()
        .map(|row| row.iter().map(|&s| stone_glyph(s)).collect())
        .collect()
}

/// 盤面 PNG（640×640）。座標系・石・最終手マーカーは Python 版どおり。
pub fn render_board(
    board: &Board,
    last: Option<(usize, usize)>,
    font: Option<&TextFont>,
) -> Vec<u8> {
    let mut img = RgbaImage::from_pixel(IMG_SIZE, IMG_SIZE, rgba((238, 198, 130)));
    // 板の継ぎ目と枠（木目の横線は簡略化）。
    for seam in (160..IMG_SIZE).step_by(160) {
        draw_line_segment_mut(
            &mut img,
            (0.0, seam as f32),
            (IMG_SIZE as f32, seam as f32),
            rgba((110, 72, 24)),
        );
    }
    for y in 4..IMG_SIZE - 4 {
        for x in 4..IMG_SIZE - 4 {
            if x == 4 || x == IMG_SIZE - 5 || y == 4 || y == IMG_SIZE - 5 {
                img.put_pixel(x, y, rgba((96, 62, 20)));
            }
        }
    }
    let step = (IMG_SIZE as f32 - MARGIN * 2.0) / (SIZE - 1) as f32;
    let line_color = rgba((90, 60, 20));
    for i in 0..SIZE {
        let p = MARGIN + i as f32 * step;
        draw_line_segment_mut(
            &mut img,
            (MARGIN, p),
            (IMG_SIZE as f32 - MARGIN, p),
            line_color,
        );
        draw_line_segment_mut(
            &mut img,
            (p, MARGIN),
            (p, IMG_SIZE as f32 - MARGIN),
            line_color,
        );
    }
    // 星の位置に小点。
    for (hr, hc) in [(3usize, 3usize), (3, 11), (11, 3), (11, 11), (7, 7)] {
        let cx = (MARGIN + hc as f32 * step) as i32;
        let cy = (MARGIN + hr as f32 * step) as i32;
        draw_filled_circle_mut(&mut img, (cx, cy), 3, line_color);
    }
    if let Some(font) = font {
        let ink = rgba((60, 40, 10));
        for i in 0..SIZE {
            let p = (MARGIN + i as f32 * step) as i32;
            draw_text_centered(&mut img, p, 12, &(i + 1).to_string(), font, 16.0, ink);
            draw_text_centered(&mut img, 12, p, &(i + 1).to_string(), font, 16.0, ink);
        }
        draw_text_centered(&mut img, IMG_SIZE as i32 - 14, 12, "X", font, 16.0, ink);
        draw_text_centered(&mut img, 12, IMG_SIZE as i32 - 14, "Y", font, 16.0, ink);
    }
    let radius = (step * 0.42) as i32;
    for (r, row) in board.iter().enumerate() {
        for (c, &stone) in row.iter().enumerate() {
            if stone == Stone::Empty {
                continue;
            }
            let cx = (MARGIN + c as f32 * step) as i32;
            let cy = (MARGIN + r as f32 * step) as i32;
            draw_filled_circle_mut(&mut img, (cx + 2, cy + 3), radius, rgba((150, 108, 55)));
            let (fill, outline) = if stone == Stone::Black {
                (rgba((24, 24, 28)), rgba((8, 8, 10)))
            } else {
                (rgba((248, 248, 246)), rgba((120, 120, 120)))
            };
            draw_filled_circle_mut(&mut img, (cx, cy), radius, fill);
            draw_hollow_circle_mut(&mut img, (cx, cy), radius, outline);
            if last == Some((r, c)) {
                draw_filled_circle_mut(&mut img, (cx, cy), 4, rgba((230, 50, 50)));
            }
        }
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------------
// 純粋ヘルパー（文面・状態）
// ---------------------------------------------------------------------------

/// プレイヤー表示（Python 版 player_label: CPU は "CPU"、人はメンション）。
pub fn player_label(user_id: Option<u64>) -> String {
    match user_id {
        Some(id) => format!("<@{id}>"),
        None => "CPU".to_string(),
    }
}

/// 手番本文（Python 版 _play_loop の body）。
pub fn turn_body(session: &Session) -> String {
    let (label, mark) = if session.turn == Stone::Black {
        (player_label(Some(session.black)), "黒 ●")
    } else {
        (player_label(session.white), "白 ○")
    };
    format!("{label} さんの番（{mark}）。\nX（横）→Y（縦）の順にセレクトで選んでください。")
}

/// CPU の手（Python 版 _cpu_move: 難易度3以下は4割で候補からランダム）。
pub fn cpu_move(board: &Board, difficulty: i64) -> Option<(usize, usize)> {
    if difficulty <= 3 && rand::random::<f64>() < 0.4 {
        let cands = candidates(board);
        if !cands.is_empty() {
            return cands.choose(&mut rand::thread_rng()).copied();
        }
    }
    choose_ai_move(board, Stone::White)
}

/// 対局状態。
pub struct Session {
    pub board: Board,
    /// 先手（黒）のユーザー ID。
    pub black: u64,
    /// 後手（白）のユーザー ID。None は CPU。
    pub white: Option<u64>,
    pub turn: Stone,
    pub last_move: Option<(usize, usize)>,
    pub difficulty: i64,
    pub host_id: u64,
    pub names: HashMap<u64, String>,
}

impl Session {
    pub fn cpu_mode(&self) -> bool {
        self.white.is_none()
    }

    fn current_user(&self) -> Option<u64> {
        if self.turn == Stone::Black {
            Some(self.black)
        } else {
            self.white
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
                ("black".to_string(), player_ref(Some(session.black))),
                ("white".to_string(), player_ref(session.white)),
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
            Json::Str(stone_glyph(session.turn).to_string()),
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
    let Some(white) = session.white else {
        return String::new();
    };
    let black = session.black;
    match winner(&session.board) {
        None => {
            let result = data.elo.lock().unwrap().record_draw(
                guild_id as i64,
                GAME_ID,
                black as i64,
                white as i64,
            );
            format_draw_line(black as i64, white as i64, result.as_ref())
        }
        Some(stone) => {
            let (w, l) = if stone == Stone::Black {
                (black, white)
            } else {
                (white, black)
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
        Some(stone) => {
            let label = if stone == Stone::Black {
                player_label(Some(session.black))
            } else {
                player_label(session.white)
            };
            let mark = if stone == Stone::Black {
                "黒 ●"
            } else {
                "白 ○"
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

fn move_components() -> Vec<CreateActionRow> {
    let options = |prefix: &str| {
        (0..SIZE)
            .map(|i| CreateSelectMenuOption::new(format!("{prefix}={}", i + 1), i.to_string()))
            .collect::<Vec<_>>()
    };
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "gomoku:x",
                CreateSelectMenuKind::String {
                    options: options("X"),
                },
            )
            .placeholder("X（横）: 列（1〜15）"),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "gomoku:y",
                CreateSelectMenuKind::String {
                    options: options("Y"),
                },
            )
            .placeholder("Y（縦）: 行（1〜15）"),
        ),
    ]
}

/// 五目並べの募集と対戦を進行します（元: Gomoku.start_recruit）
#[poise::command(slash_command, rename = "gomoku")]
pub async fn gomoku(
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
        let mut active = ctx.data().gomoku_active_channels.lock().unwrap();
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
        .gomoku_active_channels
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

    let (black, white) = if cpu_mode {
        ctx.send(poise::CreateReply::default().content(format!(
            "五目並べCPU対戦（難易度 {difficulty}/10）を開始します。"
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
            "五目並べ 参加者募集",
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
                        .content("参加者が2人集まらなかったため、五目並べを開始できませんでした。"),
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
        black,
        white,
        turn: Stone::Black,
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
                    "五目並べを開始します。黒（●）が先手です。先に5つ並べた方が勝ちです。",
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
    // 終了表示（盤面つき）。
    let outcome = outcome_text(&ctx.data().restore_ctx(), guild_id, &session);
    edit_board_panel(
        http,
        &mut panel,
        panel_embed(&outcome, Some("五目並べ 終了")),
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
    Moved(usize, usize),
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
        if session.turn == Stone::White && session.cpu_mode() {
            let Some(mv) = cpu_move(&session.board, session.difficulty) else {
                break;
            };
            session.board[mv.0][mv.1] = Stone::White;
            session.last_move = Some(mv);
            session.turn = Stone::Black;
            continue;
        }
        let uid = session.current_user().unwrap_or(0);
        edit_board_panel(
            http,
            panel,
            panel_embed(&turn_body(session), None),
            move_components(),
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
        match turn {
            Ok(TurnResult::Moved(r, c)) => {
                session.board[r][c] = session.turn;
                session.last_move = Some((r, c));
            }
            Ok(TurnResult::StreamEnd) => break,
            Err(_) => {
                // 時間切れはランダムなマスに置く（Python 版どおり）。
                let moves = legal_moves(&session.board);
                let Some(&mv) = moves.choose(&mut rand::thread_rng()) else {
                    break;
                };
                session.board[mv.0][mv.1] = session.turn;
                session.last_move = Some(mv);
                channel_id
                    .send_message(
                        http,
                        CreateMessage::new().content(format!(
                            "<@{uid}> さんは時間切れのため、ランダムなマス（X={}, Y={}）に置きました。",
                            mv.1 + 1,
                            mv.0 + 1
                        )),
                    )
                    .await?;
            }
        }
        session.turn = session.turn.opponent();
    }
    Ok(())
}

/// 1 人の手番（X→Y の2段セレクト）。
async fn take_turn(
    http: &serenity::Context,
    session: &Session,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
) -> TurnResult {
    let uid = session.current_user().unwrap_or(0);
    let mut sel_row: Option<usize> = None;
    let mut sel_col: Option<usize> = None;
    loop {
        let Some(interaction) = stream.next().await else {
            return TurnResult::StreamEnd;
        };
        if interaction.user.id.get() != uid {
            let _ = respond_ephemeral(http, &interaction, ONLY_CURRENT).await;
            continue;
        }
        let value = select_value(&interaction).and_then(|v| v.parse::<usize>().ok());
        match interaction.data.custom_id.as_str() {
            "gomoku:x" => sel_col = value,
            "gomoku:y" => sel_row = value,
            _ => {
                let _ = defer_update(http, &interaction).await;
                continue;
            }
        }
        if let (Some(r), Some(c)) = (sel_row, sel_col) {
            if session.board[r][c] != Stone::Empty {
                let _ = respond_ephemeral(
                    http,
                    &interaction,
                    "そのマスには既に石があります。別のマスを選んでください。",
                )
                .await;
                continue;
            }
            let _ = defer_update(http, &interaction).await;
            return TurnResult::Moved(r, c);
        }
        let _ = defer_update(http, &interaction).await;
    }
}

// ---------------------------------------------------------------------------
// 再起動復旧（元: game_restore.restore_after_restart の gomoku 分）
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
    let (black, black_name) = member(players.get("black")?)?;
    let (white, white_name) = match players.get("white")? {
        Json::Null => (None, String::new()),
        v => {
            let (id, name) = member(v)?;
            (Some(id), name)
        }
    };
    let mut names = HashMap::new();
    names.insert(black, black_name);
    if let Some(w) = white {
        names.insert(w, white_name);
    }
    let mut board = new_board();
    for (r, row) in j_arr(state.get("board"))?.iter().enumerate() {
        for (c, ch) in j_str(Some(row))?.chars().enumerate() {
            board[r][c] = match ch {
                '●' => Stone::Black,
                '○' => Stone::White,
                _ => Stone::Empty,
            };
        }
    }
    let turn = if j_str(state.get("turn"))? == "○" {
        Stone::White
    } else {
        Stone::Black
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
        black,
        white,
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

/// 復旧した五目並べセッション。対話は hub のステップ駆動で進める。
pub struct RestoredGomoku {
    pub session: Session,
    pub guild_id: u64,
    pub panel: Message,
    pub sel_x: Option<usize>,
    pub sel_y: Option<usize>,
    font: Option<TextFont>,
}

impl RestoredGomoku {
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
) -> Result<Option<RestoredGomoku>, Error> {
    let Some(session) = session_from_state(state) else {
        return Ok(None);
    };
    let font = load_board_font();
    let panel = serenity::ChannelId::new(channel_id)
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(&turn_body(&session), None))
                .components(move_components())
                .add_file(board_attachment(
                    render_board(&session.board, session.last_move, font.as_ref()),
                    BOARD_FILE,
                )),
        )
        .await?;
    let mut restored = RestoredGomoku {
        session,
        guild_id,
        panel,
        sel_x: None,
        sel_y: None,
        font,
    };
    restore_advance(http, data, &mut restored).await?;
    Ok(Some(restored))
}

/// 終了表示にしてスナップショットを消す（run_game の後段）。
async fn restore_finish(
    http: &serenity::Context,
    data: &RestoreCtx,
    restored: &mut RestoredGomoku,
) -> Result<(), Error> {
    let outcome = outcome_text(data, restored.guild_id, &restored.session);
    let png = restored.board_png();
    edit_board_panel(
        http,
        &mut restored.panel,
        panel_embed(&outcome, Some("五目並べ 終了")),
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
    restored: &mut RestoredGomoku,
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
        if restored.session.turn == Stone::White && restored.session.cpu_mode() {
            let Some(mv) = cpu_move(&restored.session.board, restored.session.difficulty) else {
                restore_finish(http, data, restored).await?;
                return Ok(false);
            };
            restored.session.board[mv.0][mv.1] = Stone::White;
            restored.session.last_move = Some(mv);
            restored.session.turn = Stone::Black;
            continue;
        }
        let png = restored.board_png();
        edit_board_panel(
            http,
            &mut restored.panel,
            panel_embed(&turn_body(&restored.session), None),
            move_components(),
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
    restored: &mut RestoredGomoku,
    interaction: &ComponentInteraction,
) -> Result<bool, Error> {
    let uid = restored.session.current_user().unwrap_or(0);
    if interaction.user.id.get() != uid {
        respond_ephemeral(http, interaction, ONLY_CURRENT).await?;
        return Ok(true);
    }
    let is_x = interaction.data.custom_id == "gomoku:x";
    let is_y = interaction.data.custom_id == "gomoku:y";
    if !is_x && !is_y {
        defer_update(http, interaction).await?;
        return Ok(true);
    }
    let value = select_value(interaction).and_then(|v| v.parse::<usize>().ok());
    defer_update(http, interaction).await?;
    let Some(value) = value else {
        return Ok(true);
    };
    if is_x {
        restored.sel_x = Some(value);
    } else {
        restored.sel_y = Some(value);
    }
    let (Some(x), Some(y)) = (restored.sel_x, restored.sel_y) else {
        return Ok(true);
    };
    if restored.session.board[y][x] != Stone::Empty {
        respond_ephemeral(
            http,
            interaction,
            "そのマスには既に石があります。別のマスを選んでください。",
        )
        .await?;
        return Ok(true);
    }
    restored.sel_x = None;
    restored.sel_y = None;
    restored.session.board[y][x] = restored.session.turn;
    restored.session.last_move = Some((y, x));
    restored.session.turn = restored.session.turn.opponent();
    restore_advance(http, data, restored).await
}

/// 復旧セッションの手番時間切れ（run_game の時間切れ処理のステップ版）。
/// ランダムなマスに置いて手番を進める。true = 継続、false = 終了した。
pub async fn restore_timeout_step(
    http: &serenity::Context,
    data: &RestoreCtx,
    restored: &mut RestoredGomoku,
) -> Result<bool, Error> {
    let uid = restored.session.current_user().unwrap_or(0);
    let moves = legal_moves(&restored.session.board);
    let Some(&mv) = moves.choose(&mut rand::thread_rng()) else {
        return restore_advance(http, data, restored).await;
    };
    restored.session.board[mv.0][mv.1] = restored.session.turn;
    restored.session.last_move = Some(mv);
    restored.session.turn = restored.session.turn.opponent();
    restored.sel_x = None;
    restored.sel_y = None;
    restored
        .panel
        .channel_id
        .send_message(
            http,
            CreateMessage::new().content(format!(
                "<@{uid}> さんは時間切れのため、ランダムなマス（X={}, Y={}）に置きました。",
                mv.1 + 1,
                mv.0 + 1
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
            black: 1,
            white: Some(2),
            turn: Stone::Black,
            last_move: None,
            difficulty: 5,
            host_id: 1,
            names,
        }
    }

    #[test]
    fn board_rows_glyphs() {
        let mut s = session();
        s.board[3][3] = Stone::Black;
        s.board[4][4] = Stone::White;
        let rows = board_rows(&s.board);
        assert_eq!(rows.len(), 15);
        assert_eq!(rows[3].chars().nth(3), Some('●'));
        assert_eq!(rows[4].chars().nth(4), Some('○'));
        assert_eq!(rows[0], ".".repeat(15));
    }

    #[test]
    fn turn_body_text() {
        let mut s = session();
        assert_eq!(
            turn_body(&s),
            "<@1> さんの番（黒 ●）。\nX（横）→Y（縦）の順にセレクトで選んでください。"
        );
        s.turn = Stone::White;
        assert!(turn_body(&s).starts_with("<@2> さんの番（白 ○）。"));
        s.white = None;
        assert!(turn_body(&s).starts_with("CPU さんの番（白 ○）。"));
    }

    #[test]
    fn state_json_shape() {
        let s = session();
        let Json::Obj(pairs) = state_json(&s) else {
            panic!("object expected");
        };
        let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        assert_eq!(get("mode"), Some(&Json::Str("human".to_string())));
        assert_eq!(get("turn"), Some(&Json::Str("●".to_string())));
        assert_eq!(get("last_move"), Some(&Json::Null));
        let Some(Json::Obj(players)) = get("players") else {
            panic!("players expected");
        };
        assert!(matches!(players[0].1, Json::Obj(_)));
        assert!(matches!(players[1].1, Json::Obj(_)));
    }

    #[test]
    fn cpu_state_json_has_null_white() {
        let mut s = session();
        s.white = None;
        let Json::Obj(pairs) = state_json(&s) else {
            panic!("object expected");
        };
        let players = pairs.iter().find(|(k, _)| k == "players").unwrap();
        let Json::Obj(players) = &players.1 else {
            panic!("players expected");
        };
        assert_eq!(players[1].1, Json::Null);
    }

    #[test]
    fn render_board_png() {
        let mut s = session();
        s.board[7][7] = Stone::Black;
        let bytes = render_board(&s.board, Some((7, 7)), None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (640, 640));
    }

    #[test]
    fn cpu_move_takes_win() {
        // 白の4連があり、勝ち手が取れる局面では必ず完成させる
        // （難易度10ではランダム分岐に入らない）。
        let mut board = new_board();
        board[7][3..7].fill(Stone::White);
        board[0][0] = Stone::Black;
        let mv = cpu_move(&board, 10).unwrap();
        assert!(mv == (7, 2) || mv == (7, 7));
    }
}
