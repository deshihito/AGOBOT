//! 将棋の Discord 配線。
//! 元: core/game/shogi/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction, mode, difficulty)`
//! が呼ばれ、対人戦は募集ロビー（45秒・2人）、CPU 戦は即開始する。
//! ここでは `/shogi` スラッシュコマンドから同じ進行を行い、
//! 引数 `cpu` / `difficulty` でモードと難易度を受ける。
//! 操作は盤面画像の番号（駒→移動先の2段階）をセレクトで選び、
//! 持ち駒は「持ち駒を使う」ボタンから、成りは確認パネルで選ぶ。
//! 手番は90秒で、時間切れはパス扱い、2回続くと対局を終了する。
//! 結果は party_ranking の勝数と Elo レートに記録する（CPU戦は対象外）。
//!
//! TODO(未移植への依存):
//! - 再起動復旧（restore_after_restart）は未配線。チェックポイントの
//!   保存と終了時の掃除は Python 版と同じ形式
//!   （data/game_restore.json の "shogi" セクション）で行う。
//! - 盤面画像は Python 版の専用レンダラに対し、ここでは shared/image
//!   基盤で盤と駒（漢字）を描画する。後手の駒は反転表示せず背景色で
//!   区別する（盤面の意味・番号の対応は同一）。
//! - 座標入力モーダル（Python 版 ShogiCoordinateModal の追加導線）も
//!   配線済み。番号セレクトと座標入力のどちらからでも全ての手に
//!   到達できる。
//! - パネルは Python 版と同じく Components V2（GamePanelView 形）で
//!   送る。

use std::collections::HashMap;
use std::time::Duration;

use image::RgbaImage;
use imageproc::drawing::{draw_filled_circle_mut, draw_hollow_circle_mut, draw_line_segment_mut};
use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseFollowup, CreateInteractionResponseMessage,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    InputTextStyle, Message, ModalInteraction,
};

use crate::features::{Context, Data, Error};
use crate::logic::game::hub::elo::format_match_line;
use crate::logic::game::shogi::{
    choose_ai_move, is_forced_promotion, Color, PieceType, Pos, ShogiGame,
};
use crate::logic::support::common::Json;
use crate::shared::image::{draw_text_centered, rgba, to_png_bytes, TextFont};

use super::board::{
    board_attachment, clear_session, defer_update, edit_board_panel, load_board_font,
    member_ref_json, save_session, select_value, send_board_panel,
};
use super::current_month_key;
use super::lobby::{prompt_modal, respond_ephemeral, run_lobby, LobbyMember};

pub const GAME_ID: &str = "shogi";
const RECRUIT_SECONDS: u64 = 45;
const TURN_SECONDS: u64 = 90;
const BOARD_PX: u32 = 720;
const SELECT_PAGE_SIZE: usize = 25;
const BOARD_FILE: &str = "shogi_board.png";
const MOVE_LABELS: &str = "123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// 番号ラベル（Python 版 MOVE_LABELS）。
pub fn move_label(index: usize) -> String {
    MOVE_LABELS
        .chars()
        .nth(index % MOVE_LABELS.len())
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

fn piece_name(pt: PieceType) -> &'static str {
    match pt {
        PieceType::Pawn => "PAWN",
        PieceType::Lance => "LANCE",
        PieceType::Knight => "KNIGHT",
        PieceType::Silver => "SILVER",
        PieceType::Gold => "GOLD",
        PieceType::Bishop => "BISHOP",
        PieceType::Rook => "ROOK",
        PieceType::King => "KING",
    }
}

fn color_name(color: Color) -> &'static str {
    match color {
        Color::Sente => "SENTE",
        Color::Gote => "GOTE",
    }
}

// ---------------------------------------------------------------------------
// 盤面描画（元: ShogiRenderer.render。描画で代替）
// ---------------------------------------------------------------------------

/// 盤面 PNG（720×720）。候補マスには番号バッジ、選択中マスには赤枠。
pub fn render_board(
    game: &ShogiGame,
    labels: &[(String, Pos)],
    selected: Option<Pos>,
    font: Option<&TextFont>,
) -> Vec<u8> {
    let cell = BOARD_PX as f32 / 9.0;
    let mut img = RgbaImage::from_pixel(BOARD_PX, BOARD_PX, rgba((220, 184, 130)));
    let line = rgba((90, 64, 32));
    for i in 0..=9 {
        let p = i as f32 * cell;
        draw_line_segment_mut(&mut img, (p, 0.0), (p, BOARD_PX as f32), line);
        draw_line_segment_mut(&mut img, (0.0, p), (BOARD_PX as f32, p), line);
    }
    for (r, row) in game.board.iter().enumerate() {
        for (c, cell_piece) in row.iter().enumerate() {
            let Some(piece) = cell_piece else {
                continue;
            };
            let piece = *piece;
            let cx = ((c as f32 + 0.5) * cell) as i32;
            let cy = ((r as f32 + 0.5) * cell) as i32;
            let (fill, text_color) = match piece.color {
                Color::Sente => (rgba((248, 240, 214)), rgba((30, 26, 20))),
                Color::Gote => (rgba((146, 116, 78)), rgba((252, 248, 238))),
            };
            let half = (cell * 0.42) as i32;
            draw_filled_circle_mut(&mut img, (cx, cy), half, fill);
            if let Some(font) = font {
                draw_text_centered(
                    &mut img,
                    cx,
                    cy,
                    piece.display(),
                    font,
                    if piece.display().chars().count() > 1 {
                        30.0
                    } else {
                        40.0
                    },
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
            draw_line_segment_mut(&mut img, (a, b + 2.0), (c, d + 2.0), red);
        }
    }
    for (label, (r, c)) in labels {
        let cx = ((*c as f32 + 0.5) * cell) as i32;
        let cy = ((*r as f32 + 0.5) * cell) as i32;
        draw_filled_circle_mut(&mut img, (cx, cy), 21, rgba((35, 85, 55)));
        draw_hollow_circle_mut(&mut img, (cx, cy), 21, rgba((255, 255, 255)));
        if let Some(font) = font {
            draw_text_centered(&mut img, cx, cy, label, font, 28.0, rgba((255, 255, 255)));
        }
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------------
// 対局状態
// ---------------------------------------------------------------------------

pub struct Session {
    pub game: ShogiGame,
    pub sente: u64,
    /// 後手。None は CPU。
    pub gote: Option<u64>,
    pub difficulty: i64,
    pub host_id: u64,
    pub names: HashMap<u64, String>,
}

impl Session {
    pub fn cpu_mode(&self) -> bool {
        self.gote.is_none()
    }

    fn current_user(&self) -> Option<u64> {
        match self.game.turn {
            Color::Sente => Some(self.sente),
            Color::Gote => self.gote,
        }
    }

    fn user_of(&self, color: Color) -> Option<u64> {
        match color {
            Color::Sente => Some(self.sente),
            Color::Gote => self.gote,
        }
    }
}

/// 持ち駒の表示行。
pub fn hand_line(game: &ShogiGame, color: Color) -> String {
    let pieces: Vec<PieceType> = PieceType::ALL
        .iter()
        .cloned()
        .filter(|pt| game.hand_count(color, *pt) > 0)
        .collect();
    if pieces.is_empty() {
        return "なし".to_string();
    }
    pieces
        .iter()
        .map(|pt| {
            let count = game.hand_count(color, *pt);
            if count > 1 {
                format!("{}×{count}", pt.kanji())
            } else {
                pt.kanji().to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// 手番本文。
pub fn turn_body(session: &Session) -> String {
    let side = match session.game.turn {
        Color::Sente => "先手",
        Color::Gote => "後手",
    };
    let mut desc = format!(
        "<@{}> さんの番（{side}）。\n",
        session.current_user().unwrap_or(0)
    );
    if session.game.is_in_check(session.game.turn) {
        desc += "王手を受けています。\n";
    }
    desc += &format!(
        "先手の持ち駒: {}\n後手の持ち駒: {}\nセレクトメニューから駒を選んでください。",
        hand_line(&session.game, Color::Sente),
        hand_line(&session.game, Color::Gote)
    );
    desc
}

/// 復旧スナップショットの state（Python 版 _save_snapshot の形式）。
pub fn state_json(session: &Session) -> Json {
    let player_ref = |uid: Option<u64>| match uid {
        Some(id) => member_ref_json(id, session.names.get(&id).map(String::as_str).unwrap_or("")),
        None => Json::Null,
    };
    let board = Json::Arr(
        session
            .game
            .board
            .iter()
            .map(|row| {
                Json::Arr(
                    row.iter()
                        .map(|cell| match cell {
                            Some(piece) => Json::Arr(vec![
                                Json::Str(piece_name(piece.piece_type).to_string()),
                                Json::Str(color_name(piece.color).to_string()),
                                Json::Bool(piece.promoted),
                            ]),
                            None => Json::Null,
                        })
                        .collect(),
                )
            })
            .collect(),
    );
    let hands = Json::Obj(
        [Color::Sente, Color::Gote]
            .iter()
            .map(|color| {
                (
                    color_name(*color).to_string(),
                    Json::Obj(
                        PieceType::ALL
                            .iter()
                            .map(|pt| {
                                (
                                    piece_name(*pt).to_string(),
                                    Json::Int(session.game.hand_count(*color, *pt) as i64),
                                )
                            })
                            .collect(),
                    ),
                )
            })
            .collect(),
    );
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
                ("sente".to_string(), player_ref(Some(session.sente))),
                ("gote".to_string(), player_ref(session.gote)),
            ]),
        ),
        (
            "game".to_string(),
            Json::Obj(vec![
                ("board".to_string(), board),
                ("hands".to_string(), hands),
                (
                    "turn".to_string(),
                    Json::Str(color_name(session.game.turn).to_string()),
                ),
            ]),
        ),
        ("board_message_id".to_string(), Json::Null),
    ])
}

/// 対人戦の勝者記録（元: record_win）。付け加えるレート行を返す。
fn record_win(data: &Data, guild_id: u64, session: &Session, winner: Color) -> String {
    let (Some(w), Some(l)) = (session.user_of(winner), session.user_of(winner.opponent())) else {
        return String::new();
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

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

fn panel_embed(body: &str) -> CreateEmbed {
    CreateEmbed::new()
        .description(body)
        .image(format!("attachment://{BOARD_FILE}"))
}

fn select_components(
    labels: &[(String, String)],
    custom_id: &str,
    stage: Stage,
) -> Vec<CreateActionRow> {
    let mut rows: Vec<CreateActionRow> = labels
        .chunks(SELECT_PAGE_SIZE)
        .map(|page| {
            let options = page
                .iter()
                .map(|(label, text)| CreateSelectMenuOption::new(text.clone(), label.clone()))
                .collect::<Vec<_>>();
            CreateActionRow::SelectMenu(
                CreateSelectMenu::new(custom_id, CreateSelectMenuKind::String { options })
                    .placeholder("番号を選んでください"),
            )
        })
        .collect();
    // ボタン行は Python 版 ShogiMovePanel の状態別構成に合わせる:
    // 駒選択では「持ち駒を使う」、それ以外では「戻る」。座標入力は
    // 駒選択／移動先／打ち場所の3状態に出る（持ち駒選択では出ない）。
    let hand_button = CreateButton::new("shogi:hand")
        .label("持ち駒を使う")
        .style(ButtonStyle::Primary);
    let cancel_button = CreateButton::new("shogi:cancel")
        .label("戻る")
        .style(ButtonStyle::Secondary);
    let coord_button = CreateButton::new("shogi:coord")
        .label("座標を入力")
        .style(ButtonStyle::Secondary);
    let buttons = match stage {
        Stage::Piece => vec![hand_button, coord_button],
        Stage::Dest | Stage::DropDest => vec![cancel_button, coord_button],
        Stage::Hand => vec![cancel_button],
        Stage::Promote => vec![],
    };
    if !buttons.is_empty() {
        rows.push(CreateActionRow::Buttons(buttons));
    }
    rows
}

/// 座標モーダルの送信値（custom_id "coordinate"）を取り出す。
fn modal_coordinate(submit: &ModalInteraction) -> String {
    for row in &submit.data.components {
        for component in &row.components {
            if let serenity::ActionRowComponent::InputText(input) = component {
                if input.custom_id == "coordinate" {
                    return input.value.clone().unwrap_or_default();
                }
            }
        }
    }
    String::new()
}

/// モーダル送信への followup（ephemeral）。defer 済みの送信に対して
/// エラーを本人だけに知らせる（元: handle_coordinate_input の
/// interaction.followup.send(..., ephemeral=True)）。
async fn modal_followup_ephemeral(
    http: &serenity::Context,
    submit: &ModalInteraction,
    content: &str,
) {
    let _ = submit
        .create_followup(
            http,
            CreateInteractionResponseFollowup::new()
                .content(content)
                .ephemeral(true),
        )
        .await;
}

/// 座標モーダル（元: ShogiCoordinateModal）。
/// 座標表記は X/Y 統一: 1桁目が X（横・左から）、2桁目が Y（縦・上から）。
fn coordinate_modal() -> CreateModal {
    CreateModal::new("shogi:coord", "盤面の座標を入力").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Short,
                "座標 X・Y（横・縦）（例: 44 / 18）",
                "coordinate",
            )
            .placeholder("X（左から）→Y（上から）の順に1〜9の数字を2桁で入力")
            .min_length(2)
            .max_length(2)
            .required(true),
        ),
    ])
}

/// 将棋の募集と対戦を進行します（元: Shogi.start_recruit）
#[poise::command(slash_command, rename = "shogi")]
pub async fn shogi(
    ctx: Context<'_>,
    #[description = "CPU対戦にするかどうか"] cpu: Option<bool>,
    #[description = "CPUの難易度（1〜10、既定5）"] difficulty: Option<i64>,
) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    if !super::party::try_begin(ctx.data(), channel_id, GAME_ID) {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既に将棋中です。")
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

    let (sente, gote) = if cpu_mode {
        ctx.send(poise::CreateReply::default().content(format!(
            "将棋CPU対戦（難易度 {difficulty}/10）を開始します。"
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
            "将棋 参加者募集",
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
                        .content("参加者が2人集まらなかったため、将棋を開始できませんでした。"),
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
        game: ShogiGame::new(),
        sente,
        gote,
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
    let mut rng = rand::rngs::StdRng::from_entropy();
    let mut panel = send_board_panel(
        http,
        channel_id,
        panel_embed("将棋を開始します。先手が初手です。"),
        Vec::new(),
        board_attachment(
            render_board(&session.game, &[], None, font.as_ref()),
            BOARD_FILE,
        ),
    )
    .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut result_text: Option<String> = None;
    let mut idle = 0usize;
    loop {
        save_session(
            &ctx.data().restore_ctx(),
            GAME_ID,
            channel_id.get(),
            guild_id,
            state_json(&session),
        );
        if session.game.is_checkmate(None) {
            let winner_color = session.game.turn.opponent();
            let line = record_win(ctx.data(), guild_id, &session, winner_color);
            let winner_label = match session.user_of(winner_color) {
                Some(uid) => format!("<@{uid}>"),
                None => "CPU".to_string(),
            };
            result_text = Some(format!(
                "詰みです。{winner_label} さんの勝利です。{}",
                if line.is_empty() {
                    String::new()
                } else {
                    format!("\n{line}")
                }
            ));
            break;
        }
        if !session.game.has_legal_move(None) {
            result_text = Some("合法な指し手がないため、対局を終了します。".to_string());
            break;
        }
        // CPU の番
        if session.game.turn == Color::Gote && session.cpu_mode() {
            match choose_ai_move(&session.game, session.difficulty, &mut rng) {
                Some(candidate) => {
                    session.game.make_move(
                        candidate.from,
                        candidate.to,
                        candidate.promote,
                        candidate.drop,
                    );
                    idle = 0;
                    continue;
                }
                None => break,
            }
        }
        // 人の番
        let turn = tokio::time::timeout(
            Duration::from_secs(TURN_SECONDS),
            take_turn(http, &shard, &mut session, &mut panel, &mut stream, &font),
        )
        .await;
        match turn {
            Ok(TurnOutcome::Moved) => {
                idle = 0;
                continue;
            }
            Ok(TurnOutcome::StreamEnd) => break,
            Err(_) => {
                // 時間切れはパス扱い。2回続くと終了（Python 版どおり）。
                idle += 1;
                let label = format!("<@{}>", session.current_user().unwrap_or(0));
                channel_id
                    .send_message(
                        http,
                        CreateMessage::new()
                            .content(format!("{label} さんは時間切れのためパスしました。")),
                    )
                    .await?;
                if idle >= 2 {
                    break;
                }
                session.game.turn = session.game.turn.opponent();
                continue;
            }
        }
    }
    let body = result_text.unwrap_or_else(|| "将棋を終了しました。".to_string());
    edit_board_panel(
        http,
        &mut panel,
        panel_embed(&body),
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Piece,
    Dest,
    Hand,
    DropDest,
    Promote,
}

/// 1手番分の操作（駒選択→移動先→成り確認／持ち駒→打ち場所）。
async fn take_turn(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    session: &mut Session,
    panel: &mut Message,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    font: &Option<TextFont>,
) -> TurnOutcome {
    let current = session.current_user();
    let mut stage = Stage::Piece;
    let mut selected: Option<Pos> = None;
    let mut selected_drop: Option<PieceType> = None;
    let mut pending: Option<(Pos, Pos)> = None;

    // 現在のステージのパネルを描くクロージャ相当（async のため都度呼ぶ）。
    macro_rules! draw {
        () => {
            match stage {
                Stage::Piece => {
                    let selectables = session.game.get_legal_selectable_pieces();
                    let labels = labelled(&selectables);
                    let disp: Vec<(String, String)> = labels
                        .iter()
                        .map(|(label, _)| (label.clone(), format!("{label}番")))
                        .collect();
                    let _ = edit_board_panel(
                        http,
                        panel,
                        panel_embed(&turn_body(session)),
                        select_components(&disp, "shogi:select", Stage::Piece),
                        Some(board_attachment(
                            render_board(&session.game, &labels, None, font.as_ref()),
                            BOARD_FILE,
                        )),
                    )
                    .await;
                }
                Stage::Dest => {
                    let from = selected.unwrap();
                    let dests = session.game.legal_destinations(from.0, from.1);
                    let labels = labelled(&dests);
                    let disp: Vec<(String, String)> = labels
                        .iter()
                        .map(|(label, _)| (label.clone(), format!("{label}番")))
                        .collect();
                    let _ = edit_board_panel(
                        http,
                        panel,
                        panel_embed(&format!(
                            "移動先の番号を選んでください（{}箇所）。",
                            dests.len()
                        )),
                        select_components(&disp, "shogi:select", Stage::Dest),
                        Some(board_attachment(
                            render_board(&session.game, &labels, selected, font.as_ref()),
                            BOARD_FILE,
                        )),
                    )
                    .await;
                }
                Stage::Hand => {
                    let hand = session.game.get_hand_pieces();
                    let labels: Vec<(String, String)> = hand
                        .iter()
                        .enumerate()
                        .map(|(i, pt)| ((i + 1).to_string(), pt.kanji().to_string()))
                        .collect();
                    let _ = edit_board_panel(
                        http,
                        panel,
                        panel_embed("持ち駒を選択してください。"),
                        select_components(&labels, "shogi:select", Stage::Hand),
                        Some(board_attachment(
                            render_board(&session.game, &[], None, font.as_ref()),
                            BOARD_FILE,
                        )),
                    )
                    .await;
                }
                Stage::DropDest => {
                    let pt = selected_drop.unwrap();
                    let drops = session.game.get_drop_squares(pt);
                    let labels = labelled(&drops);
                    let disp: Vec<(String, String)> = labels
                        .iter()
                        .map(|(label, _)| (label.clone(), format!("{label}番")))
                        .collect();
                    let _ = edit_board_panel(
                        http,
                        panel,
                        panel_embed("打ち場所を選択してください。"),
                        select_components(&disp, "shogi:select", Stage::DropDest),
                        Some(board_attachment(
                            render_board(&session.game, &labels, None, font.as_ref()),
                            BOARD_FILE,
                        )),
                    )
                    .await;
                }
                Stage::Promote => {
                    let _ = edit_board_panel(
                        http,
                        panel,
                        panel_embed("この駒を成りますか？「成る」か「成らない」を選んでください。"),
                        vec![CreateActionRow::Buttons(vec![
                            CreateButton::new("shogi:promote")
                                .label("成る")
                                .style(ButtonStyle::Primary),
                            CreateButton::new("shogi:not_promote")
                                .label("成らない")
                                .style(ButtonStyle::Secondary),
                        ])],
                        Some(board_attachment(
                            render_board(&session.game, &[], selected, font.as_ref()),
                            BOARD_FILE,
                        )),
                    )
                    .await;
                }
            }
        };
    }
    draw!();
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
        match interaction.data.custom_id.as_str() {
            "shogi:coord" => {
                // 座標入力（元: ShogiCoordinateButton →
                // ShogiCoordinateModal → handle_coordinate_input）。
                // 持ち駒選択と成り確認の状態ではボタン自体が出ない。
                if !matches!(stage, Stage::Piece | Stage::Dest | Stage::DropDest) {
                    continue;
                }
                let Some(submit) = prompt_modal(
                    http,
                    shard,
                    &interaction,
                    coordinate_modal(),
                    "shogi:coord",
                    current.unwrap_or(0),
                    Duration::from_secs(TURN_SECONDS),
                )
                .await
                else {
                    continue;
                };
                // Python 版と同じく、まず defer してから followup で
                // 結果を知らせる。
                let _ = submit
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await;
                let text = modal_coordinate(&submit);
                let digits: Vec<char> = text.chars().collect();
                if digits.len() != 2 || !digits.iter().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                // 入力順は X（横・左から）→ Y（縦・上から）。
                let col = digits[0] as i64 - '1' as i64;
                let row = digits[1] as i64 - '1' as i64;
                if !(0..9).contains(&row) || !(0..9).contains(&col) {
                    modal_followup_ephemeral(
                        http,
                        &submit,
                        "座標は11〜99の範囲で入力してください。",
                    )
                    .await;
                    continue;
                }
                let pos: Pos = (row as usize, col as usize);
                match stage {
                    Stage::Piece => {
                        if session.game.legal_destinations(pos.0, pos.1).is_empty() {
                            modal_followup_ephemeral(
                                http,
                                &submit,
                                "その座標の駒は選択できません。",
                            )
                            .await;
                            continue;
                        }
                        selected = Some(pos);
                        stage = Stage::Dest;
                        draw!();
                    }
                    Stage::Dest => {
                        let from = selected.unwrap();
                        let piece = session.game.board[from.0][from.1];
                        let needs_choice = match piece {
                            Some(piece) => {
                                session.game.can_promote(piece, from.0, pos.0)
                                    && !is_forced_promotion(Some(piece), pos.0)
                            }
                            None => false,
                        };
                        if needs_choice {
                            pending = Some((from, pos));
                            stage = Stage::Promote;
                            draw!();
                            continue;
                        }
                        if session.game.make_move(Some(from), pos, false, None) {
                            return TurnOutcome::Moved;
                        }
                        modal_followup_ephemeral(http, &submit, "その手は指せません。").await;
                    }
                    Stage::DropDest => {
                        let pt = selected_drop.unwrap();
                        if session.game.make_move(None, pos, false, Some(pt)) {
                            return TurnOutcome::Moved;
                        }
                        modal_followup_ephemeral(http, &submit, "その場所には打てません。").await;
                    }
                    Stage::Hand | Stage::Promote => {}
                }
            }
            "shogi:hand" => {
                let _ = defer_update(http, &interaction).await;
                if session.game.get_hand_pieces().is_empty() {
                    let _ = respond_ephemeral(http, &interaction, "持ち駒がありません。").await;
                    continue;
                }
                stage = Stage::Hand;
                draw!();
            }
            "shogi:cancel" => {
                let _ = defer_update(http, &interaction).await;
                stage = Stage::Piece;
                selected = None;
                selected_drop = None;
                pending = None;
                draw!();
            }
            "shogi:promote" | "shogi:not_promote" => {
                let _ = defer_update(http, &interaction).await;
                let Some((from, to)) = pending else {
                    continue;
                };
                let promote = interaction.data.custom_id == "shogi:promote";
                if session.game.make_move(Some(from), to, promote, None) {
                    return TurnOutcome::Moved;
                }
                stage = Stage::Dest;
                draw!();
            }
            "shogi:select" => {
                let Some(value) = select_value(&interaction) else {
                    continue;
                };
                let _ = defer_update(http, &interaction).await;
                match stage {
                    Stage::Piece => {
                        let selectables = session.game.get_legal_selectable_pieces();
                        let labels = labelled(&selectables);
                        let Some((_, pos)) = labels.iter().find(|(l, _)| *l == value) else {
                            continue;
                        };
                        let pos = *pos;
                        if session.game.legal_destinations(pos.0, pos.1).is_empty() {
                            continue;
                        }
                        selected = Some(pos);
                        stage = Stage::Dest;
                        draw!();
                    }
                    Stage::Dest => {
                        let from = selected.unwrap();
                        let dests = session.game.legal_destinations(from.0, from.1);
                        let labels = labelled(&dests);
                        let Some((_, pos)) = labels.iter().find(|(l, _)| *l == value) else {
                            continue;
                        };
                        let pos = *pos;
                        // 成り確認が要る手は保留して確認パネルへ
                        let piece = session.game.board[from.0][from.1];
                        let needs_choice = match piece {
                            Some(piece) => {
                                session.game.can_promote(piece, from.0, pos.0)
                                    && !is_forced_promotion(Some(piece), pos.0)
                            }
                            None => false,
                        };
                        if needs_choice {
                            pending = Some((from, pos));
                            stage = Stage::Promote;
                            draw!();
                            continue;
                        }
                        if session.game.make_move(Some(from), pos, false, None) {
                            return TurnOutcome::Moved;
                        }
                    }
                    Stage::Hand => {
                        let hand = session.game.get_hand_pieces();
                        let Ok(index) = value.parse::<usize>() else {
                            continue;
                        };
                        let Some(pt) = hand.get(index - 1) else {
                            continue;
                        };
                        let pt = *pt;
                        if session.game.get_drop_squares(pt).is_empty() {
                            let _ =
                                respond_ephemeral(http, &interaction, "打てる場所がありません。")
                                    .await;
                            continue;
                        }
                        selected_drop = Some(pt);
                        stage = Stage::DropDest;
                        draw!();
                    }
                    Stage::DropDest => {
                        let pt = selected_drop.unwrap();
                        let drops = session.game.get_drop_squares(pt);
                        let labels = labelled(&drops);
                        let Some((_, pos)) = labels.iter().find(|(l, _)| *l == value) else {
                            continue;
                        };
                        let pos = *pos;
                        if session.game.make_move(None, pos, false, Some(pt)) {
                            return TurnOutcome::Moved;
                        }
                    }
                    Stage::Promote => {}
                }
            }
            _ => {}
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
        assert_eq!(move_label(34), "Z");
    }

    #[test]
    fn render_board_png_size() {
        let game = ShogiGame::new();
        let bytes = render_board(&game, &[], None, None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (720, 720));
    }

    #[test]
    fn hand_line_empty() {
        let game = ShogiGame::new();
        assert_eq!(hand_line(&game, Color::Sente), "なし");
    }

    #[test]
    fn state_json_shape() {
        let session = Session {
            game: ShogiGame::new(),
            sente: 1,
            gote: Some(2),
            difficulty: 5,
            host_id: 1,
            names: HashMap::from([(1, "a".to_string()), (2, "b".to_string())]),
        };
        let Json::Obj(pairs) = state_json(&session) else {
            panic!("object expected");
        };
        assert_eq!(pairs[0].0, "mode");
        let Json::Obj(game_pairs) = &pairs[4].1 else {
            panic!("game object expected");
        };
        assert_eq!(
            game_pairs[2],
            ("turn".to_string(), Json::Str("SENTE".to_string()))
        );
    }
}
