//! 「価値観ゲージ」（Wavelength 系）の純ロジックと軸ペアバンク。
//! 元: core/general/gauge/gauge.py
//!
//! ルール（AGO版）:
//! - 軸は 0〜10 の11目盛りに離散化する。
//! - サイキック（出題者）がターゲットの中心位置を本人限定で見て、軸に沿った
//!   ヒントを1つ出す。味方チームは目盛りボタンで位置を予想する。
//! - 得点: 中心一致=4点 / ±1=3点 / ±2=2点 / それ以外=0点。
//! - 相手チームは「正解は予想より左寄りか右寄りか」を当てると+1点
//!   （予想が中心一致のときは相手に得点機会なし）。
//! - チーム交互にサイキックを回し、先に目標点数に届いたチームの勝ち
//!   （同ラウンドで両方届いたら高得点側、それも同点なら引き分け）。

use rand::Rng;

/// 軸ペアバンク（左端, 右端）。Python 版 `AXES` と同順・同内容。
pub const AXES: &[(&str, &str)] = &[
    ("冷たい", "熱い"),
    ("まずい", "おいしい"),
    ("安い", "高い"),
    ("小さい", "大きい"),
    ("軽い", "重い"),
    ("遅い", "速い"),
    ("静か", "うるさい"),
    ("暗い", "明るい"),
    ("弱い", "強い"),
    ("やさしい", "厳しい"),
    ("単純", "複雑"),
    ("古い", "新しい"),
    ("地味", "派手"),
    ("地味な能力", "派手な能力"),
    ("マイナー", "メジャー"),
    ("マニアック", "大衆的"),
    ("短い", "長い"),
    ("狭い", "広い"),
    ("浅い", "深い"),
    ("低い", "高い"),
    ("柔らかい", "硬い"),
    ("甘い", "辛い"),
    ("爽やか", "濃厚"),
    ("素朴", "豪華"),
    ("地味な服", "目立つ服"),
    ("穏やか", "激しい"),
    ("慎重", "大胆"),
    ("真面目", "ふざけている"),
    ("日常的", "非日常的"),
    ("現実的", "幻想的"),
    ("古典的", "未来的"),
    ("和風", "洋風"),
    ("子供向け", "大人向け"),
    ("初心者向け", "上級者向け"),
    ("家庭的", "プロ的"),
    ("手作り感", "工業的"),
    ("自然", "人工"),
    ("田舎", "都会"),
    ("過去", "未来"),
    ("朝型", "夜型"),
    ("インドア", "アウトドア"),
    ("一人用", "大人数用"),
    ("短時間", "長時間"),
    ("低カロリー", "高カロリー"),
    ("安眠できる", "眠れない"),
    ("忘れやすい", "忘れられない"),
    ("ありふれた", "珍しい"),
    ("地味な色", "鮮やかな色"),
    ("丸い", "尖っている"),
    ("滑らか", "ざらざら"),
    ("温かい人", "冷たい人"),
    ("話しやすい", "話しにくい"),
    ("読みやすい本", "読みにくい本"),
    ("覚えやすい名前", "覚えにくい名前"),
    ("地味な音", "派手な音"),
    ("弱い匂い", "強い匂い"),
    ("軽い話題", "重い話題"),
    ("安全", "危険"),
    ("地味な仕事", "華やかな仕事"),
    ("静かな場所", "賑やかな場所"),
];

/// 目盛りの最大値（目盛りは 0..=SCALE）。
pub const SCALE: i32 = 10;
/// 勝利に必要な点数。
pub const TARGET_SCORE: i32 = 10;
/// 決着がつかない場合のラウンド上限（その時点で高得点側の勝ち）。
pub const MAX_ROUNDS: i32 = 12;

/// 中心と予想の距離から得点を返す（一致=4 / ±1=3 / ±2=2 / それ以外=0）。
pub fn points_for(center: i32, guess: i32) -> i32 {
    match (center - guess).abs() {
        0 => 4,
        1 => 3,
        2 => 2,
        _ => 0,
    }
}

/// チーム識別子（Python 版の "A" / "B"）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Team {
    A,
    B,
}

/// 勝者（Python 版の "A" / "B" / "draw"）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Winner {
    A,
    B,
    Draw,
}

/// 相手チームのカウンター予想（中心は自チームの予想より左 / 右）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counter {
    Left,
    Right,
}

/// `settle` の結果（Python 版の戻り値 dict に対応）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettleResult {
    pub points: i32,
    pub counter_point: i32,
    pub center: i32,
    pub guess: i32,
}

/// 価値観ゲージ1ゲーム分の状態。
pub struct GaugeGame {
    pub team_a: Vec<u64>,
    pub team_b: Vec<u64>,
    pub score_a: i32,
    pub score_b: i32,
    /// 現在のラウンド番号（開始前は -1、Python 版 `round_index`）。
    pub round_index: i32,
    pub axis: Option<(&'static str, &'static str)>,
    pub center: Option<i32>,
    pub hint: Option<String>,
    pub guess: Option<i32>,
    pub finished: bool,
    pub winner: Option<Winner>,
}

impl GaugeGame {
    /// 両チーム1人以上・合計4人以上でなければ Python 版同様エラー。
    pub fn new(team_a: Vec<u64>, team_b: Vec<u64>) -> Result<Self, &'static str> {
        if team_a.is_empty() || team_b.is_empty() || team_a.len() + team_b.len() < 4 {
            return Err("4人以上・両チーム1人以上必要です");
        }
        Ok(Self {
            team_a,
            team_b,
            score_a: 0,
            score_b: 0,
            round_index: -1,
            axis: None,
            center: None,
            hint: None,
            guess: None,
            finished: false,
            winner: None,
        })
    }

    fn members(&self, team: Team) -> &[u64] {
        match team {
            Team::A => &self.team_a,
            Team::B => &self.team_b,
        }
    }

    fn score(&self, team: Team) -> i32 {
        match team {
            Team::A => self.score_a,
            Team::B => self.score_b,
        }
    }

    fn add_score(&mut self, team: Team, points: i32) {
        match team {
            Team::A => self.score_a += points,
            Team::B => self.score_b += points,
        }
    }

    /// 今ラウンドの攻撃チーム（偶数ラウンド=A / 奇数ラウンド=B）。
    /// Python の `%`（負数でも非負）に合わせ、開始前 (round_index=-1) は B。
    pub fn turn_team(&self) -> Team {
        if self.round_index.rem_euclid(2) == 0 {
            Team::A
        } else {
            Team::B
        }
    }

    /// 今ラウンドの相手チーム。
    pub fn other_team(&self) -> Team {
        match self.turn_team() {
            Team::A => Team::B,
            Team::B => Team::A,
        }
    }

    /// 今ラウンドのサイキック（出題者）。チーム内でラウンドごとに交代する。
    pub fn psychic(&self) -> u64 {
        let members = self.members(self.turn_team());
        let idx = self
            .round_index
            .div_euclid(2)
            .rem_euclid(members.len() as i32);
        members[idx as usize]
    }

    /// ユーザーの所属チーム（両方にいる場合は Python の走査順どおり A 優先）。
    pub fn team_of(&self, user_id: u64) -> Option<Team> {
        if self.team_a.contains(&user_id) {
            Some(Team::A)
        } else if self.team_b.contains(&user_id) {
            Some(Team::B)
        } else {
            None
        }
    }

    /// 次のラウンドを開始する。終了済み・上限到達なら false。
    pub fn next_round(&mut self, rng: &mut impl Rng) -> bool {
        if self.finished {
            return false;
        }
        self.round_index += 1;
        if self.round_index >= MAX_ROUNDS {
            self.finish_by_score();
            return false;
        }
        self.axis = Some(AXES[rng.gen_range(0..AXES.len())]);
        self.center = Some(rng.gen_range(2..=SCALE - 2));
        self.hint = None;
        self.guess = None;
        true
    }

    /// サイキックがヒントを出す（本人以外・空文字は不可）。
    pub fn set_hint(&mut self, user_id: u64, text: &str) -> bool {
        if self.finished || user_id != self.psychic() || text.trim().is_empty() {
            return false;
        }
        self.hint = Some(text.trim().to_string());
        true
    }

    /// 味方チームが位置を予想する（ヒント前・二重予想・範囲外は不可）。
    pub fn set_guess(&mut self, position: i32) -> bool {
        if self.finished || self.hint.is_none() || self.guess.is_some() {
            return false;
        }
        if !(0..=SCALE).contains(&position) {
            return false;
        }
        self.guess = Some(position);
        true
    }

    /// ラウンドを精算する。`counter` は相手チームの予想（中心は予想より左/右）。
    pub fn settle(&mut self, counter: Option<Counter>) -> Result<SettleResult, &'static str> {
        let (Some(guess), Some(center)) = (self.guess, self.center) else {
            return Err("予想がまだ決まっていません");
        };
        let gained = points_for(center, guess);
        let turn = self.turn_team();
        self.add_score(turn, gained);
        let mut counter_point = 0;
        if gained < 4 {
            if let Some(counter) = counter {
                let actual = if center < guess {
                    Some(Counter::Left)
                } else if center > guess {
                    Some(Counter::Right)
                } else {
                    None
                };
                if actual == Some(counter) {
                    counter_point = 1;
                    let other = self.other_team();
                    self.add_score(other, 1);
                }
            }
        }
        let result = SettleResult {
            points: gained,
            counter_point,
            center,
            guess,
        };
        if self.score(Team::A) >= TARGET_SCORE || self.score(Team::B) >= TARGET_SCORE {
            self.finish_by_score();
        }
        Ok(result)
    }

    fn finish_by_score(&mut self) {
        self.finished = true;
        self.winner = Some(if self.score_a > self.score_b {
            Winner::A
        } else if self.score_b > self.score_a {
            Winner::B
        } else {
            Winner::Draw
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn game() -> GaugeGame {
        GaugeGame::new(vec![1, 2], vec![3, 4]).unwrap()
    }

    #[test]
    fn axes_bank_size() {
        assert_eq!(AXES.len(), 60);
        assert_eq!(AXES[0], ("冷たい", "熱い"));
        assert_eq!(AXES[59], ("静かな場所", "賑やかな場所"));
    }

    #[test]
    fn points_table() {
        assert_eq!(points_for(5, 5), 4);
        assert_eq!(points_for(5, 4), 3);
        assert_eq!(points_for(5, 6), 3);
        assert_eq!(points_for(5, 3), 2);
        assert_eq!(points_for(5, 7), 2);
        assert_eq!(points_for(5, 2), 0);
        assert_eq!(points_for(0, 10), 0);
    }

    #[test]
    fn new_requires_four_players() {
        assert!(GaugeGame::new(vec![1], vec![2, 3]).is_err());
        assert!(GaugeGame::new(vec![], vec![1, 2, 3, 4]).is_err());
        assert!(GaugeGame::new(vec![1, 2, 3], vec![4]).is_ok());
        assert_eq!(
            GaugeGame::new(vec![1], vec![2]).err(),
            Some("4人以上・両チーム1人以上必要です")
        );
    }

    #[test]
    fn turn_and_psychic_rotation() {
        let mut rng = StdRng::seed_from_u64(7);
        let mut g = game();
        // ラウンド0: A の1人目、ラウンド1: B の1人目、ラウンド2: A の2人目
        assert!(g.next_round(&mut rng));
        assert_eq!(g.turn_team(), Team::A);
        assert_eq!(g.psychic(), 1);
        assert!(g.next_round(&mut rng));
        assert_eq!(g.turn_team(), Team::B);
        assert_eq!(g.psychic(), 3);
        assert!(g.next_round(&mut rng));
        assert_eq!(g.turn_team(), Team::A);
        assert_eq!(g.psychic(), 2);
    }

    #[test]
    fn center_within_inner_range() {
        let mut rng = StdRng::seed_from_u64(99);
        let mut g = game();
        for _ in 0..MAX_ROUNDS {
            assert!(g.next_round(&mut rng));
            let c = g.center.unwrap();
            assert!((2..=SCALE - 2).contains(&c));
            assert!(g.axis.is_some());
        }
    }

    #[test]
    fn hint_and_guess_guards() {
        let mut rng = StdRng::seed_from_u64(3);
        let mut g = game();
        assert!(g.next_round(&mut rng));
        // 予想はヒントの後でないと置けない
        assert!(!g.set_guess(5));
        // サイキック以外はヒントを出せない・空文字不可
        assert!(!g.set_hint(2, "ヒント"));
        assert!(!g.set_hint(1, "  "));
        assert!(g.set_hint(1, "  そこそこ  "));
        assert_eq!(g.hint.as_deref(), Some("そこそこ"));
        // 範囲外・二重予想は不可
        assert!(!g.set_guess(11));
        assert!(!g.set_guess(-1));
        assert!(g.set_guess(0));
        assert!(!g.set_guess(1));
    }

    #[test]
    fn settle_exact_hit_no_counter_chance() {
        let mut rng = StdRng::seed_from_u64(5);
        let mut g = game();
        assert!(g.next_round(&mut rng));
        let center = g.center.unwrap();
        assert!(g.set_hint(g.psychic(), "ど真ん中"));
        assert!(g.set_guess(center));
        let r = g.settle(Some(Counter::Left)).unwrap();
        assert_eq!(r.points, 4);
        assert_eq!(r.counter_point, 0);
        assert_eq!(g.score_a, 4);
        assert_eq!(g.score_b, 0);
    }

    #[test]
    fn settle_counter_point() {
        let mut rng = StdRng::seed_from_u64(5);
        let mut g = game();
        assert!(g.next_round(&mut rng));
        let center = g.center.unwrap();
        // 中心より右に外して予想し、相手が「左」を当てれば相手に+1
        let guess = (center + 3).min(SCALE);
        assert!(g.set_hint(g.psychic(), "ヒント"));
        assert!(g.set_guess(guess));
        let actual = if center < guess {
            Counter::Left
        } else {
            Counter::Right
        };
        let r = g.settle(Some(actual)).unwrap();
        assert!(r.points < 4);
        assert_eq!(r.counter_point, 1);
        assert_eq!(g.score_b, 1);
        // 外せば相手に点は入らない
        let mut g2 = game();
        let mut rng2 = StdRng::seed_from_u64(5);
        assert!(g2.next_round(&mut rng2));
        assert_eq!(g2.center, g.center);
        assert!(g2.set_hint(g2.psychic(), "ヒント"));
        assert!(g2.set_guess(guess));
        let wrong = if actual == Counter::Left {
            Counter::Right
        } else {
            Counter::Left
        };
        let r2 = g2.settle(Some(wrong)).unwrap();
        assert_eq!(r2.counter_point, 0);
        assert_eq!(g2.score_b, 0);
    }

    #[test]
    fn settle_requires_guess() {
        let mut g = game();
        assert_eq!(g.settle(None).err(), Some("予想がまだ決まっていません"));
    }

    #[test]
    fn finish_at_target_and_draw_by_equal_scores() {
        let mut rng = StdRng::seed_from_u64(11);
        let mut g = game();
        g.score_a = 8;
        assert!(g.next_round(&mut rng));
        let center = g.center.unwrap();
        assert!(g.set_hint(g.psychic(), "ヒント"));
        assert!(g.set_guess(center)); // +4 → 12点で目標到達
        g.settle(None).unwrap();
        assert!(g.finished);
        assert_eq!(g.winner, Some(Winner::A));
        // 上限ラウンド到達時は同点なら引き分け
        let mut g2 = game();
        let mut rng2 = StdRng::seed_from_u64(11);
        for _ in 0..MAX_ROUNDS {
            assert!(g2.next_round(&mut rng2));
        }
        assert!(!g2.next_round(&mut rng2));
        assert!(g2.finished);
        assert_eq!(g2.winner, Some(Winner::Draw));
    }

    #[test]
    fn team_of_prefers_a() {
        let g = GaugeGame::new(vec![1, 9], vec![9, 3, 4]).unwrap();
        assert_eq!(g.team_of(9), Some(Team::A));
        assert_eq!(g.team_of(3), Some(Team::B));
        assert_eq!(g.team_of(42), None);
    }
}
