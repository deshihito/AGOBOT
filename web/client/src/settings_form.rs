//! ダッシュボード設定フォーム（原本: web/app/dashboard/[guildId]/SettingsForm.tsx）。
//!
//! サーバーが原本と同じ構造のフォームを描画し、ここが初期値変換・入力状態・
//! 保存（PUT /api/dashboard/guilds/{guildId}）を担う。初期値変換と payload
//! 変換は原本の関数をそのまま写した純関数で、単体テストで固定する。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::{Map, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Element, Headers, HtmlButtonElement, HtmlInputElement, HtmlOptionElement, HtmlSelectElement,
    HtmlTextAreaElement, RequestInit,
};

use crate::util::{document, query, query_all, query_all_doc, window};

pub const INT_TOKEN_PREFIX: &str = "#int:";

/// JS の数値→文字列（整数は小数点なし）。
pub fn js_num(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// 原本 lib/dashboard-core の unwrapId。
pub fn unwrap_id(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        if let Some(rest) = text.strip_prefix(INT_TOKEN_PREFIX) {
            return rest.to_string();
        }
        return text.to_string();
    }
    if let Some(number) = value.as_f64() {
        return js_num(number.trunc());
    }
    String::new()
}

fn initial_text(value: &Value) -> String {
    let unwrapped = unwrap_id(value);
    if !unwrapped.is_empty() {
        return unwrapped;
    }
    value.as_str().unwrap_or_default().to_string()
}

fn initial_list(value: &Value) -> String {
    let Some(items) = value.as_array() else {
        return String::new();
    };
    items
        .iter()
        .map(unwrap_id)
        .filter(|item| !item.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn initial_rate_map(value: &Value) -> String {
    let Some(map) = value.as_object() else {
        return String::new();
    };
    let mut lines = Vec::new();
    for (key, rate) in map {
        // 原本: 数値の count / window_seconds が揃った行だけを出す。
        if let Some(rate) = rate.as_object() {
            if let (Some(count), Some(window)) = (
                rate.get("count").and_then(|v| v.as_f64()),
                rate.get("window_seconds").and_then(|v| v.as_f64()),
            ) {
                lines.push(format!("{key} {} {}", js_num(count), js_num(window)));
            }
        }
    }
    lines.join("\n")
}

fn initial_emoji_role_map(value: &Value) -> String {
    let Some(map) = value.as_object() else {
        return String::new();
    };
    map.iter()
        .map(|(emoji, role)| format!("{emoji}={}", unwrap_id(role)))
        .filter(|line| !line.ends_with('='))
        .collect::<Vec<_>>()
        .join("\n")
}

fn initial_level_role_map(value: &Value) -> String {
    let Some(map) = value.as_object() else {
        return String::new();
    };
    let mut entries: Vec<(&String, &Value)> = map.iter().collect();
    entries.sort_by(|a, b| {
        let na = a.0.parse::<f64>().unwrap_or(f64::NAN);
        let nb = b.0.parse::<f64>().unwrap_or(f64::NAN);
        na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal)
    });
    entries
        .iter()
        .map(|(level, role)| format!("{level}={}", unwrap_id(role)))
        .filter(|line| !line.ends_with('='))
        .collect::<Vec<_>>()
        .join("\n")
}

fn initial_schedule_list(value: &Value) -> String {
    let Some(items) = value.as_array() else {
        return String::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let time = item.get("time")?.as_str()?;
            let message = item.get("message")?.as_str()?;
            Some(format!("{time} {message}"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn initial_bot_rule_map(section_value: &Value) -> String {
    let Some(map) = section_value.as_object() else {
        return String::new();
    };
    let mut lines = Vec::new();
    for (bot_id, entry) in map {
        let channels: Vec<String> = entry
            .get("allowed_channel_ids")
            .and_then(|v| v.as_array())
            .map(|items| {
                items
                    .iter()
                    .map(unwrap_id)
                    .filter(|item| !item.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        if channels.is_empty() {
            continue;
        }
        let id = {
            let unwrapped = unwrap_id(&Value::String(bot_id.clone()));
            if unwrapped.is_empty() {
                bot_id.clone()
            } else {
                unwrapped
            }
        };
        let mut line = format!("{id} {}", channels.join(","));
        if let Some(rate) = entry.get("rate").and_then(|v| v.as_object()) {
            if let (Some(count), Some(window)) = (
                rate.get("count").and_then(|v| v.as_f64()),
                rate.get("window_seconds").and_then(|v| v.as_f64()),
            ) {
                line.push_str(&format!(" {} {}", js_num(count), js_num(window)));
            }
        }
        lines.push(line);
    }
    lines.join("\n")
}

/// フィールドの現在値（原本 SettingsForm の state と同じ表現）。
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Bool(bool),
    Text(String),
}

impl FieldValue {
    pub fn as_text(&self) -> String {
        match self {
            FieldValue::Bool(on) => if *on { "true" } else { "false" }.to_string(),
            FieldValue::Text(text) => text.clone(),
        }
    }
}

fn option_values(field: &Value) -> Vec<String> {
    field
        .get("options")
        .and_then(|v| v.as_array())
        .map(|options| {
            options
                .iter()
                .map(|option| match option.get("value") {
                    Some(Value::String(text)) => text.clone(),
                    Some(Value::Number(number)) => js_num(number.as_f64().unwrap_or(0.0)),
                    Some(Value::Bool(on)) => if *on { "true" } else { "false" }.to_string(),
                    _ => String::new(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 原本 SettingsForm の初期 state 構築。
pub fn initial_state(spec: &Value, initial: &Value) -> Vec<(String, FieldValue)> {
    let mut state = Vec::new();
    let Some(fields) = spec.get("fields").and_then(|v| v.as_array()) else {
        return state;
    };
    for field in fields {
        let name = field.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let kind = field.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let raw = initial.get(name).cloned().unwrap_or(Value::Null);
        let default = field.get("default").cloned().unwrap_or(Value::Null);
        let value = match kind {
            "bool" => FieldValue::Bool(raw.as_bool().unwrap_or(default == Value::Bool(true))),
            "role_list" | "id_list" => FieldValue::Text(initial_list(&raw)),
            "rate_map" => FieldValue::Text(initial_rate_map(&raw)),
            "emoji_role_map" => FieldValue::Text(initial_emoji_role_map(&raw)),
            "level_role_map" => FieldValue::Text(initial_level_role_map(&raw)),
            "schedule_list" => FieldValue::Text(initial_schedule_list(&raw)),
            "bot_rule_map" => FieldValue::Text(initial_bot_rule_map(&initial.clone())),
            "text_list" => FieldValue::Text(match raw.as_array() {
                Some(items) => items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
                None => String::new(),
            }),
            "number" | "enum_number" => FieldValue::Text(if let Some(number) = raw.as_f64() {
                js_num(number)
            } else if let Some(number) = default.as_f64() {
                js_num(number)
            } else {
                String::new()
            }),
            "enum" => FieldValue::Text(if let Some(text) = raw.as_str() {
                text.to_string()
            } else if let Some(text) = default.as_str() {
                text.to_string()
            } else {
                option_values(field).into_iter().next().unwrap_or_default()
            }),
            "preset" => FieldValue::Text(preset_initial(field, initial)),
            "text" => FieldValue::Text(if let Some(text) = raw.as_str() {
                text.to_string()
            } else if let Some(text) = default.as_str() {
                text.to_string()
            } else {
                String::new()
            }),
            _ => FieldValue::Text(initial_text(&raw)),
        };
        state.push((name.to_string(), value));
    }
    state
}

/// 原本の preset 初期選択: presetValues の各項目がセクション全体の現在値と
/// すべて一致するプリセット名（無ければ先頭の選択肢）。
fn preset_initial(field: &Value, section_initial: &Value) -> String {
    let options = option_values(field);
    if let Some(presets) = field.get("presetValues").and_then(|v| v.as_object()) {
        for (name, preset) in presets {
            let Some(entries) = preset.as_object() else {
                continue;
            };
            let all_match = entries
                .iter()
                .all(|(key, value)| section_initial.get(key) == Some(value));
            if all_match {
                return name.clone();
            }
        }
    }
    options.into_iter().next().unwrap_or_default()
}

fn split_ws_comma(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_whitespace() || ch == ',' {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn split_text_list(text: &str) -> Vec<String> {
    text.split(['\n', '、', ','])
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

/// 原本 SettingsForm の payload 構築（buildPayload）。
pub fn build_payload(spec: &Value, state: &HashMap<String, FieldValue>) -> Value {
    let mut payload = Map::new();
    let Some(fields) = spec.get("fields").and_then(|v| v.as_array()) else {
        return Value::Object(payload);
    };
    for field in fields {
        let name = field.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let kind = field.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let current = state.get(name);
        let value = match kind {
            "bool" => Value::Bool(matches!(current, Some(FieldValue::Bool(true)))),
            "role_list" | "id_list" => {
                let text = current.map(|v| v.as_text()).unwrap_or_default();
                Value::Array(
                    split_ws_comma(&text)
                        .into_iter()
                        .map(Value::String)
                        .collect(),
                )
            }
            "text_list" => {
                let text = current.map(|v| v.as_text()).unwrap_or_default();
                Value::Array(
                    split_text_list(&text)
                        .into_iter()
                        .map(Value::String)
                        .collect(),
                )
            }
            "number" | "enum_number" => {
                let text = current.map(|v| v.as_text()).unwrap_or_default();
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    // 原本: 空の数値フィールドは payload にキーを含めない。
                    continue;
                }
                match trimmed.parse::<f64>() {
                    Ok(number) => serde_json::Number::from_f64(number)
                        .map(Value::Number)
                        .unwrap_or(Value::Null),
                    // JS の Number() が NaN になる入力は JSON 化で null になる。
                    Err(_) => Value::Null,
                }
            }
            _ => Value::String(current.map(|v| v.as_text()).unwrap_or_default()),
        };
        payload.insert(name.to_string(), value);
    }
    Value::Object(payload)
}

// ===== DOM 配線 =====

struct FormCtx {
    spec: Value,
    section: String,
    guild_id: String,
    state: RefCell<HashMap<String, FieldValue>>,
    toggle_name: Option<String>,
}

fn read_control(el: &Element) -> Option<FieldValue> {
    let kind = el.get_attribute("data-kind").unwrap_or_default();
    if kind == "bool" {
        let input = el.clone().dyn_into::<HtmlInputElement>().ok()?;
        return Some(FieldValue::Bool(input.checked()));
    }
    if let Ok(select) = el.clone().dyn_into::<HtmlSelectElement>() {
        if select.multiple() {
            let options = select.selected_options();
            let mut values = Vec::new();
            for i in 0..options.length() {
                if let Some(node) = options.item(i) {
                    if let Ok(option) = node.dyn_into::<HtmlOptionElement>() {
                        values.push(option.value());
                    }
                }
            }
            return Some(FieldValue::Text(values.join("\n")));
        }
        return Some(FieldValue::Text(select.value()));
    }
    if let Ok(input) = el.clone().dyn_into::<HtmlInputElement>() {
        return Some(FieldValue::Text(input.value()));
    }
    if let Ok(area) = el.clone().dyn_into::<HtmlTextAreaElement>() {
        return Some(FieldValue::Text(area.value()));
    }
    None
}

fn submit_button(form: &Element) -> Option<HtmlButtonElement> {
    query(form, ".settings-actions button").and_then(|el| el.dyn_into::<HtmlButtonElement>().ok())
}

fn clear_status(form: &Element) {
    for saved in query_all(form, ".settings-saved") {
        saved.remove();
    }
    for errors in query_all(form, "ul.login-error") {
        errors.remove();
    }
}

fn set_idle(form: &Element) {
    clear_status(form);
    if let Some(button) = submit_button(form) {
        button.set_disabled(false);
        button.set_text_content(Some("保存する"));
    }
}

fn show_saved(form: &Element) {
    clear_status(form);
    if let Some(button) = submit_button(form) {
        button.set_disabled(false);
        button.set_text_content(Some("保存する"));
    }
    if let Some(actions) = query(form, ".settings-actions") {
        if let Ok(span) = document().create_element("span") {
            span.set_class_name("settings-saved");
            span.set_attribute("role", "status").ok();
            span.set_text_content(Some("保存しました。Botへの反映には1分ほどかかります。"));
            let _ = actions.append_child(&span);
        }
    }
}

fn show_errors(form: &Element, errors: &[String]) {
    clear_status(form);
    if let Some(button) = submit_button(form) {
        button.set_disabled(false);
        button.set_text_content(Some("保存する"));
    }
    if let Ok(ul) = document().create_element("ul") {
        ul.set_class_name("login-error");
        ul.set_attribute("role", "alert").ok();
        for error in errors {
            if let Ok(li) = document().create_element("li") {
                li.set_text_content(Some(error));
                let _ = ul.append_child(&li);
            }
        }
        let _ = form.append_child(&ul);
    }
}

fn update_toggle_ui(form: &Element, ctx: &FormCtx) {
    let Some(name) = &ctx.toggle_name else {
        return;
    };
    let on = matches!(ctx.state.borrow().get(name), Some(FieldValue::Bool(true)));
    if let Some(fields) = query(form, ".settings-fields") {
        if on {
            fields.class_list().remove_1("module-off").ok();
        } else {
            fields.class_list().add_1("module-off").ok();
        }
    }
    if let Some(span) = query(form, ".module-toggle span") {
        span.set_text_content(Some(if on { "有効" } else { "無効" }));
    }
}

async fn save(form: Element, ctx: Rc<FormCtx>) {
    if let Some(button) = submit_button(&form) {
        button.set_disabled(true);
        button.set_text_content(Some("保存中…"));
    }
    let payload = build_payload(&ctx.spec, &ctx.state.borrow());
    let mut body = Map::new();
    body.insert("section".to_string(), Value::String(ctx.section.clone()));
    body.insert("values".to_string(), payload);
    let body_text = Value::Object(body).to_string();

    let result: Result<Vec<String>, Vec<String>> = async {
        let comm_error =
            || vec!["通信に失敗しました。時間をおいて再度お試しください。".to_string()];
        let init = RequestInit::new();
        init.set_method("PUT");
        let headers = Headers::new().map_err(|_| comm_error())?;
        headers
            .append("Content-Type", "application/json")
            .map_err(|_| comm_error())?;
        init.set_headers(&headers.into());
        init.set_body(&wasm_bindgen::JsValue::from_str(&body_text));
        let response = JsFuture::from(
            window()
                .fetch_with_str_and_init(&format!("/api/dashboard/guilds/{}", ctx.guild_id), &init),
        )
        .await
        .map_err(|_| comm_error())?;
        let response: web_sys::Response = response.dyn_into().map_err(|_| comm_error())?;
        let ok = response.ok();
        let text = JsFuture::from(response.text().map_err(|_| comm_error())?)
            .await
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default();
        let data: Value = serde_json::from_str(&text).map_err(|_| comm_error())?;
        if ok && data.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            return Ok(Vec::new());
        }
        let errors: Vec<String> = match data.get("errors").and_then(|v| v.as_array()) {
            Some(items) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect(),
            None => vec![data
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("保存できませんでした")
                .to_string()],
        };
        Err(errors)
    }
    .await;

    match result {
        Ok(_) => show_saved(&form),
        Err(errors) => show_errors(&form, &errors),
    }
}

pub fn init() {
    let Some(script) = query_all_doc("script[data-settings-payload]")
        .into_iter()
        .next()
    else {
        return;
    };
    let Some(data) = crate::util::script_json(&script) else {
        return;
    };
    let Some(form) = query_all_doc("form[data-settings-form]").into_iter().next() else {
        return;
    };
    let Some(spec) = data.get("spec").cloned() else {
        return;
    };
    let initial = data.get("initial").cloned().unwrap_or(Value::Null);
    let state: HashMap<String, FieldValue> = initial_state(&spec, &initial).into_iter().collect();
    let toggle_name = spec
        .get("fields")
        .and_then(|v| v.as_array())
        .and_then(|fields| {
            fields.iter().find(|field| {
                field.get("type").and_then(|v| v.as_str()) == Some("bool")
                    && matches!(
                        field.get("name").and_then(|v| v.as_str()),
                        Some("enabled") | Some("notifications_enabled") | Some("welcome_enabled")
                    )
            })
        })
        .and_then(|field| field.get("name"))
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let ctx = Rc::new(FormCtx {
        spec,
        section: data
            .get("section")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        guild_id: data
            .get("guildId")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        state: RefCell::new(state),
        toggle_name,
    });

    // 入力の委譲リスナー（change / input どちらでも状態を読み直す）。
    for event_name in ["change", "input"] {
        let captured = ctx.clone();
        let form_ref = form.clone();
        let on_event = Closure::wrap(Box::new(move |event: web_sys::Event| {
            let Some(target) = event.target() else {
                return;
            };
            let Ok(el) = target.dyn_into::<Element>() else {
                return;
            };
            let Some(name) = el.get_attribute("data-field") else {
                return;
            };
            let Some(value) = read_control(&el) else {
                return;
            };
            captured.state.borrow_mut().insert(name, value);
            if captured.toggle_name.is_some() && el.has_attribute("data-toggle") {
                update_toggle_ui(&form_ref, &captured);
            }
            set_idle(&form_ref);
        }) as Box<dyn FnMut(web_sys::Event)>);
        let _ =
            form.add_event_listener_with_callback(event_name, on_event.as_ref().unchecked_ref());
        on_event.forget();
    }

    let captured = ctx.clone();
    let form_ref = form.clone();
    let on_submit = Closure::wrap(Box::new(move |event: web_sys::Event| {
        event.prevent_default();
        let form = form_ref.clone();
        let ctx = captured.clone();
        wasm_bindgen_futures::spawn_local(async move {
            save(form, ctx).await;
        });
    }) as Box<dyn FnMut(web_sys::Event)>);
    let _ = form.add_event_listener_with_callback("submit", on_submit.as_ref().unchecked_ref());
    on_submit.forget();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unwrap_id_variants() {
        assert_eq!(unwrap_id(&json!("#int:123")), "123");
        assert_eq!(unwrap_id(&json!(123.9)), "123");
        assert_eq!(unwrap_id(&json!("abc")), "abc");
        assert_eq!(unwrap_id(&json!(true)), "");
        assert_eq!(unwrap_id(&Value::Null), "");
    }

    #[test]
    fn initial_conversions() {
        let spec = json!({
            "section": "demo",
            "fields": [
                {"name": "on", "type": "bool"},
                {"name": "roles", "type": "role_list"},
                {"name": "rates", "type": "rate_map"},
                {"name": "levels", "type": "level_role_map"},
                {"name": "count", "type": "number"},
                {"name": "mode", "type": "enum", "options": [{"value": "a"}, {"value": "b"}]},
                {"name": "ch", "type": "channel"},
                {"name": "tags", "type": "text_list"},
                {"name": "plan", "type": "preset",
                 "options": [{"value": "light"}, {"value": "heavy"}],
                 "presetValues": {"light": {"x": 1}, "heavy": {"x": 2}}}
            ]
        });
        let initial = json!({
            "on": true,
            "roles": ["#int:11", 22, ""],
            "rates": {"post": {"count": 3, "window_seconds": 60}},
            "levels": {"10": "r2", "2": "#int:9"},
            "count": 42,
            "mode": "zzz",
            "ch": "#int:777",
            "tags": ["a", "b"],
            "x": 2
        });
        // preset は presetValues の全項目がセクション現在値と一致するかで決まる
        // （ここでは x=2 が heavy に一致）。
        let state: HashMap<String, FieldValue> =
            initial_state(&spec, &initial).into_iter().collect();
        assert_eq!(state["on"], FieldValue::Bool(true));
        assert_eq!(state["roles"], FieldValue::Text("11\n22".into()));
        assert_eq!(state["rates"], FieldValue::Text("post 3 60".into()));
        assert_eq!(state["levels"], FieldValue::Text("2=9\n10=r2".into()));
        assert_eq!(state["count"], FieldValue::Text("42".into()));
        assert_eq!(state["mode"], FieldValue::Text("zzz".into()));
        assert_eq!(state["ch"], FieldValue::Text("777".into()));
        assert_eq!(state["tags"], FieldValue::Text("a\nb".into()));
        assert_eq!(state["plan"], FieldValue::Text("heavy".into()));
    }

    #[test]
    fn preset_matches_section_values() {
        let spec = json!({
            "section": "demo",
            "fields": [
                {"name": "plan", "type": "preset",
                 "options": [{"value": "light"}, {"value": "heavy"}],
                 "presetValues": {"light": {"x": 1}, "heavy": {"x": 2}}}
            ]
        });
        let state: HashMap<String, FieldValue> =
            initial_state(&spec, &json!({"x": 2})).into_iter().collect();
        assert_eq!(state["plan"], FieldValue::Text("heavy".into()));
        let state: HashMap<String, FieldValue> =
            initial_state(&spec, &json!({"x": 9})).into_iter().collect();
        assert_eq!(state["plan"], FieldValue::Text("light".into()));
    }

    #[test]
    fn payload_conversions() {
        let spec = json!({
            "section": "demo",
            "fields": [
                {"name": "on", "type": "bool"},
                {"name": "ids", "type": "id_list"},
                {"name": "tags", "type": "text_list"},
                {"name": "count", "type": "number"},
                {"name": "empty_num", "type": "number"},
                {"name": "name", "type": "text"}
            ]
        });
        let mut state = HashMap::new();
        state.insert("on".to_string(), FieldValue::Bool(true));
        state.insert("ids".to_string(), FieldValue::Text("1, 2\n3".into()));
        state.insert("tags".to_string(), FieldValue::Text("a、b\n c ".into()));
        state.insert("count".to_string(), FieldValue::Text("12.5".into()));
        state.insert("empty_num".to_string(), FieldValue::Text("".into()));
        state.insert("name".to_string(), FieldValue::Text("hello".into()));
        let payload = build_payload(&spec, &state);
        assert_eq!(payload["on"], json!(true));
        assert_eq!(payload["ids"], json!(["1", "2", "3"]));
        assert_eq!(payload["tags"], json!(["a", "b", "c"]));
        assert_eq!(payload["count"], json!(12.5));
        // 空の数値フィールドはキー自体が省略される（原本どおり）。
        assert!(payload.get("empty_num").is_none());
        assert_eq!(payload["name"], json!("hello"));
    }

    #[test]
    fn bot_rule_map_lines() {
        let value = json!({
            "999": {"allowed_channel_ids": ["#int:1", "2"], "rate": {"count": 5, "window_seconds": 30}},
            "888": {"allowed_channel_ids": []}
        });
        assert_eq!(initial_bot_rule_map(&value), "999 1,2 5 30");
    }
}
