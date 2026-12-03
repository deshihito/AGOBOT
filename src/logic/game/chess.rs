//! チェス（2人対戦）の盤面・指し手ロジックと簡易CPU。元: core/game/chess/cog.py の盤面・指し手ロジック部分
//!
//! Discord 配線・盤面画像（スプライト）・Elo/ランキング記録・復旧は対象外。
//! 盤面は原本どおり `board[row][col]`（row 0 = rank 8、大文字=白、小文字=黒、'.' = 空）。
//! キャスリング権はキング/ルークの初期位置から導出し、アンパッサン・自動クイーン
//! 昇格まで原本の関数群（pseudo_moves / legal_moves / apply_move / evaluate /
//! _minimax / choose_ai_move）をそのまま移植する。

use rand::Rng;
use std::collections::HashSet;

pub type Board = [[char; 8]; 8];
pub type Square = (usize, usize);
pub type Move = (Square, Square);

pub const BACK_RANK: &str = "RNBQKBNR";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    White,
    Black,
}

impl Side {
    pub fn opponent(self) -> Side {
        match self {
            Side::White => Side::Black,
            Side::Black => Side::White,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Side::White => "white",
            Side::Black => "black",
        }
    }
}

/// 初期盤面。原本 START_BOARD。
pub fn start_board() -> Board {
    let mut board = [['.'; 8]; 8];
    board[0] = BACK_RANK
        .to_lowercase()
        .chars()
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    board[1] = ['p'; 8];
    board[6] = ['P'; 8];
    board[7] = BACK_RANK.chars().collect::<Vec<_>>().try_into().unwrap();
    board
}

pub fn inside(r: i64, c: i64) -> bool {
    (0..8).contains(&r) && (0..8).contains(&c)
}

/// 駒の色。原本 `color_of()`（'.' は "black" を返す原本仕様のまま）。
pub fn color_of(piece: char) -> Side {
    if piece != '.' && piece.is_uppercase() {
        Side::White
    } else {
        Side::Black
    }
}

pub fn clone_board(board: &Board) -> Board {
    *board
}

const KNIGHT_DELTAS: [(i64, i64); 8] = [
    (2, 1),
    (2, -1),
    (-2, 1),
    (-2, -1),
    (1, 2),
    (1, -2),
    (-1, 2),
    (-1, -2),
];

fn sliding_dirs(kind: char) -> &'static [(i64, i64)] {
    match kind {
        'B' => &[(1, 1), (1, -1), (-1, 1), (-1, -1)],
        'R' => &[(1, 0), (-1, 0), (0, 1), (0, -1)],
        _ => &[
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
        ],
    }
}

/// 疑似合法手（自王手は考慮しない）。原本 `pseudo_moves()`。
pub fn pseudo_moves(board: &Board, row: usize, col: usize, ep: Option<Square>) -> Vec<Square> {
    let piece = board[row][col];
    if piece == '.' {
        return Vec::new();
    }
    let kind = piece.to_ascii_uppercase();
    let own = color_of(piece);
    let mut moves = Vec::new();
    let (r, c) = (row as i64, col as i64);
    if kind == 'P' {
        let step: i64 = if own == Side::White { -1 } else { 1 };
        let start: i64 = if own == Side::White { 6 } else { 1 };
        let nr = r + step;
        if inside(nr, c) && board[nr as usize][col] == '.' {
            moves.push((nr as usize, col));
            if r == start && board[(r + 2 * step) as usize][col] == '.' {
                moves.push(((r + 2 * step) as usize, col));
            }
        }
        for dc in [-1i64, 1] {
            let (nr, nc) = (r + step, c + dc);
            if !inside(nr, nc) {
                continue;
            }
            let target = board[nr as usize][nc as usize];
            if target != '.' && color_of(target) != own {
                moves.push((nr as usize, nc as usize));
            } else if ep == Some((nr as usize, nc as usize)) && target == '.' {
                // アンパッサン: 取られるポーンは移動元ポーンの隣にいる
                let captured = board[row][nc as usize];
                if captured != '.'
                    && captured.eq_ignore_ascii_case(&'P')
                    && color_of(captured) != own
                {
                    moves.push((nr as usize, nc as usize));
                }
            }
        }
        return moves;
    }
    if kind == 'N' {
        for (dr, dc) in KNIGHT_DELTAS {
            let (nr, nc) = (r + dr, c + dc);
            if inside(nr, nc) {
                let t = board[nr as usize][nc as usize];
                if t == '.' || color_of(t) != own {
                    moves.push((nr as usize, nc as usize));
                }
            }
        }
        return moves;
    }
    if kind == 'K' {
        for dr in -1i64..=1 {
            for dc in -1i64..=1 {
                if dr == 0 && dc == 0 {
                    continue;
                }
                let (nr, nc) = (r + dr, c + dc);
                if inside(nr, nc) {
                    let t = board[nr as usize][nc as usize];
                    if t == '.' || color_of(t) != own {
                        moves.push((nr as usize, nc as usize));
                    }
                }
            }
        }
        return moves;
    }
    for &(dr, dc) in sliding_dirs(kind) {
        let (mut nr, mut nc) = (r + dr, c + dc);
        while inside(nr, nc) {
            let t = board[nr as usize][nc as usize];
            if t == '.' {
                moves.push((nr as usize, nc as usize));
            } else {
                if color_of(t) != own {
                    moves.push((nr as usize, nc as usize));
                }
                break;
            }
            nr += dr;
            nc += dc;
        }
    }
    moves
}

pub fn king_pos(board: &Board, side: Side) -> Option<Square> {
    let target = if side == Side::White { 'K' } else { 'k' };
    for (r, row) in board.iter().enumerate() {
        for (c, &piece) in row.iter().enumerate() {
            if piece == target {
                return Some((r, c));
            }
        }
    }
    None
}

/// マスが by_side に攻撃されているか。原本 `attacked()`。
pub fn attacked(board: &Board, square: Square, by_side: Side) -> bool {
    let (kr, kc) = (square.0 as i64, square.1 as i64);
    for r in 0..8 {
        for c in 0..8 {
            let piece = board[r][c];
            if piece == '.' || color_of(piece) != by_side {
                continue;
            }
            if piece.eq_ignore_ascii_case(&'P') {
                let step: i64 = if by_side == Side::White { -1 } else { 1 };
                if (kr, kc) == (r as i64 + step, c as i64 - 1)
                    || (kr, kc) == (r as i64 + step, c as i64 + 1)
                {
                    return true;
                }
                continue;
            }
            if pseudo_moves(board, r, c, None).contains(&square) {
                return true;
            }
        }
    }
    false
}

/// 王手がかかっているか（キング不在も True）。原本 `in_check()`。
pub fn in_check(board: &Board, side: Side) -> bool {
    match king_pos(board, side) {
        None => true,
        Some(pos) => attacked(board, pos, side.opponent()),
    }
}

fn rook_home(sq: Square) -> Option<char> {
    match sq {
        (7, 7) => Some('K'),
        (7, 0) => Some('Q'),
        (0, 7) => Some('k'),
        (0, 0) => Some('q'),
        _ => None,
    }
}

/// キングとルークが初期位置にいることからキャスリング権を導出する。原本 `derive_castling()`。
pub fn derive_castling(board: &Board) -> HashSet<char> {
    let mut rights = HashSet::new();
    if board[7][4] == 'K' {
        if board[7][7] == 'R' {
            rights.insert('K');
        }
        if board[7][0] == 'R' {
            rights.insert('Q');
        }
    }
    if board[0][4] == 'k' {
        if board[0][7] == 'r' {
            rights.insert('k');
        }
        if board[0][0] == 'r' {
            rights.insert('q');
        }
    }
    rights
}

/// 着手前の盤面と指し手から、着手後のキャスリング権を返す。原本 `updated_castling()`。
pub fn updated_castling(
    castling: Option<&HashSet<char>>,
    board: &Board,
    mv: Move,
) -> HashSet<char> {
    let mut rights = castling.cloned().unwrap_or_else(|| derive_castling(board));
    let ((sr, sc), (dr, dc)) = mv;
    let piece = board[sr][sc];
    let captured = board[dr][dc];
    if piece == 'K' {
        rights.remove(&'K');
        rights.remove(&'Q');
    } else if piece == 'k' {
        rights.remove(&'k');
        rights.remove(&'q');
    }
    if piece.eq_ignore_ascii_case(&'R') {
        if let Some(right) = rook_home((sr, sc)) {
            rights.remove(&right);
        }
    }
    if captured.eq_ignore_ascii_case(&'R') {
        if let Some(right) = rook_home((dr, dc)) {
            rights.remove(&right);
        }
    }
    rights
}

/// ポーンの2マス前進ならアンパッサン対象マスを返す。原本 `next_ep_square()`。
pub fn next_ep_square(board: &Board, mv: Move) -> Option<Square> {
    let ((sr, sc), (dr, dc)) = mv;
    let piece = board[sr][sc];
    if piece.eq_ignore_ascii_case(&'P') && sc == dc && (dr as i64 - sr as i64).abs() == 2 {
        Some(((sr + dr) / 2, sc))
    } else {
        None
    }
}

fn castling_moves(board: &Board, side: Side, castling: &HashSet<char>) -> Vec<Move> {
    if castling.is_empty() {
        return Vec::new();
    }
    let row = if side == Side::White { 7 } else { 0 };
    let king = if side == Side::White { 'K' } else { 'k' };
    let rook = if side == Side::White { 'R' } else { 'r' };
    let enemy = side.opponent();
    if board[row][4] != king || in_check(board, side) {
        return Vec::new();
    }
    let ks = if side == Side::White { 'K' } else { 'k' };
    let qs = if side == Side::White { 'Q' } else { 'q' };
    let mut options: Vec<(usize, Vec<usize>, Vec<usize>, usize)> = Vec::new();
    if castling.contains(&ks) {
        options.push((7, vec![5, 6], vec![5, 6], 6));
    }
    if castling.contains(&qs) {
        options.push((0, vec![1, 2, 3], vec![3, 2], 2));
    }
    let mut moves = Vec::new();
    for (rook_col, empty_cols, transit_cols, dest_col) in options {
        if board[row][rook_col] != rook {
            continue;
        }
        if empty_cols.iter().any(|&c| board[row][c] != '.') {
            continue;
        }
        let mut squares = vec![4usize];
        squares.extend(transit_cols);
        if squares.iter().any(|&c| attacked(board, (row, c), enemy)) {
            continue;
        }
        moves.push(((row, 4), (row, dest_col)));
    }
    moves
}

/// 合法手の一覧（キャスリング込み）。原本 `legal_moves()`。
/// castling が None なら盤面から導出する。
pub fn legal_moves(
    board: &Board,
    side: Side,
    castling: Option<&HashSet<char>>,
    ep: Option<Square>,
) -> Vec<Move> {
    let derived;
    let castling = match castling {
        Some(c) => c,
        None => {
            derived = derive_castling(board);
            &derived
        }
    };
    let mut result = Vec::new();
    for r in 0..8 {
        for c in 0..8 {
            if board[r][c] == '.' || color_of(board[r][c]) != side {
                continue;
            }
            for dest in pseudo_moves(board, r, c, ep) {
                let trial = apply_move(board, ((r, c), dest), ep);
                if !in_check(&trial, side) {
                    result.push(((r, c), dest));
                }
            }
        }
    }
    result.extend(castling_moves(board, side, castling));
    result
}

pub const PIECE_VALUES: [(char, i64); 6] = [
    ('P', 100),
    ('N', 320),
    ('B', 330),
    ('R', 500),
    ('Q', 900),
    ('K', 20000),
];

fn piece_value(kind: char) -> i64 {
    PIECE_VALUES
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, v)| *v)
        .unwrap_or(0)
}

/// 盤面を複製して指し手を適用する。原本 `apply_move()`。
/// アンパッサン捕獲・キャスリングのルーク連動・自動クイーン昇格を含む。
pub fn apply_move(board: &Board, mv: Move, ep: Option<Square>) -> Board {
    let (source, dest) = mv;
    let mut result = *board;
    let piece = result[source.0][source.1];
    if piece.eq_ignore_ascii_case(&'P')
        && ep == Some(dest)
        && dest.1 != source.1
        && result[dest.0][dest.1] == '.'
    {
        result[source.0][dest.1] = '.';
    }
    result[dest.0][dest.1] = piece;
    result[source.0][source.1] = '.';
    if piece.eq_ignore_ascii_case(&'K') && (dest.1 as i64 - source.1 as i64).abs() == 2 {
        let row = source.0;
        if dest.1 == 6 {
            result[row][5] = result[row][7];
            result[row][7] = '.';
        } else if dest.1 == 2 {
            result[row][3] = result[row][0];
            result[row][0] = '.';
        }
    }
    if piece.eq_ignore_ascii_case(&'P') && (dest.0 == 0 || dest.0 == 7) {
        result[dest.0][dest.1] = if piece.is_uppercase() { 'Q' } else { 'q' };
    }
    result
}

/// CPU視点の簡易評価。原本 `evaluate()`。
/// 駒得・中央ボーナス・合法手数・王手を組み合わせる。相手側の合法手数は
/// アンパッサン対象を引き継がない原本仕様のまま。
pub fn evaluate(
    board: &Board,
    side: Side,
    castling: Option<&HashSet<char>>,
    ep: Option<Square>,
) -> i64 {
    let mut score: i64 = 0;
    for (r, row) in board.iter().enumerate() {
        for (c, &piece) in row.iter().enumerate() {
            if piece == '.' {
                continue;
            }
            let mut value = piece_value(piece.to_ascii_uppercase());
            if !piece.eq_ignore_ascii_case(&'K') && (2..=5).contains(&r) && (2..=5).contains(&c) {
                value += 12;
            }
            if color_of(piece) == side {
                score += value;
            } else {
                score -= value;
            }
        }
    }
    let opponent = side.opponent();
    let own_moves = legal_moves(board, side, castling, ep).len() as i64;
    let opp_moves = legal_moves(board, opponent, castling, None).len() as i64;
    score += 4 * (own_moves - opp_moves);
    if in_check(board, opponent) {
        score += 70;
    }
    if in_check(board, side) {
        score -= 70;
    }
    score
}

#[allow(clippy::too_many_arguments)]
fn minimax(
    board: &Board,
    side_to_move: Side,
    ai_side: Side,
    depth: u32,
    mut alpha: i64,
    mut beta: i64,
    castling: Option<&HashSet<char>>,
    ep: Option<Square>,
) -> (i64, Option<Move>) {
    let derived;
    let castling = match castling {
        Some(c) => c,
        None => {
            derived = derive_castling(board);
            &derived
        }
    };
    let moves = legal_moves(board, side_to_move, Some(castling), ep);
    if depth == 0 || moves.is_empty() {
        if moves.is_empty() && in_check(board, side_to_move) {
            return (
                if side_to_move == ai_side {
                    -100000
                } else {
                    100000
                },
                None,
            );
        }
        return (evaluate(board, ai_side, Some(castling), ep), None);
    }
    let maximizing = side_to_move == ai_side;
    let mut best_score = if maximizing { i64::MIN } else { i64::MAX };
    let mut best_move = None;
    let opponent = side_to_move.opponent();
    for mv in moves {
        let (score, _) = minimax(
            &apply_move(board, mv, ep),
            opponent,
            ai_side,
            depth - 1,
            alpha,
            beta,
            Some(&updated_castling(Some(castling), board, mv)),
            next_ep_square(board, mv),
        );
        if (maximizing && score > best_score) || (!maximizing && score < best_score) {
            best_score = score;
            best_move = Some(mv);
        }
        if maximizing {
            alpha = alpha.max(best_score);
        } else {
            beta = beta.min(best_score);
        }
        if beta <= alpha {
            break;
        }
    }
    (best_score, best_move)
}

/// 難易度1〜10でCPUの指し手を選ぶ。原本 `choose_ai_move()`。
pub fn choose_ai_move<R: Rng>(
    board: &Board,
    side: Side,
    difficulty: i64,
    castling: Option<&HashSet<char>>,
    ep: Option<Square>,
    rng: &mut R,
) -> Option<Move> {
    let difficulty = difficulty.clamp(1, 10);
    let derived;
    let castling = match castling {
        Some(c) => c,
        None => {
            derived = derive_castling(board);
            &derived
        }
    };
    let moves = legal_moves(board, side, Some(castling), ep);
    if moves.is_empty() {
        return None;
    }
    if difficulty <= 2 {
        return Some(moves[rng.gen_range(0..moves.len())]);
    }
    let depth = if difficulty <= 4 {
        1
    } else if difficulty <= 6 {
        2
    } else {
        3
    };
    let (_, best) = minimax(
        board,
        side,
        side,
        depth,
        i64::MIN / 2,
        i64::MAX / 2,
        Some(castling),
        ep,
    );
    match best {
        Some(mv) => Some(mv),
        None => Some(moves[rng.gen_range(0..moves.len())]),
    }
}

/// 対局状態（盤面・手番・キャスリング権・アンパッサン対象）。原本 ChessGame の
/// 盤面まわり（プレイヤー・フェーズ等の Discord 側状態は除く）。
pub struct ChessGame {
    pub board: Board,
    pub turn: Side,
    pub castling: HashSet<char>,
    pub ep_square: Option<Square>,
    pub difficulty: i64,
}

impl ChessGame {
    pub fn new(difficulty: i64) -> Self {
        Self {
            board: start_board(),
            turn: Side::White,
            castling: ['K', 'Q', 'k', 'q'].into_iter().collect(),
            ep_square: None,
            difficulty: difficulty.clamp(1, 10),
        }
    }

    /// 指し手を適用し、キャスリング権・アンパッサン対象・手番を一括更新する。原本 `push_move()`。
    pub fn push_move(&mut self, mv: Move) {
        let new_castling = updated_castling(Some(&self.castling), &self.board, mv);
        let new_ep = next_ep_square(&self.board, mv);
        self.board = apply_move(&self.board, mv, self.ep_square);
        self.castling = new_castling;
        self.ep_square = new_ep;
        self.turn = self.turn.opponent();
    }

    pub fn legal_moves(&self) -> Vec<Move> {
        legal_moves(&self.board, self.turn, Some(&self.castling), self.ep_square)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn board_from(rows: [&str; 8]) -> Board {
        let mut b = [['.'; 8]; 8];
        for (r, row) in rows.iter().enumerate() {
            for (c, ch) in row.chars().enumerate() {
                b[r][c] = ch;
            }
        }
        b
    }

    fn perft(
        board: &Board,
        side: Side,
        depth: u32,
        castling: Option<&HashSet<char>>,
        ep: Option<Square>,
    ) -> u64 {
        let moves = legal_moves(board, side, castling, ep);
        if depth == 1 {
            return moves.len() as u64;
        }
        let mut n = 0;
        for mv in moves {
            n += perft(
                &apply_move(board, mv, ep),
                side.opponent(),
                depth - 1,
                Some(&updated_castling(castling, board, mv)),
                next_ep_square(board, mv),
            );
        }
        n
    }

    // 期待値は Python 原本 (core/game/chess/cog.py) を実行して取得したオラクル
    // （初期局面の perft は標準チェスの既知値 20 / 400 / 8902 とも一致）。
    #[test]
    fn start_position_oracle() {
        let b = start_board();
        assert_eq!(legal_moves(&b, Side::White, None, None).len(), 20);
        assert_eq!(perft(&b, Side::White, 2, None, None), 400);
        assert_eq!(perft(&b, Side::White, 3, None, None), 8902);
        assert!(!in_check(&b, Side::White));
        assert!(!in_check(&b, Side::Black));
        assert_eq!(evaluate(&b, Side::White, None, None), 0);
    }

    #[test]
    fn fools_mate_is_checkmate() {
        let mut b = start_board();
        // f3, e5, g4, Qh4#
        for mv in [
            ((6, 5), (5, 5)),
            ((1, 4), (3, 4)),
            ((6, 6), (4, 6)),
            ((0, 3), (4, 7)),
        ] {
            b = apply_move(&b, mv, None);
        }
        assert!(in_check(&b, Side::White));
        assert!(legal_moves(&b, Side::White, None, None).is_empty());
    }

    #[test]
    fn castling_oracle() {
        let b = board_from([
            "r...k..r", "........", "........", "........", "........", "........", "........",
            "R...K..R",
        ]);
        let king_moves: Vec<Move> = legal_moves(&b, Side::White, None, None)
            .into_iter()
            .filter(|m| m.0 == (7, 4))
            .collect();
        let mut expected = vec![
            ((7, 4), (6, 3)),
            ((7, 4), (6, 4)),
            ((7, 4), (6, 5)),
            ((7, 4), (7, 2)),
            ((7, 4), (7, 3)),
            ((7, 4), (7, 5)),
            ((7, 4), (7, 6)),
        ];
        let mut got = king_moves.clone();
        got.sort();
        expected.sort();
        assert_eq!(got, expected);
        let after = apply_move(&b, ((7, 4), (7, 6)), None);
        assert_eq!(after[7].iter().collect::<String>(), "R....RK.");
        // キングが動いたら白の権利は両方消える
        let rights = updated_castling(None, &b, ((7, 4), (7, 6)));
        assert!(!rights.contains(&'K') && !rights.contains(&'Q'));
        assert!(rights.contains(&'k') && rights.contains(&'q'));
        // ルークを取ると対応する権利が消える
        let rights = updated_castling(None, &b, ((7, 0), (0, 0)));
        assert!(!rights.contains(&'Q'));
        assert!(!rights.contains(&'q'));
    }

    #[test]
    fn en_passant_oracle() {
        let b = board_from([
            "........", "........", "........", "...Pp...", "........", "........", "........",
            "........",
        ]);
        let moves = pseudo_moves(&b, 3, 3, Some((2, 4)));
        assert_eq!(moves, vec![(2, 3), (2, 4)]);
        let after = apply_move(&b, ((3, 3), (2, 4)), Some((2, 4)));
        assert_eq!(after[2].iter().collect::<String>(), "....P...");
        assert_eq!(after[3].iter().collect::<String>(), "........");
        // ep 対象でなければ斜め前には進めない
        let moves = pseudo_moves(&b, 3, 3, None);
        assert_eq!(moves, vec![(2, 3)]);
        // 2マス前進で ep マスが付く
        let start = start_board();
        assert_eq!(next_ep_square(&start, ((6, 4), (4, 4))), Some((5, 4)));
        assert_eq!(next_ep_square(&start, ((6, 4), (5, 4))), None);
    }

    #[test]
    fn promotion_auto_queen() {
        let b = board_from([
            "........", "P.......", "........", "........", "........", "........", "........",
            "........",
        ]);
        let after = apply_move(&b, ((1, 0), (0, 0)), None);
        assert_eq!(after[0][0], 'Q');
        let b = board_from([
            "........", "........", "........", "........", "........", "........", ".......p",
            "........",
        ]);
        let after = apply_move(&b, ((6, 7), (7, 7)), None);
        assert_eq!(after[7][7], 'q');
    }

    #[test]
    fn game_push_move_updates_state() {
        let mut g = ChessGame::new(5);
        assert_eq!(g.legal_moves().len(), 20);
        g.push_move(((6, 4), (4, 4))); // e4
        assert_eq!(g.turn, Side::Black);
        assert_eq!(g.ep_square, Some((5, 4)));
        assert_eq!(g.board[4][4], 'P');
        assert_eq!(g.legal_moves().len(), 20);
        g.push_move(((1, 4), (3, 4))); // e5
        assert_eq!(g.turn, Side::White);
        assert_eq!(g.ep_square, Some((2, 4)));
    }

    #[test]
    fn ai_move_is_legal() {
        let b = start_board();
        let mut rng = StdRng::seed_from_u64(7);
        for difficulty in [1, 3, 5, 8] {
            let mv = choose_ai_move(&b, Side::Black, difficulty, None, None, &mut rng).unwrap();
            assert!(
                legal_moves(&b, Side::Black, None, None).contains(&mv),
                "difficulty {difficulty}"
            );
        }
        // 詰みの局面では None
        let mut b = start_board();
        for mv in [
            ((6, 5), (5, 5)),
            ((1, 4), (3, 4)),
            ((6, 6), (4, 6)),
            ((0, 3), (4, 7)),
        ] {
            b = apply_move(&b, mv, None);
        }
        let mut rng = StdRng::seed_from_u64(7);
        assert_eq!(
            choose_ai_move(&b, Side::White, 5, None, None, &mut rng),
            None
        );
    }
}
