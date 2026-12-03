//! 「めんどうパス」（Cockroach Poker 系の押し付け合いブラフゲーム）の純ロジック。
//! 元: core/game/mendou/mendou.py ＋ 状態テキストは core/game/mendou/cog.py
//!
//! 用事カード8種×各4枚の山から1人5枚ずつだけ配る（残りは使わない）。
//! 同じ用事を場に4枚溜めた人、またはチェーン開始時に手札が無い人の負け。
//! 盤面画像（fronts_png / hand_png）は配線層の責務。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::{HashMap, HashSet};

/// cog 側の定数（core/game/mendou/cog.py）。
pub const GAME_ID: &str = "mendou";
pub const RECRUIT_SECONDS: u64 = 60;
pub const MIN_PLAYERS: usize = 2;
pub const MAX_PLAYERS: usize = 6;

/// 用事カードの種類。Python版 `KINDS`。
pub const KINDS: [&str; 8] = [
    "宿題",
    "残業",
    "掃除当番",
    "ゴミ出し",
    "買い出し",
    "プレゼン",
    "修理",
    "洗濯",
];
/// 1種あたりの枚数。
pub const COPIES: usize = 4;
/// 場に同じ用事がこの枚数溜まったら負け。
pub const LOSE_COUNT: i64 = 4;
/// 1人に配る枚数（山は8種×4枚=32枚、残りは除外）。
pub const DEAL_PER_PLAYER: usize = 5;

/// accept の判定結果。Python版 `accept` の戻り値 dict に対応。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptResult {
    pub card: String,
    pub declaration: String,
    pub truth: bool,
    pub guessed_right: bool,
    pub taker: i64,
}

#[derive(Debug, Clone)]
pub struct MendouGame {
    pub players: Vec<i64>,
    /// 手札（ユーザー → 種類 → 枚数）。
    pub hands: HashMap<i64, HashMap<String, i64>>,
    /// 場のカード（ユーザー → 種類 → 枚数）。
    pub fronts: HashMap<i64, HashMap<String, i64>>,
    pub dealt_total: usize,
    pub excluded_total: usize,
    /// いま回っているカードの本当の種類。
    pub card: Option<String>,
    /// 直近に渡した人。
    pub passer: Option<i64>,
    /// 判断する人。
    pub holder: Option<i64>,
    /// 直近の宣言。
    pub declaration: Option<String>,
    /// このチェーンで既に持った人。
    pub visited: HashSet<i64>,
    /// 次チェーンの開始者。
    pub starter: i64,
    pub loser: Option<i64>,
    /// 直近の accept 判定結果（表示用）。
    pub last_result: Option<AcceptResult>,
}

impl MendouGame {
    /// プレイヤー2人未満は Err（Python版は ValueError「2人以上必要です」）。
    pub fn new<R: Rng>(players: &[i64], rng: &mut R) -> Result<Self, &'static str> {
        if players.len() < 2 {
            return Err("2人以上必要です");
        }
        let players: Vec<i64> = players.to_vec();
        let mut deck: Vec<&str> = KINDS
            .iter()
            .flat_map(|k| std::iter::repeat_n(*k, COPIES))
            .collect();
        deck.shuffle(rng);
        let dealt_total = (DEAL_PER_PLAYER * players.len()).min(deck.len());
        let excluded_total = deck.len() - dealt_total;
        let mut hands: HashMap<i64, HashMap<String, i64>> =
            players.iter().map(|uid| (*uid, HashMap::new())).collect();
        for (i, kind) in deck[..dealt_total].iter().enumerate() {
            let uid = players[i % players.len()];
            *hands
                .get_mut(&uid)
                .unwrap()
                .entry(kind.to_string())
                .or_insert(0) += 1;
        }
        let fronts: HashMap<i64, HashMap<String, i64>> =
            players.iter().map(|uid| (*uid, HashMap::new())).collect();
        let starter = players[0];
        Ok(MendouGame {
            players,
            hands,
            fronts,
            dealt_total,
            excluded_total,
            card: None,
            passer: None,
            holder: None,
            declaration: None,
            visited: HashSet::new(),
            starter,
            loser: None,
            last_result: None,
        })
    }

    pub fn finished(&self) -> bool {
        self.loser.is_some()
    }

    pub fn chain_active(&self) -> bool {
        self.card.is_some()
    }

    pub fn winners(&self) -> Vec<i64> {
        match self.loser {
            None => Vec::new(),
            Some(loser) => self
                .players
                .iter()
                .copied()
                .filter(|uid| *uid != loser)
                .collect(),
        }
    }

    pub fn hand_size(&self, user_id: i64) -> i64 {
        self.hands
            .get(&user_id)
            .map(|h| h.values().sum())
            .unwrap_or(0)
    }

    pub fn front_total(&self, user_id: i64) -> i64 {
        self.fronts
            .get(&user_id)
            .map(|f| f.values().sum())
            .unwrap_or(0)
    }

    /// 回す先が残っていなければ、引き取るしかない。
    pub fn must_accept(&self) -> bool {
        if !self.chain_active() {
            return false;
        }
        match self.holder {
            Some(holder) => self.pass_targets(holder).is_empty(),
            None => false,
        }
    }

    pub fn pass_targets(&self, user_id: i64) -> Vec<i64> {
        self.players
            .iter()
            .copied()
            .filter(|uid| {
                *uid != user_id && !self.visited.contains(uid) && Some(*uid) != self.holder
            })
            .collect()
    }

    /// チェーン開始者が手札を持っていなければ、その人が負けになる。
    pub fn check_starter_can_play(&mut self) -> bool {
        if !self.chain_active() && self.loser.is_none() && self.hand_size(self.starter) == 0 {
            self.loser = Some(self.starter);
            return false;
        }
        true
    }

    pub fn start_chain(
        &mut self,
        user_id: i64,
        kind: &str,
        target_id: i64,
        declaration: &str,
    ) -> bool {
        if self.finished() || self.chain_active() || user_id != self.starter {
            return false;
        }
        if self
            .hands
            .get(&user_id)
            .and_then(|h| h.get(kind))
            .copied()
            .unwrap_or(0)
            <= 0
        {
            return false;
        }
        if target_id == user_id || !self.players.contains(&target_id) {
            return false;
        }
        if !KINDS.contains(&declaration) {
            return false;
        }
        let hand = self.hands.get_mut(&user_id).unwrap();
        let left = hand.get_mut(kind).unwrap();
        *left -= 1;
        if *left <= 0 {
            hand.remove(kind);
        }
        self.card = Some(kind.to_string());
        self.passer = Some(user_id);
        self.holder = Some(target_id);
        self.declaration = Some(declaration.to_string());
        self.visited = HashSet::from([user_id]);
        true
    }

    pub fn peek(&self, user_id: i64) -> Option<&str> {
        if self.chain_active() && self.holder == Some(user_id) {
            self.card.as_deref()
        } else {
            None
        }
    }

    /// 中身を見たうえで、別の人へ宣言し直して回す。
    pub fn pass_on(&mut self, user_id: i64, target_id: i64, declaration: &str) -> bool {
        if !self.chain_active() || self.holder != Some(user_id) {
            return false;
        }
        if !KINDS.contains(&declaration) {
            return false;
        }
        if !self.pass_targets(user_id).contains(&target_id) {
            return false;
        }
        self.visited.insert(user_id);
        self.passer = Some(user_id);
        self.holder = Some(target_id);
        self.declaration = Some(declaration.to_string());
        true
    }

    /// 宣言の真偽を当てて引き取りを決める。チェーンを終了する。
    pub fn accept(&mut self, user_id: i64, guess_true: bool) -> Option<AcceptResult> {
        if !self.chain_active() || self.holder != Some(user_id) {
            return None;
        }
        let card = self.card.clone().unwrap();
        let declaration = self.declaration.clone().unwrap();
        let truth = declaration == card;
        let guessed_right = guess_true == truth;
        let taker = if guessed_right {
            self.passer.unwrap()
        } else {
            self.holder.unwrap()
        };
        *self
            .fronts
            .get_mut(&taker)
            .unwrap()
            .entry(card.clone())
            .or_insert(0) += 1;
        let result = AcceptResult {
            card: card.clone(),
            declaration,
            truth,
            guessed_right,
            taker,
        };
        self.last_result = Some(result.clone());
        self.card = None;
        self.passer = None;
        self.holder = None;
        self.declaration = None;
        self.visited = HashSet::new();
        self.starter = taker;
        if self.fronts[&taker][&card] >= LOSE_COUNT {
            self.loser = Some(taker);
        }
        Some(result)
    }
}

/// プレイヤーの表示ラベル（cog.py の `labels`）。参加順に「プレイヤーN」。
pub fn labels(game: &MendouGame) -> Vec<(i64, String)> {
    game.players
        .iter()
        .enumerate()
        .map(|(i, uid)| (*uid, format!("プレイヤー{}", i + 1)))
        .collect()
}

/// 状態テキスト（cog.py の `status_text`）。
pub fn status_text(game: &MendouGame) -> String {
    let names: HashMap<i64, String> = labels(game).into_iter().collect();
    let mut lines: Vec<String> = Vec::new();
    for uid in &game.players {
        lines.push(format!(
            "{} <@{}>: 手札{}枚／場{}枚",
            names[uid],
            uid,
            game.hand_size(*uid),
            game.front_total(*uid)
        ));
    }
    if let Some(r) = &game.last_result {
        let truth_text = if r.truth { "本当" } else { "嘘" };
        let guess_text = if r.guessed_right {
            "見抜きました！"
        } else {
            "騙されました…"
        };
        lines.push(format!(
            "\n直近の判定: カードは『{}』、宣言は{}でした。{}{} <@{}> が引き取りました。",
            r.card, truth_text, guess_text, names[&r.taker], r.taker
        ));
    }
    if game.chain_active() {
        let passer = game.passer.unwrap();
        let holder = game.holder.unwrap();
        lines.push(format!(
            "\n{} <@{}> が {} <@{}> に「これは『{}』だ」と言ってカードを渡しました。",
            names[&passer],
            passer,
            names[&holder],
            holder,
            game.declaration.as_deref().unwrap()
        ));
    } else if !game.finished() {
        lines.push(format!(
            "\n次にカードを渡すのは {} <@{}> です。",
            names[&game.starter], game.starter
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    // オラクル比較用にはコンストラクタを使わず状態を直接組む
    // （Python 側は rng.shuffle が恒等写像のスタブで採取した）。
    fn dealt_game() -> MendouGame {
        // Python: 山 [宿題×4, 残業×4, 掃除当番×4, ゴミ出し×4, ...] をシャッフルなしで
        // 3人に15枚配った結果（オラクル採取値）。
        let mut g = MendouGame {
            players: vec![10, 20, 30],
            hands: HashMap::new(),
            fronts: HashMap::new(),
            dealt_total: 15,
            excluded_total: 17,
            card: None,
            passer: None,
            holder: None,
            declaration: None,
            visited: HashSet::new(),
            starter: 10,
            loser: None,
            last_result: None,
        };
        let deal: [(i64, &[(&str, i64)]); 3] = [
            (
                10,
                &[("宿題", 2), ("残業", 1), ("掃除当番", 1), ("ゴミ出し", 1)],
            ),
            (
                20,
                &[("宿題", 1), ("残業", 2), ("掃除当番", 1), ("ゴミ出し", 1)],
            ),
            (
                30,
                &[("宿題", 1), ("残業", 1), ("掃除当番", 2), ("ゴミ出し", 1)],
            ),
        ];
        for (uid, kinds) in deal {
            g.hands.insert(
                uid,
                kinds.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            );
            g.fronts.insert(uid, HashMap::new());
        }
        g
    }

    #[test]
    fn deal_counts_with_real_shuffle() {
        // 実シャッフルでも配布総数・1人5枚・山の構成は保たれる
        let mut rng = StdRng::seed_from_u64(7);
        let g = MendouGame::new(&[10, 20, 30], &mut rng).unwrap();
        assert_eq!(g.dealt_total, 15);
        assert_eq!(g.excluded_total, 17);
        for uid in [10, 20, 30] {
            assert_eq!(g.hand_size(uid), 5);
        }
        let mut total: HashMap<String, i64> = HashMap::new();
        for h in g.hands.values() {
            for (k, v) in h {
                *total.entry(k.clone()).or_insert(0) += v;
            }
        }
        let dealt: i64 = total.values().sum();
        assert_eq!(dealt, 15);
        assert!(total.values().all(|v| *v <= COPIES as i64));
        assert_eq!(g.starter, 10);
    }

    #[test]
    fn too_few_players() {
        let mut rng = StdRng::seed_from_u64(1);
        assert_eq!(
            MendouGame::new(&[10], &mut rng).unwrap_err(),
            "2人以上必要です"
        );
    }

    #[test]
    fn chain_flow_and_accept() {
        // オラクル: start(10,宿題→20,宣言:残業) → pass(20→30,宣言:宿題) → accept(30,true)
        let mut g = dealt_game();
        assert!(g.start_chain(10, "宿題", 20, "残業"));
        assert_eq!(g.peek(20), Some("宿題"));
        assert_eq!(g.peek(10), None);
        assert!(!g.must_accept());
        assert!(g.pass_on(20, 30, "宿題"));
        assert!(g.must_accept());
        let res = g.accept(30, true).unwrap();
        assert_eq!(
            res,
            AcceptResult {
                card: "宿題".to_string(),
                declaration: "宿題".to_string(),
                truth: true,
                guessed_right: true,
                taker: 20,
            }
        );
        assert_eq!(g.fronts[&20]["宿題"], 1);
        assert_eq!(g.starter, 20);
        assert!(!g.chain_active());
        assert_eq!(
            status_text(&g),
            "プレイヤー1 <@10>: 手札4枚／場0枚\n\
             プレイヤー2 <@20>: 手札5枚／場1枚\n\
             プレイヤー3 <@30>: 手札5枚／場0枚\n\
             \n直近の判定: カードは『宿題』、宣言は本当でした。見抜きました！プレイヤー2 <@20> が引き取りました。\n\
             \n次にカードを渡すのは プレイヤー2 <@20> です。"
        );
    }

    #[test]
    fn status_text_during_chain() {
        let mut g = dealt_game();
        assert!(g.start_chain(10, "残業", 20, "掃除当番"));
        assert_eq!(
            status_text(&g),
            "プレイヤー1 <@10>: 手札4枚／場0枚\n\
             プレイヤー2 <@20>: 手札5枚／場0枚\n\
             プレイヤー3 <@30>: 手札5枚／場0枚\n\
             \nプレイヤー1 <@10> が プレイヤー2 <@20> に「これは『掃除当番』だ」と言ってカードを渡しました。"
        );
    }

    #[test]
    fn invalid_operations() {
        let mut g = dealt_game();
        assert!(g.start_chain(10, "残業", 20, "掃除当番"));
        assert!(!g.start_chain(20, "残業", 10, "宿題")); // チェーン中＆開始者でない
        assert_eq!(g.accept(10, true), None); // holder でない
        assert!(!g.pass_on(20, 10, "宿題")); // 訪問済みへは回せない

        let mut g2 = dealt_game();
        assert!(!g2.start_chain(10, "宿題", 20, "存在しない")); // 宣言が KINDS 外
        let mut g3 = dealt_game();
        assert!(!g3.start_chain(10, "修理", 20, "宿題")); // 手札に無い種類
        let mut g4 = dealt_game();
        assert!(!g4.start_chain(10, "宿題", 10, "宿題")); // 自分宛
        assert!(!g4.start_chain(10, "宿題", 99, "宿題")); // 参加者でない宛先
    }

    #[test]
    fn lose_by_four_fronts() {
        // オラクル: fronts[20][宿題]=3 の状態で嘘宣言を見抜けず 20 が引き取り負け
        let mut g = dealt_game();
        g.players = vec![10, 20];
        g.hands.retain(|uid, _| *uid != 30);
        g.fronts.retain(|uid, _| *uid != 30);
        g.fronts.get_mut(&20).unwrap().insert("宿題".to_string(), 3);
        assert!(g.start_chain(10, "宿題", 20, "残業"));
        let res = g.accept(20, true).unwrap();
        assert!(!res.truth);
        assert!(!res.guessed_right);
        assert_eq!(res.taker, 20);
        assert_eq!(g.loser, Some(20));
        assert_eq!(g.winners(), vec![10]);
        assert!(g.finished());
    }

    #[test]
    fn starter_without_hand_loses() {
        let mut g = dealt_game();
        g.hands.get_mut(&10).unwrap().clear();
        assert!(!g.check_starter_can_play());
        assert_eq!(g.loser, Some(10));
        // 手札があれば通常どおり
        let mut g2 = dealt_game();
        assert!(g2.check_starter_can_play());
        assert_eq!(g2.loser, None);
    }
}
