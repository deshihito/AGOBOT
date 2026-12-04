//! 爆弾パス（2〜8人）のルールモジュール。
//!
//! 原本: deshihito/BOT web/lib/online/games/bombpass.ts
//! 爆弾を持っている人だけが、生存している任意の相手を選んでパスできる。
//! 爆発までの時間は15〜40秒のランダムで、残り時間はビューに含めない。
//! 爆発した瞬間に持っていた人が1失点し、3失点で脱落。最後の1人が勝ち。
//! 状態: { players, holder, losses, eliminated, leftSeats, explodeAt,
//!         rngState, round, finished, winner, lastEvent }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct BombPass;
pub static BOMBPASS: BombPass = BombPass;

const BOMB_MIN_MS: i64 = 15000;
const BOMB_MAX_MS: i64 = 40000;
const BOMB_LOSE_POINTS: i64 = 3;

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

fn seat_list(state: &Value, key: &str) -> Vec<i64> {
    state[key]
        .as_array()
        .map(|items| items.iter().filter_map(as_int).collect())
        .unwrap_or_default()
}

fn player_count(state: &Value) -> i64 {
    state["players"]
        .as_array()
        .map(|p| p.len() as i64)
        .unwrap_or(0)
}

fn is_alive(state: &Value, seat: i64) -> bool {
    !seat_list(state, "eliminated").contains(&seat)
        && !seat_list(state, "leftSeats").contains(&seat)
}

fn alive_seats(state: &Value) -> Vec<i64> {
    (0..player_count(state))
        .filter(|&s| is_alive(state, s))
        .collect()
}

/// seat の次に生存している seat（循環）。生存が seat だけなら seat 自身。
fn next_alive(state: &Value, seat: i64) -> i64 {
    let n = player_count(state);
    if n <= 0 {
        return seat;
    }
    for step in 1..=n {
        let s = (seat + step) % n;
        if is_alive(state, s) {
            return s;
        }
    }
    seat
}

/// mulberry32。tick には rng が渡らないため、乱数状態を state 内に持つ。
fn next_random(rng_state: i64) -> (f64, i64) {
    let state32 = rng_state as i32;
    let mut t = state32.wrapping_add(0x6d2b79f5);
    t = (t ^ (((t as u32) >> 15) as i32)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (((t as u32) >> 7) as i32)).wrapping_mul(t | 61));
    let value = ((t ^ (((t as u32) >> 14) as i32)) as u32) as f64 / 4294967296.0;
    (value, t as i64)
}

fn losses_of(state: &Value, seat: i64) -> i64 {
    state["losses"][seat.to_string()].as_i64().unwrap_or(0)
}

/// 次の爆発時刻を乱数から決める（draft を破壊的に更新）。
fn arm_bomb(draft: &mut Value, now: i64) {
    let rng_state = draft["rngState"].as_i64().unwrap_or(0);
    let (value, next_state) = next_random(rng_state);
    draft["rngState"] = json!(next_state);
    let span = BOMB_MAX_MS - BOMB_MIN_MS;
    draft["explodeAt"] = json!(now + BOMB_MIN_MS + (value * (span + 1) as f64).floor() as i64);
}

/// 生存が1人以下なら終局にする。変化があれば true。
fn settle_end(draft: &mut Value) -> bool {
    let alive = alive_seats(draft);
    if alive.len() > 1 {
        return false;
    }
    draft["finished"] = json!(true);
    draft["winner"] = if alive.len() == 1 {
        json!(alive[0])
    } else {
        Value::Null
    };
    true
}

impl OnlineGame for BombPass {
    fn id(&self) -> &'static str {
        "bombpass"
    }
    fn title(&self) -> &'static str {
        "爆弾パス"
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
            return Err("爆弾パスは2〜8人で遊びます".to_string());
        }
        let mut sorted = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut losses = Map::new();
        for p in &sorted {
            losses.insert(p.seat.to_string(), json!(0));
        }
        let rng_state = (rng() * 2147483647.0).floor() as i64;
        let mut state = json!({
            "players": serde_json::to_value(&sorted).unwrap(),
            "holder": sorted[0].seat,
            "losses": Value::Object(losses),
            "eliminated": [],
            "leftSeats": [],
            "explodeAt": 0,
            "rngState": rng_state,
            "round": 1,
            "finished": false,
            "winner": Value::Null,
            "lastEvent": Value::Null,
        });
        // 最初の保持者はランダムに決める。
        let cur_state = state["rngState"].as_i64().unwrap_or(0);
        let (pick_value, pick_state) = next_random(cur_state);
        state["rngState"] = json!(pick_state);
        let idx = (pick_value * sorted.len() as f64).floor() as usize;
        state["holder"] = json!(sorted[idx.min(sorted.len() - 1)].seat);
        arm_bomb(&mut state, now_ms());
        Ok(state)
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
        if seat < 0 || seat >= player_count(state) {
            return Err("不正な席です".to_string());
        }
        if !action.is_object() || action["type"].as_str() != Some("pass") {
            return Err("不正なアクションです".to_string());
        }
        if seat != state["holder"].as_i64().unwrap_or(-1) {
            return Err("爆弾を持っている人だけがパスできます".to_string());
        }
        if !is_alive(state, seat) {
            return Err("既に脱落しています".to_string());
        }
        // 整数でない target も不正（原本は Number.isInteger で判定）。
        let target = as_int(&action["target"]).unwrap_or(-1);
        if target < 0 || target >= player_count(state) {
            return Err("パス先が不正です".to_string());
        }
        if target == seat {
            return Err("自分にはパスできません".to_string());
        }
        if !is_alive(state, target) {
            return Err("脱落した人にはパスできません".to_string());
        }
        let mut next = state.clone();
        next["holder"] = json!(target);
        next["lastEvent"] = json!({ "kind": "pass", "from": seat, "to": target });
        Ok(next)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let finished = state["finished"].as_bool().unwrap_or(false);
        let holder = state["holder"].as_i64().unwrap_or(-1);
        let left = seat_list(state, "leftSeats");
        let players_view: Vec<Value> = state["players"]
            .as_array()
            .map(|players| {
                players
                    .iter()
                    .map(|p| {
                        let s = p["seat"].as_i64().unwrap_or(-1);
                        json!({
                            "seat": s,
                            "name": p["name"],
                            "losses": losses_of(state, s),
                            "alive": is_alive(state, s),
                            "left": left.contains(&s),
                            "isHolder": holder == s,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        json!({
            "phase": if finished { "finished" } else { "playing" },
            "holder": holder,
            "round": state["round"],
            "you": {
                "seat": seat,
                "alive": is_alive(state, seat),
                "left": left.contains(&seat),
                "isHolder": holder == seat,
            },
            "players": players_view,
            "finished": finished,
            "winner": state["winner"],
            "lastEvent": state["lastEvent"],
            "playersInfo": state["players"],
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "pass" {
            return None;
        }
        let target = as_int(obj.get("target")?)?;
        if target < 0 {
            return None;
        }
        Some(json!({ "type": "pass", "target": target }))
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
        if seat < 0 || seat >= player_count(state) {
            return Some(Err("不正な席です".to_string()));
        }
        if state["finished"].as_bool().unwrap_or(false) {
            return Some(Ok(state.clone()));
        }
        if !is_alive(state, seat) {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        if let Some(left) = next["leftSeats"].as_array_mut() {
            left.push(json!(seat));
        }
        next["lastEvent"] = json!({ "kind": "left", "seat": seat });
        let holder = next["holder"].as_i64().unwrap_or(-1);
        if !settle_end(&mut next) && holder == seat {
            // 保持者が抜けたら、爆弾はタイマーを引き継いだまま次の生存者へ移る。
            let moved = next_alive(&next, seat);
            next["holder"] = json!(moved);
        }
        Some(Ok(next))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        if state["finished"].as_bool().unwrap_or(false) {
            return None;
        }
        if now < state["explodeAt"].as_i64().unwrap_or(0) {
            return None;
        }
        let mut next = state.clone();
        let victim = next["holder"].as_i64().unwrap_or(0);
        let losses = losses_of(&next, victim) + 1;
        next["losses"][victim.to_string()] = json!(losses);
        next["lastEvent"] = json!({ "kind": "explode", "seat": victim });
        if losses >= BOMB_LOSE_POINTS {
            if let Some(eliminated) = next["eliminated"].as_array_mut() {
                eliminated.push(json!(victim));
            }
            next["lastEvent"] = json!({ "kind": "eliminate", "seat": victim });
        }
        if !settle_end(&mut next) {
            // 爆発した人の次の生存者から新しい爆弾が始まる。
            let holder = next_alive(&next, victim);
            next["holder"] = json!(holder);
            let round = next["round"].as_i64().unwrap_or(0);
            next["round"] = json!(round + 1);
            arm_bomb(&mut next, now);
        }
        Some(next)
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

    fn half_rng() -> impl FnMut() -> f64 {
        || 0.5
    }

    #[test]
    fn initial_state_hides_timer() {
        let mut rng = half_rng();
        let state = BOMBPASS
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["round"], json!(1));
        assert_eq!(state["finished"], json!(false));
        assert_eq!(state["losses"], json!({"0": 0, "1": 0, "2": 0}));
        let holder = state["holder"].as_i64().unwrap();
        assert!((0..3).contains(&holder));
        assert!(state["explodeAt"].as_i64().unwrap() > 0);
        let view = BOMBPASS.view_for(&state, holder);
        assert!(view.get("explodeAt").is_none());
        assert!(view.get("rngState").is_none());
        assert_eq!(view["you"]["isHolder"], json!(true));
        assert_eq!(view["phase"], json!("playing"));
    }

    #[test]
    fn create_state_rejects_bad_player_count() {
        let mut rng = half_rng();
        assert_eq!(
            BOMBPASS
                .create_state(&players(1), &Value::Null, &mut rng)
                .unwrap_err(),
            "爆弾パスは2〜8人で遊びます"
        );
        assert_eq!(
            BOMBPASS
                .create_state(&players(9), &Value::Null, &mut rng)
                .unwrap_err(),
            "爆弾パスは2〜8人で遊びます"
        );
    }

    #[test]
    fn pass_moves_bomb_and_errors_match() {
        let mut rng = half_rng();
        let state = BOMBPASS
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        let holder = state["holder"].as_i64().unwrap();
        let other = (holder + 1) % 3;
        let next = BOMBPASS
            .apply_action(
                &state,
                holder,
                &json!({"type": "pass", "target": other}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(next["holder"], json!(other));
        assert_eq!(
            next["lastEvent"],
            json!({"kind": "pass", "from": holder, "to": other})
        );
        assert_eq!(
            BOMBPASS
                .apply_action(
                    &state,
                    other,
                    &json!({"type": "pass", "target": holder}),
                    &mut rng
                )
                .unwrap_err(),
            "爆弾を持っている人だけがパスできます"
        );
        assert_eq!(
            BOMBPASS
                .apply_action(
                    &state,
                    holder,
                    &json!({"type": "pass", "target": holder}),
                    &mut rng
                )
                .unwrap_err(),
            "自分にはパスできません"
        );
        assert_eq!(
            BOMBPASS
                .apply_action(
                    &state,
                    holder,
                    &json!({"type": "pass", "target": 99}),
                    &mut rng
                )
                .unwrap_err(),
            "パス先が不正です"
        );
        assert!(BOMBPASS
            .parse_action(&json!({"type": "pass", "target": -1}))
            .is_none());
        assert_eq!(
            BOMBPASS.parse_action(&json!({"type": "pass", "target": 2})),
            Some(json!({"type": "pass", "target": 2}))
        );
    }

    #[test]
    fn tick_explodes_and_eliminates_at_three_losses() {
        let mut rng = half_rng();
        let mut state = BOMBPASS
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        // 爆発前は tick で変化しない。
        assert!(BOMBPASS.tick(&state, 0).is_none());
        let holder = state["holder"].as_i64().unwrap();
        state["explodeAt"] = json!(0);
        let after = BOMBPASS.tick(&state, 1000).unwrap();
        assert_eq!(after["losses"][holder.to_string()], json!(1));
        assert_eq!(after["round"], json!(2));
        assert_eq!(
            after["lastEvent"],
            json!({"kind": "explode", "seat": holder})
        );
        assert_ne!(after["holder"], json!(holder));

        // 3失点目で脱落する。
        let holder2 = after["holder"].as_i64().unwrap();
        let mut state2 = after.clone();
        state2["losses"][holder2.to_string()] = json!(2);
        state2["explodeAt"] = json!(0);
        let after2 = BOMBPASS.tick(&state2, 2000).unwrap();
        assert!(seat_list(&after2, "eliminated").contains(&holder2));
        assert_eq!(
            after2["lastEvent"],
            json!({"kind": "eliminate", "seat": holder2})
        );
        assert_eq!(after2["finished"], json!(false));
    }

    #[test]
    fn holder_leaving_passes_bomb_and_last_player_wins() {
        let mut rng = half_rng();
        let state = BOMBPASS
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let holder = state["holder"].as_i64().unwrap();
        let next = BOMBPASS.on_player_left(&state, holder).unwrap().unwrap();
        assert_eq!(next["finished"], json!(true));
        assert_eq!(next["winner"], json!(1 - holder));
        assert_eq!(next["lastEvent"], json!({"kind": "left", "seat": holder}));
        assert!(BOMBPASS.is_finished(&next));
        assert_eq!(BOMBPASS.phase_of(&next), "finished");
    }
}
