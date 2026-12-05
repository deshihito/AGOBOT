//! ライアーズダイスの盤面（原本: web/app/games/liarsdice/LiarsDiceClient.tsx）。
//!
//! view.state の契約（サーバー weblib/online/liarsdice.rs の view_for）:
//!   you.dice は自分のダイスだけ。他人のダイスは個数（diceCount）しか
//!   公開されない。宣言へのアクションは { type: "bid", count, face } /
//!   { type: "challenge" }。チャレンジの開示結果は lastReveal
//!   （前のラウンドの全ダイスと実際の個数）。
//!   ルール: 1の目はワイルド。宣言は「個数を上げる」か「同じ個数で数字を上げる」。
//!
//! 原本は three.js の LiarsDiceScene3D を主にし、2D フォールバックは
//! 持たない（fallback は null で、自分のダイスはテキスト併記のみ）。
//! 本移植は盤面の意味を保つ DOM 表現で代替する: 自分のダイスは
//! DiceRow（⚀〜⚅ の文字ダイス）で描き、相手は個数表示のみとする。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlSelectElement};

use super::{my_seat, state, GameBoard};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

const DICE_FACES: [&str; 6] = ["⚀", "⚁", "⚂", "⚃", "⚄", "⚅"];

fn gi(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}
fn gb(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}
fn gnull(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(|x| x.as_i64())
}
fn arr(v: &Value, key: &str) -> Vec<Value> {
    v.get(key)
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default()
}

/// 原本 DiceRow（⚀〜⚅ を並べる）。
fn dice_row(dice: &[i64], size: i64, juice_class: &str) -> Element {
    let wrap = els("span", "", "display:inline-flex;gap:4px;flex-wrap:wrap");
    for d in dice {
        let face = DICE_FACES.get((d - 1) as usize).copied().unwrap_or("?");
        let span = els(
            "span",
            juice_class,
            &format!("font-size:{}px;line-height:1;display:inline-block", size),
        );
        span.set_attribute("role", "img").ok();
        span.set_attribute("aria-label", &format!("ダイス {}", d))
            .ok();
        span.set_text_content(Some(face));
        push(&wrap, &span);
    }
    wrap
}

#[derive(Default)]
struct LdState {
    count: i64,
    face: i64,
    bid_key: Option<String>,
    prev_turn: bool,
    finish_key: Option<String>,
    dice_sig: Option<String>,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
}

#[derive(Default)]
pub struct LiarsDiceBoard {
    inner: Rc<RefCell<LdState>>,
}

impl GameBoard for LiarsDiceBoard {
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

/// 現在の宣言より一段強い初期値（原本 suggestion）。
fn suggestion(state: &Value) -> (i64, i64) {
    let bid = state.get("currentBid").filter(|v| !v.is_null());
    match bid {
        None => (1, 2),
        Some(b) => {
            let count = gi(b, "count");
            let face = gi(b, "face");
            if face < 6 {
                (count, face + 1)
            } else {
                (count + 1, 2)
            }
        }
    }
}

fn make_select(st: &Rc<RefCell<LdState>>, is_count: bool, total_dice: i64) -> Element {
    let (count, face) = {
        let s = st.borrow();
        (s.count, s.face)
    };
    let select = el("select");
    set_style(&select, "min-height:44px;font-size:16px;padding:0 8px");
    let (options, current): (Vec<i64>, i64) = if is_count {
        ((1..=total_dice.max(1)).collect(), count)
    } else {
        (vec![2, 3, 4, 5, 6], face)
    };
    for n in options {
        let opt = el("option");
        opt.set_attribute("value", &n.to_string()).ok();
        let label = if is_count {
            format!("{}個", n)
        } else {
            format!("{} {}", n, DICE_FACES[(n - 1) as usize])
        };
        opt.set_text_content(Some(&label));
        if n == current {
            opt.set_attribute("selected", "").ok();
        }
        push(&select, &opt);
    }
    if let Ok(sel) = select.clone().dyn_into::<HtmlSelectElement>() {
        sel.set_value(&current.to_string());
    }
    {
        let st2 = st.clone();
        let closure = Closure::wrap(Box::new(move |event: web_sys::Event| {
            let Some(target) = event.target() else { return };
            let Ok(sel) = target.dyn_into::<HtmlSelectElement>() else {
                return;
            };
            if let Ok(n) = sel.value().parse::<i64>() {
                let mut s = st2.borrow_mut();
                if is_count {
                    s.count = n;
                } else {
                    s.face = n;
                }
            }
            render_inner(&st2);
        }) as Box<dyn FnMut(web_sys::Event)>);
        select
            .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    select
}

fn render_inner(st: &Rc<RefCell<LdState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-muted", "ダイスを待っています…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let phase = state
        .get("phase")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let round = gi(&state, "round");
    let total_dice = gi(&state, "totalDice");
    let current_seat = gi(&state, "currentSeat");
    let winner = gnull(&state, "winner");
    let you = state.get("you").cloned().unwrap_or(Value::Null);
    let players = arr(&state, "players");
    let bid = state.get("currentBid").filter(|v| !v.is_null()).cloned();
    let reveal = state.get("lastReveal").filter(|v| !v.is_null()).cloned();
    let my_dice: Vec<i64> = arr(&you, "dice")
        .iter()
        .map(|v| v.as_i64().unwrap_or(0))
        .collect();

    let name_of = |seat: i64| -> String {
        players
            .iter()
            .find(|p| gi(p, "seat") == seat)
            .and_then(|p| {
                p.get("name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| format!("プレイヤー{}", seat + 1))
    };

    let is_my_turn = phase == "bidding"
        && gb(&you, "isYourTurn")
        && !gb(&you, "left")
        && !gb(&you, "eliminated");

    // 宣言フォームの suggestion 同期＋SE（原本の useEffect 群）
    let (sug_count, sug_face) = suggestion(&state);
    {
        let mut s = st.borrow_mut();
        let bid_key = bid
            .as_ref()
            .map(|b| format!("{}:{}:{}", gi(b, "seat"), gi(b, "count"), gi(b, "face")));
        if s.bid_key != bid_key {
            s.bid_key = bid_key;
            s.count = sug_count;
            s.face = sug_face;
        }
        let was_turn = s.prev_turn;
        s.prev_turn = is_my_turn;
        if !was_turn && is_my_turn {
            play_se("turn");
        }
        if phase == "finished" {
            let code = view
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if s.finish_key.as_deref() != Some(code.as_str()) {
                s.finish_key = Some(code);
                play_se(if winner == Some(seat_me) {
                    "win"
                } else {
                    "lose"
                });
            }
        }
        if phase == "bidding" && !my_dice.is_empty() {
            let code = view
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let nums: Vec<String> = my_dice.iter().map(|d| d.to_string()).collect();
            let sig = format!("{}:{}:{}", code, round, nums.join(","));
            let prev = s.dice_sig.replace(sig.clone());
            if prev.is_some() && prev.as_deref() != Some(sig.as_str()) {
                play_se("draw");
            }
        }
    }
    let (sel_count, sel_face) = {
        let s = st.borrow();
        (s.count, s.face)
    };
    let can_raise = is_my_turn
        && sel_count >= 1
        && sel_count <= total_dice
        && (2..=6).contains(&sel_face)
        && bid.as_ref().map(|b| {
            sel_count > gi(b, "count") || (sel_count == gi(b, "count") && sel_face > gi(b, "face"))
        }) != Some(false);

    let root = els("div", "", "max-width:640px;margin:0 auto");

    // スコア行
    let score_row = elc("div", "og-score-row");
    score_row.set_attribute("role", "status").ok();
    for p in &players {
        let seat = gi(p, "seat");
        let mut label = String::new();
        if gb(p, "isCurrent") {
            label.push_str("▶ ");
        }
        label.push_str(p.get("name").and_then(|v| v.as_str()).unwrap_or(""));
        if seat == seat_me {
            label.push_str("（あなた）");
        }
        if gb(p, "left") {
            label.push_str("（退出）");
        } else if gb(p, "eliminated") {
            label.push_str("（脱落）");
        }
        label.push_str(&format!(" ・ ダイス {}個", gi(p, "diceCount")));
        push(&score_row, &elt("span", "og-score", &label));
    }
    push(&root, &score_row);

    push(
        &root,
        &elt(
            "p",
            "og-muted",
            "ルール：1の目はワイルドで、どの数字としても数えます。宣言は前の人より「個数を上げる」か「同じ個数で数字を上げる」こと。嘘だと思ったらチャレンジ。",
        ),
    );
    // 原本のルール文は marginTop:8 の og-muted
    if let Some(child) = root.last_element_child() {
        set_style(&child, "margin-top:8px");
    }

    if phase == "bidding" {
        let head = els("p", "", "font-weight:800;margin:10px 0 4px");
        head.set_text_content(Some(&format!(
            "第{}ラウンド ・ 場のダイス合計 {}個",
            round, total_dice
        )));
        push(&root, &head);

        let panel = els(
            "div",
            "",
            "border:2px solid #d8c9a3;border-radius:12px;padding:12px;background:#fffdf6;margin-bottom:12px",
        );
        push(&panel, &elt("p", "", "あなたのダイス"));
        if let Some(child) = panel.last_element_child() {
            set_style(&child, "margin:0 0 6px;font-weight:700");
        }
        if !my_dice.is_empty() {
            push(&panel, &dice_row(&my_dice, 30, "juice-flip"));
        } else {
            push(
                &panel,
                &elt(
                    "span",
                    "og-muted",
                    &format!(
                        "ダイスはありません（{}）",
                        if gb(&you, "left") { "退出" } else { "脱落" }
                    ),
                ),
            );
        }
        let bid_line = els("p", "", "margin:10px 0 0");
        match &bid {
            Some(b) => {
                bid_line.set_text_content(Some(&format!(
                    "現在の宣言：{}さんが「{} が {} 個」",
                    name_of(gi(b, "seat")),
                    gi(b, "face"),
                    gi(b, "count")
                )));
            }
            None => bid_line.set_text_content(Some("まだ宣言はありません。")),
        }
        push(&panel, &bid_line);
        let turn_line = els(
            "p",
            if is_my_turn { "juice-pulse" } else { "" },
            "margin:4px 0 0",
        );
        let turn_text = if is_my_turn {
            "あなたの手番です。宣言するか、チャレンジしてください。".to_string()
        } else {
            format!("{}さんの手番です。", name_of(current_seat))
        };
        turn_line.set_text_content(Some(&turn_text));
        push(&panel, &turn_line);
        push(&root, &panel);

        if is_my_turn {
            let form = els("div", "", "display:grid;gap:10px");
            let row1 = els(
                "div",
                "",
                "display:flex;gap:10px;flex-wrap:wrap;align-items:center",
            );
            let count_label = els("label", "", "font-weight:700");
            push(&count_label, &elt("span", "", "個数 "));
            push(&count_label, &make_select(st, true, total_dice));
            push(&row1, &count_label);
            let face_label = els("label", "", "font-weight:700");
            push(&face_label, &elt("span", "", "数字 "));
            push(&face_label, &make_select(st, false, total_dice));
            push(&row1, &face_label);
            push(
                &row1,
                &elt(
                    "span",
                    "og-muted",
                    &format!(
                        "例：いまは「{} が {} 個」以上が宣言できます",
                        sug_face, sug_count
                    ),
                ),
            );
            push(&form, &row1);

            let row2 = els("div", "", "display:flex;gap:10px;flex-wrap:wrap");
            let bid_btn = btn(
                "",
                &format!("「{} が {} 個」と宣言する", sel_face, sel_count),
            );
            set_style(
                &bid_btn,
                &format!(
                    "min-height:48px;padding:0 20px;border-radius:10px;border:2px solid #92400e;background:{};color:#111827;font-size:16px;font-weight:800;cursor:{}",
                    if can_raise { "#f59e0b" } else { "#e5e7eb" },
                    if can_raise { "pointer" } else { "default" }
                ),
            );
            if !can_raise {
                bid_btn.set_disabled(true);
            }
            {
                let room2 = room.clone();
                let st2 = st.clone();
                on_click(&bid_btn, move || {
                    let (c, f) = {
                        let s = st2.borrow();
                        (s.count, s.face)
                    };
                    play_se("play");
                    room2.move_action(json!({ "type": "bid", "count": c, "face": f }));
                });
            }
            push(&row2, &bid_btn);
            if bid.is_some() {
                let challenge_btn = btn("", "チャレンジ（嘘だ！）");
                set_style(&challenge_btn, "min-height:48px;padding:0 20px;border-radius:10px;border:2px solid #b91c1c;background:#ef4444;color:#fff;font-size:16px;font-weight:800;cursor:pointer");
                let room2 = room.clone();
                on_click(&challenge_btn, move || {
                    play_se("play");
                    room2.move_action(json!({ "type": "challenge" }));
                });
                push(&row2, &challenge_btn);
            }
            push(&form, &row2);
            if !can_raise {
                if let Some(b) = &bid {
                    push(
                        &form,
                        &elt(
                            "p",
                            "og-muted",
                            &format!(
                                "前の宣言（{} が {} 個）より強い宣言にしてください。",
                                gi(b, "face"),
                                gi(b, "count")
                            ),
                        ),
                    );
                    if let Some(child) = form.last_element_child() {
                        set_style(&child, "margin:0");
                    }
                }
            }
            push(&root, &form);
        }
    }

    // 開示結果
    if let Some(reveal) = &reveal {
        let rb = reveal.get("bid").cloned().unwrap_or(Value::Null);
        let actual = gi(reveal, "actual");
        let bid_count = gi(&rb, "count");
        let block = els(
            "div",
            "juice-slide",
            "border:2px solid #93c5fd;border-radius:12px;padding:12px;background:#eff6ff;margin-top:14px",
        );
        let head = els("p", "", "font-weight:800;margin:0 0 6px");
        head.set_text_content(Some(&format!(
            "第{}ラウンドの開示：{}さんの宣言「{} が {} 個」→ 実際は {} 個（{}）",
            gi(reveal, "round"),
            name_of(gi(&rb, "seat")),
            gi(&rb, "face"),
            bid_count,
            actual,
            if actual >= bid_count {
                "宣言どおり！"
            } else {
                "嘘でした"
            }
        )));
        push(&block, &head);
        let p = els("p", "", "margin:0 0 8px");
        p.set_text_content(Some(&format!(
            "{}さんのチャレンジで、{}さんがダイスを1個失いました。",
            name_of(gi(reveal, "challengerSeat")),
            name_of(gi(reveal, "loserSeat"))
        )));
        push(&block, &p);
        let list = els(
            "ul",
            "",
            "list-style:none;margin:0;padding:0;display:grid;gap:4px",
        );
        let dice_obj = reveal.get("dice").cloned().unwrap_or(Value::Null);
        for p in &players {
            let seat = gi(p, "seat");
            let dice: Vec<i64> = dice_obj
                .get(seat.to_string())
                .and_then(|v| v.as_array())
                .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
                .unwrap_or_default();
            if dice.is_empty() && dice_obj.get(seat.to_string()).is_none() {
                continue;
            }
            let li = els(
                "li",
                "",
                "font-size:14px;display:flex;gap:8px;align-items:center;flex-wrap:wrap",
            );
            let mut name_label = p
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if seat == seat_me {
                name_label.push_str("（あなた）");
            }
            name_label.push('：');
            let name_span = els("span", "", "font-weight:700");
            name_span.set_text_content(Some(&name_label));
            push(&li, &name_span);
            push(&li, &dice_row(&dice, 22, "juice-flip"));
            push(&list, &li);
        }
        push(&block, &list);
        push(&root, &block);
    }

    // 最終結果
    if phase == "finished" {
        if let Some(standings) = state.get("standings").and_then(|v| v.as_array()) {
            let block = els("div", "juice-slide", "margin-top:16px");
            let h = elc("h2", "juice-pulse");
            set_style(&h, "font-size:20px;margin:0 0 10px");
            h.set_text_content(Some("最終結果"));
            push(&block, &h);
            if let Some(w) = winner {
                let p = els("p", "", "font-weight:800");
                p.set_text_content(Some(&format!(
                    "優勝は {}{} さんです！",
                    name_of(w),
                    if w == seat_me { "（あなた）" } else { "" }
                )));
                push(&block, &p);
            }
            let mut sorted: Vec<Value> = standings.clone();
            sorted.sort_by_key(|s| gi(s, "rank"));
            let list = els(
                "ul",
                "",
                "list-style:none;margin:0;padding:0;display:grid;gap:8px",
            );
            for s in &sorted {
                let seat = gi(s, "seat");
                let rank = gi(s, "rank");
                let Some(p) = players.iter().find(|p| gi(p, "seat") == seat) else {
                    continue;
                };
                let li = els(
                    "li",
                    "",
                    &format!(
                        "display:flex;justify-content:space-between;padding:10px 14px;border-radius:10px;border:{};background:{};font-weight:700",
                        if seat == seat_me {
                            "2px solid #92400e"
                        } else {
                            "1px solid #e5e7eb"
                        },
                        if rank == 1 { "#fffbeb" } else { "#fff" }
                    ),
                );
                let mut label = format!(
                    "{}位 {}",
                    rank,
                    p.get("name").and_then(|v| v.as_str()).unwrap_or("")
                );
                if seat == seat_me {
                    label.push_str("（あなた）");
                }
                if gb(p, "left") {
                    label.push_str("（退出）");
                }
                push(&li, &elt("span", "", &label));
                let strong = el("strong");
                strong.set_text_content(Some(&format!("ダイス {}個", gi(p, "diceCount"))));
                push(&li, &strong);
                push(&list, &li);
            }
            push(&block, &list);
            push(
                &block,
                &elt("p", "og-muted", "再戦は下のボタンからどうぞ。"),
            );
            push(&root, &block);
        }
    }

    push(&area, &root);
}
