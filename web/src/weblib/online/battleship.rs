//! 戦艦ゲーム（バトルシップ）のルールモジュール。10x10、2人対戦。
//!
//! 原本: deshihito/BOT web/lib/online/games/battleship.ts
//! 盤面に艦隊（5・4・3・3・2 の5隻）を配置し、交互に1発ずつ撃ち合う。
//! 状態: { players, phase, fleets, shots, turn, winner, lastShot }
//! フェーズ: placing → battle → finished。

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Battleship;
pub static BATTLESHIP: Battleship = Battleship;

const BOARD_SIZE: i64 = 100;
const FLEET_SIZES: [i64; 5] = [5, 4, 3, 3, 2];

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

fn validate_ships(ships: &Value) -> Result<Vec<Vec<i64>>, String> {
    let arr = match ships.as_array() {
        Some(a) if a.len() == FLEET_SIZES.len() => a.clone(),
        _ => return Err("艦はちょうど5隻配置してください".to_string()),
    };
    let mut sizes: Vec<i64> = arr
        .iter()
        .map(|s| s.as_array().map(|cells| cells.len() as i64).unwrap_or(0))
        .collect();
    sizes.sort_unstable();
    let mut expected = FLEET_SIZES;
    expected.sort_unstable();
    if sizes.iter().copied().ne(expected.iter().copied()) {
        return Err("艦のサイズ構成が正しくありません（5・4・3・3・2）".to_string());
    }
    let mut seen: Vec<i64> = Vec::new();
    let mut result: Vec<Vec<i64>> = Vec::new();
    for ship in &arr {
        let cells_raw = match ship.as_array() {
            Some(c) if !c.is_empty() => c.clone(),
            _ => return Err("艦の配置が不正です".to_string()),
        };
        let mut cells: Vec<i64> = Vec::new();
        for cell in &cells_raw {
            let c = match as_int(cell) {
                Some(c) if (0..BOARD_SIZE).contains(&c) => c,
                _ => return Err("盤面の範囲外に艦は配置できません".to_string()),
            };
            if seen.contains(&c) {
                return Err("艦同士が重なっています".to_string());
            }
            seen.push(c);
            cells.push(c);
        }
        let rows: Vec<i64> = cells.iter().map(|c| c / 10).collect();
        let cols: Vec<i64> = cells.iter().map(|c| c % 10).collect();
        let same_row = rows.iter().all(|r| *r == rows[0]);
        let same_col = cols.iter().all(|c| *c == cols[0]);
        if !same_row && !same_col {
            return Err("艦は縦か横の一直線に配置してください".to_string());
        }
        let mut line: Vec<i64> = if same_row { cols.clone() } else { rows.clone() };
        line.sort_unstable();
        for i in 0..line.len() {
            if line[i] != line[0] + i as i64 {
                return Err("艦は連続したマスに配置してください".to_string());
            }
        }
        result.push(cells);
    }
    Ok(result)
}

fn fleet_ready(state: &Value, seat: i64) -> bool {
    state["fleets"][seat as usize]["ready"]
        .as_bool()
        .unwrap_or(false)
}

impl OnlineGame for Battleship {
    fn id(&self) -> &'static str {
        "battleship"
    }
    fn title(&self) -> &'static str {
        "戦艦ゲーム"
    }
    fn min_players(&self) -> usize {
        2
    }
    fn max_players(&self) -> usize {
        2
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
        _rng: Rng,
    ) -> Result<Value, String> {
        if players.len() != 2 {
            return Err("戦艦ゲームは2人専用です".to_string());
        }
        Ok(json!({
            "players": serde_json::to_value(players).unwrap(),
            "phase": "placing",
            "fleets": [
                { "ships": [], "ready": false },
                { "ships": [], "ready": false },
            ],
            "shots": [[], []],
            "turn": 0,
            "winner": Value::Null,
            "lastShot": Value::Null,
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if seat != 0 && seat != 1 {
            return Err("不正な席です".to_string());
        }
        let phase = state["phase"].as_str().unwrap_or("");
        if phase == "finished" {
            return Err("ゲームは終了しています".to_string());
        }
        if !action.is_object() {
            return Err("不正なアクションです".to_string());
        }

        if action["type"].as_str() == Some("placeShips") {
            if phase != "placing" {
                return Err("配置フェーズではありません".to_string());
            }
            if fleet_ready(state, seat) {
                return Err("既に配置済みです".to_string());
            }
            let ships = validate_ships(&action["ships"])?;
            let ships_json: Vec<Value> = ships
                .iter()
                .map(|cells| json!({ "cells": cells, "sunk": false }))
                .collect();
            let mut next = state.clone();
            next["fleets"][seat as usize] = json!({ "ships": ships_json, "ready": true });
            if fleet_ready(&next, 0) && fleet_ready(&next, 1) {
                next["phase"] = json!("battle");
                next["turn"] = json!(0);
            }
            return Ok(next);
        }

        if action["type"].as_str() == Some("fire") {
            if phase != "battle" {
                return Err("攻撃フェーズではありません".to_string());
            }
            if seat != state["turn"].as_i64().unwrap_or(-1) {
                return Err("手番ではありません".to_string());
            }
            let index = as_int(&action["index"]).unwrap_or(-1);
            if !(0..BOARD_SIZE).contains(&index) {
                return Err("盤面の範囲外は攻撃できません".to_string());
            }
            let already = state["shots"][seat as usize]
                .as_array()
                .map(|shots| shots.iter().any(|s| as_int(&s["index"]) == Some(index)))
                .unwrap_or(false);
            if already {
                return Err("既に攻撃したマスです".to_string());
            }
            let foe = 1 - seat;
            let hit = state["fleets"][foe as usize]["ships"]
                .as_array()
                .map(|ships| {
                    ships.iter().any(|ship| {
                        ship["cells"]
                            .as_array()
                            .map(|cells| cells.iter().any(|c| as_int(c) == Some(index)))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(false);
            let result = if hit { "hit" } else { "miss" };
            let mut next = state.clone();
            if let Some(shots) = next["shots"][seat as usize].as_array_mut() {
                shots.push(json!({ "index": index, "result": result }));
            }
            // 命中マスの集合から相手艦の沈没を再計算する。
            let hit_cells: Vec<i64> = next["shots"][seat as usize]
                .as_array()
                .map(|shots| {
                    shots
                        .iter()
                        .filter(|s| s["result"].as_str() == Some("hit"))
                        .filter_map(|s| as_int(&s["index"]))
                        .collect()
                })
                .unwrap_or_default();
            if let Some(ships) = next["fleets"][foe as usize]["ships"].as_array_mut() {
                for ship in ships.iter_mut() {
                    let sunk = ship["cells"]
                        .as_array()
                        .map(|cells| {
                            cells
                                .iter()
                                .all(|c| hit_cells.contains(&as_int(c).unwrap_or(-1)))
                        })
                        .unwrap_or(false);
                    ship["sunk"] = json!(sunk);
                }
            }
            next["lastShot"] = json!({ "seat": seat, "index": index, "result": result });
            let all_sunk = next["fleets"][foe as usize]["ships"]
                .as_array()
                .map(|ships| {
                    !ships.is_empty() && ships.iter().all(|s| s["sunk"].as_bool().unwrap_or(false))
                })
                .unwrap_or(false);
            if all_sunk {
                next["phase"] = json!("finished");
                next["winner"] = json!(seat);
            } else {
                next["turn"] = json!(foe);
            }
            return Ok(next);
        }

        Err("不正なアクションです".to_string())
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let foe = 1 - seat;
        let foe_ships = state["fleets"][foe as usize]["ships"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let sunk_ships: Vec<Value> = foe_ships
            .iter()
            .filter(|s| s["sunk"].as_bool().unwrap_or(false))
            .map(|s| s["cells"].clone())
            .collect();
        let afloat = foe_ships
            .iter()
            .filter(|s| !s["sunk"].as_bool().unwrap_or(false))
            .count();
        json!({
            "phase": state["phase"],
            "turn": state["turn"],
            "winner": state["winner"],
            "lastShot": state["lastShot"],
            "you": {
                "ships": state["fleets"][seat as usize]["ships"],
                "incoming": state["shots"][foe as usize],
            },
            "opponent": {
                "shots": state["shots"][seat as usize],
                "sunkShips": sunk_ships,
                "afloatCount": afloat,
            },
            "players": state["players"],
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "placeShips" => {
                let ships = obj.get("ships")?.as_array()?;
                let mut out: Vec<Value> = Vec::new();
                for ship in ships {
                    let cells = ship.as_array()?;
                    for c in cells {
                        if !c.is_number() {
                            return None;
                        }
                    }
                    out.push(Value::Array(cells.clone()));
                }
                Some(json!({ "type": "placeShips", "ships": out }))
            }
            "fire" => {
                let index = obj.get("index")?;
                if !index.is_number() {
                    return None;
                }
                Some(json!({ "type": "fire", "index": index }))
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
        if seat != 0 && seat != 1 {
            return Some(Err("不正な席です".to_string()));
        }
        if state["phase"].as_str() == Some("finished") {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        next["phase"] = json!("finished");
        next["winner"] = json!(1 - seat);
        Some(Ok(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players() -> Vec<SeatInfo> {
        vec![
            SeatInfo {
                seat: 0,
                name: "A".into(),
            },
            SeatInfo {
                seat: 1,
                name: "B".into(),
            },
        ]
    }

    fn no_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    fn fleet() -> Value {
        json!([
            [0, 1, 2, 3, 4],
            [10, 11, 12, 13],
            [20, 21, 22],
            [30, 31, 32],
            [40, 41],
        ])
    }

    fn battle_state() -> Value {
        let mut rng = no_rng();
        let state = BATTLESHIP
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        let state = BATTLESHIP
            .apply_action(
                &state,
                0,
                &json!({"type": "placeShips", "ships": fleet()}),
                &mut rng,
            )
            .unwrap();
        BATTLESHIP
            .apply_action(
                &state,
                1,
                &json!({"type": "placeShips", "ships": fleet()}),
                &mut rng,
            )
            .unwrap()
    }

    #[test]
    fn placing_then_battle_starts() {
        let mut rng = no_rng();
        let state = BATTLESHIP
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("placing"));
        let state = BATTLESHIP
            .apply_action(
                &state,
                0,
                &json!({"type": "placeShips", "ships": fleet()}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("placing"));
        assert_eq!(
            BATTLESHIP
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "placeShips", "ships": fleet()}),
                    &mut rng,
                )
                .unwrap_err(),
            "既に配置済みです"
        );
        let state = BATTLESHIP
            .apply_action(
                &state,
                1,
                &json!({"type": "placeShips", "ships": fleet()}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["phase"], json!("battle"));
        assert_eq!(state["turn"], json!(0));
        assert_eq!(BATTLESHIP.phase_of(&state), "battle");
    }

    #[test]
    fn fleet_validation_errors_match_original() {
        let mut rng = no_rng();
        let state = BATTLESHIP
            .create_state(&players(), &Value::Null, &mut rng)
            .unwrap();
        let mut place = |ships: Value| {
            BATTLESHIP.apply_action(
                &state,
                0,
                &json!({"type": "placeShips", "ships": ships}),
                &mut rng,
            )
        };
        assert_eq!(
            place(json!([[0, 1]])).unwrap_err(),
            "艦はちょうど5隻配置してください"
        );
        assert_eq!(
            place(json!([
                [0, 1, 2, 3, 4],
                [10, 11, 12, 13],
                [20, 21, 22],
                [30, 31, 32],
                [40, 41, 42]
            ]))
            .unwrap_err(),
            "艦のサイズ構成が正しくありません（5・4・3・3・2）"
        );
        assert_eq!(
            place(json!([
                [0, 1, 2, 3, 4],
                [4, 11, 12, 13],
                [20, 21, 22],
                [30, 31, 32],
                [40, 41]
            ]))
            .unwrap_err(),
            "艦同士が重なっています"
        );
        // サイズ構成が正しく重なっている配置。
        assert_eq!(
            place(json!([
                [0, 1, 2, 3, 4],
                [0, 10, 20, 30],
                [20, 21, 22],
                [30, 31, 32],
                [40, 41]
            ]))
            .unwrap_err(),
            "艦同士が重なっています"
        );
        assert_eq!(
            place(json!([
                [0, 1, 2, 3, 5],
                [10, 11, 12, 13],
                [20, 21, 22],
                [30, 31, 32],
                [40, 41]
            ]))
            .unwrap_err(),
            "艦は連続したマスに配置してください"
        );
        assert_eq!(
            place(json!([
                [0, 1, 2, 3, 10],
                [20, 21, 22, 23],
                [30, 31, 32],
                [40, 41, 42],
                [50, 51]
            ]))
            .unwrap_err(),
            "艦は縦か横の一直線に配置してください"
        );
        assert_eq!(
            place(json!([
                [0, 1, 2, 3, 100],
                [10, 11, 12, 13],
                [20, 21, 22],
                [30, 31, 32],
                [40, 41]
            ]))
            .unwrap_err(),
            "盤面の範囲外に艦は配置できません"
        );
    }

    #[test]
    fn fire_hit_miss_turn_and_repeat_errors() {
        let mut rng = no_rng();
        let state = battle_state();
        // 相手の艦のある 0 は命中。
        let state = BATTLESHIP
            .apply_action(&state, 0, &json!({"type": "fire", "index": 0}), &mut rng)
            .unwrap();
        assert_eq!(
            state["lastShot"],
            json!({"seat": 0, "index": 0, "result": "hit"})
        );
        assert_eq!(state["turn"], json!(1));
        assert_eq!(
            BATTLESHIP
                .apply_action(&state, 0, &json!({"type": "fire", "index": 1}), &mut rng)
                .unwrap_err(),
            "手番ではありません"
        );
        // 99 は外れ。
        let state = BATTLESHIP
            .apply_action(&state, 1, &json!({"type": "fire", "index": 99}), &mut rng)
            .unwrap();
        assert_eq!(state["lastShot"]["result"], json!("miss"));
        assert_eq!(
            BATTLESHIP
                .apply_action(&state, 0, &json!({"type": "fire", "index": 0}), &mut rng)
                .unwrap_err(),
            "既に攻撃したマスです"
        );
        let view = BATTLESHIP.view_for(&state, 0);
        assert_eq!(view["opponent"]["shots"].as_array().unwrap().len(), 1);
        assert_eq!(view["opponent"]["afloatCount"], json!(5));
        assert_eq!(view["you"]["incoming"].as_array().unwrap().len(), 1);
        // 自分の艦の位置は自分にだけ見える（相手ビューには沈没分のみ）。
        let foe_view = BATTLESHIP.view_for(&state, 1);
        assert_eq!(foe_view["opponent"]["sunkShips"], json!([]));
    }

    #[test]
    fn sinking_all_ships_finishes_and_left_loses() {
        let mut rng = no_rng();
        let mut state = battle_state();
        // seat0 が seat1 の全艦を撃沈する。seat1 は空撃ちを繰り返す。
        let targets: Vec<i64> = fleet()
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s.as_array().unwrap().iter().map(|c| c.as_i64().unwrap()))
            .collect();
        let mut miss_pool = (50..100).filter(|i| !targets.contains(i));
        for (i, target) in targets.iter().enumerate() {
            state = BATTLESHIP
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "fire", "index": target}),
                    &mut rng,
                )
                .unwrap();
            if i + 1 < targets.len() {
                let m = miss_pool.next().unwrap();
                state = BATTLESHIP
                    .apply_action(&state, 1, &json!({"type": "fire", "index": m}), &mut rng)
                    .unwrap();
            }
        }
        assert_eq!(state["phase"], json!("finished"));
        assert_eq!(state["winner"], json!(0));
        assert!(BATTLESHIP.is_finished(&state));
        let view = BATTLESHIP.view_for(&state, 0);
        assert_eq!(view["opponent"]["afloatCount"], json!(0));
        assert_eq!(view["opponent"]["sunkShips"].as_array().unwrap().len(), 5);

        let state = battle_state();
        let left = BATTLESHIP.on_player_left(&state, 1).unwrap().unwrap();
        assert_eq!(left["winner"], json!(0));
        assert_eq!(left["phase"], json!("finished"));
    }

    #[test]
    fn parse_action_shapes() {
        assert!(BATTLESHIP.parse_action(&json!({"type": "fire"})).is_none());
        assert_eq!(
            BATTLESHIP.parse_action(&json!({"type": "fire", "index": 42})),
            Some(json!({"type": "fire", "index": 42}))
        );
        assert!(BATTLESHIP
            .parse_action(&json!({"type": "placeShips", "ships": [[0, "x"]]}))
            .is_none());
        assert!(BATTLESHIP.parse_action(&json!({"type": "nope"})).is_none());
    }
}
