//! 海戦ゲームの盤面（原本: web/app/games/battleship/BattleshipClient.tsx）。
//!
//! view.state の契約（サーバー側 battleship.rs の view_for）:
//!   phase: "placing" | "battle" | "finished"、turn / winner / lastShot、
//!   you: { ships: [{ cells, sunk }], incoming: [{ index, result }] }、
//!   opponent: { shots: [{ index, result }], sunkShips: number[][], afloatCount }、
//!   players。result は "hit" | "miss"（"sunk" も緩く受ける）。
//! 配置は { type: "placeShips", ships: number[][] }、射撃は { type: "fire", index }。
//!
//! 原本は three.js の BattleshipScene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする。
//! 逸脱: 原本の配置操作（左スワイプ=全消し／右スワイプ=ランダム配置／
//! 上スワイプ=確定）はスワイプ専用で DOM 盤面では再現できないため、
//! 原本の案内文にある語（全消し／ランダム配置／確定）を使ったボタンで代替した。
//! 配置盤のキーボード操作（Enter/Space）と useRoomJuice の演出は移植していない。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, state, GameBoard};
use crate::dom::{btn, clear, elc, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

const FLEET_SIZES: [i64; 5] = [5, 4, 3, 3, 2];

fn size_name(size: i64) -> &'static str {
    match size {
        5 => "戦艦",
        4 => "空母",
        3 => "巡洋艦・潜水艦",
        2 => "駆逐艦",
        _ => "",
    }
}

fn is_hit_result(result: &str) -> bool {
    result == "hit" || result == "sunk"
}

/// anchor から size マスの艦の cells（盤外は None）。原本 cellsFor と同じ。
fn cells_for(anchor: i64, size: i64, horizontal: bool) -> Option<Vec<i64>> {
    let row = anchor / 10;
    let col = anchor % 10;
    let mut cells = Vec::new();
    for i in 0..size {
        let r = if horizontal { row } else { row + i };
        let c = if horizontal { col + i } else { col };
        if r > 9 || c > 9 {
            return None;
        }
        cells.push(r * 10 + c);
    }
    Some(cells)
}

#[derive(Clone)]
struct PlacedShip {
    cells: Vec<i64>,
    size: i64,
}

#[derive(Default)]
struct BattleshipState {
    placed: Vec<PlacedShip>,
    horizontal: bool,
    selected_size: i64,
    local_error: String,
    finish_key: Option<String>,
    turn_key: Option<i64>,
    last_shot_key: Option<String>,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
}

#[derive(Default)]
pub struct BattleshipBoard {
    inner: Rc<RefCell<BattleshipState>>,
}

impl GameBoard for BattleshipBoard {
    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        {
            let mut st = self.inner.borrow_mut();
            if st.selected_size == 0 {
                st.selected_size = FLEET_SIZES[0];
                st.horizontal = true;
            }
            st.area = Some(area.clone());
            st.view = Some(view.clone());
            st.room = Some(room.clone());
        }
        render_inner(&self.inner);
    }
}

/// 未配置サイズ一覧（原本 remainingSizes）。
fn remaining_sizes(placed: &[PlacedShip]) -> Vec<i64> {
    let mut rest: Vec<i64> = FLEET_SIZES.to_vec();
    for ship in placed {
        if let Some(i) = rest.iter().position(|s| *s == ship.size) {
            rest.remove(i);
        }
    }
    rest
}

fn render_inner(st: &Rc<RefCell<BattleshipState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-muted", "海域を準備中…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let phase = state.get("phase").and_then(|v| v.as_str()).unwrap_or("");
    let turn = state.get("turn").and_then(|v| v.as_i64()).unwrap_or(0);

    // 選択中サイズが配置済みになったら次の未配置サイズへ寄せる（原本 useEffect）。
    {
        let mut s = st.borrow_mut();
        let rest = remaining_sizes(&s.placed);
        if !rest.contains(&s.selected_size) {
            s.selected_size = rest.first().copied().unwrap_or(0);
        }
    }

    // --- SE のタイミング（原本の useEffect 群） ---
    {
        let mut s = st.borrow_mut();
        if phase == "battle" {
            let prev = s.turn_key;
            s.turn_key = Some(turn);
            if prev.is_some() && prev != Some(turn) && turn == seat_me {
                play_se("turn");
            }
        }
        if let Some(shot) = state.get("lastShot").filter(|v| !v.is_null()) {
            let key = format!(
                "{}:{}:{}:{}",
                shot.get("seat").and_then(|v| v.as_i64()).unwrap_or(-1),
                shot.get("index").and_then(|v| v.as_i64()).unwrap_or(-1),
                shot.get("result").and_then(|v| v.as_str()).unwrap_or(""),
                turn
            );
            if s.last_shot_key.as_deref() != Some(key.as_str()) {
                s.last_shot_key = Some(key);
                let result = shot.get("result").and_then(|v| v.as_str()).unwrap_or("");
                if result == "sunk" {
                    play_se("bulkSuccess");
                } else if is_hit_result(result) {
                    play_se("coin");
                } else {
                    play_se("draw");
                }
            }
        }
        if phase == "finished" {
            let code = view
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if s.finish_key.as_deref() != Some(code.as_str()) {
                s.finish_key = Some(code);
                let winner = state.get("winner").cloned().unwrap_or(Value::Null);
                play_se(if winner.as_str() == Some("draw") {
                    "click"
                } else if winner.as_i64() == Some(seat_me) {
                    "win"
                } else {
                    "lose"
                });
            }
        }
    }

    let players = state
        .get("players")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let name_of = |seat: i64| -> String {
        players
            .iter()
            .find(|p| p.get("seat").and_then(|v| v.as_i64()) == Some(seat))
            .and_then(|p| {
                p.get("name")
                    .and_then(|v| v.as_str())
                    .map(|n| n.to_string())
            })
            .unwrap_or_else(|| format!("プレイヤー{}", seat + 1))
    };
    let opponent_name = players
        .iter()
        .find(|p| p.get("seat").and_then(|v| v.as_i64()) != Some(seat_me))
        .and_then(|p| {
            p.get("name")
                .and_then(|v| v.as_str())
                .map(|n| n.to_string())
        })
        .unwrap_or_else(|| "—".to_string());
    let turn_name = name_of(turn);
    let winner = state.get("winner").cloned().unwrap_or(Value::Null);
    let my_turn = phase == "battle" && turn == seat_me;

    if phase == "placing" {
        push(&area, &render_placing(st, &state, &room, &opponent_name));
        return;
    }

    // --- 戦闘 / 終了フェーズ ---
    let wrap = elc("div", "og-board-wrap");
    let banner_class = format!(
        "og-turn-banner{}{}",
        if my_turn { " og-turn-mine" } else { "" },
        if phase == "finished" {
            " juice-slide"
        } else if my_turn {
            " juice-pulse"
        } else {
            ""
        }
    );
    let banner = elc("div", &banner_class);
    banner.set_attribute("role", "status").ok();
    let banner_text = if phase == "finished" {
        if winner.as_str() == Some("draw") {
            "引き分け".to_string()
        } else if let Some(w) = winner.as_i64() {
            format!("勝者: {}", name_of(w))
        } else {
            "勝者: —".to_string()
        }
    } else if my_turn {
        "あなたの手番です。相手の海をタップして攻撃".to_string()
    } else {
        format!("{turn_name} の手番です（待機中）")
    };
    banner.set_text_content(Some(&banner_text));
    push(&wrap, &banner);

    // 自分の海
    let mut my_ship_cells: HashMap<i64, bool> = HashMap::new(); // index -> sunk
    let you_ships = state
        .pointer("/you/ships")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    for ship in &you_ships {
        let sunk = ship.get("sunk").and_then(|v| v.as_bool()).unwrap_or(false);
        if let Some(cells) = ship.get("cells").and_then(|v| v.as_array()) {
            for c in cells {
                if let Some(idx) = c.as_i64() {
                    my_ship_cells.insert(idx, sunk);
                }
            }
        }
    }
    let incoming: HashMap<i64, String> = state
        .pointer("/you/incoming")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| {
                    Some((
                        s.get("index")?.as_i64()?,
                        s.get("result")?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let last_shot = state.get("lastShot").filter(|v| !v.is_null()).cloned();
    let last_shot_index = last_shot
        .as_ref()
        .and_then(|s| s.get("index"))
        .and_then(|v| v.as_i64());
    let last_shot_seat = last_shot
        .as_ref()
        .and_then(|s| s.get("seat"))
        .and_then(|v| v.as_i64());

    let seas = elc("div", "og-bs-seas");
    let own_sea = elc("section", "og-bs-sea");
    push(&own_sea, &elt("h3", "og-bs-sea-title", "自分の海"));
    let own_board = elc("div", "og-bs-board");
    own_board.set_attribute("role", "grid").ok();
    own_board.set_attribute("aria-label", "自分の海").ok();
    for index in 0..100i64 {
        let ship = my_ship_cells.get(&index);
        let hit = incoming.get(&index);
        let class = format!(
            "og-cell og-bs-cell{}{}{}{}",
            if ship.is_some() {
                " og-bs-cell-ship"
            } else {
                ""
            },
            if ship == Some(&true) {
                " og-bs-cell-sunk"
            } else {
                ""
            },
            match hit {
                Some(r) if is_hit_result(r) => " og-bs-cell-hit",
                Some(_) => " og-bs-cell-miss",
                None => "",
            },
            if last_shot_index == Some(index)
                && last_shot_seat.is_some()
                && last_shot_seat != Some(seat_me)
            {
                " juice-pop"
            } else {
                ""
            }
        );
        let cell = elc("div", &class);
        cell.set_attribute("role", "gridcell").ok();
        let mut label = format!("{}行{}列", index / 10 + 1, index % 10 + 1);
        if ship.is_some() {
            label.push_str(" 艦あり");
        }
        if let Some(r) = hit {
            label.push_str(if is_hit_result(r) {
                " 被弾"
            } else {
                " 着水"
            });
        }
        cell.set_attribute("aria-label", &label).ok();
        if let Some(r) = hit {
            cell.set_text_content(Some(if is_hit_result(r) { "✕" } else { "・" }));
        }
        push(&own_board, &cell);
    }
    push(&own_sea, &own_board);
    let afloat_mine = you_ships
        .iter()
        .filter(|s| s.get("sunk").and_then(|v| v.as_bool()) != Some(true))
        .count();
    push(
        &own_sea,
        &elt("p", "og-muted", &format!("残り艦隊: {afloat_mine}隻")),
    );
    push(&seas, &own_sea);

    // 攻撃用の海
    let my_shots: HashMap<i64, String> = state
        .pointer("/opponent/shots")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| {
                    Some((
                        s.get("index")?.as_i64()?,
                        s.get("result")?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let sunk_enemy: HashSet<i64> = state
        .pointer("/opponent/sunkShips")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|cells| cells.as_array().cloned())
                .flatten()
                .filter_map(|v| v.as_i64())
                .collect()
        })
        .unwrap_or_default();
    let afloat_foe = state
        .pointer("/opponent/afloatCount")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);

    let foe_sea = elc("section", "og-bs-sea");
    push(
        &foe_sea,
        &elt(
            "h3",
            "og-bs-sea-title",
            &format!("攻撃用の海（相手: {opponent_name}、残り{afloat_foe}隻）"),
        ),
    );
    let foe_board = elc("div", "og-bs-board");
    foe_board.set_attribute("role", "grid").ok();
    foe_board.set_attribute("aria-label", "攻撃用の海").ok();
    for index in 0..100i64 {
        let result = my_shots.get(&index);
        let can_fire = my_turn && result.is_none();
        let class = format!(
            "og-cell og-bs-cell{}{}{}",
            if sunk_enemy.contains(&index) {
                " og-bs-cell-sunk"
            } else {
                ""
            },
            match result {
                Some(r) if is_hit_result(r) => " og-bs-cell-hit",
                Some(_) => " og-bs-cell-miss",
                None => "",
            },
            if last_shot_index == Some(index) {
                " og-cell-last juice-pop"
            } else {
                ""
            }
        );
        let cell = elc("div", &class);
        cell.set_attribute("role", "gridcell").ok();
        cell.set_attribute("tabindex", if can_fire { "0" } else { "-1" })
            .ok();
        cell.set_attribute("aria-disabled", if can_fire { "false" } else { "true" })
            .ok();
        let mut label = format!("{}行{}列", index / 10 + 1, index % 10 + 1);
        if let Some(r) = result {
            label.push_str(if is_hit_result(r) {
                " 命中"
            } else {
                " はずれ"
            });
        }
        cell.set_attribute("aria-label", &label).ok();
        set_style(
            &cell,
            if can_fire {
                "cursor:pointer"
            } else {
                "cursor:default"
            },
        );
        if let Some(r) = result {
            cell.set_text_content(Some(if is_hit_result(r) { "✕" } else { "・" }));
        }
        if can_fire {
            let room2 = room.clone();
            on_click(&cell, move || {
                play_se("play");
                room2.move_action(json!({ "type": "fire", "index": index }));
            });
        }
        push(&foe_board, &cell);
    }
    push(&foe_sea, &foe_board);
    push(&seas, &foe_sea);
    push(&wrap, &seas);
    push(&area, &wrap);
}

fn render_placing(
    st: &Rc<RefCell<BattleshipState>>,
    state: &Value,
    room: &RoomHandle,
    opponent_name: &str,
) -> Element {
    let (placed, horizontal, selected_size, local_error) = {
        let s = st.borrow();
        (
            s.placed.clone(),
            s.horizontal,
            s.selected_size,
            s.local_error.clone(),
        )
    };
    let confirmed = state
        .pointer("/you/ships")
        .and_then(|v| v.as_array())
        .map(|a| !a.is_empty())
        .unwrap_or(false);

    let wrap = elc("div", "og-board-wrap");
    let banner = elc("div", "og-turn-banner");
    banner.set_attribute("role", "status").ok();
    banner.set_text_content(Some(if confirmed {
        "配置を確定しました。相手の配置を待っています…"
    } else {
        "艦隊を配置してください"
    }));
    push(&wrap, &banner);
    push(
        &wrap,
        &elt(
            "p",
            "og-muted",
            &format!(
                "相手: {opponent_name}{}",
                if confirmed {
                    "（あなたの配置は確定済み）"
                } else {
                    ""
                }
            ),
        ),
    );

    if !confirmed {
        // 艦の選択
        let fleet = elc("div", "og-bs-fleet");
        fleet.set_attribute("role", "group").ok();
        fleet.set_attribute("aria-label", "配置する艦").ok();
        for size in FLEET_SIZES {
            let used_count = placed.iter().filter(|s| s.size == size).count();
            let total_count = FLEET_SIZES.iter().filter(|s| **s == size).count();
            let done = used_count >= total_count;
            let is_selected = selected_size == size && !done;
            let class = format!(
                "og-bs-ship-btn{}",
                if is_selected {
                    " og-bs-ship-selected"
                } else {
                    ""
                }
            );
            let mut label = format!("{}（{}マス）", size_name(size), size);
            if done {
                label.push_str(" 配置済み");
            } else if used_count > 0 {
                label.push_str(&format!(" {used_count}/{total_count}"));
            }
            let item = elc("div", &class);
            item.set_attribute("aria-pressed", if is_selected { "true" } else { "false" })
                .ok();
            if done {
                item.set_attribute("aria-disabled", "true").ok();
            }
            item.set_text_content(Some(&label));
            if !done {
                let st2 = st.clone();
                on_click(&item, move || {
                    st2.borrow_mut().selected_size = size;
                    render_inner(&st2);
                });
            }
            push(&fleet, &item);
        }
        // 向き切替（原本は div の og-btn）
        let orient = elc("div", "og-btn");
        orient
            .set_attribute("aria-pressed", if horizontal { "false" } else { "true" })
            .ok();
        orient.set_text_content(Some(if horizontal {
            "向き: 横 →"
        } else {
            "向き: 縦 ↓"
        }));
        {
            let st2 = st.clone();
            on_click(&orient, move || {
                let mut s = st2.borrow_mut();
                s.horizontal = !s.horizontal;
                drop(s);
                render_inner(&st2);
            });
        }
        push(&fleet, &orient);
        push(&wrap, &fleet);

        push(
            &wrap,
            &elt(
                "p",
                "og-muted",
                &format!(
                    "配置 {}/5隻。配置済みの艦をタップで取り消し。盤を左スワイプで全消し、右スワイプでランダム配置、上スワイプで確定。",
                    placed.len()
                ),
            ),
        );
        if !local_error.is_empty() {
            let err = elt("p", "og-error juice-shake", &local_error);
            err.set_attribute("role", "alert").ok();
            push(&wrap, &err);
        }

        // スワイプ代替ボタン（冒頭コメント参照）
        let actions = elc("div", "og-actions");
        let clear_btn = btn("og-btn", "全消し");
        {
            let st2 = st.clone();
            on_click(&clear_btn, move || {
                play_se("click");
                let mut s = st2.borrow_mut();
                s.placed.clear();
                s.local_error.clear();
                drop(s);
                render_inner(&st2);
            });
        }
        push(&actions, &clear_btn);
        let random_btn = btn("og-btn", "ランダム配置");
        {
            let st2 = st.clone();
            on_click(&random_btn, move || {
                random_place(&st2);
                render_inner(&st2);
            });
        }
        push(&actions, &random_btn);
        let confirm_btn = btn("og-btn og-btn-primary", "配置を確定");
        {
            let st2 = st.clone();
            let room2 = room.clone();
            on_click(&confirm_btn, move || {
                confirm_placement(&st2, &room2);
                render_inner(&st2);
            });
        }
        push(&actions, &confirm_btn);
        push(&wrap, &actions);
    }

    // 2D 配置盤
    let board = elc("div", "og-bs-board");
    board.set_attribute("role", "grid").ok();
    board
        .set_attribute(
            "aria-label",
            "自分の海（配置。左スワイプで全消し、右スワイプでランダム配置、上スワイプで確定）",
        )
        .ok();
    set_style(&board, "touch-action:none");
    let occupied: HashSet<i64> = placed
        .iter()
        .flat_map(|s| s.cells.iter().copied())
        .collect();
    let confirmed_cells: HashSet<i64> = state
        .pointer("/you/ships")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| s.get("cells").and_then(|v| v.as_array()).cloned())
                .flatten()
                .filter_map(|v| v.as_i64())
                .collect()
        })
        .unwrap_or_default();
    for index in 0..100i64 {
        let has_ship = if confirmed {
            confirmed_cells.contains(&index)
        } else {
            occupied.contains(&index)
        };
        let class = format!(
            "og-cell og-bs-cell{}",
            if has_ship {
                " og-bs-cell-ship juice-pop"
            } else {
                ""
            }
        );
        let cell = elc("div", &class);
        cell.set_attribute("role", "gridcell").ok();
        cell.set_attribute("tabindex", if confirmed { "-1" } else { "0" })
            .ok();
        cell.set_attribute("aria-disabled", if confirmed { "true" } else { "false" })
            .ok();
        let mut label = format!("{}行{}列", index / 10 + 1, index % 10 + 1);
        if has_ship {
            label.push_str(" 艦あり");
        }
        cell.set_attribute("aria-label", &label).ok();
        set_style(
            &cell,
            if confirmed {
                "cursor:default"
            } else {
                "cursor:pointer"
            },
        );
        if !confirmed {
            let st2 = st.clone();
            on_click(&cell, move || {
                try_place(&st2, index);
                render_inner(&st2);
            });
        }
        push(&board, &cell);
    }
    push(&wrap, &board);
    wrap
}

/// マスタップで配置／配置済み艦のタップで取り消し（原本 tryPlace）。
fn try_place(st: &Rc<RefCell<BattleshipState>>, anchor: i64) {
    let (placed, selected_size, horizontal) = {
        let s = st.borrow();
        (s.placed.clone(), s.selected_size, s.horizontal)
    };
    if let Some(pos) = placed.iter().position(|s| s.cells.contains(&anchor)) {
        play_se("click");
        let mut s = st.borrow_mut();
        s.placed.remove(pos);
        s.local_error.clear();
        return;
    }
    if selected_size == 0 {
        return;
    }
    let occupied: HashSet<i64> = placed
        .iter()
        .flat_map(|s| s.cells.iter().copied())
        .collect();
    let Some(cells) = cells_for(anchor, selected_size, horizontal) else {
        play_se("error");
        st.borrow_mut().local_error = "盤の外にはみ出します。".to_string();
        return;
    };
    if cells.iter().any(|c| occupied.contains(c)) {
        play_se("error");
        st.borrow_mut().local_error = "他の艦と重なります。".to_string();
        return;
    }
    play_se("play");
    let mut s = st.borrow_mut();
    s.local_error.clear();
    s.placed.push(PlacedShip {
        cells,
        size: selected_size,
    });
}

/// ランダム配置（原本 randomPlace）。
fn random_place(st: &Rc<RefCell<BattleshipState>>) {
    for _attempt in 0..200 {
        let mut used: HashSet<i64> = HashSet::new();
        let mut ships: Vec<PlacedShip> = Vec::new();
        let mut ok = true;
        for size in FLEET_SIZES {
            let mut ship_cells: Option<Vec<i64>> = None;
            for _t in 0..100 {
                if ship_cells.is_some() {
                    break;
                }
                let anchor = (js_sys::Math::random() * 100.0) as i64;
                let horizontal = js_sys::Math::random() < 0.5;
                if let Some(cells) = cells_for(anchor, size, horizontal) {
                    if !cells.iter().any(|c| used.contains(c)) {
                        ship_cells = Some(cells);
                    }
                }
            }
            let Some(cells) = ship_cells else {
                ok = false;
                break;
            };
            for c in &cells {
                used.insert(*c);
            }
            ships.push(PlacedShip { cells, size });
        }
        if ok {
            play_se("select");
            let mut s = st.borrow_mut();
            s.placed = ships;
            s.local_error.clear();
            return;
        }
    }
    st.borrow_mut().local_error =
        "ランダム配置に失敗しました。もう一度お試しください。".to_string();
}

/// 配置の確定（原本 confirmPlacement）。
fn confirm_placement(st: &Rc<RefCell<BattleshipState>>, room: &RoomHandle) {
    let placed = st.borrow().placed.clone();
    if !remaining_sizes(&placed).is_empty() {
        play_se("error");
        st.borrow_mut().local_error = "まだ配置が終わっていません。".to_string();
        return;
    }
    play_se("submit");
    let ships: Vec<Value> = placed
        .iter()
        .map(|s| Value::Array(s.cells.iter().map(|c| json!(c)).collect()))
        .collect();
    room.move_action(json!({ "type": "placeShips", "ships": ships }));
}
