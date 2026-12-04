//! テキサスポーカー簡易版のルールモジュール。全5ハンド制、レイズなし。
//!
//! 原本: deshihito/BOT web/lib/online/games/texas.ts
//! 全員チップ100点開始、アンティ10点。各ストリートで参加（固定10点）か
//! フォールドのみ。カード: id 0〜51（suit = floor(id/13)、rank = (id % 13) + 1、1=A）。
//! 山札は createState で5ハンドぶんを先に切る（tick に rng が無いため）。
//! 状態: { players, decks, handNumber, phase, street, board, pot, turn,
//!         turnEndsAt, nextFrom, acted, lastResult, standings, nextHandAt, log }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Texas;
pub static TEXAS: Texas = Texas;

pub const TX_START_CHIPS: i64 = 100;
pub const TX_ANTE: i64 = 10;
pub const TX_BET: i64 = 10;
pub const TX_TOTAL_HANDS: i64 = 5;
pub const TX_HAND_END_MS: i64 = 8000;
pub const TX_TURN_TIME_MS: i64 = 30000;

pub const TX_STREETS: [&str; 4] = ["preflop", "flop", "turn", "river"];

pub const TX_HAND_NAMES: [&str; 9] = [
    "ハイカード",
    "ワンペア",
    "ツーペア",
    "スリーカード",
    "ストレート",
    "フラッシュ",
    "フルハウス",
    "フォーカード",
    "ストレートフラッシュ",
];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn board_count(street: &str) -> usize {
    match street {
        "flop" => 3,
        "turn" => 4,
        "river" => 5,
        _ => 0,
    }
}

fn suit_of(id: i64) -> i64 {
    id / 13
}
fn rank_of(id: i64) -> i64 {
    (id % 13) + 1
}
fn rank14(id: i64) -> i64 {
    let r = rank_of(id);
    if r == 1 {
        14
    } else {
        r
    }
}

// ---------------------------------------------------------------- 役判定

fn eval_five(cards: &[i64]) -> Vec<i64> {
    let ranks: Vec<i64> = cards.iter().map(|&c| rank14(c)).collect();
    let flush = cards.iter().all(|&c| suit_of(c) == suit_of(cards[0]));
    let mut uniq: Vec<i64> = ranks.clone();
    uniq.sort_unstable_by(|a, b| b.cmp(a));
    uniq.dedup();
    let mut straight_high = 0;
    if uniq.len() == 5 {
        if uniq[0] - uniq[4] == 4 {
            straight_high = uniq[0];
        } else if uniq == vec![14, 5, 4, 3, 2] {
            straight_high = 5; // ホイール A-2-3-4-5
        }
    }
    // [rank, count] を count 降順・rank 降順に並べる。
    let mut groups: Vec<(i64, i64)> = Vec::new();
    for r in &ranks {
        if let Some(g) = groups.iter_mut().find(|g| g.0 == *r) {
            g.1 += 1;
        } else {
            groups.push((*r, 1));
        }
    }
    groups.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
    let pattern: Vec<i64> = groups.iter().map(|g| g.1).collect();
    let mut ranks_desc = ranks.clone();
    ranks_desc.sort_unstable_by(|a, b| b.cmp(a));
    if flush && straight_high > 0 {
        return vec![8, straight_high];
    }
    if pattern == vec![4, 1] {
        return vec![7, groups[0].0, groups[1].0];
    }
    if pattern == vec![3, 2] {
        return vec![6, groups[0].0, groups[1].0];
    }
    if flush {
        let mut v = vec![5];
        v.extend(ranks_desc);
        return v;
    }
    if straight_high > 0 {
        return vec![4, straight_high];
    }
    if pattern == vec![3, 1, 1] {
        let mut kickers: Vec<i64> = groups[1..].iter().map(|g| g.0).collect();
        kickers.sort_unstable_by(|a, b| b.cmp(a));
        let mut v = vec![3, groups[0].0];
        v.extend(kickers);
        return v;
    }
    if pattern == vec![2, 2, 1] {
        let mut pairs: Vec<i64> = groups[..2].iter().map(|g| g.0).collect();
        pairs.sort_unstable_by(|a, b| b.cmp(a));
        return vec![2, pairs[0], pairs[1], groups[2].0];
    }
    if pattern == vec![2, 1, 1, 1] {
        let mut kickers: Vec<i64> = groups[1..].iter().map(|g| g.0).collect();
        kickers.sort_unstable_by(|a, b| b.cmp(a));
        let mut v = vec![1, groups[0].0];
        v.extend(kickers);
        return v;
    }
    let mut v = vec![0];
    v.extend(ranks_desc);
    v
}

/// スコア配列の比較（正なら a が強い）。
pub fn compare_texas_scores(a: &[i64], b: &[i64]) -> i64 {
    let len = a.len().max(b.len());
    for i in 0..len {
        let d = a.get(i).copied().unwrap_or(0) - b.get(i).copied().unwrap_or(0);
        if d != 0 {
            return d;
        }
    }
    0
}

/// 5〜7枚から最良の5枚を選んで役を評価する。Err は原本の throw 文言。
pub fn evaluate_texas_hand(cards: &[i64]) -> Result<(i64, String, Vec<i64>), String> {
    if cards.len() < 5 || cards.len() > 7 {
        return Err("役判定には5〜7枚のカードが必要です".to_string());
    }
    let n = cards.len();
    let mut best: Option<Vec<i64>> = None;
    for mask in 0..(1usize << n) {
        if mask.count_ones() != 5 {
            continue;
        }
        let five: Vec<i64> = cards
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, c)| *c)
            .collect();
        let score = eval_five(&five);
        if best
            .as_ref()
            .map(|b| compare_texas_scores(&score, b) > 0)
            .unwrap_or(true)
        {
            best = Some(score);
        }
    }
    let score = best.unwrap();
    let category = score[0];
    Ok((
        category,
        TX_HAND_NAMES[category as usize].to_string(),
        score,
    ))
}

// ---------------------------------------------------------------- 内部進行

fn push_log(state: &mut Value, entry: Value) {
    if let Some(log) = state["log"].as_array_mut() {
        log.push(entry);
        if log.len() > 30 {
            let keep: Vec<Value> = log.iter().skip(log.len() - 30).cloned().collect();
            *log = keep;
        }
    }
}

fn players_arr(state: &Value) -> Vec<Value> {
    state["players"].as_array().cloned().unwrap_or_default()
}

/// players 配列の位置（= seat とみなす）でプレイヤーを取得する。
fn player_at(state: &Value, idx: usize) -> Option<Value> {
    players_arr(state).get(idx).cloned()
}

fn contenders(state: &Value) -> Vec<Value> {
    players_arr(state)
        .into_iter()
        .filter(|p| {
            p["inHand"].as_bool().unwrap_or(false) && !p["folded"].as_bool().unwrap_or(false)
        })
        .collect()
}

fn enter_hand_end(state: &mut Value) {
    state["phase"] = json!("handEnd");
    state["nextHandAt"] = Value::Null;
    state["turnEndsAt"] = Value::Null;
}

fn settle_fold_win(state: &mut Value) {
    let cont = contenders(state);
    if cont.len() == 1 {
        let winner = &cont[0];
        let seat = winner["seat"].as_i64().unwrap_or(0);
        let amount = state["pot"].as_i64().unwrap_or(0);
        if let Some(p) = state["players"]
            .as_array_mut()
            .and_then(|ps| ps.iter_mut().find(|p| p["seat"].as_i64() == Some(seat)))
        {
            let chips = p["chips"].as_i64().unwrap_or(0);
            p["chips"] = json!(chips + amount);
        }
        state["lastResult"] = json!({
            "hand": state["handNumber"],
            "winners": [seat],
            "amount": amount,
            "showdown": false,
            "hands": null,
        });
        push_log(
            state,
            json!({ "kind": "win", "seat": seat, "amount": amount, "showdown": false }),
        );
    } else {
        state["lastResult"] = json!({
            "hand": state["handNumber"],
            "winners": [],
            "amount": 0,
            "showdown": false,
            "hands": null,
        });
    }
    state["pot"] = json!(0);
    enter_hand_end(state);
}

fn showdown(state: &mut Value) {
    let cont = contenders(state);
    let board: Vec<i64> = state["board"]
        .as_array()
        .map(|cs| cs.iter().filter_map(|c| c.as_i64()).collect())
        .unwrap_or_default();
    let mut evals: Vec<(i64, String, Vec<i64>)> = Vec::new(); // (seat, name, score)
    let mut best_score: Option<Vec<i64>> = None;
    for p in &cont {
        let seat = p["seat"].as_i64().unwrap_or(0);
        let hole: Vec<i64> = p["hole"]
            .as_array()
            .map(|cs| cs.iter().filter_map(|c| c.as_i64()).collect())
            .unwrap_or_default();
        let mut all = hole.clone();
        all.extend(board.iter().copied());
        let ev = evaluate_texas_hand(&all).unwrap_or((0, TX_HAND_NAMES[0].to_string(), vec![0]));
        if best_score
            .as_ref()
            .map(|b| compare_texas_scores(&ev.2, b) > 0)
            .unwrap_or(true)
        {
            best_score = Some(ev.2.clone());
        }
        evals.push((seat, ev.1, ev.2));
    }
    let best = best_score.unwrap_or_default();
    let mut winners: Vec<i64> = evals
        .iter()
        .filter(|e| compare_texas_scores(&e.2, &best) == 0)
        .map(|e| e.0)
        .collect();
    winners.sort_unstable();
    let amount = state["pot"].as_i64().unwrap_or(0);
    if !winners.is_empty() {
        let share = amount / winners.len() as i64;
        let mut remainder = amount - share * winners.len() as i64;
        for seat in &winners {
            let mut gain = share;
            if remainder > 0 {
                gain += 1;
                remainder -= 1;
            }
            if let Some(p) = state["players"]
                .as_array_mut()
                .and_then(|ps| ps.iter_mut().find(|p| p["seat"].as_i64() == Some(*seat)))
            {
                let chips = p["chips"].as_i64().unwrap_or(0);
                p["chips"] = json!(chips + gain);
            }
            let hand_name = evals
                .iter()
                .find(|e| e.0 == *seat)
                .map(|e| e.1.clone())
                .unwrap_or_default();
            push_log(
                state,
                json!({
                    "kind": "win",
                    "seat": seat,
                    "amount": gain,
                    "showdown": true,
                    "handName": hand_name,
                }),
            );
        }
    }
    let mut hands = serde_json::Map::new();
    for p in &cont {
        let seat = p["seat"].as_i64().unwrap_or(0);
        let name = evals
            .iter()
            .find(|e| e.0 == seat)
            .map(|e| e.1.clone())
            .unwrap_or_default();
        hands.insert(
            seat.to_string(),
            json!({ "cards": p["hole"], "name": name }),
        );
    }
    state["lastResult"] = json!({
        "hand": state["handNumber"],
        "winners": winners,
        "amount": amount,
        "showdown": true,
        "hands": hands,
    });
    state["pot"] = json!(0);
    enter_hand_end(state);
}

fn next_actor(state: &Value) -> Option<i64> {
    let ps = players_arr(state);
    let n = ps.len() as i64;
    if n == 0 {
        return None;
    }
    let next_from = state["nextFrom"].as_i64().unwrap_or(0);
    let acted: Vec<i64> = state["acted"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_i64()).collect())
        .unwrap_or_default();
    for step in 0..n {
        let seat = (next_from + step) % n;
        let p = &ps[seat as usize];
        if p["inHand"].as_bool().unwrap_or(false)
            && !p["folded"].as_bool().unwrap_or(false)
            && p["chips"].as_i64().unwrap_or(0) > 0
            && !acted.contains(&seat)
        {
            return Some(seat);
        }
    }
    None
}

fn advance(state: &mut Value, now: i64) {
    while state["phase"].as_str() == Some("betting") {
        if contenders(state).len() <= 1 {
            settle_fold_win(state);
            return;
        }
        if let Some(actor) = next_actor(state) {
            state["turn"] = json!(actor);
            state["turnEndsAt"] = json!(now + TX_TURN_TIME_MS);
            return;
        }
        let street = state["street"].as_str().unwrap_or("preflop").to_string();
        let idx = TX_STREETS.iter().position(|s| *s == street).unwrap_or(0);
        if idx >= TX_STREETS.len() - 1 {
            showdown(state);
            return;
        }
        state["street"] = json!(TX_STREETS[idx + 1]);
        state["acted"] = json!([]);
        state["nextFrom"] = json!(0);
    }
}

fn start_hand(state: &mut Value, now: i64) {
    let hand_number = state["handNumber"].as_i64().unwrap_or(0) + 1;
    state["handNumber"] = json!(hand_number);
    state["lastResult"] = Value::Null;
    state["phase"] = json!("betting");
    state["street"] = json!("preflop");
    state["acted"] = json!([]);
    state["nextFrom"] = json!(0);
    state["nextHandAt"] = Value::Null;
    state["turnEndsAt"] = Value::Null;
    if let Some(ps) = state["players"].as_array_mut() {
        for p in ps.iter_mut() {
            p["hole"] = json!([]);
            p["inHand"] = json!(false);
            p["folded"] = json!(false);
            p["allIn"] = json!(false);
            p["committed"] = json!(0);
        }
    }
    let deck: Vec<i64> = state["decks"]
        .as_array()
        .and_then(|ds| ds.get((hand_number - 1) as usize).cloned())
        .and_then(|d| d.as_array().cloned())
        .map(|cs| cs.iter().filter_map(|c| c.as_i64()).collect())
        .unwrap_or_default();
    let participants: Vec<usize> = players_arr(state)
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            !p["left"].as_bool().unwrap_or(false) && p["chips"].as_i64().unwrap_or(0) > 0
        })
        .map(|(i, _)| i)
        .collect();
    let mut di = 0usize;
    let mut holes: Vec<(usize, Vec<i64>)> = Vec::new();
    for idx in &participants {
        let hole = vec![
            deck.get(di).copied().unwrap_or(0),
            deck.get(di + 1).copied().unwrap_or(0),
        ];
        di += 2;
        holes.push((*idx, hole));
    }
    if let Some(ps) = state["players"].as_array_mut() {
        for (idx, hole) in &holes {
            ps[*idx]["inHand"] = json!(true);
            ps[*idx]["hole"] = json!(hole);
        }
    }
    let board: Vec<i64> = (0..5)
        .map(|k| deck.get(di + k).copied().unwrap_or(0))
        .collect();
    state["board"] = json!(board);
    state["pot"] = json!(0);
    let mut pot = 0i64;
    if let Some(ps) = state["players"].as_array_mut() {
        for idx in &participants {
            let chips = ps[*idx]["chips"].as_i64().unwrap_or(0);
            let pay = TX_ANTE.min(chips);
            ps[*idx]["chips"] = json!(chips - pay);
            let committed = ps[*idx]["committed"].as_i64().unwrap_or(0);
            ps[*idx]["committed"] = json!(committed + pay);
            pot += pay;
            if chips - pay == 0 {
                ps[*idx]["allIn"] = json!(true);
            }
        }
    }
    state["pot"] = json!(pot);
    push_log(state, json!({ "kind": "hand", "hand": hand_number }));
    advance(state, now);
}

fn finish_match(state: &mut Value) {
    state["phase"] = json!("finished");
    state["turnEndsAt"] = Value::Null;
    let ps = players_arr(state);
    let standings: Vec<Value> = ps
        .iter()
        .map(|p| {
            let chips = p["chips"].as_i64().unwrap_or(0);
            let rank = 1 + ps
                .iter()
                .filter(|q| q["chips"].as_i64().unwrap_or(0) > chips)
                .count() as i64;
            json!({ "seat": p["seat"], "chips": chips, "rank": rank })
        })
        .collect();
    state["standings"] = Value::Array(standings);
}

fn proceed(state: &mut Value, now: i64) {
    let remaining = players_arr(state)
        .iter()
        .filter(|p| !p["left"].as_bool().unwrap_or(false) && p["chips"].as_i64().unwrap_or(0) > 0)
        .count();
    if state["handNumber"].as_i64().unwrap_or(0) >= TX_TOTAL_HANDS || remaining < 2 {
        finish_match(state);
        return;
    }
    start_hand(state, now);
}

impl OnlineGame for Texas {
    fn id(&self) -> &'static str {
        "texas"
    }
    fn title(&self) -> &'static str {
        "テキサスポーカー"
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
            return Err("テキサスポーカーは2〜6人で遊びます".to_string());
        }
        let mut decks: Vec<Value> = Vec::new();
        for _ in 0..TX_TOTAL_HANDS {
            let mut deck: Vec<i64> = (0..52).collect();
            for i in (1..deck.len()).rev() {
                let j = (rng() * (i + 1) as f64).floor() as usize;
                deck.swap(i, j);
            }
            decks.push(json!(deck));
        }
        let mut state = json!({
            "players": players.iter().map(|p| json!({
                "seat": p.seat,
                "name": p.name,
                "chips": TX_START_CHIPS,
                "hole": [],
                "inHand": false,
                "folded": false,
                "allIn": false,
                "committed": 0,
                "left": false,
            })).collect::<Vec<_>>(),
            "decks": decks,
            "handNumber": 0,
            "phase": "betting",
            "street": "preflop",
            "board": [],
            "pot": 0,
            "turn": 0,
            "turnEndsAt": null,
            "nextFrom": 0,
            "acted": [],
            "lastResult": null,
            "standings": null,
            "nextHandAt": null,
            "log": [],
        });
        start_hand(&mut state, now_ms());
        Ok(state)
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        let n = players_arr(state).len() as i64;
        if seat < 0 || seat >= n {
            return Err("不正な席です".to_string());
        }
        if !action.is_object() {
            return Err("不正なアクションです".to_string());
        }
        if state["phase"].as_str() == Some("finished") {
            return Err("ゲームは終了しています".to_string());
        }
        if action["type"].as_str() == Some("next") {
            if state["phase"].as_str() != Some("handEnd") {
                return Err("ハンドの終了待ちではありません".to_string());
            }
            let mut next = state.clone();
            proceed(&mut next, now_ms());
            return Ok(next);
        }
        if action["type"].as_str() != Some("act") {
            return Err("不正なアクションです".to_string());
        }
        if state["phase"].as_str() != Some("betting") {
            return Err("今はアクションできません".to_string());
        }
        if seat != state["turn"].as_i64().unwrap_or(-1) {
            return Err("手番ではありません".to_string());
        }
        let me = player_at(state, seat as usize).unwrap_or(Value::Null);
        if !me["inHand"].as_bool().unwrap_or(false) || me["folded"].as_bool().unwrap_or(false) {
            return Err("このハンドには参加していません".to_string());
        }
        if me["left"].as_bool().unwrap_or(false) {
            return Err("退出済みです".to_string());
        }
        let mut next = state.clone();
        match action["move"].as_str() {
            Some("fold") => {
                if let Some(p) = next["players"]
                    .as_array_mut()
                    .and_then(|ps| ps.get_mut(seat as usize))
                {
                    p["folded"] = json!(true);
                }
                push_log(&mut next, json!({ "kind": "fold", "seat": seat }));
            }
            Some("call") => {
                let chips = next["players"][seat as usize]["chips"]
                    .as_i64()
                    .unwrap_or(0);
                let pay = TX_BET.min(chips);
                if pay <= 0 {
                    return Err("チップがありません".to_string());
                }
                if let Some(p) = next["players"]
                    .as_array_mut()
                    .and_then(|ps| ps.get_mut(seat as usize))
                {
                    p["chips"] = json!(chips - pay);
                    let committed = p["committed"].as_i64().unwrap_or(0);
                    p["committed"] = json!(committed + pay);
                    if chips - pay == 0 {
                        p["allIn"] = json!(true);
                    }
                }
                let pot = next["pot"].as_i64().unwrap_or(0);
                next["pot"] = json!(pot + pay);
                push_log(
                    &mut next,
                    json!({ "kind": "call", "seat": seat, "amount": pay }),
                );
            }
            _ => return Err("不正なアクションです".to_string()),
        }
        if let Some(acted) = next["acted"].as_array_mut() {
            acted.push(json!(seat));
        }
        next["nextFrom"] = json!(seat + 1);
        advance(&mut next, now_ms());
        Ok(next)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let betting = state["phase"].as_str() == Some("betting");
        let street = state["street"].as_str().unwrap_or("preflop");
        let board_all: Vec<Value> = state["board"].as_array().cloned().unwrap_or_default();
        let board: Vec<Value> = if betting {
            board_all
                .iter()
                .take(board_count(street))
                .cloned()
                .collect()
        } else {
            board_all.clone()
        };
        let me = player_at(state, seat as usize);
        let (your_cards, your_turn, call_amount) = match &me {
            Some(m) => (
                m["hole"].clone(),
                betting
                    && state["turn"].as_i64() == Some(seat)
                    && m["inHand"].as_bool().unwrap_or(false)
                    && !m["folded"].as_bool().unwrap_or(false),
                if betting && state["turn"].as_i64() == Some(seat) {
                    TX_BET.min(m["chips"].as_i64().unwrap_or(0))
                } else {
                    0
                },
            ),
            None => (json!([]), false, 0),
        };
        let players_view: Vec<Value> = players_arr(state)
            .iter()
            .map(|p| {
                let pseat = p["seat"].as_i64().unwrap_or(0);
                let in_hand = p["inHand"].as_bool().unwrap_or(false);
                json!({
                    "seat": pseat,
                    "name": p["name"],
                    "chips": p["chips"],
                    "inHand": in_hand,
                    "folded": p["folded"],
                    "allIn": p["allIn"],
                    "left": p["left"],
                    "committed": p["committed"],
                    "cardCount": if in_hand { p["hole"].as_array().map(|h| h.len() as i64).unwrap_or(0) } else { 0 },
                    "isTurn": betting && state["turn"].as_i64() == Some(pseat) && in_hand && !p["folded"].as_bool().unwrap_or(false),
                })
            })
            .collect();
        json!({
            "phase": state["phase"],
            "street": street,
            "handNumber": state["handNumber"],
            "totalHands": TX_TOTAL_HANDS,
            "pot": state["pot"],
            "board": board,
            "yourCards": your_cards,
            "turn": if betting { state["turn"].clone() } else { Value::Null },
            "turnEndsAt": if betting { state["turnEndsAt"].clone() } else { Value::Null },
            "yourTurn": your_turn,
            "callAmount": call_amount,
            "players": players_view,
            "lastResult": state["lastResult"],
            "standings": state["standings"],
            "nextHandAt": state["nextHandAt"],
            "log": state["log"],
            "finished": state["phase"].as_str() == Some("finished"),
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "next" => Some(json!({ "type": "next" })),
            "act" => {
                let mv = obj.get("move")?.as_str()?;
                if mv == "call" || mv == "fold" {
                    Some(json!({ "type": "act", "move": mv }))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn phase_of(&self, state: &Value) -> String {
        if state["phase"].as_str() == Some("betting") {
            state["street"].as_str().unwrap_or("preflop").to_string()
        } else {
            state["phase"].as_str().unwrap_or("").to_string()
        }
    }

    fn is_finished(&self, state: &Value) -> bool {
        state["phase"].as_str() == Some("finished")
    }

    fn on_player_left(&self, state: &Value, seat: i64) -> Option<Result<Value, String>> {
        let n = players_arr(state).len() as i64;
        if seat < 0 || seat >= n {
            return Some(Err("不正な席です".to_string()));
        }
        if state["phase"].as_str() == Some("finished") {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        let already = next["players"][seat as usize]["left"]
            .as_bool()
            .unwrap_or(false);
        if already {
            return Some(Ok(next));
        }
        let was_in_hand = next["players"][seat as usize]["inHand"]
            .as_bool()
            .unwrap_or(false);
        let was_folded = next["players"][seat as usize]["folded"]
            .as_bool()
            .unwrap_or(false);
        if let Some(p) = next["players"]
            .as_array_mut()
            .and_then(|ps| ps.get_mut(seat as usize))
        {
            p["left"] = json!(true);
        }
        push_log(&mut next, json!({ "kind": "left", "seat": seat }));
        if next["phase"].as_str() == Some("betting") && was_in_hand && !was_folded {
            if let Some(p) = next["players"]
                .as_array_mut()
                .and_then(|ps| ps.get_mut(seat as usize))
            {
                p["folded"] = json!(true);
            }
            advance(&mut next, now_ms());
        }
        Some(Ok(next))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        if state["phase"].as_str() == Some("betting") {
            let ends = state["turnEndsAt"].as_i64()?;
            if now < ends {
                return None;
            }
            let mut next = state.clone();
            let seat = next["turn"].as_i64().unwrap_or(0);
            let p = player_at(&next, seat as usize);
            if let Some(pv) = p {
                if pv["inHand"].as_bool().unwrap_or(false)
                    && !pv["folded"].as_bool().unwrap_or(false)
                    && !pv["left"].as_bool().unwrap_or(false)
                {
                    if let Some(pm) = next["players"]
                        .as_array_mut()
                        .and_then(|ps| ps.get_mut(seat as usize))
                    {
                        pm["folded"] = json!(true);
                    }
                    push_log(&mut next, json!({ "kind": "fold", "seat": seat }));
                    if let Some(acted) = next["acted"].as_array_mut() {
                        acted.push(json!(seat));
                    }
                    next["nextFrom"] = json!(seat + 1);
                }
            }
            advance(&mut next, now);
            return Some(next);
        }
        if state["phase"].as_str() != Some("handEnd") {
            return None;
        }
        if state["nextHandAt"].is_null() {
            let mut next = state.clone();
            next["nextHandAt"] = json!(now + TX_HAND_END_MS);
            return Some(next);
        }
        if now >= state["nextHandAt"].as_i64().unwrap_or(i64::MAX) {
            let mut next = state.clone();
            proceed(&mut next, now);
            return Some(next);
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
    fn initial_hand_dealt_with_ante() {
        let mut rng = zero_rng();
        let state = TEXAS
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["handNumber"], json!(1));
        assert_eq!(state["phase"], json!("betting"));
        assert_eq!(state["street"], json!("preflop"));
        assert_eq!(state["pot"], json!(20));
        for p in state["players"].as_array().unwrap() {
            assert_eq!(p["chips"], json!(90));
            assert_eq!(p["hole"].as_array().unwrap().len(), 2);
        }
        let view = TEXAS.view_for(&state, 0);
        assert_eq!(view["board"].as_array().unwrap().len(), 0);
        assert_eq!(view["yourCards"].as_array().unwrap().len(), 2);
        assert_eq!(view["callAmount"], json!(10));
        assert_eq!(TEXAS.phase_of(&state), "preflop");
    }

    #[test]
    fn player_count_error() {
        let mut rng = zero_rng();
        assert_eq!(
            TEXAS
                .create_state(&players(7), &Value::Null, &mut rng)
                .unwrap_err(),
            "テキサスポーカーは2〜6人で遊びます"
        );
    }

    #[test]
    fn fold_win_ends_hand() {
        let mut rng = zero_rng();
        let mut state = TEXAS
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let turn = state["turn"].as_i64().unwrap();
        state = TEXAS
            .apply_action(
                &state,
                turn,
                &json!({"type": "act", "move": "fold"}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("handEnd"));
        assert_eq!(state["lastResult"]["showdown"], json!(false));
        assert_eq!(state["lastResult"]["winners"].as_array().unwrap().len(), 1);
        assert_eq!(state["pot"], json!(0));
    }

    #[test]
    fn turn_and_seat_errors() {
        let mut rng = zero_rng();
        let state = TEXAS
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let turn = state["turn"].as_i64().unwrap();
        let other = 1 - turn;
        assert_eq!(
            TEXAS
                .apply_action(
                    &state,
                    other,
                    &json!({"type": "act", "move": "call"}),
                    &mut rng
                )
                .unwrap_err(),
            "手番ではありません"
        );
        assert_eq!(
            TEXAS
                .apply_action(&state, 9, &json!({"type": "act", "move": "call"}), &mut rng)
                .unwrap_err(),
            "不正な席です"
        );
    }

    #[test]
    fn hand_evaluation() {
        // ロイヤル相当: A K Q J 10 同スート（id: A=0,K=12,Q=11,J=10,10=9）
        let (cat, name, _) = evaluate_texas_hand(&[0, 12, 11, 10, 9]).unwrap();
        assert_eq!(cat, 8);
        assert_eq!(name, "ストレートフラッシュ");
        // ホイール A-2-3-4-5（別スート）
        let (cat2, _, score2) = evaluate_texas_hand(&[0, 14, 28, 42, 4]).unwrap();
        assert_eq!(cat2, 4);
        assert_eq!(score2, vec![4, 5]);
        // フルハウス: 3の3枚 + 5の2枚
        let (cat3, name3, _) = evaluate_texas_hand(&[2, 15, 28, 4, 17]).unwrap();
        assert_eq!(cat3, 6);
        assert_eq!(name3, "フルハウス");
        assert!(evaluate_texas_hand(&[1, 2, 3]).is_err());
    }

    #[test]
    fn showdown_all_call_to_end() {
        let mut rng = zero_rng();
        let mut state = TEXAS
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        // 全員コールし続ければショーダウンで handEnd になる。
        for _ in 0..20 {
            if state["phase"].as_str() != Some("betting") {
                break;
            }
            let turn = state["turn"].as_i64().unwrap();
            state = TEXAS
                .apply_action(
                    &state,
                    turn,
                    &json!({"type": "act", "move": "call"}),
                    &mut rng,
                )
                .unwrap();
        }
        assert_eq!(state["phase"], json!("handEnd"));
        assert_eq!(state["lastResult"]["showdown"], json!(true));
        // チップ総量は保存される（100×2）。
        let total: i64 = state["players"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["chips"].as_i64().unwrap())
            .sum();
        assert_eq!(total, 200);
    }

    #[test]
    fn parse_action_validation() {
        assert_eq!(
            TEXAS.parse_action(&json!({"type": "act", "move": "call"})),
            Some(json!({"type": "act", "move": "call"}))
        );
        assert_eq!(
            TEXAS.parse_action(&json!({"type": "act", "move": "raise"})),
            None
        );
        assert_eq!(
            TEXAS.parse_action(&json!({"type": "next"})),
            Some(json!({"type": "next"}))
        );
    }
}
