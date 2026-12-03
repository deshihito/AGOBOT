//! 元: core/general/ai/ai_preferences.py
//!
//! ユーザーごとの AI モデル設定の読み出し条件。KVStore への保存は配線側で、
//! ここでは「保存値が有効な設定として読めるか」だけを移植する。
//! 3種類の設定（モデル / 画像モデル / 思考強度）で読み出し条件は同一。

use super::Json;
use std::collections::HashMap;

/// 保存値を読む。文字列で、空白だけではない場合だけ Some。
/// 値は原本どおり整形せずそのまま返す。
pub fn get_preference(store: &HashMap<String, Json>, user_id: i64) -> Option<String> {
    match store.get(&user_id.to_string()) {
        Some(Json::Str(value)) if !value.trim().is_empty() => Some(value.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_preference_matches_python() {
        // オラクル: prefs_get_model
        let mut store = HashMap::new();
        store.insert("123".to_string(), Json::Str("model-x".to_string()));
        store.insert("456".to_string(), Json::Str("  ".to_string()));
        store.insert("789".to_string(), Json::Int(42));
        assert_eq!(get_preference(&store, 123).as_deref(), Some("model-x"));
        assert_eq!(get_preference(&store, 456), None);
        assert_eq!(get_preference(&store, 789), None);
        assert_eq!(get_preference(&store, 999), None);
    }
}
