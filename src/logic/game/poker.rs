//! ポーカー（5枚ドロー）の役判定・ベットラウンド・ポット分配。元: core/game/poker/cog.py の純ロジック部分
//!
//! Discord 配線・チップ台帳（ChipCustodyStore）・コイン移動・手札画像は対象外。
//! ここでは `evaluate`（役判定）、`BettingRound`（順番制ベット1ラウンド）、
//! `distribute_pot` / `settle_hand`（サイドポット分配＋レーキ）のみを移植する。
//! カード表記は原本どおり "A♠" / "T♥"（ランク文字＋スート記号）。

use std::collections::HashMap;

pub const MAX_PLAYERS: usize = 6;
pub const ANTE: i64 = 10;
pub const BUYIN_OPTIONS: [i64; 3] = [100, 500, 1000];
/// スタックがこれ未満ならハンド間にリバイイン可
pub const REBUY_MAX_STACK: i64 = 100;
pub const RAISE_UNIT: i64 = 20;
pub const MAX_RAISES: u32 = 3;
/// 各勝者の受取から差し引くレーキ（%、切り捨て）
pub const RAKE_PERCENT: i64 = 5;
pub const RANKS: &str = "23456789TJQKA";
pub const SUITS: &str = "♠♥♦♣";

/// 52枚のデッキ（スート順 ♠♥♦♣ × ランク 2..A）。原本 `deck()` と同じ並び。
pub fn deck() -> Vec<String> {
    let mut out = Vec::with_capacity(52);
    for s in SUITS.chars() {
        for r in RANKS.chars() {
            out.push(format!("{r}{s}"));
        }
    }
    out
}

/// カードの数値（2..=14）。原本 `card_value()`。
pub fn card_value(card: &str) -> i64 {
    let r = card.chars().next().expect("card is non-empty");
    RANKS.chars().position(|c| c == r).expect("valid rank") as i64 + 2
}

/// 比較可能な役スコア。(カテゴリ, キッカー列)。
/// Python のタプル比較と同じ辞書順で比較できる（カテゴリが先に効く）。
pub type HandScore = (u8, Vec<i64>);

/// 5枚の役を判定する。戻り値は (スコア, 日本語の役名)。原本 `evaluate()`。
pub fn evaluate(hand: &[String]) -> (HandScore, &'static str) {
    assert_eq!(hand.len(), 5, "evaluate expects 5 cards");
    let mut vals: Vec<i64> = hand.iter().map(|c| card_value(c)).collect();
    vals.sort_unstable_by(|a, b| b.cmp(a));
    // counts: value -> count
    let mut counts: HashMap<i64, i64> = HashMap::new();
    for &v in &vals {
        *counts.entry(v).or_insert(0) += 1;
    }
    // groups: (count, value) を降順ソート（Python の sorted(..., reverse=True) と同じ）
    let mut groups: Vec<(i64, i64)> = counts.iter().map(|(&v, &n)| (n, v)).collect();
    groups.sort_unstable_by(|a, b| b.cmp(a));
    let flush = hand
        .iter()
        .map(|c| c.chars().nth(1).unwrap())
        .collect::<std::collections::HashSet<_>>()
        .len()
        == 1;
    let mut unique: Vec<i64> = counts.keys().cloned().collect();
    unique.sort_unstable();
    let straight_high = if unique.len() == 5 && unique[4] - unique[0] == 4 {
        unique[4]
    } else if unique == vec![2, 3, 4, 5, 14] {
        5
    } else {
        0
    };
    if flush && straight_high != 0 {
        return ((8, vec![straight_high]), "ストレートフラッシュ");
    }
    if groups[0].0 == 4 {
        return ((7, vec![groups[0].1, groups[1].1]), "フォーカード");
    }
    if groups.iter().map(|g| g.0).collect::<Vec<_>>() == vec![3, 2] {
        return ((6, vec![groups[0].1, groups[1].1]), "フルハウス");
    }
    if flush {
        return ((5, vals.clone()), "フラッシュ");
    }
    if straight_high != 0 {
        return ((4, vec![straight_high]), "ストレート");
    }
    if groups[0].0 == 3 {
        let trip = groups[0].1;
        let mut kickers: Vec<i64> = vals.iter().cloned().filter(|&v| v != trip).collect();
        kickers.sort_unstable_by(|a, b| b.cmp(a));
        let mut s = vec![trip];
        s.extend(kickers);
        return ((3, s), "スリーカード");
    }
    if groups.iter().map(|g| g.0).collect::<Vec<_>>() == vec![2, 2, 1] {
        let mut pairs: Vec<i64> = groups.iter().filter(|g| g.0 == 2).map(|g| g.1).collect();
        pairs.sort_unstable_by(|a, b| b.cmp(a));
        let kicker = groups.iter().find(|g| g.0 == 1).unwrap().1;
        let mut s = pairs;
        s.push(kicker);
        return ((2, s), "ツーペア");
    }
    if groups[0].0 == 2 {
        let pair = groups[0].1;
        let mut kickers: Vec<i64> = vals.iter().cloned().filter(|&v| v != pair).collect();
        kickers.sort_unstable_by(|a, b| b.cmp(a));
        let mut s = vec![pair];
        s.extend(kickers);
        return ((1, s), "ワンペア");
    }
    ((0, vals.clone()), "ハイカード")
}

// ---------------------------------------------------------------------------
// ベットラウンド（純ロジック）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BetAction {
    Fold,
    Call,
    Raise,
}

/// 順番制ベット1ラウンド分の状態機械。原本 `BettingRound`。
///
/// stacks は呼び出し側と共有する前提のマップで、支払うたびに減る
/// （Rust では所有する `HashMap` として保持し、呼び出し側は参照で渡す）。
/// オールイン（スタック0）になった人は以後の手番を飛ばす。
pub struct BettingRound {
    pub order: Vec<i64>,
    pub contributions: HashMap<i64, i64>,
    pub folded: std::collections::HashSet<i64>,
    pub current_bet: i64,
    pub raises: u32,
    acted: std::collections::HashSet<i64>,
    next: usize,
}

impl BettingRound {
    pub fn new(order: Vec<i64>) -> Self {
        let contributions = order.iter().map(|&uid| (uid, 0)).collect();
        Self {
            order,
            contributions,
            folded: Default::default(),
            current_bet: 0,
            raises: 0,
            acted: Default::default(),
            next: 0,
        }
    }

    pub fn live(&self) -> Vec<i64> {
        self.order
            .iter()
            .cloned()
            .filter(|uid| !self.folded.contains(uid))
            .collect()
    }

    pub fn to_call(&self, uid: i64) -> i64 {
        (self.current_bet - self.contributions[&uid]).max(0)
    }

    fn needs_action(&self, uid: i64, stacks: &HashMap<i64, i64>) -> bool {
        if self.folded.contains(&uid) || stacks.get(&uid).cloned().unwrap_or(0) <= 0 {
            return false;
        }
        !self.acted.contains(&uid) || self.contributions[&uid] < self.current_bet
    }

    pub fn is_complete(&self, stacks: &HashMap<i64, i64>) -> bool {
        let live = self.live();
        if live.len() <= 1 {
            return true;
        }
        live.iter().all(|&uid| !self.needs_action(uid, stacks))
    }

    pub fn current_player(&self, stacks: &HashMap<i64, i64>) -> Option<i64> {
        if self.live().len() <= 1 {
            return None;
        }
        for n in 0..self.order.len() {
            let uid = self.order[(self.next + n) % self.order.len()];
            if self.needs_action(uid, stacks) {
                return Some(uid);
            }
        }
        None
    }

    pub fn can_raise(&self, uid: i64, stacks: &HashMap<i64, i64>) -> bool {
        self.raises < MAX_RAISES && stacks.get(&uid).cloned().unwrap_or(0) > self.to_call(uid)
    }

    /// アクションを実行する。手番でない・不正な操作は Err（原本の ValueError 相当）。
    pub fn act(
        &mut self,
        stacks: &mut HashMap<i64, i64>,
        uid: i64,
        action: BetAction,
    ) -> Result<(), String> {
        if Some(uid) != self.current_player(stacks) {
            return Err("手番のプレイヤーだけが操作できます".to_string());
        }
        match action {
            BetAction::Fold => {
                self.folded.insert(uid);
            }
            BetAction::Call => {
                let pay = self.to_call(uid).min(stacks[&uid]);
                *stacks.get_mut(&uid).unwrap() -= pay;
                *self.contributions.get_mut(&uid).unwrap() += pay;
            }
            BetAction::Raise => {
                if !self.can_raise(uid, stacks) {
                    return Err("レイズできません".to_string());
                }
                let target = self.current_bet + RAISE_UNIT;
                let pay = (target - self.contributions[&uid]).min(stacks[&uid]);
                *stacks.get_mut(&uid).unwrap() -= pay;
                *self.contributions.get_mut(&uid).unwrap() += pay;
                if self.contributions[&uid] >= target {
                    self.current_bet = target;
                    self.raises += 1;
                    self.acted = [uid].into_iter().collect();
                }
            }
        }
        self.acted.insert(uid);
        let idx = self.order.iter().position(|&u| u == uid).unwrap();
        self.next = (idx + 1) % self.order.len();
        Ok(())
    }
}

/// ポット分配。戻り値は (payouts, rake)。原本 `distribute_pot()`。
///
/// - サイドポット方式: 拠出額の段ごとに、その段まで拠出した
///   フォールドしていない人の中で最強の手の人が山分けする。
///   端数は contributions の挿入順（= 着席順）に1チップずつ配る。
///   Rust では着席順を `order` 引数で受け取る（HashMap の反復順は不定のため）。
/// - レーキ: 各勝者の受取総額から 5%（切り捨て）を差し引く。
/// - 保存則: payouts 合計 + rake == contributions 合計。
pub fn distribute_pot(
    order: &[i64],
    contributions: &HashMap<i64, i64>,
    folded: &std::collections::HashSet<i64>,
    scores: &HashMap<i64, HandScore>,
) -> (HashMap<i64, i64>, i64) {
    let total: i64 = contributions.values().sum();
    let mut payouts: HashMap<i64, i64> = contributions.keys().map(|&uid| (uid, 0)).collect();
    let live: Vec<i64> = order
        .iter()
        .cloned()
        .filter(|uid| contributions.contains_key(uid) && !folded.contains(uid))
        .collect();
    if total <= 0 || live.is_empty() {
        return (payouts, 0);
    }
    if live.len() == 1 {
        payouts.insert(live[0], total);
    } else {
        let mut levels: Vec<i64> = contributions.values().cloned().filter(|&a| a > 0).collect();
        levels.sort_unstable();
        levels.dedup();
        let mut prev = 0;
        for level in levels {
            let tier: i64 = contributions
                .values()
                .map(|&amt| (amt.min(level) - prev).max(0))
                .sum();
            prev = level;
            if tier <= 0 {
                continue;
            }
            let mut eligible: Vec<i64> = live
                .iter()
                .cloned()
                .filter(|uid| contributions[uid] >= level)
                .collect();
            if eligible.is_empty() {
                eligible = live.clone();
            }
            let best = eligible
                .iter()
                .map(|uid| &scores[uid])
                .max()
                .unwrap()
                .clone();
            let winners: Vec<i64> = order
                .iter()
                .cloned()
                .filter(|uid| eligible.contains(uid) && scores[uid] == best)
                .collect();
            let share = tier / winners.len() as i64;
            let remainder = tier % winners.len() as i64;
            for (i, uid) in winners.iter().enumerate() {
                *payouts.get_mut(uid).unwrap() +=
                    share + if (i as i64) < remainder { 1 } else { 0 };
            }
        }
    }
    let mut rake = 0;
    for amount in payouts.values_mut() {
        let cut = *amount * RAKE_PERCENT / 100;
        *amount -= cut;
        rake += cut;
    }
    (payouts, rake)
}

/// ハンドを精算してスタックへ払い戻す。(payouts, rake) を返す。原本 `settle_hand()`。
pub fn settle_hand(
    stacks: &mut HashMap<i64, i64>,
    order: &[i64],
    contributions: &HashMap<i64, i64>,
    folded: &std::collections::HashSet<i64>,
    scores: &HashMap<i64, HandScore>,
) -> (HashMap<i64, i64>, i64) {
    let (payouts, rake) = distribute_pot(order, contributions, folded, scores);
    for (&uid, &amount) in &payouts {
        *stacks.entry(uid).or_insert(0) += amount;
    }
    (payouts, rake)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(cards: &str) -> Vec<String> {
        cards.split_whitespace().map(|s| s.to_string()).collect()
    }

    fn score(hand_: &[String]) -> HandScore {
        evaluate(hand_).0
    }

    // 期待値は Python 原本 (core/game/poker/cog.py) を実行して取得したオラクル。
    #[test]
    fn evaluate_categories_oracle() {
        let cases: Vec<(&str, HandScore, &str)> = vec![
            ("A♠ K♠ Q♠ J♠ T♠", (8, vec![14]), "ストレートフラッシュ"),
            ("A♥ 2♥ 3♥ 4♥ 5♥", (8, vec![5]), "ストレートフラッシュ"),
            ("9♣ 9♦ 9♥ 9♠ K♦", (7, vec![9, 13]), "フォーカード"),
            ("9♣ 9♦ 9♥ K♠ K♦", (6, vec![9, 13]), "フルハウス"),
            ("2♠ 5♠ 9♠ J♠ K♠", (5, vec![13, 11, 9, 5, 2]), "フラッシュ"),
            ("5♣ 6♦ 7♥ 8♠ 9♦", (4, vec![9]), "ストレート"),
            ("A♣ 2♦ 3♥ 4♠ 5♦", (4, vec![5]), "ストレート"),
            ("2♣ 3♦ 4♥ 5♠ 6♦", (4, vec![6]), "ストレート"),
            ("7♣ 7♦ 7♥ K♠ 2♦", (3, vec![7, 13, 2]), "スリーカード"),
            ("J♣ J♦ 4♥ 4♠ A♦", (2, vec![11, 4, 14]), "ツーペア"),
            ("Q♣ Q♦ 9♥ 5♠ 2♦", (1, vec![12, 9, 5, 2]), "ワンペア"),
            ("A♣ J♦ 9♥ 5♠ 2♦", (0, vec![14, 11, 9, 5, 2]), "ハイカード"),
        ];
        for (cards, want_score, want_label) in cases {
            let (got_score, got_label) = evaluate(&hand(cards));
            assert_eq!(got_score, want_score, "{cards}");
            assert_eq!(got_label, want_label, "{cards}");
        }
    }

    #[test]
    fn evaluate_ordering() {
        // カテゴリ間の強さと、同じ役でのキッカー勝負
        assert!(score(&hand("2♠ 5♠ 9♠ J♠ K♠")) > score(&hand("5♣ 6♦ 7♥ 8♠ 9♦")));
        assert!(score(&hand("J♣ J♦ 4♥ 4♠ A♦")) > score(&hand("J♠ J♥ 4♦ 4♣ K♦")));
        assert!(score(&hand("A♣ 2♦ 3♥ 4♠ 5♦")) < score(&hand("2♣ 3♦ 4♥ 5♠ 6♦")));
    }

    #[test]
    fn deck_composition() {
        let d = deck();
        assert_eq!(d.len(), 52);
        let uniq: std::collections::HashSet<_> = d.iter().collect();
        assert_eq!(uniq.len(), 52);
        assert_eq!(d[0], "2♠");
        assert_eq!(card_value("A♠"), 14);
        assert_eq!(card_value("T♥"), 10);
        assert_eq!(card_value("2♣"), 2);
    }

    #[test]
    fn distribute_pot_oracle() {
        let order = vec![1, 2, 3];
        // POT1: フォールドした 3 の拠出もポットに入り、最強の 1 が総取り（レーキ12）
        let contributions: HashMap<i64, i64> = [(1, 100), (2, 100), (3, 50)].into_iter().collect();
        let scores: HashMap<i64, HandScore> = [(1, (5, vec![14])), (2, (1, vec![13]))]
            .into_iter()
            .collect();
        let (payouts, rake) = distribute_pot(
            &order,
            &contributions,
            &vec![3].into_iter().collect(),
            &scores,
        );
        assert_eq!(payouts[&1], 238);
        assert_eq!(payouts[&2], 0);
        assert_eq!(rake, 12);
        // POT2: サイドポット（拠出50の 1 が下段のみ参加し最強で総取り段あり）
        let contributions: HashMap<i64, i64> = [(1, 50), (2, 100), (3, 100)].into_iter().collect();
        let scores: HashMap<i64, HandScore> =
            [(1, (8, vec![9])), (2, (2, vec![14])), (3, (2, vec![13]))]
                .into_iter()
                .collect();
        let (payouts, rake) = distribute_pot(&order, &contributions, &Default::default(), &scores);
        assert_eq!(payouts[&1], 143);
        assert_eq!(payouts[&2], 95);
        assert_eq!(payouts[&3], 0);
        assert_eq!(rake, 12);
        // POT3: 残り1人なら役に関係なく総取り
        let contributions: HashMap<i64, i64> = [(1, 100), (2, 100)].into_iter().collect();
        let scores: HashMap<i64, HandScore> = [(1, (0, vec![2]))].into_iter().collect();
        let (payouts, rake) = distribute_pot(
            &[1, 2],
            &contributions,
            &vec![2].into_iter().collect(),
            &scores,
        );
        assert_eq!(payouts[&1], 190);
        assert_eq!(rake, 10);
        // POT4: 同点は山分け、端数1は着席順に先の人へ
        let contributions: HashMap<i64, i64> = [(1, 100), (2, 100), (3, 100)].into_iter().collect();
        let scores: HashMap<i64, HandScore> =
            [(1, (1, vec![10])), (2, (1, vec![10])), (3, (0, vec![14]))]
                .into_iter()
                .collect();
        let (payouts, rake) = distribute_pot(&order, &contributions, &Default::default(), &scores);
        assert_eq!(payouts[&1], 143);
        assert_eq!(payouts[&2], 143);
        assert_eq!(payouts[&3], 0);
        assert_eq!(rake, 14);
    }

    #[test]
    fn settle_hand_conservation() {
        let mut stacks: HashMap<i64, i64> = [(1, 0), (2, 0), (3, 0)].into_iter().collect();
        let contributions: HashMap<i64, i64> = [(1, 50), (2, 100), (3, 100)].into_iter().collect();
        let scores: HashMap<i64, HandScore> =
            [(1, (8, vec![9])), (2, (2, vec![14])), (3, (2, vec![13]))]
                .into_iter()
                .collect();
        let (_p, rake) = settle_hand(
            &mut stacks,
            &[1, 2, 3],
            &contributions,
            &Default::default(),
            &scores,
        );
        let total_after: i64 = stacks.values().sum();
        assert_eq!(total_after + rake, 250);
    }

    #[test]
    fn betting_round_oracle() {
        // Python 原本の実行結果と一致させる
        let mut stacks: HashMap<i64, i64> = [(1, 100), (2, 100), (3, 100)].into_iter().collect();
        let mut br = BettingRound::new(vec![1, 2, 3]);
        assert_eq!(br.current_player(&stacks), Some(1));
        br.act(&mut stacks, 1, BetAction::Raise).unwrap();
        assert_eq!(br.current_bet, 20);
        assert_eq!(br.raises, 1);
        assert_eq!(br.contributions[&1], 20);
        assert_eq!(stacks[&1], 80);
        assert_eq!(br.current_player(&stacks), Some(2));
        br.act(&mut stacks, 2, BetAction::Call).unwrap();
        assert_eq!(br.contributions[&2], 20);
        assert_eq!(stacks[&2], 80);
        assert_eq!(br.current_player(&stacks), Some(3));
        assert!(!br.is_complete(&stacks));
        br.act(&mut stacks, 3, BetAction::Fold).unwrap();
        assert!(br.is_complete(&stacks));
        assert_eq!(br.live(), vec![1, 2]);
    }

    #[test]
    fn betting_round_errors_and_allin() {
        let mut stacks: HashMap<i64, i64> = [(1, 30), (2, 100)].into_iter().collect();
        let mut br = BettingRound::new(vec![1, 2]);
        // 手番でない人の操作はエラー
        assert!(br.act(&mut stacks, 2, BetAction::Call).is_err());
        br.act(&mut stacks, 1, BetAction::Raise).unwrap();
        assert_eq!(br.current_bet, 20);
        assert_eq!(br.contributions[&1], 20);
        assert_eq!(stacks[&1], 10);
        assert_eq!(br.current_player(&stacks), Some(2));
        assert!(!br.is_complete(&stacks));
        br.act(&mut stacks, 2, BetAction::Call).unwrap();
        assert!(br.is_complete(&stacks));
        // レイズ上限
        let mut stacks: HashMap<i64, i64> = [(1, 10000), (2, 10000)].into_iter().collect();
        let mut br = BettingRound::new(vec![1, 2]);
        for uid in [1, 2, 1] {
            br.act(&mut stacks, uid, BetAction::Raise).unwrap();
        }
        assert_eq!(br.raises, 3);
        assert_eq!(br.current_player(&stacks), Some(2));
        assert!(!br.can_raise(2, &stacks));
        assert!(br.act(&mut stacks, 2, BetAction::Raise).is_err());
    }
}
