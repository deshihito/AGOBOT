//! viewslopper の履歴一覧（原本: web/app/viewslopper/history/page.tsx）。
//!
//! localStorage の履歴を一覧し、展開で ResultView、削除と全消しを行う。
//! サーバー描画は「読み込み中…」までで、ここが置き換える。

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Date, Object};
use serde_json::Value;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, Storage};

use crate::util::{closest_act, document, esc_html, query, window};
use crate::vs_core::{history_after_remove, parse_history, score_color, HISTORY_KEY};
use crate::vs_result::{card_preview_html, make_card, result_view_html};

fn storage() -> Option<Storage> {
    window().local_storage().ok().flatten()
}

fn load_entries() -> Vec<Value> {
    let raw = storage().and_then(|s| s.get_item(HISTORY_KEY).ok().flatten());
    parse_history(raw.as_deref())
}

fn save_entries(entries: &[Value]) {
    if let Some(s) = storage() {
        let _ = s.set_item(HISTORY_KEY, &Value::Array(entries.to_vec()).to_string());
    }
}

fn num_of(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(|x| x.as_f64()).unwrap_or(0.0)
}

fn int_of(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(|x| x.as_i64())
}

fn text_of(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

/// new Date(savedAt).toLocaleString("ja-JP")。
fn date_text(saved_at: f64) -> String {
    let date = Date::new(&wasm_bindgen::JsValue::from_f64(saved_at));
    let text: String = date.to_locale_string("ja-JP", &Object::new()).into();
    text
}

struct HistoryState {
    entries: Vec<Value>,
    open_at: Option<f64>,
}

fn render(root: &Element, st: &HistoryState) {
    if st.entries.is_empty() {
        root.set_inner_html(
            "<p style=\"color:#b6bac2\">まだ何も晒してない。まず1件、暴いてこい。</p>",
        );
        return;
    }
    let mut out = String::from("<div style=\"display:grid;gap:10px\">");
    for e in &st.entries {
        let saved_at = num_of(e, "savedAt");
        let score = int_of(e, "score").unwrap_or(0);
        let title = text_of(e, "title");
        let url = text_of(e, "url");
        let ux = int_of(e, "uxFriction")
            .map(|n| n.to_string())
            .unwrap_or_else(|| "—".to_string());
        let appearance = int_of(e, "appearanceScore")
            .map(|n| n.to_string())
            .unwrap_or_else(|| "—".to_string());
        out.push_str(&format!(
            "<article style=\"border:1px solid #23252a;border-radius:12px;padding:12px 14px;background:#121316\">\
<button type=\"button\" data-act=\"toggle\" data-at=\"{saved_at}\" \
style=\"display:block;width:100%;text-align:left;background:none;border:none;padding:0;cursor:pointer;color:#f2f3f5\">\
<span style=\"display:flex;align-items:baseline;gap:10px;flex-wrap:wrap\">\
<span style=\"font-size:26px;font-weight:800;color:{};line-height:1\">{score}</span>\
<span style=\"font-weight:700;font-size:14px\">{}</span>\
<span style=\"color:#8a8f98;font-size:12px\">UX {ux} / 外観 {appearance}</span>\
<span style=\"color:#8a8f98;font-size:12px;margin-left:auto\">{}</span></span>\
<span style=\"display:block;margin-top:6px;font-size:14px;line-height:1.5;word-break:break-all\">{}</span>{}\
</button>",
            score_color(score),
            esc_html(&text_of(e, "grade")),
            esc_html(&date_text(saved_at)),
            esc_html(if title.is_empty() { &url } else { &title }),
            if title.is_empty() {
                String::new()
            } else {
                format!(
                    "<span style=\"display:block;color:#8a8f98;font-size:12px;word-break:break-all\">{}</span>",
                    esc_html(&url)
                )
            },
        ));
        if st.open_at == Some(saved_at) {
            let result = e.get("result").cloned().unwrap_or(Value::Null);
            out.push_str(&format!(
                "<div style=\"margin-top:6px;border-top:1px solid #23252a\">{}\
<button type=\"button\" data-act=\"remove\" data-at=\"{saved_at}\" \
style=\"margin-top:14px;padding:8px 14px;border-radius:8px;border:1px solid #2c2f36;background:none;color:#ff9c9f;cursor:pointer;font-size:13px\">\
この証拠を消す</button></div>",
                result_view_html(&result, &format!("h{saved_at}"))
            ));
        }
        out.push_str("</article>");
    }
    out.push_str(
        "</div><button type=\"button\" data-act=\"clear\" \
style=\"margin-top:20px;padding:8px 14px;border-radius:8px;border:1px solid #2c2f36;background:none;color:#8a8f98;cursor:pointer;font-size:13px\">\
証拠を全部消す</button>",
    );
    root.set_inner_html(&out);
}

pub fn init() {
    if window().location().pathname().unwrap_or_default() != "/viewslopper/history" {
        return;
    }
    let Some(shell) = document().query_selector(".vs-shell").ok().flatten() else {
        return;
    };
    // 「読み込み中…」の段落を置き換える。
    let Some(loading) = query(&shell, "p:last-of-type") else {
        return;
    };
    if loading.text_content().as_deref() != Some("読み込み中…") {
        return;
    }
    let root = document().create_element("div").expect("div");
    let _ = root.set_attribute("style", "display:contents");
    let _ = loading.replace_with_with_node(&js_sys::Array::of1(root.unchecked_ref()));

    let state = Rc::new(RefCell::new(HistoryState {
        entries: load_entries(),
        open_at: None,
    }));
    render(&root, &state.borrow());

    let state_ev = state.clone();
    let root_ev = root.clone();
    let cb = Closure::wrap(Box::new(move |ev: Event| {
        let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        if let Some(btn) = closest_act(&target, "toggle") {
            let at = btn
                .get_attribute("data-at")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            let mut st = state_ev.borrow_mut();
            st.open_at = if st.open_at == Some(at) {
                None
            } else {
                Some(at)
            };
            drop(st);
            render(&root_ev, &state_ev.borrow());
        } else if let Some(btn) = closest_act(&target, "remove") {
            let at = btn
                .get_attribute("data-at")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            let mut st = state_ev.borrow_mut();
            st.entries = history_after_remove(&st.entries, at);
            if st.open_at == Some(at) {
                st.open_at = None;
            }
            let entries = st.entries.clone();
            drop(st);
            save_entries(&entries);
            render(&root_ev, &state_ev.borrow());
        } else if closest_act(&target, "clear").is_some() {
            if let Some(s) = storage() {
                let _ = s.remove_item(HISTORY_KEY);
            }
            let mut st = state_ev.borrow_mut();
            st.entries = Vec::new();
            st.open_at = None;
            drop(st);
            render(&root_ev, &state_ev.borrow());
        } else if let Some(btn) = closest_act(&target, "card") {
            let scope = btn.get_attribute("data-scope").unwrap_or_default();
            // scope = "h<savedAt>" から対象エントリを引く。
            let at = scope.strip_prefix('h').and_then(|v| v.parse::<f64>().ok());
            let st = state_ev.borrow();
            if let Some(at) = at {
                if let Some(entry) = st.entries.iter().find(|e| num_of(e, "savedAt") == at) {
                    let result = entry.get("result").cloned().unwrap_or(Value::Null);
                    if let Some((data_url, name)) = make_card(&result, Some(at)) {
                        if let Some(preview) =
                            query(&root_ev, &format!("[data-card-preview=\"{scope}\"]"))
                        {
                            preview.set_inner_html(&card_preview_html(&data_url, &name));
                        }
                    }
                }
            }
        }
    }) as Box<dyn FnMut(Event)>);
    let _ = root.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
    cb.forget();
}
