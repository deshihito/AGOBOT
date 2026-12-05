//! サーバー広告の申請フォーム（原本: web/app/dashboard/ads/AdsClient.tsx）。
//!
//! サーバー描画は「読み込み中…」までで、ここが GET /api/dashboard/ads の
//! 結果でフォームと自分の申請一覧を描く。送信は POST（新規）/
//! PATCH（審査中の編集）。検証は原本 ads-core と同じ規則（ads_core.rs）。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement};

use crate::ads_core::{
    guild_icon_url, normalize_invite_url, reject_reason_label, status_label, validate_ad_text,
    AD_TEXT_MAX,
};
use crate::util::{closest_act, document, esc_html, fetch_json, fmt_num, query};

#[derive(Clone, Default)]
struct Guild {
    id: String,
    name: String,
    icon: Option<String>,
    member_count: i64,
    can_create: bool,
}

#[derive(Default)]
struct AdsState {
    loaded: bool,
    load_error: Option<String>,
    guilds: Vec<Guild>,
    applications: Vec<Value>,
    guild_id: String,
    text: String,
    url: String,
    editing_id: Option<String>,
    submitting: bool,
    form_error: Option<String>,
    saved: Option<String>,
}

fn str_of(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

fn form_valid(st: &AdsState) -> bool {
    let Some(guild) = st.guilds.iter().find(|g| g.id == st.guild_id) else {
        return false;
    };
    validate_ad_text(&st.text).is_ok()
        && normalize_invite_url(&st.url).is_ok()
        && (st.editing_id.is_some() || guild.can_create)
}

fn preview_html(st: &AdsState) -> String {
    match (validate_ad_text(&st.text), normalize_invite_url(&st.url)) {
        (Ok(text), Ok(url)) => format!(
            "<a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">{}</a>",
            esc_html(&url),
            esc_html(&text)
        ),
        _ => {
            "<span class=\"muted\">紹介文と招待リンクを入力すると、実際の表示がここに出ます</span>"
                .to_string()
        }
    }
}

fn guild_note_html(st: &AdsState) -> String {
    let Some(guild) = st.guilds.iter().find(|g| g.id == st.guild_id) else {
        return String::new();
    };
    let icon = match guild_icon_url(&guild.id, guild.icon.as_deref()) {
        Some(url) => format!(
            "<img class=\"guild-icon\" src=\"{}\" alt=\"\" width=\"36\" height=\"36\">",
            esc_html(&url)
        ),
        None => format!(
            "<span class=\"guild-icon guild-icon-fallback\" aria-hidden=\"true\">{}</span>",
            esc_html(&guild.name.chars().next().unwrap_or(' ').to_string())
        ),
    };
    format!(
        "<p class=\"settings-note guild-title\">{icon}<span>{} 人</span></p>",
        fmt_num(guild.member_count)
    )
}

fn messages_html(st: &AdsState) -> String {
    let mut out = String::new();
    if let Some(e) = &st.form_error {
        out.push_str(&format!(
            "<p class=\"login-error\" role=\"alert\">{}</p>",
            esc_html(e)
        ));
    }
    if let Some(s) = &st.saved {
        out.push_str(&format!(
            "<p class=\"settings-saved\" role=\"status\">{}</p>",
            esc_html(s)
        ));
    }
    out
}

fn render(root: &Element, st: &AdsState) {
    if !st.loaded {
        root.set_inner_html("<p class=\"muted\">読み込み中…</p>");
        return;
    }
    let mut out = String::new();
    if let Some(e) = &st.load_error {
        out.push_str(&format!(
            "<p class=\"login-error\" role=\"alert\">{}</p>",
            esc_html(e)
        ));
    }
    if st.guilds.is_empty() {
        out.push_str(
            "<div class=\"simple-panel\"><h2>申請できるサーバーがありません</h2>\
<p>管理者（またはサーバーの管理権限）があり、AGOBOTが導入されているサーバーだけが申請できます。</p></div>",
        );
    } else {
        let editing = st.editing_id.is_some();
        let mut options = String::from("<option value=\"\">選択してください</option>");
        for g in &st.guilds {
            let selected = if g.id == st.guild_id { " selected" } else { "" };
            let disabled = if !g.can_create && !editing {
                " disabled"
            } else {
                ""
            };
            let suffix = if g.can_create {
                ""
            } else {
                "（審査中の申請があります）"
            };
            options.push_str(&format!(
                "<option value=\"{}\" {selected}{disabled}>{}{suffix}</option>",
                esc_html(&g.id),
                esc_html(&g.name)
            ));
        }
        let submit_label = if st.submitting {
            "送信中…"
        } else if editing {
            "申請内容を更新する"
        } else {
            "この内容で申請する"
        };
        let submit_disabled = if form_valid(st) && !st.submitting {
            ""
        } else {
            " disabled"
        };
        let cancel_disabled = if st.submitting { " disabled" } else { "" };
        out.push_str(&format!(
            "<form class=\"settings-form\" id=\"ads-form\">\
<div class=\"settings-field\"><label for=\"ads-guild\">サーバー</label>\
<select id=\"ads-guild\"{}>{options}</select>\
<span id=\"ads-guild-note\" style=\"display:contents\">{}</span></div>\
<div class=\"settings-field\"><label for=\"ads-text\">紹介文（{AD_TEXT_MAX}字まで・1行）</label>\
<input id=\"ads-text\" type=\"text\" value=\"{}\" maxlength=\"120\" placeholder=\"みんなでゲームする鯖です\">\
<p class=\"settings-note\" id=\"ads-count\">{} / {AD_TEXT_MAX} 字</p></div>\
<div class=\"settings-field\"><label for=\"ads-url\">招待リンク</label>\
<input id=\"ads-url\" type=\"text\" value=\"{}\" placeholder=\"https://discord.gg/xxxxxx\"></div>\
<div class=\"settings-field\"><label>表示プレビュー（記録表示の「連携」欄）</label>\
<div class=\"simple-panel\"><p class=\"summary-label\">連携</p><p id=\"ads-preview\">{}</p></div></div>\
<span id=\"ads-messages\" style=\"display:contents\">{}</span>\
<div class=\"settings-actions\"><button type=\"submit\" id=\"ads-submit\"{submit_disabled}>{submit_label}</button>{}</div>\
</form>",
            if editing { " disabled" } else { "" },
            guild_note_html(st),
            esc_html(&st.text),
            st.text.chars().count(),
            esc_html(&st.url),
            preview_html(st),
            messages_html(st),
            if editing {
                format!("<button type=\"button\" data-act=\"cancel-edit\"{cancel_disabled}>編集をやめる</button>")
            } else {
                String::new()
            },
        ));
    }
    out.push_str(
        "<div class=\"page-heading compact-heading dashboard-subheading\"><h2>自分の申請</h2></div>",
    );
    if st.applications.is_empty() {
        out.push_str("<p class=\"muted\">まだ申請はありません。</p>");
    } else {
        out.push_str("<ul class=\"module-status-list\">");
        for app in &st.applications {
            let status = str_of(app, "status");
            let badge_class = if status == "approved" {
                "badge badge-on"
            } else {
                "badge"
            };
            let mut reject = String::new();
            if status == "rejected" {
                let reason = app
                    .get("reject_reason")
                    .and_then(|v| v.as_str())
                    .and_then(reject_reason_label)
                    .unwrap_or("—");
                let note = app
                    .get("reject_note")
                    .and_then(|v| v.as_str())
                    .filter(|n| !n.is_empty())
                    .map(|n| format!("（{}）", esc_html(n)))
                    .unwrap_or_default();
                reject = format!("<span class=\"settings-note\">理由: {reason}{note}</span>");
            }
            let edit = if status == "pending" {
                format!(
                    "<button type=\"button\" data-act=\"edit\" data-id=\"{}\">編集</button>",
                    esc_html(&str_of(app, "id"))
                )
            } else {
                String::new()
            };
            out.push_str(&format!(
                "<li><span><span class=\"{badge_class}\">{}</span> <strong>{}</strong> — {}{reject}</span>{edit}</li>",
                status_label(&status),
                esc_html(&str_of(app, "guild_name")),
                esc_html(&str_of(app, "text")),
            ));
        }
        out.push_str("</ul>");
    }
    root.set_inner_html(&out);
}

/// 動的部分だけの更新（入力中の再描画でフォーカスを失わないため）。
fn refresh_dynamic(root: &Element, st: &AdsState) {
    if let Some(el) = query(root, "#ads-count") {
        el.set_text_content(Some(&format!(
            "{} / {} 字",
            st.text.chars().count(),
            AD_TEXT_MAX
        )));
    }
    if let Some(el) = query(root, "#ads-preview") {
        el.set_inner_html(&preview_html(st));
    }
    if let Some(el) = query(root, "#ads-guild-note") {
        el.set_inner_html(&guild_note_html(st));
    }
    if let Some(el) = query(root, "#ads-submit") {
        let btn: web_sys::HtmlButtonElement = el.dyn_into().expect("button");
        btn.set_disabled(!(form_valid(st) && !st.submitting));
    }
}

fn refresh_messages(root: &Element, st: &AdsState) {
    if let Some(el) = query(root, "#ads-messages") {
        el.set_inner_html(&messages_html(st));
    }
}

async fn reload(state: &Rc<RefCell<AdsState>>) -> Result<(), String> {
    let (ok, _status, data) = fetch_json("GET", "/api/dashboard/ads", None)
        .await
        .map_err(|_| "申請情報を取得できませんでした".to_string())?;
    if !ok {
        return Err(data
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("申請情報を取得できませんでした")
            .to_string());
    }
    let mut st = state.borrow_mut();
    st.guilds = data
        .get("guilds")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|g| Guild {
                    id: str_of(g, "id"),
                    name: str_of(g, "name"),
                    icon: g
                        .get("icon")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                    member_count: g.get("member_count").and_then(|v| v.as_i64()).unwrap_or(0),
                    can_create: g
                        .get("can_create")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default();
    st.applications = data
        .get("applications")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(())
}

pub fn init() {
    let Some(placeholder) = document().get_element_by_id("ads-root") else {
        return;
    };
    // プレースホルダ <p> を display:contents の受け皿に置き換える
    // （原本 React が section 直下に断片を描く構造と見た目を揃える）。
    let root = document().create_element("div").expect("div");
    root.set_id("ads-root");
    let _ = root.set_attribute("style", "display:contents");
    let _ = placeholder.replace_with_with_node(&js_sys::Array::of1(root.unchecked_ref()));

    let state = Rc::new(RefCell::new(AdsState::default()));
    render(&root, &state.borrow());

    // 初回読み込み。
    {
        let state = state.clone();
        let root = root.clone();
        spawn_local(async move {
            match reload(&state).await {
                Ok(()) => {
                    let mut st = state.borrow_mut();
                    st.loaded = true;
                    st.load_error = None;
                }
                Err(message) => {
                    let mut st = state.borrow_mut();
                    st.loaded = true;
                    st.load_error = Some(message);
                }
            }
            render(&root, &state.borrow());
        });
    }

    // 入力（紹介文・招待リンク）。
    {
        let state = state.clone();
        let root_ev = root.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            let id = target.id();
            if id != "ads-text" && id != "ads-url" {
                return;
            }
            let input: HtmlInputElement = target.dyn_into().expect("input");
            {
                let mut st = state.borrow_mut();
                if id == "ads-text" {
                    st.text = input.value();
                } else {
                    st.url = input.value();
                }
            }
            refresh_dynamic(&root_ev, &state.borrow());
        }) as Box<dyn FnMut(Event)>);
        let _ = root.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // サーバー選択。
    {
        let state = state.clone();
        let root_ev = root.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if target.id() != "ads-guild" {
                return;
            }
            let select: HtmlSelectElement = target.dyn_into().expect("select");
            {
                let mut st = state.borrow_mut();
                st.guild_id = select.value();
                st.form_error = None;
            }
            refresh_dynamic(&root_ev, &state.borrow());
            refresh_messages(&root_ev, &state.borrow());
        }) as Box<dyn FnMut(Event)>);
        let _ = root.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // 送信。
    {
        let state = state.clone();
        let root_ev = root.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            ev.prevent_default();
            let (editing_id, guild_id, text, url) = {
                let st = state.borrow();
                if !form_valid(&st) || st.submitting {
                    return;
                }
                (
                    st.editing_id.clone(),
                    st.guild_id.clone(),
                    st.text.clone(),
                    st.url.clone(),
                )
            };
            {
                let mut st = state.borrow_mut();
                st.submitting = true;
                st.form_error = None;
                st.saved = None;
            }
            render(&root_ev, &state.borrow());
            let state = state.clone();
            let root = root_ev.clone();
            spawn_local(async move {
                let result = match &editing_id {
                    Some(id) => {
                        fetch_json(
                            "PATCH",
                            &format!("/api/dashboard/ads/{id}"),
                            Some(&json!({ "text": text, "url": url })),
                        )
                        .await
                    }
                    None => {
                        fetch_json(
                            "POST",
                            "/api/dashboard/ads",
                            Some(&json!({ "guildId": guild_id, "text": text, "url": url })),
                        )
                        .await
                    }
                };
                match result {
                    Ok((true, _, _)) => {
                        {
                            let mut st = state.borrow_mut();
                            st.saved = Some(
                                if editing_id.is_some() {
                                    "申請内容を更新しました"
                                } else {
                                    "申請しました。審査結果はこのページで確認できます"
                                }
                                .to_string(),
                            );
                            st.text = String::new();
                            st.url = String::new();
                            st.editing_id = None;
                            st.form_error = None;
                        }
                        let _ = reload(&state).await;
                    }
                    Ok((_ok, _status, data)) => {
                        let mut st = state.borrow_mut();
                        st.form_error = Some(
                            data.get("error")
                                .and_then(|v| v.as_str())
                                .unwrap_or("申請できませんでした")
                                .to_string(),
                        );
                    }
                    Err(()) => {
                        let mut st = state.borrow_mut();
                        st.form_error = Some("申請できませんでした".to_string());
                    }
                }
                state.borrow_mut().submitting = false;
                render(&root, &state.borrow());
            });
        }) as Box<dyn FnMut(Event)>);
        let _ = root.add_event_listener_with_callback("submit", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // 編集開始／編集をやめる。
    {
        let state = state.clone();
        let root_ev = root.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if let Some(btn) = closest_act(&target, "edit") {
                let id = btn.get_attribute("data-id").unwrap_or_default();
                let mut st = state.borrow_mut();
                if let Some(app) = st
                    .applications
                    .iter()
                    .find(|a| str_of(a, "id") == id)
                    .cloned()
                {
                    st.editing_id = Some(str_of(&app, "id"));
                    st.guild_id = str_of(&app, "guild_id");
                    st.text = str_of(&app, "text");
                    st.url = str_of(&app, "url");
                    st.form_error = None;
                    st.saved = None;
                }
                drop(st);
                render(&root_ev, &state.borrow());
            } else if closest_act(&target, "cancel-edit").is_some() {
                {
                    let mut st = state.borrow_mut();
                    if st.submitting {
                        return;
                    }
                    st.text = String::new();
                    st.url = String::new();
                    st.editing_id = None;
                    st.form_error = None;
                }
                render(&root_ev, &state.borrow());
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = root.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}
