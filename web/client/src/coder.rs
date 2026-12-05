//! AGO Coder の送信フォーム（原本: web/app/coder/CoderClient.tsx）。
//!
//! サーバー描画済みのフォームへ送信処理を足す。POST /api/coder/run、
//! 401 は /login へ遷移、回答は article.coder-answer、エラーは
//! .coder-error（role=alert）でフォームの後ろに出す。

use std::cell::Cell;
use std::rc::Rc;

use serde_json::json;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlButtonElement, HtmlTextAreaElement};

use crate::util::{document, fetch_json, query, window};

pub fn init() {
    let Some(form) = document().query_selector("form.coder-form").ok().flatten() else {
        return;
    };
    let Some(textarea_el) = query(&form, "textarea") else {
        return;
    };
    let Some(button_el) = query(&form, "button[type=\"submit\"]") else {
        return;
    };
    let textarea: HtmlTextAreaElement = textarea_el.dyn_into().expect("textarea");
    let button: HtmlButtonElement = button_el.dyn_into().expect("button");
    let section = form.parent_element();
    let busy = Rc::new(Cell::new(false));

    // 入力で送信ボタンの活性を切り替える（原本: disabled={busy || !prompt.trim()}）。
    {
        let button = button.clone();
        let busy = busy.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let ta: HtmlTextAreaElement = ev
                .target()
                .and_then(|t| t.dyn_into().ok())
                .expect("textarea");
            button.set_disabled(busy.get() || ta.value().trim().is_empty());
        }) as Box<dyn FnMut(Event)>);
        let _ = textarea.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // 送信。
    {
        let textarea = textarea.clone();
        let button = button.clone();
        let busy = busy.clone();
        let form_cb = form.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let form = &form_cb;
            ev.prevent_default();
            let value = textarea.value().trim().to_string();
            if value.is_empty() || busy.get() {
                return;
            }
            busy.set(true);
            textarea.set_disabled(true);
            button.set_disabled(true);
            button.set_text_content(Some("送信中"));
            // 前回のエラー／回答を取り除く。
            if let Some(section) = &section {
                for sel in [".coder-error", ".coder-answer"] {
                    if let Some(el) = query(section, sel) {
                        el.remove();
                    }
                }
            }
            let textarea = textarea.clone();
            let button = button.clone();
            let busy = busy.clone();
            let section = section.clone();
            let form = form.clone();
            spawn_local(async move {
                let outcome =
                    fetch_json("POST", "/api/coder/run", Some(&json!({ "prompt": value }))).await;
                busy.set(false);
                textarea.set_disabled(false);
                button.set_text_content(Some("送信"));
                match outcome {
                    Ok((_ok, 401, _)) => {
                        let _ = window().location().assign("/login");
                    }
                    Ok((ok, _status, data)) => {
                        let answer = data
                            .get("answer")
                            .and_then(|v| v.as_str())
                            .filter(|a| !a.is_empty());
                        match (ok, answer) {
                            (true, Some(answer)) => {
                                textarea.set_value("");
                                button.set_disabled(true);
                                if section.is_some() {
                                    if let Ok(el) = document().create_element("article") {
                                        el.set_class_name("coder-answer");
                                        el.set_text_content(Some(answer));
                                        let _ = form.insert_adjacent_element("afterend", &el);
                                    }
                                }
                            }
                            _ => {
                                let message = data
                                    .get("error")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("回答を取得できません。");
                                show_error(&form, message);
                                button.set_disabled(textarea.value().trim().is_empty());
                            }
                        }
                    }
                    Err(()) => {
                        show_error(&form, "回答を取得できません。");
                        button.set_disabled(textarea.value().trim().is_empty());
                    }
                }
            });
        }) as Box<dyn FnMut(Event)>);
        let _ = form.add_event_listener_with_callback("submit", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

fn show_error(form: &Element, message: &str) {
    if let Ok(el) = document().create_element("p") {
        el.set_class_name("coder-error");
        let _ = el.set_attribute("role", "alert");
        el.set_text_content(Some(message));
        let _ = form.insert_adjacent_element("afterend", &el);
    }
}
