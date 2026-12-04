//! スピード（トランプ）のルールモジュール。2人専用・同時進行（手番なし）。
//!
//! 原本: deshihito/BOT web/lib/online/games/speed.ts
//! カード: id 0〜51、rank = (id % 13) + 1（1=A … 13=K）。
//! 各プレイヤーは場札4枚（表向き・公開）と山札を持ち、中央の2山のうち
//! ランクが±1つながり（A と K も循環）の場札を出せる。両者とも出せる札が
//! 無いときは両者の「つなぎ札」で各自の山札（尽きたら場札）から中央へ置く。
//! 状態: { players, hands, stocks, centers, connectReady, connectCount,
//!         finished, winner, leftSeats, lastPlay }

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Speed;
pub static SPEED: Speed = Speed;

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

fn rank_of(id: i64) -> i64 {
    (id % 13) + 1
}

fn can_play_on(card: i64, top: i64) -> bool {
    let diff = (rank_of(card) - rank_of(top) + 13) % 13;
    diff == 1 || diff == 12
}

fn cards_of(state: &Value, key: &str, seat: i64) -> Vec<i64> {
    state[key][seat as usize]
        .as_array()
        .map(|cards| cards.iter().filter_map(as_int).collect())
        .unwrap_or_default()
}

fn total_of(state: &Value, seat: i64) -> i64 {
    (cards_of(state, "hands", seat).len() + cards_of(state, "stocks", seat).len()) as i64
}

/// seat が現在出せる手の一覧（{handIndex, center} の列）。
fn legal_plays(state: &Value, seat: i64) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    if !(0..=1).contains(&seat) {
        return out;
    }
    let hand = cards_of(state, "hands", seat);
    for (hand_index, card) in hand.iter().enumerate() {
        for center in 0..2i64 {
            let pile = cards_of(state, "centers", center);
            match pile.last() {
                None => out.push((hand_index as i64, center)),
                Some(top) => {
                    if can_play_on(*card, *top) {
                        out.push((hand_index as i64, center));
                    }
                }
            }
        }
    }
    out
}

fn check_winner(mut state: Value) -> Value {
    for seat in 0..2i64 {
        if total_of(&state, seat) == 0 {
            state["finished"] = json!(true);
            state["winner"] = json!(seat);
            return state;
        }
    }
    state
}

/// 場札が上限未満で山札が残っていれば補充する。
fn refill_hand(state: &mut Value, seat: i64) {
    loop {
        let hand_len = cards_of(state, "hands", seat).len();
        let stock_len = cards_of(state, "stocks", seat).len();
        if hand_len >= 4 || stock_len == 0 {
            break;
        }
        let card = state["stocks"][seat as usize]
            .as_array_mut()
            .and_then(|stock| stock.pop());
        if let Some(card) = card {
            if let Some(hand) = state["hands"][seat as usize].as_array_mut() {
                hand.push(card);
            }
        } else {
            break;
        }
    }
}

/// 両者のつなぎ札リクエストがそろったときの山リセット。
fn apply_connect_reset(state: &Value) -> Value {
    let mut next = state.clone();
    for seat in 0..2i64 {
        let card = {
            let from_stock = next["stocks"][seat as usize]
                .as_array_mut()
                .and_then(|stock| if stock.is_empty() { None } else { stock.pop() });
            match from_stock {
                Some(c) => Some(c),
                None => next["hands"][seat as usize]
                    .as_array_mut()
                    .and_then(|hand| if hand.is_empty() { None } else { hand.pop() }),
            }
        };
        if let Some(card) = card {
            if let Some(pile) = next["centers"][seat as usize].as_array_mut() {
                pile.push(card);
            }
        }
    }
    next["connectReady"] = json!([false, false]);
    let count = state["connectCount"].as_i64().unwrap_or(0);
    next["connectCount"] = json!(count + 1);
    check_winner(next)
}

impl OnlineGame for Speed {
    fn id(&self) -> &'static str {
        "speed"
    }
    fn title(&self) -> &'static str {
        "スピード"
    }
    fn min_players(&self) -> usize {
        2
    }
    fn max_players(&self) -> usize {
        2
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
        if players.len() != 2 {
            return Err("スピードは2人専用です".to_string());
        }
        let mut deck: Vec<i64> = (0..52).collect();
        for i in (1..deck.len()).rev() {
            let j = (rng() * (i + 1) as f64).floor() as usize;
            let j = j.min(i);
            deck.swap(i, j);
        }
        let mut dealt: [Vec<i64>; 2] = [Vec::new(), Vec::new()];
        for (i, card) in deck.iter().enumerate() {
            dealt[i % 2].push(*card);
        }
        let mut hands: Vec<Value> = Vec::new();
        let mut stocks: Vec<Vec<i64>> = Vec::new();
        for cards in &dealt {
            hands.push(json!(cards[..4]));
            stocks.push(cards[4..].to_vec());
        }
        // 開始のつなぎ札として、各自の山札の上から1枚を中央へ出す。
        let mut centers: Vec<Value> = Vec::new();
        for stock in stocks.iter_mut() {
            let top = stock.pop().unwrap_or(0);
            centers.push(json!([top]));
        }
        Ok(json!({
            "players": serde_json::to_value(players).unwrap(),
            "hands": hands,
            "stocks": stocks,
            "centers": centers,
            "connectReady": [false, false],
            "connectCount": 0,
            "finished": false,
            "winner": Value::Null,
            "leftSeats": [],
            "lastPlay": Value::Null,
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
            return Err("対局は終了しています".to_string());
        }
        if seat != 0 && seat != 1 {
            return Err("参加者ではありません".to_string());
        }
        if seat_list(state).contains(&seat) {
            return Err("退出済みのプレイヤーは操作できません".to_string());
        }
        if !action.is_object() {
            return Err("不明なアクションです".to_string());
        }

        if action["type"].as_str() == Some("connect") {
            if !legal_plays(state, seat).is_empty() {
                return Err("出せる札があるので、つなぎ札は出せません".to_string());
            }
            let ready = state["connectReady"][seat as usize]
                .as_bool()
                .unwrap_or(false);
            if ready {
                return Ok(state.clone());
            }
            let mut next = state.clone();
            next["connectReady"][seat as usize] = json!(true);
            let both = next["connectReady"]
                .as_array()
                .map(|r| r.iter().all(|v| v.as_bool().unwrap_or(false)))
                .unwrap_or(false);
            if both {
                return Ok(apply_connect_reset(&next));
            }
            return Ok(next);
        }

        if action["type"].as_str() == Some("play") {
            let hand = cards_of(state, "hands", seat);
            let hand_index = as_int(&action["handIndex"]).unwrap_or(-1);
            if hand_index < 0 || hand_index as usize >= hand.len() {
                return Err("その場札はありません".to_string());
            }
            let center = as_int(&action["center"]).unwrap_or(-1);
            if center != 0 && center != 1 {
                return Err("中央の山の指定が不正です".to_string());
            }
            let card = hand[hand_index as usize];
            let pile = cards_of(state, "centers", center);
            if let Some(top) = pile.last() {
                if !can_play_on(card, *top) {
                    return Err("場の札と±1つながりの札しか出せません".to_string());
                }
            }
            let mut next = state.clone();
            if let Some(h) = next["hands"][seat as usize].as_array_mut() {
                h.remove(hand_index as usize);
            }
            if let Some(p) = next["centers"][center as usize].as_array_mut() {
                p.push(json!(card));
            }
            next["connectReady"] = json!([false, false]);
            next["lastPlay"] = json!({ "seat": seat, "card": card, "center": center });
            refill_hand(&mut next, seat);
            return Ok(check_winner(next));
        }

        Err("不明なアクションです".to_string())
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let me: i64 = if seat == 1 { 1 } else { 0 };
        let opp: i64 = 1 - me;
        let side = |s: i64| {
            let name = state["players"][s as usize]["name"]
                .as_str()
                .map(|n| n.to_string())
                .unwrap_or_else(|| format!("プレイヤー{}", s + 1));
            json!({
                "seat": s,
                "name": name,
                "hand": state["hands"][s as usize],
                "stockCount": cards_of(state, "stocks", s).len(),
                "total": total_of(state, s),
                "left": seat_list(state).contains(&s),
            })
        };
        let finished = state["finished"].as_bool().unwrap_or(false);
        let plays: Vec<Value> = if finished {
            Vec::new()
        } else {
            legal_plays(state, me)
                .iter()
                .map(|(h, c)| json!({ "handIndex": h, "center": c }))
                .collect()
        };
        let centers: Vec<Value> = (0..2i64)
            .map(|center| {
                let pile = cards_of(state, "centers", center);
                json!({
                    "top": pile.last().map(|t| json!(t)).unwrap_or(Value::Null),
                    "count": pile.len(),
                })
            })
            .collect();
        json!({
            "you": side(me),
            "opponent": side(opp),
            "centers": centers,
            "connectReady": state["connectReady"],
            "yourPlays": plays,
            "youCanConnect": !finished && plays.is_empty(),
            "finished": finished,
            "winner": state["winner"],
            "connectCount": state["connectCount"],
            "lastPlay": state["lastPlay"],
            "players": state["players"],
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "connect" => Some(json!({ "type": "connect" })),
            "play" => {
                let hand_index = as_int(obj.get("handIndex")?)?;
                if !(0..=15).contains(&hand_index) {
                    return None;
                }
                let center = as_int(obj.get("center")?)?;
                if center != 0 && center != 1 {
                    return None;
                }
                Some(json!({ "type": "play", "handIndex": hand_index, "center": center }))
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
        if state["finished"].as_bool().unwrap_or(false) {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        let mut left = seat_list(&next);
        if !left.contains(&seat) {
            left.push(seat);
            next["leftSeats"] = json!(left);
        }
        next["finished"] = json!(true);
        next["winner"] = json!(if seat == 0 { 1 } else { 0 });
        Some(Ok(next))
    }
}

fn seat_list(state: &Value) -> Vec<i64> {
    state["leftSeats"]
        .as_array()
        .map(|items| items.iter().filter_map(as_int).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players() -> Vec<SeatInfo> {
        vec![
            SeatInfo {
                seat: 0,
                name: "A".into(),
            },
            SeatInfo {
                seat: 1,
                name: "B".into(),
            },
        ]
    }

    /// rng が常に 0.99 を返すとシャッフルは恒等（j = i）になる。
    fn identity_rng() -> impl FnMut() -> f64 {
        || 0.99
    }

    #[test]
    fn initial_deal_with_identity_shuffle() {
        let mut rng = identity_rng();
        let state = SPEED
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        // 交互配布: seat0 は偶数 id、seat1 は奇数 id。
        assert_eq!(state["hands"][0], json!([0, 2, 4, 6]));
        assert_eq!(state["hands"][1], json!([1, 3, 5, 7]));
        assert_eq!(state["centers"][0], json!([50]));
        assert_eq!(state["centers"][1], json!([51]));
        let view = SPEED.view_for(&state, 0);
        assert_eq!(view["you"]["stockCount"], json!(21));
        assert_eq!(view["you"]["total"], json!(25));
        assert_eq!(view["opponent"]["hand"], json!([1, 3, 5, 7]));
        assert_eq!(view["centers"][0]["top"], json!(50));
        assert_eq!(view["centers"][1]["count"], json!(1));
        // 山札の中身はビューに含まれない。
        assert!(view["you"].get("stock").is_none());
    }

    #[test]
    fn play_matching_card_and_refill() {
        let mut rng = identity_rng();
        let state = SPEED
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        // seat0 の場札 0（rank1）は中央1の 51（rank13）と循環でつながる。
        let view = SPEED.view_for(&state, 0);
        assert!(view["yourPlays"]
            .as_array()
            .unwrap()
            .contains(&json!({"handIndex": 0, "center": 1})));
        let next = SPEED
            .apply_action(
                &state,
                0,
                &json!({"type": "play", "handIndex": 0, "center": 1}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(next["lastPlay"], json!({"seat": 0, "card": 0, "center": 1}));
        // 出した分は山札から補充され、場札は4枚に戻る。
        assert_eq!(cards_of(&next, "hands", 0).len(), 4);
        assert!(!cards_of(&next, "hands", 0).contains(&0));
        assert_eq!(cards_of(&next, "centers", 1), vec![51, 0]);
        assert_eq!(total_of(&next, 0), 24);
    }

    #[test]
    fn play_and_connect_errors_match_original() {
        let mut rng = identity_rng();
        let state = SPEED
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        // rank3 の場札（id2）は rank12 の中央0へは出せない。
        assert_eq!(
            SPEED
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "play", "handIndex": 1, "center": 0}),
                    &mut rng,
                )
                .unwrap_err(),
            "場の札と±1つながりの札しか出せません"
        );
        assert_eq!(
            SPEED
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "play", "handIndex": 9, "center": 0}),
                    &mut rng,
                )
                .unwrap_err(),
            "その場札はありません"
        );
        assert_eq!(
            SPEED
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "play", "handIndex": 0, "center": 2}),
                    &mut rng,
                )
                .unwrap_err(),
            "中央の山の指定が不正です"
        );
        // 出せる札がある間はつなぎ札を要求できない。
        assert_eq!(
            SPEED
                .apply_action(&state, 0, &json!({"type": "connect"}), &mut rng)
                .unwrap_err(),
            "出せる札があるので、つなぎ札は出せません"
        );
        assert_eq!(
            SPEED
                .apply_action(&state, 5, &json!({"type": "connect"}), &mut rng)
                .unwrap_err(),
            "参加者ではありません"
        );
    }

    #[test]
    fn connect_reset_when_both_request() {
        let mut rng = identity_rng();
        let mut state = SPEED
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        // どちらも出せない場面を直接作る: 中央 top を rank7 にし、
        // 両者の場札を rank の離れた札だけにする。
        state["hands"] = json!([[0, 1, 2, 3], [0, 1, 2, 3]]);
        state["centers"] = json!([[6], [19]]);
        assert!(legal_plays(&state, 0).is_empty());
        assert!(legal_plays(&state, 1).is_empty());
        let state = SPEED
            .apply_action(&state, 0, &json!({"type": "connect"}), &mut rng)
            .unwrap();
        assert_eq!(state["connectReady"], json!([true, false]));
        // 同じ人の再リクエストは無変化。
        let again = SPEED
            .apply_action(&state, 0, &json!({"type": "connect"}), &mut rng)
            .unwrap();
        assert_eq!(again, state);
        let state = SPEED
            .apply_action(&state, 1, &json!({"type": "connect"}), &mut rng)
            .unwrap();
        assert_eq!(state["connectReady"], json!([false, false]));
        assert_eq!(state["connectCount"], json!(1));
        // 各自の山札の上（末尾）が中央の自山へ移っている。
        assert_eq!(cards_of(&state, "centers", 0).len(), 2);
        assert_eq!(cards_of(&state, "centers", 1).len(), 2);
    }

    #[test]
    fn winner_when_cards_exhausted_and_player_left() {
        let mut rng = identity_rng();
        let mut state = SPEED
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        // seat0 の残りを場札1枚だけにし、つながる中央を用意する。
        state["hands"] = json!([[0], [1, 3, 5, 7]]);
        state["stocks"] = json!([[], [9, 11]]);
        state["centers"] = json!([[51], [50]]);
        let next = SPEED
            .apply_action(
                &state,
                0,
                &json!({"type": "play", "handIndex": 0, "center": 0}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(next["finished"], json!(true));
        assert_eq!(next["winner"], json!(0));
        assert!(SPEED.is_finished(&next));

        let state = SPEED
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        let left = SPEED.on_player_left(&state, 0).unwrap().unwrap();
        assert_eq!(left["winner"], json!(1));
        assert_eq!(left["leftSeats"], json!([0]));
        assert_eq!(
            SPEED
                .apply_action(&left, 0, &json!({"type": "connect"}), &mut rng)
                .unwrap_err(),
            "対局は終了しています"
        );
    }

    #[test]
    fn parse_action_bounds() {
        assert_eq!(
            SPEED.parse_action(&json!({"type": "connect"})),
            Some(json!({"type": "connect"}))
        );
        assert_eq!(
            SPEED.parse_action(&json!({"type": "play", "handIndex": 15, "center": 1})),
            Some(json!({"type": "play", "handIndex": 15, "center": 1}))
        );
        assert!(SPEED
            .parse_action(&json!({"type": "play", "handIndex": 16, "center": 1}))
            .is_none());
        assert!(SPEED
            .parse_action(&json!({"type": "play", "handIndex": 0, "center": 2}))
            .is_none());
    }
}
