//! ビンゴのカードと進行ロジック（Discord 非依存）。元: core/game/bingo/bingo.py
//!
//! カードは 5×5（中央はフリースポット）。列ごとに数字の範囲が決まる
//! 古典的な 75 球ビンゴ。抽選は全 75 球をシャッフルした順に行い、
//! 全て引けば必ずどこかのラインが揃う。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashSet;

pub const COLUMN_RANGES: [(u8, u8); 5] = [(1, 15), (16, 30), (31, 45), (46, 60), (61, 75)];
pub const SIZE: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BingoCard {
    /// 5行×5列。中央 (2,2) は None（フリースポット）。
    pub grid: [[Option<u8>; SIZE]; SIZE],
    pub marked: [[bool; SIZE]; SIZE],
}

impl BingoCard {
    pub fn new(grid: [[Option<u8>; SIZE]; SIZE]) -> Self {
        let mut marked = [[false; SIZE]; SIZE];
        marked[2][2] = true;
        Self { grid, marked }
    }

    pub fn generate(rng: &mut impl Rng) -> Self {
        let mut columns: [[u8; SIZE]; SIZE] = [[0; SIZE]; SIZE];
        for (c, (lo, hi)) in COLUMN_RANGES.iter().enumerate() {
            let mut nums: Vec<u8> = (*lo..=*hi).collect();
            nums.shuffle(rng);
            columns[c].copy_from_slice(&nums[..SIZE]);
        }
        let mut grid = [[None; SIZE]; SIZE];
        for r in 0..SIZE {
            for c in 0..SIZE {
                grid[r][c] = Some(columns[c][r]);
            }
        }
        grid[2][2] = None;
        Self::new(grid)
    }

    pub fn mark(&mut self, number: u8) -> bool {
        for r in 0..SIZE {
            for c in 0..SIZE {
                if self.grid[r][c] == Some(number) {
                    self.marked[r][c] = true;
                    return true;
                }
            }
        }
        false
    }

    fn lines() -> Vec<Vec<(usize, usize)>> {
        let mut lines = Vec::with_capacity(12);
        for r in 0..SIZE {
            lines.push((0..SIZE).map(|c| (r, c)).collect());
        }
        for c in 0..SIZE {
            lines.push((0..SIZE).map(|r| (r, c)).collect());
        }
        lines.push((0..SIZE).map(|i| (i, i)).collect());
        lines.push((0..SIZE).map(|i| (i, SIZE - 1 - i)).collect());
        lines
    }

    pub fn has_bingo(&self) -> bool {
        Self::lines()
            .iter()
            .any(|line| line.iter().all(|&(r, c)| self.marked[r][c]))
    }

    /// あと1つでビンゴになるラインがあるか。
    pub fn is_reach(&self) -> bool {
        if self.has_bingo() {
            return false;
        }
        Self::lines()
            .iter()
            .any(|line| line.iter().filter(|&&(r, c)| !self.marked[r][c]).count() == 1)
    }

    /// ビンゴ成立まで最短であと何個のマークが必要か（成立済みは0）。
    pub fn marks_needed(&self) -> usize {
        Self::lines()
            .iter()
            .map(|line| line.iter().filter(|&&(r, c)| !self.marked[r][c]).count())
            .min()
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone)]
pub struct BingoSession {
    /// 参加順を保った (プレイヤーID, カード)。
    pub cards: Vec<(u64, BingoCard)>,
    pub deck: Vec<u8>,
    pub drawn: Vec<u8>,
    pub winners: Vec<u64>,
    /// リーチを通知済みのプレイヤー。
    pub reached: HashSet<u64>,
    pub finished: bool,
}

impl BingoSession {
    pub fn new(player_ids: &[u64], rng: &mut impl Rng) -> Self {
        let cards = player_ids
            .iter()
            .map(|&uid| (uid, BingoCard::generate(rng)))
            .collect();
        let mut deck: Vec<u8> = (1..=75).collect();
        deck.shuffle(rng);
        Self {
            cards,
            deck,
            drawn: Vec::new(),
            winners: Vec::new(),
            reached: HashSet::new(),
            finished: false,
        }
    }

    /// 次の球を引く。(番号, 新たにビンゴした人, 新たにリーチした人) を返す。
    /// 終了済み・山札切れなら番号は None。
    pub fn draw_next(&mut self) -> (Option<u8>, Vec<u64>, Vec<u64>) {
        if self.finished || self.deck.is_empty() {
            return (None, Vec::new(), Vec::new());
        }
        let number = self.deck.pop().unwrap();
        self.drawn.push(number);
        let mut new_winners = Vec::new();
        for (uid, card) in &mut self.cards {
            if card.mark(number) && card.has_bingo() {
                new_winners.push(*uid);
            }
        }
        let mut new_reach = Vec::new();
        for (uid, card) in &self.cards {
            if !new_winners.contains(uid) && !self.reached.contains(uid) && card.is_reach() {
                self.reached.insert(*uid);
                new_reach.push(*uid);
            }
        }
        if !new_winners.is_empty() {
            self.winners = new_winners.clone();
            self.finished = true;
        }
        (Some(number), new_winners, new_reach)
    }
}

/// カードをコードブロック用のテキストにする（マーク済みは [ ] で囲む）。
pub fn format_card(card: &BingoCard) -> String {
    let mut rows = Vec::with_capacity(SIZE);
    for r in 0..SIZE {
        let mut cells = Vec::with_capacity(SIZE);
        for c in 0..SIZE {
            match card.grid[r][c] {
                None => cells.push(" ★ ".to_string()),
                Some(value) if card.marked[r][c] => cells.push(format!("[{value:2}]")),
                Some(value) => cells.push(format!(" {value:2} ")),
            }
        }
        rows.push(cells.join(" "));
    }
    rows.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(5)
    }

    #[test]
    fn generated_card_structure() {
        let mut r = rng();
        let card = BingoCard::generate(&mut r);
        assert_eq!(card.grid[2][2], None);
        assert!(card.marked[2][2]);
        // 列ごとに範囲が決まっている
        for (c, (lo, hi)) in COLUMN_RANGES.iter().enumerate() {
            let mut seen = HashSet::new();
            for row in card.grid.iter() {
                if let Some(v) = row[c] {
                    assert!((*lo..=*hi).contains(&v), "col {c} value {v}");
                    assert!(seen.insert(v), "duplicate in column");
                }
            }
            assert_eq!(seen.len(), if c == 2 { 4 } else { 5 });
        }
    }

    #[test]
    fn mark_and_bingo_row() {
        let mut grid = [[None; SIZE]; SIZE];
        for (r, row) in grid.iter_mut().enumerate() {
            for (c, cell) in row.iter_mut().enumerate() {
                *cell = Some((r * 5 + c + 1) as u8);
            }
        }
        grid[2][2] = None;
        let mut card = BingoCard::new(grid);
        assert!(!card.has_bingo());
        for c in 0..4 {
            assert!(card.mark((c + 1) as u8));
        }
        assert!(card.is_reach());
        assert_eq!(card.marks_needed(), 1);
        assert!(card.mark(5));
        assert!(card.has_bingo());
        assert!(!card.is_reach());
        assert_eq!(card.marks_needed(), 0);
        assert!(!card.mark(99));
    }

    #[test]
    fn diagonal_bingo_uses_free_spot() {
        let mut grid = [[None; SIZE]; SIZE];
        for (r, row) in grid.iter_mut().enumerate() {
            for (c, cell) in row.iter_mut().enumerate() {
                *cell = Some((r * 5 + c + 1) as u8);
            }
        }
        grid[2][2] = None;
        let mut card = BingoCard::new(grid);
        // 対角: 1, 7, (free), 19, 25
        for n in [1u8, 7, 19, 25] {
            card.mark(n);
        }
        assert!(card.has_bingo());
    }

    #[test]
    fn format_card_layout() {
        let mut grid = [[None; SIZE]; SIZE];
        for (r, row) in grid.iter_mut().enumerate() {
            for (c, cell) in row.iter_mut().enumerate() {
                *cell = Some((r * 15 + c + 1) as u8);
            }
        }
        grid[2][2] = None;
        let mut card = BingoCard::new(grid);
        card.mark(1);
        let text = format_card(&card);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 5);
        assert!(lines[0].starts_with("[ 1]"), "{}", lines[0]);
        assert!(lines[2].contains("★"), "{}", lines[2]);
    }

    #[test]
    fn session_completes_within_75_draws() {
        let mut r = StdRng::seed_from_u64(3);
        let mut session = BingoSession::new(&[1, 2, 3], &mut r);
        let mut draws = 0;
        while !session.finished {
            let (number, _, _) = session.draw_next();
            assert!(number.is_some());
            draws += 1;
            assert!(draws <= 75);
        }
        assert!(!session.winners.is_empty());
        assert_eq!(session.drawn.len(), draws);
        // 終了後は引けない
        let (number, w, reach) = session.draw_next();
        assert!(number.is_none() && w.is_empty() && reach.is_empty());
    }

    #[test]
    fn session_reach_reported_once() {
        // 1人だけのセッションでは必ずどこかでリーチが先に来る（ビンゴ直前）
        let mut r = StdRng::seed_from_u64(11);
        let mut session = BingoSession::new(&[42], &mut r);
        let mut reach_events = 0;
        while !session.finished {
            let (_, _, new_reach) = session.draw_next();
            reach_events += new_reach.len();
        }
        assert_eq!(reach_events, 1);
        assert!(session.reached.contains(&42));
    }
}
