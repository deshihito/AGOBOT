//! バーストの盤面（原本: web/app/games/burst/BurstClient.tsx）。
//!
//! view.state の契約（lib/online/games/burst.ts の viewFor）:
//!   phase selecting: 自分の手札だけ見える。他人の提出は submitted のみ（秘匿）
//!   phase choosing: 列を選ぶ必要がある人のみ pendingCard が自分に届く
//!   開示と配置は lastSteps / history で確認できる
//!   phase finished: standings が付く
//! 提出は { type: "play", card }、列の選択は { type: "takeRow", row }。
//!
//! 原本は three.js の BurstScene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, now_ms, player_name, state, GameBoard};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

/// サーバー側モジュール（lib/online/games/burst.ts）と一致させること。
const BU_SELECT_LIMIT_MS: f64 = 30000.0;

#[derive(Default)]
struct BurstState {
    selected: Option<i64>,
    finish_key: Option<String>,
    turn_key: Option<String>,
    choosing: bool,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
}

#[derive(Default)]
pub struct BurstBoard {
    inner: Rc<RefCell<BurstState>>,
}

impl GameBoard for BurstBoard {
    fn tick(&mut self, _area: &Element, _view: &Value, _room: &RoomHandle) {
        // 残り時間バーの更新のため、保持したビューで描き直す（原本の250ms時計）。
        render_inner(&self.inner);
    }

    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        {
            let mut st = self.inner.borrow_mut();
            st.area = Some(area.clone());
            st.view = Some(view.clone());
            st.room = Some(room.clone());
        }
        render_inner(&self.inner);
    }
}

fn render_inner(st: &Rc<RefCell<BurstState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-muted", "対戦の開始を待っています…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let phase = state.get("phase").and_then(|v| v.as_str()).unwrap_or("");
    let round = state.get("round").and_then(|v| v.as_i64()).unwrap_or(0);

    // --- SE のタイミング（原本の useEffect 群） ---
    {
        let mut s = st.borrow_mut();
        if phase == "finished" {
            let code = view
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if s.finish_key.as_deref() != Some(code.as_str()) {
                s.finish_key = Some(code);
                let my_rank = state
                    .get("standings")
                    .and_then(|v| v.as_array())
                    .and_then(|rows| {
                        rows.iter()
                            .find(|row| row.get("seat").and_then(|v| v.as_i64()) == Some(seat_me))
                    })
                    .and_then(|row| row.get("rank").and_then(|v| v.as_i64()));
                play_se(if my_rank == Some(1) { "win" } else { "click" });
            }
        }
        if phase == "selecting" {
            let key = format!(
                "{}:{}",
                view.get("code").and_then(|v| v.as_str()).unwrap_or(""),
                round
            );
            let prev = s.turn_key.take();
            let submitted = state
                .pointer("/you/submitted")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let left = state
                .pointer("/you/left")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if prev.is_some() && prev.as_deref() != Some(key.as_str()) && !submitted && !left {
                play_se("turn");
            }
            s.turn_key = Some(key);
            s.selected = None; // ラウンド/フェーズが変わったら選択を消す
        }
        let choosing_now = phase == "choosing"
            && state
                .pointer("/you/choosing")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
        if choosing_now && !s.choosing {
            play_se("turn");
        }
        s.choosing = choosing_now;
    }

    let root = els("div", "", "max-width:680px;margin:0 auto");

    // スコア行
    let score_row = elc("div", "og-score-row");
    score_row.set_attribute("role", "status").ok();
    if let Some(players) = state.get("players").and_then(|v| v.as_array()) {
        for p in players {
            let seat = p.get("seat").and_then(|v| v.as_i64()).unwrap_or(-1);
            let mut label = player_name(&view, seat);
            if seat == seat_me {
                label.push_str("（あなた）");
            }
            if p.get("left").and_then(|v| v.as_bool()) == Some(true) {
                label.push_str("（退出）");
            }
            label.push_str(&format!(
                " ・ ペナルティ {}点 ・ 手札{}枚",
                p.get("penalty").and_then(|v| v.as_i64()).unwrap_or(0),
                p.get("handCount").and_then(|v| v.as_i64()).unwrap_or(0)
            ));
            if phase == "selecting" {
                label.push_str(
                    if p.get("submitted").and_then(|v| v.as_bool()) == Some(true) {
                        " ・ 出した"
                    } else {
                        " ・ 考え中"
                    },
                );
            }
            push(&score_row, &elt("span", "og-score", &label));
        }
    }
    push(&root, &score_row);

    if phase == "finished" {
        let wrap = els("div", "juice-slide", "text-align:center;margin:16px 0");
        let title = els("p", "juice-pulse", "font-size:20px;font-weight:700");
        title.set_text_content(Some("対戦終了"));
        push(&wrap, &title);
        let list = els("ul", "", "list-style:none;padding:0");
        if let Some(rows) = state.get("standings").and_then(|v| v.as_array()) {
            for row in rows {
                let seat = row.get("seat").and_then(|v| v.as_i64()).unwrap_or(-1);
                let mut label = format!(
                    "{}位: {}",
                    row.get("rank").and_then(|v| v.as_i64()).unwrap_or(0),
                    player_name(&view, seat)
                );
                if seat == seat_me {
                    label.push_str("（あなた）");
                }
                label.push_str(&format!(
                    " ・ ペナルティ {}点",
                    row.get("penalty").and_then(|v| v.as_i64()).unwrap_or(0)
                ));
                let li = els("li", "", "margin:4px 0");
                li.set_text_content(Some(&label));
                push(&list, &li);
            }
        }
        push(&wrap, &list);
        push(&wrap, &elt("p", "og-muted", "再戦は下のボタンからどうぞ。"));
        push(&root, &wrap);
        push(&area, &root);
        return;
    }

    // ラウンド表示と残り時間バー
    let deadline = if phase == "choosing" {
        state.get("chooseEndsAt").and_then(|v| v.as_f64())
    } else {
        state.get("roundEndsAt").and_then(|v| v.as_f64())
    };
    let remaining_ms = deadline.map(|d| (d - now_ms()).max(0.0));
    let mut head = format!(
        "ラウンド {} / {}",
        round + 1,
        state
            .get("totalRounds")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
    );
    if let Some(ms) = remaining_ms {
        head.push_str(&format!(" ・ 残り {} 秒", (ms / 1000.0).ceil() as i64));
    }
    let head_el = els("p", "", "text-align:center;margin:12px 0 4px");
    head_el.set_text_content(Some(&head));
    push(&root, &head_el);
    if let Some(ms) = remaining_ms {
        let outer = els(
            "div",
            "",
            "height:6px;background:#eee;border-radius:3px;overflow:hidden;margin:0 0 10px",
        );
        outer.set_attribute("aria-hidden", "true").ok();
        let ratio = ms / BU_SELECT_LIMIT_MS;
        let inner = els(
            "div",
            "",
            &format!(
                "height:100%;width:{}%;background:#e6b93d",
                (ratio * 100.0).round() as i64
            ),
        );
        push(&outer, &inner);
        push(&root, &outer);
    }

    let you = state.get("you").cloned().unwrap_or(Value::Null);
    let can_play = phase == "selecting"
        && you.get("submitted").and_then(|v| v.as_bool()) != Some(true)
        && you.get("left").and_then(|v| v.as_bool()) != Some(true);
    let choosing_now = st.borrow().choosing;

    if choosing_now {
        let alert = els(
            "p",
            "juice-pulse",
            "text-align:center;font-weight:700;margin:10px 0",
        );
        alert.set_attribute("role", "alert").ok();
        alert.set_text_content(Some(&format!(
            "あなたの {} はどの列にも置けません。取る列を選んでください（時間切れでペナルティ最小の列を自動で取ります）。",
            you.get("pendingCard").and_then(|v| v.as_i64()).unwrap_or(0)
        )));
        push(&root, &alert);
    }

    // 2D 盤面（場の列＋手札）
    push(&root, &board_2d(st, &state, &you, can_play, &room));

    if can_play {
        let wrap = els("div", "", "text-align:center;margin-top:10px");
        let selected = st.borrow().selected;
        let label = match selected {
            Some(card) => format!("{card} を出す"),
            None => "カードを選んでください".to_string(),
        };
        let button = btn("og-btn og-btn-primary", &label);
        set_style(&button, "min-width:160px;min-height:48px");
        if selected.is_none() {
            button.set_disabled(true);
        }
        let room2 = room.clone();
        let st2 = st.clone();
        on_click(&button, move || {
            if let Some(card) = st2.borrow().selected {
                play_se("play");
                room2.move_action(json!({ "type": "play", "card": card }));
            }
        });
        push(&wrap, &button);
        push(&root, &wrap);
    } else if !choosing_now {
        let msg = if you.get("left").and_then(|v| v.as_bool()) == Some(true) {
            "退出したため、この対戦には参加していません。".to_string()
        } else if phase == "choosing" {
            "他のプレイヤーが取る列を選んでいます…".to_string()
        } else {
            format!(
                "あなたは {} を出しました。全員の提出を待っています…",
                you.get("yourCard").and_then(|v| v.as_i64()).unwrap_or(0)
            )
        };
        let p = els("p", "", "text-align:center;margin:10px 0");
        p.set_text_content(Some(&msg));
        push(&root, &p);
    }

    // 直近の配置結果
    let steps = state
        .get("lastSteps")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if !steps.is_empty() {
        let block = els(
            "div",
            "juice-slide",
            "margin-top:14px;border-top:1px solid var(--line, #ddd);padding-top:10px",
        );
        let h = els("p", "", "font-weight:700;margin:0 0 6px");
        h.set_text_content(Some("直近の配置結果"));
        push(&block, &h);
        let list = els("ul", "", "margin:0;padding-left:18px");
        for s in &steps {
            let seat = s.get("seat").and_then(|v| v.as_i64()).unwrap_or(-1);
            let mut label = format!(
                "{} の {} → 列{}",
                player_name(&view, seat),
                s.get("card").and_then(|v| v.as_i64()).unwrap_or(0),
                s.get("row").and_then(|v| v.as_i64()).unwrap_or(0) + 1
            );
            let took = s
                .get("took")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            if !took.is_empty() {
                let nums: Vec<String> = took
                    .iter()
                    .map(|v| v.as_i64().unwrap_or(0).to_string())
                    .collect();
                label.push_str(&format!(
                    "（{} を引き取り +{}点{}）",
                    nums.join("・"),
                    s.get("tookPenalty").and_then(|v| v.as_i64()).unwrap_or(0),
                    if s.get("forced").and_then(|v| v.as_bool()) == Some(true) {
                        "、列を選んで引き取り"
                    } else {
                        ""
                    }
                ));
            }
            let li = el("li");
            li.set_text_content(Some(&label));
            push(&list, &li);
        }
        push(&block, &list);
        push(&root, &block);
    }

    push(&area, &root);
}

fn board_2d(
    st: &Rc<RefCell<BurstState>>,
    state: &Value,
    you: &Value,
    can_play: bool,
    room: &RoomHandle,
) -> Element {
    let frag = el("div");
    let phase = state.get("phase").and_then(|v| v.as_str()).unwrap_or("");
    let choose_mode =
        you.get("choosing").and_then(|v| v.as_bool()) == Some(true) && phase == "choosing";

    // 場の列
    let rows_wrap = els("div", "", "display:grid;gap:6px;margin:8px 0");
    rows_wrap.set_attribute("role", "group").ok();
    rows_wrap.set_attribute("aria-label", "場の列").ok();
    if let Some(rows) = state.get("rows").and_then(|v| v.as_array()) {
        for (i, row) in rows.iter().enumerate() {
            let count = row.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
            let mut style = String::from(
                "display:flex;align-items:center;gap:6px;flex-wrap:wrap;padding:6px 8px;border:1px solid var(--line, #ddd);border-radius:8px",
            );
            if count >= 5 {
                style.push_str(";background:#fdf0ee");
            }
            let row_el = els("div", "", &style);
            let label = els("span", "", "font-weight:700;min-width:44px");
            label.set_text_content(Some(&format!("列{}", i + 1)));
            push(&row_el, &label);
            let cards = row
                .get("cards")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            for (j, card) in cards.iter().enumerate() {
                let value = card.as_i64().unwrap_or(0);
                let last = j + 1 == cards.len();
                let mut chip_style = String::from(
                    "display:inline-block;min-width:36px;text-align:center;padding:5px 4px;border-radius:6px;",
                );
                chip_style.push_str(if last {
                    "background:#3f7fbf;color:#fff;font-weight:700"
                } else {
                    "background:#e8eef5;font-weight:400"
                });
                let chip = els("span", "juice-pop", &chip_style);
                chip.set_text_content(Some(&value.to_string()));
                push(&row_el, &chip);
            }
            push(
                &row_el,
                &elt(
                    "span",
                    "og-muted",
                    &format!(
                        "{}枚 ・ 引き取ると {}点",
                        count,
                        row.get("penalty").and_then(|v| v.as_i64()).unwrap_or(0)
                    ),
                ),
            );
            if choose_mode {
                let take = btn("og-btn og-btn-primary", "この列を取る");
                set_style(&take, "min-height:44px");
                let room2 = room.clone();
                on_click(&take, move || {
                    play_se("play");
                    room2.move_action(json!({ "type": "takeRow", "row": i }));
                });
                push(&row_el, &take);
            }
            push(&rows_wrap, &row_el);
        }
    }
    push(&frag, &rows_wrap);

    // 手札（選択で盤面を描き直す。原本の state 更新→再描画と同じ）
    if can_play {
        let hand_wrap = els(
            "div",
            "",
            "display:flex;flex-wrap:wrap;gap:6px;justify-content:center;margin:10px 0",
        );
        hand_wrap.set_attribute("role", "group").ok();
        hand_wrap
            .set_attribute("aria-label", "出すカードを選ぶ")
            .ok();
        if let Some(hand) = you.get("hand").and_then(|v| v.as_array()) {
            for card in hand {
                let value = card.as_i64().unwrap_or(0);
                let is_selected = st.borrow().selected == Some(value);
                let b = btn(
                    if is_selected {
                        "og-btn og-btn-primary"
                    } else {
                        "og-btn"
                    },
                    &value.to_string(),
                );
                set_style(
                    &b,
                    "min-width:48px;min-height:52px;font-weight:700;font-size:16px",
                );
                b.set_attribute("aria-pressed", if is_selected { "true" } else { "false" })
                    .ok();
                let st2 = st.clone();
                on_click(&b, move || {
                    play_se("select");
                    st2.borrow_mut().selected = Some(value);
                    render_inner(&st2);
                });
                push(&hand_wrap, &b);
            }
        }
        push(&frag, &hand_wrap);
    }
    frag
}
