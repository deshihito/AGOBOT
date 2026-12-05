//! 計算レース の盤面（原本: web/app/games/calcrace/CalcRaceClient.tsx）。
//!
//! view.state の契約（サーバー側 online/calcrace.rs の view_for）:
//!   phase question: questionText と players[].solved のみ公開（提出値は一切渡らない）
//!   phase reveal: correctAnswer と players[].gained/winner が開示される
//!   phase finished: standings が付く
//! 回答は { type: "answer", value }。得点は各問題の最初の正解者だけが
//! 100 + 残り秒数×5 点を得る。不正解はその問題だけ 3 秒ロック。
//!
//! 原本は DOM 盤面のみ（3D なし）。回答入力欄は再描画（tick 含む）で
//! 入力内容とフォーカスが消えないよう、入力要素と回答ボタンは問題ごとに
//! 1 度だけ作り、以降は同じ要素を新しいツリーへ移して使い回す。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlButtonElement, HtmlInputElement};

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, elc, els, elt, on_click, push, set_style, text_input};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

/// サーバー側モジュール（online/calcrace.rs）と一致させること。
const CR_TIME_LIMIT_MS: f64 = 20000.0;
const CR_LOCK_MS: f64 = 3000.0;

#[derive(Default)]
struct CalcState {
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
    finish_key: Option<String>,
    turn_key: Option<String>,
    lock_key: Option<f64>,
    prev_phase: String,
    input: Option<HtmlInputElement>,
    button: Option<HtmlButtonElement>,
    input_key: String,
}

#[derive(Default)]
pub struct CalcRaceBoard {
    inner: Rc<RefCell<CalcState>>,
}

fn g(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}

fn b(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

fn styled(tag: &str, class: &str, css: &str, text: &str) -> Element {
    let e = els(tag, class, css);
    e.set_text_content(Some(text));
    e
}

/// 残り時間バー（原本 Bar）。
fn bar(ratio: f64) -> Element {
    let outer = els(
        "div",
        "",
        "height:8px;border-radius:4px;background:var(--soft);overflow:hidden;margin-top:8px",
    );
    outer.set_attribute("aria-hidden", "true").ok();
    let clamped = ratio.clamp(0.0, 1.0);
    let inner = els(
        "div",
        "",
        &format!(
            "height:100%;width:{}%;background:var(--accent);transition:width 0.2s linear",
            (clamped * 100.0).round() as i64
        ),
    );
    push(&outer, &inner);
    outer
}

/// 回答の送信（原本 submit）。検証エラーはルームのエラー表示へ出す。
fn submit_answer(st: &Rc<RefCell<CalcState>>) {
    let (room, raw) = {
        let s = st.borrow();
        let raw = s.input.as_ref().map(|i| i.value()).unwrap_or_default();
        (s.room.clone(), raw)
    };
    let Some(room) = room else { return };
    let trimmed = raw.trim();
    // 原本の Number(input) + Number.isInteger と同じ判定。
    let parsed: Option<i64> = if trimmed.is_empty() {
        None
    } else {
        trimmed
            .parse::<f64>()
            .ok()
            .filter(|v| v.fract() == 0.0 && v.abs() <= 999999.0)
            .map(|v| v as i64)
    };
    let Some(value) = parsed else {
        room.set_error("答えは整数で入力してください");
        return;
    };
    play_se("submit");
    room.move_action(json!({ "type": "answer", "value": value }));
}

/// 入力欄＋回答ボタンを作る（問題ごとに 1 度だけ）。
fn ensure_form(st: &Rc<RefCell<CalcState>>) {
    let need = st.borrow().input.is_none();
    if !need {
        return;
    }
    let input = text_input("", "答えを入力");
    input.set_type("number");
    input.set_attribute("inputmode", "numeric").ok();
    input.set_attribute("aria-label", "答え").ok();
    set_style(
        &input,
        "font-size:20px;padding:10px 12px;border-radius:8px;border:1px solid var(--line);width:180px;min-height:48px",
    );
    let st2 = st.clone();
    let closure = Closure::wrap(Box::new(move |e: web_sys::KeyboardEvent| {
        if e.key() == "Enter" {
            submit_answer(&st2);
        }
    }) as Box<dyn FnMut(web_sys::KeyboardEvent)>);
    input
        .add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref())
        .ok();
    closure.forget();

    let button = btn("classic-btn", "回答する");
    set_style(&button, "min-height:48px;font-size:16px;font-weight:700");
    let st3 = st.clone();
    on_click(&button, move || submit_answer(&st3));

    let mut s = st.borrow_mut();
    s.input = Some(input);
    s.button = Some(button);
}

impl GameBoard for CalcRaceBoard {
    fn tick(&mut self, _area: &Element, _view: &Value, _room: &RoomHandle) {
        // 残り時間バーとロック残り秒数の更新のため、保持したビューで描き直す。
        // 入力要素は ensure_form で作ったものを移して使うので入力は消えない。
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

fn render_inner(st: &Rc<RefCell<CalcState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state_v) = state(&view) else {
        push(&area, &elt("p", "og-muted", "出題を待っています…"));
        return;
    };
    let state_v = state_v.clone();
    let seat_me = my_seat(&view);
    let phase = state_v
        .get("phase")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let index = g(&state_v, "index");
    let total = g(&state_v, "totalQuestions");
    let you = state_v.get("you").cloned().unwrap_or(Value::Null);
    let players: Vec<Value> = state_v
        .get("players")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let code = view
        .get("code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    // --- SE のタイミング（原本の useEffect 群） ---
    {
        let mut s = st.borrow_mut();
        if phase == "finished" && s.finish_key.as_deref() != Some(code.as_str()) {
            s.finish_key = Some(code.clone());
            let my_rank = state_v
                .get("standings")
                .and_then(|v| v.as_array())
                .and_then(|rows| {
                    rows.iter()
                        .find(|row| g(row, "seat") == seat_me)
                        .map(|row| g(row, "rank"))
                });
            play_se(if my_rank == Some(1) { "win" } else { "click" });
        }
        if phase == "question" {
            let key = format!("{code}:{index}");
            if s.turn_key.as_deref() != Some(key.as_str()) {
                s.turn_key = Some(key);
                play_se("turn");
            }
        }
        if let Some(locked_until) = you.get("lockedUntil").and_then(|v| v.as_f64()) {
            if s.lock_key != Some(locked_until) {
                s.lock_key = Some(locked_until);
                play_se("error");
            }
        }
        if phase == "reveal" && s.prev_phase != "reveal" {
            if let Some(winner) = players.iter().find(|p| b(p, "winner")) {
                play_se(if g(winner, "seat") == seat_me {
                    "win"
                } else {
                    "click"
                });
            }
        }
        if !phase.is_empty() {
            s.prev_phase = phase.clone();
        }
        // 問題（またはフェーズ）が変わったら入力をリセットする（原本 roundKey）。
        let round_key = format!("{code}:{index}:{phase}");
        if s.input_key != round_key {
            s.input_key = round_key;
            if let Some(input) = &s.input {
                input.set_value("");
            }
        }
    }

    let root = els("div", "", "max-width:640px;margin:0 auto");

    // スコア行
    let score_row = elc("div", "og-score-row");
    score_row.set_attribute("role", "status").ok();
    for p in &players {
        let seat = g(p, "seat");
        let mut label = p
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("?")
            .to_string();
        if seat == seat_me {
            label.push_str("（あなた）");
        }
        if b(p, "left") {
            label.push_str("（退出）");
        }
        label.push_str(&format!(" ・ {}点", g(p, "score")));
        if phase == "question" && b(p, "solved") {
            label.push_str(" ・ 正解済み");
        }
        push(&score_row, &elt("span", "og-score", &label));
    }
    push(&root, &score_row);

    push(
        &root,
        &styled(
            "p",
            "og-muted",
            "margin-top:8px",
            &format!(
                "第 {} 問 / 全{}問 ・ 最初の正解者が得点（速いほど高得点）",
                index + 1,
                total
            ),
        ),
    );

    let now = now_ms();
    let locked_until = you.get("lockedUntil").and_then(|v| v.as_f64());
    let locked_ms = locked_until.map(|u| (u - now).max(0.0)).unwrap_or(0.0);
    let locked = locked_ms > 0.0;
    let can_answer = phase == "question" && !b(&you, "solved") && !b(&you, "left") && !locked;
    let remaining = state_v
        .get("questionEndsAt")
        .and_then(|v| v.as_f64())
        .map(|ends| (ends - now).max(0.0));

    if phase == "question" {
        let wrap = els("div", "", "padding:12px 0 4px");
        let q = styled(
            "div",
            "juice-slide",
            "text-align:center;font-size:44px;font-weight:800;line-height:1.2;min-height:56px",
            state_v
                .get("questionText")
                .and_then(|v| v.as_str())
                .unwrap_or("…"),
        );
        q.set_attribute("aria-live", "polite").ok();
        push(&wrap, &q);
        if let Some(ms) = remaining {
            push(&wrap, &bar(ms / CR_TIME_LIMIT_MS));
        }
        if b(&you, "left") {
            push(
                &wrap,
                &styled(
                    "p",
                    "og-muted",
                    "text-align:center",
                    "退出したため、このゲームには参加していません。",
                ),
            );
        } else if b(&you, "solved") {
            push(
                &wrap,
                &styled(
                    "p",
                    "og-muted juice-pop",
                    "text-align:center",
                    "正解済みです。他の人の正解を待っています。",
                ),
            );
        } else if locked {
            let p = styled(
                "p",
                "og-muted juice-shake",
                "text-align:center",
                &format!(
                    "不正解でした。あと {:.1} 秒で再挑戦できます。",
                    locked_ms / 1000.0
                ),
            );
            p.set_attribute("role", "status").ok();
            push(&p, &bar(locked_ms / CR_LOCK_MS));
            push(&wrap, &p);
        } else {
            ensure_form(st);
            let row = els(
                "div",
                "",
                "display:flex;gap:8px;justify-content:center;margin-top:14px;flex-wrap:wrap",
            );
            let (input, button) = {
                let s = st.borrow();
                (s.input.clone(), s.button.clone())
            };
            if let (Some(input), Some(button)) = (input, button) {
                button.set_disabled(!can_answer);
                push(&row, &input);
                push(&row, &button);
            }
            push(&wrap, &row);
        }
        push(&root, &wrap);
    }

    if phase == "reveal" {
        let wrap = els("div", "juice-slide", "padding:12px 0 4px");
        let head = els("p", "", "text-align:center;font-size:20px");
        let prefix = els("span", "", "");
        prefix.set_text_content(Some(&format!(
            "{} = ",
            state_v
                .get("questionText")
                .and_then(|v| v.as_str())
                .unwrap_or("…")
        )));
        push(&head, &prefix);
        let strong = styled(
            "strong",
            "juice-pop",
            "font-size:28px",
            &state_v
                .get("correctAnswer")
                .and_then(|v| v.as_i64())
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
        push(&head, &strong);
        push(&wrap, &head);
        let list = els("ul", "", "list-style:none;padding:0;margin:12px 0");
        for p in &players {
            let seat = g(p, "seat");
            let winner = b(p, "winner");
            let li = els(
                "li",
                if winner { "juice-pop" } else { "" },
                &format!(
                    "display:flex;justify-content:space-between;gap:12px;padding:6px 10px;border-radius:8px;{}font-weight:{}",
                    if winner { "background:var(--accent-soft);" } else { "" },
                    if winner { "700" } else { "400" }
                ),
            );
            let mut left_label = p
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("?")
                .to_string();
            if seat == seat_me {
                left_label.push_str("（あなた）");
            }
            if b(p, "left") {
                left_label.push_str("（退出）");
            }
            push(&li, &elt("span", "", &left_label));
            let mut right_label = if b(p, "solved") {
                "正解"
            } else {
                "不正解・未回答"
            }
            .to_string();
            let gained = g(p, "gained");
            if gained != 0 {
                right_label.push_str(&format!(" ・ +{gained}点"));
            }
            push(&li, &elt("span", "", &right_label));
            push(&list, &li);
        }
        push(&wrap, &list);
        push(&root, &wrap);
    }

    if phase == "finished" {
        let wrap = els("div", "juice-slide", "padding:12px 0 4px");
        push(
            &wrap,
            &styled("h2", "juice-pulse", "text-align:center", "結果"),
        );
        let list = els("ul", "", "list-style:none;padding:0;margin:12px 0");
        if let Some(rows) = state_v.get("standings").and_then(|v| v.as_array()) {
            for row in rows {
                let seat = g(row, "seat");
                let Some(p) = players.iter().find(|p| g(p, "seat") == seat) else {
                    continue;
                };
                let rank = g(row, "rank");
                let li = els(
                    "li",
                    "",
                    &format!(
                        "display:flex;justify-content:space-between;gap:12px;padding:6px 10px;font-weight:{}",
                        if rank == 1 { "700" } else { "400" }
                    ),
                );
                let mut left_label = format!(
                    "{}位 {}",
                    rank,
                    p.get("name").and_then(|v| v.as_str()).unwrap_or("?")
                );
                if seat == seat_me {
                    left_label.push_str("（あなた）");
                }
                if b(p, "left") {
                    left_label.push_str("（退出）");
                }
                push(&li, &elt("span", "", &left_label));
                let strong = elt("strong", "", &format!("{}点", g(row, "score")));
                push(&li, &strong);
                push(&list, &li);
            }
        }
        push(&wrap, &list);
        push(
            &wrap,
            &elt(
                "p",
                "og-muted",
                &format!("全{}問が終わりました。再戦は下のボタンからどうぞ。", total),
            ),
        );
        push(&root, &wrap);
    }

    push(&area, &root);
    let _ = room;
}
