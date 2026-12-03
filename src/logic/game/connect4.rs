//! 四目並べ（7列×6行）の純粋ロジックと簡易 CPU。元: core/game/connect4/connect4.py
//!
//! CPU は脅威検出（勝ち手 > 相手の勝ち手阻止）を先に行い、残りは深さ4の
//! ミニマックス（中央重視の評価）で選ぶ。決定的（同点は列番号の小さい順）。

pub const COLS: usize = 7;
pub const ROWS: usize = 6;
pub const CENTER_ORDER: [usize; COLS] = [3, 2, 4, 1, 5, 0, 6];
pub const DEFAULT_DEPTH: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cell {
    Empty,
    Red,
    Yellow,
}

impl Cell {
    pub fn opponent(self) -> Cell {
        if self == Cell::Red {
            Cell::Yellow
        } else {
            Cell::Red
        }
    }
}

pub type Board = [[Cell; COLS]; ROWS];

pub fn new_board() -> Board {
    [[Cell::Empty; COLS]; ROWS]
}

/// その列に落としたとき着地する行。満杯なら None。
pub fn drop_row(board: &Board, col: usize) -> Option<usize> {
    (0..ROWS).rev().find(|&r| board[r][col] == Cell::Empty)
}

pub fn legal_moves(board: &Board) -> Vec<usize> {
    (0..COLS)
        .filter(|&c| drop_row(board, c).is_some())
        .collect()
}

pub fn drop(board: &mut Board, col: usize, player: Cell) -> bool {
    match drop_row(board, col) {
        Some(r) => {
            board[r][col] = player;
            true
        }
        None => false,
    }
}

pub fn is_win_at(board: &Board, player: Cell, r: usize, c: usize) -> bool {
    for (dr, dc) in [(0i32, 1i32), (1, 0), (1, 1), (1, -1)] {
        let mut total = 1;
        for sign in [1i32, -1] {
            let (mut nr, mut nc) = (r as i32 + dr * sign, c as i32 + dc * sign);
            while (0..ROWS as i32).contains(&nr)
                && (0..COLS as i32).contains(&nc)
                && board[nr as usize][nc as usize] == player
            {
                total += 1;
                nr += dr * sign;
                nc += dc * sign;
            }
        }
        if total >= 4 {
            return true;
        }
    }
    false
}

pub fn winner(board: &Board) -> Option<Cell> {
    for r in 0..ROWS {
        for c in 0..COLS {
            let p = board[r][c];
            if p != Cell::Empty && is_win_at(board, p, r, c) {
                return Some(p);
            }
        }
    }
    None
}

pub fn is_full(board: &Board) -> bool {
    (0..COLS).all(|c| board[0][c] != Cell::Empty)
}

fn window_score(window: &[Cell; 4], player: Cell, foe: Cell) -> f64 {
    let count = |target: Cell| window.iter().filter(|&&v| v == target).count();
    let mine = count(player);
    let theirs = count(foe);
    let empty = count(Cell::Empty);
    if mine == 4 {
        100000.0
    } else if mine == 3 && empty == 1 {
        100.0
    } else if mine == 2 && empty == 2 {
        10.0
    } else if theirs == 3 && empty == 1 {
        -80.0
    } else if theirs == 2 && empty == 2 {
        -8.0
    } else {
        0.0
    }
}

fn evaluate(board: &Board, player: Cell) -> f64 {
    let foe = player.opponent();
    let mut score = 0.0;
    // 中央列の占有ボーナス（Python版は行 ROWS//2 を全列チェックする）
    for (c, &cell) in board[ROWS / 2].iter().enumerate() {
        if cell == player {
            score += if c == 3 { 3.0 } else { 1.0 };
        }
    }
    let mut windows: Vec<[Cell; 4]> = Vec::new();
    for row in board.iter() {
        for w in row.windows(4) {
            windows.push([w[0], w[1], w[2], w[3]]);
        }
    }
    for c in 0..COLS {
        for r in 0..ROWS - 3 {
            windows.push([
                board[r][c],
                board[r + 1][c],
                board[r + 2][c],
                board[r + 3][c],
            ]);
        }
    }
    for r in 0..ROWS - 3 {
        for c in 0..COLS - 3 {
            windows.push([
                board[r][c],
                board[r + 1][c + 1],
                board[r + 2][c + 2],
                board[r + 3][c + 3],
            ]);
            windows.push([
                board[r + 3][c],
                board[r + 2][c + 1],
                board[r + 1][c + 2],
                board[r][c + 3],
            ]);
        }
    }
    for w in &windows {
        score += window_score(w, player, foe);
    }
    score
}

fn minimax(
    board: &mut Board,
    turn: Cell,
    ai: Cell,
    depth: i32,
    mut alpha: f64,
    mut beta: f64,
) -> f64 {
    match winner(board) {
        Some(w) if w == ai => return 1_000_000.0 + depth as f64,
        Some(_) => return -1_000_000.0 - depth as f64,
        None => {}
    }
    if is_full(board) || depth == 0 {
        return evaluate(board, ai);
    }
    let moves: Vec<usize> = CENTER_ORDER
        .into_iter()
        .filter(|&c| drop_row(board, c).is_some())
        .collect();
    if turn == ai {
        let mut best = f64::NEG_INFINITY;
        for col in moves {
            let r = drop_row(board, col).unwrap();
            board[r][col] = turn;
            best = best.max(minimax(board, turn.opponent(), ai, depth - 1, alpha, beta));
            board[r][col] = Cell::Empty;
            alpha = alpha.max(best);
            if beta <= alpha {
                break;
            }
        }
        best
    } else {
        let mut best = f64::INFINITY;
        for col in moves {
            let r = drop_row(board, col).unwrap();
            board[r][col] = turn;
            best = best.min(minimax(board, turn.opponent(), ai, depth - 1, alpha, beta));
            board[r][col] = Cell::Empty;
            beta = beta.min(best);
            if beta <= alpha {
                break;
            }
        }
        best
    }
}

/// CPU の選点（深さ指定版）。Python版の depth 引数に相当。
pub fn choose_ai_move_with_depth(board: &Board, player: Cell, depth: i32) -> Option<usize> {
    let moves = legal_moves(board);
    if moves.is_empty() {
        return None;
    }
    let foe = player.opponent();
    let mut work = *board;
    for col in CENTER_ORDER {
        // ① 自分の勝ち手
        if moves.contains(&col) {
            let r = drop_row(&work, col).unwrap();
            work[r][col] = player;
            let win = is_win_at(&work, player, r, col);
            work[r][col] = Cell::Empty;
            if win {
                return Some(col);
            }
        }
    }
    for col in CENTER_ORDER {
        // ② 相手の勝ち手を阻止
        if moves.contains(&col) {
            let r = drop_row(&work, col).unwrap();
            work[r][col] = foe;
            let win = is_win_at(&work, foe, r, col);
            work[r][col] = Cell::Empty;
            if win {
                return Some(col);
            }
        }
    }
    let mut best_col: Option<usize> = None;
    let mut best_score = f64::NEG_INFINITY;
    for col in CENTER_ORDER.into_iter().filter(|c| moves.contains(c)) {
        let r = drop_row(&work, col).unwrap();
        work[r][col] = player;
        let score = minimax(
            &mut work,
            foe,
            player,
            depth - 1,
            f64::NEG_INFINITY,
            f64::INFINITY,
        );
        work[r][col] = Cell::Empty;
        if score > best_score {
            best_col = Some(col);
            best_score = score;
        }
    }
    best_col
}

/// CPU の選点（Python版デフォルト depth=4）。
pub fn choose_ai_move(board: &Board, player: Cell) -> Option<usize> {
    choose_ai_move_with_depth(board, player, DEFAULT_DEPTH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_stacks_from_bottom() {
        let mut b = new_board();
        assert_eq!(drop_row(&b, 3), Some(5));
        assert!(drop(&mut b, 3, Cell::Red));
        assert_eq!(b[5][3], Cell::Red);
        assert_eq!(drop_row(&b, 3), Some(4));
        assert!(drop(&mut b, 3, Cell::Yellow));
        assert_eq!(b[4][3], Cell::Yellow);
    }

    #[test]
    fn full_column_rejects_drop() {
        let mut b = new_board();
        for _ in 0..ROWS {
            assert!(drop(&mut b, 0, Cell::Red));
        }
        assert_eq!(drop_row(&b, 0), None);
        assert!(!drop(&mut b, 0, Cell::Red));
        assert_eq!(legal_moves(&b), vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn win_horizontal_vertical_diagonal() {
        // 横
        let mut b = new_board();
        for c in 0..4 {
            drop(&mut b, c, Cell::Red);
        }
        assert_eq!(winner(&b), Some(Cell::Red));
        // 縦
        let mut b = new_board();
        for _ in 0..4 {
            drop(&mut b, 2, Cell::Yellow);
        }
        assert_eq!(winner(&b), Some(Cell::Yellow));
        // 斜め: R が (5,0),(4,1),(3,2),(2,3)
        let mut b = new_board();
        drop(&mut b, 0, Cell::Red);
        drop(&mut b, 1, Cell::Yellow);
        drop(&mut b, 1, Cell::Red);
        drop(&mut b, 2, Cell::Yellow);
        drop(&mut b, 2, Cell::Yellow);
        drop(&mut b, 2, Cell::Red);
        drop(&mut b, 3, Cell::Yellow);
        drop(&mut b, 3, Cell::Yellow);
        drop(&mut b, 3, Cell::Yellow);
        drop(&mut b, 3, Cell::Red);
        assert_eq!(winner(&b), Some(Cell::Red));
        // 3つでは勝ちでない
        let mut b = new_board();
        for c in 0..3 {
            drop(&mut b, c, Cell::Red);
        }
        assert_eq!(winner(&b), None);
    }

    #[test]
    fn is_full_only_when_top_row_filled() {
        let mut b = new_board();
        assert!(!is_full(&b));
        for cell in b[0].iter_mut() {
            *cell = Cell::Red;
        }
        assert!(is_full(&b));
    }

    #[test]
    fn ai_takes_winning_move() {
        let mut b = new_board();
        for c in 0..3 {
            drop(&mut b, c, Cell::Red);
        }
        drop(&mut b, 6, Cell::Yellow);
        assert_eq!(choose_ai_move(&b, Cell::Red), Some(3));
    }

    #[test]
    fn ai_blocks_opponent_win() {
        let mut b = new_board();
        for c in 0..3 {
            drop(&mut b, c, Cell::Yellow);
        }
        drop(&mut b, 6, Cell::Red);
        assert_eq!(choose_ai_move(&b, Cell::Red), Some(3));
    }

    #[test]
    fn ai_first_move_is_center() {
        assert_eq!(choose_ai_move(&new_board(), Cell::Red), Some(3));
    }

    #[test]
    fn ai_no_moves_on_full_board() {
        let mut b = new_board();
        for (r, row) in b.iter_mut().enumerate() {
            for (c, cell) in row.iter_mut().enumerate() {
                *cell = if (r + c) % 2 == 0 {
                    Cell::Red
                } else {
                    Cell::Yellow
                };
            }
        }
        assert_eq!(choose_ai_move(&b, Cell::Red), None);
    }

    #[test]
    fn opponent_flips() {
        assert_eq!(Cell::Red.opponent(), Cell::Yellow);
        assert_eq!(Cell::Yellow.opponent(), Cell::Red);
    }
}
