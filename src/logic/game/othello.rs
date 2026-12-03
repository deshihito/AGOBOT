//! オセロ（2人対戦、標準8x8ルール）の盤面ロジックと CPU。元: core/game/othello/cog.py の盤面ロジック部分
//!
//! Discord 配線・盤面画像化・ランキング/Elo 記録は対象外。
//! ここでは盤面操作（着手・反転・合法手）、テキスト盤面、CPU 選点のみを移植する。

use rand::seq::SliceRandom;
use rand::Rng;

pub const SIZE: usize = 8;
pub const MOVE_LABELS: &str = "123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cell {
    Empty,
    Black,
    White,
}

impl Cell {
    pub fn opponent(self) -> Cell {
        if self == Cell::Black {
            Cell::White
        } else {
            Cell::Black
        }
    }

    fn glyph(self) -> char {
        match self {
            Cell::Empty => '.',
            Cell::Black => '●',
            Cell::White => '○',
        }
    }
}

pub type Board = [[Cell; SIZE]; SIZE];

const DIRECTIONS: [(i32, i32); 8] = [
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, -1),
    (0, 1),
    (1, -1),
    (1, 0),
    (1, 1),
];

/// 合法手にラベル（1..9, A..Z）を付けたリスト。
/// 合法手がラベル上限を超える場合は None（Python版は ValueError）。
pub fn labelled_moves(moves: &[(usize, usize)]) -> Option<Vec<(char, (usize, usize))>> {
    let labels: Vec<char> = MOVE_LABELS.chars().collect();
    if moves.len() > labels.len() {
        return None;
    }
    Some(labels.into_iter().zip(moves.iter().cloned()).collect())
}

pub fn new_board() -> Board {
    let mut b = [[Cell::Empty; SIZE]; SIZE];
    b[3][3] = Cell::White;
    b[4][4] = Cell::White;
    b[3][4] = Cell::Black;
    b[4][3] = Cell::Black;
    b
}

/// (row, col) に player が置いたとき反転する石のリスト。置けない場合は空。
pub fn captures(board: &Board, player: Cell, row: usize, col: usize) -> Vec<(usize, usize)> {
    if board[row][col] != Cell::Empty {
        return Vec::new();
    }
    let other = player.opponent();
    let mut found = Vec::new();
    for (dr, dc) in DIRECTIONS {
        let mut path = Vec::new();
        let (mut r, mut c) = (row as i32 + dr, col as i32 + dc);
        while (0..SIZE as i32).contains(&r)
            && (0..SIZE as i32).contains(&c)
            && board[r as usize][c as usize] == other
        {
            path.push((r as usize, c as usize));
            r += dr;
            c += dc;
        }
        if !path.is_empty()
            && (0..SIZE as i32).contains(&r)
            && (0..SIZE as i32).contains(&c)
            && board[r as usize][c as usize] == player
        {
            found.extend(path);
        }
    }
    found
}

pub fn legal_moves(board: &Board, player: Cell) -> Vec<(usize, usize)> {
    let mut moves = Vec::new();
    for r in 0..SIZE {
        for c in 0..SIZE {
            if !captures(board, player, r, c).is_empty() {
                moves.push((r, c));
            }
        }
    }
    moves
}

pub fn play_move(board: &mut Board, player: Cell, row: usize, col: usize) -> bool {
    let flipped = captures(board, player, row, col);
    if flipped.is_empty() {
        return false;
    }
    board[row][col] = player;
    for (r, c) in flipped {
        board[r][c] = player;
    }
    true
}

/// (黒の石数, 白の石数)。
pub fn score(board: &Board) -> (usize, usize) {
    let mut black = 0;
    let mut white = 0;
    for row in board {
        for cell in row {
            match cell {
                Cell::Black => black += 1,
                Cell::White => white += 1,
                Cell::Empty => {}
            }
        }
    }
    (black, white)
}

fn copy_board(board: &Board) -> Board {
    *board
}

fn apply_move_copy(board: &Board, player: Cell, mv: (usize, usize)) -> Board {
    let mut result = copy_board(board);
    play_move(&mut result, player, mv.0, mv.1);
    result
}

fn ai_score(board: &Board, player: Cell) -> i32 {
    let opponent = player.opponent();
    let corners = [(0, 0), (0, 7), (7, 0), (7, 7)];
    let count = |target: Cell| {
        board
            .iter()
            .flatten()
            .filter(|&&cell| cell == target)
            .count() as i32
    };
    let corner_count = |target: Cell| {
        corners
            .iter()
            .filter(|&&(r, c)| board[r][c] == target)
            .count() as i32
    };
    let mut score = count(player) - count(opponent);
    score += 18 * corner_count(player);
    score -= 18 * corner_count(opponent);
    score +=
        3 * (legal_moves(board, player).len() as i32 - legal_moves(board, opponent).len() as i32);
    score
}

fn ai_minimax(
    board: &Board,
    turn: Cell,
    ai_color: Cell,
    depth: i32,
    mut alpha: i32,
    mut beta: i32,
) -> (i32, Option<(usize, usize)>) {
    let moves = legal_moves(board, turn);
    let opponent = turn.opponent();
    if depth == 0 || moves.is_empty() {
        return (ai_score(board, ai_color), None);
    }
    let maximizing = turn == ai_color;
    let mut best = if maximizing { i32::MIN } else { i32::MAX };
    let mut best_move = None;
    for mv in moves {
        let (score, _) = ai_minimax(
            &apply_move_copy(board, turn, mv),
            opponent,
            ai_color,
            depth - 1,
            alpha,
            beta,
        );
        if (maximizing && score > best) || (!maximizing && score < best) {
            best = score;
            best_move = Some(mv);
        }
        if maximizing {
            alpha = alpha.max(best);
        } else {
            beta = beta.min(best);
        }
        if beta <= alpha {
            break;
        }
    }
    (best, best_move)
}

/// CPU の選点。difficulty は 1..=10 にクランプ（Python版仕様）。
/// 難易度2以下はランダム、3以上は深さ1〜3のミニマックス。
pub fn choose_ai_move<R: Rng>(
    board: &Board,
    player: Cell,
    difficulty: i32,
    rng: &mut R,
) -> Option<(usize, usize)> {
    let difficulty = difficulty.clamp(1, 10);
    let moves = legal_moves(board, player);
    if moves.is_empty() {
        return None;
    }
    if difficulty <= 2 {
        return moves.choose(rng).cloned();
    }
    let depth = if difficulty <= 4 {
        1
    } else if difficulty <= 7 {
        2
    } else {
        3
    };
    let (_, mv) = ai_minimax(board, player, player, depth, i32::MIN, i32::MAX);
    match mv {
        Some(m) => Some(m),
        None => moves.choose(rng).cloned(),
    }
}

/// テキスト盤面（コードブロック形式）。Python版 render の移植。
pub fn render(board: &Board) -> String {
    let header = "  A B C D E F G H";
    let mut rows = Vec::new();
    for (r, row) in board.iter().enumerate() {
        let cells: Vec<String> = row.iter().map(|c| c.glyph().to_string()).collect();
        rows.push(format!("{} {}", r + 1, cells.join(" ")));
    }
    format!("```\n{}\n{}\n```", header, rows.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn initial_board_setup() {
        let b = new_board();
        assert_eq!(b[3][3], Cell::White);
        assert_eq!(b[4][4], Cell::White);
        assert_eq!(b[3][4], Cell::Black);
        assert_eq!(b[4][3], Cell::Black);
        assert_eq!(score(&b), (2, 2));
    }

    #[test]
    fn initial_legal_moves() {
        let b = new_board();
        // 黒の初期合法手: (2,4),(3,5),(4,2),(5,3) ※行列は (row, col)
        assert_eq!(
            legal_moves(&b, Cell::Black),
            vec![(2, 3), (3, 2), (4, 5), (5, 4)]
        );
        assert_eq!(
            legal_moves(&b, Cell::White),
            vec![(2, 4), (3, 5), (4, 2), (5, 3)]
        );
    }

    #[test]
    fn captures_and_play_move_flip() {
        let mut b = new_board();
        // 黒が (3,2) に置くと (3,3) の白が反転する
        assert_eq!(captures(&b, Cell::Black, 3, 2), vec![(3, 3)]);
        assert!(play_move(&mut b, Cell::Black, 3, 2));
        assert_eq!(b[3][2], Cell::Black);
        assert_eq!(b[3][3], Cell::Black);
        assert_eq!(score(&b), (4, 1));
    }

    #[test]
    fn illegal_move_rejected() {
        let mut b = new_board();
        assert!(captures(&b, Cell::Black, 0, 0).is_empty());
        assert!(!play_move(&mut b, Cell::Black, 0, 0));
        // 埋まっているマスにも置けない
        assert!(!play_move(&mut b, Cell::Black, 3, 3));
        assert_eq!(score(&b), (2, 2));
    }

    #[test]
    fn captures_multiple_directions() {
        let mut b = [[Cell::Empty; SIZE]; SIZE];
        // (0,0) に黒を置くと右と下の白が反転する配置
        b[0][1] = Cell::White;
        b[0][2] = Cell::Black;
        b[1][0] = Cell::White;
        b[2][0] = Cell::Black;
        let mut caps = captures(&b, Cell::Black, 0, 0);
        caps.sort();
        assert_eq!(caps, vec![(0, 1), (1, 0)]);
    }

    #[test]
    fn labelled_moves_assigns_labels() {
        let moves = vec![(0, 0), (0, 1), (7, 7)];
        let labelled = labelled_moves(&moves).unwrap();
        assert_eq!(labelled[0], ('1', (0, 0)));
        assert_eq!(labelled[1], ('2', (0, 1)));
        assert_eq!(labelled[2], ('3', (7, 7)));
        // 上限（35手）を超えると None
        let many: Vec<(usize, usize)> = (0..36).map(|i| (i / 8, i % 8)).collect();
        assert!(labelled_moves(&many).is_none());
    }

    #[test]
    fn ai_move_is_legal() {
        let b = new_board();
        let mut rng = StdRng::seed_from_u64(3);
        for difficulty in [1, 2, 5, 10] {
            let mv = choose_ai_move(&b, Cell::White, difficulty, &mut rng).unwrap();
            assert!(legal_moves(&b, Cell::White).contains(&mv));
        }
    }

    #[test]
    fn ai_no_move_when_no_legal_moves() {
        let b = [[Cell::Black; SIZE]; SIZE];
        let mut rng = StdRng::seed_from_u64(3);
        assert_eq!(choose_ai_move(&b, Cell::White, 5, &mut rng), None);
    }

    #[test]
    fn ai_takes_corner() {
        // 白が (0,0) の角を取れる配置: (0,1)=黒, (0,2)=白
        let mut b = [[Cell::Empty; SIZE]; SIZE];
        b[0][1] = Cell::Black;
        b[0][2] = Cell::White;
        b[5][5] = Cell::Black;
        b[5][6] = Cell::White;
        let mut rng = StdRng::seed_from_u64(3);
        assert_eq!(choose_ai_move(&b, Cell::White, 10, &mut rng), Some((0, 0)));
    }

    #[test]
    fn render_format() {
        let text = render(&new_board());
        assert!(text.starts_with("```\n  A B C D E F G H\n"));
        assert!(text.ends_with("\n```"));
        assert!(text.contains("4 . . . ○ ● . . ."));
        assert!(text.contains("5 . . . ● ○ . . ."));
    }
}
