//! 31ゲーム（カウントゲーム）の純粋ロジック。元: core/game/thirtyone/thirtyone.py
//!
//! 順番に 1〜3 個ずつ数字を数え進める。自分の番で「31」を口にした人が脱落し、
//! カウントは 0 から仕切り直す。最後の 1 人が勝者。
//! 2 人のときは、31 を言った相手ではない方がそのまま勝者になる。

pub const TARGET: u32 = 31;
pub const MAX_STEP: u32 = 3;

/// `apply` の結果（Python版の戻り値 dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyResult {
    pub player: u64,
    pub said: Vec<u32>,
    pub hit31: bool,
    pub eliminated: Option<u64>,
    pub winner: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThirtyOneGame {
    /// 参加順
    pub players: Vec<u64>,
    /// 生存者（参加順）
    pub alive: Vec<u64>,
    /// 現在のカウント
    pub total: u32,
    /// alive のインデックス
    pub turn_index: usize,
    /// 脱落した順
    pub eliminated: Vec<u64>,
    /// 直前の手番で言った数字
    pub last_said: Vec<u32>,
    pub finished: bool,
    pub winner: Option<u64>,
}

impl ThirtyOneGame {
    pub fn new(player_ids: &[u64]) -> Result<Self, String> {
        if !(2..=8).contains(&player_ids.len()) {
            return Err("31ゲームは2〜8人です".to_string());
        }
        Ok(Self {
            players: player_ids.to_vec(),
            alive: player_ids.to_vec(),
            total: 0,
            turn_index: 0,
            eliminated: Vec::new(),
            last_said: Vec::new(),
            finished: false,
            winner: None,
        })
    }

    /// 現在のプレイヤー。終了していれば None。
    pub fn current(&self) -> Option<u64> {
        if self.finished {
            return None;
        }
        Some(self.alive[self.turn_index % self.alive.len()])
    }

    /// 現在のプレイヤーが step 個数える。
    pub fn apply(&mut self, step: u32) -> Result<ApplyResult, String> {
        if self.finished {
            return Err("ゲームは終了しています".to_string());
        }
        if !(1..=MAX_STEP).contains(&step) {
            return Err("1〜3個までです".to_string());
        }
        let player = self.current().expect("not finished");
        let said: Vec<u32> = (self.total + 1..=self.total + step).collect();
        self.last_said = said.clone();
        let hit31 = said.contains(&TARGET);
        let mut eliminated = None;
        if hit31 {
            eliminated = Some(player);
            self.eliminated.push(player);
            let idx = self
                .alive
                .iter()
                .position(|&p| p == player)
                .expect("player is alive");
            self.alive.remove(idx);
            self.total = 0;
            if self.alive.len() == 1 {
                self.finished = true;
                self.winner = Some(self.alive[0]);
                self.turn_index = 0;
            } else {
                // 脱落者の次の人から再開
                self.turn_index = idx % self.alive.len();
            }
        } else {
            self.total += step;
            self.turn_index = (self.turn_index + 1) % self.alive.len();
        }
        Ok(ApplyResult {
            player,
            said,
            hit31,
            eliminated,
            winner: self.winner,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_validates_player_count() {
        assert!(ThirtyOneGame::new(&[1]).is_err());
        assert!(ThirtyOneGame::new(&[1, 2]).is_ok());
        assert!(ThirtyOneGame::new(&[1, 2, 3, 4, 5, 6, 7, 8]).is_ok());
        assert!(ThirtyOneGame::new(&[1, 2, 3, 4, 5, 6, 7, 8, 9]).is_err());
        assert_eq!(
            ThirtyOneGame::new(&[1]).unwrap_err(),
            "31ゲームは2〜8人です"
        );
    }

    #[test]
    fn apply_counts_and_rotates() {
        let mut g = ThirtyOneGame::new(&[10, 20, 30]).unwrap();
        assert_eq!(g.current(), Some(10));
        let r = g.apply(3).unwrap();
        assert_eq!(r.player, 10);
        assert_eq!(r.said, vec![1, 2, 3]);
        assert!(!r.hit31);
        assert_eq!(r.eliminated, None);
        assert_eq!(g.total, 3);
        assert_eq!(g.current(), Some(20));
        let r = g.apply(1).unwrap();
        assert_eq!(r.said, vec![4]);
        assert_eq!(g.last_said, vec![4]);
    }

    #[test]
    fn apply_validates_step_and_finished() {
        let mut g = ThirtyOneGame::new(&[1, 2]).unwrap();
        assert_eq!(g.apply(0).unwrap_err(), "1〜3個までです");
        assert_eq!(g.apply(4).unwrap_err(), "1〜3個までです");
    }

    #[test]
    fn hit31_eliminates_and_resets() {
        let mut g = ThirtyOneGame::new(&[1, 2, 3]).unwrap();
        g.total = 29;
        // プレイヤー1が 30, 31 と言って脱落
        let r = g.apply(2).unwrap();
        assert!(r.hit31);
        assert_eq!(r.eliminated, Some(1));
        assert_eq!(r.winner, None);
        assert_eq!(g.eliminated, vec![1]);
        assert_eq!(g.alive, vec![2, 3]);
        assert_eq!(g.total, 0);
        // 脱落者の次の人（2）から再開
        assert_eq!(g.current(), Some(2));
    }

    #[test]
    fn hit31_by_last_in_rotation_wraps_turn() {
        let mut g = ThirtyOneGame::new(&[1, 2, 3]).unwrap();
        g.total = 30;
        g.turn_index = 2; // プレイヤー3の番
        let r = g.apply(1).unwrap();
        assert_eq!(r.eliminated, Some(3));
        assert_eq!(g.alive, vec![1, 2]);
        // idx=2 % 2 = 0 → プレイヤー1から再開
        assert_eq!(g.current(), Some(1));
    }

    #[test]
    fn two_player_hit31_decides_winner() {
        let mut g = ThirtyOneGame::new(&[1, 2]).unwrap();
        g.total = 30;
        let r = g.apply(1).unwrap();
        assert!(r.hit31);
        assert_eq!(r.winner, Some(2));
        assert!(g.finished);
        assert_eq!(g.current(), None);
        assert_eq!(g.apply(1).unwrap_err(), "ゲームは終了しています");
    }
}
