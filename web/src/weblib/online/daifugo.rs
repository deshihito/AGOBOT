//! 大富豪（2〜4人）のルールモジュール。8切り・革命・反則あがりあり。
//!
//! 原本: deshihito/BOT web/lib/online/games/daifugo.ts
//! カード: id 0〜51 が通常札（suit = floor(id/13): 0=♠,1=♥,2=♦,3=♣、
//! rank = (id % 13) + 3 で 3〜15。15 が「2」）、id 52 がジョーカー。
//! ローカルルール（revolution / eightCut / spade3Return / suitLock）は
//! options.rules で指定でき、既定は revolution・eightCut のみ有効。
//! 状態: { players, hands, field, revolution, turn, passStreak,
//!         leadPassStreak, finishOrder, finished, log, leftSeats, started,
//!         rules, lockedSuit }

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Daifugo;
pub static DAIFUGO: Daifugo = Daifugo;

pub const JOKER: i64 = 52;
/// ♦3 のカード id（最初の手番の目印）。
pub const DIAMOND3: i64 = 26;
/// ♠3 のカード id（スペ3返しで使う）。
pub const SPADE3: i64 = 0;

fn default_rules() -> Value {
    json!({
        "revolution": true,
        "eightCut": true,
        "spade3Return": false,
        "suitLock": false,
    })
}

/// options.rules を正規化する（真偽値以外は既定値に倒す）。
pub fn normalize_daifugo_rules(raw: &Value) -> Value {
    if !raw.is_object() {
        return default_rules();
    }
    let pick = |key: &str| -> bool {
        raw[key]
            .as_bool()
            .unwrap_or_else(|| default_rules()[key].as_bool().unwrap())
    };
    json!({
        "revolution": pick("revolution"),
        "eightCut": pick("eightCut"),
        "spade3Return": pick("spade3Return"),
        "suitLock": pick("suitLock"),
    })
}

fn rules_of(state: &Value) -> Value {
    if state.get("rules").map(|r| !r.is_null()).unwrap_or(false) {
        normalize_daifugo_rules(&state["rules"])
    } else {
        default_rules()
    }
}

fn rule(state: &Value, key: &str) -> bool {
    rules_of(state)[key].as_bool().unwrap_or(false)
}

/// 通常札のランク（3〜15）。ジョーカーは None。
pub fn rank_of(id: i64) -> Option<i64> {
    if id == JOKER {
        None
    } else {
        Some((id % 13) + 3)
    }
}

fn sort_key(id: i64) -> i64 {
    if id == JOKER {
        100
    } else {
        rank_of(id).unwrap_or(0)
    }
}

fn sort_hand(hand: &[i64]) -> Vec<i64> {
    let mut h = hand.to_vec();
    h.sort_by(|a, b| sort_key(*a).cmp(&sort_key(*b)).then(a.cmp(b)));
    h
}

/// 組み合わせ情報: (実効ランク, ジョーカー単体か, 枚数)。不正なら None。
fn combo_info(cards: &[i64]) -> Option<(Option<i64>, bool, usize)> {
    if cards.is_empty() {
        return None;
    }
    let mut seen: Vec<i64> = Vec::new();
    for c in cards {
        if seen.contains(c) {
            return None;
        }
        seen.push(*c);
        if !c.is_integer() || *c < 0 || *c > 52 {
            return None;
        }
    }
    let non_joker: Vec<i64> = cards.iter().copied().filter(|c| *c != JOKER).collect();
    if non_joker.is_empty() {
        if cards.len() != 1 {
            return None;
        }
        return Some((None, true, 1));
    }
    let rank = rank_of(non_joker[0]);
    if non_joker.iter().any(|c| rank_of(*c) != rank) {
        return None;
    }
    Some((rank, false, cards.len()))
}

trait IsInteger {
    fn is_integer(&self) -> bool;
}
impl IsInteger for i64 {
    fn is_integer(&self) -> bool {
        true
    }
}

/// 強さの数値化。ジョーカー単体は革命中でも常に最強。
fn strength_of(info: &(Option<i64>, bool, usize), revolution: bool) -> i64 {
    if info.1 {
        return 1000;
    }
    let rank = info.0.unwrap_or(0);
    if revolution {
        -rank
    } else {
        rank
    }
}

fn has_real8(cards: &[i64]) -> bool {
    cards.iter().any(|&c| c != JOKER && rank_of(c) == Some(8))
}

fn is_forbidden_finish(cards: &[i64], hand_size: usize, rules: &Value) -> bool {
    if cards.len() != hand_size {
        return false;
    }
    (rules["eightCut"].as_bool().unwrap_or(false) && has_real8(cards))
        || cards.contains(&JOKER)
        || (rules["revolution"].as_bool().unwrap_or(false) && cards.len() >= 5)
}

/// 組み合わせの実効マーク。戻り値: Some(Some(suit)) / Some(None)=wild / None=混在。
fn combo_suit(cards: &[i64]) -> Option<Option<i64>> {
    let non_joker: Vec<i64> = cards.iter().copied().filter(|c| *c != JOKER).collect();
    if non_joker.is_empty() {
        return Some(None); // wild
    }
    let suit = non_joker[0] / 13;
    if non_joker.iter().all(|c| c / 13 == suit) {
        Some(Some(suit))
    } else {
        None
    }
}

fn is_spade3_return(state: &Value, cards: &[i64], rules: &Value) -> bool {
    if !rules["spade3Return"].as_bool().unwrap_or(false) || state["field"].is_null() {
        return false;
    }
    if cards.len() != 1 || cards[0] != SPADE3 {
        return false;
    }
    let field_cards = cards_of(&state["field"]["cards"]);
    match combo_info(&field_cards) {
        Some(info) => info.1,
        None => false,
    }
}

fn cards_of(v: &Value) -> Vec<i64> {
    v.as_array()
        .map(|cs| cs.iter().filter_map(|c| c.as_i64()).collect())
        .unwrap_or_default()
}

fn hands_of(state: &Value) -> Vec<Vec<i64>> {
    state["hands"]
        .as_array()
        .map(|hs| hs.iter().map(cards_of).collect())
        .unwrap_or_default()
}

fn finish_order(state: &Value) -> Vec<i64> {
    cards_of(&state["finishOrder"])
}

fn left_seats(state: &Value) -> Vec<i64> {
    cards_of(&state["leftSeats"])
}

fn player_count(state: &Value) -> usize {
    state["players"].as_array().map(|p| p.len()).unwrap_or(0)
}

fn is_active(state: &Value, seat: i64) -> bool {
    !finish_order(state).contains(&seat) && !left_seats(state).contains(&seat)
}

fn active_seats(state: &Value) -> Vec<i64> {
    (0..player_count(state) as i64)
        .filter(|s| is_active(state, *s))
        .collect()
}

fn next_active(state: &Value, from: i64) -> i64 {
    let n = player_count(state) as i64;
    if n == 0 {
        return from;
    }
    for step in 1..=n {
        let s = (from + step) % n;
        if is_active(state, s) {
            return s;
        }
    }
    from
}

fn needed_passes(state: &Value) -> i64 {
    let active = active_seats(state).len() as i64;
    let owner_active = if state["field"].is_null() {
        false
    } else {
        is_active(state, state["field"]["seat"].as_i64().unwrap_or(0))
    };
    active - if owner_active { 1 } else { 0 }
}

fn enumerate_combos(hand: &[i64]) -> Vec<Vec<i64>> {
    let mut combos: Vec<Vec<i64>> = Vec::new();
    let mut seen: Vec<Vec<i64>> = Vec::new();
    let push = |cards: Vec<i64>, combos: &mut Vec<Vec<i64>>, seen: &mut Vec<Vec<i64>>| {
        let mut key = cards.clone();
        key.sort_unstable();
        if seen.contains(&key) {
            return;
        }
        seen.push(key);
        let mut sorted = cards;
        sorted.sort_unstable();
        combos.push(sorted);
    };
    // ランクごとの札（出現順）。
    let mut by_rank: Vec<(i64, Vec<i64>)> = Vec::new();
    for c in hand {
        if *c == JOKER {
            continue;
        }
        let r = rank_of(*c).unwrap_or(0);
        if let Some(g) = by_rank.iter_mut().find(|g| g.0 == r) {
            g.1.push(*c);
        } else {
            by_rank.push((r, vec![*c]));
        }
    }
    let has_joker = hand.contains(&JOKER);
    for (_, ids) in &by_rank {
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        for k in 1..=sorted.len() {
            push(sorted[..k].to_vec(), &mut combos, &mut seen);
            if has_joker {
                let mut with = sorted[..k].to_vec();
                with.push(JOKER);
                push(with, &mut combos, &mut seen);
            }
        }
    }
    if has_joker {
        push(vec![JOKER], &mut combos, &mut seen);
    }
    combos
}

/// その seat が現在出せる合法手（反則あがりを除く）をすべて列挙する。
pub fn legal_plays(state: &Value, seat: i64) -> Vec<Vec<i64>> {
    let hands = hands_of(state);
    let hand = match hands.get(seat as usize) {
        Some(h) => h.clone(),
        None => return Vec::new(),
    };
    let rules = rules_of(state);
    let suit_lock = rules["suitLock"].as_bool().unwrap_or(false);
    let locked_suit: Option<i64> = if suit_lock {
        state["lockedSuit"].as_i64()
    } else {
        None
    };
    let revolution = state["revolution"].as_bool().unwrap_or(false);
    let field_info = if state["field"].is_null() {
        None
    } else {
        combo_info(&cards_of(&state["field"]["cards"]))
    };
    enumerate_combos(&hand)
        .into_iter()
        .filter(|cards| {
            if is_forbidden_finish(cards, hand.len(), &rules) {
                return false;
            }
            let Some(fi) = &field_info else {
                return true;
            };
            let Some(info) = combo_info(cards) else {
                return false;
            };
            if info.2 != fi.2 {
                return false;
            }
            if let Some(ls) = locked_suit {
                match combo_suit(cards) {
                    Some(None) => {} // wild は可
                    Some(Some(s)) if s == ls => {}
                    _ => return false,
                }
            }
            if is_spade3_return(state, cards, &rules) {
                return true;
            }
            strength_of(&info, revolution) > strength_of(fi, revolution)
        })
        .collect()
}

fn push_log(state: &mut Value, entry: Value) {
    if let Some(log) = state["log"].as_array_mut() {
        log.push(entry);
        if log.len() > 20 {
            let keep: Vec<Value> = log.iter().skip(log.len() - 20).cloned().collect();
            *log = keep;
        }
    }
}

fn set_hand(state: &mut Value, seat: i64, hand: Vec<i64>) {
    if let Some(hs) = state["hands"].as_array_mut() {
        if let Some(h) = hs.get_mut(seat as usize) {
            *h = json!(hand);
        }
    }
}

fn apply_play(state: &Value, seat: i64, cards: &[i64]) -> Result<Value, String> {
    let hands = hands_of(state);
    let hand = hands.get(seat as usize).cloned().unwrap_or_default();
    if cards.is_empty() {
        return Err("出すカードを選んでください".to_string());
    }
    let mut seen: Vec<i64> = Vec::new();
    for c in cards {
        if seen.contains(c) {
            return Err("同じカードは複数出せません".to_string());
        }
        seen.push(*c);
    }
    for c in cards {
        if !hand.contains(c) {
            return Err("手札にないカードは出せません".to_string());
        }
    }
    let rules = rules_of(state);
    let info = match combo_info(cards) {
        Some(i) => i,
        None => return Err("同じランクの組み合わせでしか出せません".to_string()),
    };
    let revolution = state["revolution"].as_bool().unwrap_or(false);
    if !state["field"].is_null() {
        let field_cards = cards_of(&state["field"]["cards"]);
        let field_info = combo_info(&field_cards).unwrap_or((None, false, 0));
        if info.2 != field_info.2 {
            return Err("場と同じ枚数で出してください".to_string());
        }
        if !is_spade3_return(state, cards, &rules)
            && strength_of(&info, revolution) <= strength_of(&field_info, revolution)
        {
            return Err("場より強い組み合わせで出してください".to_string());
        }
        if rules["suitLock"].as_bool().unwrap_or(false) {
            if let Some(ls) = state["lockedSuit"].as_i64() {
                match combo_suit(cards) {
                    Some(None) => {}
                    Some(Some(s)) if s == ls => {}
                    _ => return Err("縛り中は同じマークでしか出せません".to_string()),
                }
            }
        }
    }
    if is_forbidden_finish(cards, hand.len(), &rules) {
        return Err("反則あがりになる手は出せません".to_string());
    }

    let mut next = state.clone();
    let mut played = cards.to_vec();
    played.sort_unstable();
    let remaining_hand: Vec<i64> = hand
        .iter()
        .copied()
        .filter(|c| !cards.contains(c))
        .collect();
    set_hand(&mut next, seat, sort_hand(&remaining_hand));
    next["field"] = json!({ "cards": played, "seat": seat });
    next["passStreak"] = json!(0);
    next["leadPassStreak"] = json!(0);
    push_log(
        &mut next,
        json!({ "seat": seat, "kind": "play", "cards": played }),
    );
    // 縛りの成立/維持。
    if rules["suitLock"].as_bool().unwrap_or(false) && !state["field"].is_null() {
        let played_suit = combo_suit(&played);
        let field_suit = combo_suit(&cards_of(&state["field"]["cards"]));
        if let (Some(Some(ps)), Some(Some(fs))) = (played_suit, field_suit) {
            if ps == fs {
                next["lockedSuit"] = json!(ps);
            } else if let Some(ls) = state["lockedSuit"].as_i64() {
                next["lockedSuit"] = json!(ls);
            } else {
                next["lockedSuit"] = Value::Null;
            }
        } else if let Some(ls) = state["lockedSuit"].as_i64() {
            next["lockedSuit"] = json!(ls);
        } else {
            next["lockedSuit"] = Value::Null;
        }
    } else {
        next["lockedSuit"] = Value::Null;
    }
    if rules["revolution"].as_bool().unwrap_or(false) && played.len() >= 5 {
        let rev = next["revolution"].as_bool().unwrap_or(false);
        next["revolution"] = json!(!rev);
    }
    let finished_now = remaining_hand.is_empty();
    if finished_now {
        if let Some(fo) = next["finishOrder"].as_array_mut() {
            fo.push(json!(seat));
        }
    }
    let remaining = active_seats(&next);
    if remaining.len() == 1 {
        if let Some(fo) = next["finishOrder"].as_array_mut() {
            fo.push(json!(remaining[0]));
        }
        next["finished"] = json!(true);
        next["turn"] = json!(remaining[0]);
        return Ok(next);
    }
    if rules["eightCut"].as_bool().unwrap_or(false) && has_real8(&played) {
        next["field"] = Value::Null;
        next["lockedSuit"] = Value::Null;
        next["turn"] = json!(seat);
        return Ok(next);
    }
    let turn = next_active(&next, seat);
    next["turn"] = json!(turn);
    Ok(next)
}

fn apply_pass(state: &Value, seat: i64) -> Result<Value, String> {
    let mut next = state.clone();
    next["lockedSuit"] = if rule(state, "suitLock") {
        state["lockedSuit"].clone()
    } else {
        Value::Null
    };
    // 原本はログ追加後にリードパス不可を throw するが、throw 時は状態を
    // 返さないため外部から見える差はない。
    if state["field"].is_null() {
        if !legal_plays(state, seat).is_empty() {
            return Err("リードではパスできません".to_string());
        }
        push_log(&mut next, json!({ "seat": seat, "kind": "pass" }));
        let lead = state["leadPassStreak"].as_i64().unwrap_or(0) + 1;
        next["leadPassStreak"] = json!(lead);
        let remaining = active_seats(&next);
        if lead >= remaining.len() as i64 {
            if let Some(fo) = next["finishOrder"].as_array_mut() {
                for s in &remaining {
                    fo.push(json!(s));
                }
            }
            next["finished"] = json!(true);
            next["turn"] = json!(remaining[0]);
            return Ok(next);
        }
        let turn = next_active(&next, seat);
        next["turn"] = json!(turn);
        return Ok(next);
    }
    push_log(&mut next, json!({ "seat": seat, "kind": "pass" }));
    let streak = state["passStreak"].as_i64().unwrap_or(0) + 1;
    next["passStreak"] = json!(streak);
    if streak >= needed_passes(&next) {
        let owner = state["field"]["seat"].as_i64().unwrap_or(0);
        next["field"] = Value::Null;
        next["lockedSuit"] = Value::Null;
        next["passStreak"] = json!(0);
        next["leadPassStreak"] = json!(0);
        let turn = if is_active(&next, owner) {
            owner
        } else {
            next_active(&next, owner)
        };
        next["turn"] = json!(turn);
    } else {
        let turn = next_active(&next, seat);
        next["turn"] = json!(turn);
    }
    Ok(next)
}

impl OnlineGame for Daifugo {
    fn id(&self) -> &'static str {
        "daifugo"
    }
    fn title(&self) -> &'static str {
        "大富豪"
    }
    fn min_players(&self) -> usize {
        2
    }
    fn max_players(&self) -> usize {
        4
    }
    fn cpu_supported(&self) -> bool {
        true
    }
    fn chat_enabled(&self) -> bool {
        true
    }

    fn create_state(
        &self,
        players: &[SeatInfo],
        options: &Value,
        rng: Rng,
    ) -> Result<Value, String> {
        let rules = normalize_daifugo_rules(&options["rules"]);
        if players.len() < 2 || players.len() > 4 {
            return Err("大富豪は2〜4人で遊びます".to_string());
        }
        let mut deck: Vec<i64> = (0..53).collect();
        for i in (1..deck.len()).rev() {
            let j = (rng() * (i + 1) as f64).floor() as usize;
            deck.swap(i, j);
        }
        let n = players.len();
        let mut hands: Vec<Vec<i64>> = vec![Vec::new(); n];
        for (i, card) in deck.iter().enumerate() {
            hands[i % n].push(*card);
        }
        let sorted_hands: Vec<Vec<i64>> = hands.iter().map(|h| sort_hand(h)).collect();
        let turn = sorted_hands
            .iter()
            .position(|h| h.contains(&DIAMOND3))
            .unwrap_or(0) as i64;
        Ok(json!({
            "players": serde_json::to_value(players).unwrap(),
            "hands": sorted_hands,
            "field": null,
            "revolution": false,
            "turn": turn,
            "passStreak": 0,
            "leadPassStreak": 0,
            "finishOrder": [],
            "finished": false,
            "log": [],
            "leftSeats": [],
            "started": true,
            "rules": rules,
            "lockedSuit": null,
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if state["finished"].as_bool().unwrap_or(false) {
            return Err("ゲームは終了しています".to_string());
        }
        if seat < 0 || seat >= player_count(state) as i64 {
            return Err("不正な席です".to_string());
        }
        if !is_active(state, seat) {
            return Err("既に終了したプレイヤーです".to_string());
        }
        if seat != state["turn"].as_i64().unwrap_or(-1) {
            return Err("手番ではありません".to_string());
        }
        if !action.is_object() {
            return Err("不正なアクションです".to_string());
        }
        match action["type"].as_str() {
            Some("play") => {
                let cards = cards_of(&action["cards"]);
                // cards が配列でない場合は原本も hand.includes 等で落ちる前に
                // comboInfo の Array.isArray 判定で「同じランク…」ではなく、
                // applyPlay 冒頭のチェック順に従う。配列でない入力は parse で弾かれる。
                if !action["cards"].is_array() {
                    return Err("出すカードを選んでください".to_string());
                }
                apply_play(state, seat, &cards)
            }
            Some("pass") => apply_pass(state, seat),
            _ => Err("不正なアクションです".to_string()),
        }
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let hands = hands_of(state);
        let fo = finish_order(state);
        let rank_of_seat = |s: i64| -> Value {
            match fo.iter().position(|x| *x == s) {
                Some(idx) => json!(idx + 1),
                None => Value::Null,
            }
        };
        let rules = rules_of(state);
        let others: Vec<Value> = (0..player_count(state) as i64)
            .filter(|s| *s != seat)
            .map(|s| {
                let name = state["players"]
                    .as_array()
                    .and_then(|ps| ps.get(s as usize))
                    .map(|p| p["name"].clone())
                    .unwrap_or(Value::Null);
                json!({
                    "seat": s,
                    "name": name,
                    "count": hands.get(s as usize).map(|h| h.len() as i64).unwrap_or(0),
                    "finished": rank_of_seat(s),
                })
            })
            .collect();
        json!({
            "yourHand": hands.get(seat as usize).cloned().unwrap_or_default(),
            "others": others,
            "field": if state["field"].is_null() {
                Value::Null
            } else {
                json!({ "cards": state["field"]["cards"], "seat": state["field"]["seat"] })
            },
            "revolution": state["revolution"],
            "turn": state["turn"],
            "finishOrder": state["finishOrder"],
            "yourRank": rank_of_seat(seat),
            "finished": state["finished"],
            "log": state["log"],
            "players": state["players"],
            "rules": rules,
            "lockedSuit": if rule(state, "suitLock") { state["lockedSuit"].clone() } else { Value::Null },
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "pass" => Some(json!({ "type": "pass" })),
            "play" => {
                let arr = obj.get("cards")?.as_array()?;
                let mut cards: Vec<i64> = Vec::new();
                for c in arr {
                    cards.push(c.as_i64()?);
                }
                Some(json!({ "type": "play", "cards": cards }))
            }
            _ => None,
        }
    }

    fn parse_options(&self, raw: &Value) -> Option<Result<Value, String>> {
        Some(Ok(json!({
            "rules": normalize_daifugo_rules(&raw["rules"]),
        })))
    }

    fn phase_of(&self, state: &Value) -> String {
        if state["finished"].as_bool().unwrap_or(false) {
            "finished".to_string()
        } else {
            "playing".to_string()
        }
    }

    fn is_finished(&self, state: &Value) -> bool {
        state["finished"].as_bool().unwrap_or(false)
    }

    fn on_player_left(&self, state: &Value, seat: i64) -> Option<Result<Value, String>> {
        if seat < 0 || seat >= player_count(state) as i64 {
            return Some(Err("不正な席です".to_string()));
        }
        if state["finished"].as_bool().unwrap_or(false) {
            return Some(Ok(state.clone()));
        }
        if !is_active(state, seat) {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        set_hand(&mut next, seat, Vec::new());
        if let Some(left) = next["leftSeats"].as_array_mut() {
            left.push(json!(seat));
        }
        let remaining = active_seats(&next);
        if remaining.len() == 1 {
            if let Some(fo) = next["finishOrder"].as_array_mut() {
                fo.push(json!(remaining[0]));
            }
            next["finished"] = json!(true);
            next["turn"] = json!(remaining[0]);
            return Some(Ok(next));
        }
        if remaining.is_empty() {
            next["finished"] = json!(true);
            return Some(Ok(next));
        }
        if !next["field"].is_null()
            && next["passStreak"].as_i64().unwrap_or(0) >= needed_passes(&next)
        {
            let owner = next["field"]["seat"].as_i64().unwrap_or(0);
            next["field"] = Value::Null;
            next["lockedSuit"] = Value::Null;
            next["passStreak"] = json!(0);
            let turn = if is_active(&next, owner) {
                owner
            } else {
                next_active(&next, owner)
            };
            next["turn"] = json!(turn);
            return Some(Ok(next));
        }
        let turn = next["turn"].as_i64().unwrap_or(0);
        if turn == seat || !is_active(&next, turn) {
            let t = next_active(&next, turn);
            next["turn"] = json!(t);
        }
        Some(Ok(next))
    }

    fn cpu_action(&self, state: &Value, seat: i64, _rng: Rng) -> Option<Value> {
        if state["finished"].as_bool().unwrap_or(false) {
            return None;
        }
        if seat < 0 || seat >= player_count(state) as i64 {
            return None;
        }
        if !is_active(state, seat) || seat != state["turn"].as_i64().unwrap_or(-1) {
            return None;
        }
        let plays = legal_plays(state, seat);
        if plays.is_empty() {
            return Some(json!({ "type": "pass" }));
        }
        let no_joker: Vec<&Vec<i64>> = plays.iter().filter(|p| !p.contains(&JOKER)).collect();
        let pool: Vec<&Vec<i64>> = if no_joker.is_empty() {
            plays.iter().collect()
        } else {
            no_joker
        };
        let revolution = state["revolution"].as_bool().unwrap_or(false);
        let mut scored: Vec<(&Vec<i64>, i64)> = pool
            .iter()
            .map(|cards| {
                let info = combo_info(cards).unwrap_or((None, false, 0));
                (*cards, strength_of(&info, revolution))
            })
            .collect();
        let has_field = !state["field"].is_null();
        scored.sort_by(|a, b| {
            if a.1 != b.1 {
                return a.1.cmp(&b.1);
            }
            if !has_field {
                let a_big = if a.0.len() >= 5 { 1 } else { 0 };
                let b_big = if b.0.len() >= 5 { 1 } else { 0 };
                if a_big != b_big {
                    return a_big.cmp(&b_big);
                }
                return (b.0.len() as i64).cmp(&(a.0.len() as i64));
            }
            (a.0.len() as i64).cmp(&(b.0.len() as i64))
        });
        Some(json!({ "type": "play", "cards": scored[0].0 }))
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
    fn deal_and_first_turn() {
        let mut rng = zero_rng();
        let state = DAIFUGO
            .create_state(&players(4), &Value::Null, &mut rng)
            .unwrap();
        let hands = hands_of(&state);
        let total: usize = hands.iter().map(|h| h.len()).sum();
        assert_eq!(total, 53);
        // ♦3 を持つ人が初手番。
        let turn = state["turn"].as_i64().unwrap() as usize;
        assert!(hands[turn].contains(&DIAMOND3));
        // 全札が一意。
        let mut all: Vec<i64> = hands.concat();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 53);
        let view = DAIFUGO.view_for(&state, turn as i64);
        assert_eq!(view["others"].as_array().unwrap().len(), 3);
        assert_eq!(view["rules"]["revolution"], json!(true));
        assert_eq!(view["rules"]["spade3Return"], json!(false));
    }

    #[test]
    fn player_count_and_rules_normalize() {
        let mut rng = zero_rng();
        assert_eq!(
            DAIFUGO
                .create_state(&players(5), &Value::Null, &mut rng)
                .unwrap_err(),
            "大富豪は2〜4人で遊びます"
        );
        let parsed = DAIFUGO
            .parse_options(
                &json!({ "rules": { "revolution": false, "suitLock": true, "eightCut": "x" } }),
            )
            .unwrap()
            .unwrap();
        assert_eq!(parsed["rules"]["revolution"], json!(false));
        assert_eq!(parsed["rules"]["suitLock"], json!(true));
        assert_eq!(parsed["rules"]["eightCut"], json!(true)); // 非 boolean は既定値
    }

    #[test]
    fn lead_play_and_pass_flow() {
        let mut rng = zero_rng();
        let mut state = DAIFUGO
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let turn = state["turn"].as_i64().unwrap();
        // リードでパスはできない（合法手がある）。
        assert_eq!(
            DAIFUGO
                .apply_action(&state, turn, &json!({"type": "pass"}), &mut rng)
                .unwrap_err(),
            "リードではパスできません"
        );
        // 最弱の単体を出す。
        let plays = legal_plays(&state, turn);
        assert!(!plays.is_empty());
        let card = plays
            .iter()
            .filter(|p| p.len() == 1)
            .map(|p| p[0])
            .min_by_key(|c| sort_key(*c))
            .unwrap();
        state = DAIFUGO
            .apply_action(
                &state,
                turn,
                &json!({"type": "play", "cards": [card]}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["field"]["seat"], json!(turn));
        assert_eq!(state["turn"], json!(1 - turn));
        // 相手がパスすると場が流れて元の人がリードに戻る。
        state = DAIFUGO
            .apply_action(&state, 1 - turn, &json!({"type": "pass"}), &mut rng)
            .unwrap();
        assert!(state["field"].is_null());
        assert_eq!(state["turn"], json!(turn));
    }

    #[test]
    fn wrong_turn_and_stronger_errors() {
        let mut rng = zero_rng();
        let state = DAIFUGO
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let turn = state["turn"].as_i64().unwrap();
        assert_eq!(
            DAIFUGO
                .apply_action(&state, 1 - turn, &json!({"type": "pass"}), &mut rng)
                .unwrap_err(),
            "手番ではありません"
        );
        assert_eq!(
            DAIFUGO
                .apply_action(
                    &state,
                    turn,
                    &json!({"type": "play", "cards": [999]}),
                    &mut rng
                )
                .unwrap_err(),
            "手札にないカードは出せません"
        );
    }

    #[test]
    fn eight_cut_and_forbidden_finish() {
        // 8 を含む手は反則あがり判定（手札がその手だけのとき）。
        let rules = default_rules();
        assert!(is_forbidden_finish(&[5], 1, &rules)); // id5 = ランク8
        assert!(is_forbidden_finish(&[JOKER], 1, &rules));
        assert!(!is_forbidden_finish(&[3], 1, &rules));
        assert!(has_real8(&[5]));
        assert!(!has_real8(&[JOKER]));
    }

    #[test]
    fn cpu_returns_legal_play_or_pass() {
        let mut rng = zero_rng();
        let state = DAIFUGO
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        let turn = state["turn"].as_i64().unwrap();
        let action = DAIFUGO.cpu_action(&state, turn, &mut rng).unwrap();
        assert_eq!(action["type"], json!("play"));
        // CPU の手が実際に適用できる。
        let _ = DAIFUGO
            .apply_action(&state, turn, &action, &mut rng)
            .unwrap();
        assert!(DAIFUGO
            .cpu_action(&state, (turn + 1) % 3, &mut rng)
            .is_none());
    }

    #[test]
    fn parse_action_validation() {
        assert_eq!(
            DAIFUGO.parse_action(&json!({"type": "play", "cards": [1, 2]})),
            Some(json!({"type": "play", "cards": [1, 2]}))
        );
        assert_eq!(
            DAIFUGO.parse_action(&json!({"type": "play", "cards": "x"})),
            None
        );
        assert_eq!(
            DAIFUGO.parse_action(&json!({"type": "pass"})),
            Some(json!({"type": "pass"}))
        );
    }
}
