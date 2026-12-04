//! g3 ルート共通の小さな補助（原本の各 route.ts 内ローカル関数相当）。

use axum::http::StatusCode;
use axum::response::Response;
use serde_json::Value;

use crate::api::worldbox::wb_error;

/// 原本の errorResponse: `{ error: code }` だけを返す。
pub fn err(status: StatusCode, code: &str) -> Response {
    wb_error(status, code)
}

pub fn err400(code: &str) -> Response {
    err(StatusCode::BAD_REQUEST, code)
}

pub fn err403(code: &str) -> Response {
    err(StatusCode::FORBIDDEN, code)
}

pub fn err409(code: &str) -> Response {
    err(StatusCode::CONFLICT, code)
}

pub fn err500(code: &str) -> Response {
    err(StatusCode::INTERNAL_SERVER_ERROR, code)
}

pub fn err503(code: &str) -> Response {
    err(StatusCode::SERVICE_UNAVAILABLE, code)
}

/// body フィールド（無ければ Null）。
pub fn field<'a>(body: &'a Value, key: &str) -> &'a Value {
    body.get(key).unwrap_or(&Value::Null)
}

/// 文字列フィールド（文字列でなければ None）。
pub fn field_str(body: &Value, key: &str) -> Option<String> {
    body.get(key).and_then(|v| v.as_str()).map(str::to_string)
}

/// JS の Number(...) に近い数値化（数値のみ通す）。
pub fn as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64().filter(|f| f.is_finite()),
        _ => None,
    }
}

/// Discord ID の形（数字 5〜25 桁）。原本の /^\d{5,25}$/。
pub fn discord_id_shape(text: &str) -> bool {
    (5..=25).contains(&text.len()) && text.chars().all(|c| c.is_ascii_digit())
}

/// URL クエリ文字列から値を取る（原本の searchParams.get 相当）。
pub fn query_param(query: Option<&str>, key: &str) -> Option<String> {
    let query = query?;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if percent_decode(k) == key {
            return Some(percent_decode(v));
        }
    }
    None
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// JS の Number.prototype.toString(36) 近似（整数部のみ、stalls のオプ ID 用）。
pub fn base36(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut chars = Vec::new();
    while n > 0 {
        let d = (n % 36) as u8;
        chars.push(if d < 10 { b'0' + d } else { b'a' + (d - 10) });
        n /= 36;
    }
    chars.reverse();
    String::from_utf8(chars).unwrap_or_default()
}

/// オプの status を取り出す。
pub fn op_status(op: &Value) -> &str {
    op.get("status").and_then(|v| v.as_str()).unwrap_or("")
}

/// オプの error を取り出す。
pub fn op_error(op: &Value) -> Option<String> {
    op.get("error")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}
