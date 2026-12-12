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

pub fn __global__store() -> &'static std::sync::Mutex<KVStore> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<KVStore>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")))
}

pub fn __data__image_store() -> &'static KVStore {
    static DATA: std::sync::OnceLock<KVStore> = std::sync::OnceLock::new();
    DATA.get_or_init(|| todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature"))
}

pub fn __data__reasoning_store() -> &'static KVStore {
    static DATA: std::sync::OnceLock<KVStore> = std::sync::OnceLock::new();
    DATA.get_or_init(|| todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature"))
}

pub async fn ensure_loaded() {
    (__global__store().lock().unwrap().clone().load_all()).await;
    (__data__image_store().load_all()).await;
    (__data__reasoning_store().load_all()).await;
}

pub fn get_model(user_id: i64) -> Option<String> {
    let mut value = __get(
        &__global__store().lock().unwrap().clone().load_local(),
        &format!("{}", user_id),
    );
    (if (value.is_string()) && !(value.as_str().unwrap().to_string().trim().to_string()).is_empty()
    {
        Some(value.as_str().unwrap().to_string())
    } else {
        {
            let _ = (());
            None
        }
    })
    .map(|__x| __str_of(&(__x)))
}

pub async fn set_model(user_id: i64, model: String) {
    (__global__store().lock().unwrap().clone().set(
        format!("{}", user_id),
        &(serde_json::to_value(&(model)).unwrap()),
        true,
    ))
    .await;
}

pub fn get_image_model(user_id: i64) -> Option<String> {
    let mut value = __get(&__data__image_store().load_local(), &format!("{}", user_id));
    (if (value.is_string()) && !(value.as_str().unwrap().to_string().trim().to_string()).is_empty()
    {
        Some(value.as_str().unwrap().to_string())
    } else {
        {
            let _ = (());
            None
        }
    })
    .map(|__x| __str_of(&(__x)))
}

pub async fn set_image_model(user_id: i64, model: String) {
    (__data__image_store().set(
        format!("{}", user_id),
        &(serde_json::to_value(&(model)).unwrap()),
        true,
    ))
    .await;
}

pub fn get_reasoning_effort(user_id: i64) -> Option<String> {
    let mut value = __get(
        &__data__reasoning_store().load_local(),
        &format!("{}", user_id),
    );
    (if (value.is_string()) && !(value.as_str().unwrap().to_string().trim().to_string()).is_empty()
    {
        Some(value.as_str().unwrap().to_string())
    } else {
        {
            let _ = (());
            None
        }
    })
    .map(|__x| __str_of(&(__x)))
}

pub async fn set_reasoning_effort(user_id: i64, effort: String) {
    (__data__reasoning_store().set(
        format!("{}", user_id),
        &(serde_json::to_value(&(effort)).unwrap()),
        true,
    ))
    .await;
}

pub async fn clear_reasoning_effort(user_id: i64) {
    (__data__reasoning_store().delete(format!("{}", user_id), true)).await;
}

// UNIMPLEMENTED: function `set_store_for_tests` has unannotated parameter(s): store (core/general/ai/ai_preferences.py:48:0)

fn main() {}
