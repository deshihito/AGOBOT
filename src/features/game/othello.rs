//! オセロの Discord 配線。
//! 元: core/game/othello/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction, mode, difficulty)`
//! が呼ばれ、対人戦は募集ロビー（30秒・2人）、CPU 戦は即開始する。
//! ここでは `/othello` スラッシュコマンドから同じ進行を行い、
//! 引数 `cpu` / `difficulty` でモードと難易度を受ける。
//! 移動は盤面画像の番号（合法手ラベル）をセレクトで選ぶ。手番は60秒で、
//! 時間切れはパス扱い、2回続くとその時点の石数で終了する。
//! 結果は party_ranking の勝数と Elo レートに記録する（CPU戦は対象外）。
//!
//! TODO(未移植への依存):
//! - 再起動復旧（restore_after_restart）は未配線。ただしチェックポイント
//!   の保存と終了時の掃除は Python 版と同じ形式
//!   （data/game_restore.json の "othello" セクション）で行う。
//! - 盤面画像は Python 版が写真素材（assets/reversi）を合成するのに対し、
//!   ここでは shared/image 基盤で緑盤＋石＋番号バッジを描画する
//!   （盤面の意味・番号の対応は同一）。
//! - パネルは Components V2 の代替として Embed＋セレクトで送る。

use std::collections::HashMap;
use std::time::Duration;

use image::RgbaImage;
use imageproc::drawing::{draw_filled_circle_mut, draw_hollow_circle_mut, draw_line_segment_mut};
use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ComponentInteraction, CreateActionRow, CreateEmbed, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, Message,
};

use crate::features::{Context, Error, RestoreCtx};
use crate::logic::game::hub::elo::{format_draw_line, format_match_line};
use crate::logic::game::othello::{
    choose_ai_move, labelled_moves, legal_moves, new_board, play_move, score, Board, Cell, SIZE,
};
use crate::logic::support::common::Json;
use crate::shared::image::{draw_text_centered, rgba, to_png_bytes, TextFont};

use super::board::{
    board_attachment, clear_session, defer_update, edit_board_panel, load_board_font,
    member_ref_json, save_session, select_value,
};
use super::current_month_key;
use super::lobby::{respond_ephemeral, run_lobby, LobbyMember};

pub const GAME_ID: &str = "othello";
const RECRUIT_SECONDS: u64 = 30;
const TURN_SECONDS: u64 = 60;
const BOARD_PX: u32 = 800;
const SELECT_PAGE_SIZE: usize = 25;
const BOARD_FILE: &str = "othello_board.png";
const ONLY_CURRENT: &str = "現在の手番のプレイヤーだけが選択できます。";

// ---------------------------------------------------------------------------
// 盤面描画（元: render_board_image。写真素材の合成を描画で代替）
// ---------------------------------------------------------------------------

fn cell_glyph(cell: Cell) -> char {
    match cell {
        Cell::Empty => '.',
        Cell::Black => '●',
        Cell::White => '○',
    }
}

/// 盤面を Python 版の文字列表現にする（復旧保存用）。
pub fn board_rows(board: &Board) -> Vec<String> {
    board
        .iter()
        .map(|row| row.iter().map(|&c| cell_glyph(c)).collect())
        .collect()
}

/// 盤面 PNG（800×800）。合法手には番号バッジを付ける。
pub fn render_board(board: &Board, moves: &[(usize, usize)], font: Option<&TextFont>) -> Vec<u8> {
    let cell = BOARD_PX as f32 / SIZE as f32;
    let mut img = RgbaImage::from_pixel(BOARD_PX, BOARD_PX, rgba((27, 122, 63)));
    let line = rgba((10, 60, 30));
    for i in 0..=SIZE {
        let p = i as f32 * cell;
        draw_line_segment_mut(&mut img, (p, 0.0), (p, BOARD_PX as f32), line);
        draw_line_segment_mut(&mut img, (0.0, p), (BOARD_PX as f32, p), line);
    }
    let radius = (cell * 0.39) as i32;
    for (r, row) in board.iter().enumerate() {
        for (c, &cell_value) in row.iter().enumerate() {
            if cell_value == Cell::Empty {
                continue;
            }
            let cx = ((c as f32 + 0.5) * cell) as i32;
            let cy = ((r as f32 + 0.5) * cell) as i32;
            let (fill, outline) = if cell_value == Cell::Black {
                (rgba((24, 24, 28)), rgba((8, 8, 10)))
            } else {
                (rgba((248, 248, 246)), rgba((120, 120, 120)))
            };
            draw_filled_circle_mut(&mut img, (cx, cy), radius, fill);
            draw_hollow_circle_mut(&mut img, (cx, cy), radius, outline);
        }
    }
    if let Some(labelled) = labelled_moves(moves) {
        for (label, (r, c)) in labelled {
            let cx = ((c as f32 + 0.5) * cell) as i32;
            let cy = ((r as f32 + 0.5) * cell) as i32;
            draw_filled_circle_mut(&mut img, (cx, cy), 23, rgba((12, 48, 24)));
            draw_hollow_circle_mut(&mut img, (cx, cy), 23, rgba((255, 255, 255)));
            draw_hollow_circle_mut(&mut img, (cx, cy), 22, rgba((255, 255, 255)));
            if let Some(font) = font {
                draw_text_centered(
                    &mut img,
                    cx,
                    cy,
                    &label.to_string(),
                    font,
                    34.0,
                    rgba((255, 255, 255)),
                );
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
    let (label, mark) = if session.turn == Cell::Black {
        (player_label(Some(session.black)), "黒 ●")
    } else {
        (player_label(session.white), "白 ○")
    };
    format!("{label} さんの番（{mark}）。\n盤面画像の番号をセレクトメニューから選んでください。")
}

/// 対局状態。
pub struct Session {
    pub board: Board,
    /// 先手（黒）のユーザー ID。
    pub black: u64,
    /// 後手（白）のユーザー ID。None は CPU。
    pub white: Option<u64>,
    pub turn: Cell,
    pub pass_count: usize,
    pub difficulty: i64,
    pub host_id: u64,
    pub names: HashMap<u64, String>,
}

impl Session {
    pub fn cpu_mode(&self) -> bool {
        self.white.is_none()
    }

    fn current_user(&self) -> Option<u64> {
        if self.turn == Cell::Black {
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
            Json::Str(cell_glyph(session.turn).to_string()),
        ),
        (
            "pass_count".to_string(),
            Json::Int(session.pass_count as i64),
        ),
    ])
}

/// 対人戦の結果記録（元: record_result）。付け加えるレート行を返す。
fn record_result(data: &RestoreCtx, guild_id: u64, session: &Session) -> String {
    let Some(white) = session.white else {
        return String::new();
    };
    let black = session.black;
    let (black_score, white_score) = score(&session.board);
    if black_score == white_score {
        let result = data.elo.lock().unwrap().record_draw(
            guild_id as i64,
            GAME_ID,
            black as i64,
            white as i64,
        );
        return format_draw_line(black as i64, white as i64, result.as_ref());
    }
    let (w, l) = if black_score > white_score {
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

/// 終了本文（Python 版 _play_loop の outcome＋スコア行）。
pub fn outcome_text(data: &RestoreCtx, guild_id: u64, session: &Session) -> String {
    let (black_score, white_score) = score(&session.board);
    let mut outcome = if black_score == white_score {
        "引き分け".to_string()
    } else {
        let winner = if black_score > white_score {
            player_label(Some(session.black))
        } else {
            player_label(session.white)
        };
        format!("勝者: {winner}")
    };
    let rating_line = record_result(data, guild_id, session);
    if !rating_line.is_empty() {
        outcome += &format!("\n{rating_line}");
    }
    if session.cpu_mode() {
        outcome += "\n（CPU戦はランキングに記録されません）";
    }
    format!("{outcome}\n黒: {black_score} / 白: {white_score}")
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

fn panel_embed(body: &str, title: Option<&str>, with_image: bool) -> CreateEmbed {
    let mut embed = CreateEmbed::new().description(body);
    if with_image {
        embed = embed.image(format!("attachment://{BOARD_FILE}"));
    }
    if let Some(title) = title {
        embed = embed.title(title);
    }
    embed
}

fn move_components(moves: &[(usize, usize)]) -> Vec<CreateActionRow> {
    let Some(labelled) = labelled_moves(moves) else {
        return vec![];
    };
    labelled
        .chunks(SELECT_PAGE_SIZE)
        .map(|page| {
            let options = page
                .iter()
                .map(|(label, _)| {
                    CreateSelectMenuOption::new(format!("{label}番"), label.to_string())
                })
                .collect::<Vec<_>>();
            CreateActionRow::SelectMenu(
                CreateSelectMenu::new("othello:move", CreateSelectMenuKind::String { options })
                    .placeholder("置き場所の番号を選んでください"),
            )
        })
        .collect()
}

/// オセロの募集と対戦を進行します（元: Othello.start_recruit）
#[poise::command(slash_command, rename = "othello")]
pub async fn othello(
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
        let mut active = ctx.data().othello_active_channels.lock().unwrap();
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
        .othello_active_channels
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
            "オセロCPU対戦（難易度 {difficulty}/10）を開始します。"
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
            "オセロ 参加者募集",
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
                        .content("参加者が2人集まらなかったため、オセロを開始できませんでした。"),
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
        turn: Cell::Black,
        pass_count: 0,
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
                    "オセロを開始します。黒（●）が先手です。",
                    None,
                    true,
                ))
                .add_file(board_attachment(
                    render_board(&session.board, &[], font.as_ref()),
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
        panel_embed(&outcome, Some("オセロ 終了"), true),
        vec![],
        Some(board_attachment(
            render_board(&session.board, &[], font.as_ref()),
            BOARD_FILE,
        )),
    )
    .await?;
    clear_session(&ctx.data().restore_ctx(), GAME_ID, channel_id.get());
    Ok(())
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
    let mut rng = rand::rngs::StdRng::from_entropy();
    let mut idle = 0usize;
    loop {
        save_session(
            &ctx.data().restore_ctx(),
            GAME_ID,
            channel_id.get(),
            guild_id,
            state_json(session),
        );
        let moves = legal_moves(&session.board, session.turn);
        if moves.is_empty() {
            // 置ける場所が無い場合はパス。両者連続パスか満盤で終了。
            session.pass_count += 1;
            let (b, w) = score(&session.board);
            if session.pass_count >= 2 || b + w >= SIZE * SIZE {
                break;
            }
            let passed = if session.turn == Cell::Black {
                player_label(Some(session.black))
            } else {
                player_label(session.white)
            };
            session.turn = session.turn.opponent();
            edit_board_panel(
                http,
                panel,
                panel_embed(
                    &format!("{passed} さんは置ける場所がないためパス。"),
                    None,
                    true,
                ),
                vec![],
                Some(board_attachment(
                    render_board(&session.board, &[], font.as_ref()),
                    BOARD_FILE,
                )),
            )
            .await?;
            continue;
        }
        // CPU の番。
        if session.turn == Cell::White && session.cpu_mode() {
            let mv = choose_ai_move(
                &session.board,
                Cell::White,
                session.difficulty as i32,
                &mut rng,
            );
            if let Some((r, c)) = mv {
                play_move(&mut session.board, Cell::White, r, c);
            }
            session.pass_count = 0;
            session.turn = Cell::Black;
            continue;
        }
        edit_board_panel(
            http,
            panel,
            panel_embed(&turn_body(session), None, true),
            move_components(&moves),
            Some(board_attachment(
                render_board(&session.board, &moves, font.as_ref()),
                BOARD_FILE,
            )),
        )
        .await?;
        let turn = tokio::time::timeout(
            Duration::from_secs(TURN_SECONDS),
            take_turn(http, session, stream, &moves),
        )
        .await;
        match turn {
            Ok(TurnResult::Moved(r, c)) => {
                play_move(&mut session.board, session.turn, r, c);
                idle = 0;
                session.pass_count = 0;
                session.turn = session.turn.opponent();
            }
            Ok(TurnResult::StreamEnd) => break,
            Err(_) => {
                // 時間切れはパス扱い（Python 版どおり）。
                idle += 1;
                let label = if session.turn == Cell::Black {
                    player_label(Some(session.black))
                } else {
                    player_label(session.white)
                };
                edit_board_panel(
                    http,
                    panel,
                    panel_embed(
                        &format!("{label} さんは時間切れのためパスしました。"),
                        None,
                        false,
                    ),
                    vec![],
                    None,
                )
                .await?;
                session.pass_count += 1;
                session.turn = session.turn.opponent();
                if idle >= 2 {
                    break;
                }
            }
        }
    }
    Ok(())
}

enum TurnResult {
    Moved(usize, usize),
    StreamEnd,
}

/// 1 人の手番（番号セレクト）。
async fn take_turn(
    http: &serenity::Context,
    session: &Session,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    moves: &[(usize, usize)],
) -> TurnResult {
    let uid = session.current_user().unwrap_or(0);
    let labelled = labelled_moves(moves).unwrap_or_default();
    loop {
        let Some(interaction) = stream.next().await else {
            return TurnResult::StreamEnd;
        };
        if interaction.user.id.get() != uid {
            let _ = respond_ephemeral(http, &interaction, ONLY_CURRENT).await;
            continue;
        }
        if interaction.data.custom_id != "othello:move" {
            let _ = defer_update(http, &interaction).await;
            continue;
        }
        let label = select_value(&interaction).and_then(|v| v.chars().next());
        let _ = defer_update(http, &interaction).await;
        if let Some(label) = label {
            if let Some(&(_, mv)) = labelled.iter().find(|(l, _)| *l == label) {
                if legal_moves(&session.board, session.turn).contains(&mv) {
                    return TurnResult::Moved(mv.0, mv.1);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 再起動復旧（元: game_restore.restore_after_restart の othello 分）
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
                '●' => Cell::Black,
                '○' => Cell::White,
                _ => Cell::Empty,
            };
        }
    }
    let turn = if j_str(state.get("turn"))? == "○" {
        Cell::White
    } else {
        Cell::Black
    };
    Some(Session {
        board,
        black,
        white,
        turn,
        pass_count: j_int(state.get("pass_count"))? as usize,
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

/// 復旧したオセロセッション。対話は hub のステップ駆動で進める。
pub struct RestoredOthello {
    pub session: Session,
    pub guild_id: u64,
    pub panel: Message,
    font: Option<TextFont>,
}

/// 復旧開始: 盤面パネルを出し直して手番を進める。
pub async fn restore_start(
    http: &serenity::Context,
    data: &RestoreCtx,
    guild_id: u64,
    channel_id: u64,
    state: &Json,
) -> Result<Option<RestoredOthello>, Error> {
    let Some(session) = session_from_state(state) else {
        return Ok(None);
    };
    let font = load_board_font();
    let panel = serenity::ChannelId::new(channel_id)
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(&turn_body(&session), None, true))
                .components(move_components(&legal_moves(&session.board, session.turn)))
                .add_file(board_attachment(
                    render_board(
                        &session.board,
                        &legal_moves(&session.board, session.turn),
                        font.as_ref(),
                    ),
                    BOARD_FILE,
                )),
        )
        .await?;
    let mut restored = RestoredOthello {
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
    restored: &mut RestoredOthello,
) -> Result<(), Error> {
    let outcome = outcome_text(data, restored.guild_id, &restored.session);
    edit_board_panel(
        http,
        &mut restored.panel,
        panel_embed(&outcome, Some("オセロ 終了"), true),
        vec![],
        Some(board_attachment(
            render_board(&restored.session.board, &[], restored.font.as_ref()),
            BOARD_FILE,
        )),
    )
    .await?;
    clear_session(data, GAME_ID, restored.panel.channel_id.get());
    Ok(())
}

/// 手番を進められるだけ進める（パス・CPU 手番・終了判定）。
/// true = 人間の手番待ちで継続、false = 終了した。
async fn restore_advance(
    http: &serenity::Context,
    data: &RestoreCtx,
    restored: &mut RestoredOthello,
) -> Result<bool, Error> {
    let channel_id = restored.panel.channel_id.get();
    let mut rng = rand::rngs::StdRng::from_entropy();
    loop {
        save_session(
            data,
            GAME_ID,
            channel_id,
            restored.guild_id,
            state_json(&restored.session),
        );
        let moves = legal_moves(&restored.session.board, restored.session.turn);
        if moves.is_empty() {
            restored.session.pass_count += 1;
            let (b, w) = score(&restored.session.board);
            if restored.session.pass_count >= 2 || b + w >= SIZE * SIZE {
                restore_finish(http, data, restored).await?;
                return Ok(false);
            }
            let passed = if restored.session.turn == Cell::Black {
                player_label(Some(restored.session.black))
            } else {
                player_label(restored.session.white)
            };
            restored.session.turn = restored.session.turn.opponent();
            edit_board_panel(
                http,
                &mut restored.panel,
                panel_embed(
                    &format!("{passed} さんは置ける場所がないためパス。"),
                    None,
                    true,
                ),
                vec![],
                Some(board_attachment(
                    render_board(&restored.session.board, &[], restored.font.as_ref()),
                    BOARD_FILE,
                )),
            )
            .await?;
            continue;
        }
        if restored.session.turn == Cell::White && restored.session.cpu_mode() {
            let mv = choose_ai_move(
                &restored.session.board,
                Cell::White,
                restored.session.difficulty as i32,
                &mut rng,
            );
            if let Some((r, c)) = mv {
                play_move(&mut restored.session.board, Cell::White, r, c);
            }
            restored.session.pass_count = 0;
            restored.session.turn = Cell::Black;
            continue;
        }
        edit_board_panel(
            http,
            &mut restored.panel,
            panel_embed(&turn_body(&restored.session), None, true),
            move_components(&moves),
            Some(board_attachment(
                render_board(&restored.session.board, &moves, restored.font.as_ref()),
                BOARD_FILE,
            )),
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
    restored: &mut RestoredOthello,
    interaction: &ComponentInteraction,
) -> Result<bool, Error> {
    let uid = restored.session.current_user().unwrap_or(0);
    if interaction.user.id.get() != uid {
        respond_ephemeral(http, interaction, ONLY_CURRENT).await?;
        return Ok(true);
    }
    if interaction.data.custom_id != "othello:move" {
        defer_update(http, interaction).await?;
        return Ok(true);
    }
    let label = select_value(interaction).and_then(|v| v.chars().next());
    defer_update(http, interaction).await?;
    let Some(label) = label else {
        return Ok(true);
    };
    let moves = legal_moves(&restored.session.board, restored.session.turn);
    let labelled = labelled_moves(&moves).unwrap_or_default();
    let Some(&(_, mv)) = labelled.iter().find(|(l, _)| *l == label) else {
        return Ok(true);
    };
    if !moves.contains(&mv) {
        return Ok(true);
    }
    play_move(
        &mut restored.session.board,
        restored.session.turn,
        mv.0,
        mv.1,
    );
    restored.session.pass_count = 0;
    restored.session.turn = restored.session.turn.opponent();
    restore_advance(http, data, restored).await
}

/// 復旧セッションの手番時間切れ（run_game の時間切れ処理のステップ版）。
/// パス扱いにし、両者連続のパス（pass_count 2）で終了する。
/// true = 継続、false = 終了した。
pub async fn restore_timeout_step(
    http: &serenity::Context,
    data: &RestoreCtx,
    restored: &mut RestoredOthello,
) -> Result<bool, Error> {
    let label = if restored.session.turn == Cell::Black {
        player_label(Some(restored.session.black))
    } else {
        player_label(restored.session.white)
    };
    edit_board_panel(
        http,
        &mut restored.panel,
        panel_embed(
            &format!("{label} さんは時間切れのためパスしました。"),
            None,
            false,
        ),
        vec![],
        None,
    )
    .await?;
    restored.session.pass_count += 1;
    if restored.session.pass_count >= 2 {
        restore_finish(http, data, restored).await?;
        return Ok(false);
    }
    restored.session.turn = restored.session.turn.opponent();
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
            turn: Cell::Black,
            pass_count: 0,
            difficulty: 5,
            host_id: 1,
            names,
        }
    }

    #[test]
    fn board_rows_glyphs() {
        let rows = board_rows(&new_board());
        assert_eq!(rows[3], "...○●...");
        assert_eq!(rows[4], "...●○...");
    }

    #[test]
    fn turn_body_text() {
        let mut s = session();
        assert_eq!(
            turn_body(&s),
            "<@1> さんの番（黒 ●）。\n盤面画像の番号をセレクトメニューから選んでください。"
        );
        s.turn = Cell::White;
        assert!(turn_body(&s).starts_with("<@2> さんの番（白 ○）。"));
    }

    #[test]
    fn state_json_shape() {
        let mut s = session();
        s.pass_count = 1;
        let Json::Obj(pairs) = state_json(&s) else {
            panic!("object expected");
        };
        let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        assert_eq!(get("turn"), Some(&Json::Str("●".to_string())));
        assert_eq!(get("pass_count"), Some(&Json::Int(1)));
    }

    #[test]
    fn move_components_pages() {
        // 初期盤面の合法手は4つでセレクト1つ。
        let rows = move_components(&legal_moves(&new_board(), Cell::Black));
        assert_eq!(rows.len(), 1);
        let debug = format!("{:?}", rows[0]);
        assert!(debug.contains("1番"));
        assert!(debug.contains("4番"));
    }

    #[test]
    fn render_board_png() {
        let board = new_board();
        let moves = legal_moves(&board, Cell::Black);
        let bytes = render_board(&board, &moves, None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (800, 800));
    }
}
