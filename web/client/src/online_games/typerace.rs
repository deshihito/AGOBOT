//! タイピングレースの盤面（原本: web/app/games/typerace/TypeRaceClient.tsx）。
//!
//! view.state の契約（サーバー view_for）:
//!   phase racing: text が課題文、players[].progress は正しく打てた文字数（公開情報）
//!   phase reveal: lastResults に前ラウンドの順位と得点が入る
//!   phase finished: standings が付く
//! 進行は申告制: 正しい接頭辞の長さを { type: "progress", count } で送る。
//! 原本に 3D 盤面は無く、2D 盤面が正。
//!
//! 入力欄は再描画で内容とフォーカスが消えないよう、要素を状態に保持して
//! 毎回同じノードを付け直す。進捗の送信は原本どおり 300ms に1回まで、
//! tick（250ms）でも再評価して送り直す。move_action は成否を返さないため、
//! 送信済みマーカーは送信時点で進める（原本は成功時のみ進める点だけ異なる）。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement};

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{clear, el, elc, els, elt, push, set_style, text_input};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

/// サーバー側モジュール（typerace.rs の TR_TIME_LIMIT_MS）と一致させること。
const TR_TIME_LIMIT_MS: f64 = 60000.0;

#[derive(Default)]
struct TrState {
    finish_key: Option<String>,
    turn_key: Option<String>,
    complete_key: Option<String>,
    round_key: Option<String>,
    sent: i64,
    last_attempt_ms: f64,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
    input: Option<HtmlInputElement>,
    input_focus: bool,
}

#[derive(Default)]
pub struct TypeRaceBoard {
    inner: Rc<RefCell<TrState>>,
}

impl GameBoard for TypeRaceBoard {
    fn tick(&mut self, _area: &Element, _view: &Value, _room: &RoomHandle) {
        // 残り時間表示の更新と進捗送信の再評価（原本の100ms時計）。
        try_send(&self.inner);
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

fn f64_of(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(|x| x.as_f64()).unwrap_or(0.0)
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

/// typed が text の接頭辞と一致している長さ（最初に間違えた位置で止まる）。
fn correct_prefix(text: &[char], typed: &[char]) -> usize {
    let mut n = 0;
    while n < text.len() && n < typed.len() && typed[n] == text[n] {
        n += 1;
    }
    n
}

/// 正しい接頭辞が伸びていればサーバーへ申告する（300ms スロットル）。
fn try_send(st: &Rc<RefCell<TrState>>) {
    let (room, prefix) = {
        let s = st.borrow();
        let (Some(view), Some(room)) = (s.view.clone(), s.room.clone()) else {
            return;
        };
        let Some(state) = state(&view) else { return };
        if state.get("phase").and_then(|v| v.as_str()) != Some("racing") {
            return;
        }
        let text: Vec<char> = state
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .chars()
            .collect();
        let typed: Vec<char> = s
            .input
            .as_ref()
            .map(|i| i.value().chars().collect())
            .unwrap_or_default();
        let prefix = correct_prefix(&text, &typed) as i64;
        // サーバーが記録済みの進捗までは送信済みとして扱う。
        let server = state
            .pointer("/you/progress")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        (room, prefix.max(server))
    };
    let mut s = st.borrow_mut();
    if prefix > s.sent {
        // サーバー記録分までは送信なしでマーカーだけ進める。
        let server_progress = s
            .view
            .as_ref()
            .and_then(|v| state(v))
            .and_then(|stt| stt.pointer("/you/progress").and_then(|v| v.as_i64()))
            .unwrap_or(0);
        if prefix <= server_progress {
            s.sent = prefix;
            return;
        }
        let now = now_ms();
        if now - s.last_attempt_ms < 300.0 {
            return;
        }
        s.last_attempt_ms = now;
        s.sent = prefix;
        drop(s);
        room.move_action(json!({ "type": "progress", "count": prefix }));
    }
}

/// 入力欄（保持ノード）を用意する。初回だけ作る。
fn ensure_input(st: &Rc<RefCell<TrState>>) -> HtmlInputElement {
    if let Some(input) = st.borrow().input.clone() {
        return input;
    }
    let input = text_input("", "ここに課題文を入力");
    set_style(
        &input,
        "width:100%;font-size:18px;padding:10px 12px;border-radius:8px;border:1px solid var(--line);min-height:48px;margin-top:10px;font-family:ui-monospace, monospace;box-sizing:border-box",
    );
    input.set_attribute("aria-label", "タイピング入力").ok();
    input.set_attribute("autocomplete", "off").ok();
    input.set_attribute("autocapitalize", "off").ok();
    input.set_attribute("autocorrect", "off").ok();
    input.set_attribute("spellcheck", "false").ok();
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
            try_send(&st2);
            render_inner(&st2);
        });
    }
    st.borrow_mut().input = Some(input.clone());
    input
}

fn bar(ratio: f64) -> Element {
    let outer = els(
        "div",
        "",
        "height:8px;border-radius:4px;background:var(--soft);overflow:hidden;flex:1",
    );
    outer.set_attribute("aria-hidden", "true").ok();
    let inner = els(
        "div",
        "",
        &format!(
            "height:100%;width:{}%;background:var(--accent);transition:width 0.15s linear",
            ratio.clamp(0.0, 1.0) * 100.0
        ),
    );
    push(&outer, &inner);
    outer
}

fn render_inner(st: &Rc<RefCell<TrState>>) {
    let (area, view) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone()) {
            (Some(a), Some(v)) => (a, v),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-muted", "出題を待っています…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let phase = state.get("phase").and_then(|v| v.as_str()).unwrap_or("");
    let code = view
        .get("code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let you = state.get("you").cloned().unwrap_or(Value::Null);
    let players = state
        .get("players")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let round = i64_of(&state, "round");
    let text: Vec<char> = state
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .chars()
        .collect();
    let typed: Vec<char> = st
        .borrow()
        .input
        .as_ref()
        .map(|i| i.value().chars().collect())
        .unwrap_or_default();
    let prefix = correct_prefix(&text, &typed);

    // ラウンドが変わったら入力をリセットする（原本の roundKey 監視）。
    {
        let key = format!("{}:{}:{}", code, round, phase == "racing");
        let mut s = st.borrow_mut();
        if s.round_key.as_deref() != Some(key.as_str()) {
            s.round_key = Some(key);
            if let Some(input) = &s.input {
                input.set_value("");
            }
            s.sent = 0;
            s.last_attempt_ms = 0.0;
            if phase == "racing" {
                s.input_focus = true; // 原本の autoFocus 相当
            }
        }
    }

    // --- SE のタイミング（原本の useEffect 群） ---
    {
        let mut s = st.borrow_mut();
        if phase == "finished" && s.finish_key.as_deref() != Some(code.as_str()) {
            s.finish_key = Some(code.clone());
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
        if phase == "racing" {
            let key = format!("{}:{}", code, round);
            if s.turn_key.as_deref() != Some(key.as_str()) {
                s.turn_key = Some(key);
                play_se("turn");
            }
        }
        if bool_of(&you, "completed") {
            let key = format!("{}:{}:completed", code, round);
            if s.complete_key.as_deref() != Some(key.as_str()) {
                s.complete_key = Some(key);
                play_se("submit");
            }
        }
    }

    let root = els("div", "", "max-width:640px;margin:0 auto");

    // スコア行
    let score_row = elc("div", "og-score-row");
    score_row.set_attribute("role", "status").ok();
    for p in &players {
        let seat = i64_of(p, "seat");
        let mut label = p
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("?")
            .to_string();
        if seat == seat_me {
            label.push_str("（あなた）");
        }
        if bool_of(p, "left") {
            label.push_str("（退出）");
        }
        label.push_str(&format!(" ・ {}点", i64_of(p, "score")));
        push(&score_row, &elt("span", "og-score", &label));
    }
    push(&root, &score_row);

    let remaining = state
        .get("roundEndsAt")
        .and_then(|v| v.as_f64())
        .map(|d| (d - now_ms()).max(0.0));
    let head = els("p", "og-muted", "margin-top:8px");
    head.set_text_content(Some(&format!(
        "ラウンド {} / {}{}",
        round + 1,
        i64_of(&state, "totalRounds"),
        if phase == "racing" {
            match remaining {
                Some(ms) => format!(" ・ 残り {} 秒", (ms / 1000.0).ceil() as i64),
                None => String::new(),
            }
        } else {
            String::new()
        }
    )));
    push(&root, &head);
    if phase == "racing" {
        if let Some(ms) = remaining {
            let row = els("div", "", "display:flex;margin-top:4px");
            push(&row, &bar(ms / TR_TIME_LIMIT_MS));
            push(&root, &row);
        }
    }

    let can_type = phase == "racing" && !bool_of(&you, "completed") && !bool_of(&you, "left");
    if phase == "racing" || phase == "reveal" {
        let wrap = els("div", "juice-slide", "padding:12px 0 4px");
        // 課題文（1文字ずつ色付け）
        let my_progress = players
            .iter()
            .find(|p| i64_of(p, "seat") == seat_me)
            .map(|p| i64_of(p, "progress"))
            .unwrap_or(0);
        let tp = els(
            "p",
            "",
            "font-size:22px;line-height:1.7;letter-spacing:1px;font-family:ui-monospace, monospace;word-break:break-all",
        );
        tp.set_attribute(
            "aria-label",
            &format!("課題文: {}", text.iter().collect::<String>()),
        )
        .ok();
        for (i, ch) in text.iter().enumerate() {
            let typed_wrong = typed.get(i).map(|t| t != ch).unwrap_or(false);
            let done = (i as i64) < my_progress || i < prefix;
            let span = els(
                "span",
                "",
                &format!(
                    "color:{};{}font-weight:{}",
                    if typed_wrong {
                        "#d32f2f"
                    } else if done {
                        "#2e7d32"
                    } else {
                        "inherit"
                    },
                    if i == prefix && can_type {
                        "background:var(--accent-soft);"
                    } else {
                        ""
                    },
                    if done { 700 } else { 400 }
                ),
            );
            let shown = if typed_wrong {
                typed[i].to_string()
            } else if *ch == ' ' {
                "␣".to_string()
            } else {
                ch.to_string()
            };
            span.set_text_content(Some(&shown));
            push(&tp, &span);
        }
        push(&wrap, &tp);

        if phase == "racing" {
            if can_type {
                let input = ensure_input(st);
                push(&wrap, &input);
            } else {
                let p = els(
                    "p",
                    "og-muted juice-pop",
                    "text-align:center;margin-top:10px",
                );
                p.set_text_content(Some(if bool_of(&you, "left") {
                    "退出したため、このゲームには参加していません。"
                } else {
                    "完走しました！他の人の結果を待っています。"
                }));
                push(&wrap, &p);
            }
        }

        // 全員の進捗バー
        let rows = els("div", "", "margin-top:14px;display:grid;gap:6px");
        for p in &players {
            let seat = i64_of(p, "seat");
            let completed = bool_of(p, "completed");
            let row = els(
                "div",
                if completed && seat == seat_me {
                    "juice-pop"
                } else {
                    ""
                },
                "display:flex;align-items:center;gap:8px",
            );
            let name = els("span", "", "min-width:110px;font-size:13px");
            name.set_text_content(Some(&format!(
                "{}{}{}",
                p.get("name").and_then(|v| v.as_str()).unwrap_or("?"),
                if seat == seat_me {
                    "（あなた）"
                } else {
                    ""
                },
                if completed { " （完走）" } else { "" }
            )));
            push(&row, &name);
            push(&row, &bar(f64_of(p, "ratio")));
            let count = els("span", "", "font-size:13px;min-width:64px;text-align:right");
            count.set_text_content(Some(&format!(
                "{} / {} 字",
                i64_of(p, "progress"),
                i64_of(&state, "textLength")
            )));
            push(&row, &count);
            push(&rows, &row);
        }
        push(&wrap, &rows);

        push(
            &wrap,
            &elt(
                "p",
                "og-muted",
                "進捗は「正しく打てた文字数」の申告制です。入力した文字そのものは送信されません。",
            ),
        );
        if let Some(last) = wrap.last_element_child() {
            set_style(&last, "margin-top:10px;font-size:13px");
        }
        push(&root, &wrap);
    }

    if phase == "reveal" {
        if let Some(results) = state.get("lastResults").and_then(|v| v.as_array()) {
            let wrap = els("div", "juice-slide", "padding:4px 0");
            let title = els("h2", "", "text-align:center;font-size:18px");
            title.set_text_content(Some("ラウンド結果"));
            push(&wrap, &title);
            let mut sorted: Vec<Value> = results.clone();
            sorted.sort_by_key(|r| r.get("rank").and_then(|v| v.as_i64()).unwrap_or(99));
            let list = els("ul", "", "list-style:none;padding:0;margin:8px 0");
            for r in &sorted {
                let seat = i64_of(r, "seat");
                let rank = r.get("rank").and_then(|v| v.as_i64());
                let li = els(
                    "li",
                    "",
                    &format!(
                        "display:flex;justify-content:space-between;gap:12px;padding:6px 10px;border-radius:8px;{};font-weight:{}",
                        if rank == Some(1) {
                            "background:var(--accent-soft)"
                        } else {
                            ""
                        },
                        if rank == Some(1) { 700 } else { 400 }
                    ),
                );
                let name = players
                    .iter()
                    .find(|p| i64_of(p, "seat") == seat)
                    .and_then(|p| p.get("name").and_then(|v| v.as_str()))
                    .unwrap_or("?");
                let left = el("span");
                left.set_text_content(Some(&format!(
                    "{}{}{}",
                    rank.map(|rk| format!("{}位 ", rk)).unwrap_or_default(),
                    name,
                    if seat == seat_me {
                        "（あなた）"
                    } else {
                        ""
                    }
                )));
                push(&li, &left);
                let right = el("span");
                right.set_text_content(Some(&if bool_of(r, "completed") {
                    format!("完走 ・ +{}点", i64_of(r, "gained"))
                } else {
                    format!("{} 字で時間切れ", i64_of(r, "progress"))
                }));
                push(&li, &right);
                push(&list, &li);
            }
            push(&wrap, &list);
            push(&root, &wrap);
        }
    }

    if phase == "finished" {
        let wrap = els("div", "juice-slide", "padding:12px 0 4px");
        let title = els("h2", "juice-pulse", "text-align:center");
        title.set_text_content(Some("結果"));
        push(&wrap, &title);
        let list = els("ul", "", "list-style:none;padding:0;margin:12px 0");
        if let Some(rows) = state.get("standings").and_then(|v| v.as_array()) {
            for s in rows {
                let seat = i64_of(s, "seat");
                let Some(p) = players.iter().find(|p| i64_of(p, "seat") == seat) else {
                    continue;
                };
                let rank = i64_of(s, "rank");
                let li = els(
                    "li",
                    "",
                    &format!(
                        "display:flex;justify-content:space-between;gap:12px;padding:6px 10px;font-weight:{}",
                        if rank == 1 { 700 } else { 400 }
                    ),
                );
                let left = el("span");
                left.set_text_content(Some(&format!(
                    "{}位 {}{}{}",
                    rank,
                    p.get("name").and_then(|v| v.as_str()).unwrap_or("?"),
                    if seat == seat_me {
                        "（あなた）"
                    } else {
                        ""
                    },
                    if bool_of(p, "left") {
                        "（退出）"
                    } else {
                        ""
                    }
                )));
                push(&li, &left);
                push(
                    &li,
                    &elt("strong", "", &format!("{}点", i64_of(s, "score"))),
                );
                push(&list, &li);
            }
        }
        push(&wrap, &list);
        push(
            &wrap,
            &elt(
                "p",
                "og-muted",
                &format!(
                    "全{}ラウンドが終わりました。再戦は下のボタンからどうぞ。",
                    i64_of(&state, "totalRounds")
                ),
            ),
        );
        push(&root, &wrap);
    }

    push(&area, &root);

    // フォーカスの復元
    let s = st.borrow();
    if s.input_focus && can_type {
        if let Some(input) = &s.input {
            let html: Element = input.clone().into();
            if let Ok(html) = html.dyn_into::<HtmlElement>() {
                html.focus().ok();
            }
            let len = input.value().encode_utf16().count() as u32;
            input.set_selection_range(len, len).ok();
        }
    }
}
