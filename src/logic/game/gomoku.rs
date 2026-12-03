//! 五目並べ（15×15）の純粋ロジックと脅威検出ベースの簡易 CPU。元: core/game/gomoku/gomoku.py
//!
//! CPU の選点は決定的: ① 自分の五連完成 > ② 相手の五連阻止 >
//! ③ パターン評価（連の長さと両端の空き）で攻撃＋防御を最大化するマス。
//! 同点は中央に近い順→座標順で選ぶ。

pub const SIZE: usize = 15;

const DIRECTIONS: [(i32, i32); 4] = [(0, 1), (1, 0), (1, 1), (1, -1)];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stone {
    Empty,
    Black,
    White,
}

impl Stone {
    pub fn opponent(self) -> Stone {
        if self == Stone::Black {
            Stone::White
        } else {
            Stone::Black
        }
    }
}

pub type Board = [[Stone; SIZE]; SIZE];

pub fn new_board() -> Board {
    [[Stone::Empty; SIZE]; SIZE]
}

fn in_board(r: i32, c: i32) -> bool {
    (0..SIZE as i32).contains(&r) && (0..SIZE as i32).contains(&c)
}

fn at(board: &Board, r: i32, c: i32) -> Stone {
    board[r as usize][c as usize]
}

/// (r,c) を起点に (dr,dc) 方向へ player の石が続く数（起点を含まない）。
/// 戻り値は (続いた数, 終端の座標)。
pub fn line_run(
    board: &Board,
    player: Stone,
    r: i32,
    c: i32,
    dr: i32,
    dc: i32,
) -> (usize, (i32, i32)) {
    let mut count = 0;
    let (mut r, mut c) = (r + dr, c + dc);
    while in_board(r, c) && at(board, r, c) == player {
        count += 1;
        r += dr;
        c += dc;
    }
    (count, (r, c))
}

/// (r,c) に player の石があるとして五連になるか。
pub fn is_win_at(board: &Board, player: Stone, r: i32, c: i32) -> bool {
    for (dr, dc) in DIRECTIONS {
        let mut total = 1;
        for sign in [1, -1] {
            let (count, _) = line_run(board, player, r, c, dr * sign, dc * sign);
            total += count;
        }
        if total >= 5 {
            return true;
        }
    }
    false
}

pub fn winner(board: &Board) -> Option<Stone> {
    for r in 0..SIZE as i32 {
        for c in 0..SIZE as i32 {
            let p = at(board, r, c);
            if p != Stone::Empty && is_win_at(board, p, r, c) {
                return Some(p);
            }
        }
    }
    None
}

pub fn legal_moves(board: &Board) -> Vec<(usize, usize)> {
    let mut moves = Vec::new();
    for (r, row) in board.iter().enumerate() {
        for (c, &cell) in row.iter().enumerate() {
            if cell == Stone::Empty {
                moves.push((r, c));
            }
        }
    }
    moves
}

pub fn is_full(board: &Board) -> bool {
    board.iter().flatten().all(|&cell| cell != Stone::Empty)
}

/// (r,c) に置いたときの、そのマスを通る4方向の連評価の合計。
fn pattern_score(board: &Board, player: Stone, r: usize, c: usize) -> f64 {
    let mut total = 0.0;
    for (dr, dc) in DIRECTIONS {
        let mut run = 1;
        let mut open_ends = 0;
        for sign in [1, -1] {
            let (count, (er, ec)) =
                line_run(board, player, r as i32, c as i32, dr * sign, dc * sign);
            run += count;
            if in_board(er, ec) && at(board, er, ec) == Stone::Empty {
                open_ends += 1;
            }
        }
        total += match run {
            5.. => 1_000_000.0,
            4 => {
                if open_ends == 2 {
                    100_000.0
                } else if open_ends == 1 {
                    10_000.0
                } else {
                    0.0
                }
            }
            3 => {
                if open_ends == 2 {
                    1_000.0
                } else if open_ends == 1 {
                    100.0
                } else {
                    0.0
                }
            }
            2 => {
                if open_ends == 2 {
                    50.0
                } else if open_ends == 1 {
                    10.0
                } else {
                    0.0
                }
            }
            _ => 1.0,
        };
    }
    total
}

/// 石の周囲2マス以内の空きマス（序盤は中央）。座標順にソート済み。
pub fn candidates(board: &Board) -> Vec<(usize, usize)> {
    let mut stones = Vec::new();
    for (r, row) in board.iter().enumerate() {
        for (c, &cell) in row.iter().enumerate() {
            if cell != Stone::Empty {
                stones.push((r as i32, c as i32));
            }
        }
    }
    if stones.is_empty() {
        return vec![(SIZE / 2, SIZE / 2)];
    }
    let mut found = std::collections::BTreeSet::new();
    for (r, c) in stones {
        for dr in -2..=2 {
            for dc in -2..=2 {
                let (nr, nc) = (r + dr, c + dc);
                if in_board(nr, nc) && at(board, nr, nc) == Stone::Empty {
                    found.insert((nr as usize, nc as usize));
                }
            }
        }
    }
    found.into_iter().collect()
}

/// 脅威検出ベースの決定的選点。合法手が無ければ None。
pub fn choose_ai_move(board: &Board, player: Stone) -> Option<(usize, usize)> {
    let moves = candidates(board);
    if moves.is_empty() {
        return None;
    }
    let foe = player.opponent();
    for &(r, c) in &moves {
        // ① 自分の五連
        if is_win_at(board, player, r as i32, c as i32) {
            return Some((r, c));
        }
    }
    for &(r, c) in &moves {
        // ② 相手の五連阻止
        if is_win_at(board, foe, r as i32, c as i32) {
            return Some((r, c));
        }
    }
    let center = (SIZE / 2) as i32;
    let score = |&(r, c): &(usize, usize)| -> (f64, i32, i32, i32) {
        let attack = pattern_score(board, player, r, c);
        let defense = pattern_score(board, foe, r, c);
        let dist = (r as i32 - center).abs() + (c as i32 - center).abs();
        (attack + defense * 0.9, -dist, -(r as i32), -(c as i32))
    };
    let mut best: Option<(usize, usize)> = None;
    let mut best_key: Option<(f64, i32, i32, i32)> = None;
    for &mv in &moves {
        let key = score(&mv);
        let better = match best_key {
            None => true,
            Some(bk) => {
                key.0.partial_cmp(&bk.0).unwrap() == std::cmp::Ordering::Greater
                    || (key.0 == bk.0 && (key.1, key.2, key.3) > (bk.1, bk.2, bk.3))
            }
        };
        if better {
            best = Some(mv);
            best_key = Some(key);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(board: &mut Board, player: Stone, cells: &[(usize, usize)]) {
        for &(r, c) in cells {
            board[r][c] = player;
        }
    }

    #[test]
    fn new_board_is_empty() {
        let b = new_board();
        assert_eq!(legal_moves(&b).len(), SIZE * SIZE);
        assert!(!is_full(&b));
        assert_eq!(winner(&b), None);
    }

    #[test]
    fn opponent_flips() {
        assert_eq!(Stone::Black.opponent(), Stone::White);
        assert_eq!(Stone::White.opponent(), Stone::Black);
    }

    #[test]
    fn line_run_counts_and_reports_end() {
        let mut b = new_board();
        place(&mut b, Stone::Black, &[(7, 8), (7, 9), (7, 10)]);
        let (count, end) = line_run(&b, Stone::Black, 7, 7, 0, 1);
        assert_eq!(count, 3);
        assert_eq!(end, (7, 11));
        let (count, _) = line_run(&b, Stone::Black, 7, 7, 0, -1);
        assert_eq!(count, 0);
    }

    #[test]
    fn win_detection_all_directions() {
        // 横
        let mut b = new_board();
        place(
            &mut b,
            Stone::Black,
            &[(0, 0), (0, 1), (0, 2), (0, 3), (0, 4)],
        );
        assert_eq!(winner(&b), Some(Stone::Black));
        // 縦
        let mut b = new_board();
        place(
            &mut b,
            Stone::White,
            &[(2, 3), (3, 3), (4, 3), (5, 3), (6, 3)],
        );
        assert_eq!(winner(&b), Some(Stone::White));
        // 斜め（右下）
        let mut b = new_board();
        place(
            &mut b,
            Stone::Black,
            &[(1, 1), (2, 2), (3, 3), (4, 4), (5, 5)],
        );
        assert_eq!(winner(&b), Some(Stone::Black));
        // 斜め（右上）
        let mut b = new_board();
        place(
            &mut b,
            Stone::White,
            &[(5, 1), (4, 2), (3, 3), (2, 4), (1, 5)],
        );
        assert_eq!(winner(&b), Some(Stone::White));
        // 4連は勝ちでない
        let mut b = new_board();
        place(&mut b, Stone::Black, &[(0, 0), (0, 1), (0, 2), (0, 3)]);
        assert_eq!(winner(&b), None);
        // 6連も勝ち（>=5）
        let mut b = new_board();
        place(
            &mut b,
            Stone::Black,
            &[(0, 0), (0, 1), (0, 2), (0, 3), (0, 4), (0, 5)],
        );
        assert_eq!(winner(&b), Some(Stone::Black));
    }

    #[test]
    fn is_win_at_hypothetical() {
        let mut b = new_board();
        place(&mut b, Stone::Black, &[(7, 7), (7, 8), (7, 10), (7, 11)]);
        assert!(is_win_at(&b, Stone::Black, 7, 9));
        assert!(!is_win_at(&b, Stone::White, 7, 9));
    }

    #[test]
    fn candidates_empty_board_is_center() {
        assert_eq!(candidates(&new_board()), vec![(7, 7)]);
    }

    #[test]
    fn candidates_around_stone() {
        let mut b = new_board();
        b[7][7] = Stone::Black;
        let cands = candidates(&b);
        // 周囲2マスの 5x5 から中心を除いた24マス
        assert_eq!(cands.len(), 24);
        assert!(!cands.contains(&(7, 7)));
        assert!(cands.contains(&(5, 5)));
        assert!(cands.contains(&(9, 9)));
        // ソート済み
        let mut sorted = cands.clone();
        sorted.sort();
        assert_eq!(cands, sorted);
    }

    #[test]
    fn ai_takes_winning_move() {
        let mut b = new_board();
        place(&mut b, Stone::Black, &[(7, 7), (7, 8), (7, 9), (7, 10)]);
        place(&mut b, Stone::White, &[(0, 0), (0, 1)]);
        assert_eq!(choose_ai_move(&b, Stone::Black), Some((7, 6)));
    }

    #[test]
    fn ai_blocks_opponent_win() {
        let mut b = new_board();
        place(&mut b, Stone::White, &[(7, 7), (7, 8), (7, 9), (7, 10)]);
        place(&mut b, Stone::Black, &[(0, 0), (0, 1)]);
        assert_eq!(choose_ai_move(&b, Stone::Black), Some((7, 6)));
    }

    #[test]
    fn ai_first_move_is_center() {
        assert_eq!(choose_ai_move(&new_board(), Stone::Black), Some((7, 7)));
    }

    #[test]
    fn full_board_has_no_ai_move() {
        let mut b = new_board();
        for row in b.iter_mut() {
            for cell in row.iter_mut() {
                *cell = Stone::Black;
            }
        }
        assert!(is_full(&b));
        assert_eq!(choose_ai_move(&b, Stone::Black), None);
    }
}
