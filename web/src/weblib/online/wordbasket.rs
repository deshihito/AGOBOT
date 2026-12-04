//! ワードバスケットのルールモジュール。全8ラウンド、カテゴリ＋頭文字のお題に合う単語を出す。
//!
//! 原本: deshihito/BOT web/lib/online/games/wordbasket.ts
//! 流れ: prompt（20秒）→ reveal（4秒）→ 次のラウンド。最初の採用単語だけ
//! 100 + 残り秒数（切り捨て）×5 点。形式違いはそのラウンド3秒間再送不可。
//! 状態: { players, leftSeats, prompts, index, phase, promptEndsAt,
//!         revealEndsAt, submissions, lockedUntil, notices, scores, history }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct WordBasket;
pub static WORDBASKET: WordBasket = WordBasket;

pub const WB_TOTAL_ROUNDS: i64 = 8;
pub const WB_TIME_LIMIT_MS: i64 = 20000;
pub const WB_REVEAL_MS: i64 = 4000;
pub const WB_LOCK_MS: i64 = 3000;
pub const WB_BASE_SCORE: i64 = 100;
pub const WB_SPEED_BONUS_PER_SEC: i64 = 5;
pub const WB_MIN_WORD_LENGTH: usize = 2;
pub const WB_MAX_WORD_LENGTH: usize = 20;

/// お題プール（カテゴリ, 頭文字）。
pub const WB_PROMPTS: &[(&str, &str)] = &[
    ("食べ物", "あ"),
    ("食べ物", "か"),
    ("食べ物", "さ"),
    ("食べ物", "た"),
    ("食べ物", "ま"),
    ("動物", "い"),
    ("動物", "か"),
    ("動物", "さ"),
    ("動物", "ね"),
    ("動物", "ぱ"),
    ("乗り物", "で"),
    ("乗り物", "ひ"),
    ("乗り物", "と"),
    ("スポーツ", "さ"),
    ("スポーツ", "て"),
    ("スポーツ", "や"),
    ("国の名前", "あ"),
    ("国の名前", "い"),
    ("国の名前", "か"),
    ("国の名前", "ふ"),
    ("家にあるもの", "て"),
    ("家にあるもの", "と"),
    ("家にあるもの", "れ"),
    ("学校で使うもの", "え"),
    ("学校で使うもの", "の"),
    ("植物", "あ"),
    ("植物", "さ"),
    ("植物", "ひ"),
    ("職業", "い"),
    ("職業", "か"),
    ("職業", "せ"),
    ("色の名前", "あ"),
    ("色の名前", "き"),
    ("色の名前", "み"),
];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 最初の採用単語の得点。
pub fn wb_score_for(remaining_ms: i64) -> i64 {
    let sec = (remaining_ms.div_euclid(1000)).max(0);
    WB_BASE_SCORE + sec * WB_SPEED_BONUS_PER_SEC
}

/// カタカナをひらがなへ寄せる。
pub fn to_hiragana(text: &str) -> String {
    text.chars()
        .map(|ch| {
            if ('ァ'..='ヶ').contains(&ch) {
                char::from_u32(ch as u32 - 0x60).unwrap_or(ch)
            } else {
                ch
            }
        })
        .collect()
}

/// 形式ルールの検証のみ。Ok(()) / Err(reason)。
pub fn validate_basket_word(
    word: &Value,
    prompt: &Value,
    used_words: &[String],
) -> Result<(), String> {
    let word_str = match word.as_str() {
        Some(s) => s,
        None => return Err("単語が不正です".to_string()),
    };
    let trimmed = word_str.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() < WB_MIN_WORD_LENGTH {
        return Err(format!(
            "{}文字以上の単語を送ってください",
            WB_MIN_WORD_LENGTH
        ));
    }
    if chars.len() > WB_MAX_WORD_LENGTH {
        return Err(format!(
            "{}文字以下の単語を送ってください",
            WB_MAX_WORD_LENGTH
        ));
    }
    let is_kana =
        |ch: char| ('ぁ'..='ん').contains(&ch) || ('ァ'..='ヶ').contains(&ch) || ch == 'ー';
    if !chars.iter().all(|&ch| is_kana(ch)) {
        return Err("ひらがな・カタカナだけの単語を送ってください".to_string());
    }
    let initial = prompt["initial"].as_str().unwrap_or("");
    if to_hiragana(&chars[0].to_string()) != to_hiragana(initial) {
        return Err(format!("「{}」で始まる単語を送ってください", initial));
    }
    let normalized = to_hiragana(trimmed);
    if used_words.iter().any(|w| to_hiragana(w) == normalized) {
        return Err("その単語はこのラウンドでもう使われています".to_string());
    }
    Ok(())
}

fn player_exists(state: &Value, seat: i64) -> bool {
    state["players"]
        .as_array()
        .map(|ps| ps.iter().any(|p| p["seat"].as_i64() == Some(seat)))
        .unwrap_or(false)
}

fn player_seats(state: &Value) -> Vec<i64> {
    state["players"]
        .as_array()
        .map(|ps| ps.iter().filter_map(|p| p["seat"].as_i64()).collect())
        .unwrap_or_default()
}

fn left_seats(state: &Value) -> Vec<i64> {
    state["leftSeats"]
        .as_array()
        .map(|ss| ss.iter().filter_map(|s| s.as_i64()).collect())
        .unwrap_or_default()
}

fn active_seats(state: &Value) -> Vec<i64> {
    let left = left_seats(state);
    player_seats(state)
        .into_iter()
        .filter(|s| !left.contains(s))
        .collect()
}

fn score_of(state: &Value, seat: i64) -> i64 {
    state["scores"][seat.to_string()].as_i64().unwrap_or(0)
}

fn shuffled(mut arr: Vec<Value>, rng: Rng) -> Vec<Value> {
    let mut i = arr.len();
    while i > 1 {
        i -= 1;
        let j = (rng() * (i + 1) as f64).floor() as usize;
        arr.swap(i, j);
    }
    arr
}

fn close_round(draft: &mut Value, now: i64) {
    let prompts = draft["prompts"].as_array().cloned().unwrap_or_default();
    let index = draft["index"].as_i64().unwrap_or(0);
    let prompt = match prompts.get(index as usize) {
        Some(p) => p.clone(),
        None => return,
    };
    let submissions = draft["submissions"].as_array().cloned().unwrap_or_default();
    let results: Vec<Value> = player_seats(draft)
        .iter()
        .map(|seat| {
            let sub = submissions
                .iter()
                .find(|s| s["seat"].as_i64() == Some(*seat));
            match sub {
                Some(s) => json!({
                    "seat": seat,
                    "word": s["word"],
                    "gained": s["gained"].as_i64().unwrap_or(0),
                    "first": s["first"].as_bool().unwrap_or(false),
                }),
                None => json!({ "seat": seat, "word": null, "gained": 0, "first": false }),
            }
        })
        .collect();
    if let Some(history) = draft["history"].as_array_mut() {
        history.push(json!({
            "roundIndex": index,
            "category": prompt["category"],
            "initial": prompt["initial"],
            "results": results,
        }));
    }
    draft["submissions"] = json!([]);
    draft["lockedUntil"] = json!({});
    draft["phase"] = json!("reveal");
    draft["promptEndsAt"] = Value::Null;
    draft["revealEndsAt"] = json!(now + WB_REVEAL_MS);
}

fn advance(draft: &mut Value, now: i64) {
    let next = draft["index"].as_i64().unwrap_or(0) + 1;
    draft["revealEndsAt"] = Value::Null;
    draft["notices"] = json!({});
    let total = draft["prompts"]
        .as_array()
        .map(|p| p.len() as i64)
        .unwrap_or(0);
    if next >= total {
        draft["index"] = json!(next);
        draft["phase"] = json!("finished");
        return;
    }
    draft["index"] = json!(next);
    draft["phase"] = json!("prompt");
    draft["promptEndsAt"] = json!(now + WB_TIME_LIMIT_MS);
}

fn close_if_all_submitted(draft: &mut Value, now: i64) {
    if draft["phase"].as_str() != Some("prompt") {
        return;
    }
    let active = active_seats(draft);
    if active.is_empty() {
        return;
    }
    let submissions = draft["submissions"].as_array().cloned().unwrap_or_default();
    if active
        .iter()
        .all(|s| submissions.iter().any(|x| x["seat"].as_i64() == Some(*s)))
    {
        close_round(draft, now);
    }
}

impl OnlineGame for WordBasket {
    fn id(&self) -> &'static str {
        "wordbasket"
    }
    fn title(&self) -> &'static str {
        "ワードバスケット"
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
            return Err("ワードバスケットは2〜6人で遊ぶゲームです".to_string());
        }
        let mut sorted = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut scores = Map::new();
        for p in &sorted {
            scores.insert(p.seat.to_string(), json!(0));
        }
        let all_prompts: Vec<Value> = WB_PROMPTS
            .iter()
            .map(|(c, i)| json!({ "category": c, "initial": i }))
            .collect();
        let prompts: Vec<Value> = shuffled(all_prompts, rng)
            .into_iter()
            .take(WB_TOTAL_ROUNDS as usize)
            .collect();
        Ok(json!({
            "players": sorted.iter().map(|p| json!({ "seat": p.seat, "name": p.name })).collect::<Vec<_>>(),
            "leftSeats": [],
            "prompts": prompts,
            "index": 0,
            "phase": "prompt",
            "promptEndsAt": now_ms() + WB_TIME_LIMIT_MS,
            "revealEndsAt": null,
            "submissions": [],
            "lockedUntil": {},
            "notices": {},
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
        if phase != "prompt" {
            return Err("今は単語を送れません".to_string());
        }
        if left_seats(state).contains(&seat) {
            return Err("退出したプレイヤーは参加できません".to_string());
        }
        let submissions = state["submissions"].as_array().cloned().unwrap_or_default();
        if submissions.iter().any(|s| s["seat"].as_i64() == Some(seat)) {
            return Err("このラウンドはもう単語を出しています".to_string());
        }
        let now = now_ms();
        let prompt_ends_at = state["promptEndsAt"].as_i64();
        if let Some(ends) = prompt_ends_at {
            if now > ends {
                return Err("制限時間を過ぎています".to_string());
            }
        }
        let locked = state["lockedUntil"][seat.to_string()].as_i64().unwrap_or(0);
        if locked > now {
            return Err("形式違いのあとは少し待ってから送ってください".to_string());
        }
        let index = state["index"].as_i64().unwrap_or(0);
        let prompt = state["prompts"]
            .as_array()
            .and_then(|ps| ps.get(index as usize).cloned());
        let prompt = match prompt {
            Some(p) => p,
            None => return Err("お題がありません".to_string()),
        };
        let used: Vec<String> = submissions
            .iter()
            .filter_map(|s| s["word"].as_str().map(|w| w.to_string()))
            .collect();
        let word_value = action.get("word").cloned().unwrap_or(Value::Null);
        let mut draft = state.clone();
        if let Err(reason) = validate_basket_word(&word_value, &prompt, &used) {
            let notice_word = match &word_value {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            if let Some(obj) = draft["lockedUntil"].as_object_mut() {
                obj.insert(seat.to_string(), json!(now + WB_LOCK_MS));
            }
            if let Some(obj) = draft["notices"].as_object_mut() {
                obj.insert(
                    seat.to_string(),
                    json!({ "word": notice_word, "reason": reason, "atMs": now }),
                );
            }
            return Ok(draft);
        }
        let word = word_value.as_str().unwrap_or("").trim().to_string();
        let first = submissions.is_empty();
        let gained = if first {
            wb_score_for(prompt_ends_at.unwrap_or(now) - now)
        } else {
            0
        };
        if let Some(subs) = draft["submissions"].as_array_mut() {
            subs.push(json!({
                "seat": seat,
                "word": word,
                "atMs": now,
                "gained": gained,
                "first": first,
            }));
        }
        let new_score = score_of(&draft, seat) + gained;
        if let Some(obj) = draft["scores"].as_object_mut() {
            obj.insert(seat.to_string(), json!(new_score));
        }
        if let Some(obj) = draft["notices"].as_object_mut() {
            obj.remove(&seat.to_string());
        }
        close_if_all_submitted(&mut draft, now);
        Ok(draft)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        // 原本は存在しない seat で throw するが、trait は Value を返すため
        // 存在しない seat でも形だけのビューを返す（呼び出し側は正規 seat のみ渡す）。
        let finished = state["phase"].as_str() == Some("finished");
        let revealing = state["phase"].as_str() == Some("reveal") || finished;
        let history = state["history"].as_array().cloned().unwrap_or_default();
        let last_history = history.last().cloned();
        let prompts_len = state["prompts"]
            .as_array()
            .map(|p| p.len() as i64)
            .unwrap_or(0);
        let index = state["index"].as_i64().unwrap_or(0);
        let reveal_for_current = revealing
            && last_history.as_ref().map(|h| {
                h["roundIndex"].as_i64() == Some(if finished { prompts_len - 1 } else { index })
            }) == Some(true);
        let submissions = state["submissions"].as_array().cloned().unwrap_or_default();

        let players_view: Vec<Value> = player_seats(state)
            .iter()
            .map(|s| {
                let name = state["players"]
                    .as_array()
                    .and_then(|ps| ps.iter().find(|p| p["seat"].as_i64() == Some(*s)))
                    .map(|p| p["name"].clone())
                    .unwrap_or(Value::Null);
                let answered = submissions.iter().any(|x| x["seat"].as_i64() == Some(*s))
                    || (revealing
                        && last_history.as_ref().map(|h| {
                            h["results"]
                                .as_array()
                                .map(|rs| {
                                    rs.iter().any(|r| {
                                        r["seat"].as_i64() == Some(*s) && !r["word"].is_null()
                                    })
                                })
                                .unwrap_or(false)
                        }) == Some(true));
                let mut entry = json!({
                    "seat": s,
                    "name": name,
                    "score": score_of(state, *s),
                    "left": left_seats(state).contains(s),
                    "answered": answered,
                });
                if reveal_for_current {
                    if let Some(h) = &last_history {
                        if let Some(r) = h["results"]
                            .as_array()
                            .and_then(|rs| rs.iter().find(|r| r["seat"].as_i64() == Some(*s)))
                        {
                            entry["word"] = r["word"].clone();
                            entry["gained"] = r["gained"].clone();
                            entry["first"] = r["first"].clone();
                        }
                    }
                }
                entry
            })
            .collect();

        let prompt = if !finished {
            state["prompts"]
                .as_array()
                .and_then(|ps| ps.get(index as usize).cloned())
        } else {
            None
        };
        let my_submission = submissions
            .iter()
            .find(|s| s["seat"].as_i64() == Some(seat));
        let mut your_word: Option<Value> = my_submission.map(|s| s["word"].clone());
        if your_word.is_none() && reveal_for_current {
            if let Some(h) = &last_history {
                if let Some(r) = h["results"]
                    .as_array()
                    .and_then(|rs| rs.iter().find(|r| r["seat"].as_i64() == Some(seat)))
                {
                    your_word = Some(r["word"].clone());
                }
            }
        }
        let notice = state["notices"][seat.to_string()]["reason"].clone();
        let my_answered = players_view
            .iter()
            .find(|p| p["seat"].as_i64() == Some(seat))
            .map(|p| p["answered"].as_bool().unwrap_or(false))
            .unwrap_or(false);

        let standings: Value = if finished {
            let mut sorted = player_seats(state);
            sorted.sort_by_key(|a| std::cmp::Reverse(score_of(state, *a)));
            // 安定ソートで同点は元の順序（players 順）を保つ。rank は上位人数+1。
            let all_scores: Vec<i64> = player_seats(state)
                .iter()
                .map(|s| score_of(state, *s))
                .collect();
            Value::Array(
                sorted
                    .iter()
                    .map(|s| {
                        let sc = score_of(state, *s);
                        let rank = 1 + all_scores.iter().filter(|&&o| o > sc).count() as i64;
                        json!({ "seat": s, "score": sc, "rank": rank })
                    })
                    .collect(),
            )
        } else {
            Value::Null
        };

        json!({
            "phase": state["phase"],
            "index": index.min((prompts_len - 1).max(0)),
            "totalRounds": prompts_len,
            "promptEndsAt": state["promptEndsAt"],
            "revealEndsAt": state["revealEndsAt"],
            "prompt": prompt.map(|p| json!({ "category": p["category"], "initial": p["initial"] })),
            "you": {
                "seat": seat,
                "answered": my_answered,
                "yourWord": your_word.unwrap_or(Value::Null),
                "lockedUntil": state["lockedUntil"][seat.to_string()],
                "left": left_seats(state).contains(&seat),
                "notice": notice,
            },
            "players": players_view,
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "submit" {
            return None;
        }
        let word = obj.get("word")?.as_str()?;
        let len = word.trim().chars().count();
        if !(1..=30).contains(&len) {
            return None;
        }
        Some(json!({ "type": "submit", "word": word }))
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
        if let Some(left) = draft["leftSeats"].as_array_mut() {
            left.push(json!(seat));
        }
        if active_seats(&draft).is_empty() {
            draft["phase"] = json!("finished");
            draft["promptEndsAt"] = Value::Null;
            draft["revealEndsAt"] = Value::Null;
            return Some(Ok(draft));
        }
        close_if_all_submitted(&mut draft, now_ms());
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        if state["phase"].as_str() == Some("prompt") {
            if let Some(ends) = state["promptEndsAt"].as_i64() {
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
                name: format!("P{}", i),
            })
            .collect()
    }

    fn zero_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    #[test]
    fn initial_state_and_prompt() {
        let mut rng = zero_rng();
        let state = WORDBASKET
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("prompt"));
        assert_eq!(state["index"], json!(0));
        assert_eq!(state["prompts"].as_array().unwrap().len(), 8);
        // rng=0 の Fisher-Yates は左回転になるため先頭は元プールの2件目。
        assert_eq!(state["prompts"][0]["category"], json!("食べ物"));
        assert_eq!(state["prompts"][0]["initial"], json!("か"));
        let view = WORDBASKET.view_for(&state, 0);
        assert_eq!(view["totalRounds"], json!(8));
        assert_eq!(view["prompt"]["initial"], json!("か"));
        assert_eq!(view["you"]["answered"], json!(false));
    }

    #[test]
    fn player_count_error() {
        let mut rng = zero_rng();
        assert_eq!(
            WORDBASKET
                .create_state(&players(1), &Value::Null, &mut rng)
                .unwrap_err(),
            "ワードバスケットは2〜6人で遊ぶゲームです"
        );
    }

    #[test]
    fn first_submission_scores_and_reveals() {
        let mut rng = zero_rng();
        let mut state = WORDBASKET
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        // お題は 食べ物/か。両者が出せば即締切。
        state = WORDBASKET
            .apply_action(
                &state,
                0,
                &json!({"type": "submit", "word": "かれー"}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("prompt"));
        assert!(score_of(&state, 0) >= WB_BASE_SCORE);
        // 秘匿: ビューには他人の単語が出ない。
        let view = WORDBASKET.view_for(&state, 1);
        assert!(view["players"][0].get("word").is_none());
        state = WORDBASKET
            .apply_action(
                &state,
                1,
                &json!({"type": "submit", "word": "かに"}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("reveal"));
        assert_eq!(score_of(&state, 1), 0);
        let view = WORDBASKET.view_for(&state, 1);
        assert_eq!(view["players"][0]["word"], json!("かれー"));
        assert_eq!(view["players"][0]["first"], json!(true));
    }

    #[test]
    fn invalid_word_locks_and_notices() {
        let mut rng = zero_rng();
        let state = WORDBASKET
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        // 頭文字が違う（お題は「か」始まり）。
        let next = WORDBASKET
            .apply_action(
                &state,
                0,
                &json!({"type": "submit", "word": "あめ"}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(next["submissions"].as_array().unwrap().len(), 0);
        let view = WORDBASKET.view_for(&next, 0);
        assert_eq!(
            view["you"]["notice"],
            json!("「か」で始まる単語を送ってください")
        );
        // ロック中は再送できない。
        assert_eq!(
            WORDBASKET
                .apply_action(
                    &next,
                    0,
                    &json!({"type": "submit", "word": "かに"}),
                    &mut rng
                )
                .unwrap_err(),
            "形式違いのあとは少し待ってから送ってください"
        );
        // 検証関数単体。
        let prompt = json!({ "category": "食べ物", "initial": "か" });
        assert_eq!(
            validate_basket_word(&json!("か"), &prompt, &[]).unwrap_err(),
            "2文字以上の単語を送ってください"
        );
        assert_eq!(
            validate_basket_word(&json!("abc"), &prompt, &[]).unwrap_err(),
            "ひらがな・カタカナだけの単語を送ってください"
        );
        assert_eq!(
            validate_basket_word(&json!("かに"), &prompt, &["カニ".to_string()]).unwrap_err(),
            "その単語はこのラウンドでもう使われています"
        );
    }

    #[test]
    fn tick_closes_and_advances() {
        let mut rng = zero_rng();
        let state = WORDBASKET
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let ends = state["promptEndsAt"].as_i64().unwrap();
        assert!(WORDBASKET.tick(&state, ends - 1).is_none());
        let revealed = WORDBASKET.tick(&state, ends).unwrap();
        assert_eq!(revealed["phase"], json!("reveal"));
        let reveal_ends = revealed["revealEndsAt"].as_i64().unwrap();
        let next = WORDBASKET.tick(&revealed, reveal_ends).unwrap();
        assert_eq!(next["phase"], json!("prompt"));
        assert_eq!(next["index"], json!(1));
    }

    #[test]
    fn parse_action_validation() {
        assert_eq!(
            WORDBASKET.parse_action(&json!({"type": "submit", "word": "かに"})),
            Some(json!({"type": "submit", "word": "かに"}))
        );
        assert_eq!(
            WORDBASKET.parse_action(&json!({"type": "submit", "word": ""})),
            None
        );
        assert_eq!(WORDBASKET.parse_action(&json!({"type": "x"})), None);
    }
}
