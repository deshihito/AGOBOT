//! テリトリオの盤面（原本: web/app/games/territory/TerritoryClient.tsx）。
//!
//! view.state の契約（サーバー側 territory.rs の view_for）:
//!   board は 10x10=100 マス（0=空き, 1=seat0, 2=seat1）、used: boolean[2][12]、
//!   turn / passStreak / scores [n0, n1] / finished /
//!   winner（席番号 | "draw" | null）/ lastMove { seat, piece, cells } /
//!   lastPassSeat / players。全公開情報。
//! 送信は { type: "place", piece, cells }、パスは { type: "pass" }。
//! 合法判定・ピース定義はサーバー側 territory.rs の純粋ヘルパーと一致させる
//! （原本クライアントも lib の純粋ヘルパーで同じ判定をしていた）。
//!
//! 原本は three.js の TerritoryScene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする。
//! 逸脱: 原本の操作（右スワイプ=回転／左スワイプ=反転／下スワイプ=パス、
//! R / F / P キー）は DOM 盤面では再現できないため、回転・反転・パスは
//! 原本の案内文にある語を使ったボタンで代替した（パスは置ける手が無い
//! ときだけ表示する。原本はスワイプでのみパスできた）。
//! ピース選択・盤面タップ→プレビュー→同じマス再タップで配置、という
//! 主ループは原本の 2D 盤面どおり。

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, state, GameBoard};
use crate::dom::{btn, clear, elc, els, elt, on_click, push};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

const SIZE: i64 = 10;
const SEAT_COLORS: [&str; 2] = ["#c2504a", "#2f5da8"];
const SEAT_BG: [&str; 2] = ["#fbeae8", "#e8eefb"];

/// ピース定義（名前, セル一覧）。サーバー側 territory_pieces と一致させること。
fn pieces() -> Vec<(&'static str, Vec<(i64, i64)>)> {
    vec![
        ("ミニ", vec![(0, 0)]),
        ("ドミノ", vec![(0, 0), (0, 1)]),
        ("トリオミノ I", vec![(0, 0), (0, 1), (0, 2)]),
        ("トリオミノ L", vec![(0, 0), (1, 0), (1, 1)]),
        ("テトロミノ I", vec![(0, 0), (0, 1), (0, 2), (0, 3)]),
        ("スクエア", vec![(0, 0), (0, 1), (1, 0), (1, 1)]),
        ("テトロミノ T", vec![(0, 0), (0, 1), (0, 2), (1, 1)]),
        ("テトロミノ L", vec![(0, 0), (1, 0), (2, 0), (2, 1)]),
        ("テトロミノ S", vec![(0, 1), (0, 2), (1, 0), (1, 1)]),
        ("ペントミノ P", vec![(0, 0), (0, 1), (1, 0), (1, 1), (2, 0)]),
        ("ペントミノ T", vec![(0, 0), (0, 1), (0, 2), (1, 1), (2, 1)]),
        ("ペントミノ V", vec![(0, 0), (1, 0), (2, 0), (2, 1), (2, 2)]),
    ]
}

fn normalize_cells(cells: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let min_r = cells.iter().map(|c| c.0).min().unwrap_or(0);
    let min_c = cells.iter().map(|c| c.1).min().unwrap_or(0);
    let mut out: Vec<(i64, i64)> = cells.iter().map(|(r, c)| (r - min_r, c - min_c)).collect();
    out.sort();
    out
}

fn cells_key(cells: &[(i64, i64)]) -> String {
    cells
        .iter()
        .map(|(r, c)| format!("{r},{c}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// 反転→回転した正規化済み形状（サーバー側 transform_territory_piece と同じ）。
fn transform_piece(piece: i64, rotation: i64, flip: bool) -> Vec<(i64, i64)> {
    let defs = pieces();
    let Some(def) = defs.get(piece as usize) else {
        return Vec::new();
    };
    let mut cells: Vec<(i64, i64)> = def
        .1
        .iter()
        .map(|(r, c)| (*r, if flip { -*c } else { *c }))
        .collect();
    for _ in 0..rotation.rem_euclid(4) {
        cells = cells.iter().map(|(r, c)| (*c, -*r)).collect();
    }
    normalize_cells(&cells)
}

/// ピースの全ての異なる向き。
fn transforms(piece: i64) -> Vec<Vec<(i64, i64)>> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for flip in [false, true] {
        for rotation in 0..4 {
            let shape = transform_piece(piece, rotation, flip);
            let key = cells_key(&shape);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            out.push(shape);
        }
    }
    out
}

/// (row, col) を形状の左上として置いたときの盤面 index 一覧。盤外は None。
fn placement_cells(piece: i64, rotation: i64, flip: bool, row: i64, col: i64) -> Option<Vec<i64>> {
    let shape = transform_piece(piece, rotation, flip);
    if shape.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for (dr, dc) in &shape {
        let r = row + dr;
        let c = col + dc;
        if !(0..SIZE).contains(&r) || !(0..SIZE).contains(&c) {
            return None;
        }
        out.push(r * SIZE + c);
    }
    out.sort();
    Some(out)
}

fn start_corner(seat: i64) -> i64 {
    if seat == 0 {
        0
    } else {
        SIZE * SIZE - 1
    }
}

/// 合法判定（サーバー側 ter_legality と同じ規則）。
fn is_legal(board: &[i64], seat: i64, cells: &[i64]) -> bool {
    let own = seat + 1;
    if cells.is_empty() {
        return false;
    }
    let mut uniq = cells.to_vec();
    uniq.sort();
    uniq.dedup();
    if uniq.len() != cells.len() {
        return false;
    }
    for &idx in cells {
        if !(0..SIZE * SIZE).contains(&idx) || board.get(idx as usize).copied().unwrap_or(-1) != 0 {
            return false;
        }
    }
    let first_move = !board.contains(&own);
    if first_move {
        return cells.contains(&start_corner(seat));
    }
    let mut touches_corner = false;
    for &idx in cells {
        let r = idx / SIZE;
        let c = idx % SIZE;
        for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (nr, nc) = (r + dr, c + dc);
            if (0..SIZE).contains(&nr)
                && (0..SIZE).contains(&nc)
                && board[(nr * SIZE + nc) as usize] == own
            {
                return false;
            }
        }
        for (dr, dc) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
            let (nr, nc) = (r + dr, c + dc);
            if (0..SIZE).contains(&nr)
                && (0..SIZE).contains(&nc)
                && board[(nr * SIZE + nc) as usize] == own
            {
                touches_corner = true;
            }
        }
    }
    touches_corner
}

/// seat が現在置ける全ての手（ピース×向き×位置）を列挙する。
fn enumerate_placements(board: &[i64], seat: i64, used: &[bool]) -> Vec<(i64, Vec<i64>)> {
    let mut out = Vec::new();
    for piece in 0..pieces().len() as i64 {
        if used.get(piece as usize).copied().unwrap_or(false) {
            continue;
        }
        for shape in transforms(piece) {
            for row in 0..SIZE {
                for col in 0..SIZE {
                    let mut cells: Vec<i64> = Vec::new();
                    let mut in_bounds = true;
                    for (dr, dc) in &shape {
                        let (r, c) = (row + dr, col + dc);
                        if r >= SIZE || c >= SIZE {
                            in_bounds = false;
                            break;
                        }
                        cells.push(r * SIZE + c);
                    }
                    if !in_bounds {
                        continue;
                    }
                    cells.sort();
                    if is_legal(board, seat, &cells) {
                        out.push((piece, cells));
                    }
                }
            }
        }
    }
    out
}

#[derive(Default)]
struct TerritoryState {
    selected_piece: Option<i64>,
    rotation: i64,
    flip: bool,
    anchor: Option<i64>,
    finish_key: Option<String>,
    turn_key: Option<i64>,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
}

#[derive(Default)]
pub struct TerritoryBoard {
    inner: Rc<RefCell<TerritoryState>>,
}

impl GameBoard for TerritoryBoard {
    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        {
            let mut st = self.inner.borrow_mut();
            st.area = Some(area.clone());
            st.view = Some(view.clone());
            st.room = Some(room.clone());
        }
        render_inner(&self.inner);
    }
}

fn board_of(state: &Value) -> Vec<i64> {
    state
        .get("board")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
        .unwrap_or_else(|| vec![0; 100])
}

fn used_of(state: &Value, seat: i64) -> Vec<bool> {
    state
        .get("used")
        .and_then(|v| v.as_array())
        .and_then(|rows| rows.get(seat as usize))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().map(|v| v.as_bool().unwrap_or(false)).collect())
        .unwrap_or_default()
}

fn render_inner(st: &Rc<RefCell<TerritoryState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-notice", "対戦の開始を待っています…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let finished = state
        .get("finished")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let turn = state.get("turn").and_then(|v| v.as_i64()).unwrap_or(0);
    let board = board_of(&state);
    let my_used = used_of(&state, seat_me);
    let my_turn = !finished && turn == seat_me;

    // 自分が使ったピースは選択から外す（原本 useEffect）＋ SE のタイミング
    {
        let mut s = st.borrow_mut();
        if let Some(piece) = s.selected_piece {
            if my_used.get(piece as usize).copied().unwrap_or(false) {
                s.selected_piece = None;
                s.anchor = None;
            }
        }
        if finished {
            let code = view
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if s.finish_key.as_deref() != Some(code.as_str()) {
                s.finish_key = Some(code);
                let winner = state.get("winner").cloned().unwrap_or(Value::Null);
                play_se(if winner.as_str() == Some("draw") {
                    "click"
                } else if winner.as_i64() == Some(seat_me) {
                    "win"
                } else {
                    "lose"
                });
            }
        } else {
            let prev = s.turn_key;
            s.turn_key = Some(turn);
            if prev.is_some() && prev != Some(turn) && turn == seat_me {
                play_se("turn");
            }
        }
    }
    let (selected_piece, rotation, flip, anchor) = {
        let s = st.borrow();
        (s.selected_piece, s.rotation, s.flip, s.anchor)
    };

    let name_of = |seat: i64| -> String {
        if seat == seat_me {
            return "あなた".to_string();
        }
        state
            .get("players")
            .and_then(|v| v.as_array())
            .and_then(|ps| {
                ps.iter()
                    .find(|p| p.get("seat").and_then(|v| v.as_i64()) == Some(seat))
                    .and_then(|p| {
                        p.get("name")
                            .and_then(|v| v.as_str())
                            .map(|n| n.to_string())
                    })
            })
            .unwrap_or_else(|| format!("プレイヤー{}", seat + 1))
    };
    let player_name_at = |seat: i64| -> String {
        state
            .get("players")
            .and_then(|v| v.as_array())
            .and_then(|ps| {
                ps.iter()
                    .find(|p| p.get("seat").and_then(|v| v.as_i64()) == Some(seat))
                    .and_then(|p| {
                        p.get("name")
                            .and_then(|v| v.as_str())
                            .map(|n| n.to_string())
                    })
            })
            .unwrap_or_default()
    };

    let placements: Vec<(i64, Vec<i64>)> = if my_turn {
        enumerate_placements(&board, seat_me, &my_used)
    } else {
        Vec::new()
    };
    let can_pass = my_turn && placements.is_empty();

    let anchor_row = anchor.map(|a| a / SIZE).unwrap_or(0);
    let anchor_col = anchor.map(|a| a % SIZE).unwrap_or(0);
    let preview_cells: Option<Vec<i64>> = match (selected_piece, anchor) {
        (Some(piece), Some(_)) => placement_cells(piece, rotation, flip, anchor_row, anchor_col),
        _ => None,
    };
    let preview_set: HashSet<i64> = preview_cells.iter().flatten().copied().collect();
    let preview_legal = match (&preview_cells, selected_piece) {
        (Some(cells), Some(piece)) => {
            !my_used.get(piece as usize).copied().unwrap_or(false)
                && is_legal(&board, seat_me, cells)
        }
        _ => false,
    };
    let last_move_set: HashSet<i64> = state
        .get("lastMove")
        .and_then(|v| v.get("cells"))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();
    let scores: Vec<i64> = state
        .get("scores")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
        .unwrap_or_default();
    let score_at = |seat: i64| scores.get(seat as usize).copied().unwrap_or(0);
    let winner = state.get("winner").cloned().unwrap_or(Value::Null);

    let root = elc("div", "og-game og-territory");

    // 手番バナー
    let banner_class = format!(
        "og-turn-banner{}{}",
        if my_turn { " og-turn-mine" } else { "" },
        if finished {
            " juice-slide"
        } else if my_turn {
            " juice-pulse"
        } else {
            ""
        }
    );
    let banner = elc("div", &banner_class);
    banner.set_attribute("role", "status").ok();
    banner.set_attribute("aria-live", "polite").ok();
    let banner_text = if finished {
        if winner.as_str() == Some("draw") {
            format!("対戦終了：引き分け（{} 対 {}）", score_at(0), score_at(1))
        } else if let Some(w) = winner.as_i64() {
            format!(
                "対戦終了：勝者 {}（{} 対 {}）",
                name_of(w),
                score_at(0),
                score_at(1)
            )
        } else {
            "対戦終了".to_string()
        }
    } else if my_turn {
        if can_pass {
            "あなたの手番です（置ける場所がありません。盤面を下にスワイプでパスしてください）"
                .to_string()
        } else {
            format!("あなたの手番です（置ける手 {} 件）", placements.len())
        }
    } else {
        format!("{} の手番です（待機中）", name_of(turn))
    };
    banner.set_text_content(Some(&banner_text));
    let last_pass_seat = state.get("lastPassSeat").and_then(|v| v.as_i64());
    if let Some(seat) = last_pass_seat {
        if !finished {
            let badge = elt(
                "span",
                "og-badge",
                &format!("{} がパスしました", name_of(seat)),
            );
            push(&banner, &badge);
        }
    }
    push(&root, &banner);

    // スコア行
    let score_row = elc("div", "og-score-row");
    if let Some(players) = state.get("players").and_then(|v| v.as_array()) {
        for p in players {
            let seat = p.get("seat").and_then(|v| v.as_i64()).unwrap_or(-1);
            let class = format!(
                "og-score{}",
                if turn == seat && !finished {
                    " og-score-turn"
                } else {
                    ""
                }
            );
            let span = elc("span", &class);
            let swatch = els(
                "span",
                "",
                &format!(
                    "display:inline-block;width:14px;height:14px;border-radius:3px;background:{};vertical-align:-2px",
                    SEAT_COLORS.get(seat as usize).copied().unwrap_or("#999")
                ),
            );
            swatch.set_attribute("aria-hidden", "true").ok();
            push(&span, &swatch);
            let remaining = used_of(&state, seat).iter().filter(|u| !**u).count();
            let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("");
            push(
                &span,
                &elt(
                    "span",
                    "",
                    &format!(
                        " {name}{}：{} マス・残りピース {remaining}",
                        if seat == seat_me {
                            "（あなた）"
                        } else {
                            ""
                        },
                        score_at(seat)
                    ),
                ),
            );
            push(&score_row, &span);
        }
    }
    push(&root, &score_row);

    // 盤面＋ピース操作の横並び
    let flex = els(
        "div",
        "",
        "display:flex;flex-wrap:wrap;gap:16px;align-items:flex-start",
    );

    // 2D 盤面
    let board_el = els(
        "div",
        "",
        &format!(
            "display:grid;grid-template-columns:repeat({SIZE}, minmax(0, 1fr));gap:2px;width:min(92vw, 420px);padding:6px;border-radius:10px;background:#ddd3bd;border:2px solid #c9b489;touch-action:none"
        ),
    );
    board_el.set_attribute("role", "grid").ok();
    board_el
        .set_attribute(
            "aria-label",
            "テリトリオ盤面（右スワイプで回転・左スワイプで反転・下スワイプでパス）",
        )
        .ok();
    for (index, value) in board.iter().enumerate() {
        let index = index as i64;
        let owner: i64 = match value {
            1 => 0,
            2 => 1,
            _ => -1,
        };
        let in_preview = preview_set.contains(&index);
        let is_last = last_move_set.contains(&index);
        let is_corner = index == 0 || index == SIZE * SIZE - 1;
        let corner_seat: i64 = if index == 0 { 0 } else { 1 };
        let background = if owner >= 0 {
            SEAT_COLORS[owner as usize].to_string()
        } else if in_preview {
            if preview_legal {
                "#8fce6e".to_string()
            } else {
                "#e79a8f".to_string()
            }
        } else if is_corner {
            SEAT_BG[corner_seat as usize].to_string()
        } else {
            "#fffdf6".to_string()
        };
        let style = format!(
            "aspect-ratio:1;border:{};border-radius:3px;background:{};cursor:{};touch-action:manipulation;padding:0;font-size:10px;color:{};line-height:1{}",
            if is_last { "2px solid #d9a41c" } else { "1px solid #d8c9a3" },
            background,
            if my_turn && selected_piece.is_some() { "pointer" } else { "default" },
            SEAT_COLORS[corner_seat as usize],
            if in_preview { ";box-shadow:inset 0 0 0 2px rgba(0,0,0,0.35)" } else { "" }
        );
        let cell = els(
            "div",
            if owner >= 0 && is_last {
                "juice-pop"
            } else {
                ""
            },
            &style,
        );
        cell.set_attribute("role", "gridcell").ok();
        cell.set_attribute(
            "tabindex",
            if my_turn && selected_piece.is_some() {
                "0"
            } else {
                "-1"
            },
        )
        .ok();
        cell.set_attribute(
            "aria-disabled",
            if !my_turn || selected_piece.is_none() {
                "true"
            } else {
                "false"
            },
        )
        .ok();
        let mut label = format!("{}行{}列", index / SIZE + 1, index % SIZE + 1);
        if owner >= 0 {
            label.push_str(&format!(" {}の陣地", name_of(owner)));
        } else if is_corner {
            label.push_str(&format!(" {}の開始角", player_name_at(corner_seat)));
        }
        if in_preview {
            label.push_str(" プレビュー中");
        }
        cell.set_attribute("aria-label", &label).ok();
        if owner < 0 && is_corner {
            cell.set_text_content(Some("☆"));
        }
        if my_turn && selected_piece.is_some() {
            let st2 = st.clone();
            let room2 = room.clone();
            on_click(&cell, move || {
                on_cell(&st2, &room2, index);
            });
        }
        push(&board_el, &cell);
    }
    push(&flex, &board_el);

    // ピースと操作
    let side = els("div", "", "flex:1 1 220px;min-width:220px");
    let piece_group = els("div", "", "display:flex;flex-wrap:wrap;gap:6px");
    piece_group.set_attribute("role", "group").ok();
    piece_group.set_attribute("aria-label", "ピース選択").ok();
    let defs = pieces();
    for (piece, def) in defs.iter().enumerate() {
        let piece = piece as i64;
        let used_by_me = my_used.get(piece as usize).copied().unwrap_or(false);
        let shape = transform_piece(piece, rotation, flip);
        let max_r = shape.iter().map(|c| c.0).max().unwrap_or(0);
        let max_c = shape.iter().map(|c| c.1).max().unwrap_or(0);
        let cell_set: HashSet<(i64, i64)> = shape.iter().copied().collect();
        let selected = selected_piece == Some(piece);
        let disabled = !my_turn || used_by_me;
        let my_color = SEAT_COLORS[seat_me.max(0) as usize];
        let item_style = format!(
            "display:flex;flex-direction:column;align-items:center;gap:2px;padding:6px 6px 4px;min-height:48px;border-radius:8px;border:{};background:{};opacity:{};cursor:{};touch-action:manipulation",
            if selected { format!("3px solid {my_color}") } else { "1px solid #c9b489".to_string() },
            if used_by_me { "#e8e2d4" } else { "#fffdf6" },
            if used_by_me { "0.45" } else { "1" },
            if disabled { "default" } else { "pointer" }
        );
        let item = els("div", "", &item_style);
        item.set_attribute("aria-pressed", if selected { "true" } else { "false" })
            .ok();
        item.set_attribute(
            "aria-label",
            &format!(
                "{}（{}マス）{}",
                def.0,
                def.1.len(),
                if used_by_me { " 使用済み" } else { "" }
            ),
        )
        .ok();
        if disabled {
            item.set_attribute("aria-disabled", "true").ok();
            item.set_attribute("tabindex", "-1").ok();
        }
        let mini = els(
            "span",
            "",
            &format!(
                "display:grid;grid-template-columns:repeat({}, 9px);gap:1px",
                max_c + 1
            ),
        );
        mini.set_attribute("aria-hidden", "true").ok();
        for i in 0..(max_r + 1) * (max_c + 1) {
            let r = i / (max_c + 1);
            let c = i % (max_c + 1);
            let filled = cell_set.contains(&(r, c));
            let dot = els(
                "span",
                "",
                &format!(
                    "width:9px;height:9px;border-radius:2px;background:{}",
                    if filled { my_color } else { "transparent" }
                ),
            );
            push(&mini, &dot);
        }
        push(&item, &mini);
        let name_span = els("span", "", "font-size:10px;line-height:1.1");
        name_span.set_text_content(Some(def.0));
        push(&item, &name_span);
        if !disabled {
            let st2 = st.clone();
            on_click(&item, move || {
                play_se("select");
                let mut s = st2.borrow_mut();
                s.selected_piece = Some(piece);
                s.anchor = None;
                drop(s);
                render_inner(&st2);
            });
        }
        push(&piece_group, &item);
    }
    push(&side, &piece_group);

    // 回転・反転・パス（スワイプ代替ボタン。冒頭コメント参照）
    if my_turn && selected_piece.is_some() {
        let ops = elc("div", "og-actions");
        let rotate_btn = btn("og-btn", "回転");
        {
            let st2 = st.clone();
            on_click(&rotate_btn, move || {
                play_se("click");
                let mut s = st2.borrow_mut();
                s.rotation = (s.rotation + 1) % 4;
                drop(s);
                render_inner(&st2);
            });
        }
        push(&ops, &rotate_btn);
        let flip_btn = btn("og-btn", "反転");
        {
            let st2 = st.clone();
            on_click(&flip_btn, move || {
                play_se("click");
                let mut s = st2.borrow_mut();
                s.flip = !s.flip;
                drop(s);
                render_inner(&st2);
            });
        }
        push(&ops, &flip_btn);
        push(&side, &ops);
    }
    if can_pass {
        let ops = elc("div", "og-actions");
        let pass_btn = btn("og-btn og-btn-primary", "パス");
        {
            let st2 = st.clone();
            let room2 = room.clone();
            on_click(&pass_btn, move || {
                if room2.busy() {
                    return;
                }
                play_se("play");
                room2.move_action(json!({ "type": "pass" }));
                let mut s = st2.borrow_mut();
                s.selected_piece = None;
                s.anchor = None;
            });
        }
        push(&ops, &pass_btn);
        push(&side, &ops);
    }

    // 案内文（原本の出し分けそのまま）
    let guidance = if my_turn && selected_piece.is_none() && !can_pass {
        "ピースを選んでから、盤面で置く位置（左上）をタップしてください。盤面の右スワイプで回転、左スワイプで反転（R / F キーでも可）。"
    } else if my_turn && selected_piece.is_some() {
        if preview_cells.is_none() {
            "盤面をタップするとプレビューが出ます。はみ出す位置には置けません。"
        } else if preview_legal {
            "置けます。同じマスをもう一度タップすると置きます。"
        } else {
            "そこには置けません（自分のピースと角で接し、辺では接しない置き方のみ可）。"
        }
    } else {
        "自分の角（☆）から始め、自分のピースと角でのみ接するように広げます。両者とも置けなくなったら終了し、マス数の多い方が勝ちです。置ける場所がないときは盤面を下にスワイプでパス（P キーでも可）。"
    };
    push(&side, &elt("p", "og-muted", guidance));
    push(&flex, &side);
    push(&root, &flex);
    push(&area, &root);
}

/// マスタップ = プレビュー位置を決める。プレビューが合法な位置をもう一度
/// タップするとそのまま置く（原本 onCell）。
fn on_cell(st: &Rc<RefCell<TerritoryState>>, room: &RoomHandle, index: i64) {
    let view = st.borrow().view.clone();
    let Some(view) = view else { return };
    let Some(state) = state(&view) else { return };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let finished = state
        .get("finished")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let turn = state.get("turn").and_then(|v| v.as_i64()).unwrap_or(0);
    if finished || turn != seat_me {
        return;
    }
    let (selected_piece, rotation, flip, anchor) = {
        let s = st.borrow();
        (s.selected_piece, s.rotation, s.flip, s.anchor)
    };
    let Some(piece) = selected_piece else { return };
    let board = board_of(&state);
    let my_used = used_of(&state, seat_me);
    if anchor == Some(index) {
        // 同じマスの再タップ: 合法ならそのまま置く
        let cells = placement_cells(piece, rotation, flip, index / SIZE, index % SIZE);
        if let Some(cells) = cells {
            let legal = !my_used.get(piece as usize).copied().unwrap_or(false)
                && is_legal(&board, seat_me, &cells);
            if legal {
                if room.busy() {
                    return;
                }
                play_se("play");
                room.move_action(json!({ "type": "place", "piece": piece, "cells": cells }));
                let mut s = st.borrow_mut();
                s.selected_piece = None;
                s.anchor = None;
                return;
            }
        }
    }
    play_se("select");
    st.borrow_mut().anchor = Some(index);
    render_inner(st);
}
