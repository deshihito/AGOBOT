//! 数字カウントダウン（オンライン対戦）のルールモジュール。
//! playing（60秒・全員提出か時間切れで締切）→ reveal（6秒・開示）→ 次のラウンド。全5ラウンド。
//! 各ラウンド、目標数字（101〜999）と使える数字6つが全員共通で配られる。
//! 式は「部品列」で提出する: 元の数字は各1回まで、中間結果も各1回までしか使えない。
//! 中間結果は正の整数のみ（割り算は割り切れる場合だけ）。
//! 採点: 目標に最も近い提出者が得点（同距離は先着のみ）。完全一致は20点、それ以外は10点。
//! 他人の式は締切まで view で秘匿する（提出済みかどうかだけ公開）。
//!
//! 原本: deshihito/BOT web/lib/online/games/countdown.ts
//! 状態: { players, leftSeats, round, totalRounds, phase, roundEndsAt,
//!         revealEndsAt, setups, submissions, submitSeq, scores, history }

use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Countdown;
pub static COUNTDOWN: Countdown = Countdown;

pub const CD_TOTAL_ROUNDS: i64 = 5;
pub const CD_TIME_LIMIT_MS: i64 = 60000;
pub const CD_REVEAL_MS: i64 = 6000;
pub const CD_NUMBERS_PER_ROUND: usize = 6;
pub const CD_POINTS_CLOSEST: i64 = 10;
pub const CD_POINTS_EXACT: i64 = 20;
/// 中間結果の上限（桁あふれ防止）。
pub const CD_MAX_VALUE: i64 = 1000000;

const CD_LARGE_POOL: [i64; 4] = [25, 50, 75, 100];
const CD_OPS: [&str; 4] = ["+", "-", "*", "/"];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn player_exists(state: &Value, seat: i64) -> bool {
    state["players"]
        .as_array()
        .map(|ps| ps.iter().any(|p| p["seat"].as_i64() == Some(seat)))
        .unwrap_or(false)
}

fn left_seats(state: &Value) -> Vec<i64> {
    state["leftSeats"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default()
}

fn active_seats(state: &Value) -> Vec<i64> {
    let left = left_seats(state);
    state["players"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .filter_map(|p| p["seat"].as_i64())
                .filter(|s| !left.contains(s))
                .collect()
        })
        .unwrap_or_default()
}

fn score_of(state: &Value, seat: i64) -> i64 {
    state["scores"]
        .get(seat.to_string())
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
}

// ---------------------------------------------------------------- expression evaluation

fn resolve_ref(
    reff: &Value,
    numbers: &[i64],
    step_values: &[i64],
    used_nums: &mut HashSet<i64>,
    used_steps: &mut HashSet<i64>,
    current_step: i64,
) -> Result<i64, String> {
    let index = reff["index"].as_i64();
    if reff["kind"].as_str() == Some("num") {
        let Some(index) = index.filter(|i| *i >= 0 && (*i as usize) < numbers.len()) else {
            return Err("数字の指定が不正です".to_string());
        };
        if used_nums.contains(&index) {
            return Err("同じ数字は1回までしか使えません".to_string());
        }
        used_nums.insert(index);
        return Ok(numbers[index as usize]);
    }
    let Some(index) = index.filter(|i| *i >= 0 && *i < current_step) else {
        return Err("計算結果の指定が不正です".to_string());
    };
    if used_steps.contains(&index) {
        return Err("同じ計算結果は1回までしか使えません".to_string());
    }
    used_steps.insert(index);
    Ok(step_values[index as usize])
}

/// 式（部品列）を評価する。戻り値は (最終値, 中間結果列)。
fn evaluate_countdown(
    numbers: &[i64],
    steps: &Value,
    pick: Option<i64>,
) -> Result<(i64, Vec<i64>), String> {
    let Some(steps_arr) = steps.as_array() else {
        return Err("計算の手順が多すぎます".to_string());
    };
    if steps_arr.len() > CD_NUMBERS_PER_ROUND - 1 {
        return Err("計算の手順が多すぎます".to_string());
    }
    if steps_arr.is_empty() {
        let Some(pick) = pick.filter(|p| *p >= 0 && (*p as usize) < numbers.len()) else {
            return Err("答えにする数字を選んでください".to_string());
        };
        return Ok((numbers[pick as usize], Vec::new()));
    }
    let mut used_nums: HashSet<i64> = HashSet::new();
    let mut used_steps: HashSet<i64> = HashSet::new();
    let mut step_values: Vec<i64> = Vec::new();
    for (i, step) in steps_arr.iter().enumerate() {
        let ra = resolve_ref(
            &step["a"],
            numbers,
            &step_values,
            &mut used_nums,
            &mut used_steps,
            i as i64,
        )?;
        let rb = resolve_ref(
            &step["b"],
            numbers,
            &step_values,
            &mut used_nums,
            &mut used_steps,
            i as i64,
        )?;
        let value: i64 = match step["op"].as_str() {
            Some("+") => ra + rb,
            Some("-") => {
                let v = ra - rb;
                if v <= 0 {
                    return Err("引き算の結果は正の数でなければなりません".to_string());
                }
                v
            }
            Some("*") => ra * rb,
            Some("/") => {
                if rb == 0 || ra % rb != 0 {
                    return Err("割り算は割り切れる場合だけ使えます".to_string());
                }
                ra / rb
            }
            _ => return Err("演算子が不正です".to_string()),
        };
        if value <= 0 || value > CD_MAX_VALUE {
            return Err("計算結果が大きすぎます".to_string());
        }
        step_values.push(value);
    }
    Ok((*step_values.last().unwrap(), step_values))
}

// ---------------------------------------------------------------- round flow

fn generate_setups(rng: Rng) -> Vec<Value> {
    let mut setups = Vec::new();
    for _round in 0..CD_TOTAL_ROUNDS {
        let large_count = 1 + (rng() * 2.0).floor() as i64;
        let mut pool: Vec<i64> = CD_LARGE_POOL.to_vec();
        let mut numbers: Vec<i64> = Vec::new();
        for _ in 0..large_count {
            let at = (rng() * pool.len() as f64).floor() as usize;
            numbers.push(pool.remove(at));
        }
        while numbers.len() < CD_NUMBERS_PER_ROUND {
            numbers.push(1 + (rng() * 10.0).floor() as i64);
        }
        let mut i = numbers.len();
        while i > 1 {
            i -= 1;
            let j = (rng() * (i + 1) as f64).floor() as usize;
            numbers.swap(i, j);
        }
        let target = 101 + (rng() * 899.0).floor() as i64;
        setups.push(json!({ "target": target, "numbers": numbers }));
    }
    setups
}

/// 現在のラウンドを締め切り、採点して reveal へ移す。
fn close_round(draft: &mut Value, now: i64) {
    let round = draft["round"].as_i64().unwrap_or(0);
    let setup = draft["setups"]
        .get(round as usize)
        .cloned()
        .unwrap_or(Value::Null);
    let target = setup["target"].as_i64().unwrap_or(0);
    let setup_numbers = setup["numbers"].clone();
    let active = active_seats(draft);
    let submissions: Vec<Value> = draft["submissions"].as_array().cloned().unwrap_or_default();
    let mut candidates: Vec<Value> = submissions
        .iter()
        .filter(|s| active.contains(&s["seat"].as_i64().unwrap_or(-1)))
        .cloned()
        .collect();
    candidates.sort_by(|a, b| {
        let da = (a["value"].as_i64().unwrap_or(0) - target).abs();
        let db = (b["value"].as_i64().unwrap_or(0) - target).abs();
        da.cmp(&db).then(
            a["seq"]
                .as_i64()
                .unwrap_or(0)
                .cmp(&b["seq"].as_i64().unwrap_or(0)),
        )
    });
    let winner = candidates.first().cloned();
    let winner_points = match &winner {
        Some(w) => {
            if (w["value"].as_i64().unwrap_or(0) - target).abs() == 0 {
                CD_POINTS_EXACT
            } else {
                CD_POINTS_CLOSEST
            }
        }
        None => 0,
    };
    if let Some(w) = &winner {
        let seat = w["seat"].as_i64().unwrap_or(0);
        let cur = score_of(draft, seat);
        draft["scores"][seat.to_string()] = json!(cur + winner_points);
    }
    let winner_seat: Option<i64> = winner.as_ref().and_then(|w| w["seat"].as_i64());
    let players: Vec<Value> = draft["players"].as_array().cloned().unwrap_or_default();
    let entries: Vec<Value> = players
        .iter()
        .map(|p| {
            let pseat = p["seat"].as_i64().unwrap_or(0);
            let sub = submissions.iter().find(|s| s["seat"].as_i64() == Some(pseat));
            let valid = sub.is_some() && active.contains(&pseat);
            json!({
                "seat": pseat,
                "value": if valid { sub.unwrap()["value"].clone() } else { Value::Null },
                "distance": if valid { json!((sub.unwrap()["value"].as_i64().unwrap_or(0) - target).abs()) } else { Value::Null },
                "points": if winner_seat == Some(pseat) { winner_points } else { 0 },
                "steps": if valid { sub.unwrap()["steps"].clone() } else { Value::Null },
                "pick": if valid { sub.unwrap()["pick"].clone() } else { Value::Null },
            })
        })
        .collect();
    draft["history"].as_array_mut().unwrap().push(json!({
        "round": round,
        "target": target,
        "numbers": setup_numbers,
        "winnerSeat": winner_seat,
        "entries": entries,
    }));
    draft["submissions"] = json!([]);
    draft["phase"] = json!("reveal");
    draft["roundEndsAt"] = Value::Null;
    draft["revealEndsAt"] = json!(now + CD_REVEAL_MS);
}

/// reveal を終えて次のラウンドへ進む。
fn advance(draft: &mut Value, now: i64) {
    let next = draft["round"].as_i64().unwrap_or(0) + 1;
    let total = draft["totalRounds"].as_i64().unwrap_or(CD_TOTAL_ROUNDS);
    draft["revealEndsAt"] = Value::Null;
    if next >= total {
        draft["round"] = json!(next);
        draft["phase"] = json!("finished");
        return;
    }
    draft["round"] = json!(next);
    draft["phase"] = json!("playing");
    draft["roundEndsAt"] = json!(now + CD_TIME_LIMIT_MS);
}

/// 全員（脱落を除く）が提出済みなら即締切する。
fn close_if_all_submitted(draft: &mut Value, now: i64) {
    if draft["phase"].as_str() != Some("playing") {
        return;
    }
    let active = active_seats(draft);
    if active.is_empty() {
        return;
    }
    let submitted: Vec<i64> = draft["submissions"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v["seat"].as_i64()).collect())
        .unwrap_or_default();
    if active.iter().all(|s| submitted.contains(s)) {
        close_round(draft, now);
    }
}

impl OnlineGame for Countdown {
    fn id(&self) -> &'static str {
        "countdown"
    }
    fn title(&self) -> &'static str {
        "数字カウントダウン"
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
            return Err("数字カウントダウンは2〜6人で遊ぶゲームです".to_string());
        }
        let mut sorted: Vec<SeatInfo> = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut scores = Map::new();
        for p in &sorted {
            scores.insert(p.seat.to_string(), json!(0));
        }
        Ok(json!({
            "players": serde_json::to_value(&sorted).unwrap(),
            "leftSeats": [],
            "round": 0,
            "totalRounds": CD_TOTAL_ROUNDS,
            "phase": "playing",
            "roundEndsAt": now_ms() + CD_TIME_LIMIT_MS,
            "revealEndsAt": null,
            "setups": generate_setups(rng),
            "submissions": [],
            "submitSeq": 0,
            "scores": scores,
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
        if !action.is_object() || action["type"].as_str() != Some("submit") {
            return Err("不明なアクションです".to_string());
        }
        if !player_exists(state, seat) {
            return Err("プレイヤーが存在しません".to_string());
        }
        let phase = state["phase"].as_str().unwrap_or("");
        if phase == "finished" {
            return Err("ゲームは終了しています".to_string());
        }
        if phase != "playing" {
            return Err("今は提出できません".to_string());
        }
        if left_seats(state).contains(&seat) {
            return Err("退出したプレイヤーは提出できません".to_string());
        }
        let already = state["submissions"]
            .as_array()
            .map(|a| a.iter().any(|v| v["seat"].as_i64() == Some(seat)))
            .unwrap_or(false);
        if already {
            return Err("すでに提出しています".to_string());
        }
        let now = now_ms();
        if let Some(ends) = state["roundEndsAt"].as_i64() {
            if now > ends {
                return Err("制限時間を過ぎています".to_string());
            }
        }
        let round = state["round"].as_i64().unwrap_or(0);
        let numbers: Vec<i64> = state["setups"]
            .get(round as usize)
            .and_then(|s| s["numbers"].as_array())
            .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();
        let steps = action.get("steps").cloned().unwrap_or(Value::Null);
        let pick = action.get("pick").and_then(|v| v.as_i64());
        let (value, _step_values) = evaluate_countdown(&numbers, &steps, pick)?;
        let mut draft = state.clone();
        let seq = draft["submitSeq"].as_i64().unwrap_or(0);
        draft["submitSeq"] = json!(seq + 1);
        draft["submissions"].as_array_mut().unwrap().push(json!({
            "seat": seat,
            "steps": steps,
            "pick": action.get("pick").cloned().unwrap_or(Value::Null),
            "value": value,
            "seq": seq,
        }));
        close_if_all_submitted(&mut draft, now);
        Ok(draft)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let phase = state["phase"].as_str().unwrap_or("");
        let finished = phase == "finished";
        let revealing = phase == "reveal" || finished;
        let total = state["totalRounds"].as_i64().unwrap_or(CD_TOTAL_ROUNDS);
        let round_index = state["round"].as_i64().unwrap_or(0).min(total - 1);
        let setup = state["setups"]
            .get(round_index as usize)
            .cloned()
            .unwrap_or(Value::Null);
        let history: Vec<Value> = state["history"].as_array().cloned().unwrap_or_default();
        let last_history = history.last().cloned();
        let reveal_for_current = revealing
            && last_history
                .as_ref()
                .map(|h| h["round"].as_i64() == Some(round_index))
                == Some(true);
        let left = left_seats(state);
        let submissions: Vec<Value> = state["submissions"].as_array().cloned().unwrap_or_default();

        let mut view_players: Vec<Value> = Vec::new();
        if let Some(players) = state["players"].as_array() {
            for p in players {
                let pseat = p["seat"].as_i64().unwrap_or(0);
                let submitted_now = submissions
                    .iter()
                    .any(|s| s["seat"].as_i64() == Some(pseat));
                let submitted_reveal = if reveal_for_current {
                    match &last_history {
                        Some(h) => h["entries"]
                            .as_array()
                            .map(|es| {
                                es.iter().any(|e| {
                                    e["seat"].as_i64() == Some(pseat) && !e["value"].is_null()
                                })
                            })
                            .unwrap_or(false),
                        None => false,
                    }
                } else {
                    false
                };
                let mut entry = json!({
                    "seat": pseat,
                    "name": p["name"],
                    "score": score_of(state, pseat),
                    "left": left.contains(&pseat),
                    "submitted": submitted_now || submitted_reveal,
                });
                if reveal_for_current {
                    if let Some(h) = &last_history {
                        if let Some(es) = h["entries"].as_array() {
                            if let Some(e) = es.iter().find(|e| e["seat"].as_i64() == Some(pseat)) {
                                entry["value"] = e["value"].clone();
                                entry["distance"] = e["distance"].clone();
                                entry["points"] = e["points"].clone();
                                entry["steps"] = e["steps"].clone();
                                entry["pick"] = e["pick"].clone();
                            }
                        }
                    }
                }
                view_players.push(entry);
            }
        }

        let my_sub = submissions
            .iter()
            .find(|s| s["seat"].as_i64() == Some(seat));
        let (your_steps, your_pick, your_value): (Value, Value, Value) = match my_sub {
            Some(s) => (s["steps"].clone(), s["pick"].clone(), s["value"].clone()),
            None => {
                if reveal_for_current {
                    if let Some(h) = &last_history {
                        if let Some(es) = h["entries"].as_array() {
                            if let Some(e) = es.iter().find(|e| e["seat"].as_i64() == Some(seat)) {
                                (e["steps"].clone(), e["pick"].clone(), e["value"].clone())
                            } else {
                                (Value::Null, Value::Null, Value::Null)
                            }
                        } else {
                            (Value::Null, Value::Null, Value::Null)
                        }
                    } else {
                        (Value::Null, Value::Null, Value::Null)
                    }
                } else {
                    (Value::Null, Value::Null, Value::Null)
                }
            }
        };
        let my_submitted = view_players
            .iter()
            .find(|p| p["seat"].as_i64() == Some(seat))
            .and_then(|p| p["submitted"].as_bool())
            .unwrap_or(false);

        let standings: Value = if finished {
            let mut sorted: Vec<Value> = state["players"].as_array().cloned().unwrap_or_default();
            sorted.sort_by(|a, b| {
                score_of(state, b["seat"].as_i64().unwrap_or(0))
                    .cmp(&score_of(state, a["seat"].as_i64().unwrap_or(0)))
            });
            let list: Vec<Value> = sorted
                .iter()
                .map(|p| {
                    let pseat = p["seat"].as_i64().unwrap_or(0);
                    let score = score_of(state, pseat);
                    let rank = 1 + sorted
                        .iter()
                        .filter(|o| score_of(state, o["seat"].as_i64().unwrap_or(0)) > score)
                        .count() as i64;
                    json!({ "seat": pseat, "score": score, "rank": rank })
                })
                .collect();
            json!(list)
        } else {
            Value::Null
        };

        json!({
            "phase": phase,
            "round": round_index,
            "totalRounds": total,
            "roundEndsAt": state["roundEndsAt"],
            "revealEndsAt": state["revealEndsAt"],
            "target": setup["target"],
            "numbers": setup["numbers"],
            "you": {
                "seat": seat,
                "left": left.contains(&seat),
                "submitted": my_submitted,
                "yourSteps": your_steps,
                "yourPick": your_pick,
                "yourValue": your_value,
            },
            "players": view_players,
            "history": state["history"],
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "submit" {
            return None;
        }
        let raw_steps = obj.get("steps")?.as_array()?;
        if raw_steps.len() > CD_NUMBERS_PER_ROUND - 1 {
            return None;
        }
        let mut steps: Vec<Value> = Vec::new();
        for raw_step in raw_steps {
            let s = raw_step.as_object()?;
            let a = s.get("a")?;
            let b = s.get("b")?;
            if !is_cd_ref(a) || !is_cd_ref(b) {
                return None;
            }
            let op = s.get("op")?.as_str()?;
            if !CD_OPS.contains(&op) {
                return None;
            }
            steps.push(json!({
                "a": { "kind": a["kind"], "index": a["index"] },
                "op": op,
                "b": { "kind": b["kind"], "index": b["index"] },
            }));
        }
        let mut pick: Value = Value::Null;
        if let Some(p) = obj.get("pick") {
            if !p.is_null() {
                let pv = p.as_i64()?;
                if pv < 0 || pv >= CD_NUMBERS_PER_ROUND as i64 {
                    return None;
                }
                pick = json!(pv);
            }
        }
        if !steps.is_empty() {
            pick = Value::Null;
        }
        Some(json!({ "type": "submit", "steps": steps, "pick": pick }))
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
        if state["phase"].as_str() == Some("finished") || left_seats(state).contains(&seat) {
            return Some(Ok(state.clone()));
        }
        let mut draft = state.clone();
        draft["leftSeats"].as_array_mut().unwrap().push(json!(seat));
        draft["submissions"] = json!(draft["submissions"]
            .as_array()
            .map(|a| a
                .iter()
                .filter(|v| v["seat"].as_i64() != Some(seat))
                .cloned()
                .collect::<Vec<Value>>())
            .unwrap_or_default());
        if active_seats(&draft).len() < 2 {
            draft["phase"] = json!("finished");
            draft["roundEndsAt"] = Value::Null;
            draft["revealEndsAt"] = Value::Null;
            return Some(Ok(draft));
        }
        close_if_all_submitted(&mut draft, now_ms());
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        let phase = state["phase"].as_str().unwrap_or("");
        if phase == "playing" {
            if let Some(ends) = state["roundEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    close_round(&mut draft, now);
                    return Some(draft);
                }
            }
        }
        if phase == "reveal" {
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

fn is_cd_ref(value: &Value) -> bool {
    let Some(obj) = value.as_object() else {
        return false;
    };
    let kind_ok = matches!(
        obj.get("kind").and_then(|v| v.as_str()),
        Some("num") | Some("step")
    );
    let index_ok = obj
        .get("index")
        .and_then(|v| v.as_i64())
        .map(|i| (0..100).contains(&i))
        .unwrap_or(false);
    kind_ok && index_ok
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
    fn evaluate_rules() {
        let numbers = vec![25, 3, 4, 1, 10, 6];
        // pick のみ。
        let (v, _) = evaluate_countdown(&numbers, &json!([]), Some(0)).unwrap();
        assert_eq!(v, 25);
        assert_eq!(
            evaluate_countdown(&numbers, &json!([]), None).unwrap_err(),
            "答えにする数字を選んでください"
        );
        // (25+3)*4 = 112。
        let steps = json!([
            {"a": {"kind": "num", "index": 0}, "op": "+", "b": {"kind": "num", "index": 1}},
            {"a": {"kind": "step", "index": 0}, "op": "*", "b": {"kind": "num", "index": 2}},
        ]);
        let (v, step_values) = evaluate_countdown(&numbers, &steps, None).unwrap();
        assert_eq!(v, 112);
        assert_eq!(step_values, vec![28, 112]);
        // 同じ数字の再利用は不可。
        let reuse = json!([
            {"a": {"kind": "num", "index": 0}, "op": "+", "b": {"kind": "num", "index": 0}},
        ]);
        assert_eq!(
            evaluate_countdown(&numbers, &reuse, None).unwrap_err(),
            "同じ数字は1回までしか使えません"
        );
        // 割り切れない割り算は不可。
        let div = json!([
            {"a": {"kind": "num", "index": 0}, "op": "/", "b": {"kind": "num", "index": 1}},
        ]);
        assert_eq!(
            evaluate_countdown(&numbers, &div, None).unwrap_err(),
            "割り算は割り切れる場合だけ使えます"
        );
        // 引き算は正のみ。
        let sub = json!([
            {"a": {"kind": "num", "index": 1}, "op": "-", "b": {"kind": "num", "index": 2}},
        ]);
        assert_eq!(
            evaluate_countdown(&numbers, &sub, None).unwrap_err(),
            "引き算の結果は正の数でなければなりません"
        );
    }

    #[test]
    fn initial_state_shape() {
        let mut rng = zero_rng();
        let state = COUNTDOWN
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("playing"));
        assert_eq!(state["setups"].as_array().unwrap().len(), 5);
        for setup in state["setups"].as_array().unwrap() {
            assert_eq!(setup["numbers"].as_array().unwrap().len(), 6);
            let t = setup["target"].as_i64().unwrap();
            assert!((101..=999).contains(&t));
        }
        let view = COUNTDOWN.view_for(&state, 0);
        assert_eq!(view["totalRounds"], json!(5));
        assert_eq!(view["standings"], Value::Null);
    }

    #[test]
    fn exact_match_scores_20() {
        let mut rng = zero_rng();
        let mut state = COUNTDOWN
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        state["roundEndsAt"] = json!(now_ms() + 60000);
        state["setups"][0] = json!({"target": 100, "numbers": [25, 4, 3, 1, 10, 6]});
        // seat0: 25*4 = 100（完全一致）。
        let s1 = COUNTDOWN
            .apply_action(
                &state,
                0,
                &json!({"type": "submit", "steps": [
                    {"a": {"kind": "num", "index": 0}, "op": "*", "b": {"kind": "num", "index": 1}}
                ], "pick": null}),
                &mut rng,
            )
            .unwrap();
        let s2 = COUNTDOWN
            .apply_action(
                &s1,
                1,
                &json!({"type": "submit", "steps": [], "pick": 2}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(s2["phase"], json!("reveal"));
        assert_eq!(score_of(&s2, 0), 20);
        assert_eq!(score_of(&s2, 1), 0);
        assert_eq!(s2["history"][0]["winnerSeat"], json!(0));
    }

    #[test]
    fn errors_and_parse() {
        let mut rng = zero_rng();
        assert_eq!(
            COUNTDOWN
                .create_state(&players(1), &Value::Null, &mut rng)
                .unwrap_err(),
            "数字カウントダウンは2〜6人で遊ぶゲームです"
        );
        let mut state = COUNTDOWN
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        state["roundEndsAt"] = json!(now_ms() + 60000);
        assert_eq!(
            COUNTDOWN
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "submit", "steps": [], "pick": null}),
                    &mut rng
                )
                .unwrap_err(),
            "答えにする数字を選んでください"
        );
        assert!(COUNTDOWN
            .parse_action(&json!({"type": "submit", "steps": [], "pick": 2}))
            .is_some());
        assert_eq!(
            COUNTDOWN.parse_action(&json!({"type": "submit", "steps": [], "pick": 6})),
            None
        );
        // steps があると pick は null に矯正される。
        let parsed = COUNTDOWN
            .parse_action(&json!({"type": "submit", "steps": [
                {"a": {"kind": "num", "index": 0}, "op": "+", "b": {"kind": "num", "index": 1}}
            ], "pick": 2}))
            .unwrap();
        assert_eq!(parsed["pick"], Value::Null);
    }

    #[test]
    fn tick_reveal_advances() {
        let mut rng = zero_rng();
        let state = COUNTDOWN
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let ends = state["roundEndsAt"].as_i64().unwrap();
        let revealed = COUNTDOWN.tick(&state, ends).unwrap();
        assert_eq!(revealed["phase"], json!("reveal"));
        let rends = revealed["revealEndsAt"].as_i64().unwrap();
        let next = COUNTDOWN.tick(&revealed, rends).unwrap();
        assert_eq!(next["phase"], json!("playing"));
        assert_eq!(next["round"], json!(1));
    }
}
