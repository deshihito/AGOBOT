//! リバーシの盤面（原本: web/app/games/reversi/ReversiClient.tsx）。
//!
//! view.state の契約（サーバー側 reversi.rs の view_for）:
//!   board は 64 マス（0=空き, 1=seat0, 2=seat1、-1=seat1 も許容）、
//!   turn / yourLegalMoves / counts [n0, n1] / lastMove / lastPass /
//!   finished / winner（席番号 | "draw" | null）/ players。
//! 着手は { type: "place", index }、パスは { type: "pass" }。
//!
//! 原本は three.js の ReversiScene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする。
//! 反転アニメーション（og-disc-flipping）は前回盤面との差分で付け、
//! 原本の 800ms タイマーによる解除は行わず次の描画まで保持する点が異なる。
//! JuiceHit のヒットマーク演出は移植していない。

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, state, GameBoard};
use crate::dom::{btn, clear, elc, els, elt, on_click, push};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

#[derive(Default)]
struct ReversiState {
    finish_key: Option<String>,
    turn_key: Option<i64>,
    prev_board: Option<Vec<i64>>,
    flipped: HashSet<i64>,
}

#[derive(Default)]
pub struct ReversiBoard {
    inner: Rc<RefCell<ReversiState>>,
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

impl GameBoard for ReversiBoard {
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

        // --- SE のタイミング（原本の useEffect 群） ---
        {
            let mut st = self.inner.borrow_mut();
            // 前回盤面と比較し、色が変わった石を反転対象にする。
            if let Some(prev) = st.prev_board.clone() {
                let mut next = HashSet::new();
                for i in 0..64usize {
                    let a = prev.get(i).map(|v| cell_seat(*v)).unwrap_or(-1);
                    let b = board.get(i).map(|v| cell_seat(*v)).unwrap_or(-1);
                    if a >= 0 && b >= 0 && a != b {
                        next.insert(i as i64);
                    }
                }
                if !next.is_empty() {
                    st.flipped = next;
                }
            }
            st.prev_board = Some(board.clone());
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
        let flipped = self.inner.borrow().flipped.clone();

        let my_turn = !finished && turn == seat_me;
        let legal: HashSet<i64> = state
            .get("yourLegalMoves")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();
        let turn_name = name_of(&state, turn);
        let winner = state.get("winner").cloned().unwrap_or(Value::Null);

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
            "あなたの手番です".to_string()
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
                let count = state
                    .get("counts")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.get(seat as usize))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let text_node = elt(
                    "span",
                    "",
                    &format!(
                        "{name}{}: {count}",
                        if seat == seat_me {
                            "（あなた）"
                        } else {
                            ""
                        }
                    ),
                );
                push(&span, &text_node);
                push(&score_row, &span);
            }
        }
        push(&wrap, &score_row);

        // パス通知
        let last_pass = state.get("lastPass").cloned().unwrap_or(Value::Null);
        let pass_shown = !last_pass.is_null() && last_pass.as_bool() != Some(false);
        if pass_shown && !finished {
            push(
                &wrap,
                &elt("p", "og-notice-inline", "置ける場所がなく、パスしました。"),
            );
        }

        // 2D 盤面
        let board_el = elc("div", "og-reversi-board");
        board_el.set_attribute("role", "grid").ok();
        board_el.set_attribute("aria-label", "リバーシ盤面").ok();
        for (index, value) in board.iter().enumerate() {
            let index = index as i64;
            let seat = cell_seat(*value);
            let is_legal = my_turn && seat == -1 && legal.contains(&index);
            let class = format!(
                "og-cell og-reversi-cell juice-pressable{}",
                if last_move == Some(index) {
                    " og-cell-last"
                } else {
                    ""
                }
            );
            let cell = btn(&class, "");
            cell.set_attribute("role", "gridcell").ok();
            let mut label = format!("{}行{}列", index / 8 + 1, index % 8 + 1);
            if seat >= 0 {
                label.push_str(if seat == 0 { " 黒" } else { " 白" });
            } else if is_legal {
                label.push_str(" 置けます");
            }
            cell.set_attribute("aria-label", &label).ok();
            if !is_legal {
                cell.set_disabled(true);
            }
            if seat >= 0 {
                let is_flipping = flipped.contains(&index);
                let disc_class = format!(
                    "og-disc og-disc-{seat}{}{}",
                    if last_move == Some(index) {
                        " juice-pop"
                    } else {
                        ""
                    },
                    if is_flipping { " og-disc-flipping" } else { "" }
                );
                let disc = elc("span", &disc_class);
                disc.set_attribute("aria-hidden", "true").ok();
                if is_flipping {
                    if let Some(lm) = last_move {
                        let delay = ((index / 8 - lm / 8).abs() + (index % 8 - lm % 8).abs()) * 45;
                        disc.set_attribute("style", &format!("animation-delay:{delay}ms"))
                            .ok();
                    }
                }
                push(&cell, &disc);
            } else if is_legal {
                let dot = elc("span", "og-legal-dot");
                dot.set_attribute("aria-hidden", "true").ok();
                push(&cell, &dot);
            }
            if is_legal {
                let room2 = room.clone();
                on_click(&cell, move || {
                    play_se("play");
                    room2.move_action(json!({ "type": "place", "index": index }));
                });
            }
            push(&board_el, &cell);
        }
        let board_wrap = els(
            "div",
            "",
            "position:relative;width:min(94vw, 560px);margin:0 auto",
        );
        push(&board_wrap, &board_el);
        push(&wrap, &board_wrap);

        // パスボタン（自分の手番で合法手が無いときだけ）
        if my_turn && legal.is_empty() {
            let actions = elc("div", "og-actions");
            let pass_btn = btn("og-btn og-btn-primary", "置ける場所がないのでパス");
            let room2 = room.clone();
            on_click(&pass_btn, move || {
                play_se("click");
                room2.move_action(json!({ "type": "pass" }));
            });
            push(&actions, &pass_btn);
            push(&wrap, &actions);
        }

        push(area, &wrap);
    }
}
