//! ダウトのゲームエンジン。元: core/game/doubt/cog.py の DoubtEngine / card_sort_key と
//! Cog.apply_pass / apply_doubt / CardSelect の状態遷移部分
//!
//! カードを「次の数字だ」と宣言して伏せて出し、他者は5秒間だけダウトできる。
//! ジョーカーは常に本当扱い。嘘なら出した人、本当ならダウトした人が場のカードを回収。
//! カード画像（card_spec_of 等）とパネル表示は配線層の責務。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

/// Discordのセレクトメニューに入れられる選択肢の上限
pub const SELECT_LIMIT: usize = 25;

/// スートの並び順（S < H < D < C < JK）。
pub fn suit_order(suit: &str) -> i64 {
    match suit {
        "S" => 0,
        "H" => 1,
        "D" => 2,
        "C" => 3,
        "JK" => 4,
        _ => 9,
    }
}

/// `"[S-10]"` のようなカードを数字順（同じ数字ならスート順）に並べるためのキー。
/// ジョーカーは最後。
pub fn card_sort_key(card: &str) -> (i64, i64, i64) {
    let stripped = card.trim_matches(['[', ']']);
    let (suit, _, rank) = match stripped.split_once('-') {
        Some((s, r)) => (s, '-', r),
        None => (stripped, '-', ""),
    };
    let rank_num: i64 = rank.trim().parse().unwrap_or(0);
    if suit == "JK" {
        return (99, suit_order("JK"), rank_num);
    }
    (rank_num, suit_order(suit), 0)
}

/// 手札をカード順に並べ替える。
pub fn sort_hand(hand: &mut [String]) {
    hand.sort_by_key(|c| card_sort_key(c));
}

/// 54枚のデッキ（4スート×13 ＋ ジョーカー2枚）を、シャッフル前の順序で作る。
pub fn build_deck() -> Vec<String> {
    let mut deck: Vec<String> = ["S", "H", "D", "C"]
        .iter()
        .flat_map(|s| (1..=13).map(move |r| format!("[{s}-{r}]")))
        .collect();
    deck.push("[JK-1]".to_string());
    deck.push("[JK-2]".to_string());
    deck
}

/// 出されたカードが嘘かどうか（Cog.apply_doubt の判定部分）。
/// ジョーカーは常に本当。数字が宣言と違えば嘘。
pub fn is_lie(actual_card: &str, claimed_num: i64) -> bool {
    if actual_card.contains("JK") {
        return false;
    }
    let last = actual_card.rsplit('-').next().unwrap_or("");
    let digits: String = last.chars().filter(|c| c.is_ascii_digit()).collect();
    let actual_num: i64 = digits.parse().unwrap_or(0);
    actual_num != claimed_num
}

/// ダウト1ゲーム分の状態と進行。Python版 `DoubtEngine` の移植。
#[derive(Debug)]
pub struct DoubtEngine {
    /// 開始時点の参加者で固定する（募集リストとは共有しない）
    pub players: Vec<u64>,
    /// user_id -> 手札
    pub hands: HashMap<u64, Vec<String>>,
    /// 場に出た (user_id, カード) の山
    pub field: Vec<(u64, String)>,
    pub current_turn_idx: usize,
    pub last_claimed_num: Option<i64>,
    pub last_player_id: Option<u64>,
    pub is_accepting_doubt: bool,
    pub next_required_num: i64,
    pub pass_count: u64,
}

impl DoubtEngine {
    pub fn new<R: Rng>(player_ids: &[u64], rng: &mut R) -> Self {
        let mut deck = build_deck();
        deck.shuffle(rng);
        let n = player_ids.len();
        let per_player = deck.len() / n;
        let mut hands: HashMap<u64, Vec<String>> = HashMap::new();
        for (i, &p_id) in player_ids.iter().enumerate() {
            let start = i * per_player;
            let end = if i != n - 1 {
                (i + 1) * per_player
            } else {
                deck.len()
            };
            let mut hand: Vec<String> = deck[start..end].to_vec();
            sort_hand(&mut hand);
            hands.insert(p_id, hand);
        }
        Self {
            players: player_ids.to_vec(),
            hands,
            field: Vec::new(),
            current_turn_idx: 0,
            last_claimed_num: None,
            last_player_id: None,
            is_accepting_doubt: false,
            next_required_num: 1,
            pass_count: 0,
        }
    }

    pub fn current_player_id(&self) -> u64 {
        self.players[self.current_turn_idx]
    }

    pub fn next_turn(&mut self) {
        self.current_turn_idx = (self.current_turn_idx + 1) % self.players.len();
    }

    /// カードを宣言して出す（CardSelect.callback の状態遷移部分）。
    /// 出せたら宣言した数字を返す。手番でない・ダウト受付中・手札に無いときは None。
    pub fn play_card(&mut self, user_id: u64, card: &str) -> Option<i64> {
        if user_id != self.current_player_id() || self.is_accepting_doubt {
            return None;
        }
        let hand = self.hands.get_mut(&user_id)?;
        let pos = hand.iter().position(|c| c == card)?;
        hand.remove(pos);
        let claimed_num = self.next_required_num;
        self.field.push((user_id, card.to_string()));
        self.last_claimed_num = Some(claimed_num);
        self.last_player_id = Some(user_id);
        self.pass_count = 0;
        self.next_required_num = if claimed_num == 13 {
            1
        } else {
            claimed_num + 1
        };
        self.is_accepting_doubt = true;
        self.next_turn();
        Some(claimed_num)
    }

    /// ダウト受付（5秒）がダウトされずに終わったときの処理。
    /// 出した人の手札が尽きていれば、その人が勝者として返る。
    pub fn close_doubt_window(&mut self) -> Option<u64> {
        if !self.is_accepting_doubt {
            return None;
        }
        self.is_accepting_doubt = false;
        let last_player = self.last_player_id?;
        if self.hands.get(&last_player).is_some_and(|h| h.is_empty()) {
            return Some(last_player);
        }
        None
    }

    /// パスの処理（Cog.apply_pass の状態遷移部分）。
    /// 適用できたら「全員パスで数字が1に戻ったか」を返す。適用できなければ None。
    pub fn apply_pass(&mut self, user_id: u64) -> Option<bool> {
        if user_id != self.current_player_id() || self.is_accepting_doubt {
            return None;
        }
        self.pass_count += 1;
        let mut reset = false;
        if self.pass_count >= self.players.len() as u64 {
            self.next_required_num = 1;
            self.pass_count = 0;
            reset = true;
        }
        self.next_turn();
        Some(reset)
    }

    /// ダウトの処理（Cog.apply_doubt の状態遷移部分）。
    /// 場のカードはすべてペナルティ対象が回収し、手札が尽きた人が居れば勝者になる。
    pub fn apply_doubt(&mut self, user_id: u64) -> Option<DoubtOutcome> {
        if !self.is_accepting_doubt || !self.hands.contains_key(&user_id) {
            return None;
        }
        self.is_accepting_doubt = false;
        let (last_player, actual_card) = self.field.last()?.clone();
        let claimed = self.last_claimed_num.unwrap_or(0);
        let lie = is_lie(&actual_card, claimed);
        let penalty_user = if lie { last_player } else { user_id };
        let field_cards: Vec<String> = self.field.drain(..).map(|(_, c)| c).collect();
        let hand = self.hands.get_mut(&penalty_user)?;
        hand.extend(field_cards);
        sort_hand(hand);
        let winner = self
            .players
            .iter()
            .find(|p| self.hands.get(p).is_some_and(|h| h.is_empty()))
            .copied();
        Some(DoubtOutcome {
            is_lie: lie,
            penalty_user,
            actual_card,
            claimed_num: claimed,
            winner,
        })
    }
}

/// ダウトの審議結果。
#[derive(Debug, Clone, PartialEq)]
pub struct DoubtOutcome {
    pub is_lie: bool,
    /// 場のカードを回収する user_id（嘘なら出した人、本当ならダウトした人）
    pub penalty_user: u64,
    /// 開示された実際のカード
    pub actual_card: String,
    /// 宣言された数字
    pub claimed_num: i64,
    /// 手札を出し切った勝者が居ればその user_id
    pub winner: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn sort_key_ordering() {
        // Python原本の実行結果（オラクル）
        let mut hand: Vec<String> = [
            "[JK-1]", "[S-10]", "[H-2]", "[S-1]", "[D-10]", "[C-1]", "[JK-2]", "[S-2]",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        sort_hand(&mut hand);
        assert_eq!(
            hand,
            ["[S-1]", "[C-1]", "[S-2]", "[H-2]", "[S-10]", "[D-10]", "[JK-1]", "[JK-2]"]
        );
    }

    #[test]
    fn deck_distribution() {
        // Python原本の実行結果（オラクル）: 3人なら18枚ずつ、4人なら最後だけ15枚
        let mut rng = StdRng::seed_from_u64(7);
        let e = DoubtEngine::new(&[11, 22, 33], &mut rng);
        assert!(e.hands.values().all(|h| h.len() == 18));
        let all: Vec<&String> = e.hands.values().flatten().collect();
        assert_eq!(all.len(), 54);
        let uniq: std::collections::HashSet<&String> = all.iter().copied().collect();
        assert_eq!(uniq.len(), 54);
        assert_eq!(all.iter().filter(|c| c.contains("JK")).count(), 2);
        // 手札はソート済み
        for h in e.hands.values() {
            let mut sorted = h.clone();
            sort_hand(&mut sorted);
            assert_eq!(*h, sorted);
        }
        let mut rng = StdRng::seed_from_u64(7);
        let e4 = DoubtEngine::new(&[11, 22, 33, 44], &mut rng);
        let sizes: Vec<usize> = [11, 22, 33, 44].iter().map(|p| e4.hands[p].len()).collect();
        assert_eq!(sizes, vec![13, 13, 13, 15]);
    }

    #[test]
    fn turn_rotation() {
        let mut rng = StdRng::seed_from_u64(7);
        let mut e = DoubtEngine::new(&[11, 22, 33], &mut rng);
        let mut seen = Vec::new();
        for _ in 0..4 {
            seen.push(e.current_player_id());
            e.next_turn();
        }
        assert_eq!(seen, vec![11, 22, 33, 11]);
    }

    #[test]
    fn is_lie_cases() {
        // Python原本の判定式の実行結果（オラクル）
        assert!(!is_lie("[S-5]", 5));
        assert!(is_lie("[S-5]", 6));
        assert!(!is_lie("[JK-1]", 3)); // ジョーカーは常に本当
        assert!(!is_lie("[H-13]", 13));
        assert!(is_lie("[D-1]", 2));
    }

    #[test]
    fn play_and_doubt_lie() {
        let mut rng = StdRng::seed_from_u64(3);
        let mut e = DoubtEngine::new(&[11, 22, 33], &mut rng);
        // 手番でない人は出せない
        assert_eq!(e.play_card(22, "[S-1]"), None);
        let card = e.hands[&11][0].clone();
        assert_eq!(e.play_card(11, &card), Some(1));
        assert!(e.is_accepting_doubt);
        assert_eq!(e.next_required_num, 2);
        assert_eq!(e.current_player_id(), 22);
        // 受付中は次の人は出せない・パスできない
        let c2 = e.hands[&22][0].clone();
        assert_eq!(e.play_card(22, &c2), None);
        assert_eq!(e.apply_pass(22), None);
        // 参加者でない人はダウトできない
        assert_eq!(e.apply_doubt(99), None);
        let before22 = e.hands[&22].len();
        let out = e.apply_doubt(22).unwrap();
        assert_eq!(out.actual_card, card);
        assert_eq!(out.claimed_num, 1);
        // カードの数字が1なら本当→ダウトした人が回収、違えば嘘→出した人が回収
        let rank: i64 = card
            .trim_matches(['[', ']'])
            .split('-')
            .nth(1)
            .unwrap()
            .parse()
            .unwrap_or(0);
        if card.contains("JK") || rank == 1 {
            assert!(!out.is_lie);
            assert_eq!(out.penalty_user, 22);
            assert_eq!(e.hands[&22].len(), before22 + 1);
        } else {
            assert!(out.is_lie);
            assert_eq!(out.penalty_user, 11);
        }
        assert!(e.field.is_empty());
        assert!(!e.is_accepting_doubt);
        assert_eq!(out.winner, None);
    }

    #[test]
    fn pass_resets_number_after_full_round() {
        let mut rng = StdRng::seed_from_u64(5);
        let mut e = DoubtEngine::new(&[11, 22, 33], &mut rng);
        e.next_required_num = 7;
        assert_eq!(e.apply_pass(22), None); // 手番でない
        assert_eq!(e.apply_pass(11), Some(false));
        assert_eq!(e.apply_pass(22), Some(false));
        assert_eq!(e.apply_pass(33), Some(true)); // 全員パスで1に戻る
        assert_eq!(e.next_required_num, 1);
        assert_eq!(e.pass_count, 0);
        assert_eq!(e.current_player_id(), 11);
    }

    #[test]
    fn close_window_winner_when_hand_empty() {
        let mut rng = StdRng::seed_from_u64(9);
        let mut e = DoubtEngine::new(&[11, 22, 33], &mut rng);
        let only = e.hands[&11][0].clone();
        e.hands.insert(11, vec![only.clone()]);
        assert_eq!(e.play_card(11, &only), Some(1));
        assert_eq!(e.close_doubt_window(), Some(11));
        // 受付が閉じた後は二度目は None
        assert_eq!(e.close_doubt_window(), None);
    }
}
