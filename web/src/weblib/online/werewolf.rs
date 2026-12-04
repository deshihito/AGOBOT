//! 人狼のルールモジュール。4〜8人、役職は人狼・占い師・狩人・村人。
//!
//! 原本: deshihito/BOT web/lib/online/games/werewolf.ts
//! フェーズ: night（役職者が対象を提出、全員揃うと解決）→ day（議論、
//! 全員 ready で投票へ。tick が制限時間でも進める）→ vote（同点は再投票1回、
//! 再同点は処刑なし）→ 次の夜。役職は viewFor で本人と人狼仲間にだけ開示する。
//! 状態: { players, roles, alive, dayCount, phase, night, divinations,
//!         readySeats, votes, revoteUsed, lastNightResult, lastExecution,
//!         winner, discussionSec, dayEndsAt, revealedRoles, deathCauses }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Werewolf;
pub static WEREWOLF: Werewolf = Werewolf;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn normalize_discussion_sec(value: &Value) -> Result<i64, String> {
    if value.is_null() {
        return Ok(120);
    }
    match value.as_i64() {
        Some(n) => Ok(n.clamp(30, 600)),
        None => match value.as_f64() {
            // 原本は Math.round してからクランプする。
            Some(f) if f.is_finite() => Ok((f.round() as i64).clamp(30, 600)),
            _ => Err("discussionSecは数値で指定してください".to_string()),
        },
    }
}

fn role_list_for(count: usize) -> Result<Vec<&'static str>, String> {
    match count {
        4 => Ok(vec!["wolf", "seer", "villager", "villager"]),
        5 => Ok(vec!["wolf", "seer", "hunter", "villager", "villager"]),
        6 => Ok(vec![
            "wolf", "wolf", "seer", "hunter", "villager", "villager",
        ]),
        7 => Ok(vec![
            "wolf", "wolf", "seer", "hunter", "villager", "villager", "villager",
        ]),
        8 => Ok(vec![
            "wolf", "wolf", "seer", "hunter", "villager", "villager", "villager", "villager",
        ]),
        _ => Err("人狼は4〜8人で遊ぶゲームです".to_string()),
    }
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

fn role_of(state: &Value, seat: i64) -> String {
    state["roles"][seat.to_string()]
        .as_str()
        .unwrap_or("")
        .to_string()
}

fn alive_at(state: &Value, seat: i64) -> bool {
    state["alive"]
        .as_array()
        .and_then(|a| a.get(seat as usize))
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

fn alive_seats(state: &Value) -> Vec<i64> {
    player_seats(state)
        .into_iter()
        .filter(|s| alive_at(state, *s))
        .collect()
}

fn compute_winner(state: &Value) -> Option<&'static str> {
    let mut wolves = 0;
    let mut others = 0;
    for seat in player_seats(state) {
        if !alive_at(state, seat) {
            continue;
        }
        if role_of(state, seat) == "wolf" {
            wolves += 1;
        } else {
            others += 1;
        }
    }
    if wolves == 0 {
        Some("village")
    } else if wolves >= others {
        Some("wolf")
    } else {
        None
    }
}

fn finish_if_winner(draft: &mut Value) -> bool {
    let winner = match compute_winner(draft) {
        Some(w) => w,
        None => return false,
    };
    draft["winner"] = json!(winner);
    draft["phase"] = json!("finished");
    draft["dayEndsAt"] = Value::Null;
    let mut revealed = Map::new();
    for seat in player_seats(draft) {
        revealed.insert(seat.to_string(), json!(role_of(draft, seat)));
    }
    // 原本は既存の revealedRoles に全員分を上書き代入する（キーは同じ）。
    draft["revealedRoles"] = Value::Object(revealed);
    true
}

fn empty_night() -> Value {
    json!({ "wolfVotes": [], "seerTarget": null, "hunterTarget": null })
}

fn kill(draft: &mut Value, seat: i64, cause: &str) {
    if let Some(alive) = draft["alive"].as_array_mut() {
        if let Some(a) = alive.get_mut(seat as usize) {
            *a = json!(false);
        }
    }
    let role = role_of(draft, seat);
    if let Some(obj) = draft["revealedRoles"].as_object_mut() {
        obj.insert(seat.to_string(), json!(role));
    }
    if let Some(obj) = draft["deathCauses"].as_object_mut() {
        obj.insert(seat.to_string(), json!(cause));
    }
}

fn night_all_submitted(state: &Value) -> bool {
    for seat in player_seats(state) {
        if !alive_at(state, seat) {
            continue;
        }
        match role_of(state, seat).as_str() {
            "wolf" => {
                let submitted = state["night"]["wolfVotes"]
                    .as_array()
                    .map(|vs| vs.iter().any(|v| v["seat"].as_i64() == Some(seat)))
                    .unwrap_or(false);
                if !submitted {
                    return false;
                }
            }
            "seer" => {
                if state["night"]["seerTarget"].is_null() {
                    return false;
                }
            }
            "hunter" if state["night"]["hunterTarget"].is_null() => {
                return false;
            }
            _ => {}
        }
    }
    true
}

/// (target, count, firstIndex) の集計から最頻対象を選ぶ（同数は最初の投票優先）。
fn decide_target(votes: &[Value]) -> Option<i64> {
    if votes.is_empty() {
        return None;
    }
    let mut counts: Vec<(i64, i64, usize)> = Vec::new(); // target, count, firstIndex
    for (i, v) in votes.iter().enumerate() {
        let target = v["target"].as_i64().unwrap_or(0);
        if let Some(e) = counts.iter_mut().find(|e| e.0 == target) {
            e.1 += 1;
        } else {
            counts.push((target, 1, i));
        }
    }
    let mut best: Option<(i64, i64, usize)> = None;
    for e in &counts {
        match best {
            None => best = Some(*e),
            Some(b) => {
                if e.1 > b.1 || (e.1 == b.1 && e.2 < b.2) {
                    best = Some(*e);
                }
            }
        }
    }
    best.map(|b| b.0)
}

fn resolve_night(draft: &mut Value) {
    let wolf_votes = draft["night"]["wolfVotes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let wolf_target = decide_target(&wolf_votes);
    let hunter_target = draft["night"]["hunterTarget"].as_i64();
    let mut dead_seat: Option<i64> = None;
    if let Some(t) = wolf_target {
        if Some(t) != hunter_target && alive_at(draft, t) {
            kill(draft, t, "attack");
            dead_seat = Some(t);
        }
    }
    draft["lastNightResult"] = json!({ "deadSeat": dead_seat });
    draft["night"] = empty_night();
    draft["readySeats"] = json!([]);
    draft["votes"] = json!([]);
    draft["revoteUsed"] = json!(false);
    draft["dayEndsAt"] = Value::Null;
    if finish_if_winner(draft) {
        return;
    }
    draft["phase"] = json!("day");
    let sec = draft["discussionSec"].as_i64().unwrap_or(120);
    draft["dayEndsAt"] = json!(now_ms() + sec * 1000);
}

fn enter_vote(draft: &mut Value) {
    draft["phase"] = json!("vote");
    draft["votes"] = json!([]);
    draft["revoteUsed"] = json!(false);
    draft["dayEndsAt"] = Value::Null;
}

fn resolve_vote(draft: &mut Value) {
    let votes = draft["votes"].as_array().cloned().unwrap_or_default();
    let mut counts: Vec<(i64, i64, usize)> = Vec::new();
    for (i, v) in votes.iter().enumerate() {
        let target = v["target"].as_i64().unwrap_or(0);
        if let Some(e) = counts.iter_mut().find(|e| e.0 == target) {
            e.1 += 1;
        } else {
            counts.push((target, 1, i));
        }
    }
    let max = counts.iter().map(|e| e.1).max().unwrap_or(0);
    let mut tops: Vec<&(i64, i64, usize)> = counts.iter().filter(|e| e.1 == max).collect();
    tops.sort_by_key(|e| e.2);

    if tops.len() > 1 {
        if !draft["revoteUsed"].as_bool().unwrap_or(false) {
            draft["revoteUsed"] = json!(true);
            draft["votes"] = json!([]);
            return;
        }
        draft["lastExecution"] = json!({ "deadSeat": null, "tied": true });
    } else if tops.len() == 1 {
        let target = tops[0].0;
        if alive_at(draft, target) {
            kill(draft, target, "execute");
        }
        draft["lastExecution"] = json!({ "deadSeat": target, "tied": false });
    } else {
        draft["lastExecution"] = json!({ "deadSeat": null, "tied": false });
    }

    draft["votes"] = json!([]);
    if finish_if_winner(draft) {
        return;
    }
    draft["phase"] = json!("night");
    let day = draft["dayCount"].as_i64().unwrap_or(1);
    draft["dayCount"] = json!(day + 1);
    draft["night"] = empty_night();
    draft["readySeats"] = json!([]);
    draft["revoteUsed"] = json!(false);
    draft["dayEndsAt"] = Value::Null;
}

fn assert_valid_target(state: &Value, seat: i64, target: &Value) -> Result<i64, String> {
    let t = match target.as_i64() {
        Some(t) if player_exists(state, t) => t,
        _ => return Err("対象が不正です".to_string()),
    };
    if t == seat {
        return Err("自分は選べません".to_string());
    }
    if !alive_at(state, t) {
        return Err("死亡しているプレイヤーは選べません".to_string());
    }
    Ok(t)
}

impl OnlineGame for Werewolf {
    fn id(&self) -> &'static str {
        "werewolf"
    }
    fn title(&self) -> &'static str {
        "人狼"
    }
    fn min_players(&self) -> usize {
        4
    }
    fn max_players(&self) -> usize {
        8
    }
    fn cpu_supported(&self) -> bool {
        false
    }
    fn chat_enabled(&self) -> bool {
        false
    }

    fn create_state(
        &self,
        players: &[SeatInfo],
        options: &Value,
        rng: Rng,
    ) -> Result<Value, String> {
        if players.len() < 4 || players.len() > 8 {
            return Err("人狼は4〜8人で遊ぶゲームです".to_string());
        }
        let discussion_sec = normalize_discussion_sec(&options["discussionSec"])?;
        let mut sorted = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut deck = role_list_for(sorted.len())?;
        for i in (1..deck.len()).rev() {
            let j = (rng() * (i + 1) as f64).floor() as usize;
            deck.swap(i, j);
        }
        let mut roles = Map::new();
        for (p, role) in sorted.iter().zip(deck.iter()) {
            roles.insert(p.seat.to_string(), json!(role));
        }
        Ok(json!({
            "players": sorted.iter().map(|p| json!({ "seat": p.seat, "name": p.name })).collect::<Vec<_>>(),
            "roles": roles,
            "alive": vec![json!(true); sorted.len()],
            "dayCount": 1,
            "phase": "night",
            "night": empty_night(),
            "divinations": {},
            "readySeats": [],
            "votes": [],
            "revoteUsed": false,
            "lastNightResult": null,
            "lastExecution": null,
            "winner": null,
            "discussionSec": discussion_sec,
            "dayEndsAt": null,
            "revealedRoles": {},
            "deathCauses": {},
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if !action.is_object() || action["type"].as_str().is_none() {
            return Err("不明なアクションです".to_string());
        }
        if !player_exists(state, seat) {
            return Err("プレイヤーが存在しません".to_string());
        }
        if state["phase"].as_str() == Some("finished") {
            return Err("ゲームは終了しています".to_string());
        }
        let mut draft = state.clone();
        match action["type"].as_str().unwrap() {
            "nightAction" => {
                if draft["phase"].as_str() != Some("night") {
                    return Err("今は夜ではありません".to_string());
                }
                if !alive_at(&draft, seat) {
                    return Err("死亡しているプレイヤーは行動できません".to_string());
                }
                let role = role_of(&draft, seat);
                if role == "villager" {
                    return Err("村人は夜に行動できません".to_string());
                }
                let target = assert_valid_target(&draft, seat, &action["target"])?;
                match role.as_str() {
                    "wolf" => {
                        if role_of(&draft, target) == "wolf" {
                            return Err("人狼は人狼を襲撃できません".to_string());
                        }
                        let submitted = draft["night"]["wolfVotes"]
                            .as_array()
                            .map(|vs| vs.iter().any(|v| v["seat"].as_i64() == Some(seat)))
                            .unwrap_or(false);
                        if submitted {
                            return Err("すでに提出しています".to_string());
                        }
                        if let Some(vs) = draft["night"]["wolfVotes"].as_array_mut() {
                            vs.push(json!({ "seat": seat, "target": target }));
                        }
                    }
                    "seer" => {
                        if !draft["night"]["seerTarget"].is_null() {
                            return Err("すでに提出しています".to_string());
                        }
                        draft["night"]["seerTarget"] = json!(target);
                        let is_wolf = role_of(&draft, target) == "wolf";
                        let day = draft["dayCount"].as_i64().unwrap_or(1);
                        if let Some(obj) = draft["divinations"].as_object_mut() {
                            let entry = obj.entry(seat.to_string()).or_insert_with(|| json!([]));
                            if let Some(list) = entry.as_array_mut() {
                                list.push(json!({
                                    "day": day,
                                    "target": target,
                                    "isWolf": is_wolf,
                                }));
                            }
                        }
                    }
                    "hunter" => {
                        if !draft["night"]["hunterTarget"].is_null() {
                            return Err("すでに提出しています".to_string());
                        }
                        draft["night"]["hunterTarget"] = json!(target);
                    }
                    _ => {}
                }
                if night_all_submitted(&draft) {
                    resolve_night(&mut draft);
                }
                Ok(draft)
            }
            "ready" => {
                if draft["phase"].as_str() != Some("day") {
                    return Err("今は昼ではありません".to_string());
                }
                if !alive_at(&draft, seat) {
                    return Err("死亡しているプレイヤーは行動できません".to_string());
                }
                let ready = draft["readySeats"]
                    .as_array()
                    .map(|rs| rs.iter().filter_map(|r| r.as_i64()).collect::<Vec<_>>())
                    .unwrap_or_default();
                if ready.contains(&seat) {
                    return Err("すでに進行の意思表示をしています".to_string());
                }
                if let Some(rs) = draft["readySeats"].as_array_mut() {
                    rs.push(json!(seat));
                }
                let ready_now = draft["readySeats"]
                    .as_array()
                    .map(|rs| rs.iter().filter_map(|r| r.as_i64()).collect::<Vec<_>>())
                    .unwrap_or_default();
                if alive_seats(&draft).iter().all(|s| ready_now.contains(s)) {
                    enter_vote(&mut draft);
                }
                Ok(draft)
            }
            "vote" => {
                if draft["phase"].as_str() != Some("vote") {
                    return Err("今は投票フェーズではありません".to_string());
                }
                if !alive_at(&draft, seat) {
                    return Err("死亡しているプレイヤーは行動できません".to_string());
                }
                let target = assert_valid_target(&draft, seat, &action["target"])?;
                let voted = draft["votes"]
                    .as_array()
                    .map(|vs| vs.iter().any(|v| v["seat"].as_i64() == Some(seat)))
                    .unwrap_or(false);
                if voted {
                    return Err("すでに投票しています".to_string());
                }
                if let Some(vs) = draft["votes"].as_array_mut() {
                    vs.push(json!({ "seat": seat, "target": target }));
                }
                let votes_now = draft["votes"].as_array().cloned().unwrap_or_default();
                if alive_seats(&draft)
                    .iter()
                    .all(|s| votes_now.iter().any(|v| v["seat"].as_i64() == Some(*s)))
                {
                    resolve_vote(&mut draft);
                }
                Ok(draft)
            }
            _ => Err("不明なアクションです".to_string()),
        }
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        // 原本は存在しない seat で throw するが、trait は Value を返すため
        // その場合は役職なしの形だけのビューを返す（呼び出し側は正規 seat のみ渡す）。
        let my_role = role_of(state, seat);
        let finished = state["phase"].as_str() == Some("finished");
        let players_view: Vec<Value> = player_seats(state)
            .iter()
            .map(|s| {
                let name = state["players"]
                    .as_array()
                    .and_then(|ps| ps.iter().find(|p| p["seat"].as_i64() == Some(*s)))
                    .map(|p| p["name"].clone())
                    .unwrap_or(Value::Null);
                let mut entry = json!({
                    "seat": s,
                    "name": name,
                    "alive": alive_at(state, *s),
                });
                let revealed = !state["revealedRoles"][s.to_string()].is_null();
                if finished || revealed {
                    entry["role"] = json!(role_of(state, *s));
                }
                if !alive_at(state, *s) && !state["deathCauses"][s.to_string()].is_null() {
                    entry["deathCause"] = state["deathCauses"][s.to_string()].clone();
                }
                entry
            })
            .collect();
        let night_submitted = match my_role.as_str() {
            "wolf" => state["night"]["wolfVotes"]
                .as_array()
                .map(|vs| vs.iter().any(|v| v["seat"].as_i64() == Some(seat)))
                .unwrap_or(false),
            "seer" => !state["night"]["seerTarget"].is_null(),
            "hunter" => !state["night"]["hunterTarget"].is_null(),
            _ => false,
        };
        let mut view = json!({
            "phase": state["phase"],
            "dayCount": state["dayCount"],
            "you": { "role": my_role, "alive": alive_at(state, seat) },
            "players": players_view,
            "night": {
                "submitted": night_submitted,
                "seerResults": if my_role == "seer" {
                    let d = state["divinations"][seat.to_string()].clone();
                    if d.is_null() { json!([]) } else { d }
                } else {
                    json!([])
                },
            },
            "day": {
                "endsAt": state["dayEndsAt"],
                "readySeats": state["readySeats"],
                "readyCount": state["readySeats"].as_array().map(|r| r.len() as i64).unwrap_or(0),
                "aliveCount": alive_seats(state).len() as i64,
            },
            "vote": {
                "submitted": state["votes"].as_array().map(|vs| vs.iter().any(|v| v["seat"].as_i64() == Some(seat))).unwrap_or(false),
                "votedCount": state["votes"].as_array().map(|v| v.len() as i64).unwrap_or(0),
                "aliveCount": alive_seats(state).len() as i64,
                "revote": state["revoteUsed"],
            },
            "lastNightResult": state["lastNightResult"],
            "lastExecution": state["lastExecution"],
            "winner": state["winner"],
            "discussionSec": state["discussionSec"],
        });
        if my_role == "wolf" {
            let wolves: Vec<i64> = player_seats(state)
                .into_iter()
                .filter(|s| role_of(state, *s) == "wolf")
                .collect();
            view["wolves"] = json!(wolves);
        }
        view
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "nightAction" => {
                let target = obj.get("target")?.as_i64()?;
                if target < 0 {
                    return None;
                }
                Some(json!({ "type": "nightAction", "target": target }))
            }
            "ready" => Some(json!({ "type": "ready" })),
            "vote" => {
                let target = obj.get("target")?.as_i64()?;
                if target < 0 {
                    return None;
                }
                Some(json!({ "type": "vote", "target": target }))
            }
            _ => None,
        }
    }

    fn parse_options(&self, raw: &Value) -> Option<Result<Value, String>> {
        if !raw.is_object() {
            return Some(Err("オプションが不正です".to_string()));
        }
        Some(
            normalize_discussion_sec(&raw["discussionSec"])
                .map(|sec| json!({ "discussionSec": sec })),
        )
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
        if state["phase"].as_str() == Some("finished") || !alive_at(state, seat) {
            return Some(Ok(state.clone()));
        }
        let mut draft = state.clone();
        let role = role_of(&draft, seat);
        kill(&mut draft, seat, "left");
        if let Some(rs) = draft["readySeats"].as_array_mut() {
            rs.retain(|s| s.as_i64() != Some(seat));
        }
        if let Some(vs) = draft["night"]["wolfVotes"].as_array_mut() {
            vs.retain(|v| v["seat"].as_i64() != Some(seat) && v["target"].as_i64() != Some(seat));
        }
        if role == "seer" {
            draft["night"]["seerTarget"] = Value::Null;
        }
        if role == "hunter" {
            draft["night"]["hunterTarget"] = Value::Null;
        }
        if draft["night"]["hunterTarget"].as_i64() == Some(seat) {
            draft["night"]["hunterTarget"] = Value::Null;
        }
        if let Some(vs) = draft["votes"].as_array_mut() {
            vs.retain(|v| v["seat"].as_i64() != Some(seat) && v["target"].as_i64() != Some(seat));
        }
        if finish_if_winner(&mut draft) {
            return Some(Ok(draft));
        }
        match draft["phase"].as_str().unwrap_or("") {
            "night" => {
                let has_wolf_votes = draft["night"]["wolfVotes"]
                    .as_array()
                    .map(|v| !v.is_empty())
                    .unwrap_or(false);
                if night_all_submitted(&draft) && has_wolf_votes {
                    resolve_night(&mut draft);
                }
            }
            "day" => {
                let alive = alive_seats(&draft);
                let ready = draft["readySeats"]
                    .as_array()
                    .map(|rs| rs.iter().filter_map(|r| r.as_i64()).collect::<Vec<_>>())
                    .unwrap_or_default();
                if !alive.is_empty() && alive.iter().all(|s| ready.contains(s)) {
                    enter_vote(&mut draft);
                }
            }
            "vote" => {
                let alive = alive_seats(&draft);
                let votes = draft["votes"].as_array().cloned().unwrap_or_default();
                if !alive.is_empty()
                    && alive
                        .iter()
                        .all(|s| votes.iter().any(|v| v["seat"].as_i64() == Some(*s)))
                {
                    resolve_vote(&mut draft);
                }
            }
            _ => {}
        }
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        if state["phase"].as_str() == Some("day") {
            if let Some(ends) = state["dayEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    enter_vote(&mut draft);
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

    /// rng=0 のシャッフルでは deck は左回転し、4人では
    /// seat0=seer, seat1=villager, seat2=villager, seat3=wolf になる。
    #[test]
    fn initial_roles_and_view_secrecy() {
        let mut rng = zero_rng();
        let state = WEREWOLF
            .create_state(&players(4), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("night"));
        assert_eq!(state["discussionSec"], json!(120));
        assert_eq!(role_of(&state, 0), "seer");
        assert_eq!(role_of(&state, 3), "wolf");
        // 村人視点: 他人の役職は見えず、wolves キーも無い。
        let view = WEREWOLF.view_for(&state, 1);
        assert_eq!(view["you"]["role"], json!("villager"));
        assert!(view.get("wolves").is_none());
        assert!(view["players"][3].get("role").is_none());
        // 人狼視点: wolves が付く。
        let wolf_view = WEREWOLF.view_for(&state, 3);
        assert_eq!(wolf_view["wolves"], json!([3]));
        assert_eq!(wolf_view["you"]["role"], json!("wolf"));
    }

    #[test]
    fn player_count_and_options() {
        let mut rng = zero_rng();
        assert_eq!(
            WEREWOLF
                .create_state(&players(3), &Value::Null, &mut rng)
                .unwrap_err(),
            "人狼は4〜8人で遊ぶゲームです"
        );
        let parsed = WEREWOLF
            .parse_options(&json!({ "discussionSec": 45 }))
            .unwrap()
            .unwrap();
        assert_eq!(parsed["discussionSec"], json!(45));
        // クランプ: 1000 -> 600、10 -> 30。
        let parsed = WEREWOLF
            .parse_options(&json!({ "discussionSec": 1000 }))
            .unwrap()
            .unwrap();
        assert_eq!(parsed["discussionSec"], json!(600));
        assert_eq!(
            WEREWOLF
                .parse_options(&json!({ "discussionSec": "x" }))
                .unwrap()
                .unwrap_err(),
            "discussionSecは数値で指定してください"
        );
        assert_eq!(
            WEREWOLF.parse_options(&json!([])).unwrap().unwrap_err(),
            "オプションが不正です"
        );
    }

    #[test]
    fn night_resolution_and_hunter_absent() {
        let mut rng = zero_rng();
        let mut state = WEREWOLF
            .create_state(&players(4), &Value::Null, &mut rng)
            .unwrap();
        // 村人は夜に行動できない。
        assert_eq!(
            WEREWOLF
                .apply_action(
                    &state,
                    1,
                    &json!({"type": "nightAction", "target": 2}),
                    &mut rng
                )
                .unwrap_err(),
            "村人は夜に行動できません"
        );
        // 自分は選べない。
        assert_eq!(
            WEREWOLF
                .apply_action(
                    &state,
                    3,
                    &json!({"type": "nightAction", "target": 3}),
                    &mut rng
                )
                .unwrap_err(),
            "自分は選べません"
        );
        // 占い師が seat1 を占う（村人なので isWolf=false）。
        state = WEREWOLF
            .apply_action(
                &state,
                0,
                &json!({"type": "nightAction", "target": 1}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("night")); // 人狼がまだ
        let seer_view = WEREWOLF.view_for(&state, 0);
        assert_eq!(seer_view["night"]["seerResults"][0]["isWolf"], json!(false));
        // 人狼が seat1 を襲撃 → 夜解決、seat1 死亡、昼へ。
        state = WEREWOLF
            .apply_action(
                &state,
                3,
                &json!({"type": "nightAction", "target": 1}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("day"));
        assert_eq!(state["lastNightResult"]["deadSeat"], json!(1));
        assert!(!alive_at(&state, 1));
        let view = WEREWOLF.view_for(&state, 0);
        assert_eq!(view["players"][1]["deathCause"], json!("attack"));
        assert_eq!(view["players"][1]["role"], json!("villager")); // 死亡で公開
    }

    #[test]
    fn vote_executes_and_wolf_wins() {
        let mut rng = zero_rng();
        let mut state = WEREWOLF
            .create_state(&players(4), &Value::Null, &mut rng)
            .unwrap();
        // 夜: 占い師→seat2、人狼→seat2 を襲撃（seat2死亡、残り wolf1 : 他2）。
        state = WEREWOLF
            .apply_action(
                &state,
                0,
                &json!({"type": "nightAction", "target": 2}),
                &mut rng,
            )
            .unwrap();
        state = WEREWOLF
            .apply_action(
                &state,
                3,
                &json!({"type": "nightAction", "target": 2}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("day"));
        // tick で投票へ進める。
        let ends = state["dayEndsAt"].as_i64().unwrap();
        state = WEREWOLF.tick(&state, ends).unwrap();
        assert_eq!(state["phase"], json!("vote"));
        // 生存者 0,1,3 が投票。0→3, 1→3, 3→0 で seat3（人狼）処刑 → 村勝利。
        state = WEREWOLF
            .apply_action(&state, 0, &json!({"type": "vote", "target": 3}), &mut rng)
            .unwrap();
        state = WEREWOLF
            .apply_action(&state, 1, &json!({"type": "vote", "target": 3}), &mut rng)
            .unwrap();
        state = WEREWOLF
            .apply_action(&state, 3, &json!({"type": "vote", "target": 0}), &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("finished"));
        assert_eq!(state["winner"], json!("village"));
        assert!(WEREWOLF.is_finished(&state));
        // 終了後は全役職公開。
        let view = WEREWOLF.view_for(&state, 1);
        assert_eq!(view["players"][3]["role"], json!("wolf"));
    }

    #[test]
    fn parse_action_validation() {
        assert_eq!(
            WEREWOLF.parse_action(&json!({"type": "vote", "target": 2})),
            Some(json!({"type": "vote", "target": 2}))
        );
        assert_eq!(
            WEREWOLF.parse_action(&json!({"type": "vote", "target": -1})),
            None
        );
        assert_eq!(
            WEREWOLF.parse_action(&json!({"type": "ready"})),
            Some(json!({"type": "ready"}))
        );
    }
}
