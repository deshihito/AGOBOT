//! viewslopper の診断実行（原本: web/app/viewslopper/ViewslopperClient.tsx）。
//!
//! サーバー描画済みの入力行へ実行処理を足す。POST /api/viewslopper、
//! 成功時は結果表示（vs_result.rs）と localStorage への履歴保存を行う。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlButtonElement, HtmlInputElement, KeyboardEvent};

use crate::util::{document, esc_html, fetch_json, query};
use crate::vs_core::{history_after_save, parse_history, to_history_entry, HISTORY_KEY};
use crate::vs_result::{card_preview_html, make_card, result_view_html};

const BUTTON_ENABLED: &str = "padding:12px 20px;border-radius:10px;border:none;font-weight:700;font-size:16px;background:#f2f3f5;color:#17191c;cursor:pointer";
const BUTTON_DISABLED: &str = "padding:12px 20px;border-radius:10px;border:none;font-weight:700;font-size:16px;background:#2c2f36;color:#8a8f98;cursor:default";
const ERROR_TEXT: &str = "診断に失敗した。向こうが逃げたか、URLが怪しい。";

struct VsState {
    busy: bool,
    result: Option<Value>,
}

fn refresh_button(input: &HtmlInputElement, button: &HtmlButtonElement, busy: bool) {
    let disabled = busy || input.value().trim().is_empty();
    button.set_disabled(disabled);
    let _ = button.set_attribute(
        "style",
        if disabled {
            BUTTON_DISABLED
        } else {
            BUTTON_ENABLED
        },
    );
    button.set_text_content(Some(if busy { "粗探し中…" } else { "晒す" }));
}

/// エラー／保存メモ／結果の表示領域（入力行の後ろ）を差し替える。
fn render_extras(outer: &Element, error: &str, saved_note: &str, result: Option<&Value>) {
    for el in crate::util::query_all(outer, "[data-vs-extra]") {
        el.remove();
    }
    let mut html = String::new();
    if !error.is_empty() {
        html.push_str(&format!(
            "<p role=\"alert\" style=\"color:#ff9c9f;margin-top:14px\">{}</p>",
            esc_html(error)
        ));
    }
    if !saved_note.is_empty() {
        html.push_str(&format!(
            "<p style=\"color:#8a8f98;font-size:13px;margin-top:14px\">{}</p>",
            esc_html(saved_note)
        ));
    }
    if let Some(result) = result {
        html.push_str(&result_view_html(result, "main"));
    }
    if !html.is_empty() {
        let wrap = document().create_element("div").expect("div");
        let _ = wrap.set_attribute("style", "display:contents");
        let _ = wrap.set_attribute("data-vs-extra", "");
        wrap.set_inner_html(&html);
        let _ = outer.append_child(&wrap);
    }
}

pub fn init() {
    if window_path() != "/viewslopper" {
        return;
    }
    let Some(shell) = document().query_selector(".vs-shell").ok().flatten() else {
        return;
    };
    let Some(input_el) = query(&shell, "input[type=\"url\"]") else {
        return;
    };
    let Some(button_el) = query(&shell, "button") else {
        return;
    };
    let input: HtmlInputElement = input_el.dyn_into().expect("input");
    let button: HtmlButtonElement = button_el.dyn_into().expect("button");
    // 結果表示の付け先（クライアント外側 div = flex 行の親）。
    let Some(flex) = button.parent_element() else {
        return;
    };
    let Some(outer) = flex.parent_element() else {
        return;
    };
    let state = Rc::new(RefCell::new(VsState {
        busy: false,
        result: None,
    }));

    let run: Rc<dyn Fn()> = {
        let state = state.clone();
        let input = input.clone();
        let button = button.clone();
        let outer = outer.clone();
        Rc::new(move || {
            let target = input.value().trim().to_string();
            if target.is_empty() || state.borrow().busy {
                return;
            }
            state.borrow_mut().busy = true;
            state.borrow_mut().result = None;
            refresh_button(&input, &button, true);
            render_extras(&outer, "", "", None);
            let state = state.clone();
            let input = input.clone();
            let button = button.clone();
            let outer = outer.clone();
            spawn_local(async move {
                let outcome =
                    fetch_json("POST", "/api/viewslopper", Some(&json!({ "url": target }))).await;
                let mut error = String::new();
                let mut saved_note = String::new();
                match outcome {
                    Ok((true, _, data)) => {
                        state.borrow_mut().result = Some(data.clone());
                        // 履歴保存（失敗しても表示は続ける）。
                        if let Ok(Some(storage)) = crate::util::window().local_storage() {
                            let raw = storage.get_item(HISTORY_KEY).ok().flatten();
                            let current = parse_history(raw.as_deref());
                            let now = js_sys::Date::now();
                            let entry = to_history_entry(&data, now);
                            let next = history_after_save(&current, entry);
                            let _ = storage.set_item(HISTORY_KEY, &Value::Array(next).to_string());
                            saved_note = "証拠はこの端末に保存した".to_string();
                        }
                    }
                    Ok((false, _, data)) => {
                        error = data
                            .get("error")
                            .and_then(|v| v.as_str())
                            .unwrap_or(ERROR_TEXT)
                            .to_string();
                    }
                    _ => {
                        error = ERROR_TEXT.to_string();
                    }
                }
                state.borrow_mut().busy = false;
                refresh_button(&input, &button, false);
                let st = state.borrow();
                render_extras(&outer, &error, &saved_note, st.result.as_ref());
            });
        })
    };

    // 入力でボタンの活性を切り替える。
    {
        let input2 = input.clone();
        let button2 = button.clone();
        let state = state.clone();
        let cb = Closure::wrap(Box::new(move |_ev: Event| {
            refresh_button(&input2, &button2, state.borrow().busy);
        }) as Box<dyn FnMut(Event)>);
        let _ = input.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // Enter キーでも実行する。
    {
        let run = run.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let key: KeyboardEvent = ev.dyn_into().expect("keyboard event");
            if key.key() == "Enter" {
                run();
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = input.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // 晒すボタン。
    {
        let cb = Closure::wrap(Box::new(move |_ev: Event| {
            run();
        }) as Box<dyn FnMut(Event)>);
        let _ = button.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // カード生成（結果表示への委譲）。
    {
        let state = state.clone();
        let outer_ev = outer.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if crate::util::closest_act(&target, "card").is_none() {
                return;
            }
            let st = state.borrow();
            let Some(result) = &st.result else { return };
            if let Some((data_url, name)) = make_card(result, None) {
                if let Some(preview) = query(&outer_ev, "[data-card-preview=\"main\"]") {
                    preview.set_inner_html(&card_preview_html(&data_url, &name));
                }
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = outer.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

fn window_path() -> String {
    crate::util::window()
        .location()
        .pathname()
        .unwrap_or_default()
}
