//! 「たとえナンバー」（ito 系の協力ゲーム）の純ロジックとテーマバンク。元: core/game/ito/ito.py
//!
//! ルール（AGO版・v1簡略化）:
//! - 各自が 1〜100 の数字を1枚だけ本人限定で受け取る。
//! - テーマに沿って数字の大きさを言葉で例え合い、話し合って小さいと思う人から
//!   出す。全員が昇順に出せたら成功。
//! - 原典の複数枚配布・ライフ制は v1 では入れず、1人1枚・テーマ3本の成績制。
//!
//! テーマは全て自作（Python版のバンクをそのまま移植）。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

pub const THEMES: &[&str] = &[
    "強い武器",
    "弱い武器",
    "人気のある食べ物",
    "人気のない食べ物",
    "高い建物",
    "小さい生き物",
    "大きい生き物",
    "速い乗り物",
    "遅い乗り物",
    "怖いもの",
    "かわいいもの",
    "重いもの",
    "軽いもの",
    "暑い場所",
    "寒い場所",
    "うるさい音",
    "静かな場所",
    "甘い食べ物",
    "辛い食べ物",
    "苦い食べ物",
    "すっぱい食べ物",
    "やわらかいもの",
    "かたいもの",
    "長いもの",
    "短いもの",
    "遠い場所",
    "近い場所",
    "明るいもの",
    "暗いもの",
    "新しいもの",
    "古いもの",
    "便利な道具",
    "役に立たない道具",
    "かっこいい職業",
    "大変な職業",
    "楽しい行事",
    "眠くなる場面",
    "うれしい言葉",
    "悲しい言葉",
    "強い動物",
    "弱い動物",
    "賢い行動",
    "危ない行動",
    "冷たい飲み物",
    "温かい飲み物",
    "丸いもの",
    "四角いもの",
    "鋭いもの",
    "なめらかなもの",
    "重そうな荷物",
    "高そうな宝石",
    "安そうな日用品",
    "人気のスポーツ",
    "過酷なスポーツ",
    "静かなスポーツ",
    "大きな音の楽器",
    "小さな音の楽器",
    "難しい勉強",
    "簡単な作業",
    "長い映画",
    "短い動画",
    "強い匂い",
    "弱い匂い",
    "滑りやすい場所",
    "歩きにくい道",
    "高い山",
    "深い海",
    "広い場所",
    "狭い場所",
    "賑やかな場所",
    "寂しい場所",
    "重い責任",
    "軽い約束",
    "速い動物",
    "遅い動物",
    "強いキャラクター",
    "弱いキャラクター",
    "人気の色",
    "渋い色",
    "熱い食べ物",
    "冷たい食べ物",
    "大きな買い物",
    "小さな買い物",
    "難しいゲーム",
    "簡単なゲーム",
    "強い風",
    "弱い風",
    "大きな波",
    "小さな波",
    "重い扉",
    "軽い扉",
    "長い髪",
    "短い髪",
    "高い声",
    "低い声",
    "強い光",
    "弱い光",
    "人気の観光地",
    "穴場の観光地",
    "重い本",
    "軽い本",
    "難しい言葉",
    "簡単な言葉",
    "強いチーム",
    "弱いチーム",
    "大きな家",
    "小さな家",
    "速い電車",
    "遅い電車",
];

pub const ROUNDS_DEFAULT: usize = 3;

/// テーマごとに数字を配り直し、出された順の成否を判定する。
#[derive(Debug)]
pub struct ItoSession {
    pub players: Vec<u64>,
    pub themes: Vec<String>,
    /// 現在のラウンド番号（開始前は -1）
    pub round_index: i64,
    pub numbers: HashMap<u64, u8>,
    /// 出した順の user_id
    pub played: Vec<u64>,
    pub successes: u32,
}

impl ItoSession {
    pub fn new(players: &[u64], themes: &[String]) -> Result<Self, String> {
        if players.len() < 2 {
            return Err("2人以上必要です".to_string());
        }
        Ok(Self {
            players: players.to_vec(),
            themes: themes.to_vec(),
            round_index: -1,
            numbers: HashMap::new(),
            played: Vec::new(),
            successes: 0,
        })
    }

    /// 現在のテーマ（ラウンド開始前・終了後は None。Python版は添字アクセス）。
    pub fn theme(&self) -> Option<&str> {
        if self.round_index < 0 || self.finished() {
            return None;
        }
        self.themes
            .get(self.round_index as usize)
            .map(|s| s.as_str())
    }

    pub fn finished(&self) -> bool {
        self.round_index >= self.themes.len() as i64
    }

    pub fn round_done(&self) -> bool {
        self.played.len() >= self.players.len()
    }

    pub fn round_success(&self) -> bool {
        if !self.round_done() {
            return false;
        }
        let seq: Vec<u8> = self.played.iter().map(|uid| self.numbers[uid]).collect();
        let mut sorted = seq.clone();
        sorted.sort();
        seq == sorted
    }

    /// 次のラウンドへ進み、数字を配り直す。終了したら None。
    pub fn next_round<R: Rng>(&mut self, rng: &mut R) -> Option<String> {
        self.round_index += 1;
        self.played.clear();
        if self.finished() {
            return None;
        }
        let values: Vec<u8> = (1..=100u8)
            .collect::<Vec<_>>()
            .choose_multiple(rng, self.players.len())
            .cloned()
            .collect();
        self.numbers = self.players.iter().cloned().zip(values).collect();
        self.theme().map(|s| s.to_string())
    }

    /// カードを出す。受理したら true。
    pub fn play(&mut self, user_id: u64) -> bool {
        if self.finished() || self.round_done() {
            return false;
        }
        if !self.numbers.contains_key(&user_id) || self.played.contains(&user_id) {
            return false;
        }
        self.played.push(user_id);
        if self.round_done() && self.round_success() {
            self.successes += 1;
        }
        true
    }

    /// 出された順に (user_id, 数字) を返す（公開情報）。
    pub fn revealed(&self) -> Vec<(u64, u8)> {
        self.played
            .iter()
            .map(|&uid| (uid, self.numbers[&uid]))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(9)
    }

    fn session() -> ItoSession {
        ItoSession::new(&[1, 2, 3], &["テーマA".to_string(), "テーマB".to_string()]).unwrap()
    }

    #[test]
    fn themes_bank() {
        assert_eq!(THEMES.len(), 109);
        assert_eq!(THEMES[0], "強い武器");
        assert_eq!(ROUNDS_DEFAULT, 3);
    }

    #[test]
    fn needs_two_players() {
        assert!(ItoSession::new(&[1], &[]).is_err());
    }

    #[test]
    fn next_round_deals_unique_numbers() {
        let mut s = session();
        let mut r = rng();
        assert_eq!(s.next_round(&mut r).as_deref(), Some("テーマA"));
        assert_eq!(s.numbers.len(), 3);
        let mut vals: Vec<u8> = s.numbers.values().cloned().collect();
        for v in &vals {
            assert!((1..=100).contains(v));
        }
        vals.sort();
        vals.dedup();
        assert_eq!(vals.len(), 3, "numbers must be unique");
        assert!(!s.finished());
    }

    #[test]
    fn ascending_play_succeeds() {
        let mut s = session();
        let mut r = rng();
        s.next_round(&mut r);
        // 数字の小さい順に出す
        let mut order: Vec<(u64, u8)> = s.numbers.iter().map(|(&u, &n)| (u, n)).collect();
        order.sort_by_key(|&(_, n)| n);
        for (uid, _) in &order {
            assert!(s.play(*uid));
        }
        assert!(s.round_done());
        assert!(s.round_success());
        assert_eq!(s.successes, 1);
        assert_eq!(s.revealed(), order);
    }

    #[test]
    fn descending_play_fails() {
        let mut s = session();
        let mut r = rng();
        s.next_round(&mut r);
        let mut order: Vec<(u64, u8)> = s.numbers.iter().map(|(&u, &n)| (u, n)).collect();
        order.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        for (uid, _) in &order {
            assert!(s.play(*uid));
        }
        assert!(s.round_done());
        assert!(!s.round_success());
        assert_eq!(s.successes, 0);
    }

    #[test]
    fn play_rejections() {
        let mut s = session();
        let mut r = rng();
        s.next_round(&mut r);
        assert!(!s.play(999)); // 参加者以外
        let uid = s.players[0];
        assert!(s.play(uid));
        assert!(!s.play(uid)); // 二度出し不可
    }

    #[test]
    fn rounds_exhaustion() {
        let mut s = session();
        let mut r = rng();
        assert!(s.next_round(&mut r).is_some());
        assert!(s.next_round(&mut r).is_some());
        assert!(s.next_round(&mut r).is_none());
        assert!(s.finished());
        assert!(!s.play(1));
    }
}
