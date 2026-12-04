//! ババ抜き（2〜4人）のルールモジュール。ジョーカー1枚入りの53枚を使う。
//!
//! 原本: deshihito/BOT web/lib/online/games/babanuki.ts
//! カード: id 0〜51 が通常札（rank = (id % 13) + 1）、id 52 がジョーカー。
//! ペアは「同じランクの2枚」で成立する。手番のプレイヤーは隣（seat 順で
//! 次の現役プレイヤー）の手札から位置を指定して1枚引く。手札が0枚に
//! なったプレイヤーから上がり、最後まで残った1人が負け。
//! 状態: { players, hands, turn, finishOrder, loser, finished, leftSeats, lastDraw, log }

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Babanuki;
pub static BABANUKI: Babanuki = Babanuki;

pub const BABANUKI_JOKER: i64 = 52;

fn arr_i64(state: &Value, key: &str) -> Vec<i64> {
    state[key]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
        .unwrap_or_default()
}

fn hands_of(state: &Value) -> Vec<Vec<i64>> {
    state["hands"]
        .as_array()
        .map(|hands| {
            hands
                .iter()
                .map(|h| {
                    h.as_array()
                        .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 通常札のランク（1〜13）。ジョーカーは None。
pub fn bab_rank_of(id: i64) -> Option<i64> {
    if id == BABANUKI_JOKER {
        None
    } else {
        Some((id % 13) + 1)
    }
}

fn bab_sort_key(id: i64) -> i64 {
    if id == BABANUKI_JOKER {
        100
    } else {
        bab_rank_of(id).unwrap_or(0)
    }
}

pub fn bab_sort_hand(hand: &[i64]) -> Vec<i64> {
    let mut out = hand.to_vec();
    out.sort_by(|a, b| bab_sort_key(*a).cmp(&bab_sort_key(*b)).then(a.cmp(b)));
    out
}

/// 手札からランクのペアを取り除く（奇数なら1枚だけ残す。ジョーカーは残る）。
pub fn bab_remove_pairs(hand: &[i64]) -> Vec<i64> {
    // JS の Map と同じく、ランクの初出順を保持する。
    let mut by_rank: Vec<(i64, Vec<i64>)> = Vec::new();
    let mut has_joker = false;
    for &id in hand {
        if id == BABANUKI_JOKER {
            has_joker = true;
            continue;
        }
        let rank = bab_rank_of(id).unwrap_or(0);
        if let Some(entry) = by_rank.iter_mut().find(|(r, _)| *r == rank) {
            entry.1.push(id);
        } else {
            by_rank.push((rank, vec![id]));
        }
    }
    let mut kept: Vec<i64> = Vec::new();
    for (_, ids) in &by_rank {
        if ids.len() % 2 == 1 {
            kept.push(ids[0]);
        }
    }
    if has_joker {
        kept.push(BABANUKI_JOKER);
    }
    bab_sort_hand(&kept)
}

fn bab_is_active(state: &Value, seat: i64) -> bool {
    !arr_i64(state, "finishOrder").contains(&seat) && !arr_i64(state, "leftSeats").contains(&seat)
}

fn bab_active_seats(state: &Value) -> Vec<i64> {
    let n = state["players"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
    (0..n).filter(|&s| bab_is_active(state, s)).collect()
}

/// seat の次に現役の seat（循環）。現役が seat だけなら seat 自身を返す。
fn bab_next_active(state: &Value, seat: i64) -> i64 {
    let n = state["players"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
    if n <= 0 {
        return seat;
    }
    for step in 1..=n {
        let s = (seat + step) % n;
        if bab_is_active(state, s) {
            return s;
        }
    }
    seat
}

fn bab_push_log(state: &mut Value, entry: Value) {
    let mut log = state["log"].as_array().cloned().unwrap_or_default();
    log.push(entry);
    let len = log.len();
    if len > 20 {
        log = log.split_off(len - 20);
    }
    state["log"] = Value::Array(log);
}

/// 現役が1人以下になったら終局処理をする。変化があれば true。
fn bab_settle_end(state: &mut Value) -> bool {
    let remaining = bab_active_seats(state);
    if remaining.len() > 1 {
        return false;
    }
    state["finished"] = json!(true);
    if remaining.len() == 1 {
        let last = remaining[0];
        let hands = hands_of(state);
        let has_joker = hands
            .get(last as usize)
            .map(|h| h.contains(&BABANUKI_JOKER))
            .unwrap_or(false);
        state["loser"] = if has_joker { json!(last) } else { Value::Null };
        state["turn"] = json!(last);
        if has_joker {
            bab_push_log(state, json!({ "seat": last, "kind": "lose" }));
        }
    } else {
        state["loser"] = Value::Null;
    }
    true
}

impl OnlineGame for Babanuki {
    fn id(&self) -> &'static str {
        "babanuki"
    }
    fn title(&self) -> &'static str {
        "ババ抜き"
    }
    fn min_players(&self) -> usize {
        2
    }
    fn max_players(&self) -> usize {
        4
    }
    fn cpu_supported(&self) -> bool {
        true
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
        if players.len() < 2 || players.len() > 4 {
            return Err("ババ抜きは2〜4人で遊びます".to_string());
        }
        let mut deck: Vec<i64> = (0..53).collect();
        for i in (1..deck.len()).rev() {
            let j = (rng() * (i + 1) as f64).floor() as usize;
            deck.swap(i, j);
        }
        let n = players.len();
        let mut dealt: Vec<Vec<i64>> = vec![Vec::new(); n];
        for (i, card) in deck.iter().enumerate() {
            dealt[i % n].push(*card);
        }
        let hands: Vec<Vec<i64>> = dealt.iter().map(|h| bab_remove_pairs(h)).collect();
        let mut finish_order: Vec<i64> = Vec::new();
        for (s, h) in hands.iter().enumerate() {
            if h.is_empty() {
                finish_order.push(s as i64);
            }
        }
        let mut state = json!({
            "players": serde_json::to_value(players).unwrap(),
            "hands": hands,
            "turn": 0,
            "finishOrder": finish_order,
            "loser": Value::Null,
            "finished": false,
            "leftSeats": Vec::<i64>::new(),
            "lastDraw": Value::Null,
            "log": Vec::<Value>::new(),
        });
        if !bab_settle_end(&mut state) {
            let first = bab_active_seats(&state).first().copied().unwrap_or(0);
            state["turn"] = json!(first);
        }
        Ok(state)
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
        let n = state["players"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
        if seat < 0 || seat >= n {
            return Err("不正な席です".to_string());
        }
        if !bab_is_active(state, seat) {
            return Err("既に終了したプレイヤーです".to_string());
        }
        if seat != state["turn"].as_i64().unwrap_or(0) {
            return Err("手番ではありません".to_string());
        }
        if !action.is_object() || action["type"].as_str() != Some("draw") {
            return Err("不正なアクションです".to_string());
        }
        let target = bab_next_active(state, seat);
        if target == seat {
            return Err("引く相手がいません".to_string());
        }
        let hands = hands_of(state);
        let target_hand_len = hands.get(target as usize).map(|h| h.len()).unwrap_or(0) as i64;
        let index = action["index"].as_i64().unwrap_or(-1);
        // 原本は Number.isInteger(index) を要求する（as_i64 は整数以外で None）。
        if action["index"].as_i64().is_none() || index < 0 || index >= target_hand_len {
            return Err("引くカードの位置が不正です".to_string());
        }

        let mut next = state.clone();
        let card = hands[target as usize][index as usize];
        let mut new_hands = hands.clone();
        new_hands[target as usize].remove(index as usize);
        next["hands"] = json!(new_hands);

        // 引かれた側が0枚になったら、その時点で先に上がる。
        if new_hands[target as usize].is_empty() {
            let mut fo = arr_i64(&next, "finishOrder");
            fo.push(target);
            next["finishOrder"] = json!(fo);
            bab_push_log(&mut next, json!({ "seat": target, "kind": "finish" }));
        }

        // 引いた札を手札へ。同じランクがあればペアとして2枚とも捨てる。
        let mut drawer_hand: Vec<i64> = new_hands[seat as usize].clone();
        drawer_hand.push(card);
        let rank = bab_rank_of(card);
        let mut paired = false;
        if let Some(rank) = rank {
            let last = drawer_hand.len() - 1;
            let mate = drawer_hand
                .iter()
                .enumerate()
                .find(|(i, c)| *i != last && bab_rank_of(**c) == Some(rank))
                .map(|(i, _)| i);
            if let Some(mate_index) = mate {
                drawer_hand.remove(mate_index);
                drawer_hand.remove(drawer_hand.len() - 1);
                paired = true;
            }
        }
        let sorted = bab_sort_hand(&drawer_hand);
        let mut hands2 = hands_of(&next);
        hands2[seat as usize] = sorted.clone();
        next["hands"] = json!(hands2);
        next["lastDraw"] = json!({ "seat": seat, "from": target, "paired": paired });
        let draw_kind = if paired { "pair" } else { "draw" };
        bab_push_log(
            &mut next,
            json!({ "seat": seat, "kind": draw_kind, "from": target }),
        );

        if sorted.is_empty() && bab_is_active(&next, seat) {
            let mut fo = arr_i64(&next, "finishOrder");
            fo.push(seat);
            next["finishOrder"] = json!(fo);
            bab_push_log(&mut next, json!({ "seat": seat, "kind": "finish" }));
        }

        if !bab_settle_end(&mut next) {
            let nt = bab_next_active(&next, seat);
            next["turn"] = json!(nt);
        }
        Ok(next)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let finish_order = arr_i64(state, "finishOrder");
        let left_seats = arr_i64(state, "leftSeats");
        let hands = hands_of(state);
        let rank_of_seat = |s: i64| -> Value {
            match finish_order.iter().position(|&x| x == s) {
                Some(idx) => json!(idx as i64 + 1),
                None => Value::Null,
            }
        };
        let finished = state["finished"].as_bool().unwrap_or(false);
        let turn = state["turn"].as_i64().unwrap_or(0);
        let draw_from_raw = if finished {
            None
        } else {
            Some(bab_next_active(state, turn))
        };
        let draw_from = match draw_from_raw {
            Some(d) if d != turn => json!(d),
            _ => Value::Null,
        };
        let players = state["players"].as_array().cloned().unwrap_or_default();
        let others: Vec<Value> = players
            .iter()
            .enumerate()
            .filter(|(s, _)| *s as i64 != seat)
            .map(|(s, p)| {
                json!({
                    "seat": s as i64,
                    "name": p["name"],
                    "count": hands.get(s).map(|h| h.len()).unwrap_or(0),
                    "rank": rank_of_seat(s as i64),
                    "left": left_seats.contains(&(s as i64)),
                })
            })
            .collect();
        json!({
            "yourHand": hands.get(seat as usize).cloned().unwrap_or_default(),
            "others": others,
            "turn": turn,
            "drawFrom": draw_from,
            "finishOrder": finish_order,
            "yourRank": rank_of_seat(seat),
            "loser": state["loser"],
            "finished": finished,
            "lastDraw": state["lastDraw"],
            "log": state["log"],
            "players": state["players"],
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "draw" {
            return None;
        }
        let index = obj.get("index")?.as_i64()?;
        if index < 0 {
            return None;
        }
        Some(json!({ "type": "draw", "index": index }))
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
        let n = state["players"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
        if seat < 0 || seat >= n {
            return Some(Err("不正な席です".to_string()));
        }
        if state["finished"].as_bool().unwrap_or(false) {
            return Some(Ok(state.clone()));
        }
        if !bab_is_active(state, seat) {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        let mut hands = hands_of(&next);
        hands[seat as usize] = Vec::new();
        next["hands"] = json!(hands);
        let mut left = arr_i64(&next, "leftSeats");
        left.push(seat);
        next["leftSeats"] = json!(left);
        bab_push_log(&mut next, json!({ "seat": seat, "kind": "left" }));
        if !bab_settle_end(&mut next) && !bab_is_active(&next, next["turn"].as_i64().unwrap_or(0)) {
            let nt = bab_next_active(&next, seat);
            next["turn"] = json!(nt);
        }
        Some(Ok(next))
    }

    fn cpu_action(&self, state: &Value, seat: i64, rng: Rng) -> Option<Value> {
        if state["finished"].as_bool().unwrap_or(false) {
            return None;
        }
        let n = state["players"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
        if seat < 0 || seat >= n {
            return None;
        }
        if !bab_is_active(state, seat) || seat != state["turn"].as_i64().unwrap_or(0) {
            return None;
        }
        let target = bab_next_active(state, seat);
        if target == seat {
            return None;
        }
        let hands = hands_of(state);
        let count = hands.get(target as usize).map(|h| h.len()).unwrap_or(0);
        if count == 0 {
            return None;
        }
        let index = ((rng() * count as f64).floor() as i64).min(count as i64 - 1);
        Some(json!({ "type": "draw", "index": index }))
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

    #[test]
    fn remove_pairs_keeps_odd_and_joker() {
        // rank1 が3枚（1枚残る）、rank2 が2枚（消える）、ジョーカーは残る。
        assert_eq!(bab_remove_pairs(&[0, 13, 26, 1, 14, 52]), vec![0, 52]);
        assert_eq!(bab_rank_of(52), None);
        assert_eq!(bab_rank_of(0), Some(1));
    }

    #[test]
    fn initial_deal_removes_pairs_and_total_is_odd() {
        let mut rng = zero_rng();
        let state = BABANUKI
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let hands = hands_of(&state);
        let total: usize = hands.iter().map(|h| h.len()).sum();
        // ペアは2枚ずつ消えるので合計は奇数（53 - 偶数）。
        assert_eq!(total % 2, 1);
        assert!(!BABANUKI.is_finished(&state) || total <= 1);
        let view = BABANUKI.view_for(&state, 0);
        assert_eq!(view["others"].as_array().unwrap().len(), 1);
        assert_eq!(view["yourHand"].as_array().unwrap().len(), hands[0].len());
    }

    #[test]
    fn errors_match_original() {
        let mut rng = zero_rng();
        assert_eq!(
            BABANUKI
                .create_state(&players(5), &Value::Null, &mut rng)
                .unwrap_err(),
            "ババ抜きは2〜4人で遊びます"
        );
        let state = BABANUKI
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let turn = state["turn"].as_i64().unwrap();
        let other = 1 - turn;
        assert_eq!(
            BABANUKI
                .apply_action(
                    &state,
                    other,
                    &json!({"type": "draw", "index": 0}),
                    &mut rng
                )
                .unwrap_err(),
            "手番ではありません"
        );
        assert_eq!(
            BABANUKI
                .apply_action(
                    &state,
                    turn,
                    &json!({"type": "draw", "index": 999}),
                    &mut rng
                )
                .unwrap_err(),
            "引くカードの位置が不正です"
        );
        assert_eq!(
            BABANUKI
                .apply_action(&state, turn, &json!({"type": "pass"}), &mut rng)
                .unwrap_err(),
            "不正なアクションです"
        );
        assert_eq!(
            BABANUKI.parse_action(&json!({"type": "draw", "index": -1})),
            None
        );
        assert_eq!(
            BABANUKI.parse_action(&json!({"type": "draw", "index": 2})),
            Some(json!({"type": "draw", "index": 2}))
        );
    }

    #[test]
    fn draw_moves_card_and_alternates_turn() {
        let mut rng = zero_rng();
        let state = BABANUKI
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        if BABANUKI.is_finished(&state) {
            return;
        }
        let turn = state["turn"].as_i64().unwrap();
        let before_total: usize = hands_of(&state).iter().map(|h| h.len()).sum();
        let next = BABANUKI
            .apply_action(&state, turn, &json!({"type": "draw", "index": 0}), &mut rng)
            .unwrap();
        let after_total: usize = hands_of(&next).iter().map(|h| h.len()).sum();
        // ペア成立時は2枚減、それ以外は不変。
        assert!(after_total == before_total || after_total + 2 == before_total);
        assert!(next["lastDraw"]["seat"] == json!(turn));
    }

    #[test]
    fn player_left_finishes_two_player_game() {
        let mut rng = zero_rng();
        let state = BABANUKI
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        if BABANUKI.is_finished(&state) {
            return;
        }
        let next = BABANUKI.on_player_left(&state, 0).unwrap().unwrap();
        assert!(BABANUKI.is_finished(&next));
    }
}
