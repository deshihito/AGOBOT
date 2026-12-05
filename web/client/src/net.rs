//! fetch の薄いラッパー（原本の各クライアントが直接使っていた fetch の共通分）。
//!
//! 戻り値は serde_json::Value。HTTP エラーはステータスと本文（{"error": ...}
//! 形式が基本）をそのまま返し、呼び出し側が原本どおり文言を取り出す。

use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Headers, RequestInit, Response};

use crate::util::window;

async fn fetch_response(url: &str, init: &RequestInit) -> Result<Response, String> {
    let promise = window().fetch_with_str_and_init(url, init);
    let value = JsFuture::from(promise)
        .await
        .map_err(|_| "通信に失敗しました。".to_string())?;
    value
        .dyn_into::<Response>()
        .map_err(|_| "通信に失敗しました。".to_string())
}

/// GET して JSON を読む（原本 fetch(url, { cache: "no-store" }) 相当）。
pub async fn get_json(url: &str) -> Result<(u16, Value), String> {
    let init = RequestInit::new();
    init.set_method("GET");
    init.set_cache(web_sys::RequestCache::NoStore);
    let res = fetch_response(url, &init).await?;
    read_json(res).await
}

/// JSON を POST して JSON を読む（原本 postJson 相当）。
pub async fn post_json(url: &str, body: &Value) -> Result<(u16, Value), String> {
    let init = RequestInit::new();
    init.set_method("POST");
    let headers = Headers::new().map_err(|_| "通信に失敗しました。".to_string())?;
    let _ = headers.set("Content-Type", "application/json");
    init.set_headers(&headers);
    init.set_body(&wasm_bindgen::JsValue::from_str(&body.to_string()));
    let res = fetch_response(url, &init).await?;
    read_json(res).await
}

async fn read_json(res: Response) -> Result<(u16, Value), String> {
    let status = res.status();
    let text = match res.text() {
        Ok(promise) => match JsFuture::from(promise).await {
            Ok(v) => v.as_string().unwrap_or_default(),
            Err(_) => String::new(),
        },
        Err(_) => String::new(),
    };
    let data = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
    Ok((status, data))
}

/// `{"error": "..."}` から文言を取り出す（原本 errorText 相当）。
pub fn error_text(data: &Value, fallback: &str) -> String {
    data.get("error")
        .and_then(|v| v.as_str())
        .unwrap_or(fallback)
        .to_string()
}

/// URL エンコード（encodeURIComponent 相当の最小実装）。
pub fn encode_uri_component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_token() {
        assert_eq!(encode_uri_component("a b&c"), "a%20b%26c");
        assert_eq!(encode_uri_component("ABC-1_2.3"), "ABC-1_2.3");
    }

    #[test]
    fn error_text_reads_error_field() {
        let data = serde_json::json!({ "error": "だめです" });
        assert_eq!(error_text(&data, "fallback"), "だめです");
        assert_eq!(error_text(&Value::Null, "fallback"), "fallback");
    }
}
