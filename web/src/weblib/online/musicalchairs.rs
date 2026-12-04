//! 椅子取り（オンライン対戦）のルールモジュール。3〜8人・ラウンド制。
//!
//! 原本: deshihito/BOT web/lib/online/games/musicalchairs.ts
//! 生存者 n 人に対して椅子は n-1 個。各ラウンド、音楽がランダムな長さ
//! （3〜9秒）流れて止まり、止まった瞬間から全員が「座る」アクションを競う。
//! 一番遅かった1人が脱落し、締切（停止から5秒）までに座れなかった人は
//! 全員「最遅」扱いで、複数いる場合は seat 番号が大きい人が脱落する。
//! 音楽が止まる時刻（stopAt）は内部情報で、ビューには含めない。
//! 状態: { players, leftSeats, eliminatedSeats, round, phase, rngState,
//!         roundStartedAt, stopAt, stoppedAt, reactEndsAt, sits,
//!         intermissionEndsAt, lastResult, winnerSeat }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct MusicalChairs;
pub static MUSICALCHAIRS: MusicalChairs = MusicalChairs;

const MC_REACT_LIMIT_MS: i64 = 5000;
const MC_INTERMISSION_MS: i64 = 4000;
const MC_MUSIC_MIN_MS: i64 = 3000;
const MC_MUSIC_MAX_MS: i64 = 9000;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn i64_arr(v: &Value) -> Vec<i64> {
    v.as_array()
        .map(|items| items.iter().filter_map(|x| x.as_i64()).collect())
        .unwrap_or_default()
}

fn player_exists(state: &Value, seat: i64) -> bool {
    state["players"]
        .as_array()
        .map(|players| players.iter().any(|p| p["seat"].as_i64() == Some(seat)))
        .unwrap_or(false)
}

fn alive_seats(state: &Value) -> Vec<i64> {
    let left = i64_arr(&state["leftSeats"]);
    let eliminated = i64_arr(&state["eliminatedSeats"]);
    state["players"]
        .as_array()
        .map(|players| {
            players
                .iter()
                .filter_map(|p| p["seat"].as_i64())
                .filter(|s| !left.contains(s) && !eliminated.contains(s))
                .collect()
        })
        .unwrap_or_default()
}

fn sits_of(state: &Value) -> Vec<(i64, i64)> {
    state["sits"]
        .as_array()
        .map(|sits| {
            sits.iter()
                .filter_map(|s| Some((s["seat"].as_i64()?, s["order"].as_i64()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// mulberry32。状態を数値で持ち回る。
fn next_random(rng_state: i64) -> (f64, i64) {
    let state32 = rng_state as i32;
    let mut t = state32.wrapping_add(0x6d2b79f5);
    t = (t ^ (((t as u32) >> 15) as i32)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (((t as u32) >> 7) as i32)).wrapping_mul(t | 61));
    let value = ((t ^ (((t as u32) >> 14) as i32)) as u32) as f64 / 4294967296.0;
    (value, t as i64)
}

/// ラウンドを開始する（draft を破壊的に更新）。音楽の長さは内部 RNG で決める。
fn start_round(draft: &mut Value, now: i64) {
    let rng_state = draft["rngState"].as_i64().unwrap_or(0);
    let (value, next_state) = next_random(rng_state);
    draft["rngState"] = json!(next_state);
    let duration =
        MC_MUSIC_MIN_MS + (value * (MC_MUSIC_MAX_MS - MC_MUSIC_MIN_MS) as f64).floor() as i64;
    draft["phase"] = json!("playing");
    draft["roundStartedAt"] = json!(now);
    draft["stopAt"] = json!(now + duration);
    draft["stoppedAt"] = Value::Null;
    draft["reactEndsAt"] = Value::Null;
    draft["sits"] = json!([]);
    draft["intermissionEndsAt"] = Value::Null;
}

/// ラウンドを締め切り、一番遅かった1人を脱落させる（draft を破壊的に更新）。
fn resolve_round(draft: &mut Value, now: i64) {
    let alive = alive_seats(draft);
    let sits = sits_of(draft);
    let sat_seats: Vec<i64> = sits.iter().map(|s| s.0).collect();
    let not_sat: Vec<i64> = alive
        .iter()
        .filter(|s| !sat_seats.contains(s))
        .copied()
        .collect();
    let (eliminated_seat, reason) = if !not_sat.is_empty() {
        // 座れなかった人が最遅。同着なら seat 番号が大きい人が脱落。
        (*not_sat.iter().max().unwrap(), "nosit")
    } else {
        let slowest = sits.iter().max_by_key(|s| s.1).copied().unwrap_or((0, 0));
        (slowest.0, "slowest")
    };
    if let Some(eliminated) = draft["eliminatedSeats"].as_array_mut() {
        eliminated.push(json!(eliminated_seat));
    }
    let mut sorted_sits = sits;
    sorted_sits.sort_by_key(|s| s.1);
    draft["lastResult"] = json!({
        "round": draft["round"],
        "sits": sorted_sits
            .iter()
            .map(|s| json!({ "seat": s.0, "order": s.1 }))
            .collect::<Vec<_>>(),
        "notSat": not_sat,
        "eliminatedSeat": eliminated_seat,
        "reason": reason,
    });
    draft["reactEndsAt"] = Value::Null;
    let remaining = alive_seats(draft);
    if remaining.len() <= 1 {
        draft["phase"] = json!("finished");
        draft["winnerSeat"] = if remaining.len() == 1 {
            json!(remaining[0])
        } else {
            Value::Null
        };
        draft["intermissionEndsAt"] = Value::Null;
        return;
    }
    draft["phase"] = json!("intermission");
    draft["intermissionEndsAt"] = json!(now + MC_INTERMISSION_MS);
}

/// 生存者が1人以下になったら終了させる。true なら終了した。
fn finish_if_one_left(draft: &mut Value) -> bool {
    let remaining = alive_seats(draft);
    if remaining.len() > 1 {
        return false;
    }
    draft["phase"] = json!("finished");
    draft["winnerSeat"] = if remaining.len() == 1 {
        json!(remaining[0])
    } else {
        Value::Null
    };
    draft["reactEndsAt"] = Value::Null;
    draft["intermissionEndsAt"] = Value::Null;
    true
}

impl OnlineGame for MusicalChairs {
    fn id(&self) -> &'static str {
        "musicalchairs"
    }
    fn title(&self) -> &'static str {
        "椅子取り"
    }
    fn min_players(&self) -> usize {
        3
    }
    fn max_players(&self) -> usize {
        8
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
        if players.len() < 3 || players.len() > 8 {
            return Err("椅子取りは3〜8人で遊ぶゲームです".to_string());
        }
        let mut sorted = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let rng_state = (rng() * 0x7fffffffu32 as f64).floor() as i64;
        let mut state = json!({
            "players": serde_json::to_value(&sorted).unwrap(),
            "leftSeats": [],
            "eliminatedSeats": [],
            "round": 0,
            "phase": "playing",
            "rngState": rng_state,
            "roundStartedAt": 0,
            "stopAt": 0,
            "stoppedAt": Value::Null,
            "reactEndsAt": Value::Null,
            "sits": [],
            "intermissionEndsAt": Value::Null,
            "lastResult": Value::Null,
            "winnerSeat": Value::Null,
        });
        start_round(&mut state, now_ms());
        Ok(state)
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if !action.is_object() {
            return Err("不明なアクションです".to_string());
        }
        if !player_exists(state, seat) {
            return Err("プレイヤーが存在しません".to_string());
        }
        if state["phase"].as_str() == Some("finished") {
            return Err("ゲームは終了しています".to_string());
        }
        if i64_arr(&state["leftSeats"]).contains(&seat) {
            return Err("退出したプレイヤーは操作できません".to_string());
        }
        if i64_arr(&state["eliminatedSeats"]).contains(&seat) {
            return Err("脱落したプレイヤーは操作できません".to_string());
        }
        if action["type"].as_str() != Some("sit") {
            return Err("不明なアクションです".to_string());
        }
        if state["phase"].as_str() != Some("racing") {
            return Err("音楽が止まるまで座れません".to_string());
        }
        if sits_of(state).iter().any(|s| s.0 == seat) {
            return Err("すでに座っています".to_string());
        }
        let now = now_ms();
        if let Some(react_ends) = state["reactEndsAt"].as_i64() {
            if now > react_ends {
                return Err("制限時間を過ぎています".to_string());
            }
        }
        let mut draft = state.clone();
        let order = sits_of(&draft).len() as i64;
        if let Some(sits) = draft["sits"].as_array_mut() {
            sits.push(json!({ "seat": seat, "order": order }));
        }
        // 全員座ったら即締め切る。
        let sits_now = sits_of(&draft);
        if alive_seats(&draft)
            .iter()
            .all(|s| sits_now.iter().any(|x| x.0 == *s))
        {
            resolve_round(&mut draft, now);
        }
        Ok(draft)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        // 原本は存在しないプレイヤーへの viewFor で throw する。
        // trait の view_for は Result を返せないため panic で再現する。
        if !player_exists(state, seat) {
            panic!("プレイヤーが存在しません");
        }
        let alive = alive_seats(state);
        let finished = state["phase"].as_str() == Some("finished");
        let sits = sits_of(state);
        let left = i64_arr(&state["leftSeats"]);
        let standings: Value = if finished {
            // 勝者が1位、脱落が新しい順に2位、3位…。
            let elim_desc: Vec<i64> = i64_arr(&state["eliminatedSeats"])
                .into_iter()
                .rev()
                .collect();
            let winner = state["winnerSeat"].as_i64();
            Value::Array(
                state["players"]
                    .as_array()
                    .map(|players| {
                        players
                            .iter()
                            .map(|p| {
                                let s = p["seat"].as_i64().unwrap_or(-1);
                                let rank = if Some(s) == winner {
                                    1
                                } else {
                                    let idx = elim_desc
                                        .iter()
                                        .position(|e| *e == s)
                                        .map(|i| i as i64)
                                        .unwrap_or(-1);
                                    2 + idx.max(0)
                                };
                                json!({ "seat": s, "rank": rank })
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            )
        } else {
            Value::Null
        };
        let phase = state["phase"].as_str().unwrap_or("");
        json!({
            "phase": state["phase"],
            "round": state["round"],
            "aliveCount": alive.len(),
            "chairs": alive.len().saturating_sub(1),
            "reactEndsAt": if phase == "racing" { state["reactEndsAt"].clone() } else { Value::Null },
            "intermissionEndsAt": if phase == "intermission" { state["intermissionEndsAt"].clone() } else { Value::Null },
            "lastResult": state["lastResult"],
            "winnerSeat": state["winnerSeat"],
            "you": {
                "seat": seat,
                "alive": alive.contains(&seat),
                "left": left.contains(&seat),
                "sat": sits.iter().any(|s| s.0 == seat),
            },
            "players": state["players"]
                .as_array()
                .map(|players| {
                    players
                        .iter()
                        .map(|p| {
                            let s = p["seat"].as_i64().unwrap_or(-1);
                            json!({
                                "seat": s,
                                "name": p["name"],
                                "alive": alive.contains(&s),
                                "left": left.contains(&s),
                                "sat": sits.iter().any(|x| x.0 == s),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default(),
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        if raw.is_array() {
            return None;
        }
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? == "sit" {
            Some(json!({ "type": "sit" }))
        } else {
            None
        }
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
        // 退出はその時点で脱落扱い（このラウンドの座席争いからも外れる）。
        if !i64_arr(&draft["eliminatedSeats"]).contains(&seat) {
            if let Some(eliminated) = draft["eliminatedSeats"].as_array_mut() {
                eliminated.push(json!(seat));
            }
        }
        let sits: Vec<Value> = sits_of(&draft)
            .into_iter()
            .filter(|s| s.0 != seat)
            .map(|s| json!({ "seat": s.0, "order": s.1 }))
            .collect();
        draft["sits"] = Value::Array(sits);
        if finish_if_one_left(&mut draft) {
            return Some(Ok(draft));
        }
        // レース中に残り全員が座り終えていたら締め切る。
        if draft["phase"].as_str() == Some("racing") {
            let alive = alive_seats(&draft);
            let sits_now = sits_of(&draft);
            if !alive.is_empty() && alive.iter().all(|s| sits_now.iter().any(|x| x.0 == *s)) {
                resolve_round(&mut draft, now_ms());
            }
        }
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        let phase = state["phase"].as_str().unwrap_or("");
        if phase == "playing" && now >= state["stopAt"].as_i64().unwrap_or(i64::MAX) {
            let mut draft = state.clone();
            draft["phase"] = json!("racing");
            draft["stoppedAt"] = state["stopAt"].clone();
            let stop_at = state["stopAt"].as_i64().unwrap_or(0);
            draft["reactEndsAt"] = json!(stop_at + MC_REACT_LIMIT_MS);
            return Some(draft);
        }
        if phase == "racing" {
            if let Some(react_ends) = state["reactEndsAt"].as_i64() {
                if now >= react_ends {
                    let mut draft = state.clone();
                    resolve_round(&mut draft, now);
                    return Some(draft);
                }
            }
            return None;
        }
        if phase == "intermission" {
            if let Some(ends) = state["intermissionEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    let round = draft["round"].as_i64().unwrap_or(0);
                    draft["round"] = json!(round + 1);
                    start_round(&mut draft, now);
                    return Some(draft);
                }
            }
            return None;
        }
        None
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

    fn zero_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    fn racing_state() -> Value {
        let mut rng = zero_rng();
        let state = MUSICALCHAIRS
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        let stop_at = state["stopAt"].as_i64().unwrap();
        MUSICALCHAIRS.tick(&state, stop_at).unwrap()
    }

    #[test]
    fn create_and_tick_to_racing_hides_stop_at() {
        let mut rng = zero_rng();
        let state = MUSICALCHAIRS
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("playing"));
        assert_eq!(state["round"], json!(0));
        let started = state["roundStartedAt"].as_i64().unwrap();
        let stop_at = state["stopAt"].as_i64().unwrap();
        // 音楽は3〜9秒。
        assert!(stop_at - started >= 3000 && stop_at - started < 9000);
        // 止まる前は tick で変化しない。
        assert!(MUSICALCHAIRS.tick(&state, stop_at - 1).is_none());
        let view = MUSICALCHAIRS.view_for(&state, 0);
        assert!(view.get("stopAt").is_none());
        assert_eq!(view["aliveCount"], json!(3));
        assert_eq!(view["chairs"], json!(2));
        assert_eq!(view["reactEndsAt"], Value::Null);

        let racing = MUSICALCHAIRS.tick(&state, stop_at).unwrap();
        assert_eq!(racing["phase"], json!("racing"));
        assert_eq!(racing["reactEndsAt"], json!(stop_at + 5000));
        assert_eq!(racing["stoppedAt"], json!(stop_at));
    }

    #[test]
    fn sit_errors_match_original() {
        let mut rng = zero_rng();
        let state = MUSICALCHAIRS
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(
            MUSICALCHAIRS
                .apply_action(&state, 0, &json!({"type": "sit"}), &mut rng)
                .unwrap_err(),
            "音楽が止まるまで座れません"
        );
        assert_eq!(
            MUSICALCHAIRS
                .apply_action(&state, 9, &json!({"type": "sit"}), &mut rng)
                .unwrap_err(),
            "プレイヤーが存在しません"
        );
        assert_eq!(
            MUSICALCHAIRS
                .apply_action(&state, 0, &json!({"type": "stand"}), &mut rng)
                .unwrap_err(),
            "不明なアクションです"
        );
        assert_eq!(
            MUSICALCHAIRS
                .create_state(&players(2), &Value::Null, &mut rng)
                .unwrap_err(),
            "椅子取りは3〜8人で遊ぶゲームです"
        );
        assert_eq!(
            MUSICALCHAIRS.parse_action(&json!({"type": "sit"})),
            Some(json!({"type": "sit"}))
        );
        assert!(MUSICALCHAIRS
            .parse_action(&json!({"type": "stand"}))
            .is_none());
    }

    #[test]
    fn slowest_sitter_is_eliminated_then_intermission() {
        let mut rng = zero_rng();
        let mut state = racing_state();
        for seat in 0..3i64 {
            state = MUSICALCHAIRS
                .apply_action(&state, seat, &json!({"type": "sit"}), &mut rng)
                .unwrap();
        }
        // 全員座った時点で即締切。一番遅い seat2 が脱落。
        assert_eq!(state["phase"], json!("intermission"));
        assert_eq!(state["lastResult"]["eliminatedSeat"], json!(2));
        assert_eq!(state["lastResult"]["reason"], json!("slowest"));
        assert_eq!(state["lastResult"]["notSat"], json!([]));
        assert_eq!(i64_arr(&state["eliminatedSeats"]), vec![2]);
        // 脱落者はもう座れない。
        assert_eq!(
            MUSICALCHAIRS
                .apply_action(&state, 2, &json!({"type": "sit"}), &mut rng)
                .unwrap_err(),
            "脱落したプレイヤーは操作できません"
        );
        // 休憩が終わると次のラウンドが始まる。
        let ends = state["intermissionEndsAt"].as_i64().unwrap();
        let next = MUSICALCHAIRS.tick(&state, ends).unwrap();
        assert_eq!(next["phase"], json!("playing"));
        assert_eq!(next["round"], json!(1));
        assert_eq!(next["sits"], json!([]));
    }

    #[test]
    fn timeout_eliminates_largest_notsat_seat_and_finishes() {
        let mut rng = zero_rng();
        let state = racing_state();
        // seat0 だけ座る。残り2人は座れず、大きい seat2 が脱落。
        let state = MUSICALCHAIRS
            .apply_action(&state, 0, &json!({"type": "sit"}), &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("racing"));
        let react_ends = state["reactEndsAt"].as_i64().unwrap();
        let state = MUSICALCHAIRS.tick(&state, react_ends).unwrap();
        assert_eq!(state["lastResult"]["eliminatedSeat"], json!(2));
        assert_eq!(state["lastResult"]["reason"], json!("nosit"));
        assert_eq!(state["lastResult"]["notSat"], json!([1, 2]));
        assert_eq!(state["phase"], json!("intermission"));

        // 次ラウンド: seat0 が座り seat1 が座れなければ seat1 脱落で終了。
        let ends = state["intermissionEndsAt"].as_i64().unwrap();
        let state = MUSICALCHAIRS.tick(&state, ends).unwrap();
        let stop_at = state["stopAt"].as_i64().unwrap();
        let state = MUSICALCHAIRS.tick(&state, stop_at).unwrap();
        let state = MUSICALCHAIRS
            .apply_action(&state, 0, &json!({"type": "sit"}), &mut rng)
            .unwrap();
        let react_ends = state["reactEndsAt"].as_i64().unwrap();
        let state = MUSICALCHAIRS.tick(&state, react_ends).unwrap();
        assert_eq!(state["phase"], json!("finished"));
        assert_eq!(state["winnerSeat"], json!(0));
        assert!(MUSICALCHAIRS.is_finished(&state));
        let view = MUSICALCHAIRS.view_for(&state, 0);
        let standings = view["standings"].as_array().unwrap();
        assert_eq!(standings[0], json!({"seat": 0, "rank": 1}));
        assert_eq!(standings[1], json!({"seat": 1, "rank": 2}));
        assert_eq!(standings[2], json!({"seat": 2, "rank": 3}));
    }

    #[test]
    fn player_left_is_eliminated() {
        let mut rng = zero_rng();
        let state = MUSICALCHAIRS
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        let state = MUSICALCHAIRS.on_player_left(&state, 1).unwrap().unwrap();
        assert_eq!(i64_arr(&state["leftSeats"]), vec![1]);
        assert_eq!(i64_arr(&state["eliminatedSeats"]), vec![1]);
        assert_eq!(state["phase"], json!("playing"));
        assert_eq!(
            MUSICALCHAIRS
                .apply_action(&state, 1, &json!({"type": "sit"}), &mut rng)
                .unwrap_err(),
            "退出したプレイヤーは操作できません"
        );
        // 残り1人になるまで退出すると終了する。
        let state = MUSICALCHAIRS.on_player_left(&state, 2).unwrap().unwrap();
        assert_eq!(state["phase"], json!("finished"));
        assert_eq!(state["winnerSeat"], json!(0));
    }
}
