//! 「ライアーズダイス」（Perudo 系の伝統ダイスブラフゲーム）の純ロジック。
//! 元: core/game/liardice/liardice.py ＋ 表示テキストは core/game/liardice/cog.py
//!
//! 1の目はワイルド（宣言した値として数える。1そのものの宣言では1だけ数える）。
//! 宣言が本当なら指摘者が、嘘なら宣言者がダイスを1個失う。失った人が次の親。
//! ダイスを全て失うと脱落。最後に残った1人の勝ち。
//!
//! Python版の既定 RNG は SystemRandom（再現性なし）。ここでは呼び出し側が
//! 渡す RNG で振る（分布は同一）。

use rand::Rng;
use std::collections::HashMap;

/// cog 側の定数（core/game/liardice/cog.py）。
pub const GAME_ID: &str = "liardice";
pub const RECRUIT_SECONDS: u64 = 60;
pub const MIN_PLAYERS: usize = 2;
pub const MAX_PLAYERS: usize = 6;

/// 開始時のダイス数。
pub const DICE_START: i64 = 5;

/// 場の全ダイスのうち、宣言 face に該当する数（1は face!=1 のときワイルド）。
pub fn count_matching(all_dice: &[i64], face: i64) -> i64 {
    if face == 1 {
        all_dice.iter().filter(|d| **d == 1).count() as i64
    } else {
        all_dice.iter().filter(|d| **d == face || **d == 1).count() as i64
    }
}

/// 宣言 (個数, 値) が prev より強い正当な上げかどうか。
///
/// - 初回宣言（prev=None）は値2〜6・個数1以上。
/// - 値1以外同士: 個数を増やす、または個数同じで値を上げる。
/// - 値1へ移る: 個数は ceil(前個数/2) 以上。
/// - 値1から戻る: 個数は 前個数×2+1 以上で値2〜6。
pub fn is_legal_raise(prev: Option<(i64, i64)>, new: (i64, i64)) -> bool {
    let (count, face) = new;
    if count < 1 || !(1..=6).contains(&face) {
        return false;
    }
    let (pcount, pface) = match prev {
        None => return face != 1,
        Some(p) => p,
    };
    if pface == 1 {
        if face == 1 {
            return count > pcount;
        }
        return count > pcount * 2; // Python版: count >= pcount * 2 + 1
    }
    if face == 1 {
        return count >= (pcount + 1) / 2;
    }
    count > pcount || (count == pcount && face > pface)
}

/// challenge の判定結果。Python版 `challenge` の戻り値 dict に対応。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChallengeResult {
    pub bid: (i64, i64),
    pub bidder: i64,
    pub challenger: i64,
    pub actual: i64,
    pub bid_true: bool,
    pub loser: i64,
    /// 判定時点の全生存者の出目（参加順）。
    pub revealed: Vec<(i64, Vec<i64>)>,
    pub eliminated: bool,
}

#[derive(Debug, Clone)]
pub struct LiarDiceGame<R: Rng> {
    pub players: Vec<i64>,
    pub rng: R,
    pub dice_count: HashMap<i64, i64>,
    pub hands: HashMap<i64, Vec<i64>>,
    /// 現在の宣言 (個数, 値)。
    pub bid: Option<(i64, i64)>,
    pub bidder: Option<i64>,
    pub turn_index: usize,
    pub round_starter: Option<i64>,
    pub winner: Option<i64>,
    pub last_result: Option<ChallengeResult>,
}

impl<R: Rng> LiarDiceGame<R> {
    /// プレイヤー2人未満は Err（Python版は ValueError「2人以上必要です」）。
    pub fn new(players: &[i64], rng: R) -> Result<Self, &'static str> {
        if players.len() < 2 {
            return Err("2人以上必要です");
        }
        let players: Vec<i64> = players.to_vec();
        let dice_count: HashMap<i64, i64> = players.iter().map(|uid| (*uid, DICE_START)).collect();
        let mut game = LiarDiceGame {
            round_starter: Some(players[0]),
            players,
            rng,
            dice_count,
            hands: HashMap::new(),
            bid: None,
            bidder: None,
            turn_index: 0,
            winner: None,
            last_result: None,
        };
        game.roll_all();
        game.round_starter = Some(game.players[0]);
        Ok(game)
    }

    pub fn alive(&self) -> Vec<i64> {
        self.players
            .iter()
            .copied()
            .filter(|uid| self.dice_count.get(uid).copied().unwrap_or(0) > 0)
            .collect()
    }

    pub fn current(&self) -> i64 {
        self.players[self.turn_index % self.players.len()]
    }

    pub fn finished(&self) -> bool {
        self.winner.is_some()
    }

    pub fn total_dice(&self) -> i64 {
        self.dice_count.values().sum()
    }

    pub fn all_dice(&self) -> Vec<i64> {
        let mut out = Vec::new();
        for uid in self.alive() {
            out.extend_from_slice(self.hands.get(&uid).map(|v| v.as_slice()).unwrap_or(&[]));
        }
        out
    }

    fn roll_all(&mut self) {
        let mut hands: HashMap<i64, Vec<i64>> = HashMap::new();
        for uid in self.alive() {
            let n = self.dice_count[&uid];
            let rolls: Vec<i64> = (0..n).map(|_| self.rng.gen_range(1..=6)).collect();
            hands.insert(uid, rolls);
        }
        self.hands = hands;
    }

    fn set_turn_to(&mut self, user_id: i64) {
        self.turn_index = self.players.iter().position(|uid| *uid == user_id).unwrap();
    }

    fn advance_turn(&mut self) {
        for _ in 0..self.players.len() {
            self.turn_index = (self.turn_index + 1) % self.players.len();
            if self.dice_count[&self.current()] > 0 {
                return;
            }
        }
    }

    pub fn place_bid(&mut self, user_id: i64, count: i64, face: i64) -> bool {
        if self.finished() || user_id != self.current() {
            return false;
        }
        if self.bid.is_some() && self.bidder == Some(user_id) {
            return false;
        }
        if !is_legal_raise(self.bid, (count, face)) {
            return false;
        }
        self.bid = Some((count, face));
        self.bidder = Some(user_id);
        self.advance_turn();
        true
    }

    /// 「嘘だ！」で判定する。ダイスを失った人を返し、次のラウンドを開始する。
    pub fn challenge(&mut self, user_id: i64) -> Option<ChallengeResult> {
        if self.finished()
            || self.bid.is_none()
            || user_id != self.current()
            || self.bidder == Some(user_id)
        {
            return None;
        }
        let bid = self.bid.unwrap();
        let bidder = self.bidder.unwrap();
        let (count, face) = bid;
        let actual = count_matching(&self.all_dice(), face);
        let bid_true = actual >= count;
        let loser = if bid_true { user_id } else { bidder };
        let revealed: Vec<(i64, Vec<i64>)> = self
            .alive()
            .iter()
            .map(|uid| (*uid, self.hands.get(uid).cloned().unwrap_or_default()))
            .collect();
        *self.dice_count.get_mut(&loser).unwrap() -= 1;
        let result = ChallengeResult {
            bid,
            bidder,
            challenger: user_id,
            actual,
            bid_true,
            loser,
            revealed,
            eliminated: self.dice_count[&loser] <= 0,
        };
        self.last_result = Some(result.clone());
        let alive = self.alive();
        if alive.len() == 1 {
            self.winner = Some(alive[0]);
            return Some(result);
        }
        self.bid = None;
        self.bidder = None;
        self.roll_all();
        // 次の親はダイスを失った人（脱落していたら次の生存者）
        let starter = if self.dice_count[&loser] > 0 {
            loser
        } else {
            self.next_alive(loser)
        };
        self.round_starter = Some(starter);
        self.set_turn_to(starter);
        Some(result)
    }

    fn next_alive(&self, user_id: i64) -> i64 {
        let i = self.players.iter().position(|uid| *uid == user_id).unwrap();
        for step in 1..=self.players.len() {
            let cand = self.players[(i + step) % self.players.len()];
            if self.dice_count[&cand] > 0 {
                return cand;
            }
        }
        user_id
    }
}

/// ダイスの目の絵文字（cog.py の `FACE_EMOJI`）。
pub fn face_emoji(d: i64) -> &'static str {
    match d {
        1 => "⚀",
        2 => "⚁",
        3 => "⚂",
        4 => "⚃",
        5 => "⚄",
        6 => "⚅",
        _ => "",
    }
}

/// 出目の表示（cog.py の `dice_text`）。昇順に並べて絵文字でつなぐ。
pub fn dice_text(dice: &[i64]) -> String {
    let mut sorted: Vec<i64> = dice.to_vec();
    sorted.sort();
    sorted
        .iter()
        .map(|d| face_emoji(*d))
        .collect::<Vec<_>>()
        .join(" ")
}

/// 状態テキスト（cog.py の `status_text`）。
pub fn status_text<R: Rng>(game: &LiarDiceGame<R>) -> String {
    let mut lines: Vec<String> = Vec::new();
    for uid in &game.players {
        let count = game.dice_count.get(uid).copied().unwrap_or(0);
        let mark = if count <= 0 {
            "💀脱落".to_string()
        } else {
            format!("🎲×{}", count)
        };
        lines.push(format!("<@{}>: {}", uid, mark));
    }
    match game.bid {
        Some((count, face)) => {
            lines.push(format!(
                "\n現在の宣言: <@{}> が「{}の目が{}個」",
                game.bidder.unwrap(),
                face,
                count
            ));
        }
        None => lines.push("\nまだ宣言がありません。".to_string()),
    }
    if !game.finished() {
        lines.push(format!("手番は <@{}> です。", game.current()));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::collections::VecDeque;

    /// gen_range(1..=6) が脚本どおりの目を返す RNG。
    /// rand 0.8 の UniformInt は Lemire 法（乗算の高位ビット）で抽選するため、
    /// 各目の区間の中央値を返す。
    #[derive(Debug, Clone)]
    struct ScriptRng {
        seq: VecDeque<u64>,
    }

    impl ScriptRng {
        fn from_faces(faces: &[i64]) -> Self {
            ScriptRng {
                seq: faces
                    .iter()
                    .map(|f| {
                        let k = (f - 1) as u128;
                        (((2 * k + 1) * (1u128 << 64)) / 12) as u64
                    })
                    .collect(),
            }
        }
    }

    impl rand::RngCore for ScriptRng {
        fn next_u32(&mut self) -> u32 {
            self.next_u64() as u32
        }
        fn next_u64(&mut self) -> u64 {
            self.seq.pop_front().unwrap_or(0)
        }
        fn fill_bytes(&mut self, dest: &mut [u8]) {
            for b in dest.iter_mut() {
                *b = self.next_u64() as u8;
            }
        }
        fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand::Error> {
            self.fill_bytes(dest);
            Ok(())
        }
    }

    #[test]
    fn count_matching_table() {
        // Python 原本の実行結果（オラクル）
        let dice = [1, 1, 2, 3, 6];
        let got: Vec<i64> = (1..=6).map(|f| count_matching(&dice, f)).collect();
        assert_eq!(got, [2, 3, 3, 2, 2, 3]);
        let dice = [5, 5, 5];
        let got: Vec<i64> = (1..=6).map(|f| count_matching(&dice, f)).collect();
        assert_eq!(got, [0, 0, 0, 0, 3, 0]);
        let got: Vec<i64> = (1..=6).map(|f| count_matching(&[], f)).collect();
        assert_eq!(got, [0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn legal_raise_table() {
        // 初回宣言
        assert!(!is_legal_raise(None, (1, 1)));
        assert!(is_legal_raise(None, (1, 2)));
        assert!(is_legal_raise(None, (3, 6)));
        assert!(!is_legal_raise(None, (0, 3)));
        // 通常の上げ (3,4) から
        let prev = Some((3, 4));
        assert!(is_legal_raise(prev, (4, 2)));
        assert!(is_legal_raise(prev, (3, 5)));
        assert!(!is_legal_raise(prev, (3, 4)));
        assert!(!is_legal_raise(prev, (2, 6)));
        assert!(is_legal_raise(prev, (2, 1))); // ceil(3/2)=2
        assert!(!is_legal_raise(prev, (1, 1)));
        assert!(is_legal_raise(prev, (3, 1)));
        assert!(is_legal_raise(prev, (4, 1)));
        // 1の宣言 (4,1) から
        let prev = Some((4, 1));
        assert!(is_legal_raise(prev, (5, 1)));
        assert!(!is_legal_raise(prev, (4, 1)));
        assert!(is_legal_raise(prev, (9, 2))); // 4*2+1
        assert!(!is_legal_raise(prev, (8, 2)));
        assert!(is_legal_raise(prev, (9, 6)));
        // (5,3) から 1 へ: ceil(5/2)=3
        let prev = Some((5, 3));
        assert!(is_legal_raise(prev, (3, 1)));
        assert!(!is_legal_raise(prev, (2, 1)));
    }

    #[test]
    fn too_few_players() {
        assert_eq!(
            LiarDiceGame::new(&[10], ScriptRng::from_faces(&[])).unwrap_err(),
            "2人以上必要です"
        );
    }

    #[test]
    fn scripted_game_round() {
        // オラクル採取の脚本: 初期ロール→宣言→チャレンジ→再ロール
        let faces = [
            1, 2, 3, 4, 5, // p10
            6, 6, 6, 1, 2, // p20
            3, 3, 3, 3, 3, // p30
            // チャレンジ後の再ロール (p10:5, p20:5, p30:4)
            2, 2, 2, 2, 2, 4, 4, 4, 4, 5, 5, 5, 5, 5,
        ];
        let mut g = LiarDiceGame::new(&[10, 20, 30], ScriptRng::from_faces(&faces)).unwrap();
        assert_eq!(g.hands[&10], [1, 2, 3, 4, 5]);
        assert_eq!(g.hands[&20], [6, 6, 6, 1, 2]);
        assert_eq!(g.hands[&30], [3, 3, 3, 3, 3]);
        assert_eq!(g.current(), 10);
        assert_eq!(g.round_starter, Some(10));
        assert_eq!(g.total_dice(), 15);
        assert_eq!(g.all_dice(), [1, 2, 3, 4, 5, 6, 6, 6, 1, 2, 3, 3, 3, 3, 3]);

        assert!(!g.place_bid(20, 1, 2)); // 手番でない
        assert!(!g.place_bid(10, 1, 1)); // 初回は1の目を宣言できない
        assert!(g.place_bid(10, 2, 6));
        assert_eq!(g.bid, Some((2, 6)));
        assert_eq!(g.bidder, Some(10));
        assert_eq!(g.current(), 20);
        assert!(!g.place_bid(20, 2, 6)); // 上げになっていない
        assert!(g.place_bid(20, 3, 6));
        assert_eq!(g.challenge(20), None); // 宣言者本人はチャレンジできない
        let res = g.challenge(30).unwrap();
        assert_eq!(res.bid, (3, 6));
        assert_eq!(res.bidder, 20);
        assert_eq!(res.challenger, 30);
        assert_eq!(res.actual, 5); // 6が3個 + 1が2個（ワイルド）
        assert!(res.bid_true);
        assert_eq!(res.loser, 30); // 本当だったので指摘者が失う
        assert!(!res.eliminated);
        assert_eq!(
            res.revealed,
            [
                (10, vec![1, 2, 3, 4, 5]),
                (20, vec![6, 6, 6, 1, 2]),
                (30, vec![3, 3, 3, 3, 3]),
            ]
        );
        // 次ラウンド: 失った人が親、ダイスは振り直し
        assert_eq!(g.dice_count[&30], 4);
        assert_eq!(g.round_starter, Some(30));
        assert_eq!(g.current(), 30);
        assert_eq!(g.bid, None);
        assert_eq!(g.hands[&10], [2, 2, 2, 2, 2]);
        assert_eq!(g.hands[&20], [4, 4, 4, 4, 5]);
        assert_eq!(g.hands[&30], [5, 5, 5, 5]);
        assert_eq!(
            status_text(&g),
            "<@10>: 🎲×5\n<@20>: 🎲×5\n<@30>: 🎲×4\n\nまだ宣言がありません。\n手番は <@30> です。"
        );
    }

    #[test]
    fn elimination_and_winner() {
        // 2人・残り1個同士の終盤を直接組んで勝敗を確認する
        let mut g = LiarDiceGame::new(&[10, 20], StdRng::seed_from_u64(5)).unwrap();
        g.dice_count.insert(10, 1);
        g.dice_count.insert(20, 1);
        g.hands.insert(10, vec![2]);
        g.hands.insert(20, vec![3]);
        g.turn_index = 0;
        assert!(g.place_bid(10, 1, 2));
        // 20 がチャレンジ: 2の目は場に1個 → 宣言は本当 → 20 が脱落し 10 の勝ち
        let res = g.challenge(20).unwrap();
        assert!(res.bid_true);
        assert_eq!(res.loser, 20);
        assert!(res.eliminated);
        assert_eq!(g.winner, Some(10));
        assert!(g.finished());
        assert!(!g.place_bid(10, 1, 3));
    }

    #[test]
    fn dice_text_sorts() {
        assert_eq!(dice_text(&[3, 1, 6, 1]), "⚀ ⚀ ⚂ ⚅");
        assert_eq!(dice_text(&[]), "");
    }
}
