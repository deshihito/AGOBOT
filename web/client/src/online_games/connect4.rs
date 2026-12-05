//! 四目並べの盤面（原本: web/app/games/connect4/Connect4Client.tsx）。
//!
//! view.state の契約（サーバー側 connect4.rs の view_for）:
//!   board は 42 マス（row0=上、0=空き, 1=seat0, 2=seat1、-1=seat1 も許容）、
//!   turn / lastMove / winCells / finished / winner（席番号 | "draw" | null）/ players。
//! 着手は { type: "drop", col }。
//!
//! 原本は three.js の Connect4Scene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする。
//! useRoomJuice のヒットストップ／フラッシュ演出は移植していない。

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, state, GameBoard};
use crate::dom::{btn, clear, elc, elt, on_click, push};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

#[derive(Default)]
struct Connect4State {
    finish_key: Option<String>,
    turn_key: Option<i64>,
}

#[derive(Default)]
pub struct Connect4Board {
    inner: Rc<RefCell<Connect4State>>,
}

/// board の値を seat に変換する（空きは -1）。原本 cellSeat と同じ。
fn cell_seat(value: i64) -> i64 {
    match value {
        1 => 0,
        2 | -1 => 1,
        _ => -1,
    }
}

/// state.players から名前を引く（無ければ原本の `プレイヤー{seat+1}`）。
fn name_of(state: &Value, seat: i64) -> String {
    if let Some(players) = state.get("players").and_then(|v| v.as_array()) {
        for p in players {
            if p.get("seat").and_then(|v| v.as_i64()) == Some(seat) {
                if let Some(name) = p.get("name").and_then(|v| v.as_str()) {
                    return name.to_string();
                }
            }
        }
    }
    format!("プレイヤー{}", seat + 1)
}

impl GameBoard for Connect4Board {
    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        clear(area);
        let Some(state) = state(view) else {
            push(area, &elt("p", "og-muted", "盤面を待っています…"));
            return;
        };
        let state = state.clone();
        let seat_me = my_seat(view);
        let finished = state
            .get("finished")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let turn = state.get("turn").and_then(|v| v.as_i64()).unwrap_or(0);
        let board: Vec<i64> = state
            .get("board")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
            .unwrap_or_default();
        let last_move = state.get("lastMove").and_then(|v| v.as_i64());
        let win_set: HashSet<i64> = state
            .get("winCells")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();

        // --- SE のタイミング（原本の useEffect 群） ---
        {
            let mut st = self.inner.borrow_mut();
            if finished {
                let code = view
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if st.finish_key.as_deref() != Some(code.as_str()) {
                    st.finish_key = Some(code);
                    let winner = state.get("winner").cloned().unwrap_or(Value::Null);
                    play_se(if winner.as_str() == Some("draw") {
                        "click"
                    } else if winner.as_i64() == Some(seat_me) {
                        "win"
                    } else {
                        "lose"
                    });
                }
            } else {
                let prev = st.turn_key;
                st.turn_key = Some(turn);
                if prev.is_some() && prev != Some(turn) && turn == seat_me {
                    play_se("turn");
                }
            }
        }

        let my_turn = !finished && turn == seat_me;
        let turn_name = name_of(&state, turn);
        let winner = state.get("winner").cloned().unwrap_or(Value::Null);
        // 列が満杯かどうか（原本 columnFull: 最上段が埋まっているか）
        let column_full = |col: i64| -> bool {
            board
                .get(col as usize)
                .map(|v| cell_seat(*v) != -1)
                .unwrap_or(true)
        };

        let wrap = elc("div", "og-board-wrap");

        // 手番バナー
        let banner_class = format!(
            "og-turn-banner{}{}",
            if my_turn { " og-turn-mine" } else { "" },
            if finished {
                " juice-slide"
            } else if my_turn {
                " juice-pulse"
            } else {
                ""
            }
        );
        let banner = elc("div", &banner_class);
        banner.set_attribute("role", "status").ok();
        let banner_text = if finished {
            if winner.as_str() == Some("draw") {
                "引き分け".to_string()
            } else if let Some(w) = winner.as_i64() {
                format!("勝者: {}", name_of(&state, w))
            } else {
                "勝者: —".to_string()
            }
        } else if my_turn {
            "あなたの手番です。列を選んでください".to_string()
        } else {
            format!("{turn_name} の手番です（待機中）")
        };
        banner.set_text_content(Some(&banner_text));
        push(&wrap, &banner);

        // スコア行
        let score_row = elc("div", "og-score-row");
        if let Some(players) = state.get("players").and_then(|v| v.as_array()) {
            for p in players {
                let seat = p.get("seat").and_then(|v| v.as_i64()).unwrap_or(-1);
                let class = format!(
                    "og-score{}",
                    if turn == seat && !finished {
                        " og-score-turn"
                    } else {
                        ""
                    }
                );
                let span = elc("span", &class);
                let disc = elc("span", &format!("og-disc og-disc-{seat}"));
                disc.set_attribute("aria-hidden", "true").ok();
                push(&span, &disc);
                let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("");
                push(
                    &span,
                    &elt(
                        "span",
                        "",
                        &format!(
                            "{name}{}",
                            if seat == seat_me {
                                "（あなた）"
                            } else {
                                ""
                            }
                        ),
                    ),
                );
                push(&score_row, &span);
            }
        }
        push(&wrap, &score_row);

        // 2D 盤面（落下ボタン行＋盤）
        let frag = elc("div", "");
        let drop_row = elc("div", "og-c4-drop-row");
        for col in 0..7i64 {
            let b = btn("og-c4-drop-btn", "▼");
            b.set_attribute("aria-label", &format!("{}列目に落とす", col + 1))
                .ok();
            let enabled = my_turn && !column_full(col);
            if !enabled {
                b.set_disabled(true);
            } else {
                let room2 = room.clone();
                on_click(&b, move || {
                    play_se("play");
                    room2.move_action(json!({ "type": "drop", "col": col }));
                });
            }
            push(&drop_row, &b);
        }
        push(&frag, &drop_row);

        let board_el = elc("div", "og-c4-board");
        board_el.set_attribute("role", "grid").ok();
        board_el.set_attribute("aria-label", "四目並べ盤面").ok();
        for (index, value) in board.iter().enumerate() {
            let index = index as i64;
            let seat = cell_seat(*value);
            let col = index % 7;
            let class = format!(
                "og-cell og-c4-cell{}{}",
                if last_move == Some(index) {
                    " og-cell-last"
                } else {
                    ""
                },
                if win_set.contains(&index) {
                    " og-cell-win"
                } else {
                    ""
                }
            );
            let cell = btn(&class, "");
            cell.set_attribute("role", "gridcell").ok();
            let mut label = format!("{}行{}列", index / 7 + 1, col + 1);
            if seat >= 0 {
                label.push_str(if seat == 0 {
                    " 先手の石"
                } else {
                    " 後手の石"
                });
            }
            cell.set_attribute("aria-label", &label).ok();
            let enabled = my_turn && !column_full(col);
            if !enabled {
                cell.set_disabled(true);
            } else {
                let room2 = room.clone();
                on_click(&cell, move || {
                    play_se("play");
                    room2.move_action(json!({ "type": "drop", "col": col }));
                });
            }
            if seat >= 0 {
                let disc_class = format!(
                    "og-disc og-disc-{seat}{}{}",
                    if win_set.contains(&index) {
                        " og-disc-win"
                    } else {
                        ""
                    },
                    if last_move == Some(index) {
                        " juice-pop"
                    } else {
                        ""
                    }
                );
                let disc = elc("span", &disc_class);
                disc.set_attribute("aria-hidden", "true").ok();
                push(&cell, &disc);
            }
            push(&board_el, &cell);
        }
        push(&frag, &board_el);
        push(&wrap, &frag);

        push(area, &wrap);
    }
}
