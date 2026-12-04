//! 計算レース（オンライン対戦）のルールモジュール。
//!
//! 原本: deshihito/BOT web/lib/online/games/calcrace.ts
//! 流れ: question（20秒）→ reveal（3.5秒・開示）→ 次の問題。全10問。
//! 間違えた人はその問題だけ3秒ロックされる。得点は各問題で「最初に
//! 正解した1人」だけが得る: 得点 = 100 + 残り秒数（切り捨て）× 5。
//! 提出した値は viewFor では一切公開しない。
//! 状態: { players, leftSeats, questions, index, phase, questionEndsAt,
//!         revealEndsAt, answers, solvedSeats, winnerSeat, pendingGain,
//!         lockedUntil, scores, history }

use serde_json::{json, Map, Value};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{OnlineGame, Rng, SeatInfo};

pub struct CalcRace;
pub static CALCRACE: CalcRace = CalcRace;

pub const CR_TOTAL_QUESTIONS: i64 = 10;
pub const CR_TIME_LIMIT_MS: i64 = 20000;
pub const CR_REVEAL_MS: i64 = 3500;
pub const CR_BASE_SCORE: i64 = 100;
pub const CR_SPEED_BONUS_PER_SEC: i64 = 5;
pub const CR_LOCK_MS: i64 = 3000;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 最初の正解者の得点。残り時間（ms）から秒を切り捨ててボーナスを加える。
pub fn cr_score_for(remaining_ms: i64) -> i64 {
    let sec = (remaining_ms / 1000).max(0);
    CR_BASE_SCORE + sec * CR_SPEED_BONUS_PER_SEC
}

fn ri(rng: Rng, min: i64, max: i64) -> i64 {
    min + (rng() * (max - min + 1) as f64).floor() as i64
}

/// 10問を生成する。答えは常に 0 以上の整数。
pub fn build_cr_questions(rng: Rng) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for i in 0..CR_TOTAL_QUESTIONS {
        let q = if i <= 1 {
            let a = ri(rng, 12, 99);
            let b = ri(rng, 12, 99);
            json!({ "text": format!("{} + {}", a, b), "answer": a + b })
        } else if i == 2 {
            let a = ri(rng, 41, 99);
            let b = ri(rng, 11, a - 1);
            json!({ "text": format!("{} − {}", a, b), "answer": a - b })
        } else if i == 3 {
            let a = ri(rng, 3, 9);
            let b = ri(rng, 12, 29);
            json!({ "text": format!("{} × {}", a, b), "answer": a * b })
        } else if i == 4 {
            let a = ri(rng, 11, 49);
            let b = ri(rng, 11, 49);
            let c = ri(rng, 11, 49);
            json!({ "text": format!("{} + {} + {}", a, b, c), "answer": a + b + c })
        } else if i == 5 {
            let a = ri(rng, 120, 499);
            let b = ri(rng, 31, 119);
            json!({ "text": format!("{} − {}", a, b), "answer": a - b })
        } else if i == 6 {
            let b = ri(rng, 3, 12);
            let q = ri(rng, 3, 12);
            json!({ "text": format!("{} ÷ {}", b * q, b), "answer": q })
        } else if i == 7 {
            let a = ri(rng, 12, 19);
            let b = ri(rng, 3, 9);
            json!({ "text": format!("{} × {}", a, b), "answer": a * b })
        } else if i == 8 {
            let a = ri(rng, 21, 79);
            let b = ri(rng, 21, 79);
            let c = ri(rng, 11, (69).min(a + b - 1));
            json!({ "text": format!("{} + {} − {}", a, b, c), "answer": a + b - c })
        } else {
            let a = ri(rng, 6, 29);
            let b = ri(rng, 3, 9);
            let c = ri(rng, 4, 39);
            json!({ "text": format!("{} + {} × {}", a, b, c), "answer": a + b * c })
        };
        out.push(q);
    }
    out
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

fn solved_seats(state: &Value) -> Vec<i64> {
    state["solvedSeats"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
        .unwrap_or_default()
}

/// 現在の問題を締め切り、履歴に記録して reveal へ移す（draft を破壊的に更新）。
fn close_question(draft: &mut Value, now: i64) {
    let index = draft["index"].as_i64().unwrap_or(0);
    let q = draft["questions"][index as usize].clone();
    if q.is_null() {
        return;
    }
    let winner = draft["winnerSeat"].as_i64();
    let pending = draft["pendingGain"].as_i64().unwrap_or(0);
    let solved = solved_seats(draft);
    let results: Vec<Value> = player_seats(draft)
        .iter()
        .map(|&s| {
            let win = winner == Some(s);
            json!({
                "seat": s,
                "solved": solved.contains(&s),
                "gained": if win { pending } else { 0 },
                "winner": win,
            })
        })
        .collect();
    let mut history = draft["history"].as_array().cloned().unwrap_or_default();
    history.push(json!({
        "questionIndex": index,
        "correctAnswer": q["answer"],
        "winnerSeat": draft["winnerSeat"],
        "results": results,
    }));
    draft["history"] = Value::Array(history);
    draft["answers"] = json!(Vec::<Value>::new());
    draft["solvedSeats"] = json!(Vec::<i64>::new());
    draft["winnerSeat"] = Value::Null;
    draft["pendingGain"] = json!(0);
    draft["lockedUntil"] = json!({});
    draft["phase"] = json!("reveal");
    draft["questionEndsAt"] = Value::Null;
    draft["revealEndsAt"] = json!(now + CR_REVEAL_MS);
}

/// reveal を終えて次の問題へ進む（draft を破壊的に更新）。
fn advance(draft: &mut Value, now: i64) {
    let next = draft["index"].as_i64().unwrap_or(0) + 1;
    let total = draft["questions"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
    draft["revealEndsAt"] = Value::Null;
    if next >= total {
        draft["index"] = json!(next);
        draft["phase"] = json!("finished");
        return;
    }
    draft["index"] = json!(next);
    draft["phase"] = json!("question");
    draft["questionEndsAt"] = json!(now + CR_TIME_LIMIT_MS);
}

/// 全員（脱落を除く）が正解済みなら即締切する。
fn close_if_all_solved(draft: &mut Value, now: i64) {
    if draft["phase"].as_str() != Some("question") {
        return;
    }
    let active = active_seats(draft);
    if active.is_empty() {
        return;
    }
    let solved = solved_seats(draft);
    if active.iter().all(|s| solved.contains(s)) {
        close_question(draft, now);
    }
}

impl OnlineGame for CalcRace {
    fn id(&self) -> &'static str {
        "calcrace"
    }
    fn title(&self) -> &'static str {
        "計算レース"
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
        rng: Rng,
    ) -> Result<Value, String> {
        if players.len() < 2 || players.len() > 8 {
            return Err("計算レースは2〜8人で遊ぶゲームです".to_string());
        }
        let mut sorted: Vec<SeatInfo> = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut scores = Map::new();
        for p in &sorted {
            scores.insert(p.seat.to_string(), json!(0));
        }
        Ok(json!({
            "players": sorted.iter().map(|p| json!({ "seat": p.seat, "name": p.name })).collect::<Vec<_>>(),
            "leftSeats": Vec::<i64>::new(),
            "questions": build_cr_questions(rng),
            "index": 0,
            "phase": "question",
            "questionEndsAt": now_ms() + CR_TIME_LIMIT_MS,
            "revealEndsAt": Value::Null,
            "answers": Vec::<Value>::new(),
            "solvedSeats": Vec::<i64>::new(),
            "winnerSeat": Value::Null,
            "pendingGain": 0,
            "lockedUntil": {},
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
        if !action.is_object() || action["type"].as_str() != Some("answer") {
            return Err("不明なアクションです".to_string());
        }
        if !player_of(state, seat) {
            return Err("プレイヤーが存在しません".to_string());
        }
        if state["phase"].as_str() == Some("finished") {
            return Err("ゲームは終了しています".to_string());
        }
        if state["phase"].as_str() != Some("question") {
            return Err("今は回答できません".to_string());
        }
        if left_seats(state).contains(&seat) {
            return Err("退出したプレイヤーは回答できません".to_string());
        }
        let value = action["value"].as_i64();
        if value.is_none() || value.unwrap().abs() > 999999 {
            return Err("回答が不正です".to_string());
        }
        let value = value.unwrap();
        let index = state["index"].as_i64().unwrap_or(0);
        let q = state["questions"][index as usize].clone();
        if q.is_null() {
            return Err("問題が存在しません".to_string());
        }
        if solved_seats(state).contains(&seat) {
            return Err("この問題はすでに正解しています".to_string());
        }
        let now = now_ms();
        if let Some(ends) = state["questionEndsAt"].as_i64() {
            if now > ends {
                return Err("制限時間を過ぎています".to_string());
            }
        }
        let locked = state["lockedUntil"][seat.to_string()].as_i64().unwrap_or(0);
        if now < locked {
            let sec = ((locked - now) as f64 / 1000.0).ceil() as i64;
            return Err(format!(
                "不正解のロック中です。あと約{}秒待ってください",
                sec
            ));
        }

        let mut draft = state.clone();
        let correct = value == q["answer"].as_i64().unwrap_or(0);
        let mut answers = draft["answers"].as_array().cloned().unwrap_or_default();
        answers.push(json!({ "seat": seat, "value": value, "atMs": now, "correct": correct }));
        draft["answers"] = Value::Array(answers);
        if correct {
            let mut solved = solved_seats(&draft);
            solved.push(seat);
            draft["solvedSeats"] = json!(solved);
            if let Some(obj) = draft["lockedUntil"].as_object_mut() {
                obj.remove(&seat.to_string());
            }
            if draft["winnerSeat"].is_null() {
                let ends = draft["questionEndsAt"].as_i64().unwrap_or(now);
                let gained = cr_score_for(ends - now);
                draft["winnerSeat"] = json!(seat);
                draft["pendingGain"] = json!(gained);
                let mut scores = draft["scores"].as_object().cloned().unwrap_or_default();
                let cur = scores
                    .get(&seat.to_string())
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                scores.insert(seat.to_string(), json!(cur + gained));
                draft["scores"] = Value::Object(scores);
            }
            close_if_all_solved(&mut draft, now);
        } else {
            let mut locked_map = draft["lockedUntil"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            locked_map.insert(seat.to_string(), json!(now + CR_LOCK_MS));
            draft["lockedUntil"] = Value::Object(locked_map);
        }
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
        let total = state["questions"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
        let index = state["index"].as_i64().unwrap_or(0);
        let reveal_for_current = revealing
            && !last_history.is_null()
            && last_history["questionIndex"].as_i64()
                == Some(if finished { total - 1 } else { index });
        let solved = solved_seats(state);
        let left = left_seats(state);

        let mut players_view: Vec<Value> = Vec::new();
        for p in state["players"].as_array().cloned().unwrap_or_default() {
            let s = p["seat"].as_i64().unwrap_or(0);
            let solved_flag = solved.contains(&s)
                || if revealing && !last_history.is_null() {
                    last_history["results"]
                        .as_array()
                        .map(|rs| {
                            rs.iter().any(|r| {
                                r["seat"].as_i64() == Some(s)
                                    && r["solved"].as_bool().unwrap_or(false)
                            })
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
            entry.insert("solved".into(), json!(solved_flag));
            if reveal_for_current {
                if let Some(r) = last_history["results"]
                    .as_array()
                    .and_then(|rs| rs.iter().find(|r| r["seat"].as_i64() == Some(s)).cloned())
                {
                    entry.insert("gained".into(), r["gained"].clone());
                    entry.insert("winner".into(), r["winner"].clone());
                }
            }
            players_view.push(Value::Object(entry));
        }

        let q = state["questions"][index as usize].clone();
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

        json!({
            "phase": state["phase"],
            "index": index.min(total - 1),
            "totalQuestions": total,
            "questionEndsAt": state["questionEndsAt"],
            "revealEndsAt": state["revealEndsAt"],
            "questionText": if !finished && !q.is_null() { q["text"].clone() } else { Value::Null },
            "correctAnswer": if reveal_for_current { last_history["correctAnswer"].clone() } else { Value::Null },
            "you": {
                "seat": seat,
                "solved": solved.contains(&seat),
                "lockedUntil": if state["phase"].as_str() == Some("question") {
                    state["lockedUntil"][seat.to_string()].clone()
                } else {
                    Value::Null
                },
                "left": left.contains(&seat),
            },
            "players": players_view,
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "answer" {
            return None;
        }
        let value = obj.get("value")?.as_i64()?;
        if value.abs() > 999999 {
            return None;
        }
        Some(json!({ "type": "answer", "value": value }))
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
        if active_seats(&draft).is_empty() {
            draft["phase"] = json!("finished");
            draft["questionEndsAt"] = Value::Null;
            draft["revealEndsAt"] = Value::Null;
            return Some(Ok(draft));
        }
        close_if_all_solved(&mut draft, now_ms());
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        if state["phase"].as_str() == Some("question") {
            if let Some(ends) = state["questionEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    close_question(&mut draft, now);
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
    fn questions_are_deterministic_with_zero_rng() {
        let mut rng = zero_rng();
        let qs = build_cr_questions(&mut rng);
        assert_eq!(qs.len(), 10);
        // rng=0 では最小値が選ばれる。
        assert_eq!(qs[0], json!({ "text": "12 + 12", "answer": 24 }));
        assert_eq!(qs[2], json!({ "text": "41 − 11", "answer": 30 }));
        assert_eq!(qs[6], json!({ "text": "9 ÷ 3", "answer": 3 }));
        assert_eq!(cr_score_for(20000), 200);
        assert_eq!(cr_score_for(0), 100);
    }

    #[test]
    fn correct_answer_scores_first_solver_only() {
        let mut rng = zero_rng();
        let state = CALCRACE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["questions"][0]["answer"], json!(24));
        let s1 = CALCRACE
            .apply_action(&state, 0, &json!({"type": "answer", "value": 24}), &mut rng)
            .unwrap();
        assert!(score_of(&s1, 0) >= 100);
        assert_eq!(s1["winnerSeat"], json!(0));
        // 2人目が正解しても得点は入らず、全員正解で締切になる。
        let s2 = CALCRACE
            .apply_action(&s1, 1, &json!({"type": "answer", "value": 24}), &mut rng)
            .unwrap();
        assert_eq!(score_of(&s2, 1), 0);
        assert_eq!(s2["phase"], json!("reveal"));
        assert_eq!(s2["history"][0]["correctAnswer"], json!(24));
        let view = CALCRACE.view_for(&s2, 1);
        assert_eq!(view["correctAnswer"], json!(24));
        assert_eq!(view["players"][1]["winner"], json!(false));
    }

    #[test]
    fn wrong_answer_locks_and_errors_match() {
        let mut rng = zero_rng();
        assert_eq!(
            CALCRACE
                .create_state(&players(1), &Value::Null, &mut rng)
                .unwrap_err(),
            "計算レースは2〜8人で遊ぶゲームです"
        );
        let state = CALCRACE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let s1 = CALCRACE
            .apply_action(
                &state,
                0,
                &json!({"type": "answer", "value": 999}),
                &mut rng,
            )
            .unwrap();
        assert!(!s1["lockedUntil"]["0"].is_null());
        let err = CALCRACE
            .apply_action(&s1, 0, &json!({"type": "answer", "value": 24}), &mut rng)
            .unwrap_err();
        assert!(err.starts_with("不正解のロック中です。あと約"), "{}", err);
        assert_eq!(
            CALCRACE
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "answer", "value": 1000000}),
                    &mut rng
                )
                .unwrap_err(),
            "回答が不正です"
        );
        assert_eq!(
            CALCRACE.parse_action(&json!({"type": "answer", "value": 5})),
            Some(json!({"type": "answer", "value": 5}))
        );
        assert_eq!(
            CALCRACE.parse_action(&json!({"type": "answer", "value": 1000000})),
            None
        );
    }

    #[test]
    fn tick_finishes_after_last_reveal() {
        let mut rng = zero_rng();
        let mut state = CALCRACE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        // 全10問を tick だけで進める（無回答のまま締切→reveal→次問）。
        for _ in 0..10 {
            let ends = state["questionEndsAt"].as_i64().unwrap();
            state = CALCRACE.tick(&state, ends).unwrap();
            assert_eq!(state["phase"], json!("reveal"));
            let rends = state["revealEndsAt"].as_i64().unwrap();
            state = CALCRACE.tick(&state, rends).unwrap();
        }
        assert_eq!(state["phase"], json!("finished"));
        assert!(CALCRACE.is_finished(&state));
        let view = CALCRACE.view_for(&state, 0);
        assert!(view["standings"].is_array());
    }
}
