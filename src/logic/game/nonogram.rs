//! ノノグラム（ピクロス）の絵柄・ヒント計算・盤面状態。元: core/game/nonogram/nonogram.py
//!
//! プレイヤーの盤面は 未定0 / 塗り1 / バツ2 で持つ。クリア判定は
//! 「塗りマスの集合が絵柄と一致すること」（バツは不問）。
//! 盤面の画像化とパネル配線は配線層の責務。

/// 絵柄バンク: サイズキー → (名前, 行文字列) の一覧。Python版 `PATTERNS`。
pub fn patterns(size_key: &str) -> Option<&'static [(&'static str, &'static [&'static str])]> {
    match size_key {
        "5x5" => Some(&[
            ("ハート", &["01110", "11111", "11111", "01110", "00100"]),
            ("星", &["00100", "01110", "11111", "01110", "10101"]),
            ("家", &["00100", "01110", "11111", "01110", "01110"]),
            ("きのこ", &["01110", "11111", "00100", "00100", "01110"]),
            ("魚", &["01100", "11110", "11111", "11110", "01100"]),
            ("矢印", &["00100", "01100", "11111", "01100", "00100"]),
        ]),
        "8x8" => Some(&[
            (
                "ロケット",
                &[
                    "00011000", "00111100", "00111100", "01111110", "01111110", "00111100",
                    "01011010", "10000001",
                ],
            ),
            (
                "城",
                &[
                    "01010101", "01111110", "01111110", "01111110", "01111110", "01111110",
                    "01011010", "01111110",
                ],
            ),
            (
                "猫",
                &[
                    "01000010", "01100110", "01111110", "01111110", "00111100", "00111100",
                    "01111110", "00000000",
                ],
            ),
            (
                "船",
                &[
                    "00001000", "00001100", "00011110", "00001000", "10001001", "11011111",
                    "01111110", "00111100",
                ],
            ),
            (
                "木",
                &[
                    "00011000", "00111100", "01111110", "11111111", "00111100", "00011000",
                    "00011000", "00111100",
                ],
            ),
            (
                "笑顔",
                &[
                    "00111100", "01111110", "01011010", "01111110", "01111110", "01000010",
                    "00111100", "00000000",
                ],
            ),
        ]),
        _ => None,
    }
}

/// 選べるサイズ。Python版 `SIZES`。
pub const SIZES: [&str; 2] = ["5x5", "8x8"];

/// 1行（'0'/'1' の列）から連続する 1 の長さのリストを作る。空なら `[0]`。
pub fn clues_for(line: &str) -> Vec<i64> {
    let mut clues = Vec::new();
    let mut run = 0i64;
    for ch in line.chars() {
        if ch == '1' {
            run += 1;
        } else if run != 0 {
            clues.push(run);
            run = 0;
        }
    }
    if run != 0 {
        clues.push(run);
    }
    if clues.is_empty() {
        clues.push(0);
    }
    clues
}

/// ノノグラムの問題（絵柄と行・列ヒント）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonogramPuzzle {
    pub size_key: String,
    pub name: String,
    /// 正解盤面（1=塗りマス）。
    pub solution: Vec<Vec<i64>>,
    pub n: usize,
    pub row_clues: Vec<Vec<i64>>,
    pub col_clues: Vec<Vec<i64>>,
}

impl NonogramPuzzle {
    pub fn new(size_key: &str, name: &str, rows: &[&str]) -> Self {
        let n = rows.len();
        let solution: Vec<Vec<i64>> = rows
            .iter()
            .map(|row| {
                row.chars()
                    .map(|ch| if ch == '1' { 1 } else { 0 })
                    .collect()
            })
            .collect();
        let row_clues: Vec<Vec<i64>> = rows.iter().map(|row| clues_for(row)).collect();
        let col_clues: Vec<Vec<i64>> = (0..n)
            .map(|c| {
                let line: String = rows.iter().map(|row| row.chars().nth(c).unwrap()).collect();
                clues_for(&line)
            })
            .collect();
        NonogramPuzzle {
            size_key: size_key.to_string(),
            name: name.to_string(),
            solution,
            n,
            row_clues,
            col_clues,
        }
    }

    /// バンクからランダムに1問選ぶ。未知のサイズキーは None
    /// （Python版は KeyError を送出する）。
    pub fn pick<R: rand::Rng>(size_key: &str, rng: &mut R) -> Option<Self> {
        use rand::seq::SliceRandom;
        let bank = patterns(size_key)?;
        let (name, rows) = bank.choose(rng)?;
        Some(Self::new(size_key, name, rows))
    }
}

/// プレイヤーの盤面。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonogramBoard {
    pub puzzle: NonogramPuzzle,
    pub n: usize,
    /// 0=未定 / 1=塗り / 2=バツ。
    pub grid: Vec<Vec<i64>>,
}

impl NonogramBoard {
    pub fn new(puzzle: NonogramPuzzle) -> Self {
        let n = puzzle.n;
        NonogramBoard {
            puzzle,
            n,
            grid: vec![vec![0; n]; n],
        }
    }

    /// 未定→塗り→バツ→未定 と回す。新しい値を返す。
    pub fn cycle(&mut self, r: usize, c: usize) -> i64 {
        self.grid[r][c] = (self.grid[r][c] + 1) % 3;
        self.grid[r][c]
    }

    pub fn set_cell(&mut self, r: usize, c: usize, value: i64) {
        self.grid[r][c] = value;
    }

    /// 塗ったが正解でないマスの数。
    pub fn wrong_filled(&self) -> i64 {
        let mut count = 0;
        for r in 0..self.n {
            for c in 0..self.n {
                if self.grid[r][c] == 1 && self.puzzle.solution[r][c] == 0 {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn cleared(&self) -> bool {
        (0..self.n)
            .all(|r| (0..self.n).all(|c| self.grid[r][c] == 1 || self.puzzle.solution[r][c] == 0))
            && (0..self.n).all(|r| {
                (0..self.n).all(|c| self.puzzle.solution[r][c] == 0 || self.grid[r][c] == 1)
            })
    }

    /// ヒント付きの盤面テキスト。塗り=■、バツ=×、未定=·。
    pub fn text(&self) -> String {
        let n = self.n;
        let max_row = self
            .puzzle
            .row_clues
            .iter()
            .map(|c| c.len())
            .max()
            .unwrap_or(0);
        let max_col = self
            .puzzle
            .col_clues
            .iter()
            .map(|c| c.len())
            .max()
            .unwrap_or(0);
        let mark = |v: i64| match v {
            1 => "■",
            2 => "×",
            _ => "·",
        };
        let mut lines: Vec<String> = Vec::new();
        for level in 0..max_col {
            let head = " ".repeat(max_row * 2 + 1);
            let mut cells: Vec<String> = Vec::new();
            for clues in &self.puzzle.col_clues {
                let idx = level as i64 - (max_col - clues.len()) as i64;
                if idx >= 0 {
                    cells.push(format!("{:>2}", clues[idx as usize]));
                } else {
                    cells.push("  ".to_string());
                }
            }
            lines.push(format!("{}{}", head, cells.join(" ")));
        }
        for r in 0..n {
            let clues = &self.puzzle.row_clues[r];
            let mut pad = vec![0i64; max_row - clues.len()];
            pad.extend_from_slice(clues);
            let head = pad
                .iter()
                .map(|v| {
                    if *v != 0 {
                        format!("{:>2}", v)
                    } else {
                        "  ".to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            let body = (0..n)
                .map(|c| format!(" {}", mark(self.grid[r][c])))
                .collect::<Vec<_>>()
                .join(" ");
            lines.push(format!("{} |{}", head, body));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn heart() -> NonogramPuzzle {
        let (name, rows) = patterns("5x5").unwrap()[0];
        NonogramPuzzle::new("5x5", name, rows)
    }

    #[test]
    fn clues_table() {
        // Python 原本の実行結果（オラクル）
        assert_eq!(clues_for(""), vec![0]);
        assert_eq!(clues_for("0"), vec![0]);
        assert_eq!(clues_for("1"), vec![1]);
        assert_eq!(clues_for("101"), vec![1, 1]);
        assert_eq!(clues_for("1110111"), vec![3, 3]);
        assert_eq!(clues_for("01010"), vec![1, 1]);
        assert_eq!(clues_for("00000"), vec![0]);
        assert_eq!(clues_for("11111"), vec![5]);
    }

    #[test]
    fn heart_puzzle_clues() {
        let p = heart();
        assert_eq!(p.name, "ハート");
        assert_eq!(
            p.row_clues,
            vec![vec![3], vec![5], vec![5], vec![3], vec![1]]
        );
        assert_eq!(
            p.col_clues,
            vec![vec![2], vec![4], vec![5], vec![4], vec![2]]
        );
        assert_eq!(p.solution[0], vec![0, 1, 1, 1, 0]);
        assert_eq!(p.n, 5);
    }

    #[test]
    fn bank_names() {
        let names5: Vec<&str> = patterns("5x5").unwrap().iter().map(|(n, _)| *n).collect();
        assert_eq!(names5, ["ハート", "星", "家", "きのこ", "魚", "矢印"]);
        let names8: Vec<&str> = patterns("8x8").unwrap().iter().map(|(n, _)| *n).collect();
        assert_eq!(names8, ["ロケット", "城", "猫", "船", "木", "笑顔"]);
        assert!(patterns("7x7").is_none());
        assert_eq!(SIZES, ["5x5", "8x8"]);
    }

    #[test]
    fn empty_board_text() {
        let board = NonogramBoard::new(heart());
        let expected = "    2  4  5  4  2\n 3 | ·  ·  ·  ·  ·\n 5 | ·  ·  ·  ·  ·\n 5 | ·  ·  ·  ·  ·\n 3 | ·  ·  ·  ·  ·\n 1 | ·  ·  ·  ·  ·";
        assert_eq!(board.text(), expected);
    }

    #[test]
    fn mid_board_state_and_text() {
        let mut board = NonogramBoard::new(heart());
        board.set_cell(0, 1, 1);
        board.set_cell(0, 0, 1); // wrong
        assert_eq!(board.cycle(1, 0), 1);
        assert_eq!(board.cycle(2, 2), 1);
        assert_eq!(board.cycle(2, 2), 2);
        assert_eq!(board.wrong_filled(), 1);
        assert!(!board.cleared());
        let expected = "    2  4  5  4  2\n 3 | ■  ■  ·  ·  ·\n 5 | ■  ·  ·  ·  ·\n 5 | ·  ·  ×  ·  ·\n 3 | ·  ·  ·  ·  ·\n 1 | ·  ·  ·  ·  ·";
        assert_eq!(board.text(), expected);
    }

    #[test]
    fn cleared_ignores_x_marks() {
        let p = heart();
        let mut board = NonogramBoard::new(p.clone());
        for (r, row) in p.solution.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                if *v == 1 {
                    board.set_cell(r, c, 1);
                }
            }
        }
        assert!(board.cleared());
        board.set_cell(0, 0, 2); // バツ on a 0-cell: still cleared
        assert!(board.cleared());
        board.set_cell(0, 1, 0); // unfill a solution cell
        assert!(!board.cleared());
    }

    #[test]
    fn pick_returns_bank_puzzle() {
        let mut rng = StdRng::seed_from_u64(42);
        let p = NonogramPuzzle::pick("8x8", &mut rng).unwrap();
        assert_eq!(p.n, 8);
        assert!(patterns("8x8").unwrap().iter().any(|(n, _)| *n == p.name));
        assert!(NonogramPuzzle::pick("7x7", &mut rng).is_none());
    }
}
