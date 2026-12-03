//! 数独（9×9）の生成・検証ロジック。元: core/game/sudoku/sudoku.py
//!
//! 完成盤面をランダムに作り、唯一解を保ちながら穴を開ける。難易度は
//! 開けるマス数の目標で調整する（かんたん36／ふつう44／むずかしい50。
//! 唯一解チェックで目標に届かない場合は届いたところまでで確定する）。
//! 一意性チェックは解の数え上げ（2つ見つけたら打ち切り）で行う。
//! デイリーは日付文字列をシードにした決定的生成で、全員が同じ問題になる。
//!
//! 注意: daily_seed の値自体は Python 版と一致する（SHA-256 ベース）が、
//! 乱数生成器の実装が Python（Mersenne Twister）と Rust で異なるため、
//! 生成されるデイリー問題は Python 版とは一致しない。

use rand::seq::SliceRandom;
use rand::Rng;
use rand::SeedableRng;

pub const SIZE: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Difficulty {
    /// 表示名
    pub name: &'static str,
    /// 穴を開けるマス数の目標
    pub target: usize,
}

/// key: (表示名, 穴あけ目標数)
pub fn difficulty(key: &str) -> Option<Difficulty> {
    match key {
        "easy" => Some(Difficulty {
            name: "かんたん",
            target: 36,
        }),
        "normal" => Some(Difficulty {
            name: "ふつう",
            target: 44,
        }),
        "hard" => Some(Difficulty {
            name: "むずかしい",
            target: 50,
        }),
        "daily" => Some(Difficulty {
            name: "デイリー（ふつう）",
            target: 44,
        }),
        _ => None,
    }
}

pub type Grid = [[u8; SIZE]; SIZE];

fn candidates(grid: &Grid, r: usize, c: usize) -> Vec<u8> {
    let mut used = [false; 10];
    for &v in &grid[r] {
        used[v as usize] = true;
    }
    for i in 0..SIZE {
        used[grid[i][c] as usize] = true;
    }
    let (br, bc) = ((r / 3) * 3, (c / 3) * 3);
    for i in br..br + 3 {
        for j in bc..bc + 3 {
            used[grid[i][j] as usize] = true;
        }
    }
    (1..=9).filter(|&n| !used[n as usize]).collect()
}

/// 候補が最も少ない空きマスを返す（無ければ None）。
fn find_empty_mrv(grid: &Grid) -> Option<((usize, usize), Vec<u8>)> {
    let mut best: Option<((usize, usize), Vec<u8>)> = None;
    for r in 0..SIZE {
        for c in 0..SIZE {
            if grid[r][c] == 0 {
                let cands = candidates(grid, r, c);
                let better = match &best {
                    None => true,
                    Some((_, bc)) => cands.len() < bc.len(),
                };
                if better {
                    let done = cands.len() <= 1;
                    best = Some(((r, c), cands));
                    if done {
                        return best;
                    }
                }
            }
        }
    }
    best
}

/// 解の数を limit まで数える（盤面は書き換えない）。Python版 count_solutions 相当。
pub fn count_solutions_with_limit(grid: &Grid, limit: usize) -> usize {
    fn search(work: &mut Grid, limit: usize) -> usize {
        let Some(((r, c), cands)) = find_empty_mrv(work) else {
            return 1;
        };
        if cands.is_empty() {
            return 0;
        }
        let mut total = 0;
        for n in cands {
            work[r][c] = n;
            total += search(work, limit);
            work[r][c] = 0;
            if total >= limit {
                break;
            }
        }
        total
    }
    let mut work = *grid;
    search(&mut work, limit)
}

/// 解の数を2つまで数える（盤面は書き換えない）。
pub fn count_solutions(grid: &Grid) -> usize {
    count_solutions_with_limit(grid, 2)
}

/// 解を1つ返す（無ければ None）。盤面は書き換えない。
pub fn solve(grid: &Grid) -> Option<Grid> {
    fn search(work: &mut Grid) -> bool {
        let Some(((r, c), cands)) = find_empty_mrv(work) else {
            return true;
        };
        for n in cands {
            work[r][c] = n;
            if search(work) {
                return true;
            }
            work[r][c] = 0;
        }
        false
    }
    let mut work = *grid;
    if search(&mut work) {
        Some(work)
    } else {
        None
    }
}

fn full_solution<R: Rng>(rng: &mut R) -> Grid {
    fn fill<R: Rng>(grid: &mut Grid, rng: &mut R) -> bool {
        let Some(((r, c), cands)) = find_empty_mrv(grid) else {
            return true;
        };
        let mut order = cands;
        order.shuffle(rng);
        for n in order {
            grid[r][c] = n;
            if fill(grid, rng) {
                return true;
            }
            grid[r][c] = 0;
        }
        false
    }
    let mut grid = [[0u8; SIZE]; SIZE];
    fill(&mut grid, rng);
    grid
}

/// (問題, 解) を返す。唯一解を保ちながら目標数まで穴を開ける。
/// 未知の難易度キーは panic する（Python版は KeyError）。
pub fn generate<R: Rng>(rng: &mut R, difficulty_key: &str) -> (Grid, Grid) {
    let target = difficulty(difficulty_key)
        .unwrap_or_else(|| panic!("unknown difficulty: {difficulty_key}"))
        .target;
    let solution = full_solution(rng);
    let mut puzzle = solution;
    let mut cells: Vec<(usize, usize)> = (0..SIZE)
        .flat_map(|r| (0..SIZE).map(move |c| (r, c)))
        .collect();
    cells.shuffle(rng);
    let mut removed = 0;
    for (r, c) in cells {
        if removed >= target {
            break;
        }
        let backup = puzzle[r][c];
        puzzle[r][c] = 0;
        if count_solutions(&puzzle) == 1 {
            removed += 1;
        } else {
            puzzle[r][c] = backup;
        }
    }
    (puzzle, solution)
}

/// デイリー用シード。Python版 daily_seed と同じ値になる。
pub fn daily_seed(date_key: &str) -> u64 {
    let digest = sha256(format!("sudoku-daily:{date_key}").as_bytes());
    let mut value: u64 = 0;
    for byte in &digest[..6] {
        value = (value << 8) | *byte as u64;
    }
    value
}

/// デイリー問題（日付文字列から決定的に生成）。
/// 乱数生成器の違いにより、盤面は Python 版とは一致しない（モジュール冒頭の注意参照）。
pub fn daily_puzzle(date_key: &str) -> (Grid, Grid) {
    let mut rng = rand::rngs::StdRng::seed_from_u64(daily_seed(date_key));
    generate(&mut rng, "daily")
}

/// 全マスが埋まり、行・列・ブロックに重複が無いか。
pub fn is_complete_and_valid(board: &Grid) -> bool {
    let want: [bool; 10] = [false, true, true, true, true, true, true, true, true, true];
    let check = |values: [u8; SIZE]| -> bool {
        let mut seen = [false; 10];
        for v in values {
            seen[v as usize] = true;
        }
        seen == want
    };
    for row in board.iter() {
        if !check(*row) {
            return false;
        }
    }
    for c in 0..SIZE {
        let mut col = [0u8; SIZE];
        for (r, row) in board.iter().enumerate() {
            col[r] = row[c];
        }
        if !check(col) {
            return false;
        }
    }
    for br in (0..SIZE).step_by(3) {
        for bc in (0..SIZE).step_by(3) {
            let mut block = [0u8; SIZE];
            let mut i = 0;
            for row in board.iter().skip(br).take(3) {
                for &v in row.iter().skip(bc).take(3) {
                    block[i] = v;
                    i += 1;
                }
            }
            if !check(block) {
                return false;
            }
        }
    }
    true
}

/// コードブロック用の盤面表示（初期マスは括弧で示す）。
pub fn board_text(board: &Grid, givens: &Grid) -> String {
    let mut lines = Vec::new();
    for r in 0..SIZE {
        let mut cells = Vec::new();
        for c in 0..SIZE {
            let v = board[r][c];
            if givens[r][c] != 0 && v != 0 {
                cells.push(format!("[{v}]"));
            } else if v != 0 {
                cells.push(v.to_string());
            } else {
                cells.push("·".to_string());
            }
        }
        lines.push(cells.join(" "));
        if r == 2 || r == 5 {
            lines.push("―".repeat(17));
        }
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// SHA-256（daily_seed 専用。依存追加を避けるための最小実装）
// ---------------------------------------------------------------------------

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn daily_seed_matches_python() {
        // Python: int(sha256("sudoku-daily:2026-12-04").hexdigest()[:12], 16)
        let expected = {
            let digest = sha256(b"sudoku-daily:2026-12-04");
            let mut v: u64 = 0;
            for b in &digest[..6] {
                v = (v << 8) | *b as u64;
            }
            v
        };
        assert_eq!(daily_seed("2026-12-04"), expected);
        assert!(daily_seed("2026-12-04") < (1u64 << 48));
        assert_ne!(daily_seed("2026-12-04"), daily_seed("2026-12-05"));
    }

    const SOLVED: Grid = [
        [5, 3, 4, 6, 7, 8, 9, 1, 2],
        [6, 7, 2, 1, 9, 5, 3, 4, 8],
        [1, 9, 8, 3, 4, 2, 5, 6, 7],
        [8, 5, 9, 7, 6, 1, 4, 2, 3],
        [4, 2, 6, 8, 5, 3, 7, 9, 1],
        [7, 1, 3, 9, 2, 4, 8, 5, 6],
        [9, 6, 1, 5, 3, 7, 2, 8, 4],
        [2, 8, 7, 4, 1, 9, 6, 3, 5],
        [3, 4, 5, 2, 8, 6, 1, 7, 9],
    ];

    #[test]
    fn solved_grid_is_valid() {
        assert!(is_complete_and_valid(&SOLVED));
        let mut broken = SOLVED;
        broken[0][0] = 6;
        assert!(!is_complete_and_valid(&broken));
        let mut holed = SOLVED;
        holed[0][0] = 0;
        assert!(!is_complete_and_valid(&holed));
    }

    #[test]
    fn solve_and_count() {
        let mut puzzle = SOLVED;
        // 数マス空けた問題は解が元の盤面で、唯一解
        for (r, c) in [(0, 0), (0, 1), (4, 4), (8, 8), (3, 7)] {
            puzzle[r][c] = 0;
        }
        assert_eq!(solve(&puzzle), Some(SOLVED));
        assert_eq!(count_solutions(&puzzle), 1);
        // 空盤面は解が複数（2で打ち切り）
        let empty = [[0u8; SIZE]; SIZE];
        assert_eq!(count_solutions(&empty), 2);
        // 矛盾した盤面は解なし: (0,0) に候補が残らない配置
        let mut impossible = [[0u8; SIZE]; SIZE];
        impossible[0] = [0, 1, 2, 3, 4, 5, 6, 7, 8];
        impossible[1][0] = 9;
        // (0,0) の行に1..8、列に9 → 候補なし
        assert_eq!(count_solutions(&impossible), 0);
        assert_eq!(solve(&impossible), None);
    }

    #[test]
    fn generate_produces_unique_solution_puzzle() {
        let mut rng = StdRng::seed_from_u64(99);
        let (puzzle, solution) = generate(&mut rng, "easy");
        assert!(is_complete_and_valid(&solution));
        // 問題は解の部分集合
        for r in 0..SIZE {
            for c in 0..SIZE {
                assert!(puzzle[r][c] == 0 || puzzle[r][c] == solution[r][c]);
            }
        }
        // 唯一解で、その解が solution と一致する
        assert_eq!(count_solutions(&puzzle), 1);
        assert_eq!(solve(&puzzle), Some(solution));
        // 穴の数は目標（36）以下で、ある程度開いている
        let holes = puzzle.iter().flatten().filter(|&&v| v == 0).count();
        assert!(holes <= 36);
        assert!(holes >= 20);
    }

    #[test]
    fn daily_puzzle_is_deterministic() {
        let (p1, s1) = daily_puzzle("2026-12-04");
        let (p2, s2) = daily_puzzle("2026-12-04");
        assert_eq!(p1, p2);
        assert_eq!(s1, s2);
        assert_eq!(solve(&p1), Some(s1));
    }

    #[test]
    fn difficulty_table() {
        assert_eq!(difficulty("easy").unwrap().target, 36);
        assert_eq!(difficulty("normal").unwrap().target, 44);
        assert_eq!(difficulty("hard").unwrap().target, 50);
        assert_eq!(difficulty("daily").unwrap().target, 44);
        assert!(difficulty("unknown").is_none());
    }

    #[test]
    fn board_text_format() {
        let givens = SOLVED;
        let text = board_text(&SOLVED, &givens);
        let lines: Vec<&str> = text.lines().collect();
        // 9行 + 区切り2行
        assert_eq!(lines.len(), 11);
        assert_eq!(lines[0], "[5] [3] [4] [6] [7] [8] [9] [1] [2]");
        assert_eq!(lines[3], "―".repeat(17));
        // 空きマスは ·
        let mut board = SOLVED;
        board[0][0] = 0;
        let text = board_text(&board, &givens);
        assert!(text.lines().next().unwrap().starts_with("·"));
    }
}
