//! 2048（ソロ・スコアアタック）の純粋ロジック。元: core/game/game2048/game2048.py
//!
//! 4×4 の盤を上下左右にスライドさせ、同じ数字同士を合体させる。
//! 移動のたびに空きマスへ 2（90%）か 4（10%）が 1 つ現れる。
//! 2048 タイルに到達しても続行でき、動けなくなったらゲームオーバー。

use rand::seq::SliceRandom;
use rand::Rng;

pub const SIZE: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

pub const DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
];

pub type Board = [[u32; SIZE]; SIZE];

/// 1 列（行）を左詰めで合体させる。(新しい列, 得点) を返す。
fn merge_line(line: &[u32; SIZE]) -> ([u32; SIZE], u32) {
    let tiles: Vec<u32> = line.iter().cloned().filter(|&v| v != 0).collect();
    let mut merged: Vec<u32> = Vec::new();
    let mut score = 0;
    let mut i = 0;
    while i < tiles.len() {
        if i + 1 < tiles.len() && tiles[i] == tiles[i + 1] {
            let value = tiles[i] * 2;
            merged.push(value);
            score += value;
            i += 2;
        } else {
            merged.push(tiles[i]);
            i += 1;
        }
    }
    while merged.len() < SIZE {
        merged.push(0);
    }
    let mut out = [0u32; SIZE];
    out.copy_from_slice(&merged);
    (out, score)
}

pub struct Game2048<R: Rng> {
    rng: R,
    pub board: Board,
    pub score: u32,
    pub moves: u32,
    /// 2048 に到達したことがある
    pub won: bool,
}

impl<R: Rng> Game2048<R> {
    /// 空盤面から開始（タイルを2つスポーン）。
    pub fn new(rng: R) -> Self {
        let mut game = Self {
            rng,
            board: [[0; SIZE]; SIZE],
            score: 0,
            moves: 0,
            won: false,
        };
        game.spawn();
        game.spawn();
        game
    }

    /// 既存の盤面から開始（スポーンしない）。Python版の board 引数に相当。
    pub fn with_board(board: Board, rng: R) -> Self {
        Self {
            rng,
            board,
            score: 0,
            moves: 0,
            won: false,
        }
    }

    fn spawn(&mut self) {
        let empty: Vec<(usize, usize)> = (0..SIZE)
            .flat_map(|r| (0..SIZE).map(move |c| (r, c)))
            .filter(|&(r, c)| self.board[r][c] == 0)
            .collect();
        if empty.is_empty() {
            return;
        }
        let &(r, c) = empty.choose(&mut self.rng).unwrap();
        self.board[r][c] = if self.rng.gen::<f64>() < 0.1 { 4 } else { 2 };
    }

    pub fn max_tile(&self) -> u32 {
        self.board.iter().flatten().max().cloned().unwrap_or(0)
    }

    /// 方向ごとに、合体対象の列を取り出すための座標列を返す。
    fn lines(&self, direction: Direction) -> Vec<Vec<(usize, usize)>> {
        match direction {
            Direction::Left => (0..SIZE)
                .map(|r| (0..SIZE).map(|c| (r, c)).collect())
                .collect(),
            Direction::Right => (0..SIZE)
                .map(|r| (0..SIZE).rev().map(|c| (r, c)).collect())
                .collect(),
            Direction::Up => (0..SIZE)
                .map(|c| (0..SIZE).map(|r| (r, c)).collect())
                .collect(),
            Direction::Down => (0..SIZE)
                .map(|c| (0..SIZE).rev().map(|r| (r, c)).collect())
                .collect(),
        }
    }

    /// スライドできたら true（盤が変わった場合のみスポーンと得点加算）。
    pub fn move_dir(&mut self, direction: Direction) -> bool {
        let mut changed = false;
        let mut total_score = 0;
        let mut new_board = self.board;
        for coords in self.lines(direction) {
            let mut line = [0u32; SIZE];
            for (i, &(r, c)) in coords.iter().enumerate() {
                line[i] = self.board[r][c];
            }
            let (merged, score) = merge_line(&line);
            total_score += score;
            for (i, &(r, c)) in coords.iter().enumerate() {
                new_board[r][c] = merged[i];
                if merged[i] != self.board[r][c] {
                    changed = true;
                }
            }
        }
        if !changed {
            return false;
        }
        self.board = new_board;
        self.score += total_score;
        self.moves += 1;
        if self.max_tile() >= 2048 {
            self.won = true;
        }
        self.spawn();
        true
    }

    pub fn game_over(&self) -> bool {
        for r in 0..SIZE {
            for c in 0..SIZE {
                if self.board[r][c] == 0 {
                    return false;
                }
                if c + 1 < SIZE && self.board[r][c] == self.board[r][c + 1] {
                    return false;
                }
                if r + 1 < SIZE && self.board[r][c] == self.board[r + 1][c] {
                    return false;
                }
            }
        }
        true
    }

    pub fn text(&self) -> String {
        let rows: Vec<String> = self
            .board
            .iter()
            .map(|row| {
                row.iter()
                    .map(|&v| {
                        if v != 0 {
                            format!("{:>5}", v)
                        } else {
                            "    ·".to_string()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        rows.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn merge_line_cases() {
        assert_eq!(merge_line(&[2, 2, 2, 2]), ([4, 4, 0, 0], 8));
        assert_eq!(merge_line(&[2, 2, 4, 4]), ([4, 8, 0, 0], 12));
        assert_eq!(merge_line(&[4, 4, 8, 0]), ([8, 8, 0, 0], 8));
        assert_eq!(merge_line(&[2, 0, 2, 4]), ([4, 4, 0, 0], 4));
        assert_eq!(merge_line(&[2, 4, 8, 16]), ([2, 4, 8, 16], 0));
        assert_eq!(merge_line(&[0, 0, 0, 0]), ([0, 0, 0, 0], 0));
        // 合体は1回だけ（[2,2,2] → [4,2]）
        assert_eq!(merge_line(&[2, 2, 2, 0]), ([4, 2, 0, 0], 4));
    }

    #[test]
    fn new_game_spawns_two_tiles() {
        let game = Game2048::new(StdRng::seed_from_u64(5));
        let tiles: Vec<u32> = game
            .board
            .iter()
            .flatten()
            .cloned()
            .filter(|&v| v != 0)
            .collect();
        assert_eq!(tiles.len(), 2);
        assert!(tiles.iter().all(|&v| v == 2 || v == 4));
        assert_eq!(game.score, 0);
        assert_eq!(game.moves, 0);
        assert!(!game.won);
    }

    #[test]
    fn move_left_merges_and_spawns() {
        let board = [[2, 2, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        let mut game = Game2048::with_board(board, StdRng::seed_from_u64(5));
        assert!(game.move_dir(Direction::Left));
        assert_eq!(game.board[0][0], 4);
        assert_eq!(game.score, 4);
        assert_eq!(game.moves, 1);
        // 合体後の1タイル＋スポーン1タイル
        let tiles = game.board.iter().flatten().filter(|&&v| v != 0).count();
        assert_eq!(tiles, 2);
    }

    #[test]
    fn move_without_change_does_nothing() {
        let board = [[2, 4, 8, 16], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        let mut game = Game2048::with_board(board, StdRng::seed_from_u64(5));
        assert!(!game.move_dir(Direction::Left));
        assert_eq!(game.board, board);
        assert_eq!(game.score, 0);
        assert_eq!(game.moves, 0);
    }

    #[test]
    fn move_all_directions() {
        // 右: [2,2,0,0] → [0,0,0,4]
        let board = [[2, 2, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        let mut game = Game2048::with_board(board, StdRng::seed_from_u64(5));
        assert!(game.move_dir(Direction::Right));
        assert_eq!(game.board[0][3], 4);
        // 上: 列 [2,2,0,0]^T → 先頭が4
        let board = [[2, 0, 0, 0], [2, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        let mut game = Game2048::with_board(board, StdRng::seed_from_u64(5));
        assert!(game.move_dir(Direction::Up));
        assert_eq!(game.board[0][0], 4);
        // 下: 列 [2,2,0,0]^T → 末尾が4
        let mut game = Game2048::with_board(board, StdRng::seed_from_u64(5));
        assert!(game.move_dir(Direction::Down));
        assert_eq!(game.board[3][0], 4);
    }

    #[test]
    fn won_flag_at_2048() {
        let board = [[1024, 1024, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        let mut game = Game2048::with_board(board, StdRng::seed_from_u64(5));
        assert!(!game.won);
        assert!(game.move_dir(Direction::Left));
        assert_eq!(game.max_tile(), 2048);
        assert!(game.won);
    }

    #[test]
    fn game_over_detection() {
        // 空きも同値隣接も無い盤面は終了
        let board = [[2, 4, 2, 4], [4, 2, 4, 2], [2, 4, 2, 4], [4, 2, 4, 2]];
        let game = Game2048::with_board(board, StdRng::seed_from_u64(5));
        assert!(game.game_over());
        // 同値隣接があれば継続
        let board = [[2, 4, 2, 4], [4, 2, 4, 2], [2, 4, 2, 4], [4, 2, 4, 4]];
        let game = Game2048::with_board(board, StdRng::seed_from_u64(5));
        assert!(!game.game_over());
        // 空きがあれば継続
        let board = [[2, 4, 2, 4], [4, 2, 4, 2], [2, 4, 2, 4], [4, 2, 4, 0]];
        let game = Game2048::with_board(board, StdRng::seed_from_u64(5));
        assert!(!game.game_over());
    }

    #[test]
    fn text_format() {
        let board = [[2, 0, 1024, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        let game = Game2048::with_board(board, StdRng::seed_from_u64(5));
        let text = game.text();
        let first = text.lines().next().unwrap();
        assert_eq!(first, "    2     ·  1024     ·");
    }
}
