//! ブラフ（チート / BS、3〜6人）のルールモジュール。
//! カード表現: id 0〜51（suit = floor(id/13)、rank = (id % 13) + 1）。
//! 手番は場のランク順（A→2→…→K→A…）に進む。手番の人は伏せて1〜3枚を出し、
//! 今のランクを宣言したことになる（実際のカードは何でもよい＝ブラフ可）。
//! 次の手番の人は、カードを出す前に直前の宣言へチャレンジできる。
//! チャレンジで開示し、宣言どおりならチャレンジャーが、嘘なら出した人が場の山をすべて引き取る。
//! その後はランクを A に戻し、チャレンジで勝った人から再開する。
//! 手札を出し切った人は「上がり候補」になり、次の人がチャレンジせずにカードを出した時点で上がりが確定する。
//! 上がりが確定した順に順位が付く。最後まで残った1人が最下位。
//! 退出した人は脱落（手札は場から除外、順位は付かない）。
//!
//! 原本: deshihito/BOT web/lib/online/games/cheat.ts
//! 状態: { players, hands, pile, turn, expectedRank, candidate, finishOrder,
//!         lastPlace, finished, leftSeats, lastReveal, log }

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Cheat;
pub static CHEAT: Cheat = Cheat;

/// カード id のランク（1=A 〜 13=K）。
pub fn cheat_rank_of(id: i64) -> i64 {
    (id % 13) + 1
}

pub fn cheat_sort_hand(hand: &[i64]) -> Vec<i64> {
    let mut sorted: Vec<i64> = hand.to_vec();
    sorted.sort_by(|a, b| cheat_rank_of(*a).cmp(&cheat_rank_of(*b)).then(a.cmp(b)));
    sorted
}

fn seat_list(state: &Value, key: &str) -> Vec<i64> {
    state[key]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default()
}

fn is_in_game(state: &Value, seat: i64) -> bool {
    !seat_list(state, "finishOrder").contains(&seat)
        && !seat_list(state, "leftSeats").contains(&seat)
}

fn in_game_seats(state: &Value) -> Vec<i64> {
    let n = state["players"]
        .as_array()
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    (0..n).filter(|s| is_in_game(state, *s)).collect()
}

/// 意思決定できる人（ゲーム内かつ上がり候補でない人）。
fn decider_seats(state: &Value) -> Vec<i64> {
    let candidate = state["candidate"].as_i64();
    in_game_seats(state)
        .into_iter()
        .filter(|s| Some(*s) != candidate)
        .collect()
}

fn next_decider(state: &Value, from: i64) -> Option<i64> {
    let n = state["players"]
        .as_array()
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    for step in 1..=n {
        let s = (from + step) % n;
        if is_in_game(state, s) && state["candidate"].as_i64() != Some(s) {
            return Some(s);
        }
    }
    None
}

fn push_log(state: &mut Value, entry: Value) {
    let mut log: Vec<Value> = state["log"].as_array().cloned().unwrap_or_default();
    log.push(entry);
    let keep_from = log.len().saturating_sub(24);
    state["log"] = json!(log[keep_from..].to_vec());
}

fn pile_card_count(state: &Value) -> i64 {
    state["pile"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .map(|p| p["cards"].as_array().map(|a| a.len() as i64).unwrap_or(0))
                .sum()
        })
        .unwrap_or(0)
}

fn hand_of(state: &Value, seat: i64) -> Vec<i64> {
    state["hands"]
        .get(seat as usize)
        .and_then(|h| h.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default()
}

/// 上がり候補を確定させる。
fn confirm_candidate(state: &mut Value) {
    let Some(seat) = state["candidate"].as_i64() else {
        return;
    };
    state["candidate"] = Value::Null;
    if is_in_game(state, seat) {
        state["finishOrder"]
            .as_array_mut()
            .unwrap()
            .push(json!(seat));
        push_log(state, json!({ "seat": seat, "kind": "finish" }));
    }
}

/// 終局判定。ゲーム内が1人以下なら終了する。変化があれば true。
fn settle_end(state: &mut Value) -> bool {
    if state["finished"].as_bool().unwrap_or(false) {
        return true;
    }
    let remaining = in_game_seats(state);
    if remaining.len() > 1 {
        return false;
    }
    if remaining.len() == 1 {
        let last = remaining[0];
        if state["candidate"].as_i64() == Some(last) {
            confirm_candidate(state);
        } else {
            state["lastPlace"] = json!(last);
            push_log(state, json!({ "seat": last, "kind": "last" }));
        }
    }
    state["finished"] = json!(true);
    true
}

fn apply_play(state: &Value, seat: i64, cards_value: &Value) -> Result<Value, String> {
    let Some(cards_arr) = cards_value.as_array() else {
        return Err("出すカードは1〜3枚です".to_string());
    };
    if cards_arr.is_empty() || cards_arr.len() > 3 {
        return Err("出すカードは1〜3枚です".to_string());
    }
    let cards: Vec<Option<i64>> = cards_arr.iter().map(|c| c.as_i64()).collect();
    let mut seen: Vec<&Value> = Vec::new();
    for c in cards_arr {
        if seen.contains(&c) {
            return Err("同じカードを重ねては出せません".to_string());
        }
        seen.push(c);
    }
    let hand = hand_of(state, seat);
    let mut card_ids: Vec<i64> = Vec::new();
    for c in &cards {
        let Some(c) = c.filter(|v| (0..=51).contains(v)) else {
            return Err("不正なカードです".to_string());
        };
        if !hand.contains(&c) {
            return Err("手札にないカードです".to_string());
        }
        card_ids.push(c);
    }

    let mut next = state.clone();
    // 直前の上がり候補は、このプレイでチャレンジされなかったため確定する。
    if next["candidate"].as_i64().is_some() && next["candidate"].as_i64() != Some(seat) {
        confirm_candidate(&mut next);
        if settle_end(&mut next) {
            return Ok(next);
        }
    }
    let rank = next["expectedRank"].as_i64().unwrap_or(1);
    let remaining_hand: Vec<i64> = hand_of(&next, seat)
        .into_iter()
        .filter(|c| !card_ids.contains(c))
        .collect();
    next["hands"][seat as usize] = json!(cheat_sort_hand(&remaining_hand));
    next["pile"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "seat": seat, "cards": card_ids, "rank": rank }));
    next["lastReveal"] = Value::Null;
    push_log(
        &mut next,
        json!({ "seat": seat, "kind": "play", "count": card_ids.len() as i64, "rank": rank }),
    );
    if hand_of(&next, seat).is_empty() {
        next["candidate"] = json!(seat);
    }
    next["expectedRank"] = json!((rank % 13) + 1);
    if next["candidate"].as_i64().is_some() && decider_seats(&next).is_empty() {
        // 誰もチャレンジもプレイもできないなら候補は自動確定。
        confirm_candidate(&mut next);
        settle_end(&mut next);
        return Ok(next);
    }
    if settle_end(&mut next) {
        return Ok(next);
    }
    match next_decider(&next, seat) {
        None => {
            settle_end(&mut next);
            Ok(next)
        }
        Some(nd) => {
            next["turn"] = json!(nd);
            Ok(next)
        }
    }
}

fn apply_challenge(state: &Value, seat: i64) -> Result<Value, String> {
    let pile: Vec<Value> = state["pile"].as_array().cloned().unwrap_or_default();
    let Some(last) = pile.last() else {
        return Err("チャレンジできる宣言がありません".to_string());
    };
    if last["seat"].as_i64() == Some(seat) {
        return Err("自分の宣言にはチャレンジできません".to_string());
    }
    let mut next = state.clone();
    let play = next["pile"]
        .as_array()
        .and_then(|a| a.last().cloned())
        .unwrap_or(Value::Null);
    let play_seat = play["seat"].as_i64().unwrap_or(-1);
    let play_rank = play["rank"].as_i64().unwrap_or(0);
    let play_cards: Vec<i64> = play["cards"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();
    let honest = play_cards.iter().all(|c| cheat_rank_of(*c) == play_rank);
    let taker_seat = if honest { seat } else { play_seat };
    let taker_left = seat_list(&next, "leftSeats").contains(&taker_seat);
    let all_cards: Vec<i64> = next["pile"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .flat_map(|p| {
                    p["cards"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect::<Vec<i64>>())
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default();
    if !taker_left && taker_seat >= 0 {
        let mut merged = hand_of(&next, taker_seat);
        merged.extend(all_cards.iter().copied());
        next["hands"][taker_seat as usize] = json!(cheat_sort_hand(&merged));
    }
    push_log(
        &mut next,
        json!({ "seat": seat, "kind": "challenge", "honest": honest }),
    );
    push_log(
        &mut next,
        json!({ "seat": taker_seat, "kind": "take", "count": all_cards.len() as i64 }),
    );
    next["lastReveal"] = json!({
        "seat": play_seat,
        "cards": play_cards,
        "rank": play_rank,
        "honest": honest,
        "challenger": seat,
        "taker": if taker_left { Value::Null } else { json!(taker_seat) },
    });
    next["pile"] = json!([]);
    next["expectedRank"] = json!(1);
    // 候補の扱い: 本当なら候補の上がりが確定、嘘なら候補は山を取って復帰。
    if next["candidate"].as_i64() == Some(play_seat) {
        if honest {
            confirm_candidate(&mut next);
        } else {
            next["candidate"] = Value::Null;
        }
    }
    if settle_end(&mut next) {
        return Ok(next);
    }
    let winner = if honest { play_seat } else { seat };
    if is_in_game(&next, winner) && next["candidate"].as_i64() != Some(winner) {
        next["turn"] = json!(winner);
    } else {
        match next_decider(&next, winner) {
            None => {
                settle_end(&mut next);
            }
            Some(nd) => {
                next["turn"] = json!(nd);
            }
        }
    }
    Ok(next)
}

fn rank_of_seat(state: &Value, seat: i64) -> Value {
    let order = seat_list(state, "finishOrder");
    if let Some(idx) = order.iter().position(|s| *s == seat) {
        return json!(idx as i64 + 1);
    }
    if state["finished"].as_bool().unwrap_or(false) && state["lastPlace"].as_i64() == Some(seat) {
        return json!(order.len() as i64 + 1);
    }
    Value::Null
}

impl OnlineGame for Cheat {
    fn id(&self) -> &'static str {
        "cheat"
    }
    fn title(&self) -> &'static str {
        "ブラフ"
    }
    fn min_players(&self) -> usize {
        3
    }
    fn max_players(&self) -> usize {
        6
    }
    fn cpu_supported(&self) -> bool {
        false
    }
    fn chat_enabled(&self) -> bool {
        true
    }

    fn create_state(
        &self,
        players: &[SeatInfo],
        _options: &Value,
        rng: Rng,
    ) -> Result<Value, String> {
        if players.len() < 3 || players.len() > 6 {
            return Err("ブラフは3〜6人で遊びます".to_string());
        }
        let mut deck: Vec<i64> = (0..52).collect();
        let mut i = deck.len();
        while i > 1 {
            i -= 1;
            let j = (rng() * (i + 1) as f64).floor() as usize;
            deck.swap(i, j);
        }
        let n = players.len();
        let mut hands: Vec<Vec<i64>> = vec![Vec::new(); n];
        for (idx, card) in deck.iter().enumerate() {
            hands[idx % n].push(*card);
        }
        let hands_json: Vec<Value> = hands.iter().map(|h| json!(cheat_sort_hand(h))).collect();
        Ok(json!({
            "players": serde_json::to_value(players).unwrap(),
            "hands": hands_json,
            "pile": [],
            "turn": 0,
            "expectedRank": 1,
            "candidate": null,
            "finishOrder": [],
            "lastPlace": null,
            "finished": false,
            "leftSeats": [],
            "lastReveal": null,
            "log": [],
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if state["finished"].as_bool().unwrap_or(false) {
            return Err("ゲームは終了しています".to_string());
        }
        let n = state["players"]
            .as_array()
            .map(|a| a.len() as i64)
            .unwrap_or(0);
        if seat < 0 || seat >= n {
            return Err("不正な席です".to_string());
        }
        if !is_in_game(state, seat) {
            return Err("既に終了したプレイヤーです".to_string());
        }
        if state["candidate"].as_i64() == Some(seat) {
            return Err("上がり候補は操作できません".to_string());
        }
        if seat != state["turn"].as_i64().unwrap_or(-1) {
            return Err("手番ではありません".to_string());
        }
        if !action.is_object() {
            return Err("不正なアクションです".to_string());
        }
        match action["type"].as_str() {
            Some("play") => apply_play(state, seat, &action["cards"]),
            Some("challenge") => apply_challenge(state, seat),
            _ => Err("不正なアクションです".to_string()),
        }
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let pile: Vec<Value> = state["pile"].as_array().cloned().unwrap_or_default();
        let last = pile.last().cloned();
        let others: Vec<Value> = state["players"]
            .as_array()
            .map(|ps| {
                ps.iter()
                    .enumerate()
                    .filter(|(_, _)| true)
                    .map(|(s, p)| {
                        json!({
                            "seat": s as i64,
                            "name": p["name"],
                            "count": hand_of(state, s as i64).len() as i64,
                            "rank": rank_of_seat(state, s as i64),
                            "left": seat_list(state, "leftSeats").contains(&(s as i64)),
                            "candidate": state["candidate"].as_i64() == Some(s as i64),
                        })
                    })
                    .filter(|o| o["seat"].as_i64() != Some(seat))
                    .collect()
            })
            .unwrap_or_default();
        json!({
            "yourHand": hand_of(state, seat),
            "others": others,
            "turn": state["turn"],
            "expectedRank": state["expectedRank"],
            "candidate": state["candidate"],
            "finishOrder": state["finishOrder"],
            "yourRank": rank_of_seat(state, seat),
            "lastPlace": state["lastPlace"],
            "finished": state["finished"],
            "pileCount": pile_card_count(state),
            "lastPlay": match &last {
                Some(l) => json!({
                    "seat": l["seat"],
                    "rank": l["rank"],
                    "count": l["cards"].as_array().map(|a| a.len() as i64).unwrap_or(0),
                }),
                None => Value::Null,
            },
            "lastReveal": state["lastReveal"],
            "log": state["log"],
            "players": state["players"],
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "challenge" => Some(json!({ "type": "challenge" })),
            "play" => {
                let raw_cards = obj.get("cards")?.as_array()?;
                if raw_cards.is_empty() || raw_cards.len() > 3 {
                    return None;
                }
                let mut cards: Vec<i64> = Vec::new();
                for c in raw_cards {
                    let c = c.as_i64()?;
                    if !(0..=51).contains(&c) {
                        return None;
                    }
                    cards.push(c);
                }
                let mut dedup = cards.clone();
                dedup.sort_unstable();
                dedup.dedup();
                if dedup.len() != cards.len() {
                    return None;
                }
                Some(json!({ "type": "play", "cards": cards }))
            }
            _ => None,
        }
    }

    fn phase_of(&self, state: &Value) -> String {
        if state["finished"].as_bool().unwrap_or(false) {
            "finished".to_string()
        } else {
            "playing".to_string()
        }
    }

    fn is_finished(&self, state: &Value) -> bool {
        state["finished"].as_bool().unwrap_or(false)
    }

    fn on_player_left(&self, state: &Value, seat: i64) -> Option<Result<Value, String>> {
        let n = state["players"]
            .as_array()
            .map(|a| a.len() as i64)
            .unwrap_or(0);
        if seat < 0 || seat >= n {
            return Some(Err("不正な席です".to_string()));
        }
        if state["finished"].as_bool().unwrap_or(false) {
            return Some(Ok(state.clone()));
        }
        if !is_in_game(state, seat) {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        next["hands"][seat as usize] = json!([]);
        next["leftSeats"].as_array_mut().unwrap().push(json!(seat));
        if next["candidate"].as_i64() == Some(seat) {
            next["candidate"] = Value::Null;
        }
        push_log(&mut next, json!({ "seat": seat, "kind": "left" }));
        if next["candidate"].as_i64().is_some() && decider_seats(&next).is_empty() {
            confirm_candidate(&mut next);
        }
        if settle_end(&mut next) {
            return Some(Ok(next));
        }
        let turn = next["turn"].as_i64().unwrap_or(0);
        if turn == seat || !decider_seats(&next).contains(&turn) {
            match next_decider(&next, seat) {
                None => {
                    settle_end(&mut next);
                }
                Some(nd) => {
                    next["turn"] = json!(nd);
                }
            }
        }
        Some(Ok(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players(n: usize) -> Vec<SeatInfo> {
        (0..n)
            .map(|i| SeatInfo {
                seat: i as i64,
                name: format!("P{}", i),
            })
            .collect()
    }

    fn zero_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    /// 決定的な手札を持つ状態を作る（テスト用に hands を差し替える）。
    fn state_with_hands(hands: Vec<Vec<i64>>) -> Value {
        let mut rng = zero_rng();
        let mut state = CHEAT
            .create_state(&players(hands.len()), &Value::Null, &mut rng)
            .unwrap();
        state["hands"] = json!(hands.iter().map(|h| cheat_sort_hand(h)).collect::<Vec<_>>());
        state
    }

    #[test]
    fn initial_deal_distributes_52() {
        let mut rng = zero_rng();
        let state = CHEAT
            .create_state(&players(4), &Value::Null, &mut rng)
            .unwrap();
        let total: usize = state["hands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h.as_array().unwrap().len())
            .sum();
        assert_eq!(total, 52);
        assert_eq!(state["turn"], json!(0));
        assert_eq!(state["expectedRank"], json!(1));
        let view = CHEAT.view_for(&state, 0);
        assert_eq!(view["others"].as_array().unwrap().len(), 3);
        assert_eq!(view["pileCount"], json!(0));
    }

    #[test]
    fn player_count_error() {
        let mut rng = zero_rng();
        assert_eq!(
            CHEAT
                .create_state(&players(2), &Value::Null, &mut rng)
                .unwrap_err(),
            "ブラフは3〜6人で遊びます"
        );
    }

    #[test]
    fn play_advances_rank_and_turn() {
        let mut rng = zero_rng();
        // seat0 は A(0) を持つ。
        let state = state_with_hands(vec![vec![0, 5], vec![1, 6], vec![2, 7]]);
        let next = CHEAT
            .apply_action(&state, 0, &json!({"type": "play", "cards": [0]}), &mut rng)
            .unwrap();
        assert_eq!(next["expectedRank"], json!(2));
        assert_eq!(next["turn"], json!(1));
        assert_eq!(next["pile"][0]["rank"], json!(1));
        let view = CHEAT.view_for(&next, 1);
        assert_eq!(view["lastPlay"], json!({"seat": 0, "rank": 1, "count": 1}));
        assert_eq!(view["yourHand"], json!([1, 6]));
    }

    #[test]
    fn challenge_honest_makes_challenger_take() {
        let mut rng = zero_rng();
        let state = state_with_hands(vec![vec![0, 5], vec![1, 6], vec![2, 7]]);
        let s1 = CHEAT
            .apply_action(&state, 0, &json!({"type": "play", "cards": [0]}), &mut rng)
            .unwrap();
        // seat0 は本当に A を出した → チャレンジャー seat1 が山を取る。
        let s2 = CHEAT
            .apply_action(&s1, 1, &json!({"type": "challenge"}), &mut rng)
            .unwrap();
        assert_eq!(s2["lastReveal"]["honest"], json!(true));
        assert_eq!(s2["lastReveal"]["taker"], json!(1));
        assert_eq!(hand_of(&s2, 1).len(), 3);
        assert_eq!(s2["pile"], json!([]));
        assert_eq!(s2["expectedRank"], json!(1));
        assert_eq!(s2["turn"], json!(0));
    }

    #[test]
    fn challenge_lie_makes_player_take() {
        let mut rng = zero_rng();
        // seat0 は A の宣言で 5（ランク6）を出す＝嘘。
        let state = state_with_hands(vec![vec![5, 9], vec![1, 6], vec![2, 7]]);
        let s1 = CHEAT
            .apply_action(&state, 0, &json!({"type": "play", "cards": [5]}), &mut rng)
            .unwrap();
        let s2 = CHEAT
            .apply_action(&s1, 1, &json!({"type": "challenge"}), &mut rng)
            .unwrap();
        assert_eq!(s2["lastReveal"]["honest"], json!(false));
        assert_eq!(s2["lastReveal"]["taker"], json!(0));
        assert_eq!(hand_of(&s2, 0).len(), 2);
        assert_eq!(s2["turn"], json!(1));
    }

    #[test]
    fn errors_match_original() {
        let mut rng = zero_rng();
        let state = state_with_hands(vec![vec![0, 5], vec![1, 6], vec![2, 7]]);
        assert_eq!(
            CHEAT
                .apply_action(&state, 1, &json!({"type": "play", "cards": [1]}), &mut rng)
                .unwrap_err(),
            "手番ではありません"
        );
        assert_eq!(
            CHEAT
                .apply_action(&state, 0, &json!({"type": "play", "cards": [3]}), &mut rng)
                .unwrap_err(),
            "手札にないカードです"
        );
        assert_eq!(
            CHEAT
                .apply_action(&state, 0, &json!({"type": "play", "cards": []}), &mut rng)
                .unwrap_err(),
            "出すカードは1〜3枚です"
        );
        assert_eq!(
            CHEAT
                .apply_action(&state, 0, &json!({"type": "challenge"}), &mut rng)
                .unwrap_err(),
            "チャレンジできる宣言がありません"
        );
    }

    #[test]
    fn parse_action_validation() {
        assert_eq!(
            CHEAT.parse_action(&json!({"type": "play", "cards": [1, 1]})),
            None
        );
        assert_eq!(
            CHEAT.parse_action(&json!({"type": "play", "cards": [52]})),
            None
        );
        assert_eq!(
            CHEAT.parse_action(&json!({"type": "challenge"})),
            Some(json!({"type": "challenge"}))
        );
    }
}
