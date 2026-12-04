//! 原本 web/lib/worldbox/tournament.ts と casino-tournament.ts の
//! 純粋ロジック移植。状態は JSON 値で保持する（保存形式は原本と同一）。

use serde_json::{json, Value};

// ---------------------------------------------------------------- tournament.ts

pub const TOURNAMENT_FEE: i64 = 200;
pub const TOURNAMENT_MAX_ENTRANTS: usize = 8;
pub const TOURNAMENT_ENTRY_MS: i64 = 30 * 60 * 1000;
pub const TOURNAMENT_PRIZE_REASON: &str = "arena_tournament_prize";
pub const TOURNAMENT_REFUND_REASON: &str = "arena_tournament_refund";

pub fn tournament_fee_op_id(tournament_id: &str, discord_id: &str) -> String {
    format!("t-fee-{tournament_id}-{discord_id}")
}
pub fn tournament_prize_op_id(tournament_id: &str) -> String {
    format!("t-prize-{tournament_id}")
}
pub fn tournament_refund_op_id(tournament_id: &str, discord_id: &str) -> String {
    format!("t-refund-{tournament_id}-{discord_id}")
}

fn bracket_rounds(size: usize) -> usize {
    match size {
        2 => 1,
        4 => 2,
        _ => 3,
    }
}

fn bracket_size(entrants: usize) -> usize {
    if entrants <= 2 {
        2
    } else if entrants <= 4 {
        4
    } else {
        8
    }
}

fn bracket_order(size: usize) -> Vec<usize> {
    match size {
        2 => vec![0, 1],
        4 => vec![0, 3, 1, 2],
        _ => vec![0, 7, 3, 4, 1, 6, 2, 5],
    }
}

fn entrants_of(t: &Value) -> Vec<String> {
    t.get("entrants")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn matches_of(t: &Value) -> Vec<Value> {
    t.get("matches")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

fn propagate_winner(matches: &mut [Value], rounds: usize, m: &Value) {
    let winner = m
        .get("winner")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let Some(winner) = winner else { return };
    let round = m.get("round").and_then(|v| v.as_i64()).unwrap_or(0) as usize;
    if round >= rounds - 1 {
        return;
    }
    let index = m.get("index").and_then(|v| v.as_i64()).unwrap_or(0) as usize;
    for next in matches.iter_mut() {
        if next.get("round").and_then(|v| v.as_i64()) == Some((round + 1) as i64)
            && next.get("index").and_then(|v| v.as_i64()) == Some((index / 2) as i64)
        {
            if index.is_multiple_of(2) {
                next["a"] = json!(winner);
            } else {
                next["b"] = json!(winner);
            }
            return;
        }
    }
}

/// 原本 buildBracket。
pub fn build_bracket(entrants: &[String]) -> Vec<Value> {
    let size = bracket_size(entrants.len());
    let rounds = bracket_rounds(size);
    let order = bracket_order(size);
    let mut matches: Vec<Value> = Vec::new();
    for r in 0..rounds {
        let count = size >> (r + 1);
        for i in 0..count {
            matches.push(json!({
                "id": format!("m{r}-{i}"), "round": r, "index": i,
                "a": null, "b": null, "winner": null, "duelId": null, "state": "pending",
            }));
        }
    }
    for i in 0..size / 2 {
        let idx = matches
            .iter()
            .position(|m| {
                m.get("round").and_then(|v| v.as_i64()) == Some(0)
                    && m.get("index").and_then(|v| v.as_i64()) == Some(i as i64)
            })
            .unwrap();
        let a = if order[i * 2] < entrants.len() {
            Some(entrants[order[i * 2]].clone())
        } else {
            None
        };
        let b = if order[i * 2 + 1] < entrants.len() {
            Some(entrants[order[i * 2 + 1]].clone())
        } else {
            None
        };
        matches[idx]["a"] = json!(a);
        matches[idx]["b"] = json!(b);
        if let (Some(a), None) = (&a, &b) {
            matches[idx]["winner"] = json!(a);
            matches[idx]["state"] = json!("done");
            let m = matches[idx].clone();
            propagate_winner(&mut matches, rounds, &m);
        }
    }
    matches
}

/// 原本 advanceMatch。対象外は None。
pub fn advance_match(
    t: &Value,
    match_id: &str,
    winner_discord_id: &str,
    now: i64,
) -> Option<Value> {
    let matches = matches_of(t);
    let m = matches
        .iter()
        .find(|x| x.get("id").and_then(|v| v.as_str()) == Some(match_id))?;
    if m.get("state").and_then(|v| v.as_str()) == Some("done") {
        return None;
    }
    let a = m.get("a").and_then(|v| v.as_str());
    let b = m.get("b").and_then(|v| v.as_str());
    if a != Some(winner_discord_id) && b != Some(winner_discord_id) {
        return None;
    }
    let mut next_matches: Vec<Value> = matches
        .iter()
        .map(|x| {
            if x.get("id").and_then(|v| v.as_str()) == Some(match_id) {
                let mut y = x.clone();
                y["winner"] = json!(winner_discord_id);
                y["state"] = json!("done");
                y
            } else {
                x.clone()
            }
        })
        .collect();
    let rounds = bracket_rounds(bracket_size(entrants_of(t).len()));
    let done = next_matches
        .iter()
        .find(|x| x.get("id").and_then(|v| v.as_str()) == Some(match_id))?
        .clone();
    propagate_winner(&mut next_matches, rounds, &done);
    let mut out = t.clone();
    out["matches"] = json!(next_matches);
    let final_match = next_matches.iter().find(|x| {
        x.get("round").and_then(|v| v.as_i64()) == Some(rounds as i64 - 1)
            && x.get("index").and_then(|v| v.as_i64()) == Some(0)
    });
    if let Some(f) = final_match {
        if f.get("state").and_then(|v| v.as_str()) == Some("done") {
            if let Some(w) = f.get("winner").and_then(|v| v.as_str()) {
                out["champion"] = json!(w);
                out["status"] = json!("done");
                out["closedAt"] = json!(now);
            }
        }
    }
    Some(out)
}

/// 原本 readyMatches。
pub fn ready_matches(t: &Value) -> Vec<Value> {
    matches_of(t)
        .into_iter()
        .filter(|m| {
            m.get("state").and_then(|v| v.as_str()) == Some("pending")
                && m.get("a").map(|v| !v.is_null()).unwrap_or(false)
                && m.get("b").map(|v| !v.is_null()).unwrap_or(false)
                && m.get("duelId").map(|v| v.is_null()).unwrap_or(true)
        })
        .collect()
}

/// 原本 timeoutWinner。
pub fn timeout_winner(t: &Value, m: &Value) -> Option<String> {
    let a = m.get("a").and_then(|v| v.as_str()).map(|s| s.to_string());
    let b = m.get("b").and_then(|v| v.as_str()).map(|s| s.to_string());
    match (&a, &b) {
        (Some(_), Some(_)) => {
            let entrants = entrants_of(t);
            let ia = entrants.iter().position(|e| Some(e) == a.as_ref());
            let ib = entrants.iter().position(|e| Some(e) == b.as_ref());
            if ia <= ib {
                a
            } else {
                b
            }
        }
        _ => a.or(b),
    }
}

/// 原本 closeEntry。
pub fn close_entry(t: &Value, now: i64) -> Value {
    if t.get("status").and_then(|v| v.as_str()) != Some("entry") {
        return t.clone();
    }
    let entry_ends = t.get("entryEndsAt").and_then(|v| v.as_i64()).unwrap_or(0);
    let entrants = entrants_of(t);
    if now < entry_ends && entrants.len() < TOURNAMENT_MAX_ENTRANTS {
        return t.clone();
    }
    let mut out = t.clone();
    if entrants.len() < 2 {
        out["status"] = json!("done");
        out["closedAt"] = json!(now);
        return out;
    }
    out["status"] = json!("running");
    out["matches"] = json!(build_bracket(&entrants));
    out
}

/// 原本 parseTournament（検証を通らなければ None）。
pub fn parse_tournament(raw: Option<&Value>) -> Option<Value> {
    let r = raw?.as_object()?;
    let id = r.get("id")?.as_str()?;
    if !id.starts_with("t-") || id.len() <= 2 || !id[2..].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let status = r.get("status")?.as_str()?;
    if !["entry", "running", "done"].contains(&status) {
        return None;
    }
    if r.get("createdAt").and_then(|v| v.as_f64()).is_none()
        || r.get("entryEndsAt").and_then(|v| v.as_f64()).is_none()
    {
        return None;
    }
    let entrants = r.get("entrants")?.as_array()?;
    if entrants.iter().any(|e| !e.is_string()) {
        return None;
    }
    let matches = r.get("matches")?.as_array()?;
    for item in matches {
        let m = item.as_object()?;
        if m.get("id").and_then(|v| v.as_str()).is_none()
            || m.get("round").and_then(|v| v.as_f64()).is_none()
            || m.get("index").and_then(|v| v.as_f64()).is_none()
        {
            return None;
        }
        for key in ["a", "b", "winner", "duelId"] {
            let v = m.get(key)?;
            if !v.is_null() && !v.is_string() {
                return None;
            }
        }
        let state = m.get("state")?.as_str()?;
        if !["pending", "dueling", "done"].contains(&state) {
            return None;
        }
    }
    let champion = r.get("champion")?;
    if !champion.is_null() && !champion.is_string() {
        return None;
    }
    if !r.get("prizePaid")?.is_boolean() || !r.get("refundPaid")?.is_boolean() {
        return None;
    }
    let closed = r.get("closedAt")?;
    if !closed.is_null() && closed.as_f64().is_none() {
        return None;
    }
    Some(raw.cloned().unwrap())
}

/// 原本 publicTournamentView。
pub fn public_tournament_view(t: Option<&Value>, viewer_discord_id: &str) -> Value {
    let Some(t) = t else {
        return json!({
            "status": "none", "fee": TOURNAMENT_FEE, "maxEntrants": TOURNAMENT_MAX_ENTRANTS,
            "entrantCount": 0, "entryEndsAt": null, "prizePool": 0,
            "entered": false, "champion": null, "myMatch": null,
            "decidedMatches": 0, "totalMatches": 0,
        });
    };
    let entrants = entrants_of(t);
    let matches = matches_of(t);
    let mine: Vec<&Value> = matches
        .iter()
        .filter(|m| {
            m.get("a").and_then(|v| v.as_str()) == Some(viewer_discord_id)
                || m.get("b").and_then(|v| v.as_str()) == Some(viewer_discord_id)
        })
        .collect();
    let my_match = mine
        .iter()
        .max_by_key(|m| m.get("round").and_then(|v| v.as_i64()).unwrap_or(0));
    let champion = t.get("champion").and_then(|v| v.as_str());
    json!({
        "status": t.get("status").cloned().unwrap_or(Value::Null),
        "fee": TOURNAMENT_FEE,
        "maxEntrants": TOURNAMENT_MAX_ENTRANTS,
        "entrantCount": entrants.len(),
        "entryEndsAt": if t.get("status").and_then(|v| v.as_str()) == Some("entry") {
            t.get("entryEndsAt").cloned().unwrap_or(Value::Null)
        } else {
            Value::Null
        },
        "prizePool": entrants.len() as i64 * TOURNAMENT_FEE,
        "entered": entrants.iter().any(|e| e == viewer_discord_id),
        "champion": match champion {
            None => Value::Null,
            Some(c) if c == viewer_discord_id => json!("you"),
            Some(_) => json!("decided"),
        },
        "myMatch": match my_match {
            None => Value::Null,
            Some(m) => {
                let state = m.get("state").and_then(|v| v.as_str()).unwrap_or("");
                json!({
                    "round": m.get("round").cloned().unwrap_or(json!(0)),
                    "state": state,
                    "won": if state == "done" {
                        json!(m.get("winner").and_then(|v| v.as_str()) == Some(viewer_discord_id))
                    } else {
                        Value::Null
                    },
                })
            }
        },
        "decidedMatches": matches.iter().filter(|m| m.get("state").and_then(|v| v.as_str()) == Some("done")).count(),
        "totalMatches": matches.len(),
    })
}

// ---------------------------------------------------------------- casino-tournament.ts

pub const CASINO_TOURNAMENT_FEE: i64 = 200;
pub const CASINO_TOURNAMENT_MAX_ENTRANTS: usize = 16;
pub const CASINO_TOURNAMENT_ENTRY_MS: i64 = 30 * 60 * 1000;
pub const CASINO_TOURNAMENT_PLAY_MS: i64 = 60 * 60 * 1000;
pub const CASINO_TOURNAMENT_PRIZE_REASON: &str = "casino_tournament_prize";
pub const CASINO_TOURNAMENT_REFUND_REASON: &str = "casino_tournament_refund";
pub const CASINO_TOURNAMENT_SHARES: [f64; 3] = [0.5, 0.3, 0.2];

pub fn casino_tournament_fee_op_id(tournament_id: &str, discord_id: &str) -> String {
    format!("ct-fee-{tournament_id}-{discord_id}")
}
pub fn casino_tournament_prize_op_id(tournament_id: &str, rank: i64) -> String {
    format!("ct-prize-{tournament_id}-{rank}")
}
pub fn casino_tournament_refund_op_id(tournament_id: &str, discord_id: &str) -> String {
    format!("ct-refund-{tournament_id}-{discord_id}")
}

pub fn casino_net_of(t: &Value, discord_id: &str) -> i64 {
    let score = t
        .get("scores")
        .and_then(|s| s.get(discord_id))
        .cloned()
        .unwrap_or(json!({ "bet": 0, "payout": 0 }));
    score.get("payout").and_then(|v| v.as_i64()).unwrap_or(0)
        - score.get("bet").and_then(|v| v.as_i64()).unwrap_or(0)
}

/// 原本 casinoStandings。戻り値 (discordId, net, rank)。
pub fn casino_standings(t: &Value) -> Vec<(String, i64, i64)> {
    let entrants = entrants_of(t);
    let mut rows: Vec<(String, i64)> = entrants
        .iter()
        .map(|id| (id.clone(), casino_net_of(t, id)))
        .collect();
    rows.sort_by(|a, b| {
        b.1.cmp(&a.1).then_with(|| {
            let ia = entrants.iter().position(|e| e == &a.0).unwrap_or(0);
            let ib = entrants.iter().position(|e| e == &b.0).unwrap_or(0);
            ia.cmp(&ib)
        })
    });
    rows.into_iter()
        .enumerate()
        .map(|(i, (id, net))| (id, net, i as i64 + 1))
        .collect()
}

/// 原本 casinoPrizeSplit。戻り値 (rank, discordId, amount)。
pub fn casino_prize_split(t: &Value) -> Vec<(i64, String, i64)> {
    let pool = entrants_of(t).len() as i64 * CASINO_TOURNAMENT_FEE;
    casino_standings(t)
        .into_iter()
        .filter(|(_, net, _)| *net > 0)
        .take(CASINO_TOURNAMENT_SHARES.len())
        .map(|(id, _, rank)| {
            let share = CASINO_TOURNAMENT_SHARES[(rank - 1) as usize];
            (rank, id, (pool as f64 * share).floor() as i64)
        })
        .filter(|(_, _, amount)| *amount >= 1)
        .collect()
}

/// 原本 recordScore。
pub fn record_score(t: &Value, discord_id: &str, bet: i64, payout: i64) -> Value {
    if t.get("status").and_then(|v| v.as_str()) != Some("running") {
        return t.clone();
    }
    if !entrants_of(t).iter().any(|e| e == discord_id) {
        return t.clone();
    }
    let mut out = t.clone();
    let prev = out
        .get("scores")
        .and_then(|s| s.get(discord_id))
        .cloned()
        .unwrap_or(json!({ "bet": 0, "payout": 0 }));
    let next = json!({
        "bet": prev.get("bet").and_then(|v| v.as_i64()).unwrap_or(0) + bet,
        "payout": prev.get("payout").and_then(|v| v.as_i64()).unwrap_or(0) + payout,
    });
    if let Some(scores) = out.get_mut("scores").and_then(|s| s.as_object_mut()) {
        scores.insert(discord_id.to_string(), next);
    }
    out
}

/// 原本 closeCasinoEntry。
pub fn close_casino_entry(t: &Value, now: i64) -> Value {
    if t.get("status").and_then(|v| v.as_str()) != Some("entry") {
        return t.clone();
    }
    let entry_ends = t.get("entryEndsAt").and_then(|v| v.as_i64()).unwrap_or(0);
    let entrants = entrants_of(t);
    if now < entry_ends && entrants.len() < CASINO_TOURNAMENT_MAX_ENTRANTS {
        return t.clone();
    }
    let mut out = t.clone();
    if entrants.len() < 2 {
        out["status"] = json!("done");
        out["closedAt"] = json!(now);
        return out;
    }
    out["status"] = json!("running");
    out["playStartedAt"] = json!(now);
    out["playEndsAt"] = json!(now + CASINO_TOURNAMENT_PLAY_MS);
    out
}

/// 原本 closeCasinoPlay。
pub fn close_casino_play(t: &Value, now: i64) -> Value {
    if t.get("status").and_then(|v| v.as_str()) != Some("running") {
        return t.clone();
    }
    let play_ends = t.get("playEndsAt").and_then(|v| v.as_i64()).unwrap_or(0);
    if now < play_ends {
        return t.clone();
    }
    let mut out = t.clone();
    out["status"] = json!("done");
    out["closedAt"] = json!(now);
    out
}

/// 原本 parseCasinoTournament。
pub fn parse_casino_tournament(raw: Option<&Value>) -> Option<Value> {
    let r = raw?.as_object()?;
    let id = r.get("id")?.as_str()?;
    if !id.starts_with("ct-") || id.len() <= 3 || !id[3..].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let status = r.get("status")?.as_str()?;
    if !["entry", "running", "done"].contains(&status) {
        return None;
    }
    for key in ["createdAt", "entryEndsAt", "playEndsAt"] {
        r.get(key).and_then(|v| v.as_f64())?;
    }
    let entrants = r.get("entrants")?.as_array()?;
    if entrants.iter().any(|e| !e.is_string()) {
        return None;
    }
    let scores = r.get("scores")?.as_object()?;
    for (_, value) in scores {
        let s = value.as_object()?;
        if s.get("bet").and_then(|v| v.as_f64()).is_none()
            || s.get("payout").and_then(|v| v.as_f64()).is_none()
        {
            return None;
        }
    }
    if !r.get("prizesPaid")?.is_boolean() || !r.get("refundPaid")?.is_boolean() {
        return None;
    }
    let closed = r.get("closedAt")?;
    if !closed.is_null() && closed.as_f64().is_none() {
        return None;
    }
    let mut out = raw.cloned().unwrap();
    let play_started = match r.get("playStartedAt") {
        Some(v) => v
            .as_f64()
            .filter(|n| n.is_finite())
            .map(|n| json!(n as i64))
            .unwrap_or(Value::Null),
        None => Value::Null,
    };
    if let Some(obj) = out.as_object_mut() {
        obj.insert("playStartedAt".into(), play_started);
    }
    Some(out)
}

/// 原本 publicCasinoTournamentView。
pub fn public_casino_tournament_view(t: Option<&Value>, viewer_discord_id: &str) -> Value {
    let Some(t) = t else {
        return json!({
            "status": "none", "fee": CASINO_TOURNAMENT_FEE,
            "maxEntrants": CASINO_TOURNAMENT_MAX_ENTRANTS,
            "entrantCount": 0, "entryEndsAt": null, "playEndsAt": null,
            "prizePool": 0, "entered": false, "myNet": 0, "myRank": null,
            "standings": [],
        });
    };
    let entrants = entrants_of(t);
    let rows = casino_standings(t);
    let mine = rows.iter().find(|(id, _, _)| id == viewer_discord_id);
    let status = t.get("status").and_then(|v| v.as_str()).unwrap_or("");
    json!({
        "status": status,
        "fee": CASINO_TOURNAMENT_FEE,
        "maxEntrants": CASINO_TOURNAMENT_MAX_ENTRANTS,
        "entrantCount": entrants.len(),
        "entryEndsAt": if status == "entry" {
            t.get("entryEndsAt").cloned().unwrap_or(Value::Null)
        } else {
            Value::Null
        },
        "playEndsAt": if status == "running" {
            t.get("playEndsAt").cloned().unwrap_or(Value::Null)
        } else {
            Value::Null
        },
        "prizePool": entrants.len() as i64 * CASINO_TOURNAMENT_FEE,
        "entered": entrants.iter().any(|e| e == viewer_discord_id),
        "myNet": mine.map(|(_, net, _)| *net).unwrap_or(0),
        "myRank": mine.map(|(_, _, rank)| json!(rank)).unwrap_or(Value::Null),
        "standings": rows.iter().take(5).map(|(id, net, rank)| json!({
            "rank": rank, "net": net, "you": id == viewer_discord_id,
        })).collect::<Vec<_>>(),
    })
}

/// 新規大会（casino-tournament）の初期値。
pub fn new_casino_tournament(now: i64) -> Value {
    json!({
        "id": format!("ct-{now}"),
        "status": "entry",
        "createdAt": now,
        "entryEndsAt": now + CASINO_TOURNAMENT_ENTRY_MS,
        "playEndsAt": now + CASINO_TOURNAMENT_ENTRY_MS + CASINO_TOURNAMENT_PLAY_MS,
        "playStartedAt": null,
        "entrants": [],
        "scores": {},
        "prizesPaid": false,
        "refundPaid": false,
        "closedAt": null,
    })
}

/// 新規大会（tournament）の初期値。
pub fn new_tournament(now: i64) -> Value {
    json!({
        "id": format!("t-{now}"),
        "status": "entry",
        "createdAt": now,
        "entryEndsAt": now + TOURNAMENT_ENTRY_MS,
        "entrants": [],
        "matches": [],
        "champion": null,
        "prizePaid": false,
        "refundPaid": false,
        "closedAt": null,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bracket_with_byes() {
        // 3人 → 4人表、1人は不戦勝で次ラウンドへ
        let entrants = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let matches = build_bracket(&entrants);
        assert_eq!(matches.len(), 3);
        let m0 = &matches[0];
        // シード順 [0,3,1,2]: m0 = entrants[0] vs bye
        assert_eq!(m0["a"], json!("a"));
        assert_eq!(m0["b"], Value::Null);
        assert_eq!(m0["state"], json!("done"));
        assert_eq!(m0["winner"], json!("a"));
        // 決勝 (round 1) の a に a が入る
        let fin = matches.iter().find(|m| m["round"] == json!(1)).unwrap();
        assert_eq!(fin["a"], json!("a"));
        assert_eq!(fin["b"], Value::Null);
    }

    #[test]
    fn bracket_full_eight() {
        let entrants: Vec<String> = (0..8).map(|i| format!("p{i}")).collect();
        let matches = build_bracket(&entrants);
        assert_eq!(matches.len(), 7);
        // シード順 [0,7,3,4,1,6,2,5]
        assert_eq!(matches[0]["a"], json!("p0"));
        assert_eq!(matches[0]["b"], json!("p7"));
        assert_eq!(matches[1]["a"], json!("p3"));
        assert_eq!(matches[1]["b"], json!("p4"));
    }

    #[test]
    fn advance_to_champion() {
        let entrants = vec!["a".to_string(), "b".to_string()];
        let mut t = json!({
            "id": "t-100", "status": "running", "createdAt": 0, "entryEndsAt": 0,
            "entrants": entrants, "matches": [], "champion": null,
            "prizePaid": false, "refundPaid": false, "closedAt": null,
        });
        t["matches"] = json!(build_bracket(&["a".to_string(), "b".to_string()]));
        let out = advance_match(&t, "m0-0", "a", 999).unwrap();
        assert_eq!(out["champion"], json!("a"));
        assert_eq!(out["status"], json!("done"));
        assert_eq!(out["closedAt"], json!(999));
        // 決着済み・対象外は None
        assert!(advance_match(&out, "m0-0", "a", 1000).is_none());
        assert!(advance_match(&t, "m0-0", "zzz", 1000).is_none());
    }

    #[test]
    fn casino_split_uses_overall_rank_shares() {
        let t = json!({
            "id": "ct-1", "status": "done", "createdAt": 0, "entryEndsAt": 0,
            "playEndsAt": 0, "playStartedAt": 0,
            "entrants": ["a", "b", "c", "d"],
            "scores": {
                "a": { "bet": 100, "payout": 50 },
                "b": { "bet": 100, "payout": 400 },
                "c": { "bet": 100, "payout": 300 },
                "d": { "bet": 100, "payout": 100 },
            },
            "prizesPaid": false, "refundPaid": false, "closedAt": 1,
        });
        // pool = 800。順位: b(+300, rank1, 50%→400), c(+200, rank2, 30%→240),
        // d(0 は対象外), a(マイナス対象外)
        let split = casino_prize_split(&t);
        assert_eq!(
            split,
            vec![(1, "b".to_string(), 400), (2, "c".to_string(), 240)]
        );
        let view = public_casino_tournament_view(Some(&t), "c");
        assert_eq!(view["myNet"], json!(200));
        assert_eq!(view["myRank"], json!(2));
        assert_eq!(view["standings"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn parse_validation() {
        assert!(parse_tournament(Some(&json!({ "id": "x-1" }))).is_none());
        let t = new_tournament(5000);
        assert!(parse_tournament(Some(&t)).is_some());
        let ct = new_casino_tournament(5000);
        assert!(parse_casino_tournament(Some(&ct)).is_some());
    }
}
