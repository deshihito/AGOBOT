//! 大富豪のルールと対局状態機械。元: core/game/daifugo/cog.py のルール・進行部分
//!
//! Discord 配線・カード画像・スナップショット復旧は対象外。
//! カード表記は原本どおり "S5"・"HK"・"JOKER"（S/H/D/C＋数字、ジョーカーは "JOKER"）。
//! ルール: 場と同じ枚数でより強い数字だけ出せる。4枚出しで革命。8切り（既定ON）で
//! 場を流して本人が続けてリード。スペ3返し（既定OFF）はジョーカー1枚の場に ♠3。
//! 終了ガード: Bot を除く人間全員が2回連続でパスしたら自動終了。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::{HashMap, HashSet};

pub const MIN_PLAYERS: usize = 3;
pub const MAX_PLAYERS: usize = 6;
/// Bot のプレイヤーID（負数）。原本 BOT_IDS。
pub const BOT_IDS: [i64; 2] = [-1, -2];
pub const JOKER: &str = "JOKER";
pub const SUITS: &str = "SHDC";
pub const ORDER: [&str; 13] = [
    "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A", "2",
];
/// 人間全員がこの回数だけ連続でパスしたら自動終了する（原本 AUTO_END_HUMAN_PASSES）
pub const AUTO_END_HUMAN_PASSES: u32 = 2;

/// 53枚のデッキ（スート順 SHDC × 3..2 ＋ ジョーカー）。原本 `make_deck()`。
pub fn make_deck() -> Vec<String> {
    let mut deck: Vec<String> = Vec::with_capacity(53);
    for s in SUITS.chars() {
        for r in ORDER {
            deck.push(format!("{s}{r}"));
        }
    }
    deck.push(JOKER.to_string());
    deck
}

/// カードの数字部分（ジョーカーは "JOKER"）。原本 `rank()`。
pub fn rank_of(card: &str) -> String {
    if card == JOKER {
        JOKER.to_string()
    } else {
        card[1..].to_string()
    }
}

/// 数字の強さ。ジョーカーは常に最強（100）。革命時は 3..2 の順が逆になる。原本 `strength()`。
pub fn strength(r: &str, revolution: bool) -> i64 {
    if r == JOKER {
        return 100;
    }
    let i = ORDER.iter().position(|&x| x == r).expect("valid rank") as i64;
    if revolution {
        ORDER.len() as i64 - 1 - i
    } else {
        i
    }
}

/// 手札を弱い順（強さ→カード文字列）に整列する。原本 `sort_hand()`。
pub fn sort_hand(hand: &[String]) -> Vec<String> {
    let mut out = hand.to_vec();
    out.sort_by(|a, b| {
        strength(&rank_of(a), false)
            .cmp(&strength(&rank_of(b), false))
            .then_with(|| a.cmp(b))
    });
    out
}

const SUIT_MARKS: [(&str, &str); 4] = [
    ("S", "スペード"),
    ("H", "ハート"),
    ("D", "ダイヤ"),
    ("C", "クラブ"),
];

/// 表示用ラベル（スート名＋数字）。原本 `card_label()`。
pub fn card_label(card: &str) -> String {
    if card == JOKER {
        return "ジョーカー".to_string();
    }
    let suit = &card[..1];
    let name = SUIT_MARKS
        .iter()
        .find(|(k, _)| *k == suit)
        .map(|(_, v)| *v)
        .unwrap_or(suit);
    format!("{name}{}", &card[1..])
}

/// 手の表示ラベル。原本 `label()`（パスは呼び出し側の概念なのでここでは手のみ）。
pub fn play_label(play: &[String]) -> String {
    play.iter()
        .map(|c| card_label(c))
        .collect::<Vec<_>>()
        .join(" ")
}

/// 出せる手（カード列）の一覧。弱い順。原本 `legal_plays()`。
///
/// table は場の手（なければ None）。ジョーカーは1枚出しだけ。
/// 生成は「数字グループごとに先頭から n 枚」という原本の方式をそのまま再現する
/// （例: 3 を H3・S3 と持つ場合、1枚出しの候補は H3 のみ。スペ3返しの判定も
/// この候補列に ("S3",) が含まれるかで決まる原本仕様どおり）。
pub fn legal_plays(
    hand: &[String],
    table: Option<&[String]>,
    revolution: bool,
    spade3: bool,
) -> Vec<Vec<String>> {
    // sort_hand 順に走査して数字グループを作る（挿入順を保持）
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for c in sort_hand(hand) {
        let r = rank_of(&c);
        if let Some((_, cards)) = groups.iter_mut().find(|(gr, _)| *gr == r) {
            cards.push(c);
        } else {
            groups.push((r, vec![c]));
        }
    }
    let mut plays: Vec<Vec<String>> = Vec::new();
    for (r, cards) in &groups {
        if r == JOKER {
            plays.push(cards[..1].to_vec());
        } else {
            for n in 1..=cards.len() {
                plays.push(cards[..n].to_vec());
            }
        }
    }
    if let Some(table) = table {
        let need = table.len();
        let top = strength(&rank_of(&table[0]), revolution);
        let mut legal: Vec<Vec<String>> = plays
            .iter()
            .filter(|p| p.len() == need && strength(&rank_of(&p[0]), revolution) > top)
            .cloned()
            .collect();
        // スペ3返し: ジョーカー1枚の場には ♠3 1枚だけ特別に出せる
        let s3: Vec<String> = vec!["S3".to_string()];
        if spade3
            && table == [JOKER.to_string()].as_slice()
            && plays.contains(&s3)
            && !legal.contains(&s3)
        {
            legal.push(s3);
        }
        plays = legal;
    }
    plays.sort_by(|a, b| {
        a.len()
            .cmp(&b.len())
            .then_with(|| {
                strength(&rank_of(&a[0]), revolution).cmp(&strength(&rank_of(&b[0]), revolution))
            })
            .then_with(|| a.cmp(b))
    });
    plays
}

/// 上がった順の身分。原本 `titles()`。
pub fn titles(n: usize) -> Vec<&'static str> {
    if n <= 1 {
        return vec!["大富豪"][..n].to_vec();
    }
    if n == 2 {
        return vec!["大富豪", "大貧民"];
    }
    if n == 3 {
        return vec!["大富豪", "平民", "大貧民"];
    }
    let mut out = vec!["大富豪", "富豪"];
    out.extend(std::iter::repeat_n("平民", n - 4));
    out.extend(["貧民", "大貧民"]);
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Recruit,
    Playing,
    Done,
}

/// 大富豪1対局の状態機械。原本 `DaifugoGame`。
/// players は参加順のID列（Bot は -1/-2）。表示名は Discord 側の責務。
pub struct DaifugoGame {
    pub channel_id: i64,
    pub guild_id: Option<i64>,
    pub host_id: i64,
    pub players: Vec<i64>,
    pub hands: HashMap<i64, Vec<String>>,
    pub finished: Vec<i64>,
    pub phase: Phase,
    pub turn: Option<i64>,
    pub table: Option<Vec<String>>,
    pub last_player: Option<i64>,
    pub passed: HashSet<i64>,
    pub revolution: bool,
    pub cleared: bool,
    pub eight_cut: bool,
    pub rule_eight_cut: bool,
    pub rule_spade3: bool,
    pub human_pass_streak: HashMap<i64, u32>,
    pub auto_ended: bool,
}

impl DaifugoGame {
    pub fn new(channel_id: i64, guild_id: Option<i64>, host_id: i64) -> Self {
        Self {
            channel_id,
            guild_id,
            host_id,
            players: Vec::new(),
            hands: HashMap::new(),
            finished: Vec::new(),
            phase: Phase::Recruit,
            turn: None,
            table: None,
            last_player: None,
            passed: HashSet::new(),
            revolution: false,
            cleared: false,
            eight_cut: false,
            rule_eight_cut: true,
            rule_spade3: false,
            human_pass_streak: HashMap::new(),
            auto_ended: false,
        }
    }

    pub fn is_bot(uid: i64) -> bool {
        BOT_IDS.contains(&uid)
    }

    /// 手札が残っているプレイヤー（参加順）。原本 `active`。
    pub fn active(&self) -> Vec<i64> {
        self.players
            .iter()
            .cloned()
            .filter(|u| self.hands.get(u).map(|h| !h.is_empty()).unwrap_or(false))
            .collect()
    }

    /// uid の次に手札が残っているプレイヤー。原本 `next_active()`。
    pub fn next_active(&self, uid: i64) -> Option<i64> {
        let order = &self.players;
        let i = order.iter().position(|&u| u == uid)?;
        for k in 1..=order.len() {
            let other = order[(i + k) % order.len()];
            if self
                .hands
                .get(&other)
                .map(|h| !h.is_empty())
                .unwrap_or(false)
            {
                return Some(other);
            }
        }
        None
    }

    /// 配札して開始する。ダイヤの3を持つ人から。原本 `start()`。
    pub fn start<R: Rng>(&mut self, rng: &mut R) {
        let mut deck = make_deck();
        deck.shuffle(rng);
        let ids = self.players.clone();
        self.hands = ids.iter().map(|&u| (u, Vec::new())).collect();
        for (i, c) in deck.into_iter().enumerate() {
            self.hands.get_mut(&ids[i % ids.len()]).unwrap().push(c);
        }
        for u in &ids {
            let sorted = sort_hand(&self.hands[u]);
            self.hands.insert(*u, sorted);
        }
        self.turn = ids
            .iter()
            .cloned()
            .find(|u| self.hands[u].contains(&"D3".to_string()));
        self.phase = Phase::Playing;
    }

    pub fn legal(&self, uid: i64) -> Vec<Vec<String>> {
        legal_plays(
            self.hands.get(&uid).cloned().unwrap_or_default().as_slice(),
            self.table.as_deref(),
            self.revolution,
            self.rule_spade3,
        )
    }

    /// 手札にあるカードで、出せる手と同じ数字・同じ枚数か。原本 `can_play()`。
    pub fn can_play(&self, uid: i64, cards: &[String]) -> bool {
        let mut hand = self.hands.get(&uid).cloned().unwrap_or_default();
        for c in cards {
            if let Some(pos) = hand.iter().position(|h| h == c) {
                hand.remove(pos);
            } else {
                return false;
            }
        }
        if cards.is_empty() {
            return false;
        }
        let r0 = rank_of(&cards[0]);
        if cards.iter().any(|c| rank_of(c) != r0) {
            return false;
        }
        self.legal(uid)
            .iter()
            .any(|p| p.len() == cards.len() && rank_of(&p[0]) == r0)
    }

    /// カードを出す。結果は "ok" / "revolution" / "invalid"。原本 `play()`。
    pub fn play(&mut self, uid: i64, cards: &[String]) -> &'static str {
        if self.phase != Phase::Playing || self.turn != Some(uid) || !self.can_play(uid, cards) {
            return "invalid";
        }
        for c in cards {
            let hand = self.hands.get_mut(&uid).unwrap();
            let pos = hand.iter().position(|h| h == c).unwrap();
            hand.remove(pos);
        }
        self.table = Some(cards.to_vec());
        self.last_player = Some(uid);
        self.passed = HashSet::new();
        let mut result = "ok";
        if cards.len() == 4 {
            self.revolution = !self.revolution;
            result = "revolution";
        }
        if self.hands[&uid].is_empty() {
            self.finished.push(uid);
        }
        self.eight_cut = self.rule_eight_cut && cards.iter().any(|c| rank_of(c) == "8");
        if !Self::is_bot(uid) {
            self.human_pass_streak.insert(uid, 0);
        }
        if self.eight_cut && self.phase == Phase::Playing {
            self.table = None;
            self.passed = HashSet::new();
            // 8切りは場を流して出した本人が続けてリードする。上がった場合だけ次の人へ。
            self.turn = if self.hands.get(&uid).map(|h| !h.is_empty()).unwrap_or(false) {
                Some(uid)
            } else {
                self.next_active(uid)
            };
            self.cleared = true;
        } else {
            self.advance(uid);
        }
        self.maybe_auto_end();
        result
    }

    /// パスする。場が空のときは不可。原本 `pass_turn()`。
    pub fn pass_turn(&mut self, uid: i64) -> bool {
        if self.phase != Phase::Playing || self.turn != Some(uid) || self.table.is_none() {
            return false;
        }
        self.passed.insert(uid);
        self.advance(uid);
        if !Self::is_bot(uid) {
            *self.human_pass_streak.entry(uid).or_insert(0) += 1;
        }
        self.maybe_auto_end();
        true
    }

    /// 終了ガード。原本 `_maybe_auto_end()`。
    fn maybe_auto_end(&mut self) {
        if self.phase != Phase::Playing || self.auto_ended {
            return;
        }
        let active = self.active();
        let humans: Vec<i64> = active
            .iter()
            .cloned()
            .filter(|&u| !Self::is_bot(u))
            .collect();
        if humans.is_empty() {
            return;
        }
        if !humans
            .iter()
            .all(|u| self.human_pass_streak.get(u).cloned().unwrap_or(0) >= AUTO_END_HUMAN_PASSES)
        {
            return;
        }
        let order = self.players.clone();
        let mut rest = active;
        rest.sort_by_key(|u| {
            (
                self.hands.get(u).map(|h| h.len()).unwrap_or(0),
                order.iter().position(|x| x == u).unwrap(),
            )
        });
        self.finished.extend(rest);
        self.auto_ended = true;
        self.phase = Phase::Done;
        self.turn = None;
    }

    /// 次の手番を決める。ほかの全員がパスしたら場を流す。原本 `_advance()`。
    fn advance(&mut self, uid: i64) {
        let active = self.active();
        if active.len() <= 1 {
            if let Some(&last) = active.first() {
                self.finished.push(last);
                self.hands.insert(last, Vec::new());
            }
            self.phase = Phase::Done;
            self.turn = None;
            return;
        }
        let others: Vec<i64> = active
            .iter()
            .cloned()
            .filter(|&u| Some(u) != self.last_player)
            .collect();
        if self.table.is_some() && others.iter().all(|u| self.passed.contains(u)) {
            self.table = None;
            self.passed = HashSet::new();
            let lead = self.last_player.unwrap();
            self.turn = if self
                .hands
                .get(&lead)
                .map(|h| !h.is_empty())
                .unwrap_or(false)
            {
                Some(lead)
            } else {
                self.next_active(lead)
            };
            self.cleared = true;
            return;
        }
        self.cleared = false;
        self.turn = self.next_active(uid);
    }

    /// (プレイヤー, 身分) の結果列。原本 `results()`。
    pub fn results(&self) -> Vec<(i64, &'static str)> {
        self.finished
            .iter()
            .cloned()
            .zip(titles(self.finished.len()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn cards(s: &str) -> Vec<String> {
        s.split_whitespace().map(|x| x.to_string()).collect()
    }

    fn plays(
        hand: &[String],
        table: Option<&[String]>,
        rev: bool,
        spade3: bool,
    ) -> Vec<Vec<String>> {
        legal_plays(hand, table, rev, spade3)
    }

    // 期待値は Python 原本 (core/game/daifugo/cog.py) を実行して取得したオラクル。
    #[test]
    fn strength_and_titles_oracle() {
        assert_eq!(strength("3", false), 0);
        assert_eq!(strength("A", false), 11);
        assert_eq!(strength("2", false), 12);
        assert_eq!(strength("JOKER", false), 100);
        assert_eq!(strength("3", true), 12);
        assert_eq!(strength("A", true), 1);
        assert_eq!(strength("2", true), 0);
        assert_eq!(titles(1), vec!["大富豪"]);
        assert_eq!(titles(2), vec!["大富豪", "大貧民"]);
        assert_eq!(titles(3), vec!["大富豪", "平民", "大貧民"]);
        assert_eq!(titles(4), vec!["大富豪", "富豪", "貧民", "大貧民"]);
        assert_eq!(titles(5), vec!["大富豪", "富豪", "平民", "貧民", "大貧民"]);
        assert_eq!(
            titles(6),
            vec!["大富豪", "富豪", "平民", "平民", "貧民", "大貧民"]
        );
    }

    #[test]
    fn legal_plays_oracle() {
        let hand = cards("S3 H3 D5 C5 S5 HA D2 JOKER");
        assert_eq!(
            plays(&hand, None, false, false),
            vec![
                cards("H3"),
                cards("C5"),
                cards("HA"),
                cards("D2"),
                cards("JOKER"),
                cards("H3 S3"),
                cards("C5 D5"),
                cards("C5 D5 S5"),
            ]
        );
        assert_eq!(
            plays(&hand, Some(&cards("S4")), false, false),
            vec![cards("C5"), cards("HA"), cards("D2"), cards("JOKER")]
        );
        assert_eq!(
            plays(&hand, Some(&cards("S4 H4")), false, false),
            vec![cards("C5 D5")]
        );
        // ジョーカーの場には（スペ3 OFF）何も出せない
        assert!(plays(&hand, Some(&cards("JOKER")), false, false).is_empty());
        // スペ3 ON でも、候補列に ("S3",) が現れるのは S3 が単独の3のときだけ（原本仕様）
        assert!(plays(&hand, Some(&cards("JOKER")), false, true).is_empty());
        let hand_s3_only = cards("S3 D5 HA");
        assert_eq!(
            plays(&hand_s3_only, Some(&cards("JOKER")), false, true),
            vec![cards("S3")]
        );
        // 革命中は弱い数字が強くなる
        assert_eq!(
            plays(&hand, Some(&cards("S4")), true, false),
            vec![cards("H3"), cards("JOKER")]
        );
    }

    #[test]
    fn sort_and_deck() {
        assert_eq!(
            sort_hand(&cards("D2 S3 JOKER HA C5")),
            cards("S3 C5 HA D2 JOKER")
        );
        assert_eq!(make_deck().len(), 53);
        assert_eq!(card_label("S5"), "スペード5");
        assert_eq!(card_label("HK"), "ハートK");
        assert_eq!(card_label("JOKER"), "ジョーカー");
        assert_eq!(play_label(&cards("S3 H3")), "スペード3 ハート3");
    }

    fn game_with(players: &[i64], hands: Vec<(i64, &str)>) -> DaifugoGame {
        let mut g = DaifugoGame::new(1, Some(2), 99);
        g.players = players.to_vec();
        g.hands = hands.into_iter().map(|(u, h)| (u, cards(h))).collect();
        g.phase = Phase::Playing;
        g
    }

    #[test]
    fn flow_oracle_pass_and_clear() {
        // Python 原本の実行結果と一致させる
        let mut g = game_with(&[1, 2, 3], vec![(1, "S3 H4"), (2, "S5"), (3, "S6 H7")]);
        g.turn = Some(1);
        assert_eq!(g.play(1, &cards("S3")), "ok");
        assert_eq!(g.table, Some(cards("S3")));
        assert_eq!(g.turn, Some(2));
        assert!(!g.pass_turn(1)); // 手番でない
        assert_eq!(g.play(2, &cards("S5")), "ok");
        assert_eq!(g.turn, Some(3));
        assert_eq!(g.finished, vec![2]); // S5 を出して上がり
        assert!(g.pass_turn(3));
        assert_eq!(g.turn, Some(1));
        assert_eq!(g.table, Some(cards("S5")));
        assert!(g.pass_turn(1));
        // 全員パスで場が流れ、上がった 2 の次（3）がリード
        assert_eq!(g.table, None);
        assert_eq!(g.turn, Some(3));
        assert!(g.cleared);
    }

    #[test]
    fn revolution_oracle() {
        let mut g = game_with(&[1, 2], vec![(1, "S3 H3 D3 C3 SA"), (2, "S4 H4 D4 C4")]);
        g.turn = Some(1);
        assert_eq!(g.play(1, &cards("S3 H3 D3 C3")), "revolution");
        assert!(g.revolution);
        assert_eq!(g.turn, Some(2));
        // 革命中は 4 の4枚は 3 の4枚に勝てない（原本オラクル）
        assert!(g.legal(2).is_empty());
        assert_eq!(g.play(2, &cards("S4 H4 D4 C4")), "invalid");
        assert!(g.revolution);
    }

    #[test]
    fn eight_cut_oracle() {
        let mut g = game_with(&[1, 2, 3], vec![(1, "S8 H9"), (2, "S5"), (3, "S6")]);
        g.turn = Some(1);
        assert_eq!(g.play(1, &cards("S8")), "ok");
        assert!(g.eight_cut);
        assert_eq!(g.table, None);
        assert_eq!(g.turn, Some(1)); // 本人が続けてリード
        assert!(g.cleared);
        // 8切りOFFなら通常進行
        let mut g2 = game_with(&[1, 2, 3], vec![(1, "S8 H9"), (2, "S5"), (3, "S6")]);
        g2.rule_eight_cut = false;
        g2.turn = Some(1);
        assert_eq!(g2.play(1, &cards("S8")), "ok");
        assert!(!g2.eight_cut);
        assert_eq!(g2.table, Some(cards("S8")));
        assert_eq!(g2.turn, Some(2));
    }

    #[test]
    fn start_deals_all_and_d3_starts() {
        let mut g = DaifugoGame::new(1, Some(2), 99);
        g.players = vec![10, 20, 30, 40];
        let mut rng = StdRng::seed_from_u64(3);
        g.start(&mut rng);
        let total: usize = g.hands.values().map(|h| h.len()).sum();
        assert_eq!(total, 53);
        let holder = g.turn.unwrap();
        assert!(g.hands[&holder].contains(&"D3".to_string()));
        assert_eq!(g.phase, Phase::Playing);
        // 手札は整列済み
        for h in g.hands.values() {
            assert_eq!(*h, sort_hand(h));
        }
    }

    #[test]
    fn auto_end_after_two_human_pass_streaks() {
        // Bot(-1) が出し続けても、人間2人が2回ずつ連続パスすれば自動終了
        let mut g = game_with(&[1, 2, -1], vec![(1, "S3"), (2, "S4"), (-1, "S5 S6 S7 S9")]);
        g.turn = Some(-1);
        for _ in 0..2 {
            // Bot がリード→人間2人がパス→Botが流れた場をリード…を2周
            let lead = g.legal(-1)[0].clone();
            assert_eq!(g.play(-1, &lead), "ok");
            assert!(g.pass_turn(1));
            assert!(g.pass_turn(2));
            if g.phase == Phase::Done {
                break;
            }
            assert_eq!(g.turn, Some(-1));
        }
        assert!(g.auto_ended);
        assert_eq!(g.phase, Phase::Done);
        // 順位: 上がりはいないので残り手札の少ない順（同数なら参加順）
        assert_eq!(g.results().len(), 3);
        assert_eq!(g.results()[0].0, 1);
    }

    #[test]
    fn can_play_checks_rank_and_count_only() {
        let mut g = game_with(&[1, 2], vec![(1, "S5 H5 D9"), (2, "S6")]);
        g.turn = Some(1);
        // スートの選び方は問わない
        assert!(g.can_play(1, &cards("H5 S5")));
        // 数字が混ざる手は不可
        assert!(!g.can_play(1, &cards("S5 D9")));
        // 手札にないカードは不可
        assert!(!g.can_play(1, &cards("C5")));
        // 場より弱い手は不可（場に S6 相当を置く）
        g.table = Some(cards("C6"));
        g.last_player = Some(2);
        assert!(!g.can_play(1, &cards("S5")));
        assert!(g.can_play(1, &cards("D9")));
    }
}
