//! ヘッダー右端のハンバーガーメニュー（原本: web/app/one-prompter/OpMenu.tsx）。
//!
//! 開閉・アカウント表示・自前 API キー管理。ユーザー情報はサーバーが
//! #op-config の JSON アイランドで渡す（layout.tsx がセッションから作る
//! データ相当）。キー API は /api/one-prompter/key。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::json;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlInputElement, KeyboardEvent, MouseEvent};

use crate::util::{closest_act, document, esc_html, fetch_json, query, script_json};

#[derive(Clone)]
struct KeyStatus {
    registered: bool,
    masked: Option<String>,
}

#[derive(Default)]
struct MenuState {
    open: bool,
    user_name: Option<String>,
    avatar_url: Option<String>,
    google_enabled: bool,
    user_key_enabled: bool,
    key_status: Option<KeyStatus>,
    key_draft: String,
    key_busy: bool,
    key_note: String,
}

fn render_panel(menu: &Element, st: &MenuState) {
    // 既存パネルを取り除く。
    if let Some(panel) = query(menu, ".op-menu-panel") {
        panel.remove();
    }
    if let Some(btn) = query(menu, ".op-menu-button") {
        let _ = btn.set_attribute("aria-expanded", if st.open { "true" } else { "false" });
    }
    if !st.open {
        return;
    }
    let mut section = String::new();
    if let Some(name) = &st.user_name {
        let avatar = match &st.avatar_url {
            Some(url) => format!(
                "<img class=\"op-menu-avatar\" src=\"{}\" alt=\"\" width=\"28\" height=\"28\">",
                esc_html(url)
            ),
            None => String::new(),
        };
        section.push_str(&format!(
            "<p class=\"op-menu-user\">{avatar}<span class=\"op-menu-username\">{}</span></p>\
<form action=\"/api/auth/logout?next=/one-prompter\" method=\"post\">\
<button type=\"submit\" class=\"op-menu-logout\">ログアウト</button></form>",
            esc_html(name)
        ));
        if st.user_key_enabled {
            let mut key = String::from(
                "<div class=\"op-menu-key\"><p class=\"op-menu-key-label\">自分のAPIキー</p>",
            );
            match &st.key_status {
                Some(ks) if ks.registered => {
                    key.push_str(&format!(
                        "<p class=\"op-menu-key-masked\">{}（登録済み）</p>\
<button type=\"button\" class=\"op-menu-logout\" data-act=\"key-remove\"{}>削除</button>",
                        esc_html(ks.masked.as_deref().unwrap_or("")),
                        if st.key_busy { " disabled" } else { "" }
                    ));
                }
                _ => {
                    let register_disabled = if st.key_busy || st.key_draft.trim().is_empty() {
                        " disabled"
                    } else {
                        ""
                    };
                    key.push_str(&format!(
                        "<input type=\"password\" class=\"op-menu-key-input\" value=\"{}\" placeholder=\"APIキーを入力\" autocomplete=\"off\">\
<button type=\"button\" class=\"op-menu-logout\" data-act=\"key-register\"{register_disabled}>登録</button>\
<p class=\"op-menu-note\">登録すると、生成はあなたのキーで動きます。</p>",
                        esc_html(&st.key_draft)
                    ));
                }
            }
            if !st.key_note.is_empty() {
                key.push_str(&format!(
                    "<p class=\"op-menu-note\">{}</p>",
                    esc_html(&st.key_note)
                ));
            }
            key.push_str("</div>");
            section.push_str(&key);
        }
    } else {
        section.push_str(
            "<a class=\"op-menu-login\" href=\"/api/auth/discord/authorize?next=/one-prompter\">Discord でログイン</a>",
        );
        if st.google_enabled {
            section.push_str(
                "<a class=\"op-menu-login\" href=\"/api/auth/google/authorize?next=/one-prompter\">Google でログイン</a>",
            );
        }
        section.push_str("<p class=\"op-menu-note\">ログインしなくても使えます。</p>");
    }
    let nav = document().create_element("nav").expect("nav");
    nav.set_class_name("op-menu-panel");
    let _ = nav.set_attribute("aria-label", "メニュー");
    nav.set_inner_html(&format!(
        "<div class=\"op-menu-head\"><span>メニュー</span>\
<button type=\"button\" class=\"op-menu-close\" aria-label=\"メニューを閉じる\" data-act=\"close\">×</button></div>\
<div class=\"op-menu-section\">{section}</div>"
    ));
    let _ = menu.append_child(&nav);
}

fn set_open(state: &Rc<RefCell<MenuState>>, menu: &Element, open: bool) {
    {
        let mut st = state.borrow_mut();
        st.open = open;
    }
    render_panel(menu, &state.borrow());
    // 開いたタイミングでキー登録状態を取りに行く（未取得のときだけ）。
    let should_fetch = {
        let st = state.borrow();
        open && st.user_name.is_some() && st.user_key_enabled && st.key_status.is_none()
    };
    if should_fetch {
        let state = state.clone();
        let menu = menu.clone();
        spawn_local(async move {
            if let Ok((ok, _status, data)) = fetch_json("GET", "/api/one-prompter/key", None).await
            {
                if ok {
                    let mut st = state.borrow_mut();
                    st.key_status = Some(KeyStatus {
                        registered: data
                            .get("registered")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false),
                        masked: data
                            .get("masked")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                    });
                    drop(st);
                    if state.borrow().open {
                        render_panel(&menu, &state.borrow());
                    }
                }
            }
        });
    }
}

pub fn init() {
    let Some(menu) = document().query_selector(".op-menu").ok().flatten() else {
        return;
    };
    let Some(config_el) = document().get_element_by_id("op-config") else {
        return;
    };
    let Some(config) = script_json(&config_el) else {
        return;
    };
    let (user_name, avatar_url) = match config.get("user") {
        Some(user) if !user.is_null() => (
            user.get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            user.get("avatarUrl")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
        ),
        _ => (None, None),
    };
    let state = Rc::new(RefCell::new(MenuState {
        open: false,
        user_name,
        avatar_url,
        google_enabled: config
            .get("googleEnabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        user_key_enabled: config
            .get("userKeyEnabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        key_status: None,
        key_draft: String::new(),
        key_busy: false,
        key_note: String::new(),
    }));

    // 開閉ボタン。
    if let Some(btn) = query(&menu, ".op-menu-button") {
        let state = state.clone();
        let menu_ev = menu.clone();
        let cb = Closure::wrap(Box::new(move |_ev: Event| {
            let open = state.borrow().open;
            set_open(&state, &menu_ev, !open);
        }) as Box<dyn FnMut(Event)>);
        let _ = btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // パネル内の操作（委譲）。
    {
        let state = state.clone();
        let menu_ev = menu.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if closest_act(&target, "close").is_some() {
                set_open(&state, &menu_ev, false);
            } else if closest_act(&target, "key-register").is_some() {
                let api_key = state.borrow().key_draft.trim().to_string();
                if api_key.is_empty() || state.borrow().key_busy {
                    return;
                }
                {
                    let mut st = state.borrow_mut();
                    st.key_busy = true;
                    st.key_note = String::new();
                }
                render_panel(&menu_ev, &state.borrow());
                let state = state.clone();
                let menu = menu_ev.clone();
                spawn_local(async move {
                    let result = fetch_json(
                        "POST",
                        "/api/one-prompter/key",
                        Some(&json!({ "apiKey": api_key })),
                    )
                    .await;
                    let mut st = state.borrow_mut();
                    st.key_busy = false;
                    match result {
                        Ok((true, _, data)) => {
                            st.key_status = Some(KeyStatus {
                                registered: true,
                                masked: data
                                    .get("masked")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string()),
                            });
                            st.key_draft = String::new();
                        }
                        _ => {
                            st.key_note =
                                "登録できませんでした。キーを確認してください。".to_string();
                        }
                    }
                    drop(st);
                    if state.borrow().open {
                        render_panel(&menu, &state.borrow());
                    }
                });
            } else if closest_act(&target, "key-remove").is_some() {
                if state.borrow().key_busy {
                    return;
                }
                {
                    let mut st = state.borrow_mut();
                    st.key_busy = true;
                    st.key_note = String::new();
                }
                render_panel(&menu_ev, &state.borrow());
                let state = state.clone();
                let menu = menu_ev.clone();
                spawn_local(async move {
                    let result = fetch_json("DELETE", "/api/one-prompter/key", None).await;
                    let mut st = state.borrow_mut();
                    st.key_busy = false;
                    match result {
                        Ok((true, _, _)) => {
                            st.key_status = Some(KeyStatus {
                                registered: false,
                                masked: None,
                            });
                        }
                        _ => {
                            st.key_note = "削除できませんでした。".to_string();
                        }
                    }
                    drop(st);
                    if state.borrow().open {
                        render_panel(&menu, &state.borrow());
                    }
                });
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = menu.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // キー入力（登録ボタンの活性をその場で切り替える）。
    {
        let state = state.clone();
        let menu_ev = menu.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if !target.class_list().contains("op-menu-key-input") {
                return;
            }
            let input: HtmlInputElement = target.dyn_into().expect("input");
            state.borrow_mut().key_draft = input.value();
            if let Some(panel) = query(&menu_ev, ".op-menu-panel") {
                if let Some(btn) = query(&panel, "[data-act=\"key-register\"]") {
                    let btn: web_sys::HtmlButtonElement = btn.dyn_into().expect("button");
                    let st = state.borrow();
                    btn.set_disabled(st.key_busy || st.key_draft.trim().is_empty());
                }
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = menu.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // 外側クリックと Esc で閉じる（開いている間だけ効く）。
    {
        let state = state.clone();
        let menu_ev = menu.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            if !state.borrow().open {
                return;
            }
            let mouse: MouseEvent = ev.dyn_into().expect("mouse event");
            if let Some(target) = mouse
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Node>().ok())
            {
                if !menu_ev.contains(Some(&target)) {
                    set_open(&state, &menu_ev, false);
                }
            }
        }) as Box<dyn FnMut(Event)>);
        let _ =
            document().add_event_listener_with_callback("mousedown", cb.as_ref().unchecked_ref());
        cb.forget();
    }
    {
        let state = state.clone();
        let menu_ev = menu.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            if !state.borrow().open {
                return;
            }
            let key: KeyboardEvent = ev.dyn_into().expect("keyboard event");
            if key.key() == "Escape" {
                set_open(&state, &menu_ev, false);
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = document().add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}
