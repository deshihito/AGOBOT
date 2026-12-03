//! マインスイーパーの盤面ロジック（Discord 非依存）。元: core/game/minesweeper/minesweeper.py
//!
//! 地雷は最初のマスを開いた時点で、そのマスと周囲を避けて配置する
//! （初回クリックで即爆発しない古典的な仕様）。
//!
//! サイズは難易度ごとに可変。従来の3難易度（easy/normal/hard = 5列×4行）は
//! ベストタイム記録のキー互換のためサイズ・地雷数を変えず、大盤面は
//! wide/expert として追加されている。COLS/ROWS は従来サイズの定数として
//! 互換のために残す。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashSet;

pub const COLS: usize = 5;
pub const ROWS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Difficulty {
    /// 表示名
    pub name: &'static str,
    pub mine_total: usize,
    pub rows: usize,
    pub cols: usize,
}

/// key: (表示名, 地雷数, 行数, 列数)
pub fn difficulty(key: &str) -> Option<Difficulty> {
    match key {
        "easy" => Some(Difficulty {
            name: "かんたん",
            mine_total: 4,
            rows: ROWS,
            cols: COLS,
        }),
        "normal" => Some(Difficulty {
            name: "ふつう",
            mine_total: 6,
            rows: ROWS,
            cols: COLS,
        }),
        "hard" => Some(Difficulty {
            name: "むずかしい",
            mine_total: 8,
            rows: ROWS,
            cols: COLS,
        }),
        "wide" => Some(Difficulty {
            name: "ひろびろ",
            mine_total: 10,
            rows: 9,
            cols: 9,
        }),
        "expert" => Some(Difficulty {
            name: "エキスパート",
            mine_total: 35,
            rows: 12,
            cols: 16,
        }),
        _ => None,
    }
}

pub type CellPos = (usize, usize);

pub struct MinesweeperBoard<R: Rng> {
    rng: R,
    pub difficulty: String,
    pub mine_total: usize,
    pub rows: usize,
    pub cols: usize,
    pub mines: HashSet<CellPos>,
    pub opened: HashSet<CellPos>,
    pub flags: HashSet<CellPos>,
    pub started: bool,
    /// 爆発したマス。None の間は継続中
    pub exploded: Option<CellPos>,
    pub cleared: bool,
}

impl<R: Rng> MinesweeperBoard<R> {
    /// 未知の難易度キーは Err（Python版は ValueError）。
    pub fn new(difficulty_key: &str, rng: R) -> Result<Self, String> {
        let d = difficulty(difficulty_key)
            .ok_or_else(|| format!("unknown difficulty: {difficulty_key}"))?;
        Ok(Self {
            rng,
            difficulty: difficulty_key.to_string(),
            mine_total: d.mine_total,
            rows: d.rows,
            cols: d.cols,
            mines: HashSet::new(),
            opened: HashSet::new(),
            flags: HashSet::new(),
            started: false,
            exploded: None,
            cleared: false,
        })
    }

    /// 周囲8マス（盤内のみ）。Python版の生成順（dr, dc の辞書順）で返す。
    pub fn neighbors(&self, cell: CellPos) -> Vec<CellPos> {
        let (r, c) = (cell.0 as i32, cell.1 as i32);
        let mut out = Vec::new();
        for dr in -1..=1 {
            for dc in -1..=1 {
                if dr == 0 && dc == 0 {
                    continue;
                }
                let (nr, nc) = (r + dr, c + dc);
                if (0..self.rows as i32).contains(&nr) && (0..self.cols as i32).contains(&nc) {
                    out.push((nr as usize, nc as usize));
                }
            }
        }
        out
    }

    pub fn count_around(&self, cell: CellPos) -> usize {
        self.neighbors(cell)
            .iter()
            .filter(|n| self.mines.contains(n))
            .count()
    }

    fn place_mines(&mut self, safe_cell: CellPos) {
        let mut safe: HashSet<CellPos> = self.neighbors(safe_cell).into_iter().collect();
        safe.insert(safe_cell);
        let mut candidates: Vec<CellPos> = (0..self.rows)
            .flat_map(|r| (0..self.cols).map(move |c| (r, c)))
            .filter(|cell| !safe.contains(cell))
            .collect();
        candidates.shuffle(&mut self.rng);
        self.mines = candidates.into_iter().take(self.mine_total).collect();
        self.started = true;
    }

    /// マスを開く。開いたマスの集合を返す。地雷なら exploded を立てる。
    pub fn open(&mut self, cell: CellPos) -> HashSet<CellPos> {
        if self.cleared || self.exploded.is_some() {
            return HashSet::new();
        }
        if self.flags.contains(&cell) || self.opened.contains(&cell) {
            return HashSet::new();
        }
        if !self.started {
            self.place_mines(cell);
        }
        if self.mines.contains(&cell) {
            self.exploded = Some(cell);
            return HashSet::new();
        }
        let mut newly = HashSet::new();
        let mut stack = vec![cell];
        while let Some(cur) = stack.pop() {
            if self.opened.contains(&cur) || self.flags.contains(&cur) || self.mines.contains(&cur)
            {
                continue;
            }
            self.opened.insert(cur);
            newly.insert(cur);
            if self.count_around(cur) == 0 {
                for n in self.neighbors(cur) {
                    if !self.opened.contains(&n) {
                        stack.push(n);
                    }
                }
            }
        }
        if self.opened.len() == self.rows * self.cols - self.mine_total {
            self.cleared = true;
        }
        newly
    }

    /// 旗を立てる/外す。現在の旗の状態を返す（立てたら true）。
    pub fn toggle_flag(&mut self, cell: CellPos) -> bool {
        if self.cleared || self.exploded.is_some() || self.opened.contains(&cell) {
            return self.flags.contains(&cell);
        }
        if self.flags.contains(&cell) {
            self.flags.remove(&cell);
            return false;
        }
        self.flags.insert(cell);
        true
    }

    pub fn mines_left(&self) -> i32 {
        self.mine_total as i32 - self.flags.len() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn board(difficulty_key: &str, seed: u64) -> MinesweeperBoard<StdRng> {
        MinesweeperBoard::new(difficulty_key, StdRng::seed_from_u64(seed)).unwrap()
    }

    #[test]
    fn difficulty_table() {
        assert_eq!(difficulty("easy").unwrap().mine_total, 4);
        assert_eq!(difficulty("normal").unwrap().mine_total, 6);
        assert_eq!(difficulty("hard").unwrap().mine_total, 8);
        let wide = difficulty("wide").unwrap();
        assert_eq!((wide.mine_total, wide.rows, wide.cols), (10, 9, 9));
        let expert = difficulty("expert").unwrap();
        assert_eq!((expert.mine_total, expert.rows, expert.cols), (35, 12, 16));
        // 従来3難易度は 5列×4行
        for key in ["easy", "normal", "hard"] {
            let d = difficulty(key).unwrap();
            assert_eq!((d.rows, d.cols), (ROWS, COLS));
        }
        assert!(difficulty("unknown").is_none());
        assert!(MinesweeperBoard::new("unknown", StdRng::seed_from_u64(1)).is_err());
    }

    #[test]
    fn neighbors_count_by_position() {
        let b = board("normal", 1);
        assert_eq!(b.neighbors((0, 0)).len(), 3);
        assert_eq!(b.neighbors((0, 2)).len(), 5);
        assert_eq!(b.neighbors((2, 2)).len(), 8);
        assert!(b.neighbors((0, 0)).contains(&(1, 1)));
    }

    #[test]
    fn first_open_is_safe_and_places_mines() {
        let mut b = board("normal", 42);
        let newly = b.open((1, 1));
        assert!(b.started);
        assert_eq!(b.exploded, None);
        assert_eq!(b.mines.len(), 6);
        // 最初のマスとその周囲には地雷が無い
        assert!(!b.mines.contains(&(1, 1)));
        for n in b.neighbors((1, 1)) {
            assert!(!b.mines.contains(&n));
        }
        assert!(newly.contains(&(1, 1)));
        assert!(b.opened.contains(&(1, 1)));
    }

    #[test]
    fn opening_mine_explodes() {
        let mut b = board("normal", 42);
        b.open((0, 0));
        let mine = *b.mines.iter().next().unwrap();
        let newly = b.open(mine);
        assert_eq!(b.exploded, Some(mine));
        assert!(newly.is_empty());
        // 爆発後は開けない
        assert!(b.open((3, 3)).is_empty());
    }

    #[test]
    fn flagged_cell_cannot_open_and_flag_toggles() {
        let mut b = board("normal", 42);
        assert!(b.toggle_flag((2, 2)));
        assert_eq!(b.mines_left(), 5);
        assert!(b.open((2, 2)).is_empty());
        assert!(!b.opened.contains(&(2, 2)));
        // 外すと mines_left が戻る
        assert!(!b.toggle_flag((2, 2)));
        assert_eq!(b.mines_left(), 6);
        // 開いたマスには旗を立てられない（状態をそのまま返す）
        b.open((2, 2));
        assert!(!b.toggle_flag((2, 2)));
    }

    #[test]
    fn count_around_matches_mines() {
        let mut b = board("easy", 7);
        b.open((0, 0));
        for r in 0..b.rows {
            for c in 0..b.cols {
                let expected = b
                    .neighbors((r, c))
                    .iter()
                    .filter(|n| b.mines.contains(n))
                    .count();
                assert_eq!(b.count_around((r, c)), expected);
            }
        }
    }

    #[test]
    fn flood_open_and_clear() {
        // 地雷を手動配置し、0マスから一括で開くことを確認する
        let mut b = board("easy", 7);
        b.started = true;
        b.mines = [(0, 4), (3, 0)].into_iter().collect();
        b.mine_total = 2;
        let newly = b.open((2, 4));
        assert!(newly.len() > 1);
        assert!(b.opened.contains(&(2, 4)));
        // 地雷とその隣接（数字）以外が全部開いたらクリア。
        // 残りの安全マスをすべて開く
        let rest: Vec<CellPos> = (0..b.rows)
            .flat_map(|r| (0..b.cols).map(move |c| (r, c)))
            .filter(|cell| !b.mines.contains(cell) && !b.opened.contains(cell))
            .collect();
        for cell in rest {
            b.open(cell);
        }
        assert!(b.cleared);
        // クリア後は開けない
        assert!(b.open((0, 4)).is_empty());
    }

    #[test]
    fn reopening_opened_cell_is_noop() {
        let mut b = board("normal", 42);
        let first = b.open((1, 1));
        assert!(!first.is_empty());
        assert!(b.open((1, 1)).is_empty());
    }
}
