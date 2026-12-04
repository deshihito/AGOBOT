//! ライアーズダイス（オンライン対戦）のルールモジュール。
//!
//! 原本: deshihito/BOT web/lib/online/games/liarsdice.ts
//! 全員ダイス5個で開始し、自分のダイスだけが見える。手番の人は場全体で
//! 「数字X（2〜6）が少なくともN個ある」と宣言し、次の人は宣言を上げるか
//! チャレンジする。1の目はワイルド。チャレンジで開示し、宣言が嘘なら
//! 宣言者が、本当ならチャレンジャーがダイスを1個失う。最後の1人が勝ち。
//! 状態: { players, leftSeats, diceCounts, dice, phase, round, currentSeat,
//!         currentBid, lastReveal, eliminationOrder, winner }

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct LiarsDice;
pub static LIARSDICE: LiarsDice = LiarsDice;

pub const LD_START_DICE: i64 = 5;

fn seat_key(seat: i64) -> String {
    seat.to_string()
}

fn player_seats(state: &Value) -> Vec<i64> {
    state["players"]
        .as_array()
        .map(|a| a.iter().map(|p| p["seat"].as_i64().unwrap_or(0)).collect())
        .unwrap_or_default()
}

fn player_of(state: &Value, seat: i64) -> bool {
    player_seats(state).contains(&seat)
}

fn left_seats(state: &Value) -> Vec<i64> {
    state["leftSeats"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
        .unwrap_or_default()
}

fn dice_count(state: &Value, seat: i64) -> i64 {
    state["diceCounts"][seat_key(seat)].as_i64().unwrap_or(0)
}

fn dice_of(state: &Value, seat: i64) -> Vec<i64> {
    state["dice"][seat_key(seat)]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
        .unwrap_or_default()
}

/// まだ戦える seat（退出しておらず、ダイスが残っている）。
fn active_seats(state: &Value) -> Vec<i64> {
    let left = left_seats(state);
    player_seats(state)
        .into_iter()
        .filter(|s| !left.contains(s) && dice_count(state, *s) > 0)
        .collect()
}

/// from の次（seat 昇順で循環）の生存者。いなければ from を返す。
fn next_active(state: &Value, from: i64) -> i64 {
    let mut seats = player_seats(state);
    seats.sort();
    let active = active_seats(state);
    if seats.is_empty() {
        return from;
    }
    let start = seats.iter().position(|&s| s == from).unwrap_or(0);
    for step in 1..=seats.len() {
        let candidate = seats[(start + step) % seats.len()];
        if active.contains(&candidate) {
            return candidate;
        }
    }
    from
}

fn roll_dice(count: i64, rng: Rng) -> Vec<i64> {
    (0..count)
        .map(|_| 1 + (rng() * 6.0).floor() as i64)
        .collect()
}

/// ワイルド（1）を込みで、face の個数を数える。
pub fn ld_count_face(dice_by_seat: &Value, face: i64) -> i64 {
    let mut total = 0;
    if let Some(obj) = dice_by_seat.as_object() {
        for (_, dice) in obj {
            if let Some(arr) = dice.as_array() {
                for d in arr {
                    let d = d.as_i64().unwrap_or(0);
                    if d == face || d == 1 {
                        total += 1;
                    }
                }
            }
        }
    }
    total
}

/// 宣言が前の宣言より強いか（初回宣言は常に可）。
pub fn ld_is_raise(prev: &Value, count: i64, face: i64) -> bool {
    if prev.is_null() {
        return true;
    }
    let pc = prev["count"].as_i64().unwrap_or(0);
    let pf = prev["face"].as_i64().unwrap_or(0);
    count > pc || (count == pc && face > pf)
}

fn total_dice_in_play(state: &Value) -> i64 {
    active_seats(state)
        .iter()
        .map(|s| dice_count(state, *s))
        .sum()
}

/// 勝敗が決まったら finished にする。決まらなければ false。
fn finish_if_decided(draft: &mut Value) -> bool {
    let active = active_seats(draft);
    if active.len() > 1 {
        return false;
    }
    draft["phase"] = json!("finished");
    draft["winner"] = if active.len() == 1 {
        json!(active[0])
    } else {
        Value::Null
    };
    true
}

/// チャレンジの解決（draft を破壊的に更新）。
fn resolve_challenge(draft: &mut Value, challenger_seat: i64, rng: Rng) {
    let bid = draft["currentBid"].clone();
    let face = bid["face"].as_i64().unwrap_or(0);
    let bid_seat = bid["seat"].as_i64().unwrap_or(0);
    let bid_count = bid["count"].as_i64().unwrap_or(0);
    let left = left_seats(draft);
    let mut revealed = Map::new();
    for p in player_seats(draft) {
        if left.contains(&p) {
            continue;
        }
        let dice = dice_of(draft, p);
        if !dice.is_empty() {
            revealed.insert(seat_key(p), json!(dice));
        }
    }
    let revealed_value = Value::Object(revealed);
    let actual = ld_count_face(&revealed_value, face);
    let loser_seat = if actual >= bid_count {
        challenger_seat
    } else {
        bid_seat
    };
    draft["lastReveal"] = json!({
        "round": draft["round"],
        "bid": bid,
        "actual": actual,
        "challengerSeat": challenger_seat,
        "loserSeat": loser_seat,
        "dice": revealed_value,
    });
    let new_count = (dice_count(draft, loser_seat) - 1).max(0);
    draft["diceCounts"][seat_key(loser_seat)] = json!(new_count);
    if new_count == 0 {
        let mut elim = draft["eliminationOrder"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|v| v.as_i64().unwrap_or(0))
                    .collect::<Vec<i64>>()
            })
            .unwrap_or_default();
        if !elim.contains(&loser_seat) {
            elim.push(loser_seat);
            draft["eliminationOrder"] = json!(elim);
        }
    }
    draft["currentBid"] = Value::Null;
    if finish_if_decided(draft) {
        return;
    }
    // 次のラウンド: 全員のダイスを振り直し、負けた人から始める。
    draft["round"] = json!(draft["round"].as_i64().unwrap_or(1) + 1);
    let left2 = left_seats(draft);
    let mut new_dice = Map::new();
    for p in player_seats(draft) {
        let count = if left2.contains(&p) {
            0
        } else {
            dice_count(draft, p)
        };
        let rolled = if count > 0 {
            roll_dice(count, rng)
        } else {
            Vec::new()
        };
        new_dice.insert(seat_key(p), json!(rolled));
    }
    draft["dice"] = Value::Object(new_dice);
    draft["currentSeat"] = json!(if active_seats(draft).contains(&loser_seat) {
        loser_seat
    } else {
        next_active(draft, loser_seat)
    });
}

impl OnlineGame for LiarsDice {
    fn id(&self) -> &'static str {
        "liarsdice"
    }
    fn title(&self) -> &'static str {
        "ライアーズダイス"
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
            return Err("ライアーズダイスは2〜6人で遊ぶゲームです".to_string());
        }
        let mut sorted: Vec<SeatInfo> = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut dice_counts = Map::new();
        let mut dice = Map::new();
        for p in &sorted {
            dice_counts.insert(seat_key(p.seat), json!(LD_START_DICE));
            dice.insert(seat_key(p.seat), json!(roll_dice(LD_START_DICE, rng)));
        }
        let players_json: Vec<Value> = sorted
            .iter()
            .map(|p| json!({ "seat": p.seat, "name": p.name }))
            .collect();
        Ok(json!({
            "players": players_json,
            "leftSeats": Vec::<i64>::new(),
            "diceCounts": Value::Object(dice_counts),
            "dice": Value::Object(dice),
            "phase": "bidding",
            "round": 1,
            "currentSeat": sorted[0].seat,
            "currentBid": Value::Null,
            "lastReveal": Value::Null,
            "eliminationOrder": Vec::<i64>::new(),
            "winner": Value::Null,
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        rng: Rng,
    ) -> Result<Value, String> {
        if !player_of(state, seat) {
            return Err("プレイヤーが存在しません".to_string());
        }
        if state["phase"].as_str() == Some("finished") {
            return Err("ゲームは終了しています".to_string());
        }
        if left_seats(state).contains(&seat) {
            return Err("退出したプレイヤーは操作できません".to_string());
        }
        if dice_count(state, seat) <= 0 {
            return Err("脱落したプレイヤーは操作できません".to_string());
        }
        if seat != state["currentSeat"].as_i64().unwrap_or(0) {
            return Err("あなたの手番ではありません".to_string());
        }
        if !action.is_object() {
            return Err("不明なアクションです".to_string());
        }

        if action["type"].as_str() == Some("challenge") {
            if state["currentBid"].is_null() {
                return Err("まだ宣言がないのでチャレンジできません".to_string());
            }
            if state["currentBid"]["seat"].as_i64() == Some(seat) {
                return Err("自分の宣言にはチャレンジできません".to_string());
            }
            let mut draft = state.clone();
            resolve_challenge(&mut draft, seat, rng);
            return Ok(draft);
        }

        if action["type"].as_str() == Some("bid") {
            let count = action["count"].as_i64();
            let face = action["face"].as_i64();
            if count.is_none() || face.is_none() {
                return Err("宣言が不正です".to_string());
            }
            let (count, face) = (count.unwrap(), face.unwrap());
            if !(2..=6).contains(&face) {
                return Err("宣言できる数字は2〜6です（1はワイルド）".to_string());
            }
            let total = total_dice_in_play(state);
            if count < 1 || count > total {
                return Err(format!("個数は1〜{}で宣言してください", total));
            }
            if !ld_is_raise(&state["currentBid"], count, face) {
                return Err(
                    "前の宣言より強くしてください（個数を上げるか、同じ個数で数字を上げる）"
                        .to_string(),
                );
            }
            let mut draft = state.clone();
            draft["currentBid"] = json!({ "count": count, "face": face, "seat": seat });
            let next = next_active(&draft, seat);
            draft["currentSeat"] = json!(next);
            return Ok(draft);
        }

        Err("不明なアクションです".to_string())
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        if !player_of(state, seat) {
            return Value::Null;
        }
        let finished = state["phase"].as_str() == Some("finished");
        let left = left_seats(state);
        let elim: Vec<i64> = state["eliminationOrder"]
            .as_array()
            .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
            .unwrap_or_default();
        let players_view: Vec<Value> = state["players"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|p| {
                let s = p["seat"].as_i64().unwrap_or(0);
                json!({
                    "seat": s,
                    "name": p["name"],
                    "diceCount": dice_count(state, s),
                    "left": left.contains(&s),
                    "eliminated": dice_count(state, s) <= 0,
                    "isCurrent": !finished && state["currentSeat"].as_i64() == Some(s),
                })
            })
            .collect();
        let standings = if finished {
            let winner = state["winner"].as_i64();
            let list: Vec<Value> = player_seats(state)
                .iter()
                .map(|&s| {
                    let rank = if winner == Some(s) {
                        1
                    } else {
                        let idx = elim.iter().position(|&x| x == s);
                        let later = match idx {
                            Some(i) => elim.len() as i64 - 1 - i as i64,
                            None => elim.len() as i64,
                        };
                        2 + later
                    };
                    json!({ "seat": s, "rank": rank })
                })
                .collect();
            Value::Array(list)
        } else {
            Value::Null
        };
        json!({
            "phase": state["phase"],
            "round": state["round"],
            "currentSeat": state["currentSeat"],
            "currentBid": state["currentBid"],
            "totalDice": total_dice_in_play(state),
            "winner": state["winner"],
            "you": {
                "seat": seat,
                "dice": dice_of(state, seat),
                "left": left.contains(&seat),
                "eliminated": dice_count(state, seat) <= 0,
                "isYourTurn": !finished && state["currentSeat"].as_i64() == Some(seat),
            },
            "players": players_view,
            "lastReveal": state["lastReveal"],
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "challenge" => Some(json!({ "type": "challenge" })),
            "bid" => {
                let count = obj.get("count")?.as_i64()?;
                if !(1..=30).contains(&count) {
                    return None;
                }
                let face = obj.get("face")?.as_i64()?;
                if !(2..=6).contains(&face) {
                    return None;
                }
                Some(json!({ "type": "bid", "count": count, "face": face }))
            }
            _ => None,
        }
    }

    fn phase_of(&self, state: &Value) -> String {
        state["phase"].as_str().unwrap_or("").to_string()
    }

    fn is_finished(&self, state: &Value) -> bool {
        state["phase"].as_str() == Some("finished")
    }

    fn on_player_left(&self, state: &Value, seat: i64) -> Option<Result<Value, String>> {
        if !player_of(state, seat) {
            return Some(Err("プレイヤーが存在しません".to_string()));
        }
        if state["phase"].as_str() == Some("finished") || left_seats(state).contains(&seat) {
            return Some(Ok(state.clone()));
        }
        let mut draft = state.clone();
        let mut left = left_seats(&draft);
        left.push(seat);
        draft["leftSeats"] = json!(left);
        draft["dice"][seat_key(seat)] = json!(Vec::<i64>::new());
        if dice_count(&draft, seat) > 0 {
            let mut elim = draft["eliminationOrder"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|v| v.as_i64().unwrap_or(0))
                        .collect::<Vec<i64>>()
                })
                .unwrap_or_default();
            if !elim.contains(&seat) {
                elim.push(seat);
                draft["eliminationOrder"] = json!(elim);
            }
        }
        if finish_if_decided(&mut draft) {
            return Some(Ok(draft));
        }
        if draft["currentSeat"].as_i64() == Some(seat) {
            let next = next_active(&draft, seat);
            draft["currentSeat"] = json!(next);
        }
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
                name: format!("P{}", i),
            })
            .collect()
    }

    fn zero_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    #[test]
    fn initial_state_rolls_five_each() {
        let mut rng = zero_rng();
        let state = LIARSDICE
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        // rng=0 なので全ダイスは1。
        assert_eq!(dice_of(&state, 0), vec![1, 1, 1, 1, 1]);
        assert_eq!(state["currentSeat"], json!(0));
        assert_eq!(state["round"], json!(1));
        let view = LIARSDICE.view_for(&state, 1);
        assert_eq!(view["totalDice"], json!(15));
        assert_eq!(view["you"]["dice"], json!([1, 1, 1, 1, 1]));
        assert_eq!(view["standings"], Value::Null);
    }

    #[test]
    fn bid_must_raise_and_challenge_resolves() {
        let mut rng = zero_rng();
        let state = LIARSDICE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let s1 = LIARSDICE
            .apply_action(
                &state,
                0,
                &json!({"type": "bid", "count": 2, "face": 3}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(s1["currentSeat"], json!(1));
        // 同じか弱い宣言はエラー。
        assert_eq!(
            LIARSDICE
                .apply_action(
                    &s1,
                    1,
                    &json!({"type": "bid", "count": 2, "face": 3}),
                    &mut rng
                )
                .unwrap_err(),
            "前の宣言より強くしてください（個数を上げるか、同じ個数で数字を上げる）"
        );
        assert_eq!(
            LIARSDICE
                .apply_action(
                    &s1,
                    1,
                    &json!({"type": "bid", "count": 1, "face": 1}),
                    &mut rng
                )
                .unwrap_err(),
            "宣言できる数字は2〜6です（1はワイルド）"
        );
        // 全ダイス1（ワイルド）なので face=3 は10個ある → 宣言は本当 → チャレンジャーが負ける。
        let s2 = LIARSDICE
            .apply_action(&s1, 1, &json!({"type": "challenge"}), &mut rng)
            .unwrap();
        assert_eq!(s2["lastReveal"]["actual"], json!(10));
        assert_eq!(s2["lastReveal"]["loserSeat"], json!(1));
        assert_eq!(dice_count(&s2, 1), 4);
        assert_eq!(s2["round"], json!(2));
        assert_eq!(s2["currentSeat"], json!(1));
    }

    #[test]
    fn errors_match_original() {
        let mut rng = zero_rng();
        assert_eq!(
            LIARSDICE
                .create_state(&players(7), &Value::Null, &mut rng)
                .unwrap_err(),
            "ライアーズダイスは2〜6人で遊ぶゲームです"
        );
        let state = LIARSDICE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(
            LIARSDICE
                .apply_action(&state, 0, &json!({"type": "challenge"}), &mut rng)
                .unwrap_err(),
            "まだ宣言がないのでチャレンジできません"
        );
        assert_eq!(
            LIARSDICE
                .apply_action(
                    &state,
                    1,
                    &json!({"type": "bid", "count": 1, "face": 2}),
                    &mut rng
                )
                .unwrap_err(),
            "あなたの手番ではありません"
        );
        assert_eq!(
            LIARSDICE
                .apply_action(
                    &state,
                    9,
                    &json!({"type": "bid", "count": 1, "face": 2}),
                    &mut rng
                )
                .unwrap_err(),
            "プレイヤーが存在しません"
        );
        assert_eq!(
            LIARSDICE.parse_action(&json!({"type": "bid", "count": 0, "face": 3})),
            None
        );
        assert_eq!(
            LIARSDICE.parse_action(&json!({"type": "bid", "count": 3, "face": 4})),
            Some(json!({"type": "bid", "count": 3, "face": 4}))
        );
    }

    #[test]
    fn count_face_includes_wild() {
        let dice = json!({ "0": [1, 3, 3], "1": [2, 1] });
        assert_eq!(ld_count_face(&dice, 3), 4);
        assert_eq!(ld_count_face(&dice, 2), 3);
        assert!(ld_is_raise(&Value::Null, 1, 2));
    }

    #[test]
    fn player_left_finishes_two_player_game() {
        let mut rng = zero_rng();
        let state = LIARSDICE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let next = LIARSDICE.on_player_left(&state, 0).unwrap().unwrap();
        assert!(LIARSDICE.is_finished(&next));
        assert_eq!(next["winner"], json!(1));
    }
}
