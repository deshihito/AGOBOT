//! ランキング等でのユーザー名解決（メンションを使わない通常表記用）。
//!
//! ランキングはグローバル（全サーバー横断）集計のため、載るユーザーの多くは
//! 実行したサーバーのメンバーではない。Discord ではサーバーにいないユーザーの
//! メンション（<@id>）が「不明のユーザー」と表示されてしまうので、ランキング類の
//! 氏名はメンションではなく通常のユーザー名テキストで出す（2026-11-06 の方針）。
//!
//! 解決順: 保存名 → モジュール内キャッシュ（TTL 1時間）→ bot.get_user（キャッシュ）
//! → bot.fetch_user（ギルド所属を問わないので unknown にならない）。
//! fetch は表示件数分（最大25件）に絞り、結果はキャッシュして API 連打を防ぐ。
//! 全て失敗した場合のフォールバックは ``ユーザー(…{ID下4桁})`` で全箇所統一する。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/user_names.py:14:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/general/user_names.py:16:0)

fn __data__CACHE() -> &'static HashMap<i64, (String, f64)> {
    static DATA: std::sync::OnceLock<HashMap<i64, (String, f64)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

const _CACHE_TTL: f64 = 3600.0;

const _MAX_FETCH: i64 = 25;

const _CACHE_SWEEP_SIZE: i64 = 8192;

// UNIMPLEMENTED: function fallback_name: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/user_names.py:27:0)

fn _cache_get(user_id: i64) -> Option<String> {
    let mut entry = __data__CACHE().get(&user_id).cloned();
    if entry == () {
        return None;
    }
    (name, saved_at) = entry;
    if time::monotonic() - saved_at > _CACHE_TTL {
        __data__CACHE().pop(user_id, ());
        return None;
    }
    Some(name)
}

fn _cache_put(user_id: i64, name: String) {
    if name {
        if (__data__CACHE().len() as i64) >= _CACHE_SWEEP_SIZE {
            let mut now = time::monotonic();
            for key in __data__CACHE()
                .iter()
                .iter()
                .filter(|(k, (_, saved_at))| now - saved_at > _CACHE_TTL)
                .map(|(k, (_, saved_at))| k)
                .collect()
            {
                __data__CACHE().pop(key, ());
            }
        }
        __data__CACHE().insert(user_id, (name, time::monotonic()));
    }
}

// UNIMPLEMENTED: function cached_display_name: parameter `bot` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/user_names.py:53:0)

fn main() {
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/user_names.py:77:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/user_names.py:123:0)
}
