//! しりとりの盤面（原本: web/app/games/shiritori/ShiritoriClient.tsx）。
//!
//! view.state の契約（サーバー view_for）:
//!   phase playing/finished、turn / turnEndsAt / requiredStart / history /
//!   you{alive,left,isTurn} / players{alive,left,isTurn} / winner / lastEvent
//! 提出は { type: "submit", word }。有効な単語はサーバー側の単語バンクにあるものだけ。
//! 原本に 3D 盤面は無く、2D 盤面が正。
//!
//! 入力欄は再描画で内容とフォーカスが消えないよう、フォーム要素ごと
//! 状態に保持して毎回同じノードを付け直す（tick の再描画でも保持される）。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlButtonElement, HtmlElement, HtmlInputElement};

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, el, els, elt, push, set_style, text_input};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

#[derive(Default)]
struct StState {
    prev_turn: Option<i64>,
    finish_key: Option<String>,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
    form: Option<Element>,
    input: Option<HtmlInputElement>,
    submit_btn: Option<HtmlButtonElement>,
    input_focus: bool,
}

#[derive(Default)]
pub struct ShiritoriBoard {
    inner: Rc<RefCell<StState>>,
}

impl GameBoard for ShiritoriBoard {
    fn tick(&mut self, _area: &Element, _view: &Value, _room: &RoomHandle) {
        // 残り時間表示の更新のため、保持したビューで描き直す（原本の250ms時計）。
        // 入力フォームは保持ノードを付け直すので内容は消えない。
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

fn i64_of(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}

fn bool_of(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()) == Some(true)
}

fn on_event<E, F>(target: &E, name: &str, f: F)
where
    E: AsRef<web_sys::EventTarget>,
    F: FnMut(Event) + 'static,
{
    let closure = Closure::wrap(Box::new(f) as Box<dyn FnMut(Event)>);
    target
        .as_ref()
        .add_event_listener_with_callback(name, closure.as_ref().unchecked_ref())
        .ok();
    closure.forget();
}

/// state.players から名前を引く（原本 nameOf: 自分は「あなた」）。
fn name_of(state: &Value, seat_me: i64, seat: i64) -> String {
    if seat == seat_me {
        return "あなた".to_string();
    }
    if let Some(players) = state.get("players").and_then(|v| v.as_array()) {
        for p in players {
            if i64_of(p, "seat") == seat {
                if let Some(name) = p.get("name").and_then(|v| v.as_str()) {
                    return name.to_string();
                }
            }
        }
    }
    format!("プレイヤー{}", seat + 1)
}

fn event_text(state: &Value, seat_me: i64, ev: &Value) -> Option<String> {
    let seat = i64_of(ev, "seat");
    let word = ev.get("word").and_then(|v| v.as_str()).unwrap_or("");
    match ev.get("kind").and_then(|v| v.as_str())? {
        "word" => Some(format!("{}: {}", name_of(state, seat_me, seat), word)),
        "n-foul" => Some(format!(
            "「{}」は「ン」で終わり！ {} は脱落しました",
            word,
            name_of(state, seat_me, seat)
        )),
        "timeout" => Some(format!(
            "{} は時間切れで脱落しました",
            name_of(state, seat_me, seat)
        )),
        "left" => Some(format!(
            "{} が退出しました（脱落）",
            name_of(state, seat_me, seat)
        )),
        _ => None,
    }
}

fn submit_word(st: &Rc<RefCell<StState>>) {
    let (room, value) = {
        let s = st.borrow();
        let value = s
            .input
            .as_ref()
            .map(|i| i.value().trim().to_string())
            .unwrap_or_default();
        (s.room.clone(), value)
    };
    if value.is_empty() {
        return;
    }
    play_se("play");
    if let Some(room) = room {
        room.move_action(json!({ "type": "submit", "word": value }));
    }
    // 原本は送信成功時にだけ入力を消す。move_action は成否を返さないため
    // 成功側に倒して消す（失敗時はルーム側エラーが表示される）。
    let s = st.borrow();
    if let Some(input) = &s.input {
        input.set_value("");
    }
    if let Some(b) = &s.submit_btn {
        b.set_disabled(true);
        set_style(b, BTN_STYLE_OFF);
    }
}

const BTN_STYLE_ON: &str = "padding:10px 20px;border-radius:999px;border:1px solid #8a90a3;background:#22304f;color:#fff;font-size:15px;font-weight:700;cursor:pointer;min-height:44px;opacity:1";
const BTN_STYLE_OFF: &str = "padding:10px 20px;border-radius:999px;border:1px solid #8a90a3;background:#22304f;color:#fff;font-size:15px;font-weight:700;cursor:pointer;min-height:44px;opacity:0.4";

/// 入力フォーム（保持ノード）を用意する。初回だけ作る。
fn ensure_form(st: &Rc<RefCell<StState>>) -> Element {
    if let Some(form) = st.borrow().form.clone() {
        return form;
    }
    let form = els("form", "", "display:flex;gap:8px");
    let input = text_input("", "");
    set_style(
        &input,
        "flex:1;min-height:44px;padding:8px 12px;border-radius:10px;border:1px solid #8a90a3;font-size:16px",
    );
    input.set_attribute("aria-label", "しりとりの単語").ok();
    input.set_attribute("autocomplete", "off").ok();

    let button = btn("", "出す");
    button.set_type("submit");
    set_style(&button, BTN_STYLE_OFF);
    button.set_disabled(true);

    {
        let st2 = st.clone();
        on_event(&input, "focus", move |_| {
            st2.borrow_mut().input_focus = true;
        });
    }
    {
        let st2 = st.clone();
        on_event(&input, "blur", move |_| {
            st2.borrow_mut().input_focus = false;
        });
    }
    {
        let st2 = st.clone();
        on_event(&input, "input", move |_| {
            let s = st2.borrow();
            if let (Some(input), Some(b)) = (&s.input, &s.submit_btn) {
                let empty = input.value().trim().is_empty();
                // 手番かどうかは render 側でも制御する。ここでは空判定だけ反映する。
                if empty {
                    b.set_disabled(true);
                    set_style(b, BTN_STYLE_OFF);
                }
            }
        });
    }
    {
        let st2 = st.clone();
        on_event(&form, "submit", move |ev| {
            ev.prevent_default();
            submit_word(&st2);
        });
    }
    push(&form, &input);
    push(&form, &button);
    let mut s = st.borrow_mut();
    s.input = Some(input);
    s.submit_btn = Some(button);
    s.form = Some(form.clone());
    form
}

fn render_inner(st: &Rc<RefCell<StState>>) {
    let (area, view) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone()) {
            (Some(a), Some(v)) => (a, v),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-notice", "対戦の開始を待っています…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let finished = bool_of(&state, "finished");
    let turn = i64_of(&state, "turn");
    let you = state.get("you").cloned().unwrap_or(Value::Null);
    let my_turn = !finished && bool_of(&you, "alive") && turn == seat_me;
    let code = view
        .get("code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    // --- SE のタイミング（原本の useEffect 群） ---
    {
        let mut s = st.borrow_mut();
        let prev = s.prev_turn.replace(turn);
        if prev.is_some()
            && prev != Some(turn)
            && turn == seat_me
            && !finished
            && bool_of(&you, "alive")
        {
            play_se("turn");
        }
        if finished && s.finish_key.as_deref() != Some(code.as_str()) {
            s.finish_key = Some(code.clone());
            let winner = state.get("winner").and_then(|v| v.as_i64());
            play_se(if winner == Some(seat_me) {
                "win"
            } else {
                "lose"
            });
        }
    }

    let root = el("div");

    // 状態行
    let remain_sec = state
        .get("turnEndsAt")
        .and_then(|v| v.as_f64())
        .map(|d| ((d - now_ms()) / 1000.0).ceil().max(0.0) as i64);
    let status = els(
        "p",
        if finished {
            "juice-slide"
        } else if my_turn {
            "juice-pulse"
        } else {
            ""
        },
        "font-weight:700;margin:4px 0 6px",
    );
    status.set_attribute("role", "status").ok();
    let status_text = if finished {
        match state.get("winner").and_then(|v| v.as_i64()) {
            Some(w) => format!("{} の勝ちです！", name_of(&state, seat_me, w)),
            None => "勝者なし".to_string(),
        }
    } else if turn == seat_me {
        "あなたの番です".to_string()
    } else {
        format!("{} の番です", name_of(&state, seat_me, turn))
    };
    status.set_text_content(Some(&status_text));
    if !finished {
        if let Some(sec) = remain_sec {
            let span = els(
                "span",
                "",
                &format!(
                    "margin-left:10px;color:{}",
                    if sec <= 5 { "#dc2626" } else { "#475569" }
                ),
            );
            span.set_text_content(Some(&format!("残り {} 秒", sec)));
            push(&status, &span);
        }
    }
    push(&root, &status);

    // 次の頭文字
    let next = els("p", "", "margin:0 0 10px;font-size:15px");
    next.set_text_content(Some("次の単語の最初は "));
    match state.get("requiredStart").and_then(|v| v.as_str()) {
        Some(rs) => {
            let strong = els("strong", "", "font-size:20px;color:#db2777");
            strong.set_text_content(Some(&format!("「{}」", rs)));
            push(&next, &strong);
        }
        None => {
            let strong = el("strong");
            strong.set_text_content(Some("自由"));
            push(&next, &strong);
        }
    }
    push(&root, &next);

    // 直近イベント
    if let Some(ev) = state.get("lastEvent").filter(|v| !v.is_null()) {
        if let Some(text) = event_text(&state, seat_me, ev) {
            let is_my_foul = ev.get("kind").and_then(|v| v.as_str()) == Some("n-foul")
                && i64_of(ev, "seat") == seat_me;
            let p = els(
                "p",
                if is_my_foul {
                    "juice-shake"
                } else {
                    "juice-pop"
                },
                "margin:0 0 12px;color:#475569;font-size:14px",
            );
            p.set_attribute("aria-live", "polite").ok();
            p.set_text_content(Some(&text));
            push(&root, &p);
        }
    }

    // プレイヤーチップ
    let chips = els(
        "div",
        "",
        "display:flex;flex-wrap:wrap;gap:6px;margin-bottom:12px",
    );
    if let Some(players) = state.get("players").and_then(|v| v.as_array()) {
        for p in players {
            let seat = i64_of(p, "seat");
            let alive = bool_of(p, "alive");
            let chip = els(
                "span",
                "",
                &format!(
                    "padding:4px 10px;border-radius:999px;border:{};background:{};opacity:{};font-size:13px;font-weight:{}",
                    if bool_of(p, "isTurn") && !finished {
                        "2px solid #db2777"
                    } else {
                        "1px solid #e2e8f0"
                    },
                    if alive { "#fff" } else { "#f1f5f9" },
                    if alive { 1.0 } else { 0.55 },
                    if seat == seat_me { 700 } else { 400 }
                ),
            );
            chip.set_text_content(Some(&format!(
                "{} {}{}",
                if alive { "○" } else { "✕" },
                name_of(&state, seat_me, seat),
                if bool_of(p, "left") {
                    "（退出）"
                } else {
                    ""
                }
            )));
            push(&chips, &chip);
        }
    }
    push(&root, &chips);

    // 履歴
    let history = state
        .get("history")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let hist_box = els(
        "div",
        "",
        "max-height:220px;overflow-y:auto;border:1px solid #e2e8f0;border-radius:10px;padding:8px 12px;margin-bottom:14px;background:#f8fafc",
    );
    hist_box.set_attribute("role", "log").ok();
    hist_box.set_attribute("aria-label", "しりとりの履歴").ok();
    if history.is_empty() {
        let p = elt("p", "", "まだ単語がありません。最初の単語は自由です。");
        set_style(&p, "margin:0;color:#94a3b8;font-size:14px");
        push(&hist_box, &p);
    } else {
        let list = els(
            "ol",
            "",
            "list-style:none;margin:0;padding:0;display:flex;flex-direction:column;gap:4px",
        );
        let last = history.len() - 1;
        for (i, h) in history.iter().enumerate() {
            let foul = bool_of(h, "foul");
            let li = els(
                "li",
                if i == last { "juice-pop" } else { "" },
                &format!(
                    "font-size:15px;color:{}",
                    if foul { "#dc2626" } else { "#1f2937" }
                ),
            );
            let who = els("span", "", "color:#64748b;font-size:13px");
            who.set_text_content(Some(&format!(
                "{}: ",
                name_of(&state, seat_me, i64_of(h, "seat"))
            )));
            push(&li, &who);
            let word = el("span");
            word.set_text_content(Some(&format!(
                "{}{}",
                h.get("word").and_then(|v| v.as_str()).unwrap_or(""),
                if foul { " （反則）" } else { "" }
            )));
            push(&li, &word);
            push(&list, &li);
        }
        push(&hist_box, &list);
    }
    push(&root, &hist_box);

    // 入力フォーム / 脱落表示
    if !finished && bool_of(&you, "alive") {
        let form = ensure_form(st);
        {
            let s = st.borrow();
            if let Some(input) = &s.input {
                input.set_disabled(!my_turn);
                let placeholder = match state.get("requiredStart").and_then(|v| v.as_str()) {
                    Some(rs) => format!("「{}」から始まる単語", rs),
                    None => "単語を入力（カタカナ）".to_string(),
                };
                input.set_placeholder(&placeholder);
            }
            if let Some(b) = &s.submit_btn {
                let empty = s
                    .input
                    .as_ref()
                    .map(|i| i.value().trim().is_empty())
                    .unwrap_or(true);
                let off = !my_turn || empty;
                b.set_disabled(off);
                set_style(b, if off { BTN_STYLE_OFF } else { BTN_STYLE_ON });
            }
        }
        push(&root, &form);
    } else if !finished {
        push(
            &root,
            &elt(
                "p",
                "og-notice",
                "あなたは脱落しました。最後まで見届けましょう。",
            ),
        );
    }

    let rules = elt(
        "p",
        "",
        "ルール: 使えるのは単語バンクにある言葉だけ。末尾の「ー」は除いた文字でつなぎ、小さい文字は大きい文字として扱います。「ン」で終わる言葉を出すと脱落、1ターンは30秒です。",
    );
    set_style(&rules, "color:#64748b;font-size:13px;margin-top:14px");
    push(&root, &rules);

    push(&area, &root);

    // 履歴を最下部へ（原本の scrollTop = scrollHeight）
    if let Ok(html) = hist_box.clone().dyn_into::<HtmlElement>() {
        html.set_scroll_top(html.scroll_height());
    }
    // フォーカスの復元（再描画でノードを付け直しても入力を続けられるように）
    let s = st.borrow();
    if s.input_focus {
        if let Some(input) = &s.input {
            if !input.disabled() {
                let html: Element = input.clone().into();
                if let Ok(html) = html.dyn_into::<HtmlElement>() {
                    html.focus().ok();
                }
                let len = input.value().encode_utf16().count() as u32;
                input.set_selection_range(len, len).ok();
            }
        }
    }
}
