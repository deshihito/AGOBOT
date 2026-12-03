//! ラブレター型カードゲーム（AGO オリジナル名称）の純粋ロジック。元: core/game/loveletter/loveletter.py
//!
//! アゴ姫へ手紙を届ける宮廷が舞台。カードは全て AGO オリジナルの名前で、
//! 構成（16枚）と効果の型だけを古典的な小箱ゲームに倣う。
//!
//! - 1 門番（×5）: 相手の手札を当てる。当たれば相手は脱落
//! - 2 密偵（×2）: 相手の手札を見る
//! - 3 騎士（×2）: 相手と手札を見せ合い、数字の小さい方が脱落
//! - 4 侍女（×2）: 次の自分の番まで、他人のカードの対象にならない
//! - 5 道化（×2）: 指名した相手（自分も可）の手札を捨てさせ、1枚引かせる
//! - 6 王子（×2）: 指名した相手と手札を交換する
//! - 7 女伯爵（×1）: 道化か王子を手札に持っている間は必ず出さなければならない
//! - 8 アゴ姫（×1）: 捨てたら脱落
//!
//! ラウンド制で、先に規定数の「届いた手紙」（トークン）を集めた人が勝ち。
//! 規定数は人数で変わる（2人: 3、3人: 2、4人: 2）。最大6ラウンドで打ち切り、
//! その場合はトークン数→最終ラウンド勝者の順で決める。
//!
//! ※ カード枚数は CARD_INFO が正（ドキュメント上の「王子×2」表記と異なり実際は1枚）。

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use std::collections::{HashMap, HashSet};

/// (名前, 枚数, 説明) — Python版 CARD_INFO（rank 1..=8 の順）。
pub const CARD_INFO: [(u8, &str, u8, &str); 8] = [
    (1, "門番", 5, "相手の手札（門番以外）を当てると相手が脱落"),
    (2, "密偵", 2, "相手の手札を見る"),
    (3, "騎士", 2, "相手と手札を見せ合い、小さい方が脱落"),
    (4, "侍女", 2, "次の自分の番まで対象にならない"),
    (5, "道化", 2, "相手（自分可）の手札を捨てさせ、1枚引かせる"),
    (6, "王子", 1, "相手と手札を交換する"),
    (7, "女伯爵", 1, "道化か王子を持っている間は必ず出す"),
    (8, "アゴ姫", 1, "捨てたら脱落"),
];

pub fn card_name(rank: u8) -> &'static str {
    CARD_INFO[(rank - 1) as usize].1
}

/// 勝利に必要なトークン数（人数 -> 規定数）。
pub fn target_tokens(player_count: usize) -> Option<u32> {
    match player_count {
        2 => Some(3),
        3 => Some(2),
        4 => Some(2),
        _ => None,
    }
}

pub const MAX_ROUNDS: u32 = 6;
/// 対象を必要とするカード。
pub const NEEDS_TARGET: [u8; 5] = [1, 2, 3, 5, 6];
/// 自分も対象にできるカード（5 道化のみ）。
pub const SELF_TARGET_OK: [u8; 1] = [5];

pub fn build_deck<R: Rng>(rng: &mut R) -> Vec<u8> {
    let mut deck: Vec<u8> = CARD_INFO
        .iter()
        .flat_map(|(rank, _, count, _)| std::iter::repeat_n(*rank, *count as usize))
        .collect();
    deck.shuffle(rng);
    deck
}

/// `play` が返すイベント（Python版の dict に対応）。
/// Python版で条件付きでしか入らないキー（guessed / dropped / round_winners）は Option。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayEvent {
    pub actor: u64,
    pub rank: u8,
    pub target: Option<u64>,
    pub eliminated: Vec<u64>,
    /// {プレイヤー: 見えた札}、表示先の制御は cog 側
    pub peek: HashMap<u64, u8>,
    /// 補足キー（"no_target" など）
    pub note: String,
    pub guessed: Option<u8>,
    pub dropped: Option<u8>,
    pub round_winners: Option<Vec<u64>>,
}

#[derive(Debug)]
pub struct LoveLetterGame<R: Rng = StdRng> {
    pub players: Vec<u64>,
    pub rng: R,
    pub tokens: HashMap<u64, u32>,
    pub round_no: u32,
    pub game_winner: Option<u64>,
    pub last_round_winners: Vec<u64>,
    // --- ラウンド状態（start_round で初期化） ---
    /// 表向きにしない伏せ札
    pub burn: u8,
    /// 2人時に公開除外される札
    pub removed: Vec<u8>,
    pub deck: Vec<u8>,
    pub hands: HashMap<u64, u8>,
    pub discards: HashMap<u64, Vec<u8>>,
    pub alive: Vec<u64>,
    pub protected: HashSet<u64>,
    pub turn_index: usize,
    pub round_over: bool,
    pub round_winners: Vec<u64>,
    /// 現在の手番で引いたカード（手札は hands + drawn で持つ）
    pub drawn: Option<u8>,
}

impl LoveLetterGame<StdRng> {
    pub fn new_default(player_ids: &[u64]) -> Result<Self, String> {
        let rng = StdRng::from_rng(&mut rand::thread_rng()).map_err(|e| e.to_string())?;
        Self::new(player_ids, rng)
    }
}

impl<R: Rng> LoveLetterGame<R> {
    pub fn new(player_ids: &[u64], rng: R) -> Result<Self, String> {
        if !(2..=4).contains(&player_ids.len()) {
            return Err("2〜4人です".to_string());
        }
        let mut game = Self {
            players: player_ids.to_vec(),
            rng,
            tokens: player_ids.iter().map(|&pid| (pid, 0)).collect(),
            round_no: 0,
            game_winner: None,
            last_round_winners: Vec::new(),
            burn: 0,
            removed: Vec::new(),
            deck: Vec::new(),
            hands: HashMap::new(),
            discards: HashMap::new(),
            alive: Vec::new(),
            protected: HashSet::new(),
            turn_index: 0,
            round_over: false,
            round_winners: Vec::new(),
            drawn: None,
        };
        game.start_round(true);
        Ok(game)
    }

    // ------------------------------------------------------------------ ラウンド準備
    pub fn start_round(&mut self, first: bool) {
        self.round_no += 1;
        let mut deck = build_deck(&mut self.rng);
        self.burn = deck.pop().expect("deck has 16 cards");
        self.removed = Vec::new();
        if self.players.len() == 2 {
            self.removed = (0..3).map(|_| deck.pop().expect("deck")).collect();
        }
        self.deck = deck;
        self.hands = self
            .players
            .iter()
            .map(|pid| (*pid, self.deck.pop().expect("deck")))
            .collect();
        self.discards = self.players.iter().map(|pid| (*pid, Vec::new())).collect();
        self.alive = self.players.clone();
        self.protected = HashSet::new();
        let starter = if first || self.last_round_winners.is_empty() {
            self.players[0]
        } else {
            self.last_round_winners[0]
        };
        self.turn_index = self
            .players
            .iter()
            .position(|&p| p == starter)
            .expect("starter is a player");
        self.round_over = false;
        self.round_winners = Vec::new();
        self.drawn = None;
    }

    /// 現在の手番プレイヤー。ラウンド終了時は None。
    pub fn current(&self) -> Option<u64> {
        if self.round_over {
            return None;
        }
        Some(self.players[self.turn_index % self.players.len()])
    }

    /// 指定プレイヤー（既定は現在の手番）の手札（引いた札を含む2枚 or 1枚）。
    pub fn current_cards(&self, player: Option<u64>) -> Vec<u8> {
        let player = player.or_else(|| self.current());
        let Some(player) = player else {
            return Vec::new();
        };
        let mut cards = vec![self.hands[&player]];
        if let Some(drawn) = self.drawn {
            if Some(player) == self.current() {
                cards.push(drawn);
            }
        }
        cards
    }

    /// 手番開始: 自分の守りが解け、山札から1枚引く。
    pub fn begin_turn(&mut self) -> Option<u64> {
        let player = self.current()?;
        self.protected.remove(&player);
        self.drawn = self.deck.pop();
        Some(player)
    }

    /// 現在の手番プレイヤーが出せるカード（女伯爵の縛り適用済み）。
    pub fn legal_cards(&self) -> Vec<u8> {
        let cards = self.current_cards(None);
        if cards.contains(&7) && (cards.contains(&5) || cards.contains(&6)) {
            return vec![7];
        }
        cards
    }

    /// 指名できる相手（生存・守られていない）。自分を含められる札は自分も（末尾）。
    pub fn valid_targets(&self, rank: u8) -> Vec<u64> {
        if !NEEDS_TARGET.contains(&rank) {
            return Vec::new();
        }
        let me = self.current();
        let mut targets: Vec<u64> = self
            .alive
            .iter()
            .filter(|&&pid| Some(pid) != me && !self.protected.contains(&pid))
            .copied()
            .collect();
        if SELF_TARGET_OK.contains(&rank) {
            if let Some(me) = me {
                targets.push(me);
            }
        }
        targets
    }

    // ------------------------------------------------------------------ プレイ解決
    /// カードを1枚出す。イベントを返す。
    pub fn play(
        &mut self,
        rank: u8,
        target: Option<u64>,
        guess: Option<u8>,
    ) -> Result<PlayEvent, String> {
        if self.round_over {
            return Err("ラウンドは終了しています".to_string());
        }
        let actor = self.current().expect("not round_over");
        if !self.legal_cards().contains(&rank) {
            return Err("そのカードは出せません".to_string());
        }
        // 状態を変える前に、対象と推測の妥当性を検証する
        let targets = self.valid_targets(rank);
        let mut target = target;
        if NEEDS_TARGET.contains(&rank) {
            if !targets.is_empty() {
                match target {
                    None => return Err("対象を選んでください".to_string()),
                    Some(t) if !targets.contains(&t) => {
                        return Err("その相手は対象にできません".to_string())
                    }
                    _ => {}
                }
                if rank == 1 && (guess.is_none() || guess == Some(1)) {
                    return Err("当てるカード（門番以外）を選んでください".to_string());
                }
            } else {
                target = None; // 全員が守られていて効果なし
            }
        }
        let mut cards = self.current_cards(None);
        if let Some(pos) = cards.iter().position(|&c| c == rank) {
            cards.remove(pos);
        }
        let (kept, played_rank) = match cards.first() {
            Some(&kept) => (kept, rank),
            // Python版の安全側フォールバック（手札1枚で出した場合は元の札が残り、
            // 同じ札が捨て札にも入るという元の挙動をそのまま再現）
            None => (rank, self.hands[&actor]),
        };
        self.drawn = None;
        self.hands.insert(actor, kept);
        self.discards.get_mut(&actor).unwrap().push(played_rank);
        let mut event = PlayEvent {
            actor,
            rank: played_rank,
            target,
            eliminated: Vec::new(),
            peek: HashMap::new(),
            note: String::new(),
            guessed: None,
            dropped: None,
            round_winners: None,
        };
        if NEEDS_TARGET.contains(&played_rank) && targets.is_empty() {
            event.note = "no_target".to_string();
        }

        if let Some(target) = target {
            match played_rank {
                1 => {
                    event.guessed = guess;
                    if self.hands[&target] == guess.expect("validated for rank 1") {
                        self.eliminate(target, &mut event, false);
                    }
                }
                2 => {
                    event.peek.insert(actor, self.hands[&target]);
                }
                3 => {
                    event.peek.insert(actor, self.hands[&target]);
                    event.peek.insert(target, self.hands[&actor]);
                    let (mine, theirs) = (self.hands[&actor], self.hands[&target]);
                    if mine < theirs {
                        self.eliminate(actor, &mut event, false);
                    } else if theirs < mine {
                        self.eliminate(target, &mut event, false);
                    }
                }
                5 => {
                    let dropped = self.hands[&target];
                    self.discards.get_mut(&target).unwrap().push(dropped);
                    event.dropped = Some(dropped);
                    if dropped == 8 {
                        self.eliminate(target, &mut event, true);
                    } else if !self.deck.is_empty() {
                        let drawn = self.deck.pop().unwrap();
                        self.hands.insert(target, drawn);
                    } else {
                        let burn = self.burn;
                        self.hands.insert(target, burn);
                    }
                }
                6 => {
                    let (a, b) = (self.hands[&actor], self.hands[&target]);
                    self.hands.insert(actor, b);
                    self.hands.insert(target, a);
                }
                _ => {}
            }
        }

        if played_rank == 4 {
            self.protected.insert(actor);
        }

        self.after_play(&mut event);
        Ok(event)
    }

    fn eliminate(&mut self, player: u64, event: &mut PlayEvent, already_discarded: bool) {
        if !self.alive.contains(&player) {
            return;
        }
        if !already_discarded {
            let hand = self.hands[&player];
            self.discards.get_mut(&player).unwrap().push(hand);
        }
        self.alive.retain(|&p| p != player);
        self.protected.remove(&player);
        event.eliminated.push(player);
    }

    fn after_play(&mut self, event: &mut PlayEvent) {
        if self.alive.len() == 1 {
            let winners = vec![self.alive[0]];
            self.finish_round(winners, event);
            return;
        }
        if self.deck.is_empty() {
            // 山札切れ: 手札の数字→捨て札合計で比べる
            let best = self.alive.iter().map(|pid| self.hands[pid]).max().unwrap();
            let mut cands: Vec<u64> = self
                .alive
                .iter()
                .filter(|pid| self.hands[pid] == best)
                .copied()
                .collect();
            if cands.len() > 1 {
                let sums: HashMap<u64, u32> = cands
                    .iter()
                    .map(|pid| {
                        (
                            *pid,
                            self.discards[pid].iter().map(|&c| c as u32).sum::<u32>(),
                        )
                    })
                    .collect();
                let top = *sums.values().max().unwrap();
                cands.retain(|pid| sums[pid] == top);
            }
            self.finish_round(cands, event);
            return;
        }
        // 次の生存者へ
        let idx = self
            .players
            .iter()
            .position(|&p| p == event.actor)
            .expect("actor is a player");
        for step in 1..=self.players.len() {
            let nxt = self.players[(idx + step) % self.players.len()];
            if self.alive.contains(&nxt) {
                self.turn_index = self
                    .players
                    .iter()
                    .position(|&p| p == nxt)
                    .expect("next is a player");
                break;
            }
        }
    }

    fn finish_round(&mut self, winners: Vec<u64>, event: &mut PlayEvent) {
        self.round_over = true;
        self.round_winners = winners.clone();
        self.last_round_winners = winners.clone();
        for pid in &winners {
            *self.tokens.get_mut(pid).unwrap() += 1;
        }
        event.round_winners = Some(winners);
        let target = target_tokens(self.players.len()).expect("2..=4 players");
        // 到達者（Python版 max は players 順で最初の最大値を取る）
        let mut best_reached: Option<u64> = None;
        for pid in &self.players {
            if self.tokens[pid] >= target {
                match best_reached {
                    None => best_reached = Some(*pid),
                    Some(cur) if self.tokens[pid] > self.tokens[&cur] => {
                        best_reached = Some(*pid);
                    }
                    _ => {}
                }
            }
        }
        if let Some(winner) = best_reached {
            self.game_winner = Some(winner);
        } else if self.round_no >= MAX_ROUNDS {
            let best = *self.tokens.values().max().unwrap();
            let cands: Vec<u64> = self
                .players
                .iter()
                .filter(|pid| self.tokens[pid] == best)
                .copied()
                .collect();
            self.game_winner = Some(if cands.len() == 1 {
                cands[0]
            } else {
                self.last_round_winners[0]
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn card_info_and_deck() {
        assert_eq!(card_name(1), "門番");
        assert_eq!(card_name(8), "アゴ姫");
        assert_eq!(
            CARD_INFO
                .iter()
                .map(|(_, _, n, _)| *n as usize)
                .sum::<usize>(),
            16
        );
        let mut rng = StdRng::seed_from_u64(11);
        let deck = build_deck(&mut rng);
        assert_eq!(deck.len(), 16);
        assert_eq!(deck.iter().filter(|&&r| r == 1).count(), 5);
        assert_eq!(deck.iter().filter(|&&r| r == 6).count(), 1);
        assert_eq!(target_tokens(2), Some(3));
        assert_eq!(target_tokens(3), Some(2));
        assert_eq!(target_tokens(4), Some(2));
    }

    #[test]
    fn new_validates_players() {
        assert_eq!(
            LoveLetterGame::new(&[1], StdRng::seed_from_u64(1)).unwrap_err(),
            "2〜4人です"
        );
        assert!(LoveLetterGame::new(&[1, 2, 3, 4, 5], StdRng::seed_from_u64(1)).is_err());
    }

    /// 手札と山札を固定したゲームを作る。
    fn fixed_game() -> LoveLetterGame {
        let mut g = LoveLetterGame::new(&[1, 2, 3], StdRng::seed_from_u64(7)).unwrap();
        g.hands = HashMap::from([(1, 4), (2, 2), (3, 3)]);
        g.discards = HashMap::from([(1, vec![]), (2, vec![]), (3, vec![])]);
        g.deck = vec![5, 6, 7, 8, 1, 2];
        g.alive = vec![1, 2, 3];
        g.protected = HashSet::new();
        g.turn_index = 0;
        g.round_over = false;
        g.drawn = None;
        g
    }

    #[test]
    fn round_setup_two_players_removes_three() {
        let g = LoveLetterGame::new(&[1, 2], StdRng::seed_from_u64(3)).unwrap();
        assert_eq!(g.removed.len(), 3);
        assert_eq!(g.deck.len(), 16 - 1 - 3 - 2);
        assert_eq!(g.round_no, 1);
        assert_eq!(g.current(), Some(1));
        let g3 = LoveLetterGame::new(&[1, 2, 3], StdRng::seed_from_u64(3)).unwrap();
        assert!(g3.removed.is_empty());
        assert_eq!(g3.deck.len(), 16 - 1 - 3);
    }

    #[test]
    fn guard_correct_guess_eliminates() {
        let mut g = fixed_game();
        // プレイヤー1: 手札4 + 引いた2 → 門番ではないのでまず引く
        g.begin_turn();
        assert_eq!(g.current_cards(None).len(), 2);
        // 引いた札は deck.pop() = 2（密偵）。門番は持っていないので別の手を打つ想定を変え、
        // ここでは hands を直接門番に差し替えて検証する
        g.hands.insert(1, 1);
        g.drawn = Some(4);
        let ev = g.play(1, Some(2), Some(2)).unwrap();
        assert_eq!(ev.actor, 1);
        assert_eq!(ev.guessed, Some(2));
        assert_eq!(ev.eliminated, vec![2]);
        assert_eq!(g.alive, vec![1, 3]);
        assert_eq!(g.discards[&2], vec![2]);
        // 次は生存者のプレイヤー3
        assert_eq!(g.current(), Some(3));
    }

    #[test]
    fn guard_requires_target_and_non_guard_guess() {
        let mut g = fixed_game();
        g.hands.insert(1, 1);
        g.drawn = Some(4);
        assert_eq!(
            g.play(1, None, Some(2)).unwrap_err(),
            "対象を選んでください"
        );
        assert_eq!(
            g.play(1, Some(2), Some(1)).unwrap_err(),
            "当てるカード（門番以外）を選んでください"
        );
        assert_eq!(
            g.play(1, Some(2), None).unwrap_err(),
            "当てるカード（門番以外）を選んでください"
        );
        assert_eq!(
            g.play(5, Some(2), None).unwrap_err(),
            "そのカードは出せません"
        );
    }

    #[test]
    fn countess_forced_when_holding_clown_or_prince() {
        let mut g = fixed_game();
        g.hands.insert(1, 7);
        g.drawn = Some(5);
        assert_eq!(g.legal_cards(), vec![7]);
        assert_eq!(
            g.play(5, Some(1), None).unwrap_err(),
            "そのカードは出せません"
        );
        let ev = g.play(7, None, None).unwrap();
        assert_eq!(ev.rank, 7);
        assert_eq!(g.hands[&1], 5);
    }

    #[test]
    fn handmaid_protects_until_own_turn() {
        let mut g = fixed_game();
        g.hands.insert(1, 4);
        g.drawn = Some(2);
        let ev = g.play(4, None, None).unwrap();
        assert_eq!(ev.rank, 4);
        assert!(g.protected.contains(&1));
        // プレイヤー2の番: 1 は対象にできない
        assert_eq!(g.current(), Some(2));
        assert_eq!(g.valid_targets(2), vec![3]);
        // 1 の番が来ると守りが解ける
        g.turn_index = 0;
        g.begin_turn();
        assert!(!g.protected.contains(&1));
    }

    #[test]
    fn knight_lower_card_loses_and_tie_is_safe() {
        let mut g = fixed_game();
        // 1: 騎士3 + 保持2 / 2: 手札6 → 1 が負ける
        g.hands.insert(1, 3);
        g.drawn = Some(2);
        g.hands.insert(2, 6);
        let ev = g.play(3, Some(2), None).unwrap();
        assert_eq!(ev.peek[&1], 6);
        assert_eq!(ev.peek[&2], 2);
        assert_eq!(ev.eliminated, vec![1]);
        assert_eq!(g.alive, vec![2, 3]);

        // 同点は両者無事
        let mut g = fixed_game();
        g.hands.insert(1, 3);
        g.drawn = Some(5);
        g.hands.insert(2, 5);
        let ev = g.play(3, Some(2), None).unwrap();
        assert!(ev.eliminated.is_empty());
    }

    #[test]
    fn clown_forces_discard_and_redraw_and_princess_is_out() {
        let mut g = fixed_game();
        // 1: 道化5 + 保持2 / 対象2の手札は8（アゴ姫）→ 脱落
        g.hands.insert(1, 5);
        g.drawn = Some(2);
        g.hands.insert(2, 8);
        let ev = g.play(5, Some(2), None).unwrap();
        assert_eq!(ev.dropped, Some(8));
        assert_eq!(ev.eliminated, vec![2]);
        assert_eq!(g.discards[&2], vec![8]);

        // 通常札なら捨てて引き直す。自分も対象にできる
        let mut g = fixed_game();
        g.hands.insert(1, 5);
        g.drawn = Some(2);
        let deck_top = *g.deck.last().unwrap();
        let ev = g.play(5, Some(1), None).unwrap();
        assert_eq!(ev.dropped, Some(2)); // 保持していた2が落ちる…ではなく対象は自分の手札
        assert_eq!(g.hands[&1], deck_top);
    }

    #[test]
    fn prince_swaps_hands() {
        let mut g = fixed_game();
        g.hands.insert(1, 6);
        g.drawn = Some(2);
        g.hands.insert(3, 7);
        let ev = g.play(6, Some(3), None).unwrap();
        assert_eq!(ev.rank, 6);
        assert_eq!(g.hands[&1], 7);
        assert_eq!(g.hands[&3], 2);
    }

    #[test]
    fn last_alive_wins_round_and_gets_token() {
        let mut g = fixed_game();
        g.hands.insert(1, 1);
        g.drawn = Some(4);
        g.hands.insert(2, 2);
        g.play(1, Some(2), Some(2)).unwrap(); // 2 脱落
                                              // 3 の番: 門番で 1 を当てる
        g.hands.insert(3, 1);
        g.begin_turn();
        g.drawn = Some(4);
        let ev = g.play(1, Some(1), Some(4)).unwrap();
        assert_eq!(ev.eliminated, vec![1]);
        assert_eq!(ev.round_winners, Some(vec![3]));
        assert!(g.round_over);
        assert_eq!(g.tokens[&3], 1);
        assert_eq!(g.last_round_winners, vec![3]);
        assert_eq!(
            g.play(4, None, None).unwrap_err(),
            "ラウンドは終了しています"
        );
        // 次ラウンドは勝者から
        g.start_round(false);
        assert_eq!(g.current(), Some(3));
        assert_eq!(g.round_no, 2);
    }

    #[test]
    fn deck_out_compares_hands_then_discards() {
        let mut g = fixed_game();
        // 山札を空にして、プレイ後に山札切れ判定が走る状態にする
        g.hands.insert(1, 4);
        g.drawn = Some(2);
        g.deck = vec![];
        g.hands.insert(2, 7);
        g.hands.insert(3, 7);
        g.discards.insert(2, vec![1]);
        g.discards.insert(3, vec![1, 1]);
        let ev = g.play(4, None, None).unwrap();
        // 手札は 2:7, 3:7 で同点 → 捨て札合計 3 の方が大きい
        assert_eq!(ev.round_winners, Some(vec![3]));
        assert_eq!(g.tokens[&3], 1);
    }

    #[test]
    fn game_winner_by_reaching_target_tokens() {
        let mut g = fixed_game();
        g.tokens.insert(3, 1); // 3人は規定2 → あと1つで到達
        g.hands.insert(1, 1);
        g.drawn = Some(4);
        g.hands.insert(2, 2);
        g.play(1, Some(2), Some(2)).unwrap();
        g.hands.insert(3, 1);
        g.begin_turn();
        g.drawn = Some(4);
        g.play(1, Some(1), Some(4)).unwrap();
        assert_eq!(g.tokens[&3], 2);
        assert_eq!(g.game_winner, Some(3));
    }

    #[test]
    fn no_target_when_all_protected() {
        let mut g = fixed_game();
        g.protected = HashSet::from([2, 3]);
        g.hands.insert(1, 2);
        g.drawn = Some(4);
        assert!(g.valid_targets(2).is_empty());
        let ev = g.play(2, None, None).unwrap();
        assert_eq!(ev.note, "no_target");
        assert_eq!(ev.target, None);
    }
}
