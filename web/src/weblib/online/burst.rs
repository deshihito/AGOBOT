//! バースト（オンライン対戦）のルールモジュール。6ニムト系の同時出しカードゲーム。
//! カードは 1〜104。各カードにバースト値（ペナルティ）がある:
//! 55→7点、11の倍数→5点、10の倍数→3点、5の倍数→2点、その他→1点。
//! 全員に10枚配り、場に4つの列（各1枚）を作る。手札は本人のみ見える。
//! 各ラウンド、全員が同時に手札から1枚を伏せて出す（制限30秒、
//! 時間切れの未提出者は一番小さい手札が自動で出る）。
//! 開示後、出たカードを小さい順に処理する。各カードは「末尾の数字が
//! 自分より小さい列の中で、末尾が最も大きい列」の末尾に置かれる。
//! 置くと列が6枚目になるときは、その列の5枚を全部引き取って自分のカードを列の先頭にする。
//! どの列の末尾よりも小さいカードを出した人は、自分で列を1つ選んで
//! その列を全部引き取り、自分のカードを置く（制限30秒で、時間切れならペナルティ最小の列を自動選択）。
//! 全10ラウンド（手札を使い切るまで）。ペナルティ最少の人が勝ち、同点は同順位。
//!
//! 原本: deshihito/BOT web/lib/online/games/burst.ts
//! 状態: { players, leftSeats, round, totalRounds, phase, roundEndsAt, hands,
//!         rows, penalties, takenCounts, plays, queue, pending, chooseEndsAt,
//!         history, currentSteps }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Burst;
pub static BURST: Burst = Burst;

pub const BU_ROW_COUNT: usize = 4;
pub const BU_HAND_SIZE: usize = 10;
pub const BU_MAX_IN_ROW: usize = 5;
pub const BU_SELECT_LIMIT_MS: i64 = 30000;
pub const BU_CHOOSE_LIMIT_MS: i64 = 30000;

/// カードのバースト値（ペナルティ）。
pub fn burst_value(card: i64) -> i64 {
    if !(1..=104).contains(&card) {
        return 0;
    }
    if card == 55 {
        return 7;
    }
    if card % 11 == 0 {
        return 5;
    }
    if card % 10 == 0 {
        return 3;
    }
    if card % 5 == 0 {
        return 2;
    }
    1
}

/// 列のカード列のペナルティ合計。
pub fn burst_row_penalty(row: &[i64]) -> i64 {
    row.iter().map(|c| burst_value(*c)).sum()
}

/// カードを置くべき列を返す。「末尾が自分より小さい列の中で末尾が最大の列」の添字。無い場合は None。
pub fn burst_target_row(rows: &[Vec<i64>], card: i64) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut best_last = i64::MIN;
    for (i, row) in rows.iter().enumerate() {
        if row.is_empty() {
            continue;
        }
        let last = row[row.len() - 1];
        if last < card && last > best_last {
            best_last = last;
            best = Some(i);
        }
    }
    best
}

/// 強制引き取りの自動選択: ペナルティ最小（同点なら枚数少→末尾小）の列。
pub fn burst_auto_row(rows: &[Vec<i64>]) -> usize {
    let mut best = 0usize;
    for i in 1..rows.len() {
        let p = burst_row_penalty(&rows[i]);
        let bp = burst_row_penalty(&rows[best]);
        let last_i = rows[i].last().copied().unwrap_or(0);
        let last_best = rows[best].last().copied().unwrap_or(0);
        if p < bp
            || (p == bp && rows[i].len() < rows[best].len())
            || (p == bp && rows[i].len() == rows[best].len() && last_i < last_best)
        {
            best = i;
        }
    }
    best
}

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

fn hand_of(state: &Value, seat: i64) -> Vec<i64> {
    state["hands"]
        .get(seat.to_string())
        .and_then(|h| h.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default()
}

fn rows_of(state: &Value) -> Vec<Vec<i64>> {
    state["rows"]
        .as_array()
        .map(|rs| {
            rs.iter()
                .map(|r| {
                    r.as_array()
                        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default()
}

fn record_of(state: &Value, key: &str, seat: i64) -> i64 {
    state[key]
        .get(seat.to_string())
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
}

fn plays_of(state: &Value) -> Vec<Value> {
    state["plays"].as_array().cloned().unwrap_or_default()
}

fn queue_of(state: &Value) -> Vec<Value> {
    state["queue"].as_array().cloned().unwrap_or_default()
}

/// 指定の列を引き取って pending カードを置く。
fn take_row_and_place(draft: &mut Value, seat: i64, card: i64, row_idx: usize, forced: bool) {
    let rows = rows_of(draft);
    let took = rows.get(row_idx).cloned().unwrap_or_default();
    let penalty = burst_row_penalty(&took);
    let cur_penalty = record_of(draft, "penalties", seat);
    draft["penalties"][seat.to_string()] = json!(cur_penalty + penalty);
    let cur_taken = record_of(draft, "takenCounts", seat);
    draft["takenCounts"][seat.to_string()] = json!(cur_taken + took.len() as i64);
    draft["rows"][row_idx] = json!([card]);
    draft["currentSteps"].as_array_mut().unwrap().push(json!({
        "seat": seat,
        "card": card,
        "row": row_idx as i64,
        "took": took,
        "tookPenalty": penalty,
        "forced": forced,
    }));
}

/// 次の処理対象を進める。
fn process_queue(draft: &mut Value, now: i64) {
    loop {
        let queue = queue_of(draft);
        if queue.is_empty() {
            break;
        }
        let play = queue[0].clone();
        let play_seat = play["seat"].as_i64().unwrap_or(-1);
        let play_card = play["card"].as_i64().unwrap_or(0);
        // 退出済みの人のカードは処理せず捨てる。
        if left_seats(draft).contains(&play_seat) {
            draft["queue"].as_array_mut().unwrap().remove(0);
            continue;
        }
        let rows = rows_of(draft);
        let Some(target) = burst_target_row(&rows, play_card) else {
            // 列の選択が必要。ここで停止して本人の入力を待つ。
            draft["queue"].as_array_mut().unwrap().remove(0);
            draft["pending"] = json!({ "seat": play_seat, "card": play_card });
            draft["phase"] = json!("choosing");
            draft["chooseEndsAt"] = json!(now + BU_CHOOSE_LIMIT_MS);
            return;
        };
        draft["queue"].as_array_mut().unwrap().remove(0);
        if rows[target].len() >= BU_MAX_IN_ROW {
            take_row_and_place(draft, play_seat, play_card, target, false);
        } else {
            draft["rows"][target]
                .as_array_mut()
                .unwrap()
                .push(json!(play_card));
            draft["currentSteps"].as_array_mut().unwrap().push(json!({
                "seat": play_seat,
                "card": play_card,
                "row": target as i64,
                "took": [],
                "tookPenalty": 0,
                "forced": false,
            }));
        }
    }
    finish_resolve(draft, now);
}

/// 1ラウンドの処理を終え、次ラウンドへ進めるか終了する。
fn finish_resolve(draft: &mut Value, now: i64) {
    draft["pending"] = Value::Null;
    draft["chooseEndsAt"] = Value::Null;
    let round = draft["round"].as_i64().unwrap_or(0);
    let steps = draft["currentSteps"].clone();
    draft["history"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "round": round, "steps": steps }));
    draft["currentSteps"] = json!([]);
    draft["plays"] = json!([]);
    let next_round = round + 1;
    draft["round"] = json!(next_round);
    let total = draft["totalRounds"].as_i64().unwrap_or(BU_HAND_SIZE as i64);
    if next_round >= total || active_seats(draft).len() < 2 {
        draft["phase"] = json!("finished");
        draft["roundEndsAt"] = Value::Null;
        return;
    }
    draft["phase"] = json!("selecting");
    draft["roundEndsAt"] = json!(now + BU_SELECT_LIMIT_MS);
}

/// 提出を締め切り、開示して処理キューを回す。
fn close_round(draft: &mut Value, now: i64) {
    // 未提出の生存者は一番小さい手札を自動提出する。
    for seat in active_seats(draft) {
        let already = plays_of(draft)
            .iter()
            .any(|p| p["seat"].as_i64() == Some(seat));
        if !already {
            let hand = hand_of(draft, seat);
            if !hand.is_empty() {
                draft["plays"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({ "seat": seat, "card": hand[0] }));
            }
        }
    }
    // 手札から提出カードを取り除く。
    for p in plays_of(draft) {
        let pseat = p["seat"].as_i64().unwrap_or(-1);
        let pcard = p["card"].as_i64().unwrap_or(0);
        let hand = hand_of(draft, pseat);
        let filtered: Vec<i64> = hand.into_iter().filter(|c| *c != pcard).collect();
        draft["hands"][pseat.to_string()] = json!(filtered);
    }
    let mut queue = plays_of(draft);
    queue.sort_by(|a, b| a["card"].as_i64().cmp(&b["card"].as_i64()));
    draft["queue"] = json!(queue);
    draft["roundEndsAt"] = Value::Null;
    draft["phase"] = json!("selecting");
    process_queue(draft, now);
}

/// 全員（脱落を除く）が提出済みなら即締切する。
fn close_if_all_played(draft: &mut Value, now: i64) {
    if draft["phase"].as_str() != Some("selecting")
        || !queue_of(draft).is_empty()
        || !draft["pending"].is_null()
    {
        return;
    }
    let active = active_seats(draft);
    if active.is_empty() {
        return;
    }
    let plays = plays_of(draft);
    if active
        .iter()
        .all(|s| plays.iter().any(|p| p["seat"].as_i64() == Some(*s)))
    {
        close_round(draft, now);
    }
}

impl OnlineGame for Burst {
    fn id(&self) -> &'static str {
        "burst"
    }
    fn title(&self) -> &'static str {
        "バースト"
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
            return Err("バーストは2〜8人で遊ぶゲームです".to_string());
        }
        let mut sorted: Vec<SeatInfo> = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut deck: Vec<i64> = (1..=104).collect();
        let mut i = deck.len();
        while i > 1 {
            i -= 1;
            let j = (rng() * (i + 1) as f64).floor() as usize;
            deck.swap(i, j);
        }
        let mut hands = Map::new();
        let mut penalties = Map::new();
        let mut taken_counts = Map::new();
        for p in &sorted {
            let mut hand: Vec<i64> = deck.drain(0..BU_HAND_SIZE).collect();
            hand.sort_unstable();
            hands.insert(p.seat.to_string(), json!(hand));
            penalties.insert(p.seat.to_string(), json!(0));
            taken_counts.insert(p.seat.to_string(), json!(0));
        }
        let mut rows: Vec<Value> = Vec::new();
        for _ in 0..BU_ROW_COUNT {
            let card = deck.drain(0..1).next().unwrap_or(0);
            rows.push(json!([card]));
        }
        Ok(json!({
            "players": serde_json::to_value(&sorted).unwrap(),
            "leftSeats": [],
            "round": 0,
            "totalRounds": BU_HAND_SIZE as i64,
            "phase": "selecting",
            "roundEndsAt": now_ms() + BU_SELECT_LIMIT_MS,
            "hands": hands,
            "rows": rows,
            "penalties": penalties,
            "takenCounts": taken_counts,
            "plays": [],
            "queue": [],
            "pending": null,
            "chooseEndsAt": null,
            "history": [],
            "currentSteps": [],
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
        if left_seats(state).contains(&seat) {
            return Err("退出したプレイヤーは操作できません".to_string());
        }
        match action["type"].as_str() {
            Some("play") => {
                if state["phase"].as_str() != Some("selecting") || !state["pending"].is_null() {
                    return Err("今はカードを出せません".to_string());
                }
                let Some(card) = action["card"].as_i64() else {
                    return Err("カードが不正です".to_string());
                };
                if !hand_of(state, seat).contains(&card) {
                    return Err("そのカードは手札にありません".to_string());
                }
                if plays_of(state)
                    .iter()
                    .any(|p| p["seat"].as_i64() == Some(seat))
                {
                    return Err("すでに出しています".to_string());
                }
                let now = now_ms();
                if let Some(ends) = state["roundEndsAt"].as_i64() {
                    if now > ends {
                        return Err("制限時間を過ぎています".to_string());
                    }
                }
                let mut draft = state.clone();
                draft["plays"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({ "seat": seat, "card": card }));
                close_if_all_played(&mut draft, now);
                Ok(draft)
            }
            Some("takeRow") => {
                if state["phase"].as_str() != Some("choosing") || state["pending"].is_null() {
                    return Err("今は列を選べません".to_string());
                }
                if state["pending"]["seat"].as_i64() != Some(seat) {
                    return Err("列を選ぶのはあなたの番ではありません".to_string());
                }
                let Some(row) = action["row"].as_i64() else {
                    return Err("列が不正です".to_string());
                };
                if row < 0 || row >= BU_ROW_COUNT as i64 {
                    return Err("列が不正です".to_string());
                }
                let now = now_ms();
                let mut draft = state.clone();
                let pending_seat = draft["pending"]["seat"].as_i64().unwrap_or(seat);
                let pending_card = draft["pending"]["card"].as_i64().unwrap_or(0);
                draft["pending"] = Value::Null;
                draft["chooseEndsAt"] = Value::Null;
                draft["phase"] = json!("selecting");
                take_row_and_place(&mut draft, pending_seat, pending_card, row as usize, true);
                process_queue(&mut draft, now);
                Ok(draft)
            }
            _ => Err("不明なアクションです".to_string()),
        }
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let finished = state["phase"].as_str() == Some("finished");
        let plays = plays_of(state);
        let queue = queue_of(state);
        let my_play = plays.iter().find(|p| p["seat"].as_i64() == Some(seat));
        let pending_seat = state["pending"]["seat"].as_i64();
        let total = state["totalRounds"].as_i64().unwrap_or(BU_HAND_SIZE as i64);
        let round = state["round"].as_i64().unwrap_or(0);
        let rows = rows_of(state);
        let view_rows: Vec<Value> = rows
            .iter()
            .map(|row| {
                json!({
                    "cards": row,
                    "last": row.last().copied(),
                    "count": row.len() as i64,
                    "penalty": burst_row_penalty(row),
                })
            })
            .collect();
        let view_players: Vec<Value> = state["players"]
            .as_array()
            .map(|ps| {
                ps.iter()
                    .map(|p| {
                        let pseat = p["seat"].as_i64().unwrap_or(0);
                        json!({
                            "seat": pseat,
                            "name": p["name"],
                            "penalty": record_of(state, "penalties", pseat),
                            "takenCount": record_of(state, "takenCounts", pseat),
                            "handCount": hand_of(state, pseat).len() as i64,
                            "left": left_seats(state).contains(&pseat),
                            "submitted": plays.iter().any(|pl| pl["seat"].as_i64() == Some(pseat)),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let standings: Value = if finished {
            let mut sorted: Vec<Value> = state["players"].as_array().cloned().unwrap_or_default();
            sorted.sort_by(|a, b| {
                record_of(state, "penalties", a["seat"].as_i64().unwrap_or(0)).cmp(&record_of(
                    state,
                    "penalties",
                    b["seat"].as_i64().unwrap_or(0),
                ))
            });
            let list: Vec<Value> = sorted
                .iter()
                .map(|p| {
                    let pseat = p["seat"].as_i64().unwrap_or(0);
                    let penalty = record_of(state, "penalties", pseat);
                    let rank = 1 + sorted
                        .iter()
                        .filter(|o| {
                            record_of(state, "penalties", o["seat"].as_i64().unwrap_or(0)) < penalty
                        })
                        .count() as i64;
                    json!({ "seat": pseat, "penalty": penalty, "rank": rank })
                })
                .collect();
            json!(list)
        } else {
            Value::Null
        };
        let current_steps = state["currentSteps"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let last_steps: Value = if !current_steps.is_empty() {
            json!(current_steps)
        } else {
            state["history"]
                .as_array()
                .and_then(|h| h.last())
                .map(|h| h["steps"].clone())
                .unwrap_or(json!([]))
        };
        json!({
            "phase": state["phase"],
            "round": round.min(total - 1),
            "totalRounds": total,
            "roundEndsAt": state["roundEndsAt"],
            "chooseEndsAt": state["chooseEndsAt"],
            "rows": view_rows,
            "you": {
                "seat": seat,
                "hand": hand_of(state, seat),
                "submitted": my_play.is_some()
                    || queue.iter().any(|p| p["seat"].as_i64() == Some(seat))
                    || pending_seat == Some(seat),
                "yourCard": my_play.map(|p| p["card"].clone()).unwrap_or(Value::Null),
                "left": left_seats(state).contains(&seat),
                "choosing": pending_seat == Some(seat),
                "pendingCard": if pending_seat == Some(seat) { state["pending"]["card"].clone() } else { Value::Null },
            },
            "players": view_players,
            "history": state["history"],
            "lastSteps": last_steps,
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "play" => {
                let card = obj.get("card")?.as_i64()?;
                if !(1..=104).contains(&card) {
                    return None;
                }
                Some(json!({ "type": "play", "card": card }))
            }
            "takeRow" => {
                let row = obj.get("row")?.as_i64()?;
                if row < 0 || row >= BU_ROW_COUNT as i64 {
                    return None;
                }
                Some(json!({ "type": "takeRow", "row": row }))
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
        if !player_exists(state, seat) {
            return Some(Err("プレイヤーが存在しません".to_string()));
        }
        if state["phase"].as_str() == Some("finished") || left_seats(state).contains(&seat) {
            return Some(Ok(state.clone()));
        }
        let mut draft = state.clone();
        draft["leftSeats"].as_array_mut().unwrap().push(json!(seat));
        draft["plays"] = json!(plays_of(&draft)
            .into_iter()
            .filter(|p| p["seat"].as_i64() != Some(seat))
            .collect::<Vec<Value>>());
        draft["queue"] = json!(queue_of(&draft)
            .into_iter()
            .filter(|p| p["seat"].as_i64() != Some(seat))
            .collect::<Vec<Value>>());
        let now = now_ms();
        if active_seats(&draft).len() < 2 {
            draft["phase"] = json!("finished");
            draft["pending"] = Value::Null;
            draft["roundEndsAt"] = Value::Null;
            draft["chooseEndsAt"] = Value::Null;
            return Some(Ok(draft));
        }
        // 選択待ち本人が退出したら自動選択で処理を続ける。
        if draft["pending"]["seat"].as_i64() == Some(seat) {
            let pending_card = draft["pending"]["card"].as_i64().unwrap_or(0);
            draft["pending"] = Value::Null;
            draft["chooseEndsAt"] = Value::Null;
            draft["phase"] = json!("selecting");
            let rows = rows_of(&draft);
            let auto = burst_auto_row(&rows);
            take_row_and_place(&mut draft, seat, pending_card, auto, true);
            process_queue(&mut draft, now);
            return Some(Ok(draft));
        }
        if draft["phase"].as_str() == Some("selecting")
            && queue_of(&draft).is_empty()
            && draft["pending"].is_null()
        {
            close_if_all_played(&mut draft, now);
        }
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        let phase = state["phase"].as_str().unwrap_or("");
        if phase == "selecting" && state["pending"].is_null() && queue_of(state).is_empty() {
            if let Some(ends) = state["roundEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    close_round(&mut draft, now);
                    return Some(draft);
                }
            }
        }
        if phase == "choosing" && !state["pending"].is_null() {
            if let Some(ends) = state["chooseEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    let pending_seat = draft["pending"]["seat"].as_i64().unwrap_or(0);
                    let pending_card = draft["pending"]["card"].as_i64().unwrap_or(0);
                    draft["pending"] = Value::Null;
                    draft["chooseEndsAt"] = Value::Null;
                    draft["phase"] = json!("selecting");
                    let rows = rows_of(&draft);
                    let auto = burst_auto_row(&rows);
                    take_row_and_place(&mut draft, pending_seat, pending_card, auto, true);
                    process_queue(&mut draft, now);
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

    /// 決定的な場・手札を持つ状態（テスト用に差し替え）。
    fn state_with(rows: Vec<Vec<i64>>, hands: Vec<Vec<i64>>) -> Value {
        let mut rng = zero_rng();
        let mut state = BURST
            .create_state(&players(hands.len()), &Value::Null, &mut rng)
            .unwrap();
        state["rows"] = json!(rows);
        let mut map = Map::new();
        for (i, h) in hands.iter().enumerate() {
            map.insert(i.to_string(), json!(h));
        }
        state["hands"] = Value::Object(map);
        state["roundEndsAt"] = json!(now_ms() + 60000);
        state
    }

    #[test]
    fn burst_values() {
        assert_eq!(burst_value(55), 7);
        assert_eq!(burst_value(11), 5);
        assert_eq!(burst_value(22), 5);
        assert_eq!(burst_value(100), 3);
        assert_eq!(burst_value(10), 3);
        assert_eq!(burst_value(5), 2);
        assert_eq!(burst_value(15), 2);
        assert_eq!(burst_value(7), 1);
        assert_eq!(burst_value(0), 0);
        assert_eq!(burst_value(105), 0);
    }

    #[test]
    fn target_row_rule() {
        let rows = vec![vec![10], vec![30], vec![50], vec![90]];
        assert_eq!(burst_target_row(&rows, 40), Some(1));
        assert_eq!(burst_target_row(&rows, 95), Some(3));
        assert_eq!(burst_target_row(&rows, 5), None);
    }

    #[test]
    fn initial_state_shape() {
        let mut rng = zero_rng();
        let state = BURST
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("selecting"));
        assert_eq!(state["rows"].as_array().unwrap().len(), 4);
        for p in 0..3 {
            assert_eq!(hand_of(&state, p).len(), 10);
        }
        // カードの重複がないこと。
        let mut all: Vec<i64> = Vec::new();
        for p in 0..3 {
            all.extend(hand_of(&state, p));
        }
        for row in rows_of(&state) {
            all.extend(row);
        }
        let mut dedup = all.clone();
        dedup.sort_unstable();
        dedup.dedup();
        assert_eq!(all.len(), dedup.len());
    }

    #[test]
    fn round_resolves_in_ascending_order() {
        let mut rng = zero_rng();
        // 列の末尾: 10, 30, 50, 90。seat0 が 40、seat1 が 20 を出す。
        let state = state_with(
            vec![vec![10], vec![30], vec![50], vec![90]],
            vec![vec![40, 41], vec![20, 21]],
        );
        let s1 = BURST
            .apply_action(&state, 0, &json!({"type": "play", "card": 40}), &mut rng)
            .unwrap();
        assert_eq!(s1["phase"], json!("selecting"));
        let s2 = BURST
            .apply_action(&s1, 1, &json!({"type": "play", "card": 20}), &mut rng)
            .unwrap();
        // 20 は列0（末尾10）へ、40 は列1（末尾30）へ置かれ、ラウンドが進む。
        assert_eq!(s2["rows"], json!([[10, 20], [30, 40], [50], [90]]));
        assert_eq!(s2["round"], json!(1));
        assert_eq!(s2["history"][0]["steps"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn smallest_card_requires_row_choice() {
        let mut rng = zero_rng();
        let state = state_with(
            vec![vec![10], vec![30], vec![50], vec![90]],
            vec![vec![5, 41], vec![60, 61]],
        );
        let s1 = BURST
            .apply_action(&state, 0, &json!({"type": "play", "card": 5}), &mut rng)
            .unwrap();
        let s2 = BURST
            .apply_action(&s1, 1, &json!({"type": "play", "card": 60}), &mut rng)
            .unwrap();
        // 5 はどの列よりも小さいため選択待ちになる。
        assert_eq!(s2["phase"], json!("choosing"));
        assert_eq!(s2["pending"], json!({"seat": 0, "card": 5}));
        // 列0（[10]、ペナルティ3）を選んで引き取る。
        let s3 = BURST
            .apply_action(&s2, 0, &json!({"type": "takeRow", "row": 0}), &mut rng)
            .unwrap();
        assert_eq!(s3["rows"][0], json!([5]));
        assert_eq!(record_of(&s3, "penalties", 0), 3);
        // 残りの 60 は列2（末尾50）へ。
        assert_eq!(s3["rows"][2], json!([50, 60]));
        assert_eq!(s3["round"], json!(1));
    }

    #[test]
    fn sixth_card_takes_row() {
        let mut rng = zero_rng();
        let state = state_with(
            vec![vec![10, 11, 12, 13, 14], vec![30], vec![50], vec![90]],
            vec![vec![20, 41], vec![60, 61]],
        );
        let s1 = BURST
            .apply_action(&state, 0, &json!({"type": "play", "card": 20}), &mut rng)
            .unwrap();
        let s2 = BURST
            .apply_action(&s1, 1, &json!({"type": "play", "card": 60}), &mut rng)
            .unwrap();
        // 20 は5枚の列の6枚目になるため、列の5枚を引き取って先頭になる。
        assert_eq!(s2["rows"][0], json!([20]));
        // 10(3)+11(5)+12(1)+13(1)+14(1) = 11。
        assert_eq!(record_of(&s2, "penalties", 0), 11);
        assert_eq!(record_of(&s2, "takenCounts", 0), 5);
    }

    #[test]
    fn errors_match_original() {
        let mut rng = zero_rng();
        assert_eq!(
            BURST
                .create_state(&players(1), &Value::Null, &mut rng)
                .unwrap_err(),
            "バーストは2〜8人で遊ぶゲームです"
        );
        let state = state_with(
            vec![vec![10], vec![30], vec![50], vec![90]],
            vec![vec![40], vec![20]],
        );
        assert_eq!(
            BURST
                .apply_action(&state, 0, &json!({"type": "play", "card": 99}), &mut rng)
                .unwrap_err(),
            "そのカードは手札にありません"
        );
        assert_eq!(
            BURST
                .apply_action(&state, 0, &json!({"type": "takeRow", "row": 0}), &mut rng)
                .unwrap_err(),
            "今は列を選べません"
        );
        assert_eq!(
            BURST.parse_action(&json!({"type": "play", "card": 105})),
            None
        );
    }

    #[test]
    fn tick_timeout_auto_plays_smallest() {
        let rng = zero_rng();
        let state = state_with(
            vec![vec![10], vec![30], vec![50], vec![90]],
            vec![vec![40, 41], vec![20, 21]],
        );
        let ends = state["roundEndsAt"].as_i64().unwrap();
        let next = BURST.tick(&state, ends).unwrap();
        // 両者とも最小手札（40 と 20）が自動提出され処理される。
        assert_eq!(next["round"], json!(1));
        assert_eq!(next["rows"], json!([[10, 20], [30, 40], [50], [90]]));
        let _ = rng;
    }
}
