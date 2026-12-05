//! 広告申請の審査（原本: web/app/dashboard/admin/ads/AdminAdsClient.tsx）。
//!
//! GET /api/dashboard/admin/ads の結果で審査待ち・掲載中を描き、
//! 承認/却下/即時停止を POST /api/dashboard/admin/ads/{id} で送る。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement};

use crate::ads_core::REJECT_REASONS;
use crate::util::{closest_act, document, esc_html, fetch_json, fmt_num};

#[derive(Default)]
struct AdminState {
    data: Option<Value>,
    load_error: Option<String>,
    action_error: Option<String>,
    busy_id: Option<String>,
    reject_reason: HashMap<String, String>,
    reject_note: HashMap<String, String>,
}

fn str_of(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

fn screening_badges(app: &Value) -> String {
    let screening = app.get("screening");
    let unavailable = match screening {
        None => true,
        Some(s) => s.is_null() || s.get("status").and_then(|v| v.as_str()) == Some("unavailable"),
    };
    if unavailable {
        return "<span class=\"badge\">スクリーニング未実施</span>".to_string();
    }
    let s = screening.expect("screening");
    let verdicts = s.get("verdicts");
    let mut out = String::new();
    for (key, label) in [
        ("spam", "スパム"),
        ("shop", "ショップ"),
        ("nsfw", "NSFW"),
        ("mismatch", "不一致"),
    ] {
        let verdict = verdicts
            .and_then(|v| v.get(key))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        match verdict {
            "suspect" => out.push_str(&format!("<span class=\"badge\">{label}: 疑いあり</span> ")),
            "clear" => out.push_str(&format!(
                "<span class=\"badge badge-on\">{label}: 問題なし</span> "
            )),
            _ => {}
        }
    }
    if s.get("flagged").and_then(|v| v.as_bool()) == Some(true) {
        out.push_str("<span class=\"badge\">要確認</span>");
    }
    out.trim_end().to_string()
}

fn guild_line(app: &Value) -> String {
    let guild = app.get("guild").cloned().unwrap_or(Value::Null);
    let name = str_of(&guild, "name");
    let icon = match guild.get("icon_url").and_then(|v| v.as_str()) {
        Some(url) if !url.is_empty() => format!(
            "<img class=\"guild-icon\" src=\"{}\" alt=\"\" width=\"36\" height=\"36\">",
            esc_html(url)
        ),
        _ => format!(
            "<span class=\"guild-icon guild-icon-fallback\" aria-hidden=\"true\">{}</span>",
            esc_html(&name.chars().next().unwrap_or(' ').to_string())
        ),
    };
    let members = match guild.get("member_count").and_then(|v| v.as_i64()) {
        Some(n) => format!(" ・ {} 人", fmt_num(n)),
        None => String::new(),
    };
    let installed = if guild.get("installed").and_then(|v| v.as_bool()) == Some(true) {
        ""
    } else {
        " ・ Bot未導入（退出済み）"
    };
    format!(
        "<p class=\"settings-note guild-title\">{icon}<span>{}{}{installed}</span></p>",
        esc_html(&name),
        members
    )
}

fn render(root: &Element, st: &AdminState) {
    if let Some(e) = &st.load_error {
        root.set_inner_html(&format!(
            "<p class=\"login-error\" role=\"alert\">{}</p>",
            esc_html(e)
        ));
        return;
    }
    let Some(data) = &st.data else {
        root.set_inner_html("<p class=\"muted\">読み込み中…</p>");
        return;
    };
    let approved_count = data
        .get("approved_count")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let approved_limit = data
        .get("approved_limit")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let cap_reached = approved_count >= approved_limit;
    let busy = st.busy_id.is_some();
    let mut out = format!(
        "<div class=\"page-heading compact-heading\"><h2>審査待ち</h2>\
<p class=\"muted\">掲載中 {approved_count} / {approved_limit} 件{}</p></div>",
        if cap_reached {
            "（上限に達しているため、新規承認はできません）"
        } else {
            ""
        }
    );
    if let Some(e) = &st.action_error {
        out.push_str(&format!(
            "<p class=\"login-error\" role=\"alert\">{}</p>",
            esc_html(e)
        ));
    }
    let pending = data
        .get("pending")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if pending.is_empty() {
        out.push_str("<p class=\"muted\">審査待ちの申請はありません。</p>");
    }
    for app in &pending {
        let id = str_of(app, "id");
        let installed = app
            .get("guild")
            .and_then(|g| g.get("installed"))
            .and_then(|v| v.as_bool())
            == Some(true);
        let approve_disabled = if busy || cap_reached || !installed {
            " disabled"
        } else {
            ""
        };
        let action_disabled = if busy { " disabled" } else { "" };
        let reason = st
            .reject_reason
            .get(&id)
            .cloned()
            .unwrap_or_else(|| "spam".to_string());
        let mut reason_options = String::new();
        for (value, label) in REJECT_REASONS {
            let selected = if value == reason { " selected" } else { "" };
            reason_options.push_str(&format!(
                "<option value=\"{value}\"{selected}>{label}</option>"
            ));
        }
        let note = st.reject_note.get(&id).cloned().unwrap_or_default();
        out.push_str(&format!(
            "<div class=\"settings-form\">{}\
<p><strong>{}</strong> — <a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">{}</a></p>\
<p>{}</p>\
<div class=\"settings-actions\"><button type=\"button\" data-act=\"approve\" data-id=\"{id}\"{approve_disabled}>承認する</button></div>\
<div class=\"settings-field\"><label for=\"reason-{id}\">却下理由</label>\
<select id=\"reason-{id}\" data-reason-for=\"{id}\">{reason_options}</select>\
<input type=\"text\" data-note-for=\"{id}\" value=\"{}\" placeholder=\"補足（任意。「その他」の場合は必須）\"></div>\
<div class=\"settings-actions\"><button type=\"button\" data-act=\"reject\" data-id=\"{id}\"{action_disabled}>却下する</button></div>\
</div>",
            guild_line(app),
            esc_html(&str_of(app, "text")),
            esc_html(&str_of(app, "url")),
            esc_html(&str_of(app, "url")),
            screening_badges(app),
            esc_html(&note),
        ));
    }
    out.push_str(
        "<div class=\"page-heading compact-heading dashboard-subheading\"><h2>掲載中</h2></div>",
    );
    let approved = data
        .get("approved")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if approved.is_empty() {
        out.push_str("<p class=\"muted\">掲載中の広告はありません。</p>");
    } else {
        out.push_str("<ul class=\"module-status-list\">");
        for app in &approved {
            let id = str_of(app, "id");
            let action_disabled = if busy { " disabled" } else { "" };
            out.push_str(&format!(
                "<li><span><strong>{}</strong> — {}</span>\
<button type=\"button\" data-act=\"revoke\" data-id=\"{id}\"{action_disabled}>即時停止</button></li>",
                esc_html(&str_of(app, "guild_name")),
                esc_html(&str_of(app, "text")),
            ));
        }
        out.push_str("</ul>");
    }
    root.set_inner_html(&out);
}

async fn reload(state: &Rc<RefCell<AdminState>>) -> Result<(), String> {
    let (ok, _status, data) = fetch_json("GET", "/api/dashboard/admin/ads", None)
        .await
        .map_err(|_| "申請情報を取得できませんでした".to_string())?;
    if !ok {
        return Err(data
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("申請情報を取得できませんでした")
            .to_string());
    }
    state.borrow_mut().data = Some(data);
    Ok(())
}

pub fn init() {
    let Some(placeholder) = document().get_element_by_id("admin-ads-root") else {
        return;
    };
    let root = document().create_element("div").expect("div");
    root.set_id("admin-ads-root");
    let _ = root.set_attribute("style", "display:contents");
    let _ = placeholder.replace_with_with_node(&js_sys::Array::of1(root.unchecked_ref()));

    let state = Rc::new(RefCell::new(AdminState::default()));
    render(&root, &state.borrow());

    {
        let state = state.clone();
        let root = root.clone();
        spawn_local(async move {
            match reload(&state).await {
                Ok(()) => state.borrow_mut().load_error = None,
                Err(message) => state.borrow_mut().load_error = Some(message),
            }
            render(&root, &state.borrow());
        });
    }

    // 却下理由・補足の入力（再描画しない）。
    {
        let handler: Rc<dyn Fn(Event)> = {
            let state = state.clone();
            Rc::new(move |ev: Event| {
                let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                    return;
                };
                if let Some(id) = target.get_attribute("data-reason-for") {
                    let select: HtmlSelectElement = target.dyn_into().expect("select");
                    state.borrow_mut().reject_reason.insert(id, select.value());
                } else if let Some(id) = target.get_attribute("data-note-for") {
                    let input: HtmlInputElement = target.dyn_into().expect("input");
                    state.borrow_mut().reject_note.insert(id, input.value());
                }
            })
        };
        for event_name in ["change", "input"] {
            let handler = handler.clone();
            let cb = Closure::wrap(Box::new(move |ev: Event| handler(ev)) as Box<dyn FnMut(Event)>);
            let _ = root.add_event_listener_with_callback(event_name, cb.as_ref().unchecked_ref());
            cb.forget();
        }
    }

    // 承認／却下／停止。
    {
        let state = state.clone();
        let root_ev = root.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            let (act, btn) = if let Some(b) = closest_act(&target, "approve") {
                ("approve", b)
            } else if let Some(b) = closest_act(&target, "reject") {
                ("reject", b)
            } else if let Some(b) = closest_act(&target, "revoke") {
                ("revoke", b)
            } else {
                return;
            };
            let id = btn.get_attribute("data-id").unwrap_or_default();
            let body = {
                let mut st = state.borrow_mut();
                if st.busy_id.is_some() {
                    return;
                }
                st.busy_id = Some(id.clone());
                st.action_error = None;
                if act == "reject" {
                    json!({
                        "action": "reject",
                        "reason": st.reject_reason.get(&id).cloned().unwrap_or_else(|| "spam".to_string()),
                        "note": st.reject_note.get(&id).cloned().unwrap_or_default(),
                    })
                } else {
                    json!({ "action": act })
                }
            };
            render(&root_ev, &state.borrow());
            let state = state.clone();
            let root = root_ev.clone();
            spawn_local(async move {
                let result = fetch_json(
                    "POST",
                    &format!("/api/dashboard/admin/ads/{id}"),
                    Some(&body),
                )
                .await;
                match result {
                    Ok((true, _, _)) => {
                        if let Err(message) = reload(&state).await {
                            state.borrow_mut().action_error = Some(message);
                        }
                    }
                    Ok((_ok, _status, data)) => {
                        state.borrow_mut().action_error = Some(
                            data.get("error")
                                .and_then(|v| v.as_str())
                                .unwrap_or("操作できませんでした")
                                .to_string(),
                        );
                    }
                    Err(()) => {
                        state.borrow_mut().action_error = Some("操作できませんでした".to_string());
                    }
                }
                state.borrow_mut().busy_id = None;
                render(&root, &state.borrow());
            });
        }) as Box<dyn FnMut(Event)>);
        let _ = root.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}
