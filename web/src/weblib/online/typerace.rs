//! タイピングレース（オンライン対戦）のルールモジュール。2〜6人・全3ラウンド。
//!
//! 原本: deshihito/BOT web/lib/online/games/typerace.ts
//! 進行はクライアントが「正しく入力できた文字数（正しい接頭辞の長さ）」を
//! { type: "progress", count } で申告する方式。サーバーは「0以上・課題文の
//! 長さ以下・単調増加」だけを検証し、入力内容そのものは扱わない。
//! 全員が完走するか制限時間（60秒）で締切。完走順に 100/70/50/30/20/10 点。
//! 開示フェーズ（4秒）で順位と得点を見せてから次ラウンドへ。
//! 状態: { players, leftSeats, round, totalRounds, phase, texts, roundEndsAt,
//!         revealEndsAt, progress, finishOrder, scores, history, lastResults }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct TypeRace;
pub static TYPERACE: TypeRace = TypeRace;

const TR_TOTAL_ROUNDS: i64 = 3;
const TR_TIME_LIMIT_MS: i64 = 60000;
const TR_REVEAL_MS: i64 = 4000;
const TR_RANK_POINTS: [i64; 6] = [100, 70, 50, 30, 20, 10];
const TR_TEXTS: [&str; 12] = [
    "sakura ga saku haru no asa",
    "the quick brown fox jumps",
    "ashita wa hare tokidoki kumori",
    "practice makes perfect always",
    "umi no mieru oka no ue de",
    "typing race is fun for everyone",
    "neko wa yane no ue de neru",
    "slow and steady wins the race",
    "aki no yoru wa tsuki ga kirei",
    "knowledge is power and skill",
    "densha wa eki ni tomarimasu",
    "better late than never at all",
];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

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

fn progress_of(state: &Value, seat: i64) -> i64 {
    state["progress"][seat.to_string()].as_i64().unwrap_or(0)
}

fn current_text(state: &Value) -> String {
    let texts = state["texts"].as_array().cloned().unwrap_or_default();
    if texts.is_empty() {
        return String::new();
    }
    let round = state["round"].as_i64().unwrap_or(0);
    let idx = round.min(texts.len() as i64 - 1).max(0) as usize;
    texts[idx].as_str().unwrap_or("").to_string()
}

fn text_len(text: &str) -> i64 {
    // 原本の課題文はすべて ASCII なので JS の length と一致する。
    text.chars().count() as i64
}

/// ラウンドを締め切り、完走順に得点を付けて開示フェーズへ（draft を破壊的に更新）。
fn close_round(draft: &mut Value, now: i64) {
    let finish_order = i64_arr(&draft["finishOrder"]);
    let results: Vec<Value> = draft["players"]
        .as_array()
        .map(|players| {
            players
                .iter()
                .map(|p| {
                    let seat = p["seat"].as_i64().unwrap_or(-1);
                    let order_index = finish_order.iter().position(|s| *s == seat);
                    let completed = order_index.is_some();
                    let gained = match order_index {
                        Some(i) => TR_RANK_POINTS.get(i).copied().unwrap_or(0),
                        None => 0,
                    };
                    json!({
                        "seat": seat,
                        "progress": progress_of(draft, seat),
                        "completed": completed,
                        "rank": order_index.map(|i| json!(i as i64 + 1)).unwrap_or(Value::Null),
                        "gained": gained,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    for r in &results {
        if let (Some(seat), Some(gained)) = (r["seat"].as_i64(), r["gained"].as_i64()) {
            let score = score_of(draft, seat) + gained;
            draft["scores"][seat.to_string()] = json!(score);
        }
    }
    draft["lastResults"] = Value::Array(results.clone());
    let entry = json!({
        "round": draft["round"],
        "text": current_text(draft),
        "results": results,
    });
    if let Some(history) = draft["history"].as_array_mut() {
        history.push(entry);
    }
    draft["phase"] = json!("reveal");
    draft["roundEndsAt"] = Value::Null;
    draft["revealEndsAt"] = json!(now + TR_REVEAL_MS);
}

/// 開示を終えて次ラウンドへ、または終了する（draft を破壊的に更新）。
fn advance(draft: &mut Value, now: i64) {
    draft["revealEndsAt"] = Value::Null;
    let round = draft["round"].as_i64().unwrap_or(0) + 1;
    draft["round"] = json!(round);
    let total_rounds = draft["totalRounds"].as_i64().unwrap_or(TR_TOTAL_ROUNDS);
    if round >= total_rounds || active_seats(draft).len() < 2 {
        draft["phase"] = json!("finished");
        return;
    }
    let mut progress = Map::new();
    if let Some(players) = draft["players"].as_array().cloned() {
        for p in &players {
            if let Some(seat) = p["seat"].as_i64() {
                progress.insert(seat.to_string(), json!(0));
            }
        }
    }
    draft["progress"] = Value::Object(progress);
    draft["finishOrder"] = json!([]);
    draft["phase"] = json!("racing");
    draft["roundEndsAt"] = json!(now + TR_TIME_LIMIT_MS);
}

/// 生存者全員が完走したら即締切する。
fn close_if_all_completed(draft: &mut Value, now: i64) {
    if draft["phase"].as_str() != Some("racing") {
        return;
    }
    let active = active_seats(draft);
    if active.is_empty() {
        return;
    }
    let finish_order = i64_arr(&draft["finishOrder"]);
    if active.iter().all(|s| finish_order.contains(s)) {
        close_round(draft, now);
    }
}

impl OnlineGame for TypeRace {
    fn id(&self) -> &'static str {
        "typerace"
    }
    fn title(&self) -> &'static str {
        "タイピングレース"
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
            return Err("タイピングレースは2〜6人で遊ぶゲームです".to_string());
        }
        let mut sorted = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut pool: Vec<&str> = TR_TEXTS.to_vec();
        for i in (1..pool.len()).rev() {
            let j = (rng() * (i + 1) as f64).floor() as usize;
            let j = j.min(i);
            pool.swap(i, j);
        }
        let texts: Vec<&str> = pool[..TR_TOTAL_ROUNDS as usize].to_vec();
        let mut progress = Map::new();
        let mut scores = Map::new();
        for p in &sorted {
            progress.insert(p.seat.to_string(), json!(0));
            scores.insert(p.seat.to_string(), json!(0));
        }
        Ok(json!({
            "players": serde_json::to_value(&sorted).unwrap(),
            "leftSeats": [],
            "round": 0,
            "totalRounds": TR_TOTAL_ROUNDS,
            "phase": "racing",
            "texts": texts,
            "roundEndsAt": now_ms() + TR_TIME_LIMIT_MS,
            "revealEndsAt": Value::Null,
            "progress": Value::Object(progress),
            "finishOrder": [],
            "scores": Value::Object(scores),
            "history": [],
            "lastResults": Value::Null,
        }))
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
        if action["type"].as_str() != Some("progress") {
            return Err("不明なアクションです".to_string());
        }
        if state["phase"].as_str() != Some("racing") {
            return Err("今は入力できません".to_string());
        }
        let now = now_ms();
        if let Some(ends) = state["roundEndsAt"].as_i64() {
            if now > ends {
                return Err("制限時間を過ぎています".to_string());
            }
        }
        // 申告制: 範囲と単調増加だけを検証する。
        let count = match as_int(&action["count"]) {
            Some(c) => c,
            None => return Err("進捗が不正です".to_string()),
        };
        let text_length = text_len(&current_text(state));
        let current = progress_of(state, seat);
        if count < 0 || count > text_length {
            return Err("進捗が範囲外です".to_string());
        }
        if count < current {
            return Err("進捗は減らせません".to_string());
        }
        if count == current {
            return Ok(state.clone());
        }
        let mut draft = state.clone();
        draft["progress"][seat.to_string()] = json!(count);
        if count >= text_length && !i64_arr(&draft["finishOrder"]).contains(&seat) {
            if let Some(order) = draft["finishOrder"].as_array_mut() {
                order.push(json!(seat));
            }
        }
        close_if_all_completed(&mut draft, now);
        Ok(draft)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        // 原本は存在しないプレイヤーへの viewFor で throw する。
        // trait の view_for は Result を返せないため panic で再現する。
        if !player_exists(state, seat) {
            panic!("プレイヤーが存在しません");
        }
        let finished = state["phase"].as_str() == Some("finished");
        let text = current_text(state);
        let length = text_len(&text);
        let left = i64_arr(&state["leftSeats"]);
        let finish_order = i64_arr(&state["finishOrder"]);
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
        let round = state["round"].as_i64().unwrap_or(0);
        let total_rounds = state["totalRounds"].as_i64().unwrap_or(TR_TOTAL_ROUNDS);
        let players_view: Vec<Value> = state["players"]
            .as_array()
            .map(|players| {
                players
                    .iter()
                    .map(|p| {
                        let s = p["seat"].as_i64().unwrap_or(-1);
                        let progress = progress_of(state, s);
                        let ratio = if length > 0 {
                            progress as f64 / length as f64
                        } else {
                            0.0
                        };
                        json!({
                            "seat": s,
                            "name": p["name"],
                            "score": score_of(state, s),
                            "left": left.contains(&s),
                            "progress": progress,
                            "ratio": ratio,
                            "completed": finish_order.contains(&s),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        json!({
            "phase": state["phase"],
            "round": round.min(total_rounds - 1),
            "totalRounds": total_rounds,
            "text": text,
            "textLength": length,
            "roundEndsAt": state["roundEndsAt"],
            "revealEndsAt": state["revealEndsAt"],
            "you": {
                "seat": seat,
                "progress": progress_of(state, seat),
                "completed": finish_order.contains(&seat),
                "left": left.contains(&seat),
            },
            "players": players_view,
            "lastResults": state["lastResults"],
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        if raw.is_array() {
            return None;
        }
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "progress" {
            return None;
        }
        let count = as_int(obj.get("count")?)?;
        if !(0..=1000).contains(&count) {
            return None;
        }
        Some(json!({ "type": "progress", "count": count }))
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
        // 進捗は固定される。完走扱いにはしない。
        let order: Vec<Value> = i64_arr(&draft["finishOrder"])
            .into_iter()
            .filter(|s| *s != seat)
            .map(|s| json!(s))
            .collect();
        draft["finishOrder"] = Value::Array(order);
        let now = now_ms();
        if active_seats(&draft).len() < 2 {
            draft["phase"] = json!("finished");
            draft["roundEndsAt"] = Value::Null;
            draft["revealEndsAt"] = Value::Null;
            return Some(Ok(draft));
        }
        if draft["phase"].as_str() == Some("racing") {
            close_if_all_completed(&mut draft, now);
        }
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        if state["phase"].as_str() == Some("racing") {
            if let Some(ends) = state["roundEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    close_round(&mut draft, now);
                    return Some(draft);
                }
            }
            return None;
        }
        if state["phase"].as_str() == Some("reveal") {
            if let Some(ends) = state["revealEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    advance(&mut draft, now);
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

    /// rng が常に 0.99 を返すとシャッフルは恒等（j = i）になる。
    fn identity_rng() -> impl FnMut() -> f64 {
        || 0.99
    }

    #[test]
    fn initial_state_uses_first_texts_with_identity_shuffle() {
        let mut rng = identity_rng();
        let state = TYPERACE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(
            state["texts"],
            json!([
                "sakura ga saku haru no asa",
                "the quick brown fox jumps",
                "ashita wa hare tokidoki kumori",
            ])
        );
        assert_eq!(state["phase"], json!("racing"));
        let view = TYPERACE.view_for(&state, 0);
        assert_eq!(view["text"], json!("sakura ga saku haru no asa"));
        assert_eq!(view["textLength"], json!(26));
        assert_eq!(view["you"]["progress"], json!(0));
        assert_eq!(view["standings"], Value::Null);
        assert_eq!(
            TYPERACE
                .create_state(&players(1), &Value::Null, &mut rng)
                .unwrap_err(),
            "タイピングレースは2〜6人で遊ぶゲームです"
        );
    }

    #[test]
    fn progress_validation_errors_match_original() {
        let mut rng = identity_rng();
        let state = TYPERACE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let state = TYPERACE
            .apply_action(
                &state,
                0,
                &json!({"type": "progress", "count": 10}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(progress_of(&state, 0), 10);
        // 同じ申告は無変化で受理される。
        let same = TYPERACE
            .apply_action(
                &state,
                0,
                &json!({"type": "progress", "count": 10}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(same, state);
        assert_eq!(
            TYPERACE
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "progress", "count": 5}),
                    &mut rng
                )
                .unwrap_err(),
            "進捗は減らせません"
        );
        assert_eq!(
            TYPERACE
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "progress", "count": 27}),
                    &mut rng
                )
                .unwrap_err(),
            "進捗が範囲外です"
        );
        assert_eq!(
            TYPERACE
                .apply_action(&state, 0, &json!({"type": "progress"}), &mut rng)
                .unwrap_err(),
            "進捗が不正です"
        );
        assert_eq!(
            TYPERACE
                .apply_action(
                    &state,
                    9,
                    &json!({"type": "progress", "count": 1}),
                    &mut rng
                )
                .unwrap_err(),
            "プレイヤーが存在しません"
        );
        assert!(TYPERACE
            .parse_action(&json!({"type": "progress", "count": 1001}))
            .is_none());
        assert_eq!(
            TYPERACE.parse_action(&json!({"type": "progress", "count": 42})),
            Some(json!({"type": "progress", "count": 42}))
        );
    }

    #[test]
    fn completion_scores_by_finish_order_and_reveals() {
        let mut rng = identity_rng();
        let state = TYPERACE
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        // seat1 が先に完走、seat0 が2番目。seat2 は未完走のまま
        // 残り全員が完走していないので締切は制限時間まで起きない。
        let state = TYPERACE
            .apply_action(
                &state,
                1,
                &json!({"type": "progress", "count": 26}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("racing"));
        assert_eq!(i64_arr(&state["finishOrder"]), vec![1]);
        let state = TYPERACE
            .apply_action(
                &state,
                0,
                &json!({"type": "progress", "count": 26}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("racing"));
        // seat2 が退出すると生存者全員が完走済みになり即締切する。
        let state = TYPERACE.on_player_left(&state, 2).unwrap().unwrap();
        assert_eq!(state["phase"], json!("reveal"));
        assert_eq!(score_of(&state, 1), 100);
        assert_eq!(score_of(&state, 0), 70);
        assert_eq!(score_of(&state, 2), 0);
        let results = state["lastResults"].as_array().unwrap();
        assert_eq!(results[1]["rank"], json!(1));
        assert_eq!(results[1]["gained"], json!(100));
        assert_eq!(results[2]["completed"], json!(false));
        assert_eq!(results[2]["rank"], Value::Null);
        // 開示が終わると次ラウンドへ進み、進捗はリセットされる。
        let reveal_ends = state["revealEndsAt"].as_i64().unwrap();
        let state = TYPERACE.tick(&state, reveal_ends).unwrap();
        assert_eq!(state["phase"], json!("racing"));
        assert_eq!(state["round"], json!(1));
        assert_eq!(progress_of(&state, 0), 0);
        assert_eq!(i64_arr(&state["finishOrder"]), Vec::<i64>::new());
        let view = TYPERACE.view_for(&state, 0);
        assert_eq!(view["text"], json!("the quick brown fox jumps"));
        assert_eq!(view["standings"], Value::Null);
    }

    #[test]
    fn timeout_closes_round_and_full_game_finishes() {
        let mut rng = identity_rng();
        let mut state = TYPERACE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        for round in 0..3 {
            assert_eq!(state["phase"], json!("racing"), "round {round}");
            assert_eq!(state["round"], json!(round));
            // 誰も完走しないまま制限時間で締め切る。
            let ends = state["roundEndsAt"].as_i64().unwrap();
            assert!(TYPERACE.tick(&state, ends - 1).is_none());
            state = TYPERACE.tick(&state, ends).unwrap();
            assert_eq!(state["phase"], json!("reveal"));
            assert_eq!(score_of(&state, 0), 0);
            let reveal_ends = state["revealEndsAt"].as_i64().unwrap();
            state = TYPERACE.tick(&state, reveal_ends).unwrap();
        }
        assert_eq!(state["phase"], json!("finished"));
        assert_eq!(state["history"].as_array().unwrap().len(), 3);
        assert_eq!(
            TYPERACE
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "progress", "count": 1}),
                    &mut rng
                )
                .unwrap_err(),
            "ゲームは終了しています"
        );
    }

    #[test]
    fn player_left_ends_match_when_one_remains() {
        let mut rng = identity_rng();
        let state = TYPERACE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let state = TYPERACE.on_player_left(&state, 1).unwrap().unwrap();
        assert_eq!(state["phase"], json!("finished"));
        assert_eq!(state["roundEndsAt"], Value::Null);
        assert_eq!(i64_arr(&state["leftSeats"]), vec![1]);
        let view = TYPERACE.view_for(&state, 0);
        assert_eq!(view["players"][1]["left"], json!(true));
    }
}
