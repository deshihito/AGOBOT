//! 爆弾処理班の純ロジック（Discord 非依存）。元: core/game/wirecut/wirecut.py
//!
//! Bomb Busters 系の協力推理ゲーム:
//! - 数字ワイヤー（1〜12・各4枚）と赤ワイヤー（爆弾）を全員に配る。
//!   各自のラックは数字が小さい順に並ぶ（赤ワイヤーの位置だけは分からない）。
//! - 手番の人は、他人のタイル1枚について「○番だ」と宣言し、自分の同じ数字の
//!   タイルと対でカットする。当たれば両方カット、外せばミス（ヒューズ減）。
//! - 情報トークン（1人2個）を使うと、他人のタイル1枚の偶奇（または赤）を公開できる。
//! - 赤ワイヤーを宣言で触るか、ヒューズが尽きたら失敗。
//!   数字ワイヤーを全部カットできれば成功。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::{BTreeSet, HashMap, HashSet};

pub const NUMBERS: [i32; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
pub const COPIES: usize = 4;
/// 赤ワイヤーの内部表現（数字タイルは 1〜12）。
pub const RED: i32 = 0;
pub const MAX_MISS: i32 = 4;
pub const INFO_TOKENS: i32 = 2;

/// 1マス分の公開メモ（Python版 notes の dict に対応）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Note {
    /// "even" / "odd" / "red"。
    pub parity: Option<&'static str>,
    /// 「その数字ではない」ことが判明した数字。
    pub not: BTreeSet<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclareKind {
    Cut,
    Miss,
    Bomb,
}

/// `declare` の戻り値（Python版の dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclareResult {
    pub result: DeclareKind,
    pub target: u64,
    pub pos: usize,
    /// result == Cut のときのペア相手。
    pub partner: Option<u64>,
    pub own_pos: Option<usize>,
    pub number: Option<i32>,
    /// result == Miss のときの実際のタイル。
    pub actual: Option<i32>,
}

/// `use_info` の戻り値（Python版の dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoResult {
    pub target: u64,
    pub pos: usize,
    /// "even" / "odd" / "red"。
    pub parity: &'static str,
}

pub struct WireCutGame {
    pub players: Vec<u64>,
    pub max_miss: i32,
    pub racks: HashMap<u64, Vec<i32>>,
    /// (持ち主, 位置) カット済み。
    pub cut: HashSet<(u64, usize)>,
    /// (持ち主, 位置) -> 公開メモ。
    pub notes: HashMap<(u64, usize), Note>,
    pub info_left: HashMap<u64, i32>,
    pub misses: i32,
    pub turn_index: usize,
    pub failed: bool,
    pub cleared: bool,
}

impl WireCutGame {
    pub fn new<R: Rng>(players: &[u64], rng: &mut R) -> Result<Self, String> {
        Self::with_options(players, rng, None, MAX_MISS)
    }

    pub fn with_options<R: Rng>(
        players: &[u64],
        rng: &mut R,
        red_count: Option<usize>,
        max_miss: i32,
    ) -> Result<Self, String> {
        if players.len() < 2 {
            return Err("2人以上必要です".to_string());
        }
        let players = players.to_vec();
        let reds = red_count.unwrap_or(players.len());
        let mut tiles: Vec<i32> = NUMBERS
            .iter()
            .flat_map(|&n| std::iter::repeat_n(n, COPIES))
            .collect();
        tiles.extend(std::iter::repeat_n(RED, reds));
        tiles.shuffle(rng);
        let mut racks: HashMap<u64, Vec<i32>> =
            players.iter().map(|&uid| (uid, Vec::new())).collect();
        for (i, tile) in tiles.iter().enumerate() {
            racks
                .get_mut(&players[i % players.len()])
                .unwrap()
                .push(*tile);
        }
        for uid in &players {
            let rack = racks.get(uid).unwrap().clone();
            let sorted = Self::sort_rack(&rack, rng);
            racks.insert(*uid, sorted);
        }
        Ok(Self {
            info_left: players.iter().map(|&uid| (uid, INFO_TOKENS)).collect(),
            players,
            max_miss,
            racks,
            cut: HashSet::new(),
            notes: HashMap::new(),
            misses: 0,
            turn_index: 0,
            failed: false,
            cleared: false,
        })
    }

    /// 数字タイルは昇順に並べ、赤ワイヤーはランダムな位置に差し込む。
    fn sort_rack<R: Rng>(rack: &[i32], rng: &mut R) -> Vec<i32> {
        let mut out: Vec<i32> = rack.iter().filter(|&&t| t != RED).cloned().collect();
        out.sort_unstable();
        for _ in 0..rack.iter().filter(|&&t| t == RED).count() {
            let pos = rng.gen_range(0..=out.len());
            out.insert(pos, RED);
        }
        out
    }

    pub fn current(&self) -> u64 {
        self.players[self.turn_index % self.players.len()]
    }

    pub fn finished(&self) -> bool {
        self.failed || self.cleared
    }

    pub fn rack(&self, user_id: u64) -> &[i32] {
        &self.racks[&user_id]
    }

    pub fn is_cut(&self, user_id: u64, pos: usize) -> bool {
        self.cut.contains(&(user_id, pos))
    }

    pub fn remaining_numbers(&self) -> usize {
        let mut total = 0;
        for uid in &self.players {
            for (i, tile) in self.racks[uid].iter().enumerate() {
                if *tile != RED && !self.is_cut(*uid, i) {
                    total += 1;
                }
            }
        }
        total
    }

    /// 宣言（未カットの数字タイル所持）か情報トークンのどちらかが使えるか。
    pub fn can_act(&self, user_id: u64) -> bool {
        if self.info_left.get(&user_id).copied().unwrap_or(0) > 0 {
            return true;
        }
        match self.racks.get(&user_id) {
            Some(rack) => rack
                .iter()
                .enumerate()
                .any(|(i, &tile)| tile != RED && !self.is_cut(user_id, i)),
            None => false,
        }
    }

    fn advance_turn(&mut self) {
        for _ in 0..self.players.len() {
            self.turn_index = (self.turn_index + 1) % self.players.len();
            if self.can_act(self.current()) {
                return;
            }
        }
    }

    /// number のペア相手（未カットの同数タイル）を探す。
    ///
    /// 宣言者のラックを優先し、次に他のプレイヤー（対象本人の別の位置を含む）
    /// を探す。残り2枚が同じラックに寄っていても詰まらないための AGO 適応。
    pub fn find_partner(
        &self,
        target_id: u64,
        pos: usize,
        number: i32,
        prefer: u64,
    ) -> Option<(u64, usize)> {
        let mut order = vec![prefer];
        order.extend(self.players.iter().filter(|&&uid| uid != prefer));
        for uid in order {
            for (i, &t) in self.racks[&uid].iter().enumerate() {
                if t == number && !self.is_cut(uid, i) && !(uid == target_id && i == pos) {
                    return Some((uid, i));
                }
            }
        }
        None
    }

    /// 他人のタイル pos が number だと宣言し、同数タイルと対で切る。
    /// 不正な宣言は None。
    pub fn declare(
        &mut self,
        user_id: u64,
        target_id: u64,
        pos: usize,
        number: i32,
    ) -> Option<DeclareResult> {
        if self.finished() || user_id != self.current() {
            return None;
        }
        if !self.racks.contains_key(&target_id) || pos >= self.racks[&target_id].len() {
            return None;
        }
        if self.is_cut(target_id, pos) || !NUMBERS.contains(&number) {
            return None;
        }
        let partner = self.find_partner(target_id, pos, number, user_id)?;
        let tile = self.racks[&target_id][pos];
        if tile == RED {
            self.failed = true;
            return Some(DeclareResult {
                result: DeclareKind::Bomb,
                target: target_id,
                pos,
                partner: None,
                own_pos: None,
                number: None,
                actual: None,
            });
        }
        if tile == number {
            let (partner_uid, partner_pos) = partner;
            self.cut.insert((target_id, pos));
            self.cut.insert((partner_uid, partner_pos));
            if self.remaining_numbers() == 0 {
                self.cleared = true;
            } else {
                self.advance_turn();
            }
            return Some(DeclareResult {
                result: DeclareKind::Cut,
                target: target_id,
                pos,
                partner: Some(partner_uid),
                own_pos: Some(partner_pos),
                number: Some(number),
                actual: None,
            });
        }
        // 外れ: その位置が「その数字ではない」ことが公開情報になる
        self.misses += 1;
        self.notes
            .entry((target_id, pos))
            .or_default()
            .not
            .insert(number);
        if self.misses >= self.max_miss {
            self.failed = true;
        } else {
            self.advance_turn();
        }
        Some(DeclareResult {
            result: DeclareKind::Miss,
            target: target_id,
            pos,
            partner: None,
            own_pos: None,
            number: Some(number),
            actual: Some(tile),
        })
    }

    /// 情報トークンを使い、他人のタイル1枚の偶奇（赤ならその旨）を公開する。
    pub fn use_info(&mut self, user_id: u64, target_id: u64, pos: usize) -> Option<InfoResult> {
        if self.finished() || user_id != self.current() || target_id == user_id {
            return None;
        }
        if self.info_left.get(&user_id).copied().unwrap_or(0) <= 0 {
            return None;
        }
        if !self.racks.contains_key(&target_id) || pos >= self.racks[&target_id].len() {
            return None;
        }
        if self.is_cut(target_id, pos) {
            return None;
        }
        if self
            .notes
            .get(&(target_id, pos))
            .map(|n| n.parity.is_some())
            .unwrap_or(false)
        {
            return None;
        }
        *self.info_left.get_mut(&user_id).unwrap() -= 1;
        let tile = self.racks[&target_id][pos];
        let parity = if tile == RED {
            "red"
        } else if tile % 2 == 0 {
            "even"
        } else {
            "odd"
        };
        self.notes.entry((target_id, pos)).or_default().parity = Some(parity);
        self.advance_turn();
        Some(InfoResult {
            target: target_id,
            pos,
            parity,
        })
    }

    /// 他人から見えるラック表示（位置ごとの公開情報だけ）。
    pub fn public_rack(&self, user_id: u64) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0..self.racks[&user_id].len() {
            if self.is_cut(user_id, i) {
                out.push("済".to_string());
                continue;
            }
            let note = self.notes.get(&(user_id, i));
            let mut marks: Vec<String> = Vec::new();
            match note.and_then(|n| n.parity) {
                Some("red") => marks.push("赤".to_string()),
                Some("even") => marks.push("偶".to_string()),
                Some("odd") => marks.push("奇".to_string()),
                _ => {}
            }
            if let Some(note) = note {
                if !note.not.is_empty() {
                    let list: Vec<String> = note.not.iter().map(|n| n.to_string()).collect();
                    marks.push(format!("≠{}", list.join("/")));
                }
            }
            out.push(if marks.is_empty() {
                "?".to_string()
            } else {
                marks.join("・")
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    /// 決定的なラックでゲームを組み立てる（配布を手動で差し替える）。
    fn game_with_racks(racks: &[(u64, Vec<i32>)]) -> WireCutGame {
        let players: Vec<u64> = racks.iter().map(|(uid, _)| *uid).collect();
        WireCutGame {
            info_left: players.iter().map(|&uid| (uid, INFO_TOKENS)).collect(),
            players,
            max_miss: MAX_MISS,
            racks: racks.iter().cloned().collect(),
            cut: HashSet::new(),
            notes: HashMap::new(),
            misses: 0,
            turn_index: 0,
            failed: false,
            cleared: false,
        }
    }

    #[test]
    fn new_deals_all_tiles_sorted_except_red() {
        let mut rng = StdRng::seed_from_u64(42);
        let g = WireCutGame::new(&[1, 2, 3], &mut rng).unwrap();
        let total: usize = g.players.iter().map(|uid| g.rack(*uid).len()).sum();
        assert_eq!(total, 12 * COPIES + 3); // 数字48枚 + 赤3枚（人数分）
        assert_eq!(g.remaining_numbers(), 48);
        for uid in [1, 2, 3] {
            let numbers: Vec<i32> = g.rack(uid).iter().filter(|&&t| t != RED).cloned().collect();
            let mut sorted = numbers.clone();
            sorted.sort_unstable();
            assert_eq!(numbers, sorted);
        }
        assert!(WireCutGame::new(&[1], &mut rng).is_err());
    }

    #[test]
    fn declare_cut_pairs_and_advances() {
        // プレイヤー1: [3,5] / プレイヤー2: [3,7]。1が2の3を宣言 → ペアカット。
        let mut g = game_with_racks(&[(1, vec![3, 5]), (2, vec![3, 7])]);
        let r = g.declare(1, 2, 0, 3).unwrap();
        assert_eq!(r.result, DeclareKind::Cut);
        assert_eq!(r.partner, Some(1));
        assert_eq!(r.own_pos, Some(0));
        assert!(g.is_cut(2, 0));
        assert!(g.is_cut(1, 0));
        assert_eq!(g.remaining_numbers(), 2);
        assert_eq!(g.current(), 2); // 手番が進む
    }

    #[test]
    fn declare_miss_records_note_and_fuse() {
        let mut g = game_with_racks(&[(1, vec![3, 5]), (2, vec![4, 7])]);
        // 2の位置0は4。5だと宣言して外す（ペアは自分の5）。
        let r = g.declare(1, 2, 0, 5).unwrap();
        assert_eq!(r.result, DeclareKind::Miss);
        assert_eq!(r.actual, Some(4));
        assert_eq!(g.misses, 1);
        assert!(g.notes[&(2, 0)].not.contains(&5));
        assert_eq!(g.public_rack(2)[0], "≠5");
        // ミスを重ねると max_miss で失敗
        let mut g2 = game_with_racks(&[(1, vec![3, 5]), (2, vec![4, 7])]);
        g2.max_miss = 1;
        g2.declare(1, 2, 0, 5).unwrap();
        assert!(g2.failed);
        assert!(g2.finished());
    }

    #[test]
    fn declare_bomb_fails_immediately() {
        let mut g = game_with_racks(&[(1, vec![3, 5]), (2, vec![RED, 7])]);
        let r = g.declare(1, 2, 0, 3).unwrap();
        assert_eq!(r.result, DeclareKind::Bomb);
        assert!(g.failed);
    }

    #[test]
    fn declare_requires_partner_and_turn() {
        let mut g = game_with_racks(&[(1, vec![3, 5]), (2, vec![4, 7])]);
        // 手番でない
        assert!(g.declare(2, 1, 0, 3).is_none());
        // ペア（同数タイル）が場に無い数字は宣言できない
        assert!(g.declare(1, 2, 0, 9).is_none());
        // 範囲外の数字
        assert!(g.declare(1, 2, 0, 13).is_none());
    }

    #[test]
    fn use_info_reveals_parity_and_consumes_token() {
        let mut g = game_with_racks(&[(1, vec![3, 5]), (2, vec![4, RED])]);
        let r = g.use_info(1, 2, 0).unwrap();
        assert_eq!(r.parity, "even");
        assert_eq!(g.info_left[&1], 1);
        assert_eq!(g.public_rack(2)[0], "偶");
        // 同じマスには二度使えない（手番は2に移っているので1は使えない）
        assert!(g.use_info(1, 2, 1).is_none());
        let r2 = g.use_info(2, 1, 0).unwrap();
        assert_eq!(r2.parity, "odd");
        // 赤のマス
        let mut g2 = game_with_racks(&[(1, vec![3]), (2, vec![RED])]);
        assert_eq!(g2.use_info(1, 2, 0).unwrap().parity, "red");
        // 自分には使えない
        let mut g3 = game_with_racks(&[(1, vec![3]), (2, vec![4])]);
        assert!(g3.use_info(1, 1, 0).is_none());
    }

    #[test]
    fn clearing_all_numbers_wins() {
        let mut g = game_with_racks(&[(1, vec![3]), (2, vec![3])]);
        let r = g.declare(1, 2, 0, 3).unwrap();
        assert_eq!(r.result, DeclareKind::Cut);
        assert!(g.cleared);
        assert!(g.finished());
        assert_eq!(g.remaining_numbers(), 0);
    }
}
