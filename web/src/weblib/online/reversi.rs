//! リバーシ（オセロ）のルールモジュール。8x8、標準初期配置。
//!
//! 原本: deshihito/BOT web/lib/online/games/reversi.ts
//! 石: 0=空, 1=seat0, 2=seat1。index = row*8+col。
//! 状態: { players, board, turn, lastMove, lastPass, finished, winner }

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Reversi;
pub static REVERSI: Reversi = Reversi;

const DIRS: [(i64, i64); 8] = [
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, -1),
    (0, 1),
    (1, -1),
    (1, 0),
    (1, 1),
];
const CORNERS: [usize; 4] = [0, 7, 56, 63];

fn corner_neighbors(corner: usize) -> &'static [usize] {
    match corner {
        0 => &[1, 8, 9],
        7 => &[6, 14, 15],
        56 => &[48, 49, 57],
        _ => &[54, 55, 62],
    }
}

fn is_x_square(index: usize) -> bool {
    matches!(index, 9 | 14 | 49 | 54)
}

fn flips(board: &[i64], index: usize, stone: i64) -> Vec<usize> {
    if board[index] != 0 {
        return Vec::new();
    }
    let opp = if stone == 1 { 2 } else { 1 };
    let row = (index / 8) as i64;
    let col = (index % 8) as i64;
    let mut result = Vec::new();
    for (dr, dc) in DIRS {
        let mut line = Vec::new();
        let mut r = row + dr;
        let mut c = col + dc;
        while (0..8).contains(&r) && (0..8).contains(&c) && board[(r * 8 + c) as usize] == opp {
            line.push((r * 8 + c) as usize);
            r += dr;
            c += dc;
        }
        if !line.is_empty()
            && (0..8).contains(&r)
            && (0..8).contains(&c)
            && board[(r * 8 + c) as usize] == stone
        {
            result.extend(line);
        }
    }
    result
}

fn legal_moves(board: &[i64], seat: i64) -> Vec<usize> {
    let stone = seat + 1;
    (0..64)
        .filter(|&i| board[i] == 0 && !flips(board, i, stone).is_empty())
        .collect()
}

fn counts(board: &[i64]) -> (i64, i64) {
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

fn winner_by_counts(board: &[i64]) -> Value {
    let (n0, n1) = counts(board);
    if n0 == n1 {
        json!("draw")
    } else {
        json!(if n0 > n1 { 0 } else { 1 })
    }
}

fn board_of(state: &Value) -> Vec<i64> {
    state["board"]
        .as_array()
        .map(|cells| cells.iter().map(|c| c.as_i64().unwrap_or(0)).collect())
        .unwrap_or_else(|| vec![0; 64])
}

fn players_of(state: &Value) -> Value {
    state["players"].clone()
}

fn make_state(
    players: Value,
    board: Vec<i64>,
    turn: i64,
    last_move: Option<i64>,
    last_pass: bool,
    finished: bool,
    winner: Value,
) -> Value {
    json!({
        "players": players,
        "board": board,
        "turn": turn,
        "lastMove": last_move,
        "lastPass": last_pass,
        "finished": finished,
        "winner": winner,
    })
}

fn cpu_score(state: &Value, seat: i64, index: usize, flip_list: &[usize]) -> f64 {
    let stone = seat + 1;
    let board_orig = board_of(state);
    let mut board = board_orig.clone();
    board[index] = stone;
    for f in flip_list {
        board[*f] = stone;
    }
    let mut score = flip_list.len() as f64 * 2.0;
    if CORNERS.contains(&index) {
        score += 120.0;
    }
    // 隅が空いている間、その隣接マスは減点（Xマスはより大きく）。
    for corner in CORNERS {
        if board_orig[corner] == 0 && corner_neighbors(corner).contains(&index) {
            score -= if is_x_square(index) { 45.0 } else { 30.0 };
        }
    }
    let opp_moves = legal_moves(&board, 1 - seat).len() as f64;
    let my_moves = legal_moves(&board, seat).len() as f64;
    score -= opp_moves * 6.0;
    score += my_moves * 1.5;
    let row = index / 8;
    let col = index % 8;
    if row == 0 || row == 7 || col == 0 || col == 7 {
        score += 6.0;
    }
    score
}

impl OnlineGame for Reversi {
    fn id(&self) -> &'static str {
        "reversi"
    }
    fn title(&self) -> &'static str {
        "リバーシ"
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
            return Err("リバーシは2人専用です".to_string());
        }
        let mut board = vec![0i64; 64];
        board[27] = 2;
        board[28] = 1;
        board[35] = 1;
        board[36] = 2;
        Ok(make_state(
            serde_json::to_value(players).unwrap(),
            board,
            0,
            None,
            false,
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
        if !action.is_object() {
            return Err("不明なアクションです".to_string());
        }
        let stone = seat + 1;
        let opponent = 1 - seat;
        let board = board_of(state);
        let players = players_of(state);

        if action["type"].as_str() == Some("pass") {
            if !legal_moves(&board, seat).is_empty() {
                return Err("置けるマスがあるのでパスできません".to_string());
            }
            if legal_moves(&board, opponent).is_empty() {
                return Ok(make_state(
                    players,
                    board.clone(),
                    turn,
                    None,
                    false,
                    true,
                    winner_by_counts(&board),
                ));
            }
            return Ok(make_state(
                players,
                board,
                opponent,
                None,
                true,
                false,
                Value::Null,
            ));
        }

        if action["type"].as_str() == Some("place") {
            let index = action["index"].as_i64().unwrap_or(-1);
            if !(0..64).contains(&index) {
                return Err("マスが範囲外です".to_string());
            }
            let index = index as usize;
            if board[index] != 0 {
                return Err("そのマスには既に石があります".to_string());
            }
            let flip_list = flips(&board, index, stone);
            if flip_list.is_empty() {
                return Err("そこには置けません（挟める石がありません）".to_string());
            }
            let mut next_board = board.clone();
            next_board[index] = stone;
            for f in flip_list {
                next_board[f] = stone;
            }
            if !legal_moves(&next_board, opponent).is_empty() {
                return Ok(make_state(
                    players,
                    next_board,
                    opponent,
                    Some(index as i64),
                    false,
                    false,
                    Value::Null,
                ));
            }
            if !legal_moves(&next_board, seat).is_empty() {
                // 相手はパス。手番は自分に戻る。
                return Ok(make_state(
                    players,
                    next_board,
                    seat,
                    Some(index as i64),
                    true,
                    false,
                    Value::Null,
                ));
            }
            return Ok(make_state(
                players,
                next_board.clone(),
                seat,
                Some(index as i64),
                false,
                true,
                winner_by_counts(&next_board),
            ));
        }

        Err("不明なアクションです".to_string())
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let board = board_of(state);
        let finished = state["finished"].as_bool().unwrap_or(false);
        let turn = state["turn"].as_i64().unwrap_or(0);
        let your_moves: Vec<usize> = if !finished && seat == turn {
            legal_moves(&board, seat)
        } else {
            Vec::new()
        };
        let (n0, n1) = counts(&board);
        json!({
            "board": board,
            "turn": turn,
            "yourLegalMoves": your_moves,
            "counts": [n0, n1],
            "lastMove": state["lastMove"],
            "lastPass": state["lastPass"],
            "finished": finished,
            "winner": state["winner"],
            "players": players_of(state),
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "pass" => Some(json!({ "type": "pass" })),
            "place" => {
                let index = obj.get("index")?.as_i64()?;
                if !(0..64).contains(&index) {
                    return None;
                }
                Some(json!({ "type": "place", "index": index }))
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
        if state["finished"].as_bool().unwrap_or(false) {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        next["lastPass"] = json!(false);
        next["finished"] = json!(true);
        next["winner"] = json!(if seat == 0 { 1 } else { 0 });
        Some(Ok(next))
    }

    fn cpu_action(&self, state: &Value, seat: i64, rng: Rng) -> Option<Value> {
        if state["finished"].as_bool().unwrap_or(false) {
            return None;
        }
        let board = board_of(state);
        let moves = legal_moves(&board, seat);
        if moves.is_empty() {
            return Some(json!({ "type": "pass" }));
        }
        let mut best = moves[0];
        let mut best_score = f64::NEG_INFINITY;
        for index in moves {
            let flip_list = flips(&board, index, seat + 1);
            let score = cpu_score(state, seat, index, &flip_list);
            if score > best_score + 1e-9 || ((score - best_score).abs() <= 1e-9 && rng() < 0.5) {
                best = index;
                best_score = score;
            }
        }
        Some(json!({ "type": "place", "index": best }))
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
    fn initial_board_and_first_move() {
        let mut rng = no_rng();
        let state = REVERSI
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        let board = board_of(&state);
        assert_eq!(board[27], 2);
        assert_eq!(board[28], 1);
        assert_eq!(board[35], 1);
        assert_eq!(board[36], 2);
        assert_eq!(legal_moves(&board, 0), vec![19, 26, 37, 44]);
        let view = REVERSI.view_for(&state, 0);
        assert_eq!(view["yourLegalMoves"], json!([19, 26, 37, 44]));
        assert_eq!(view["counts"], json!([2, 2]));
        let next = REVERSI
            .apply_action(&state, 0, &json!({"type": "place", "index": 19}), &mut rng)
            .unwrap();
        assert_eq!(board_of(&next)[27], 1);
        assert_eq!(next["turn"], json!(1));
        assert_eq!(next["lastPass"], json!(false));
    }

    #[test]
    fn errors_match_original() {
        let mut rng = no_rng();
        let state = REVERSI
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(
            REVERSI
                .apply_action(&state, 1, &json!({"type": "place", "index": 19}), &mut rng)
                .unwrap_err(),
            "あなたの手番ではありません"
        );
        assert_eq!(
            REVERSI
                .apply_action(&state, 0, &json!({"type": "place", "index": 0}), &mut rng)
                .unwrap_err(),
            "そこには置けません（挟める石がありません）"
        );
        assert_eq!(
            REVERSI
                .apply_action(&state, 0, &json!({"type": "pass"}), &mut rng)
                .unwrap_err(),
            "置けるマスがあるのでパスできません"
        );
        assert_eq!(
            REVERSI
                .apply_action(&state, 0, &json!({"type": "place", "index": 27}), &mut rng)
                .unwrap_err(),
            "そのマスには既に石があります"
        );
    }

    #[test]
    fn player_left_gives_win_to_opponent() {
        let mut rng = no_rng();
        let state = REVERSI
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        let next = REVERSI.on_player_left(&state, 0).unwrap().unwrap();
        assert_eq!(next["finished"], json!(true));
        assert_eq!(next["winner"], json!(1));
    }
}
