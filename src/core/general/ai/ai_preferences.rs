//! ユーザーごとのAIモデル設定。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/general/ai/ai_preferences.py:4:0)

pub async fn ensure_loaded() {
    (_store.load_all()).await;
    (_image_store.load_all()).await;
    (_reasoning_store.load_all()).await;
}

pub fn get_model(user_id: i64) -> Option<String> {
    let mut value = _store.load_local().get(format!("{}", user_id));
    Some(
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") && value.strip()
        {
            value
        } else {
            ()
        },
    )
}

pub async fn set_model(user_id: i64, model: String) {
    (_store.set(format!("{}", user_id), model)).await;
}

pub fn get_image_model(user_id: i64) -> Option<String> {
    let mut value = _image_store.load_local().get(format!("{}", user_id));
    Some(
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") && value.strip()
        {
            value
        } else {
            ()
        },
    )
}

pub async fn set_image_model(user_id: i64, model: String) {
    (_image_store.set(format!("{}", user_id), model)).await;
}

pub fn get_reasoning_effort(user_id: i64) -> Option<String> {
    let mut value = _reasoning_store.load_local().get(format!("{}", user_id));
    Some(
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") && value.strip()
        {
            value
        } else {
            ()
        },
    )
}

pub async fn set_reasoning_effort(user_id: i64, effort: String) {
    (_reasoning_store.set(format!("{}", user_id), effort)).await;
}

pub async fn clear_reasoning_effort(user_id: i64) {
    (_reasoning_store.delete(format!("{}", user_id))).await;
}

// UNIMPLEMENTED: function `set_store_for_tests` has unannotated parameter(s): store (core/general/ai/ai_preferences.py:48:0)

pub fn main() {
    let mut _store = KVStore("ai_preferences");
    let mut _image_store = KVStore("image_preferences");
    let mut _reasoning_store = KVStore("reasoning_preferences");
}
