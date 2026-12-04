//! ストップウォッチ対戦（オンライン）のルールモジュール。
//!
//! 原本: deshihito/BOT web/lib/online/games/stopbattle.ts
//! 全5ラウンド。各ラウンドは counting（経過を表示しないブラインドで各自が
//! 「止める」を送る）→ reveal（記録と誤差を開示、6秒）→ 次のラウンド。
//! 計測はサーバー時刻で行い、締切は全員が止めた時点または開始から
//! 「目標 + 10秒」を過ぎた時点。誤差が最も小さい提出者1人だけが得点する
//! （同誤差なら先に止めた方）。得点は 100 − 誤差0.1秒ごとに1点、最低10点。
//! 状態: { players, leftSeats, round, phase, roundStartedAt, roundEndsAt,
//!         revealEndsAt, stops, scores, history }

use serde_json::{json, Map, Value};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{OnlineGame, Rng, SeatInfo};

pub struct StopBattle;
pub static STOPBATTLE: StopBattle = StopBattle;

pub const SB_TOTAL_ROUNDS: i64 = 5;
pub const SB_TARGETS_MS: [i64; 5] = [7000, 10000, 13000, 8500, 11500];
pub const SB_OVERRUN_MS: i64 = 10000;
pub const SB_REVEAL_MS: i64 = 6000;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn sb_target_for_round(round: i64) -> i64 {
    let idx = round.min(SB_TARGETS_MS.len() as i64 - 1).max(0) as usize;
    SB_TARGETS_MS[idx]
}

/// 誤差から得点を計算する（0.1秒ごとに1点減点、最低10点）。
pub fn sb_score_for_error(error_ms: i64) -> i64 {
    if error_ms < 0 {
        return 10;
    }
    (100 - error_ms / 100).max(10)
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

fn score_of(state: &Value, seat: i64) -> i64 {
    state["scores"][seat.to_string()].as_i64().unwrap_or(0)
}

fn active_seats(state: &Value) -> Vec<i64> {
    let left = left_seats(state);
    player_seats(state)
        .into_iter()
        .filter(|s| !left.contains(s))
        .collect()
}

fn stops_of(state: &Value) -> Vec<Value> {
    state["stops"].as_array().cloned().unwrap_or_default()
}

/// counting を締め切り、採点して reveal へ移す（draft を破壊的に更新）。
fn close_round(draft: &mut Value, now: i64) {
    let round = draft["round"].as_i64().unwrap_or(0);
    let target = sb_target_for_round(round);
    let left = left_seats(draft);
    let stops = stops_of(draft);
    // 誤差が最も小さい提出者（同誤差なら先に止めた方）を1人だけ得点者にする。
    let mut best: Option<(i64, i64)> = None; // (seat, errorMs)
    for stop in &stops {
        let s = stop["seat"].as_i64().unwrap_or(0);
        if left.contains(&s) {
            continue;
        }
        let error = (stop["elapsedMs"].as_i64().unwrap_or(0) - target).abs();
        if best.is_none() || error < best.unwrap().1 {
            best = Some((s, error));
        }
    }
    let mut results: Vec<Value> = Vec::new();
    for p in player_seats(draft) {
        let stop = stops.iter().find(|s| s["seat"].as_i64() == Some(p));
        let elapsed = match stop {
            Some(s) if !left.contains(&p) => s["elapsedMs"].as_i64(),
            _ => None,
        };
        let error = elapsed.map(|e| (e - target).abs());
        let winner = best.map(|(bs, _)| bs == p).unwrap_or(false);
        let gained = if winner {
            error.map(sb_score_for_error).unwrap_or(0)
        } else {
            0
        };
        results.push(json!({
            "seat": p,
            "elapsedMs": elapsed,
            "errorMs": error,
            "gained": gained,
            "winner": winner,
        }));
    }
    let mut scores = draft["scores"].as_object().cloned().unwrap_or_default();
    for r in &results {
        let s = r["seat"].as_i64().unwrap_or(0);
        let cur = scores
            .get(&s.to_string())
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        scores.insert(
            s.to_string(),
            json!(cur + r["gained"].as_i64().unwrap_or(0)),
        );
    }
    draft["scores"] = Value::Object(scores);
    let mut history = draft["history"].as_array().cloned().unwrap_or_default();
    history.push(json!({ "roundIndex": round, "targetMs": target, "results": results }));
    draft["history"] = Value::Array(history);
    draft["stops"] = json!(Vec::<Value>::new());
    draft["phase"] = json!("reveal");
    draft["roundStartedAt"] = Value::Null;
    draft["roundEndsAt"] = Value::Null;
    draft["revealEndsAt"] = json!(now + SB_REVEAL_MS);
}

/// reveal を終えて次のラウンドへ進む（draft を破壊的に更新）。
fn advance(draft: &mut Value, now: i64) {
    let next = draft["round"].as_i64().unwrap_or(0) + 1;
    draft["revealEndsAt"] = Value::Null;
    if next >= SB_TOTAL_ROUNDS {
        draft["round"] = json!(next);
        draft["phase"] = json!("finished");
        return;
    }
    draft["round"] = json!(next);
    draft["phase"] = json!("counting");
    draft["roundStartedAt"] = json!(now);
    draft["roundEndsAt"] = json!(now + sb_target_for_round(next) + SB_OVERRUN_MS);
}

/// 全員（脱落を除く）が止めたら即締切する。
fn close_if_all_stopped(draft: &mut Value, now: i64) {
    if draft["phase"].as_str() != Some("counting") {
        return;
    }
    let active = active_seats(draft);
    if active.is_empty() {
        return;
    }
    let stops = stops_of(draft);
    if active
        .iter()
        .all(|s| stops.iter().any(|x| x["seat"].as_i64() == Some(*s)))
    {
        close_round(draft, now);
    }
}

impl OnlineGame for StopBattle {
    fn id(&self) -> &'static str {
        "stopbattle"
    }
    fn title(&self) -> &'static str {
        "ストップウォッチ対戦"
    }
    fn min_players(&self) -> usize {
        2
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
        _rng: Rng,
    ) -> Result<Value, String> {
        if players.len() < 2 || players.len() > 8 {
            return Err("ストップウォッチ対戦は2〜8人で遊ぶゲームです".to_string());
        }
        let mut sorted: Vec<SeatInfo> = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut scores = Map::new();
        for p in &sorted {
            scores.insert(p.seat.to_string(), json!(0));
        }
        let now = now_ms();
        Ok(json!({
            "players": sorted.iter().map(|p| json!({ "seat": p.seat, "name": p.name })).collect::<Vec<_>>(),
            "leftSeats": Vec::<i64>::new(),
            "round": 0,
            "phase": "counting",
            "roundStartedAt": now,
            "roundEndsAt": now + sb_target_for_round(0) + SB_OVERRUN_MS,
            "revealEndsAt": Value::Null,
            "stops": Vec::<Value>::new(),
            "scores": Value::Object(scores),
            "history": Vec::<Value>::new(),
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if !action.is_object() || action["type"].as_str() != Some("stop") {
            return Err("不明なアクションです".to_string());
        }
        if !player_of(state, seat) {
            return Err("プレイヤーが存在しません".to_string());
        }
        if state["phase"].as_str() == Some("finished") {
            return Err("ゲームは終了しています".to_string());
        }
        if state["phase"].as_str() != Some("counting") {
            return Err("今は止められません".to_string());
        }
        if left_seats(state).contains(&seat) {
            return Err("退出したプレイヤーは参加できません".to_string());
        }
        let started = state["roundStartedAt"].as_i64();
        if started.is_none() {
            return Err("ラウンドが始まっていません".to_string());
        }
        if stops_of(state)
            .iter()
            .any(|s| s["seat"].as_i64() == Some(seat))
        {
            return Err("すでに止めています".to_string());
        }
        let now = now_ms();
        if let Some(ends) = state["roundEndsAt"].as_i64() {
            if now > ends {
                return Err("制限時間を過ぎています".to_string());
            }
        }
        let mut draft = state.clone();
        let mut stops = stops_of(&draft);
        stops.push(json!({ "seat": seat, "elapsedMs": (now - started.unwrap()).max(0) }));
        draft["stops"] = Value::Array(stops);
        close_if_all_stopped(&mut draft, now);
        Ok(draft)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        if !player_of(state, seat) {
            return Value::Null;
        }
        let finished = state["phase"].as_str() == Some("finished");
        let revealing = state["phase"].as_str() == Some("reveal") || finished;
        let history = state["history"].as_array().cloned().unwrap_or_default();
        let last_history = history.last().cloned().unwrap_or(Value::Null);
        let round = state["round"].as_i64().unwrap_or(0);
        let reveal_round_index = if finished { SB_TOTAL_ROUNDS - 1 } else { round };
        let reveal_for_current = revealing
            && !last_history.is_null()
            && last_history["roundIndex"].as_i64() == Some(reveal_round_index);
        let stops = stops_of(state);
        let left = left_seats(state);

        let mut players_view: Vec<Value> = Vec::new();
        for p in state["players"].as_array().cloned().unwrap_or_default() {
            let s = p["seat"].as_i64().unwrap_or(0);
            let stopped = stops.iter().any(|x| x["seat"].as_i64() == Some(s))
                || if revealing && !last_history.is_null() {
                    last_history["results"]
                        .as_array()
                        .map(|rs| {
                            rs.iter()
                                .any(|r| r["seat"].as_i64() == Some(s) && !r["elapsedMs"].is_null())
                        })
                        .unwrap_or(false)
                } else {
                    false
                };
            let mut entry = Map::new();
            entry.insert("seat".into(), json!(s));
            entry.insert("name".into(), p["name"].clone());
            entry.insert("score".into(), json!(score_of(state, s)));
            entry.insert("left".into(), json!(left.contains(&s)));
            entry.insert("stopped".into(), json!(stopped));
            if reveal_for_current {
                if let Some(r) = last_history["results"]
                    .as_array()
                    .and_then(|rs| rs.iter().find(|r| r["seat"].as_i64() == Some(s)).cloned())
                {
                    entry.insert("elapsedMs".into(), r["elapsedMs"].clone());
                    entry.insert("errorMs".into(), r["errorMs"].clone());
                    entry.insert("gained".into(), r["gained"].clone());
                    entry.insert("winner".into(), r["winner"].clone());
                }
            }
            players_view.push(Value::Object(entry));
        }

        let my_stop = stops
            .iter()
            .find(|s| s["seat"].as_i64() == Some(seat))
            .cloned();
        let mut your_elapsed: Value = my_stop
            .as_ref()
            .map(|s| s["elapsedMs"].clone())
            .unwrap_or(Value::Null);
        if your_elapsed.is_null() && reveal_for_current {
            if let Some(r) = last_history["results"].as_array().and_then(|rs| {
                rs.iter()
                    .find(|r| r["seat"].as_i64() == Some(seat))
                    .cloned()
            }) {
                your_elapsed = r["elapsedMs"].clone();
            }
        }
        let my_stopped = players_view
            .iter()
            .find(|p| p["seat"].as_i64() == Some(seat))
            .map(|p| p["stopped"].as_bool().unwrap_or(false))
            .unwrap_or(false);

        let standings = if finished {
            let mut sorted = player_seats(state);
            sorted.sort_by_key(|a| std::cmp::Reverse(score_of(state, *a)));
            let list: Vec<Value> = sorted
                .iter()
                .map(|&s| {
                    let rank = 1 + sorted
                        .iter()
                        .filter(|&&o| score_of(state, o) > score_of(state, s))
                        .count() as i64;
                    json!({ "seat": s, "score": score_of(state, s), "rank": rank })
                })
                .collect();
            Value::Array(list)
        } else {
            Value::Null
        };

        let shown_round = round.min(SB_TOTAL_ROUNDS - 1);
        json!({
            "phase": state["phase"],
            "round": shown_round,
            "totalRounds": SB_TOTAL_ROUNDS,
            "targetMs": sb_target_for_round(shown_round),
            "roundEndsAt": state["roundEndsAt"],
            "revealEndsAt": state["revealEndsAt"],
            "you": {
                "seat": seat,
                "stopped": my_stopped,
                "yourElapsedMs": your_elapsed,
                "left": left.contains(&seat),
            },
            "players": players_view,
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "stop" {
            return None;
        }
        Some(json!({ "type": "stop" }))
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
        let stops: Vec<Value> = stops_of(&draft)
            .into_iter()
            .filter(|s| s["seat"].as_i64() != Some(seat))
            .collect();
        draft["stops"] = Value::Array(stops);
        if active_seats(&draft).is_empty() {
            draft["phase"] = json!("finished");
            draft["roundStartedAt"] = Value::Null;
            draft["roundEndsAt"] = Value::Null;
            draft["revealEndsAt"] = Value::Null;
            return Some(Ok(draft));
        }
        close_if_all_stopped(&mut draft, now_ms());
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        if state["phase"].as_str() == Some("counting") {
            if let Some(ends) = state["roundEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    close_round(&mut draft, now);
                    return Some(draft);
                }
            }
        }
        if state["phase"].as_str() == Some("reveal") {
            if let Some(ends) = state["revealEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    advance(&mut draft, now);
                    return Some(draft);
                }
            }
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
                name: format!("P{}", i),
            })
            .collect()
    }

    fn zero_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    #[test]
    fn score_for_error_matches_original() {
        assert_eq!(sb_score_for_error(0), 100);
        assert_eq!(sb_score_for_error(250), 98);
        assert_eq!(sb_score_for_error(99999), 10);
        assert_eq!(sb_score_for_error(-5), 10);
        assert_eq!(sb_target_for_round(0), 7000);
        assert_eq!(sb_target_for_round(99), 11500);
    }

    #[test]
    fn initial_state_and_view_hide_others() {
        let mut rng = zero_rng();
        let state = STOPBATTLE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("counting"));
        assert_eq!(state["round"], json!(0));
        let view = STOPBATTLE.view_for(&state, 0);
        assert_eq!(view["targetMs"], json!(7000));
        assert_eq!(view["totalRounds"], json!(5));
        assert_eq!(view["you"]["stopped"], json!(false));
        // counting 中は他人の記録キーは付かない。
        assert!(view["players"][0].get("elapsedMs").is_none());
        assert_eq!(view["standings"], Value::Null);
    }

    #[test]
    fn stop_by_all_closes_round_and_scores_best() {
        let mut rng = zero_rng();
        let mut state = STOPBATTLE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        // 開始時刻を過去にずらして経過を再現する（seat0 が目標に近い）。
        let started = state["roundStartedAt"].as_i64().unwrap();
        state["roundStartedAt"] = json!(started - 6900);
        let s1 = STOPBATTLE
            .apply_action(&state, 0, &json!({"type": "stop"}), &mut rng)
            .unwrap();
        assert_eq!(s1["phase"], json!("counting"));
        let s2 = STOPBATTLE
            .apply_action(&s1, 1, &json!({"type": "stop"}), &mut rng)
            .unwrap();
        assert_eq!(s2["phase"], json!("reveal"));
        assert_eq!(s2["history"].as_array().unwrap().len(), 1);
        assert!((99..=100).contains(&score_of(&s2, 0)));
        assert_eq!(score_of(&s2, 1), 0);
        let view = STOPBATTLE.view_for(&s2, 1);
        assert_eq!(view["players"][0]["winner"], json!(true));
    }

    #[test]
    fn errors_and_tick_progression() {
        let mut rng = zero_rng();
        assert_eq!(
            STOPBATTLE
                .create_state(&players(9), &Value::Null, &mut rng)
                .unwrap_err(),
            "ストップウォッチ対戦は2〜8人で遊ぶゲームです"
        );
        let state = STOPBATTLE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(
            STOPBATTLE
                .apply_action(&state, 0, &json!({"type": "nope"}), &mut rng)
                .unwrap_err(),
            "不明なアクションです"
        );
        assert_eq!(
            STOPBATTLE
                .apply_action(&state, 9, &json!({"type": "stop"}), &mut rng)
                .unwrap_err(),
            "プレイヤーが存在しません"
        );
        // 締切を過ぎたら tick で reveal へ。
        let ends = state["roundEndsAt"].as_i64().unwrap();
        assert!(STOPBATTLE.tick(&state, ends - 1).is_none());
        let revealed = STOPBATTLE.tick(&state, ends).unwrap();
        assert_eq!(revealed["phase"], json!("reveal"));
        // reveal 終了で次のラウンドへ。
        let rends = revealed["revealEndsAt"].as_i64().unwrap();
        let next = STOPBATTLE.tick(&revealed, rends).unwrap();
        assert_eq!(next["phase"], json!("counting"));
        assert_eq!(next["round"], json!(1));
        // 二重ストップのエラー。
        let s1 = STOPBATTLE
            .apply_action(&next, 0, &json!({"type": "stop"}), &mut rng)
            .unwrap();
        assert_eq!(
            STOPBATTLE
                .apply_action(&s1, 0, &json!({"type": "stop"}), &mut rng)
                .unwrap_err(),
            "すでに止めています"
        );
        assert_eq!(
            STOPBATTLE.parse_action(&json!({"type": "stop"})),
            Some(json!({"type": "stop"}))
        );
        assert_eq!(STOPBATTLE.parse_action(&json!({"type": "x"})), None);
    }
}
