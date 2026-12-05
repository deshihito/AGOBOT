//! チェスの Discord 配線。
//! 元: core/game/chess/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction, mode, difficulty)`
//! が呼ばれ、対人戦は募集ロビー（30秒・2人）、CPU 戦は即開始する。
//! ここでは `/chess` スラッシュコマンドから同じ進行を行い、
//! 引数 `cpu` / `difficulty` でモードと難易度を受ける。
//! 移動は盤面画像の番号（駒→移動先の2段階）をセレクトで選ぶ。
//! 手番は90秒で、時間切れはその手番の負け。詰み/ステイルメイトで終局。
//! 結果は party_ranking の勝数と Elo レートに記録する（CPU戦は対象外）。
//!
//! TODO(未移植への依存):
//! - 再起動復旧（restore_after_restart）は未配線。チェックポイントの
//!   保存と終了時の掃除は Python 版と同じ形式
//!   （data/game_restore.json の "chess" セクション）で行う。
//! - 盤面画像は Python 版がスプライト素材（assets のシート）を合成するの
//!   に対し、ここでは shared/image 基盤で盤と駒（英字＋円）を描画する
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

use crate::features::{Context, Data, Error};
use crate::logic::game::chess::{choose_ai_move, in_check, ChessGame, Move, Side, Square};
use crate::logic::game::hub::elo::{format_draw_line, format_match_line};
use crate::logic::support::common::Json;
use crate::shared::image::{draw_text_centered, rgba, to_png_bytes, TextFont};

use super::board::{
    board_attachment, clear_session, defer_update, edit_board_panel, load_board_font,
    member_ref_json, save_session, select_value,
};
use super::current_month_key;
use super::lobby::{respond_ephemeral, run_lobby, LobbyMember};

pub const GAME_ID: &str = "chess";
const RECRUIT_SECONDS: u64 = 30;
const TURN_SECONDS: u64 = 90;
const BOARD_PX: u32 = 800;
const SELECT_PAGE_SIZE: usize = 25;
const BOARD_FILE: &str = "chess_board.png";
const MOVE_LABELS: &str = "123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// 番号ラベル（Python 版 move_label）。
pub fn move_label(index: usize) -> String {
    MOVE_LABELS
        .chars()
        .nth(index)
        .map(|c| c.to_string())
        .unwrap_or_default()
}

/// 候補に番号ラベルを付ける（Python 版 make_labels 相当）。
pub fn labelled<T: Copy>(items: &[T]) -> Vec<(String, T)> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| (move_label(i), *item))
        .collect()
}

// ---------------------------------------------------------------------------
// 盤面描画（元: render_board。スプライト合成を描画で代替）
// ---------------------------------------------------------------------------

/// 盤面 PNG（800×800）。候補マスには番号バッジ、選択中マスには赤枠。
pub fn render_board(
    game: &ChessGame,
    labels: &[(String, Square)],
    selected: Option<Square>,
    font: Option<&TextFont>,
) -> Vec<u8> {
    let cell = BOARD_PX as f32 / 8.0;
    let mut img = RgbaImage::from_pixel(BOARD_PX, BOARD_PX, rgba((240, 217, 181)));
    for r in 0..8 {
        for c in 0..8 {
            if (r + c) % 2 == 1 {
                let x = c as f32 * cell;
                let y = r as f32 * cell;
                for py in y as u32..(y + cell) as u32 {
                    for px in x as u32..(x + cell) as u32 {
                        img.put_pixel(px, py, rgba((181, 136, 99)));
                    }
                }
            }
        }
    }
    let radius = (cell * 0.38) as i32;
    for (r, row) in game.board.iter().enumerate() {
        for (c, &piece) in row.iter().enumerate() {
            if piece == '.' {
                continue;
            }
            let cx = ((c as f32 + 0.5) * cell) as i32;
            let cy = ((r as f32 + 0.5) * cell) as i32;
            let white = piece.is_uppercase();
            let (fill, text_color) = if white {
                (rgba((248, 248, 246)), rgba((20, 20, 24)))
            } else {
                (rgba((24, 24, 28)), rgba((245, 245, 245)))
            };
            draw_filled_circle_mut(&mut img, (cx, cy), radius, fill);
            draw_hollow_circle_mut(
                &mut img,
                (cx, cy),
                radius,
                if white {
                    rgba((120, 120, 120))
                } else {
                    rgba((0, 0, 0))
                },
            );
            if let Some(font) = font {
                draw_text_centered(
                    &mut img,
                    cx,
                    cy,
                    &piece.to_uppercase().to_string(),
                    font,
                    44.0,
                    text_color,
                );
            }
        }
    }
    if let Some((sr, sc)) = selected {
        let x0 = sc as f32 * cell + 3.0;
        let y0 = sr as f32 * cell + 3.0;
        let x1 = (sc + 1) as f32 * cell - 3.0;
        let y1 = (sr + 1) as f32 * cell - 3.0;
        let red = rgba((224, 69, 46));
        for (a, b, c, d) in [
            (x0, y0, x1, y0),
            (x1, y0, x1, y1),
            (x1, y1, x0, y1),
            (x0, y1, x0, y0),
        ] {
            draw_line_segment_mut(&mut img, (a, b), (c, d), red);
            draw_line_segment_mut(&mut img, (a, b + 1.0), (c, d + 1.0), red);
            draw_line_segment_mut(&mut img, (a, b + 2.0), (c, d + 2.0), red);
        }
    }
    for (label, (r, c)) in labels {
        let cx = ((*c as f32 + 0.5) * cell) as i32;
        let cy = ((*r as f32 + 0.5) * cell) as i32;
        draw_filled_circle_mut(&mut img, (cx, cy), 23, rgba((35, 85, 55)));
        draw_hollow_circle_mut(&mut img, (cx, cy), 23, rgba((255, 255, 255)));
        if let Some(font) = font {
            draw_text_centered(&mut img, cx, cy, label, font, 30.0, rgba((255, 255, 255)));
        }
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------------
// 対局状態
// ---------------------------------------------------------------------------

pub struct Session {
    pub game: ChessGame,
    pub white: u64,
    /// 後手（黒）。None は CPU。
    pub black: Option<u64>,
    pub host_id: u64,
    pub names: HashMap<u64, String>,
}

impl Session {
    pub fn cpu_mode(&self) -> bool {
        self.black.is_none()
    }

    fn current_user(&self) -> Option<u64> {
        match self.game.turn {
            Side::White => Some(self.white),
            Side::Black => self.black,
        }
    }

    fn user_of(&self, side: Side) -> Option<u64> {
        match side {
            Side::White => Some(self.white),
            Side::Black => self.black,
        }
    }
}

/// 手番本文（Python 版 turn_description）。
pub fn turn_body(session: &Session) -> String {
    let side_name = match session.game.turn {
        Side::White => "白",
        Side::Black => "黒",
    };
    let mut desc = format!(
        "<@{}> さんの番（{side_name}）。駒を選んでください。",
        session.current_user().unwrap_or(0)
    );
    if in_check(&session.game.board, session.game.turn) {
        desc += "\n王手です。";
    }
    desc
}

/// 復旧スナップショットの state（Python 版 _save_snapshot の形式）。
pub fn state_json(session: &Session) -> Json {
    let player_ref = |uid: Option<u64>| match uid {
        Some(id) => member_ref_json(id, session.names.get(&id).map(String::as_str).unwrap_or("")),
        None => Json::Null,
    };
    let mut castling: Vec<String> = session
        .game
        .castling
        .iter()
        .map(|c| c.to_string())
        .collect();
    castling.sort();
    Json::Obj(vec![
        (
            "mode".to_string(),
            Json::Str(if session.cpu_mode() { "cpu" } else { "human" }.to_string()),
        ),
        ("difficulty".to_string(), Json::Int(session.game.difficulty)),
        ("host_id".to_string(), Json::Int(session.host_id as i64)),
        (
            "players".to_string(),
            Json::Obj(vec![
                ("white".to_string(), player_ref(Some(session.white))),
                ("black".to_string(), player_ref(session.black)),
            ]),
        ),
        (
            "board".to_string(),
            Json::Arr(
                session
                    .game
                    .board
                    .iter()
                    .map(|row| Json::Str(row.iter().collect()))
                    .collect(),
            ),
        ),
        (
            "turn".to_string(),
            Json::Str(
                match session.game.turn {
                    Side::White => "white",
                    Side::Black => "black",
                }
                .to_string(),
            ),
        ),
        (
            "castling".to_string(),
            Json::Arr(castling.into_iter().map(Json::Str).collect()),
        ),
        (
            "ep_square".to_string(),
            match session.game.ep_square {
                Some((r, c)) => Json::Arr(vec![Json::Int(r as i64), Json::Int(c as i64)]),
                None => Json::Null,
            },
        ),
        ("board_message_id".to_string(), Json::Null),
    ])
}

/// 対人戦の勝敗記録（元: record_win / record_draw）。付け加えるレート行を返す。
fn record_result(data: &Data, guild_id: u64, session: &Session, winner: Option<Side>) -> String {
    let Some(black) = session.black else {
        return String::new();
    };
    let white = session.white;
    match winner {
        None => {
            let result = data.elo.lock().unwrap().record_draw(
                guild_id as i64,
                GAME_ID,
                white as i64,
                black as i64,
            );
            format_draw_line(white as i64, black as i64, result.as_ref())
        }
        Some(side) => {
            let (w, l) = match side {
                Side::White => (white, black),
                Side::Black => (black, white),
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

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

fn panel_embed(body: &str, with_image: bool) -> CreateEmbed {
    let mut embed = CreateEmbed::new().description(body);
    if with_image {
        embed = embed.image(format!("attachment://{BOARD_FILE}"));
    }
    embed
}

fn move_components(labels: &[(String, Square)], custom_id: &str) -> Vec<CreateActionRow> {
    labels
        .chunks(SELECT_PAGE_SIZE)
        .map(|page| {
            let options = page
                .iter()
                .map(|(label, _)| CreateSelectMenuOption::new(format!("{label}番"), label.clone()))
                .collect::<Vec<_>>();
            CreateActionRow::SelectMenu(
                CreateSelectMenu::new(custom_id, CreateSelectMenuKind::String { options })
                    .placeholder("番号を選んでください"),
            )
        })
        .collect()
}

/// チェスの募集と対戦を進行します（元: Chess.start_recruit）
#[poise::command(slash_command, rename = "chess")]
pub async fn chess(
    ctx: Context<'_>,
    #[description = "CPU対戦にするかどうか"] cpu: Option<bool>,
    #[description = "CPUの難易度（1〜10、既定5）"] difficulty: Option<i64>,
) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    if !super::party::try_begin(ctx.data(), channel_id, GAME_ID) {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にチェス中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let difficulty = difficulty.unwrap_or(5).clamp(1, 10);
    let result = run_recruit(ctx, cpu.unwrap_or(false), difficulty).await;
    super::party::finish(ctx.data(), channel_id, GAME_ID);
    clear_session(&ctx.data().restore_ctx(), GAME_ID, channel_id);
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

    let (white, black) = if cpu_mode {
        ctx.send(poise::CreateReply::default().content(format!(
            "チェスCPU対戦（難易度 {difficulty}/10）を開始します。"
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
            "チェス 参加者募集",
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
                        .content("参加者が2人集まらなかったため、チェスを開始できませんでした。"),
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

    channel_id
        .send_message(
            ctx.serenity_context(),
            CreateMessage::new().content(if cpu_mode {
                format!("CPU対戦開始！ 白: <@{white}> / 黒: CPU（難易度 {difficulty}/10）")
            } else {
                format!(
                    "チェス開始！ 白: <@{white}> / 黒: <@{}>",
                    black.unwrap_or(0)
                )
            }),
        )
        .await?;
    let session = Session {
        game: ChessGame::new(difficulty),
        white,
        black,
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
    let mut rng = rand::rngs::StdRng::from_entropy();
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed("チェスを開始します。白が先手です。", true))
                .add_file(board_attachment(
                    render_board(&session.game, &[], None, font.as_ref()),
                    BOARD_FILE,
                )),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut result_text: Option<String> = None;
    loop {
        save_session(
            &ctx.data().restore_ctx(),
            GAME_ID,
            channel_id.get(),
            guild_id,
            state_json(&session),
        );
        let moves = session.game.legal_moves();
        if moves.is_empty() {
            let winner_side = session.game.turn.opponent();
            if in_check(&session.game.board, session.game.turn) {
                let winner_label = match session.user_of(winner_side) {
                    Some(uid) => format!("<@{uid}>"),
                    None => "CPU".to_string(),
                };
                let line = record_result(ctx.data(), guild_id, &session, Some(winner_side));
                result_text = Some(format!(
                    "チェックメイト！ {winner_label} の勝ちです。{}",
                    if line.is_empty() {
                        String::new()
                    } else {
                        format!("\n{line}")
                    }
                ));
            } else {
                let line = record_result(ctx.data(), guild_id, &session, None);
                result_text = Some(format!(
                    "ステイルメイトです。引き分けになりました。{}",
                    if line.is_empty() {
                        String::new()
                    } else {
                        format!("\n{line}")
                    }
                ));
            }
            break;
        }
        // CPU の番
        if session.game.turn == Side::Black && session.cpu_mode() {
            let mv = choose_ai_move(
                &session.game.board,
                Side::Black,
                session.game.difficulty,
                Some(&session.game.castling),
                session.game.ep_square,
                &mut rng,
            );
            match mv {
                Some(mv) => session.game.push_move(mv),
                None => break,
            }
            continue;
        }
        // 人の番（2段階セレクト）
        let turn = tokio::time::timeout(
            Duration::from_secs(TURN_SECONDS),
            take_turn(http, &mut session, &mut panel, &mut stream, &font),
        )
        .await;
        match turn {
            Ok(TurnOutcome::Moved) => continue,
            Ok(TurnOutcome::StreamEnd) => break,
            Err(_) => {
                // 時間切れはその手番の負け（Python 版どおり）。
                let winner_side = session.game.turn.opponent();
                let loser = session.current_user().unwrap_or(0);
                let winner_label = match session.user_of(winner_side) {
                    Some(uid) => format!("<@{uid}>"),
                    None => "CPU".to_string(),
                };
                let line = record_result(ctx.data(), guild_id, &session, Some(winner_side));
                result_text = Some(format!(
                    "<@{loser}> さんは時間切れです。{winner_label} の勝ちです。チェスを終了しました。{}",
                    if line.is_empty() {
                        String::new()
                    } else {
                        format!("\n{line}")
                    }
                ));
                break;
            }
        }
    }
    let body = result_text.unwrap_or_else(|| "チェスを終了しました。".to_string());
    edit_board_panel(
        http,
        &mut panel,
        panel_embed(&body, true),
        vec![],
        Some(board_attachment(
            render_board(&session.game, &[], None, font.as_ref()),
            BOARD_FILE,
        )),
    )
    .await?;
    Ok(())
}

enum TurnOutcome {
    Moved,
    StreamEnd,
}

/// 1手番分の2段階セレクト（駒→移動先）。
async fn take_turn(
    http: &serenity::Context,
    session: &mut Session,
    panel: &mut Message,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    font: &Option<TextFont>,
) -> TurnOutcome {
    let current = session.current_user();
    // 駒（移動元）の一覧
    let mut sources: Vec<Square> = Vec::new();
    for (source, _) in session.game.legal_moves() {
        if !sources.contains(&source) {
            sources.push(source);
        }
    }
    let source_labels = labelled(&sources);
    if edit_board_panel(
        http,
        panel,
        panel_embed(&turn_body(session), true),
        move_components(&source_labels, "chess:source"),
        Some(board_attachment(
            render_board(&session.game, &source_labels, None, font.as_ref()),
            BOARD_FILE,
        )),
    )
    .await
    .is_err()
    {
        return TurnOutcome::StreamEnd;
    }
    let mut selected: Option<Square> = None;
    let mut dest_labels: Vec<(String, Square)> = Vec::new();
    loop {
        let Some(interaction) = stream.next().await else {
            return TurnOutcome::StreamEnd;
        };
        if Some(interaction.user.id.get()) != current {
            let _ = respond_ephemeral(
                http,
                &interaction,
                "現在の手番のプレイヤーだけが選択できます。",
            )
            .await;
            continue;
        }
        let Some(value) = select_value(&interaction) else {
            continue;
        };
        let _ = defer_update(http, &interaction).await;
        if selected.is_none() {
            let Some((_, pos)) = source_labels.iter().find(|(label, _)| *label == value) else {
                continue;
            };
            let pos = *pos;
            let dests: Vec<Square> = session
                .game
                .legal_moves()
                .iter()
                .filter(|(source, _)| *source == pos)
                .map(|(_, dest)| *dest)
                .collect();
            if dests.is_empty() {
                continue;
            }
            selected = Some(pos);
            dest_labels = labelled(&dests);
            let _ = edit_board_panel(
                http,
                panel,
                panel_embed("移動先の番号を選んでください。", true),
                move_components(&dest_labels, "chess:dest"),
                Some(board_attachment(
                    render_board(&session.game, &dest_labels, selected, font.as_ref()),
                    BOARD_FILE,
                )),
            )
            .await;
        } else {
            let Some((_, dest)) = dest_labels.iter().find(|(label, _)| *label == value) else {
                continue;
            };
            let Some(selected_pos) = selected else {
                continue;
            };
            let mv: Move = (selected_pos, *dest);
            if session.game.legal_moves().contains(&mv) {
                session.game.push_move(mv);
                return TurnOutcome::Moved;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_match_python() {
        assert_eq!(move_label(0), "1");
        assert_eq!(move_label(9), "A");
        assert_eq!(
            labelled(&[(1usize, 2usize)]),
            vec![("1".to_string(), (1, 2))]
        );
    }

    #[test]
    fn render_board_png_size() {
        let game = ChessGame::new(5);
        let bytes = render_board(&game, &[], None, None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (800, 800));
    }

    #[test]
    fn state_json_shape() {
        let session = Session {
            game: ChessGame::new(5),
            white: 1,
            black: Some(2),
            host_id: 1,
            names: HashMap::from([(1, "a".to_string()), (2, "b".to_string())]),
        };
        let Json::Obj(pairs) = state_json(&session) else {
            panic!("object expected");
        };
        assert_eq!(pairs[0].0, "mode");
        assert_eq!(
            pairs[5],
            ("turn".to_string(), Json::Str("white".to_string()))
        );
    }
}
