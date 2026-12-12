//! ユーザーごとのAIモデル設定。

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}

// from __future__ import annotations (compile-time only)

pub use crate::core::support::storage::KVStore;

pub async fn ensure_loaded() {
    (_store.load_all()).await;
    (_image_store.load_all()).await;
    (_reasoning_store.load_all()).await;
}

pub fn get_model(user_id: i64) -> Option<String> {
    let mut value = __get(&_store.load_local(), &format!("{}", user_id));
    (if (value.is_string()) && value.strip() {
        Some((value).clone())
    } else {
        {
            let _ = (());
            None
        }
    })
    .map(|__x| __str_of(&(__x)))
}

pub async fn set_model(user_id: i64, model: String) {
    (_store.set(
        format!("{}", user_id),
        &(serde_json::to_value(&(model)).unwrap()),
        true,
    ))
    .await;
}

pub fn get_image_model(user_id: i64) -> Option<String> {
    let mut value = __get(&_image_store.load_local(), &format!("{}", user_id));
    (if (value.is_string()) && value.strip() {
        Some((value).clone())
    } else {
        {
            let _ = (());
            None
        }
    })
    .map(|__x| __str_of(&(__x)))
}

pub async fn set_image_model(user_id: i64, model: String) {
    (_image_store.set(
        format!("{}", user_id),
        &(serde_json::to_value(&(model)).unwrap()),
        true,
    ))
    .await;
}

pub fn get_reasoning_effort(user_id: i64) -> Option<String> {
    let mut value = __get(&_reasoning_store.load_local(), &format!("{}", user_id));
    (if (value.is_string()) && value.strip() {
        Some((value).clone())
    } else {
        {
            let _ = (());
            None
        }
    })
    .map(|__x| __str_of(&(__x)))
}

pub async fn set_reasoning_effort(user_id: i64, effort: String) {
    (_reasoning_store.set(
        format!("{}", user_id),
        &(serde_json::to_value(&(effort)).unwrap()),
        true,
    ))
    .await;
}

pub async fn clear_reasoning_effort(user_id: i64) {
    (_reasoning_store.delete(format!("{}", user_id), true)).await;
}

// UNIMPLEMENTED: function `set_store_for_tests` has unannotated parameter(s): store (core/general/ai/ai_preferences.py:48:0)

pub fn main() {
    let mut _store = todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature");
    let mut _image_store = todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature");
    let mut _reasoning_store = todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature");
}
