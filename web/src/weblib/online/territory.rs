//! テリトリオ（2人）: ポリオミノを角接触だけで広げる陣取りボードゲーム。
//!
//! 原本: deshihito/BOT web/lib/online/games/territory.ts
//! 盤面: 10×10、index = row*10+col。0=空, 1=seat0, 2=seat1。
//! seat0 は左上 (0,0)、seat1 は右下 (9,9) の角から開始する。
//! 最初のピースは自分の角を含み、2手目以降は自分のピースと角でのみ接し、
//! 辺で接してはいけない。両者連続パスで終了し、マス数が多い方が勝ち。
//! 状態: { players, board, used, turn, passStreak, finished, winner, lastMove, lastPassSeat }

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Territory;
pub static TERRITORY: Territory = Territory;

pub const TERRITORY_SIZE: i64 = 10;

/// ピース定義（名前, セル一覧）。両プレイヤー共通の全12種、各1個。
pub fn territory_pieces() -> Vec<(&'static str, Vec<(i64, i64)>)> {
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

pub const TERRITORY_PIECE_COUNT: usize = 12;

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
        .map(|(r, c)| format!("{},{}", r, c))
        .collect::<Vec<_>>()
        .join(";")
}

/// ピースを反転（flip: 左右反転）→回転（rotation: 時計回り90度×n）した正規化済み形状。
pub fn transform_territory_piece(piece_index: i64, rotation: i64, flip: bool) -> Vec<(i64, i64)> {
    let pieces = territory_pieces();
    let Some(def) = pieces.get(piece_index as usize) else {
        return Vec::new();
    };
    let mut cells: Vec<(i64, i64)> = def
        .1
        .iter()
        .map(|(r, c)| (*r, if flip { -*c } else { *c }))
        .collect();
    let turns = rotation.rem_euclid(4);
    for _ in 0..turns {
        cells = cells.iter().map(|(r, c)| (*c, -*r)).collect();
    }
    normalize_cells(&cells)
}

/// ピースの全ての異なる向き（回転4×反転2から重複を除いたもの）。
pub fn territory_transforms(piece_index: i64) -> Vec<Vec<(i64, i64)>> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for flip in [false, true] {
        for rotation in 0..4 {
            let shape = transform_territory_piece(piece_index, rotation, flip);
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
pub fn placement_cells(
    piece_index: i64,
    rotation: i64,
    flip: bool,
    row: i64,
    col: i64,
) -> Option<Vec<i64>> {
    let shape = transform_territory_piece(piece_index, rotation, flip);
    if shape.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for (dr, dc) in &shape {
        let r = row + dr;
        let c = col + dc;
        if !(0..TERRITORY_SIZE).contains(&r) || !(0..TERRITORY_SIZE).contains(&c) {
            return None;
        }
        out.push(r * TERRITORY_SIZE + c);
    }
    out.sort();
    Some(out)
}

pub fn ter_start_corner(seat: i64) -> i64 {
    if seat == 0 {
        0
    } else {
        TERRITORY_SIZE * TERRITORY_SIZE - 1
    }
}

pub fn territory_scores(board: &[i64]) -> (i64, i64) {
    let mut n0 = 0;
    let mut n1 = 0;
    for v in board {
        if *v == 1 {
            n0 += 1;
        } else if *v == 2 {
            n1 += 1;
        }
    }
    (n0, n1)
}

fn ter_legality(board: &[i64], seat: i64, cells: &[i64]) -> Result<(), String> {
    let own = seat + 1;
    if cells.is_empty() {
        return Err("置くマスが指定されていません".to_string());
    }
    let mut uniq = cells.to_vec();
    uniq.sort();
    uniq.dedup();
    if uniq.len() != cells.len() {
        return Err("マスが重複しています".to_string());
    }
    for &idx in cells {
        if !(0..TERRITORY_SIZE * TERRITORY_SIZE).contains(&idx) {
            return Err("盤外のマスが含まれています".to_string());
        }
        if board[idx as usize] != 0 {
            return Err("既に埋まっているマスがあります".to_string());
        }
    }
    let first_move = !board.contains(&own);
    if first_move {
        if !cells.contains(&ter_start_corner(seat)) {
            return Err("最初のピースは自分の角のマスを含めてください".to_string());
        }
        return Ok(());
    }
    let mut touches_corner = false;
    for &idx in cells {
        let r = idx / TERRITORY_SIZE;
        let c = idx % TERRITORY_SIZE;
        for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let nr = r + dr;
            let nc = c + dc;
            if !(0..TERRITORY_SIZE).contains(&nr) || !(0..TERRITORY_SIZE).contains(&nc) {
                continue;
            }
            if board[(nr * TERRITORY_SIZE + nc) as usize] == own {
                return Err("自分のピースと辺で接する置き方はできません".to_string());
            }
        }
        for (dr, dc) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
            let nr = r + dr;
            let nc = c + dc;
            if !(0..TERRITORY_SIZE).contains(&nr) || !(0..TERRITORY_SIZE).contains(&nc) {
                continue;
            }
            if board[(nr * TERRITORY_SIZE + nc) as usize] == own {
                touches_corner = true;
            }
        }
    }
    if !touches_corner {
        return Err("自分のピースと角で接するように置いてください".to_string());
    }
    Ok(())
}

/// 配置 cells が、そのピースの回転/反転のいずれかと一致するか。
fn ter_shape_matches(piece_index: i64, cells: &[i64]) -> bool {
    let pieces = territory_pieces();
    let Some(def) = pieces.get(piece_index as usize) else {
        return false;
    };
    if cells.len() != def.1.len() {
        return false;
    }
    let local: Vec<(i64, i64)> = cells
        .iter()
        .map(|idx| (idx / TERRITORY_SIZE, idx % TERRITORY_SIZE))
        .collect();
    let key = cells_key(&normalize_cells(&local));
    territory_transforms(piece_index)
        .iter()
        .any(|shape| cells_key(shape) == key)
}

pub fn is_legal_territory_placement(board: &[i64], seat: i64, cells: &[i64]) -> bool {
    ter_legality(board, seat, cells).is_ok()
}

/// seat が現在置ける全ての手（ピース×向き×位置）を列挙する。
pub fn enumerate_territory_placements(
    board: &[i64],
    seat: i64,
    used_pieces: &[bool],
) -> Vec<(i64, Vec<i64>)> {
    let mut out = Vec::new();
    for piece in 0..TERRITORY_PIECE_COUNT as i64 {
        if used_pieces.get(piece as usize).copied().unwrap_or(false) {
            continue;
        }
        for shape in territory_transforms(piece) {
            for row in 0..TERRITORY_SIZE {
                for col in 0..TERRITORY_SIZE {
                    let mut cells: Vec<i64> = Vec::new();
                    let mut in_bounds = true;
                    for (dr, dc) in &shape {
                        let r = row + dr;
                        let c = col + dc;
                        if r >= TERRITORY_SIZE || c >= TERRITORY_SIZE {
                            in_bounds = false;
                            break;
                        }
                        cells.push(r * TERRITORY_SIZE + c);
                    }
                    if !in_bounds {
                        continue;
                    }
                    cells.sort();
                    if ter_legality(board, seat, &cells).is_ok() {
                        out.push((piece, cells));
                    }
                }
            }
        }
    }
    out
}

fn ter_winner_by_scores(board: &[i64]) -> Value {
    let (n0, n1) = territory_scores(board);
    if n0 == n1 {
        json!("draw")
    } else {
        json!(if n0 > n1 { 0 } else { 1 })
    }
}

fn board_of(state: &Value) -> Vec<i64> {
    state["board"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
        .unwrap_or_else(|| vec![0; 100])
}

fn used_of(state: &Value) -> Vec<Vec<bool>> {
    state["used"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| {
                    row.as_array()
                        .map(|a| a.iter().map(|v| v.as_bool().unwrap_or(false)).collect())
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default()
}

impl OnlineGame for Territory {
    fn id(&self) -> &'static str {
        "territory"
    }
    fn title(&self) -> &'static str {
        "テリトリオ"
    }
    fn min_players(&self) -> usize {
        2
    }
    fn max_players(&self) -> usize {
        2
    }
    fn cpu_supported(&self) -> bool {
        true
    }
    fn chat_enabled(&self) -> bool {
        true
    }

    fn create_state(
        &self,
        players: &[SeatInfo],
        _options: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if players.len() != 2 {
            return Err("テリトリオは2人専用です".to_string());
        }
        Ok(json!({
            "players": serde_json::to_value(players).unwrap(),
            "board": vec![0i64; 100],
            "used": [
                vec![false; TERRITORY_PIECE_COUNT],
                vec![false; TERRITORY_PIECE_COUNT],
            ],
            "turn": 0,
            "passStreak": 0,
            "finished": false,
            "winner": Value::Null,
            "lastMove": Value::Null,
            "lastPassSeat": Value::Null,
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if state["finished"].as_bool().unwrap_or(false) {
            return Err("対局は終了しています".to_string());
        }
        let n = state["players"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
        if seat < 0 || seat >= n {
            return Err("不正な席です".to_string());
        }
        if seat != state["turn"].as_i64().unwrap_or(0) {
            return Err("あなたの手番ではありません".to_string());
        }
        if !action.is_object() {
            return Err("不明なアクションです".to_string());
        }
        let used = used_of(state);
        let board = board_of(state);

        if action["type"].as_str() == Some("pass") {
            let my_used = used.get(seat as usize).cloned().unwrap_or_default();
            if !enumerate_territory_placements(&board, seat, &my_used).is_empty() {
                return Err("置けるピースがあるのでパスできません".to_string());
            }
            let mut next = state.clone();
            let streak = state["passStreak"].as_i64().unwrap_or(0) + 1;
            next["passStreak"] = json!(streak);
            next["lastPassSeat"] = json!(seat);
            next["lastMove"] = Value::Null;
            if streak >= 2 {
                next["finished"] = json!(true);
                next["winner"] = ter_winner_by_scores(&board);
            } else {
                next["turn"] = json!(1 - seat);
            }
            return Ok(next);
        }

        if action["type"].as_str() == Some("place") {
            let piece = action["piece"].as_i64();
            if piece.is_none()
                || piece.unwrap() < 0
                || piece.unwrap() >= TERRITORY_PIECE_COUNT as i64
            {
                return Err("ピースが不正です".to_string());
            }
            let piece = piece.unwrap();
            if used
                .get(seat as usize)
                .and_then(|row| row.get(piece as usize))
                .copied()
                .unwrap_or(false)
            {
                return Err("そのピースは既に使っています".to_string());
            }
            let cells_raw = action["cells"].as_array().cloned().unwrap_or_default();
            if action["cells"].as_array().is_none()
                || cells_raw.iter().any(|v| v.as_i64().is_none())
            {
                return Err("置くマスが不正です".to_string());
            }
            let cells: Vec<i64> = cells_raw.iter().map(|v| v.as_i64().unwrap_or(0)).collect();
            if !ter_shape_matches(piece, &cells) {
                return Err("ピースの形と一致しない置き方です".to_string());
            }
            ter_legality(&board, seat, &cells)?;
            let mut next = state.clone();
            let own = seat + 1;
            let mut next_board = board.clone();
            for idx in &cells {
                next_board[*idx as usize] = own;
            }
            next["board"] = json!(next_board);
            let mut next_used = used.clone();
            next_used[seat as usize][piece as usize] = true;
            next["used"] = json!(next_used);
            next["passStreak"] = json!(0);
            next["lastPassSeat"] = Value::Null;
            let mut sorted_cells = cells.clone();
            sorted_cells.sort();
            next["lastMove"] = json!({ "seat": seat, "piece": piece, "cells": sorted_cells });
            next["turn"] = json!(1 - seat);
            return Ok(next);
        }

        Err("不明なアクションです".to_string())
    }

    fn view_for(&self, state: &Value, _seat: i64) -> Value {
        let board = board_of(state);
        let (n0, n1) = territory_scores(&board);
        json!({
            "board": board,
            "used": state["used"],
            "turn": state["turn"],
            "passStreak": state["passStreak"],
            "scores": [n0, n1],
            "finished": state["finished"],
            "winner": state["winner"],
            "lastMove": state["lastMove"],
            "lastPassSeat": state["lastPassSeat"],
            "players": state["players"],
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "pass" => Some(json!({ "type": "pass" })),
            "place" => {
                let piece = obj.get("piece")?.as_i64()?;
                let cells_arr = obj.get("cells")?.as_array()?;
                if cells_arr.is_empty() {
                    return None;
                }
                let mut cells = Vec::new();
                for v in cells_arr {
                    cells.push(v.as_i64()?);
                }
                Some(json!({ "type": "place", "piece": piece, "cells": cells }))
            }
            _ => None,
        }
    }

    fn phase_of(&self, state: &Value) -> String {
        if state["finished"].as_bool().unwrap_or(false) {
            "finished".to_string()
        } else {
            "playing".to_string()
        }
    }

    fn is_finished(&self, state: &Value) -> bool {
        state["finished"].as_bool().unwrap_or(false)
    }

    fn on_player_left(&self, state: &Value, seat: i64) -> Option<Result<Value, String>> {
        let n = state["players"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
        if seat < 0 || seat >= n {
            return Some(Err("不正な席です".to_string()));
        }
        if state["finished"].as_bool().unwrap_or(false) {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        next["finished"] = json!(true);
        next["winner"] = json!(if seat == 0 { 1 } else { 0 });
        Some(Ok(next))
    }

    fn cpu_action(&self, state: &Value, seat: i64, rng: Rng) -> Option<Value> {
        if state["finished"].as_bool().unwrap_or(false)
            || seat != state["turn"].as_i64().unwrap_or(0)
        {
            return None;
        }
        let board = board_of(state);
        let used = used_of(state);
        let my_used = used.get(seat as usize).cloned().unwrap_or_default();
        let placements = enumerate_territory_placements(&board, seat, &my_used);
        if placements.is_empty() {
            return Some(json!({ "type": "pass" }));
        }
        // 貪欲: 大きいピース優先。次点で、置いた後に自分の角に接する
        // 空きマス（次の展開先）が多い手を選ぶ。
        let mut best: Option<(i64, Vec<i64>)> = None;
        let mut best_score = f64::NEG_INFINITY;
        for cand in &placements {
            let placed: Vec<i64> = cand.1.clone();
            let mut frontier: Vec<i64> = Vec::new();
            for idx in &cand.1 {
                let r = idx / TERRITORY_SIZE;
                let c = idx % TERRITORY_SIZE;
                for (dr, dc) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
                    let nr = r + dr;
                    let nc = c + dc;
                    if !(0..TERRITORY_SIZE).contains(&nr) || !(0..TERRITORY_SIZE).contains(&nc) {
                        continue;
                    }
                    let n_idx = nr * TERRITORY_SIZE + nc;
                    if board[n_idx as usize] == 0
                        && !placed.contains(&n_idx)
                        && !frontier.contains(&n_idx)
                    {
                        frontier.push(n_idx);
                    }
                }
            }
            let score = cand.1.len() as f64 * 1000.0 + frontier.len() as f64 + rng() * 0.5;
            if score > best_score {
                best_score = score;
                best = Some(cand.clone());
            }
        }
        match best {
            Some((piece, cells)) => {
                Some(json!({ "type": "place", "piece": piece, "cells": cells }))
            }
            None => Some(json!({ "type": "pass" })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players() -> Vec<SeatInfo> {
        vec![
            SeatInfo {
                seat: 0,
                name: "A".into(),
            },
            SeatInfo {
                seat: 1,
                name: "B".into(),
            },
        ]
    }

    fn zero_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    #[test]
    fn first_move_must_include_corner() {
        let mut rng = zero_rng();
        let state = TERRITORY
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        // ドミノを角 (0,0) から横に置くのは合法。
        let next = TERRITORY
            .apply_action(
                &state,
                0,
                &json!({"type": "place", "piece": 1, "cells": [0, 1]}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(board_of(&next)[0], 1);
        assert_eq!(next["turn"], json!(1));
        // 角を含まない初手はエラー。
        assert_eq!(
            TERRITORY
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "place", "piece": 1, "cells": [11, 12]}),
                    &mut rng
                )
                .unwrap_err(),
            "最初のピースは自分の角のマスを含めてください"
        );
        // 形が違う置き方はエラー。
        assert_eq!(
            TERRITORY
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "place", "piece": 1, "cells": [0, 2]}),
                    &mut rng
                )
                .unwrap_err(),
            "ピースの形と一致しない置き方です"
        );
    }

    #[test]
    fn edge_contact_rejected_corner_contact_ok() {
        let mut rng = zero_rng();
        let mut state = TERRITORY
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        state = TERRITORY
            .apply_action(
                &state,
                0,
                &json!({"type": "place", "piece": 1, "cells": [0, 1]}),
                &mut rng,
            )
            .unwrap();
        state = TERRITORY
            .apply_action(
                &state,
                1,
                &json!({"type": "place", "piece": 0, "cells": [99]}),
                &mut rng,
            )
            .unwrap();
        // seat0 の2手目: (1,2) のミニは (0,1) と角接触のみで合法。
        let ok = TERRITORY
            .apply_action(
                &state,
                0,
                &json!({"type": "place", "piece": 0, "cells": [12]}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(board_of(&ok)[12], 1);
        // (1,0) は (0,0) と辺接触するのでエラー。
        assert_eq!(
            TERRITORY
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "place", "piece": 0, "cells": [10]}),
                    &mut rng
                )
                .unwrap_err(),
            "自分のピースと辺で接する置き方はできません"
        );
    }

    #[test]
    fn pass_rejected_when_placement_exists_and_left_wins() {
        let mut rng = zero_rng();
        let state = TERRITORY
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(
            TERRITORY
                .apply_action(&state, 0, &json!({"type": "pass"}), &mut rng)
                .unwrap_err(),
            "置けるピースがあるのでパスできません"
        );
        assert_eq!(
            TERRITORY
                .apply_action(&state, 1, &json!({"type": "pass"}), &mut rng)
                .unwrap_err(),
            "あなたの手番ではありません"
        );
        let next = TERRITORY.on_player_left(&state, 1).unwrap().unwrap();
        assert_eq!(next["winner"], json!(0));
        assert!(TERRITORY.is_finished(&next));
    }

    #[test]
    fn transforms_and_cpu() {
        // スクエアは回転・反転で不変なので向きは1通り、ドミノは2通り。
        assert_eq!(territory_transforms(5).len(), 1);
        assert_eq!(territory_transforms(1).len(), 2);
        assert_eq!(placement_cells(1, 0, false, 0, 0), Some(vec![0, 1]));
        assert_eq!(placement_cells(1, 0, false, 0, 9), None);
        let mut rng = zero_rng();
        let state = TERRITORY
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        let action = TERRITORY.cpu_action(&state, 0, &mut rng).unwrap();
        assert_eq!(action["type"], json!("place"));
        // CPU の手は実際に適用できる。
        TERRITORY
            .apply_action(&state, 0, &action, &mut rng)
            .unwrap();
    }
}
