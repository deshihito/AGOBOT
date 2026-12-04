//! ハゲタカ（オンライン対戦）のルールモジュール。2〜6人・全15ラウンド。
//!
//! 原本: deshihito/BOT web/lib/online/games/hagetaka.ts
//! 全員が 1〜15 の入札カードを1枚ずつ持ち、得点カード（-5〜-1 と +1〜+10 の
//! 15枚）をめくって全員が同時に1枚を伏せて出す。場の合計がプラスのときは
//! 最も高い入札、マイナスのときは最も低い入札が得点カードを全部取る。
//! 同じ数字の入札は無効になり、全員の入札が潰れたら得点カードは次へ持ち越す。
//! 状態: { players, leftSeats, round, totalRounds, phase, prizeDeck, table,
//!         hands, scores, bids, history }

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Hagetaka;
pub static HAGETAKA: Hagetaka = Hagetaka;

const TOTAL_ROUNDS: i64 = 15;
const PRIZE_VALUES: [i64; 15] = [-5, -4, -3, -2, -1, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

/// Number.isInteger 相当（JSON の 5.0 のような整数値 float も許す）。
fn as_int(v: &Value) -> Option<i64> {
    if let Some(i) = v.as_i64() {
        return Some(i);
    }
    let f = v.as_f64()?;
    if f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 {
        Some(f as i64)
    } else {
        None
    }
}

fn i64_arr(v: &Value) -> Vec<i64> {
    v.as_array()
        .map(|items| items.iter().filter_map(as_int).collect())
        .unwrap_or_default()
}

fn player_exists(state: &Value, seat: i64) -> bool {
    state["players"]
        .as_array()
        .map(|players| players.iter().any(|p| p["seat"].as_i64() == Some(seat)))
        .unwrap_or(false)
}

fn active_seats(state: &Value) -> Vec<i64> {
    let left = i64_arr(&state["leftSeats"]);
    state["players"]
        .as_array()
        .map(|players| {
            players
                .iter()
                .filter_map(|p| p["seat"].as_i64())
                .filter(|s| !left.contains(s))
                .collect()
        })
        .unwrap_or_default()
}

fn score_of(state: &Value, seat: i64) -> i64 {
    state["scores"][seat.to_string()].as_i64().unwrap_or(0)
}

fn hand_of(state: &Value, seat: i64) -> Vec<i64> {
    i64_arr(&state["hands"][seat.to_string()])
}

fn bids_of(state: &Value) -> Vec<(i64, i64)> {
    state["bids"]
        .as_array()
        .map(|bids| {
            bids.iter()
                .filter_map(|b| Some((as_int(&b["seat"])?, as_int(&b["card"])?)))
                .collect()
        })
        .unwrap_or_default()
}

/// 入札の決着を決める純関数。同値の入札を無効化し、残りの中で最高
/// （total>=0）または最低（total<0）の入札者を返す。残りが無ければ None。
fn hagetaka_taker(bids: &[(i64, i64)], prize_total: i64) -> Option<i64> {
    let valid: Vec<(i64, i64)> = bids
        .iter()
        .filter(|b| bids.iter().filter(|o| o.1 == b.1).count() == 1)
        .copied()
        .collect();
    if valid.is_empty() {
        return None;
    }
    let mut sorted = valid;
    sorted.sort_by_key(|b| b.1);
    if prize_total < 0 {
        Some(sorted[0].0)
    } else {
        Some(sorted[sorted.len() - 1].0)
    }
}

/// 現在のラウンドを締め切り、決着して次へ進める（draft を破壊的に更新）。
fn close_round(draft: &mut Value) {
    let prizes = i64_arr(&draft["table"]);
    let prize_total: i64 = prizes.iter().sum();
    let left = i64_arr(&draft["leftSeats"]);
    let bids = bids_of(draft);
    let entry_bids: Vec<Value> = draft["players"]
        .as_array()
        .map(|players| {
            players
                .iter()
                .map(|p| {
                    let seat = p["seat"].as_i64().unwrap_or(-1);
                    let card = bids
                        .iter()
                        .find(|b| b.0 == seat)
                        .filter(|_| !left.contains(&seat))
                        .map(|b| json!(b.1))
                        .unwrap_or(Value::Null);
                    json!({ "seat": seat, "card": card })
                })
                .collect()
        })
        .unwrap_or_default();
    let mut entry = json!({
        "round": draft["round"],
        "prizes": prizes,
        "prizeTotal": prize_total,
        "bids": entry_bids,
        "taker": Value::Null,
        "carried": false,
    });
    let taker = hagetaka_taker(&bids, prize_total);
    let round = draft["round"].as_i64().unwrap_or(0);
    let total_rounds = draft["totalRounds"].as_i64().unwrap_or(TOTAL_ROUNDS);
    let is_last = round + 1 >= total_rounds;
    if let Some(taker) = taker {
        entry["taker"] = json!(taker);
        let score = score_of(draft, taker) + prize_total;
        draft["scores"][taker.to_string()] = json!(score);
        draft["table"] = json!([]);
    } else if is_last {
        // 最終ラウンドの持ち越しは破棄する。
        draft["table"] = json!([]);
    } else {
        entry["carried"] = json!(true);
        // table はそのまま次ラウンドへ持ち越す。
    }
    // 出した入札カードは全員分捨てる。
    for (seat, card) in &bids {
        let hand: Vec<i64> = hand_of(draft, *seat)
            .into_iter()
            .filter(|c| c != card)
            .collect();
        draft["hands"][seat.to_string()] = json!(hand);
    }
    draft["bids"] = json!([]);
    if let Some(history) = draft["history"].as_array_mut() {
        history.push(entry);
    }
    draft["round"] = json!(round + 1);
    if round + 1 >= total_rounds {
        draft["phase"] = json!("finished");
        return;
    }
    // 次の得点カードをめくる。
    let next_prize = draft["prizeDeck"][round as usize + 1].clone();
    if !next_prize.is_null() {
        let mut table = i64_arr(&draft["table"]);
        if let Some(prize) = as_int(&next_prize) {
            table.push(prize);
            draft["table"] = json!(table);
        }
    }
}

/// 全員（退出者を除く）が提出済みなら即締切する。
fn close_if_all_bid(draft: &mut Value) {
    if draft["phase"].as_str() != Some("bidding") {
        return;
    }
    let active = active_seats(draft);
    if active.is_empty() {
        return;
    }
    let bids = bids_of(draft);
    if active.iter().all(|s| bids.iter().any(|b| b.0 == *s)) {
        close_round(draft);
    }
}

impl OnlineGame for Hagetaka {
    fn id(&self) -> &'static str {
        "hagetaka"
    }
    fn title(&self) -> &'static str {
        "ハゲタカ"
    }
    fn min_players(&self) -> usize {
        2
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
        if players.len() < 2 || players.len() > 6 {
            return Err("ハゲタカは2〜6人で遊ぶゲームです".to_string());
        }
        let mut sorted = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut prize_deck: Vec<i64> = PRIZE_VALUES.to_vec();
        for i in (1..prize_deck.len()).rev() {
            let j = (rng() * (i + 1) as f64).floor() as usize;
            let j = j.min(i);
            prize_deck.swap(i, j);
        }
        let bid_values: Vec<i64> = (1..=15).collect();
        let mut hands = Map::new();
        let mut scores = Map::new();
        for p in &sorted {
            hands.insert(p.seat.to_string(), json!(bid_values));
            scores.insert(p.seat.to_string(), json!(0));
        }
        Ok(json!({
            "players": serde_json::to_value(&sorted).unwrap(),
            "leftSeats": [],
            "round": 0,
            "totalRounds": TOTAL_ROUNDS,
            "phase": "bidding",
            "prizeDeck": prize_deck,
            "table": [prize_deck[0]],
            "hands": Value::Object(hands),
            "scores": Value::Object(scores),
            "bids": [],
            "history": [],
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if !action.is_object() || action["type"].as_str() != Some("bid") {
            return Err("不明なアクションです".to_string());
        }
        if !player_exists(state, seat) {
            return Err("プレイヤーが存在しません".to_string());
        }
        if state["phase"].as_str() == Some("finished") {
            return Err("ゲームは終了しています".to_string());
        }
        if i64_arr(&state["leftSeats"]).contains(&seat) {
            return Err("退出したプレイヤーは入札できません".to_string());
        }
        let card = match as_int(&action["card"]) {
            Some(c) if (1..=15).contains(&c) => c,
            _ => return Err("入札カードが不正です".to_string()),
        };
        if !hand_of(state, seat).contains(&card) {
            return Err("そのカードは手札にありません".to_string());
        }
        if bids_of(state).iter().any(|b| b.0 == seat) {
            return Err("すでに出しています".to_string());
        }
        let mut draft = state.clone();
        if let Some(bids) = draft["bids"].as_array_mut() {
            bids.push(json!({ "seat": seat, "card": card }));
        }
        close_if_all_bid(&mut draft);
        Ok(draft)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        // 原本は存在しないプレイヤーへの viewFor で throw する。
        // trait の view_for は Result を返せないため panic で再現する。
        if !player_exists(state, seat) {
            panic!("プレイヤーが存在しません");
        }
        let finished = state["phase"].as_str() == Some("finished");
        let bids = bids_of(state);
        let my_bid = bids.iter().find(|b| b.0 == seat);
        let left = i64_arr(&state["leftSeats"]);
        let standings: Value = if finished {
            let mut sorted: Vec<i64> = state["players"]
                .as_array()
                .map(|players| players.iter().filter_map(|p| p["seat"].as_i64()).collect())
                .unwrap_or_default();
            sorted.sort_by_key(|a| std::cmp::Reverse(score_of(state, *a)));
            Value::Array(
                sorted
                    .iter()
                    .map(|s| {
                        let rank = 1 + sorted
                            .iter()
                            .filter(|o| score_of(state, **o) > score_of(state, *s))
                            .count() as i64;
                        json!({ "seat": s, "score": score_of(state, *s), "rank": rank })
                    })
                    .collect(),
            )
        } else {
            Value::Null
        };
        let table = i64_arr(&state["table"]);
        let table_total: i64 = table.iter().sum();
        let round = state["round"].as_i64().unwrap_or(0);
        let total_rounds = state["totalRounds"].as_i64().unwrap_or(TOTAL_ROUNDS);
        let history = state["history"].clone();
        let last_result = history
            .as_array()
            .and_then(|h| h.last().cloned())
            .unwrap_or(Value::Null);
        let players_view: Vec<Value> = state["players"]
            .as_array()
            .map(|players| {
                players
                    .iter()
                    .map(|p| {
                        let s = p["seat"].as_i64().unwrap_or(-1);
                        json!({
                            "seat": s,
                            "name": p["name"],
                            "score": score_of(state, s),
                            "left": left.contains(&s),
                            "submitted": bids.iter().any(|b| b.0 == s),
                            "handCount": hand_of(state, s).len(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        json!({
            "phase": state["phase"],
            "round": round.min(total_rounds - 1),
            "totalRounds": total_rounds,
            "table": table,
            "tableTotal": table_total,
            "prizesLeft": total_rounds - round,
            "you": {
                "seat": seat,
                "hand": hand_of(state, seat),
                "submitted": my_bid.is_some(),
                "yourCard": my_bid.map(|b| json!(b.1)).unwrap_or(Value::Null),
                "left": left.contains(&seat),
            },
            "players": players_view,
            "history": history,
            "lastResult": last_result,
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        if raw.is_array() {
            return None;
        }
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "bid" {
            return None;
        }
        let card = as_int(obj.get("card")?)?;
        if !(1..=15).contains(&card) {
            return None;
        }
        Some(json!({ "type": "bid", "card": card }))
    }

    fn phase_of(&self, state: &Value) -> String {
        state["phase"].as_str().unwrap_or("").to_string()
    }

    fn is_finished(&self, state: &Value) -> bool {
        state["phase"].as_str() == Some("finished")
    }

    fn on_player_left(&self, state: &Value, seat: i64) -> Option<Result<Value, String>> {
        if !player_exists(state, seat) {
            return Some(Err("プレイヤーが存在しません".to_string()));
        }
        if state["phase"].as_str() == Some("finished")
            || i64_arr(&state["leftSeats"]).contains(&seat)
        {
            return Some(Ok(state.clone()));
        }
        let mut draft = state.clone();
        if let Some(left) = draft["leftSeats"].as_array_mut() {
            left.push(json!(seat));
        }
        // 退出者の入札は未提出扱いにする。
        let bids: Vec<Value> = bids_of(&draft)
            .into_iter()
            .filter(|b| b.0 != seat)
            .map(|b| json!({ "seat": b.0, "card": b.1 }))
            .collect();
        draft["bids"] = Value::Array(bids);
        if active_seats(&draft).len() < 2 {
            draft["phase"] = json!("finished");
            return Some(Ok(draft));
        }
        close_if_all_bid(&mut draft);
        Some(Ok(draft))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players(n: usize) -> Vec<SeatInfo> {
        (0..n)
            .map(|i| SeatInfo {
                seat: i as i64,
                name: format!("P{i}"),
            })
            .collect()
    }

    /// rng が常に 0.99 を返すとシャッフルは恒等（j = i）になる。
    fn identity_rng() -> impl FnMut() -> f64 {
        || 0.99
    }

    #[test]
    fn taker_rules() {
        // プラスは最高値、マイナスは最低値、同値は無効。
        assert_eq!(hagetaka_taker(&[(0, 5), (1, 9)], 3), Some(1));
        assert_eq!(hagetaka_taker(&[(0, 5), (1, 9)], -3), Some(0));
        assert_eq!(hagetaka_taker(&[(0, 5), (1, 9)], 0), Some(1));
        assert_eq!(hagetaka_taker(&[(0, 9), (1, 9), (2, 4)], 3), Some(2));
        assert_eq!(hagetaka_taker(&[(0, 9), (1, 9)], 3), None);
    }

    #[test]
    fn initial_state_with_identity_shuffle() {
        let mut rng = identity_rng();
        let state = HAGETAKA
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["prizeDeck"], json!(PRIZE_VALUES));
        assert_eq!(state["table"], json!([-5]));
        assert_eq!(state["round"], json!(0));
        assert_eq!(hand_of(&state, 0).len(), 15);
        let view = HAGETAKA.view_for(&state, 0);
        assert_eq!(view["tableTotal"], json!(-5));
        assert_eq!(view["prizesLeft"], json!(15));
        assert_eq!(view["you"]["hand"].as_array().unwrap().len(), 15);
        // 入札前の他人の手札の中身ではなく枚数だけが見える。
        assert_eq!(view["players"][1]["handCount"], json!(15));
        assert_eq!(view["standings"], Value::Null);
    }

    #[test]
    fn negative_prize_goes_to_lowest_bid() {
        let mut rng = identity_rng();
        let state = HAGETAKA
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let state = HAGETAKA
            .apply_action(&state, 0, &json!({"type": "bid", "card": 3}), &mut rng)
            .unwrap();
        // まだ締め切られていない。ビューでは相手の入札は秘匿される。
        assert_eq!(state["round"], json!(0));
        let view = HAGETAKA.view_for(&state, 1);
        assert_eq!(view["you"]["yourCard"], Value::Null);
        assert_eq!(view["players"][0]["submitted"], json!(true));
        assert!(view.get("bids").is_none());

        let state = HAGETAKA
            .apply_action(&state, 1, &json!({"type": "bid", "card": 5}), &mut rng)
            .unwrap();
        // 合計 -5 は最低入札の seat0 が引き取る。
        assert_eq!(state["round"], json!(1));
        assert_eq!(score_of(&state, 0), -5);
        assert_eq!(score_of(&state, 1), 0);
        assert_eq!(state["table"], json!([-4]));
        assert_eq!(hand_of(&state, 0).len(), 14);
        let history = state["history"].as_array().unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0]["taker"], json!(0));
        assert_eq!(history[0]["prizeTotal"], json!(-5));
        assert_eq!(history[0]["carried"], json!(false));
    }

    #[test]
    fn bid_errors_match_original() {
        let mut rng = identity_rng();
        let state = HAGETAKA
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(
            HAGETAKA
                .apply_action(&state, 0, &json!({"type": "nope"}), &mut rng)
                .unwrap_err(),
            "不明なアクションです"
        );
        assert_eq!(
            HAGETAKA
                .apply_action(&state, 9, &json!({"type": "bid", "card": 1}), &mut rng)
                .unwrap_err(),
            "プレイヤーが存在しません"
        );
        assert_eq!(
            HAGETAKA
                .apply_action(&state, 0, &json!({"type": "bid", "card": 16}), &mut rng)
                .unwrap_err(),
            "入札カードが不正です"
        );
        let state = HAGETAKA
            .apply_action(&state, 0, &json!({"type": "bid", "card": 7}), &mut rng)
            .unwrap();
        assert_eq!(
            HAGETAKA
                .apply_action(&state, 0, &json!({"type": "bid", "card": 8}), &mut rng)
                .unwrap_err(),
            "すでに出しています"
        );
        assert!(HAGETAKA
            .parse_action(&json!({"type": "bid", "card": 0}))
            .is_none());
        assert_eq!(
            HAGETAKA.parse_action(&json!({"type": "bid", "card": 15})),
            Some(json!({"type": "bid", "card": 15}))
        );
        assert_eq!(
            HAGETAKA
                .create_state(&players(7), &Value::Null, &mut rng)
                .unwrap_err(),
            "ハゲタカは2〜6人で遊ぶゲームです"
        );
    }

    #[test]
    fn carried_prize_and_player_left_closes_round() {
        let mut rng = identity_rng();
        let state = HAGETAKA
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        // 同値で全員の入札が潰れる → 得点カードは持ち越し。
        let state = HAGETAKA
            .apply_action(&state, 0, &json!({"type": "bid", "card": 7}), &mut rng)
            .unwrap();
        let state = HAGETAKA
            .apply_action(&state, 1, &json!({"type": "bid", "card": 7}), &mut rng)
            .unwrap();
        assert_eq!(state["round"], json!(1));
        assert_eq!(state["table"], json!([-5, -4]));
        assert_eq!(state["history"][0]["carried"], json!(true));
        assert_eq!(state["history"][0]["taker"], Value::Null);

        // 3人戦で1人退出すると残り2人の提出済み入札で締め切られる。
        let state = HAGETAKA
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        let state = HAGETAKA
            .apply_action(&state, 0, &json!({"type": "bid", "card": 3}), &mut rng)
            .unwrap();
        let state = HAGETAKA
            .apply_action(&state, 1, &json!({"type": "bid", "card": 5}), &mut rng)
            .unwrap();
        assert_eq!(state["round"], json!(0));
        let state = HAGETAKA.on_player_left(&state, 2).unwrap().unwrap();
        assert_eq!(state["round"], json!(1));
        assert_eq!(score_of(&state, 0), -5);
        assert_eq!(state["history"][0]["bids"][2]["card"], Value::Null);
    }

    #[test]
    fn full_game_finishes_with_standings() {
        let mut rng = identity_rng();
        let mut state = HAGETAKA
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        // 両者とも小さい順に 1..15 を出すと毎回同値で持ち越し/破棄になり、
        // スコアは両者 0 のまま全15ラウンドが終わる。
        for round in 0..15i64 {
            let card = round + 1;
            state = HAGETAKA
                .apply_action(&state, 0, &json!({"type": "bid", "card": card}), &mut rng)
                .unwrap();
            state = HAGETAKA
                .apply_action(&state, 1, &json!({"type": "bid", "card": card}), &mut rng)
                .unwrap();
        }
        assert_eq!(state["phase"], json!("finished"));
        assert!(HAGETAKA.is_finished(&state));
        assert_eq!(state["history"].as_array().unwrap().len(), 15);
        let view = HAGETAKA.view_for(&state, 0);
        let standings = view["standings"].as_array().unwrap();
        assert_eq!(standings.len(), 2);
        assert_eq!(standings[0]["rank"], json!(1));
        assert_eq!(standings[1]["rank"], json!(1));
        assert_eq!(view["round"], json!(14));
    }
}
