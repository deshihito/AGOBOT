//! 四目並べ（コネクト4）のルールモジュール。6行×7列、重力落下。
//!
//! 原本: deshihito/BOT web/lib/online/games/connect4.ts
//! 石: 0=空, 1=seat0, 2=seat1。index = row*7+col、row0=最上段。
//! 状態: { players, board, turn, lastMove, winCells, finished, winner }

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Connect4;
pub static CONNECT4: Connect4 = Connect4;

const ROWS: i64 = 6;
const COLS: i64 = 7;
const DIRS: [(i64, i64); 4] = [(0, 1), (1, 0), (1, 1), (1, -1)];

fn board_of(state: &Value) -> Vec<i64> {
    state["board"]
        .as_array()
        .map(|cells| cells.iter().map(|c| c.as_i64().unwrap_or(0)).collect())
        .unwrap_or_else(|| vec![0; 42])
}

fn drop_index(board: &[i64], col: i64) -> Option<usize> {
    for row in (0..ROWS).rev() {
        let idx = (row * COLS + col) as usize;
        if board[idx] == 0 {
            return Some(idx);
        }
    }
    None
}

fn legal_cols(board: &[i64]) -> Vec<i64> {
    (0..COLS)
        .filter(|&col| drop_index(board, col).is_some())
        .collect()
}

fn find_win(board: &[i64], stone: i64) -> Option<Vec<i64>> {
    for row in 0..ROWS {
        for col in 0..COLS {
            if board[(row * COLS + col) as usize] != stone {
                continue;
            }
            for (dr, dc) in DIRS {
                let mut cells = Vec::new();
                for k in 0..4 {
                    let r = row + dr * k;
                    let c = col + dc * k;
                    if !(0..ROWS).contains(&r) || !(0..COLS).contains(&c) {
                        break;
                    }
                    if board[(r * COLS + c) as usize] != stone {
                        break;
                    }
                    cells.push(r * COLS + c);
                }
                if cells.len() == 4 {
                    return Some(cells);
                }
            }
        }
    }
    None
}

fn simulate(board: &[i64], col: i64, stone: i64) -> Option<Vec<i64>> {
    let idx = drop_index(board, col)?;
    let mut next = board.to_vec();
    next[idx] = stone;
    Some(next)
}

fn make_state(
    players: Value,
    board: Vec<i64>,
    turn: i64,
    last_move: Option<i64>,
    win_cells: Vec<i64>,
    finished: bool,
    winner: Value,
) -> Value {
    json!({
        "players": players,
        "board": board,
        "turn": turn,
        "lastMove": last_move,
        "winCells": win_cells,
        "finished": finished,
        "winner": winner,
    })
}

impl OnlineGame for Connect4 {
    fn id(&self) -> &'static str {
        "connect4"
    }
    fn title(&self) -> &'static str {
        "四目並べ"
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
            return Err("四目並べは2人専用です".to_string());
        }
        Ok(make_state(
            serde_json::to_value(players).unwrap(),
            vec![0; 42],
            0,
            None,
            Vec::new(),
            false,
            Value::Null,
        ))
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
        let turn = state["turn"].as_i64().unwrap_or(0);
        if seat != turn {
            return Err("あなたの手番ではありません".to_string());
        }
        if !action.is_object() || action["type"].as_str() != Some("drop") {
            return Err("不明なアクションです".to_string());
        }
        let col = action["col"].as_i64().unwrap_or(-1);
        if !(0..COLS).contains(&col) {
            return Err("列が範囲外です".to_string());
        }
        let board = board_of(state);
        let Some(landing) = drop_index(&board, col) else {
            return Err("その列は満杯です".to_string());
        };
        let stone = seat + 1;
        let mut next_board = board.clone();
        next_board[landing] = stone;
        let players = state["players"].clone();
        if let Some(win) = find_win(&next_board, stone) {
            return Ok(make_state(
                players,
                next_board,
                turn,
                Some(landing as i64),
                win,
                true,
                json!(seat),
            ));
        }
        if next_board.iter().all(|&v| v != 0) {
            return Ok(make_state(
                players,
                next_board,
                turn,
                Some(landing as i64),
                Vec::new(),
                true,
                json!("draw"),
            ));
        }
        Ok(make_state(
            players,
            next_board,
            1 - seat,
            Some(landing as i64),
            Vec::new(),
            false,
            Value::Null,
        ))
    }

    fn view_for(&self, state: &Value, _seat: i64) -> Value {
        json!({
            "board": state["board"],
            "turn": state["turn"],
            "lastMove": state["lastMove"],
            "winCells": state["winCells"],
            "finished": state["finished"],
            "winner": state["winner"],
            "players": state["players"],
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "drop" {
            return None;
        }
        let col = obj.get("col")?.as_i64()?;
        if !(0..COLS).contains(&col) {
            return None;
        }
        Some(json!({ "type": "drop", "col": col }))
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
        if state["finished"].as_bool().unwrap_or(false) {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        next["finished"] = json!(true);
        next["winner"] = json!(if seat == 0 { 1 } else { 0 });
        Some(Ok(next))
    }

    fn cpu_action(&self, state: &Value, seat: i64, rng: Rng) -> Option<Value> {
        if state["finished"].as_bool().unwrap_or(false) {
            return None;
        }
        let board = board_of(state);
        let legal = legal_cols(&board);
        if legal.is_empty() {
            return None;
        }
        let my_stone = seat + 1;
        let opp_stone = (1 - seat) + 1;
        // 1. 自分の勝ち手。
        for col in &legal {
            if let Some(sim) = simulate(&board, *col, my_stone) {
                if find_win(&sim, my_stone).is_some() {
                    return Some(json!({ "type": "drop", "col": col }));
                }
            }
        }
        // 2. 相手の勝ち阻止手。
        for col in &legal {
            if let Some(sim) = simulate(&board, *col, opp_stone) {
                if find_win(&sim, opp_stone).is_some() {
                    return Some(json!({ "type": "drop", "col": col }));
                }
            }
        }
        // 3. 相手に即勝ちを与えない列に絞る（安全な列が残る場合のみ）。
        let safe: Vec<i64> = legal
            .iter()
            .copied()
            .filter(|&col| {
                let Some(sim) = simulate(&board, col, my_stone) else {
                    return false;
                };
                for opp_col in legal_cols(&sim) {
                    if let Some(opp_sim) = simulate(&sim, opp_col, opp_stone) {
                        if find_win(&opp_sim, opp_stone).is_some() {
                            return false;
                        }
                    }
                }
                true
            })
            .collect();
        let pool = if safe.is_empty() { legal } else { safe };
        // 4. 中央寄せ。中央からの距離が最小の列群から rng で選ぶ。
        let min_dist = pool.iter().map(|c| (c - 3).abs()).min().unwrap_or(0);
        let centered: Vec<i64> = pool
            .iter()
            .copied()
            .filter(|c| (c - 3).abs() == min_dist)
            .collect();
        if centered.contains(&3) {
            return Some(json!({ "type": "drop", "col": 3 }));
        }
        let pick = centered
            .get((rng() * centered.len() as f64).floor() as usize)
            .copied()
            .unwrap_or(centered[0]);
        Some(json!({ "type": "drop", "col": pick }))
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

    fn no_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    #[test]
    fn drop_lands_on_bottom_and_alternates() {
        let mut rng = no_rng();
        let state = CONNECT4
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        let next = CONNECT4
            .apply_action(&state, 0, &json!({"type": "drop", "col": 3}), &mut rng)
            .unwrap();
        assert_eq!(board_of(&next)[5 * 7 + 3], 1);
        assert_eq!(next["turn"], json!(1));
        assert_eq!(next["lastMove"], json!(5 * 7 + 3));
        assert_eq!(next["winCells"], json!([]));
    }

    #[test]
    fn vertical_four_wins() {
        let mut rng = no_rng();
        let mut state = CONNECT4
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        for (seat, col) in [(0, 0), (1, 1), (0, 0), (1, 1), (0, 0), (1, 1), (0, 0)] {
            state = CONNECT4
                .apply_action(&state, seat, &json!({"type": "drop", "col": col}), &mut rng)
                .unwrap();
        }
        assert_eq!(state["winner"], json!(0));
        assert_eq!(state["winCells"].as_array().unwrap().len(), 4);
        assert!(CONNECT4.is_finished(&state));
    }

    #[test]
    fn cpu_blocks_opponent_win() {
        let mut rng = no_rng();
        let mut state = CONNECT4
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        for (seat, col) in [(0, 2), (1, 5), (0, 2), (1, 5), (0, 2)] {
            state = CONNECT4
                .apply_action(&state, seat, &json!({"type": "drop", "col": col}), &mut rng)
                .unwrap();
        }
        let action = CONNECT4.cpu_action(&state, 1, &mut rng).unwrap();
        assert_eq!(action["col"], json!(2));
    }

    #[test]
    fn cpu_prefers_center() {
        let mut rng = no_rng();
        let state = CONNECT4
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        let action = CONNECT4.cpu_action(&state, 0, &mut rng).unwrap();
        assert_eq!(action["col"], json!(3));
    }
}
