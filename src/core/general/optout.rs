//! 個人オプトアウト設定（される側の拒否）。
//!
//! 「自分の発言を対象にしないでほしい」というユーザー単位の設定。
//! サーバー単位の BOT fixer（管理者の制限）とは別物で、こちらは本人が
//! 自分の発言についてだけ決める。
//!
//! - commentgacha: コメントガチャで自分の発言が掘り返されない
//! - imakita: 今北産業の要約材料に自分の発言が入らない
//!
//! MIQ の引用拒否は既存の MIQ 設定（miq prefs の refuse）が正で、
//! ここには含めない（パネル側は同じ prefs を読み書きする）。
//!
//! 保存は他の個人設定（翻訳・AIモデル）と同じ KVStore 方式:
//! 読み取りは load_local からの同期参照、書き込みは set。

// from __future__ import annotations (compile-time only)

// typing import (Any) (erased)

pub use crate::core::support::storage::KVStore;

pub const OPTOUT_NAMESPACE: &str = "optout_preferences";

pub const FEATURE_COMMENTGACHA: &str = "commentgacha";

pub const FEATURE_IMAKITA: &str = "imakita";

pub fn __data_FEATURES() -> &'static (String, String) {
    static DATA: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            FEATURE_COMMENTGACHA.to_string(),
            FEATURE_IMAKITA.to_string(),
        )
    })
}

pub fn __data_FEATURE_LABELS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    (FEATURE_COMMENTGACHA).to_string(),
                    serde_json::to_value(&("コメントガチャで掘り返さない")).unwrap(),
                ),
                (
                    (FEATURE_IMAKITA).to_string(),
                    serde_json::to_value(&("今北産業の要約に使わない")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn __global__store() -> &'static std::sync::Mutex<KVStore> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<KVStore>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")))
}

pub async fn ensure_loaded() {
    (__global__store().lock().unwrap().clone().load_all()).await;
}

// UNIMPLEMENTED: function `_raw` has unannotated parameter(s): store (core/general/optout.py:41:0)

// UNIMPLEMENTED: function `get_optouts` has unannotated parameter(s): store (core/general/optout.py:50:0)

// UNIMPLEMENTED: function `is_opted_out` has unannotated parameter(s): store (core/general/optout.py:56:0)

// UNIMPLEMENTED: function `set_optout` has unannotated parameter(s): store (core/general/optout.py:63:0)

// UNIMPLEMENTED: function `set_store_for_tests` has unannotated parameter(s): store (core/general/optout.py:80:0)

fn main() {}
