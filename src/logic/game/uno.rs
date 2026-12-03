//! UNO のデッキ・手札・ルール判定。元: core/game/uno/cog.py の UnoGame（ルール部）
//! ＋ core/game/uno/board.py の parse_card
//!
//! Discord 配線・盤面/手札画像・UNO宣言タイマー・復旧スナップショットは対象外。
//! カード文字列は原本どおり "赤の5" / "青のSkip" / "黄のReverse" / "緑の+2" /
//! "Wild" / "Wild+4"。プラスカードは同種でのみ対抗できる累積ルール。
//! カードを出す処理は `play_card` に集約し、効果（Skip/Reverse/+2/Wild系）と
//! 手番の進め方を原本の UI 側処理（CardSelect.process_card_effect 等）どおり再現する。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

pub const COLORS: [&str; 4] = ["赤", "青", "黄", "緑"];

/// カード文字列 → (色, 値)。ワイルド系は色 None。元: board.py の parse_card。
pub fn parse_card(card: &str) -> (Option<String>, String) {
    if card == "Wild" || card == "Wild+4" {
        return (None, card.to_string());
    }
    if let Some(pos) = card.find('の') {
        return (
            Some(card[..pos].to_string()),
            card[pos + 'の'.len_utf8()..].to_string(),
        );
    }
    (None, card.to_string())
}

/// UNO 1対局の状態とルール。原本 `UnoGame`。
pub struct UnoGame {
    pub channel_id: i64,
    pub host_id: i64,
    pub players: Vec<i64>,
    pub hands: HashMap<i64, Vec<String>>,
    pub deck: Vec<String>,
    pub discard_pile: Vec<String>,
    pub current_player_idx: usize,
    /// 1: 正順, -1: 逆順
    pub direction: i64,
    pub is_started: bool,
    /// ワイルド等で指定された現在の色
    pub current_color: Option<String>,
    /// 累積しているドロー枚数
    pub pending_draw_count: u32,
    /// 現在累積中のカードタイプ ("+2" または "Wild+4")
    pub active_plus_type: Option<String>,
}

impl UnoGame {
    pub fn new(channel_id: i64, host_id: i64) -> Self {
        Self {
            channel_id,
            host_id,
            players: Vec::new(),
            hands: HashMap::new(),
            deck: Vec::new(),
            discard_pile: Vec::new(),
            current_player_idx: 0,
            direction: 1,
            is_started: false,
            current_color: None,
            pending_draw_count: 0,
            active_plus_type: None,
        }
    }

    /// 108枚の山札を構築してシャッフルする。原本 `setup_deck()`。
    /// 各色: 0 は1枚、それ以外（1-9, Skip, Reverse, +2）は2枚。Wild/Wild+4 は各4枚。
    pub fn setup_deck<R: Rng>(&mut self, rng: &mut R) {
        let numbers: Vec<String> = (0..10)
            .map(|i| i.to_string())
            .chain(["Skip".to_string(), "Reverse".to_string(), "+2".to_string()])
            .collect();
        self.deck = Vec::with_capacity(108);
        for color in COLORS {
            for num in &numbers {
                let count = if num == "0" { 1 } else { 2 };
                for _ in 0..count {
                    self.deck.push(format!("{color}の{num}"));
                }
            }
        }
        for spec in ["Wild", "Wild+4"] {
            for _ in 0..4 {
                self.deck.push(spec.to_string());
            }
        }
        self.deck.shuffle(rng);
    }

    /// 山札から count 枚引いて手札に加える。引いたカードを返す。原本 `draw_card()`。
    /// 山札が尽きたら、場札のトップ1枚を残して捨て札を山札に戻しシャッフルする。
    pub fn draw_card<R: Rng>(&mut self, rng: &mut R, player_id: i64, count: usize) -> Vec<String> {
        let mut drawn = Vec::new();
        for _ in 0..count {
            if self.deck.is_empty() {
                if self.discard_pile.len() > 1 {
                    let top = self.discard_pile.pop().unwrap();
                    self.deck = self.discard_pile.clone();
                    self.discard_pile = vec![top];
                    self.deck.shuffle(rng);
                } else {
                    break;
                }
            }
            if let Some(card) = self.deck.pop() {
                drawn.push(card);
            }
        }
        self.hands
            .entry(player_id)
            .or_default()
            .extend(drawn.iter().cloned());
        drawn
    }

    /// ルール上出すことができるカードを絞り込む。原本 `get_playable_cards()`。
    pub fn get_playable_cards(&self, player_id: i64) -> Vec<String> {
        let hand = self.hands.get(&player_id).cloned().unwrap_or_default();
        if self.discard_pile.is_empty() {
            return hand;
        }
        let top_card = self.discard_pile.last().unwrap().clone();
        // プラスカード累積中は同じプラスカードしか出せない（対抗ルール）
        if self.pending_draw_count > 0 {
            if let Some(plus) = &self.active_plus_type {
                return hand
                    .iter()
                    .filter(|card| {
                        if plus == "+2" {
                            card.contains("+2")
                        } else if plus == "Wild+4" {
                            *card == "Wild+4"
                        } else {
                            false
                        }
                    })
                    .cloned()
                    .collect();
            }
        }
        let (top_color, top_value) = parse_card(&top_card);
        let target_color = self.current_color.clone().or(top_color);
        let mut playable = Vec::new();
        for card in &hand {
            if card == "Wild" || card == "Wild+4" {
                playable.push(card.clone());
                continue;
            }
            let (c_color, c_value) = parse_card(card);
            if c_color.is_some() && (c_color == target_color || c_value == top_value) {
                playable.push(card.clone());
            }
        }
        playable
    }

    /// 次の手番のインデックス。原本 `next_turn_idx()`。
    pub fn next_turn_idx(&self, steps: i64) -> usize {
        let n = self.players.len() as i64;
        (self.current_player_idx as i64 + self.direction * steps).rem_euclid(n) as usize
    }

    pub fn advance_turn(&mut self, steps: i64) {
        self.current_player_idx = self.next_turn_idx(steps);
    }

    /// 対局開始: 山札を作り各プレイヤーに7枚配り、最初の場札をめくる。
    /// 最初の場札がワイルド系なら山札の底に戻してシャッフルし直す（原本
    /// start_uno_game の処理）。戻り値は最初の場札。
    pub fn start_game<R: Rng>(&mut self, rng: &mut R) -> String {
        self.is_started = true;
        self.setup_deck(rng);
        let players = self.players.clone();
        for pid in players {
            self.hands.entry(pid).or_default();
            self.draw_card(rng, pid, 7);
        }
        let mut first = self.deck.pop().unwrap();
        while first == "Wild" || first == "Wild+4" {
            self.deck.insert(0, first);
            self.deck.shuffle(rng);
            first = self.deck.pop().unwrap();
        }
        self.discard_pile.push(first.clone());
        if let (Some(color), _) = parse_card(&first) {
            self.current_color = Some(color);
        }
        first
    }

    /// 累積ペナルティを引き取って手番を進める（対抗カードがない場合）。
    /// 引いた枚数を返す。原本 CardSelect の DRAW_PUNISH 処理。
    pub fn take_pending_draw<R: Rng>(&mut self, rng: &mut R, player_id: i64) -> u32 {
        let count = self.pending_draw_count;
        self.draw_card(rng, player_id, count as usize);
        self.pending_draw_count = 0;
        self.active_plus_type = None;
        self.advance_turn(1);
        count
    }

    /// 1枚引いてパスする。引いたカード（あれば）を返す。原本の DRAW_PASS 処理。
    pub fn draw_and_pass<R: Rng>(&mut self, rng: &mut R, player_id: i64) -> Option<String> {
        let drawn = self.draw_card(rng, player_id, 1);
        let card = drawn.into_iter().next();
        self.advance_turn(1);
        card
    }
}

/// `play_card` の結果種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayOutcome {
    /// 通常カード（手番が1つ進んだ）
    Normal,
    /// Skip（次のプレイヤーが飛ばされた）
    Skipped,
    /// Reverse（2人時はスキップ扱い、それ以外は逆回転）
    Reversed,
    /// +2 / Wild+4 でドロー累積が発生した
    Stacked,
    /// Wild（色指定待ち。手番はまだ進んでいない）
    NeedsColor,
    /// このカードで手札が空になった（勝ち）
    Won,
    /// 出せないカードだった（状態は変わらない）
    Invalid,
}

/// 手番プレイヤーがカードを1枚出す。原本 CardSelect.callback のカード出し処理と
/// process_card_effect / WildColorView.apply_color の効果処理を合わせたもの。
///
/// - Wild 系は色指定が別フェーズのため、その場では手番を進めず `NeedsColor` を
///   返す。色が決まったら `choose_wild_color` を呼ぶこと。
/// - 手札が空になった場合は効果処理より先に勝ちが確定する（原本 process_card_effect
///   冒頭のチェック。ただし Wild 系は色指定→apply_color 内で勝ち判定する原本の
///   流れに合わせ、Wild で上がった場合は choose_wild_color で Won になる）。
pub fn play_card(game: &mut UnoGame, player_id: i64, card: &str) -> PlayOutcome {
    if !game.get_playable_cards(player_id).iter().any(|c| c == card) {
        return PlayOutcome::Invalid;
    }
    let hand = game.hands.get_mut(&player_id).unwrap();
    let pos = hand.iter().position(|c| c == card).unwrap();
    hand.remove(pos);
    game.discard_pile.push(card.to_string());
    game.current_color = None;

    if card == "Wild" || card == "Wild+4" {
        if card == "Wild+4" {
            game.pending_draw_count += 4;
            game.active_plus_type = Some("Wild+4".to_string());
        }
        return PlayOutcome::NeedsColor;
    }
    apply_card_effect(game, card)
}

/// Wild 系の色指定を確定する。原本 WildColorView.apply_color。
/// 手番を1つ進める。出した人の手札が空なら Won。
pub fn choose_wild_color(game: &mut UnoGame, player_id: i64, color: &str) -> PlayOutcome {
    game.current_color = Some(color.to_string());
    game.advance_turn(1);
    if game
        .hands
        .get(&player_id)
        .map(|h| h.is_empty())
        .unwrap_or(false)
    {
        return PlayOutcome::Won;
    }
    PlayOutcome::Normal
}

fn apply_card_effect(game: &mut UnoGame, card: &str) -> PlayOutcome {
    let current = game.players[game.current_player_idx];
    if game
        .hands
        .get(&current)
        .map(|h| h.is_empty())
        .unwrap_or(false)
    {
        return PlayOutcome::Won;
    }
    if card.contains("Skip") {
        game.advance_turn(2);
        PlayOutcome::Skipped
    } else if card.contains("Reverse") {
        if game.players.len() == 2 {
            game.advance_turn(2);
        } else {
            game.direction *= -1;
            game.advance_turn(1);
        }
        PlayOutcome::Reversed
    } else if card.contains("+2") {
        game.pending_draw_count += 2;
        game.active_plus_type = Some("+2".to_string());
        game.advance_turn(1);
        PlayOutcome::Stacked
    } else {
        game.advance_turn(1);
        PlayOutcome::Normal
    }
}

/// ワイルドの色を自動で選ぶ（時間切れ時）: 手札に一番多い色。
/// 同数なら COLORS の並び順で先の色（Python の max の仕様）。原本 WildColorView.on_timeout。
pub fn auto_choose_color(hand: &[String]) -> &'static str {
    let mut best = COLORS[0];
    let mut best_count = 0usize;
    for color in COLORS {
        let prefix = format!("{color}の");
        let count = hand.iter().filter(|c| c.starts_with(&prefix)).count();
        if count > best_count {
            best_count = count;
            best = color;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn game_with(players: &[i64], hands: Vec<(i64, &str)>, top: &str) -> UnoGame {
        let mut g = UnoGame::new(1, 99);
        g.players = players.to_vec();
        g.hands = hands
            .into_iter()
            .map(|(u, h)| (u, h.split_whitespace().map(|s| s.to_string()).collect()))
            .collect();
        if !top.is_empty() {
            g.discard_pile = vec![top.to_string()];
        }
        g.is_started = true;
        g
    }

    #[test]
    fn parse_card_oracle() {
        assert_eq!(
            parse_card("赤の5"),
            (Some("赤".to_string()), "5".to_string())
        );
        assert_eq!(parse_card("Wild"), (None, "Wild".to_string()));
        assert_eq!(parse_card("Wild+4"), (None, "Wild+4".to_string()));
        assert_eq!(
            parse_card("青のSkip"),
            (Some("青".to_string()), "Skip".to_string())
        );
    }

    // 期待値は Python 原本 (core/game/uno/cog.py) を実行して取得したオラクル。
    #[test]
    fn deck_composition_oracle() {
        let mut g = UnoGame::new(1, 99);
        let mut rng = StdRng::seed_from_u64(0);
        g.setup_deck(&mut rng);
        assert_eq!(g.deck.len(), 108);
        let count = |name: &str| g.deck.iter().filter(|c| *c == name).count();
        assert_eq!(count("赤の0"), 1);
        assert_eq!(count("赤の5"), 2);
        assert_eq!(count("赤のSkip"), 2);
        assert_eq!(count("Wild"), 4);
        assert_eq!(count("Wild+4"), 4);
        let uniq: std::collections::HashSet<_> = g.deck.iter().collect();
        assert_eq!(uniq.len(), 54);
    }

    #[test]
    fn playable_oracle() {
        let hand = "赤の5 青の3 Wild 緑のSkip 黄の+2";
        let mut g = game_with(&[1, 2], vec![(1, hand), (2, "")], "赤の7");
        assert_eq!(g.get_playable_cards(1), vec!["赤の5", "Wild"]);
        g.discard_pile = vec!["青の5".to_string()];
        assert_eq!(g.get_playable_cards(1), vec!["赤の5", "青の3", "Wild"]);
        // 色指定がある場合も数字一致は有効（原本オラクル）
        g.current_color = Some("緑".to_string());
        assert_eq!(g.get_playable_cards(1), vec!["赤の5", "Wild", "緑のSkip"]);
        // Wild が場で色未指定なら出せるのは Wild 系だけ
        g.current_color = None;
        g.discard_pile = vec!["Wild".to_string()];
        assert_eq!(g.get_playable_cards(1), vec!["Wild"]);
        // 累積中は同種のみ
        g.discard_pile = vec!["赤の7".to_string()];
        g.hands
            .insert(1, vec!["赤の+2".into(), "Wild+4".into(), "赤の5".into()]);
        g.pending_draw_count = 4;
        g.active_plus_type = Some("Wild+4".to_string());
        assert_eq!(g.get_playable_cards(1), vec!["Wild+4"]);
        g.active_plus_type = Some("+2".to_string());
        assert_eq!(g.get_playable_cards(1), vec!["赤の+2"]);
    }

    #[test]
    fn reshuffle_oracle() {
        let mut g = UnoGame::new(1, 99);
        g.players = vec![1];
        g.hands = [(1, Vec::new())].into_iter().collect();
        g.deck = Vec::new();
        g.discard_pile = vec!["赤の1".into(), "赤の2".into(), "赤の3".into()];
        let mut rng = StdRng::seed_from_u64(1);
        let drawn = g.draw_card(&mut rng, 1, 2);
        assert_eq!(drawn.len(), 2);
        assert_eq!(g.deck.len(), 0);
        assert_eq!(g.discard_pile, vec!["赤の3"]);
        assert_eq!(g.hands[&1].len(), 2);
        // 捨て札が1枚だけならそれ以上引けない
        let drawn = g.draw_card(&mut rng, 1, 1);
        assert!(drawn.is_empty());
    }

    #[test]
    fn next_turn_oracle() {
        let mut g = UnoGame::new(1, 99);
        g.players = vec![10, 20, 30];
        g.current_player_idx = 2;
        g.direction = 1;
        assert_eq!(g.next_turn_idx(1), 0);
        assert_eq!(g.next_turn_idx(2), 1);
        g.direction = -1;
        assert_eq!(g.next_turn_idx(1), 1);
        assert_eq!(g.next_turn_idx(2), 0);
    }

    #[test]
    fn play_effects() {
        // Skip: 次のプレイヤーが飛ぶ
        let mut g = game_with(
            &[1, 2, 3],
            vec![(1, "赤のSkip 青の1"), (2, "赤の2"), (3, "赤の3")],
            "赤の7",
        );
        assert_eq!(play_card(&mut g, 1, "赤のSkip"), PlayOutcome::Skipped);
        assert_eq!(g.current_player_idx, 2);
        // Reverse（3人）: 逆回転して1つ進む
        let mut g = game_with(
            &[1, 2, 3],
            vec![(1, "赤のReverse 青の1"), (2, "赤の2"), (3, "赤の3")],
            "赤の7",
        );
        assert_eq!(play_card(&mut g, 1, "赤のReverse"), PlayOutcome::Reversed);
        assert_eq!(g.direction, -1);
        assert_eq!(g.current_player_idx, 2); // -1 方向に1つ: 0 -> 2
                                             // Reverse（2人）: スキップ扱い（方向は変わらない）
        let mut g = game_with(
            &[1, 2],
            vec![(1, "赤のReverse 青の1"), (2, "赤の2")],
            "赤の7",
        );
        assert_eq!(play_card(&mut g, 1, "赤のReverse"), PlayOutcome::Reversed);
        assert_eq!(g.direction, 1);
        assert_eq!(g.current_player_idx, 0);
        // +2: 累積して次の人へ。対抗でさらに累積
        let mut g = game_with(
            &[1, 2],
            vec![(1, "赤の+2 青の1"), (2, "青の+2 赤の9")],
            "赤の7",
        );
        assert_eq!(play_card(&mut g, 1, "赤の+2"), PlayOutcome::Stacked);
        assert_eq!(g.pending_draw_count, 2);
        assert_eq!(g.current_player_idx, 1);
        assert_eq!(play_card(&mut g, 2, "青の+2"), PlayOutcome::Stacked);
        assert_eq!(g.pending_draw_count, 4);
        assert_eq!(g.current_player_idx, 0);
        // 対抗できない側は累積分を引き取る
        let mut rng = StdRng::seed_from_u64(5);
        g.deck = (0..10).map(|i| format!("緑の{}", i % 10)).collect();
        assert_eq!(g.take_pending_draw(&mut rng, 1), 4);
        assert_eq!(g.pending_draw_count, 0);
        assert_eq!(g.active_plus_type, None);
        assert_eq!(g.hands[&1].len(), 1 + 4);
        assert_eq!(g.current_player_idx, 1);
        // 出せないカードは Invalid で状態不変
        let mut g = game_with(&[1, 2], vec![(1, "青の3"), (2, "赤の2")], "赤の7");
        assert_eq!(play_card(&mut g, 1, "青の3"), PlayOutcome::Invalid);
        assert_eq!(g.hands[&1].len(), 1);
        assert_eq!(g.current_player_idx, 0);
    }

    #[test]
    fn play_wild_flow_and_win() {
        // Wild+4: 色指定待ち → 色確定で手番が進み、累積は残る
        let mut g = game_with(&[1, 2], vec![(1, "Wild+4 青の1"), (2, "赤の2")], "赤の7");
        assert_eq!(play_card(&mut g, 1, "Wild+4"), PlayOutcome::NeedsColor);
        assert_eq!(g.pending_draw_count, 4);
        assert_eq!(g.current_player_idx, 0); // まだ進まない
        assert_eq!(choose_wild_color(&mut g, 1, "青"), PlayOutcome::Normal);
        assert_eq!(g.current_color, Some("青".to_string()));
        assert_eq!(g.current_player_idx, 1);
        // 最後の1枚を出したら勝ち（通常カード）
        let mut g = game_with(&[1, 2], vec![(1, "赤の5"), (2, "赤の2")], "赤の7");
        assert_eq!(play_card(&mut g, 1, "赤の5"), PlayOutcome::Won);
        // Wild で上がる場合は色確定時に勝ち
        let mut g = game_with(&[1, 2], vec![(1, "Wild"), (2, "赤の2")], "赤の7");
        assert_eq!(play_card(&mut g, 1, "Wild"), PlayOutcome::NeedsColor);
        assert_eq!(choose_wild_color(&mut g, 1, "赤"), PlayOutcome::Won);
    }

    #[test]
    fn start_game_deals_seven_and_flips_non_wild() {
        let mut g = UnoGame::new(1, 99);
        g.players = vec![1, 2, 3];
        g.hands = [(1, vec![]), (2, vec![]), (3, vec![])]
            .into_iter()
            .collect();
        let mut rng = StdRng::seed_from_u64(42);
        let first = g.start_game(&mut rng);
        assert!(g.is_started);
        for pid in [1, 2, 3] {
            assert_eq!(g.hands[&pid].len(), 7);
        }
        assert_ne!(first, "Wild");
        assert_ne!(first, "Wild+4");
        assert_eq!(g.discard_pile, vec![first.clone()]);
        assert_eq!(g.deck.len(), 108 - 21 - 1);
        // 最初の場札の色が current_color になる（原本仕様）
        assert_eq!(g.current_color, parse_card(&first).0);
    }

    #[test]
    fn auto_color_picks_most_common() {
        let hand: Vec<String> = ["赤の1", "赤の2", "青の3", "緑の+2", "赤のSkip"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(auto_choose_color(&hand), "赤");
        // 同数なら COLORS の先の色（Python の max 仕様）
        let hand: Vec<String> = ["青の1", "赤の2"].iter().map(|s| s.to_string()).collect();
        assert_eq!(auto_choose_color(&hand), "赤");
        assert_eq!(auto_choose_color(&[]), "赤");
    }
}
