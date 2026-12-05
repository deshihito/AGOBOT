//! ワードバスケットの盤面（原本: web/app/games/wordbasket/WordBasketClient.tsx）。
//!
//! view.state の契約（サーバー view_for）:
//!   phase prompt: お題（カテゴリ＋頭文字）と players[].answered のみ公開、採用単語は秘匿
//!   phase reveal: players[].word/gained/first が開示される
//!   phase finished: standings が付く
//! 検証は形式ルールのみ。送信は { type: "submit", word }。
//! 形式違いの理由は you.notice に届き、you.lockedUntil の間は再送できない。
//! 原本に 3D 盤面は無く、2D 盤面が正。
//!
//! 入力欄は再描画で内容とフォーカスが消えないよう、要素を状態に保持して
//! 毎回同じノードを付け直す。ラウンドが変わったら原本どおり入力を消す。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent};

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push, set_style, text_input};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

/// サーバー側モジュール（wordbasket.rs の WB_TIME_LIMIT_MS）と一致させること。
const WB_TIME_LIMIT_MS: f64 = 20000.0;

#[derive(Default)]
struct WbState {
    finish_key: Option<String>,
    prompt_key: Option<String>,
    round_key: Option<String>,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
    input: Option<HtmlInputElement>,
    input_focus: bool,
}

#[derive(Default)]
pub struct WordBasketBoard {
    inner: Rc<RefCell<WbState>>,
}

impl GameBoard for WordBasketBoard {
    fn tick(&mut self, _area: &Element, _view: &Value, _room: &RoomHandle) {
        // 残り時間バーとロック秒数の更新のため、保持したビューで描き直す。
        // 入力欄は保持ノードを付け直すので内容は消えない。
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

fn submit_word(st: &Rc<RefCell<WbState>>) {
    let (room, value) = {
        let s = st.borrow();
        let value = s
            .input
            .as_ref()
            .map(|i| i.value().trim().to_string())
            .unwrap_or_default();
        (s.room.clone(), value)
    };
    let Some(room) = room else { return };
    if value.is_empty() {
        // 原本の api.setError 相当（ルーム側のエラー表示）。
        room.set_error("単語を入力してください");
        return;
    }
    play_se("play");
    room.move_action(json!({ "type": "submit", "word": value }));
    if let Some(input) = &st.borrow().input {
        input.set_value("");
    }
}

/// 入力欄（保持ノード）を用意する。初回だけ作る。
fn ensure_input(st: &Rc<RefCell<WbState>>) -> HtmlInputElement {
    if let Some(input) = st.borrow().input.clone() {
        return input;
    }
    let input = text_input("", "単語を入力（かな）");
    set_style(
        &input,
        "font-size:20px;padding:10px 12px;border-radius:8px;border:1px solid var(--line);width:220px;min-height:48px",
    );
    input.set_attribute("aria-label", "単語").ok();
    input.set_max_length(30);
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
        let closure = Closure::wrap(Box::new(move |ev: KeyboardEvent| {
            if ev.key() == "Enter" {
                submit_word(&st2);
            }
        }) as Box<dyn FnMut(KeyboardEvent)>);
        input
            .add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    st.borrow_mut().input = Some(input.clone());
    input
}

fn bar(ratio: f64) -> Element {
    let outer = els(
        "div",
        "",
        "height:8px;border-radius:4px;background:var(--soft);overflow:hidden;margin-top:8px",
    );
    outer.set_attribute("aria-hidden", "true").ok();
    let inner = els(
        "div",
        "",
        &format!(
            "height:100%;width:{}%;background:var(--accent);transition:width 0.2s linear",
            ratio.clamp(0.0, 1.0) * 100.0
        ),
    );
    push(&outer, &inner);
    outer
}

fn render_inner(st: &Rc<RefCell<WbState>>) {
    let (area, view, _room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-muted", "お題を待っています…"));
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

    // ラウンドが変わったら入力をリセットする（原本の roundKey 監視）。
    {
        let key = format!("{}:{}:{}", code, i64_of(&state, "index"), phase);
        let mut s = st.borrow_mut();
        if s.round_key.as_deref() != Some(key.as_str()) {
            s.round_key = Some(key);
            if let Some(input) = &s.input {
                input.set_value("");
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
        let key = format!("{}:{}:{}", code, i64_of(&state, "index"), phase);
        let prev = s.prompt_key.take();
        if prev.is_some()
            && prev.as_deref() != Some(key.as_str())
            && phase == "prompt"
            && !bool_of(&you, "left")
        {
            play_se("turn");
        }
        s.prompt_key = Some(key);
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
        if phase == "prompt" {
            label.push_str(if bool_of(p, "answered") {
                " ・ 出した！"
            } else {
                " ・ 考え中"
            });
        }
        push(&score_row, &elt("span", "og-score", &label));
    }
    push(&root, &score_row);

    let round_label = els("p", "og-muted", "margin-top:8px");
    round_label.set_text_content(Some(&format!(
        "ラウンド {} / {}",
        i64_of(&state, "index") + 1,
        i64_of(&state, "totalRounds")
    )));
    push(&root, &round_label);

    let prompt = state.get("prompt").cloned().unwrap_or(Value::Null);
    if phase != "finished" && !prompt.is_null() {
        let category = prompt
            .get("category")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let initial = prompt
            .get("initial")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let wrap = els("div", "juice-pop", "text-align:center;padding:10px 0 2px");
        let line = els("div", "", "font-size:18px");
        line.set_attribute("aria-live", "polite").ok();
        line.set_text_content(Some("お題: "));
        let cat = els("strong", "", "font-size:24px");
        cat.set_text_content(Some(&category));
        push(&line, &cat);
        let cross = els("span", "", "margin:0 8px");
        cross.set_text_content(Some("×"));
        push(&line, &cross);
        let head_text = crate::util::document().create_text_node("頭文字: ");
        line.append_child(head_text.as_ref()).ok();
        let ini = els("strong", "", "font-size:40px;color:var(--accent)");
        ini.set_text_content(Some(&initial));
        push(&line, &ini);
        push(&wrap, &line);
        push(
            &wrap,
            &elt(
                "p",
                "og-muted",
                &format!(
                    "「{}」で始まる{}の単語を、最初に出した人が得点。形式（頭文字・2文字以上・かなだけ）だけを判定し、意味の正しさは判定しません。",
                    initial, category
                ),
            ),
        );
        push(&root, &wrap);
    }

    if phase == "prompt" {
        let block = els("div", "", "padding:8px 0 4px");
        if let Some(ends) = state.get("promptEndsAt").and_then(|v| v.as_f64()) {
            push(&block, &bar((ends - now_ms()).max(0.0) / WB_TIME_LIMIT_MS));
        }
        let locked_until = you.get("lockedUntil").and_then(|v| v.as_f64());
        let locked = locked_until.map(|u| u > now_ms()).unwrap_or(false);
        let lock_sec = locked_until
            .map(|u| ((u - now_ms()) / 1000.0).ceil() as i64)
            .unwrap_or(0);
        if bool_of(&you, "left") {
            push(
                &block,
                &elt(
                    "p",
                    "og-muted",
                    "退出したため、このゲームには参加していません。",
                ),
            );
            if let Some(last) = block.last_element_child() {
                set_style(&last, "text-align:center;margin-top:12px");
            }
        } else if bool_of(&you, "answered") {
            let p = els("p", "og-muted", "text-align:center;margin-top:12px");
            p.set_text_content(Some("あなたの単語: "));
            let strong = el("strong");
            strong.set_text_content(Some(
                you.get("yourWord").and_then(|v| v.as_str()).unwrap_or(""),
            ));
            push(&p, &strong);
            let tail = el("span");
            tail.set_text_content(Some("（他の人の単語は締切まで見えません）"));
            push(&p, &tail);
            push(&block, &p);
        } else {
            let row = els(
                "div",
                "",
                "display:flex;gap:8px;justify-content:center;margin-top:14px;flex-wrap:wrap",
            );
            let input = ensure_input(st);
            input.set_disabled(locked);
            push(&row, &input);
            let button_label = if locked {
                format!("あと{}秒", lock_sec)
            } else {
                "出す".to_string()
            };
            let button = btn("classic-btn", &button_label);
            set_style(&button, "min-height:48px;font-size:16px;font-weight:700");
            if locked {
                button.set_disabled(true);
            }
            let st2 = st.clone();
            on_click(&button, move || submit_word(&st2));
            push(&row, &button);
            push(&block, &row);
            if let Some(notice) = you.get("notice").and_then(|v| v.as_str()) {
                let p = els(
                    "p",
                    "juice-shake",
                    "text-align:center;color:#c0392b;margin-top:10px",
                );
                p.set_attribute("role", "alert").ok();
                p.set_text_content(Some(notice));
                push(&block, &p);
            }
        }
        push(&root, &block);
    }

    if phase == "reveal" {
        let wrap = els("div", "juice-slide", "padding:12px 0 4px");
        push(&wrap, &elt("p", "", "このラウンドの単語"));
        if let Some(first) = wrap.first_element_child() {
            set_style(&first, "text-align:center;font-weight:700");
        }
        let list = els("ul", "", "list-style:none;padding:0;margin:12px 0");
        for p in &players {
            let seat = i64_of(p, "seat");
            let first_flag = bool_of(p, "first");
            let li = els(
                "li",
                "juice-pop",
                &format!(
                    "display:flex;justify-content:space-between;gap:12px;padding:6px 10px;border-radius:8px;{};font-weight:{}",
                    if first_flag {
                        "background:var(--accent-soft)"
                    } else {
                        ""
                    },
                    if first_flag { 700 } else { 400 }
                ),
            );
            let left = el("span");
            left.set_text_content(Some(&format!(
                "{}{}{}",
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
            let gained = i64_of(p, "gained");
            let right = el("span");
            right.set_text_content(Some(&format!(
                "{}{}",
                p.get("word")
                    .and_then(|v| v.as_str())
                    .unwrap_or("出せなかった"),
                if gained != 0 {
                    format!(" ・ +{}点", gained)
                } else {
                    String::new()
                }
            )));
            push(&li, &right);
            push(&list, &li);
        }
        push(&wrap, &list);
        push(&root, &wrap);
    }

    if phase == "finished" {
        let wrap = els("div", "juice-slide", "padding:12px 0 4px");
        let my_rank = state
            .get("standings")
            .and_then(|v| v.as_array())
            .and_then(|rows| {
                rows.iter()
                    .find(|row| row.get("seat").and_then(|v| v.as_i64()) == Some(seat_me))
            })
            .and_then(|row| row.get("rank").and_then(|v| v.as_i64()));
        let title = els(
            "h2",
            if my_rank == Some(1) {
                "juice-pulse"
            } else {
                ""
            },
            "text-align:center",
        );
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
