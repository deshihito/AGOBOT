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

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/optout.py:17:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/general/optout.py:19:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/core/general/optout.py:21:0)

const OPTOUT_NAMESPACE: &str = "optout_preferences";

const FEATURE_COMMENTGACHA: &str = "commentgacha";

const FEATURE_IMAKITA: &str = "imakita";

// UNIMPLEMENTED: function _raw: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/optout.py:41:0)

// UNIMPLEMENTED: function get_optouts: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/optout.py:50:0)

// UNIMPLEMENTED: function is_opted_out: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/optout.py:56:0)

// UNIMPLEMENTED: function set_store_for_tests: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/optout.py:80:0)

fn main() {
    let mut FEATURES = (FEATURE_COMMENTGACHA, FEATURE_IMAKITA);
    let mut FEATURE_LABELS = HashMap::from([
        (FEATURE_COMMENTGACHA, "コメントガチャで掘り返さない"),
        (FEATURE_IMAKITA, "今北産業の要約に使わない"),
    ]);
    let mut _store = KVStore(OPTOUT_NAMESPACE);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/optout.py:36:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/optout.py:63:0)
}
