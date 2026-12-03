//! よつば合わせの純ロジック（Discord 非依存）。元: core/game/yotsuba/yotsuba.py
//!
//! So Clover! 系の協力ワードゲーム:
//! - 各プレイヤーは単語カード1枚（単語4つが 上/右/下/左 に並んだもの）を受け取る。
//! - 隣り合う2語ずつ4ペア（右上/右下/左下/左上）について、共通ヒントを1語ずつ書く。
//! - 全員のカードを集めてシャッフルし、ダミーカード1枚を加える。
//! - ヒント盤ごとに、出題者以外の全員で「どのカードが・どの向きで」入るかを当てる。
//! - カードが合っていて向きも合っている単語の数がチームスコアになる。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::{HashMap, HashSet};

/// 単語バンク（Python版 WORDS から機械抽出。全て自作）。
pub const WORDS: &[&str] = &[
    "りんご",
    "バナナ",
    "みかん",
    "ぶどう",
    "もも",
    "すいか",
    "メロン",
    "いちご",
    "レモン",
    "さくらんぼ",
    "ねこ",
    "いぬ",
    "うさぎ",
    "パンダ",
    "ペンギン",
    "ライオン",
    "ぞう",
    "きりん",
    "さる",
    "くま",
    "とり",
    "さかな",
    "かめ",
    "へび",
    "かえる",
    "ちょう",
    "とんぼ",
    "あり",
    "はち",
    "いるか",
    "がっこう",
    "びょういん",
    "えき",
    "くうこう",
    "としょかん",
    "こうえん",
    "うみ",
    "やま",
    "かわ",
    "もり",
    "たいよう",
    "つき",
    "ほし",
    "ゆき",
    "あめ",
    "そら",
    "かぜ",
    "なみ",
    "ひかり",
    "ゆめ",
    "ピアノ",
    "ギター",
    "たいこ",
    "フルート",
    "バイオリン",
    "トランペット",
    "ハーモニカ",
    "タンバリン",
    "オルガン",
    "木琴",
    "サッカー",
    "野球",
    "テニス",
    "水泳",
    "スキー",
    "ボクシング",
    "柔道",
    "剣道",
    "マラソン",
    "卓球",
    "カレー",
    "ラーメン",
    "すし",
    "ピザ",
    "ハンバーガー",
    "パンケーキ",
    "プリン",
    "アイス",
    "チョコ",
    "クッキー",
    "コーヒー",
    "お茶",
    "ジュース",
    "ミルク",
    "ワイン",
    "ビール",
    "スープ",
    "みそ汁",
    "サラダ",
    "オムライス",
    "傘",
    "時計",
    "眼鏡",
    "帽子",
    "靴",
    "鞄",
    "鍵",
    "本",
    "鉛筆",
    "消しゴム",
    "車",
    "電車",
    "飛行機",
    "船",
    "自転車",
    "バス",
    "バイク",
    "ロケット",
    "気球",
    "ヘリコプター",
    "春",
    "夏",
    "秋",
    "冬",
    "朝",
    "夜",
    "歌",
    "映画",
    "写真",
    "手紙",
    "医者",
    "先生",
    "警察",
    "消防士",
    "料理人",
    "歌手",
    "画家",
    "農家",
    "漁師",
    "大工",
    "東京",
    "大阪",
    "京都",
    "北海道",
    "沖縄",
    "富士山",
    "桜",
    "紅葉",
    "雪だるま",
    "花火",
    "誕生日",
    "結婚",
    "卒業",
    "旅行",
    "祭り",
    "運動会",
    "試験",
    "仕事",
    "休日",
    "約束",
    "笑顔",
    "涙",
    "怒り",
    "驚き",
    "眠気",
    "空腹",
    "勇気",
    "優しさ",
    "秘密",
    "宝物",
    "温泉",
    "神社",
    "城",
    "橋",
    "塔",
    "島",
    "砂浜",
    "洞窟",
    "滝",
    "湖",
    "漫画",
    "小説",
    "新聞",
    "辞書",
    "日記",
    "地図",
    "切手",
    "絵はがき",
    "カレンダー",
    "ノート",
    "冷蔵庫",
    "洗濯機",
    "掃除機",
    "テレビ",
    "電話",
    "パソコン",
    "カメラ",
    "エアコン",
    "扇風機",
    "ストーブ",
    "薔薇",
    "向日葵",
    "桜の花",
    "チューリップ",
    "タンポポ",
    "朝顔",
    "菊",
    "梅",
    "竹",
    "松",
];

pub const EDGES: [&str; 4] = ["上", "右", "下", "左"];
pub const PAIRS: [(usize, usize); 4] = [(0, 1), (1, 2), (2, 3), (3, 0)];
pub const PAIR_NAMES: [&str; 4] = ["右上", "右下", "左下", "左上"];
pub const ROTATION_LABELS: [&str; 4] = ["そのまま", "右へ90°", "180°", "左へ90°"];

/// カードを rotation（時計回りの90°単位）回して置いたときの、辺ごとの単語。
///
/// 元の向きで辺 j にあった単語は、辺 (j + rotation) % 4 に移る。
pub fn placed_words(card_words: &[String; 4], rotation: i32) -> [String; 4] {
    std::array::from_fn(|i| card_words[(i as i32 - rotation).rem_euclid(4) as usize].clone())
}

/// `place` の戻り値（Python版の dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceResult {
    pub owner: u64,
    pub card_index: usize,
    pub rotation: i32,
    pub score: usize,
    pub card_owner: Option<u64>,
}

/// boards: {出題者uid: 単語×4}。pool は (持ち主uid or None, 単語×4) の列。
pub struct YotsubaGame {
    pub players: Vec<u64>,
    pub boards: HashMap<u64, [String; 4]>,
    pub hints: HashMap<u64, Vec<String>>,
    pub pool: Vec<(Option<u64>, [String; 4])>,
    /// 配置済みの pool 添字。
    pub used: HashSet<usize>,
    /// 出題者uid -> (pool添字, 回転)。
    pub placements: HashMap<u64, (usize, i32)>,
    pub solve_order: Vec<u64>,
    pub solve_index: usize,
}

impl YotsubaGame {
    pub fn new<R: Rng>(
        players: &[u64],
        boards: &HashMap<u64, [String; 4]>,
        dummy_words: [String; 4],
        rng: &mut R,
    ) -> Result<Self, String> {
        if players.len() < 3 {
            return Err("3人以上必要です".to_string());
        }
        let players = players.to_vec();
        let boards: HashMap<u64, [String; 4]> = players
            .iter()
            .map(|uid| (*uid, boards[uid].clone()))
            .collect();
        let mut pool: Vec<(Option<u64>, [String; 4])> = players
            .iter()
            .map(|uid| (Some(*uid), boards[uid].clone()))
            .collect();
        pool.push((None, dummy_words));
        pool.shuffle(rng);
        let mut solve_order = players.clone();
        solve_order.shuffle(rng);
        Ok(Self {
            players,
            boards,
            hints: HashMap::new(),
            pool,
            used: HashSet::new(),
            placements: HashMap::new(),
            solve_order,
            solve_index: 0,
        })
    }

    pub fn submit_hints(&mut self, user_id: u64, hints: &[String]) -> bool {
        if !self.boards.contains_key(&user_id) || self.hints.contains_key(&user_id) {
            return false;
        }
        let cleaned: Vec<String> = hints.iter().map(|h| h.trim().to_string()).collect();
        if cleaned.len() != 4 || cleaned.iter().any(|h| h.is_empty()) {
            return false;
        }
        if cleaned
            .iter()
            .any(|h| h.chars().any(|ch| ch.is_whitespace()))
        {
            return false;
        }
        self.hints.insert(user_id, cleaned);
        true
    }

    pub fn all_hints_in(&self) -> bool {
        self.hints.len() == self.players.len()
    }

    pub fn current_board_owner(&self) -> Option<u64> {
        self.solve_order.get(self.solve_index).cloned()
    }

    pub fn finished(&self) -> bool {
        self.current_board_owner().is_none()
    }

    pub fn available_cards(&self) -> Vec<usize> {
        (0..self.pool.len())
            .filter(|i| !self.used.contains(i))
            .collect()
    }

    /// 現在のヒント盤にカードを配置する。出題者本人は配置できない。
    pub fn place(
        &mut self,
        solver_id: u64,
        card_index: usize,
        rotation: i32,
    ) -> Option<PlaceResult> {
        let owner = self.current_board_owner()?;
        if solver_id == owner || !self.players.contains(&solver_id) {
            return None;
        }
        if !self.available_cards().contains(&card_index) || !(0..=3).contains(&rotation) {
            return None;
        }
        self.used.insert(card_index);
        self.placements.insert(owner, (card_index, rotation));
        let score = self.score_board(owner);
        self.solve_index += 1;
        Some(PlaceResult {
            owner,
            card_index,
            rotation,
            score,
            card_owner: self.pool[card_index].0,
        })
    }

    /// 時間切れ等で現在の盤を配置なしで終える。
    pub fn skip_board(&mut self) {
        if self.current_board_owner().is_some() {
            self.solve_index += 1;
        }
    }

    /// その盤の得点（正しい位置に来た単語の数 0〜4）。
    pub fn score_board(&self, owner: u64) -> usize {
        let Some(&(card_index, rotation)) = self.placements.get(&owner) else {
            return 0;
        };
        let (card_owner, card_words) = &self.pool[card_index];
        if *card_owner != Some(owner) {
            return 0;
        }
        let placed = placed_words(card_words, rotation);
        (0..4)
            .filter(|&i| placed[i] == self.boards[&owner][i])
            .count()
    }

    pub fn total_score(&self) -> usize {
        self.players.iter().map(|uid| self.score_board(*uid)).sum()
    }

    pub fn max_score(&self) -> usize {
        4 * self.players.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn words(a: &str, b: &str, c: &str, d: &str) -> [String; 4] {
        [a.into(), b.into(), c.into(), d.into()]
    }

    fn game() -> YotsubaGame {
        let mut rng = StdRng::seed_from_u64(42);
        let boards: HashMap<u64, [String; 4]> = [
            (1, words("a", "b", "c", "d")),
            (2, words("e", "f", "g", "h")),
            (3, words("i", "j", "k", "l")),
        ]
        .into_iter()
        .collect();
        YotsubaGame::new(&[1, 2, 3], &boards, words("m", "n", "o", "p"), &mut rng).unwrap()
    }

    #[test]
    fn words_bank_size() {
        assert_eq!(WORDS.len(), 200);
        assert_eq!(WORDS[0], "りんご");
        assert_eq!(WORDS[199], "松");
    }

    #[test]
    fn placed_words_rotation() {
        let card = words("上", "右", "下", "左");
        assert_eq!(placed_words(&card, 0), card);
        // 90°時計回り: 元の左(辺3)が上(辺0)へ
        assert_eq!(placed_words(&card, 1), words("左", "上", "右", "下"));
        assert_eq!(placed_words(&card, 2), words("下", "左", "上", "右"));
        assert_eq!(placed_words(&card, 3), words("右", "下", "左", "上"));
        assert_eq!(placed_words(&card, 4), card);
        assert_eq!(placed_words(&card, -1), words("右", "下", "左", "上"));
    }

    #[test]
    fn new_requires_three_players_and_pool_has_dummy() {
        let mut rng = StdRng::seed_from_u64(1);
        let boards: HashMap<u64, [String; 4]> = [
            (1, words("a", "b", "c", "d")),
            (2, words("e", "f", "g", "h")),
        ]
        .into_iter()
        .collect();
        assert!(YotsubaGame::new(&[1, 2], &boards, words("m", "n", "o", "p"), &mut rng).is_err());
        let g = game();
        assert_eq!(g.pool.len(), 4);
        assert_eq!(g.pool.iter().filter(|(o, _)| o.is_none()).count(), 1);
    }

    #[test]
    fn hints_validation() {
        let mut g = game();
        assert!(g.submit_hints(1, &["w".into(), "x".into(), "y".into(), "z".into()]));
        assert!(!g.submit_hints(1, &["a".into(), "b".into(), "c".into(), "d".into()])); // 二重
        assert!(!g.submit_hints(2, &["a b".into(), "c".into(), "d".into(), "e".into()])); // 空白
        assert!(!g.submit_hints(2, &["a".into(), "b".into(), "c".into()])); // 個数
        assert!(!g.submit_hints(99, &["a".into(), "b".into(), "c".into(), "d".into()]));
        assert!(!g.all_hints_in());
    }

    #[test]
    fn perfect_and_wrong_placement_scores() {
        let mut g = game();
        // 全盤を正解で置く: 各盤について持ち主のカードを回転0で配置
        while let Some(owner) = g.current_board_owner() {
            let idx = g.pool.iter().position(|(o, _)| *o == Some(owner)).unwrap();
            let solver = *g.players.iter().find(|uid| **uid != owner).unwrap();
            let r = g.place(solver, idx, 0).unwrap();
            assert_eq!(r.score, 4);
            assert_eq!(r.card_owner, Some(owner));
        }
        assert!(g.finished());
        assert_eq!(g.total_score(), 12);
        assert_eq!(g.max_score(), 12);
    }

    #[test]
    fn owner_cannot_place_and_dummy_scores_zero() {
        let mut g = game();
        let owner = g.current_board_owner().unwrap();
        let dummy_idx = g.pool.iter().position(|(o, _)| o.is_none()).unwrap();
        assert!(g.place(owner, dummy_idx, 0).is_none()); // 出題者本人は置けない
        let solver = *g.players.iter().find(|uid| **uid != owner).unwrap();
        let r = g.place(solver, dummy_idx, 0).unwrap();
        assert_eq!(r.score, 0);
        assert_eq!(r.card_owner, None);
        assert_eq!(g.score_board(owner), 0);
        // 同じカードは再利用できない
        let owner2 = g.current_board_owner().unwrap();
        let solver2 = *g.players.iter().find(|uid| **uid != owner2).unwrap();
        assert!(g.place(solver2, dummy_idx, 0).is_none());
    }

    #[test]
    fn rotated_correct_card_partial_score() {
        let mut g = game();
        let owner = g.current_board_owner().unwrap();
        let idx = g.pool.iter().position(|(o, _)| *o == Some(owner)).unwrap();
        let solver = *g.players.iter().find(|uid| **uid != owner).unwrap();
        // 180°回転では4語とも位置がずれる（a,b,c,d → c,d,a,b）
        let r = g.place(solver, idx, 2).unwrap();
        assert_eq!(r.score, 0);
        g.skip_board();
        g.skip_board();
        assert!(g.finished());
    }
}
