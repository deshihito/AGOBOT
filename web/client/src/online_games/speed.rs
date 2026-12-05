//! スピードの盤面（原本: web/app/games/speed/SpeedClient.tsx）。
//!
//! view.state の契約（サーバー側 speed.rs の view_for）:
//!   you / opponent: { seat, name, hand（場札で公開）, stockCount, total, left }、
//!   centers: [{ top, count }]（中央2山）、connectReady: [bool, bool]、
//!   yourPlays: [{ handIndex, center }]、youCanConnect、finished、
//!   winner（席番号 | null）、connectCount、lastPlay、players。
//! 着手は { type: "play", handIndex, center } か { type: "connect" }（つなぎ札）。
//! 手番は無く、両者が同時に出せる。
//!
//! 原本は three.js の SpeedScene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする
//! （3D では下に分かれていた場札も、2D フォールバックと同じく一続きで描く）。
//! useRoomJuice のヒットストップ／フラッシュ演出は移植していない。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, state, GameBoard};
use crate::dom::{btn, clear, elc, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

const SUITS: [&str; 4] = ["♠", "♥", "♦", "♣"];

/// カード id から表示ラベルと赤黒（原本 cardText）。
fn card_text(id: i64) -> (String, bool) {
    let suit = SUITS.get((id / 13) as usize).copied().unwrap_or("♠");
    let rank = (id % 13) + 1;
    let rank_label = match rank {
        1 => "A".to_string(),
        11 => "J".to_string(),
        12 => "Q".to_string(),
        13 => "K".to_string(),
        _ => rank.to_string(),
    };
    (format!("{suit}{rank_label}"), suit == "♥" || suit == "♦")
}

/// カードの見た目（原本 CardFace のインラインスタイルそのまま）。
fn card_face(id: i64, small: bool) -> Element {
    let (label, red) = card_text(id);
    let style = format!(
        "display:inline-grid;place-items:center;min-width:{}px;height:{}px;padding:0 4px;border-radius:8px;border:2px solid #c9b489;background:#fffdf6;color:{};font-weight:800;font-size:{}px;line-height:1",
        if small { 40 } else { 52 },
        if small { 54 } else { 70 },
        if red { "#c0392b" } else { "#243447" },
        if small { 15 } else { 19 }
    );
    els("span", "", &style).also_text(&label)
}

trait AlsoText {
    fn also_text(self, text: &str) -> Element;
}
impl AlsoText for Element {
    fn also_text(self, text: &str) -> Element {
        self.set_text_content(Some(text));
        self
    }
}

#[derive(Default)]
struct SpeedState {
    selected: Option<i64>,
    finish_key: Option<String>,
    hand_key: String,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
}

#[derive(Default)]
pub struct SpeedBoard {
    inner: Rc<RefCell<SpeedState>>,
}

impl GameBoard for SpeedBoard {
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

fn hand_of(side: &Value) -> Vec<i64> {
    side.get("hand")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default()
}

fn render_inner(st: &Rc<RefCell<SpeedState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-muted", "盤面を待っています…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let finished = state
        .get("finished")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let you = state.get("you").cloned().unwrap_or(Value::Null);
    let opponent = state.get("opponent").cloned().unwrap_or(Value::Null);
    let you_hand = hand_of(&you);
    let opp_hand = hand_of(&opponent);

    // 場札が変わったら選択を消す（原本 useEffect: [view.code, hand.join]）
    {
        let mut s = st.borrow_mut();
        let key = format!(
            "{}:{}",
            view.get("code").and_then(|v| v.as_str()).unwrap_or(""),
            you_hand
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
        if s.hand_key != key {
            s.hand_key = key;
            s.selected = None;
        }
        if finished {
            let code = view
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if s.finish_key.as_deref() != Some(code.as_str()) {
                s.finish_key = Some(code);
                let winner = state.get("winner").and_then(|v| v.as_i64());
                play_se(if winner == Some(seat_me) {
                    "win"
                } else {
                    "lose"
                });
            }
        }
    }

    let your_plays = state
        .get("yourPlays")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let legal_centers_for = |hand_index: i64| -> Vec<i64> {
        your_plays
            .iter()
            .filter(|p| p.get("handIndex").and_then(|v| v.as_i64()) == Some(hand_index))
            .filter_map(|p| p.get("center").and_then(|v| v.as_i64()))
            .collect()
    };
    let selected = st.borrow().selected;
    let selected_legal: Vec<i64> = selected.map(&legal_centers_for).unwrap_or_default();
    let opp_seat = opponent.get("seat").and_then(|v| v.as_i64()).unwrap_or(-1);
    let connect_ready = state
        .get("connectReady")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let ready_at = |seat: i64| -> bool {
        connect_ready
            .get(seat as usize)
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    };
    let i_am_ready = ready_at(seat_me);
    let opp_ready = ready_at(opp_seat);
    let you_can_connect = state
        .get("youCanConnect")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let winner = state.get("winner").and_then(|v| v.as_i64());
    let winner_name = winner.map(|w| {
        state
            .get("players")
            .and_then(|v| v.as_array())
            .and_then(|ps| {
                ps.iter()
                    .find(|p| p.get("seat").and_then(|v| v.as_i64()) == Some(w))
                    .and_then(|p| {
                        p.get("name")
                            .and_then(|v| v.as_str())
                            .map(|n| n.to_string())
                    })
            })
            .unwrap_or_else(|| format!("プレイヤー{}", w + 1))
    });

    let wrap = elc("div", "og-board-wrap");

    // バナー（原本は finished 以外つねに og-turn-mine）
    let banner_class = format!(
        "og-turn-banner{}",
        if finished {
            " juice-slide"
        } else {
            " og-turn-mine"
        }
    );
    let banner = elc("div", &banner_class);
    banner.set_attribute("role", "status").ok();
    banner.set_text_content(Some(&if finished {
        format!(
            "勝者: {}",
            winner_name.clone().unwrap_or_else(|| "—".to_string())
        )
    } else {
        "同時進行です。出せる札はどんどん出してください。".to_string()
    }));
    push(&wrap, &banner);

    // スコア行
    let score_row = elc("div", "og-score-row");
    let opp_label = format!(
        "{}{} ・ 残り {} 枚（山札 {}）{}",
        opponent.get("name").and_then(|v| v.as_str()).unwrap_or(""),
        if opponent.get("left").and_then(|v| v.as_bool()) == Some(true) {
            "（退出）"
        } else {
            ""
        },
        opponent.get("total").and_then(|v| v.as_i64()).unwrap_or(0),
        opponent
            .get("stockCount")
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
        if opp_ready {
            " ・ つなぎ準備OK"
        } else {
            ""
        }
    );
    push(&score_row, &elt("span", "og-score", &opp_label));
    let you_label = format!(
        "{}（あなた） ・ 残り {} 枚（山札 {}）",
        you.get("name").and_then(|v| v.as_str()).unwrap_or(""),
        you.get("total").and_then(|v| v.as_i64()).unwrap_or(0),
        you.get("stockCount").and_then(|v| v.as_i64()).unwrap_or(0)
    );
    push(&score_row, &elt("span", "og-score", &you_label));
    push(&wrap, &score_row);

    // 相手の場札
    push(&wrap, &centered_muted("相手の場札", "4px 0 2px"));
    let opp_row = els(
        "div",
        "",
        "display:flex;gap:8px;justify-content:center;flex-wrap:wrap;min-height:54px",
    );
    for id in &opp_hand {
        let span = els("span", "juice-pop", "display:inline-flex");
        push(&span, &card_face(*id, true));
        push(&opp_row, &span);
    }
    if opp_hand.is_empty() {
        push(&opp_row, &elt("span", "og-muted", "場札なし"));
    }
    push(&wrap, &opp_row);

    // 中央の山
    push(
        &wrap,
        &centered_muted("中央の山（タップで出す）", "12px 0 2px"),
    );
    let centers_row = els("div", "", "display:flex;gap:16px;justify-content:center");
    let centers = state
        .get("centers")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    for (center, pile) in centers.iter().enumerate() {
        let center = center as i64;
        let can_here = selected.is_some() && selected_legal.contains(&center);
        let top = pile.get("top").and_then(|v| v.as_i64());
        let count = pile.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
        let style = format!(
            "display:grid;place-items:center;gap:4px;padding:10px;border-radius:12px;border:{};background:{};cursor:{};touch-action:manipulation",
            if can_here { "3px solid #46a758" } else { "2px solid #c9b489" },
            if can_here { "#eefbf0" } else { "#f3ead8" },
            if can_here { "pointer" } else { "default" }
        );
        let b = btn("", "");
        set_style(&b, &style);
        let mut label = format!("中央の山{}", center + 1);
        if let Some(t) = top {
            label.push_str(&format!(" 一番上は {}", card_text(t).0));
        }
        if can_here {
            label.push_str(" 出せます");
        }
        b.set_attribute("aria-label", &label).ok();
        if !can_here {
            b.set_disabled(true);
        }
        if let Some(t) = top {
            let flip = els("span", "juice-flip", "display:inline-grid");
            push(&flip, &card_face(t, false));
            push(&b, &flip);
        } else {
            push(&b, &elt("span", "og-muted", "（空）"));
        }
        let count_span = els("span", "", "font-size:12px;color:#6b5f45");
        count_span.set_text_content(Some(&format!("{count} 枚")));
        push(&b, &count_span);
        if can_here {
            let room2 = room.clone();
            let st2 = st.clone();
            on_click(&b, move || {
                if let Some(hand_index) = st2.borrow().selected {
                    play_se("play");
                    st2.borrow_mut().selected = None;
                    room2.move_action(
                        json!({ "type": "play", "handIndex": hand_index, "center": center }),
                    );
                }
            });
        }
        push(&centers_row, &b);
    }
    push(&wrap, &centers_row);

    // 直近の着手
    if let Some(lp) = state.get("lastPlay").filter(|v| !v.is_null()) {
        let card = lp.get("card").and_then(|v| v.as_i64()).unwrap_or(0);
        let who = if lp.get("seat").and_then(|v| v.as_i64()) == Some(seat_me) {
            "あなた".to_string()
        } else {
            opponent
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        };
        let p = els("p", "og-muted juice-slide", "text-align:center");
        p.set_text_content(Some(&format!(
            "{who} が {} を出しました",
            card_text(card).0
        )));
        push(&wrap, &p);
    }

    // あなたの場札
    push(
        &wrap,
        &centered_muted("あなたの場札（出せる札は枠が光ります）", "12px 0 2px"),
    );
    let hand_row = els(
        "div",
        "",
        "display:flex;gap:8px;justify-content:center;flex-wrap:wrap;min-height:70px",
    );
    for (hand_index, id) in you_hand.iter().enumerate() {
        let hand_index = hand_index as i64;
        let legal = legal_centers_for(hand_index);
        let playable = !finished && !legal.is_empty();
        let is_selected = selected == Some(hand_index);
        let outline = if is_selected {
            "3px solid #d9a41c"
        } else if playable {
            "3px solid #46a758"
        } else {
            "2px solid transparent"
        };
        let b = btn("juice-pop", "");
        set_style(
            &b,
            &format!(
                "padding:0;border:none;background:transparent;border-radius:10px;outline:{outline};outline-offset:2px;cursor:{};touch-action:manipulation",
                if !finished { "pointer" } else { "default" }
            ),
        );
        let (label_text, _) = card_text(*id);
        b.set_attribute(
            "aria-label",
            &format!(
                "場札 {label_text}{}",
                if playable { " 出せます" } else { "" }
            ),
        )
        .ok();
        b.set_attribute("aria-pressed", if is_selected { "true" } else { "false" })
            .ok();
        if finished {
            b.set_disabled(true);
        }
        push(&b, &card_face(*id, false));
        if !finished {
            let room2 = room.clone();
            let st2 = st.clone();
            on_click(&b, move || {
                on_hand_card(&st2, &room2, hand_index);
            });
        }
        push(&hand_row, &b);
    }
    if you_hand.is_empty() {
        push(&hand_row, &elt("span", "og-muted", "場札なし"));
    }
    push(&wrap, &hand_row);

    // つなぎ札
    let connect_wrap = els(
        "div",
        "",
        "display:flex;justify-content:center;margin-top:14px",
    );
    if finished {
        // 原本は null（何も出さない）
    } else if i_am_ready {
        let p = elt(
            "p",
            "og-muted",
            "つなぎ札の準備ができています。相手の準備を待っています…",
        );
        p.set_attribute("role", "status").ok();
        push(&connect_wrap, &p);
    } else if you_can_connect {
        let label = format!(
            "つなぎ札を出す{}",
            if opp_ready {
                "（相手は準備OK・今押すと新しい札が出ます）"
            } else {
                ""
            }
        );
        let b = btn("classic-btn", &label);
        let room2 = room.clone();
        on_click(&b, move || {
            play_se("click");
            room2.move_action(json!({ "type": "connect" }));
        });
        push(&connect_wrap, &b);
    } else {
        push(
            &connect_wrap,
            &elt(
                "p",
                "og-muted",
                "出せる札があります。つなぎ札は、両者とも出せなくなったときだけ使えます。",
            ),
        );
    }
    push(&wrap, &connect_wrap);

    let rule = els("p", "og-muted", "text-align:center");
    rule.set_text_content(Some(
        "中央の札とランクが±1つながり（K と A もつながります）の場札を出せます。出した分は山札から補充されます。場札と山札を先に全部無くした方が勝ちです。",
    ));
    push(&wrap, &rule);

    push(&area, &wrap);
}

fn centered_muted(text: &str, margin: &str) -> Element {
    els(
        "p",
        "og-muted",
        &format!("text-align:center;margin:{margin}"),
    )
    .also_text(text)
}

/// 場札タップ（原本 onHandCard）: 出せる山が1つなら即出し、2つなら選択、
/// 出せない札は選択の切り替えだけ行う。
fn on_hand_card(st: &Rc<RefCell<SpeedState>>, room: &RoomHandle, hand_index: i64) {
    let view = st.borrow().view.clone();
    let Some(view) = view else { return };
    let Some(state) = state(&view) else { return };
    if state.get("finished").and_then(|v| v.as_bool()) == Some(true) {
        return;
    }
    let legal: Vec<i64> = state
        .get("yourPlays")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter(|p| p.get("handIndex").and_then(|v| v.as_i64()) == Some(hand_index))
                .filter_map(|p| p.get("center").and_then(|v| v.as_i64()))
                .collect()
        })
        .unwrap_or_default();
    if legal.len() == 1 {
        play_se("play");
        st.borrow_mut().selected = None;
        room.move_action(json!({ "type": "play", "handIndex": hand_index, "center": legal[0] }));
        render_inner(st);
        return;
    }
    if legal.len() >= 2 {
        play_se("select");
    }
    {
        let mut s = st.borrow_mut();
        s.selected = if s.selected == Some(hand_index) {
            None
        } else {
            Some(hand_index)
        };
    }
    render_inner(st);
}
