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

fn __xlate_monotonic() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}
fn __xlate_time_sleep(secs: f64) {
    if secs < 0.0 {
        __xlate_raise(
            "ValueError",
            "sleep length must be non-negative".to_string(),
        );
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
}

// from __future__ import annotations (compile-time only)

// import time (mapped)

pub fn __global__CACHE() -> &'static std::sync::Mutex<HashMap<i64, (String, f64)>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<i64, (String, f64)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub const _CACHE_TTL: f64 = 3600.0;

pub const _MAX_FETCH: i64 = 25;

pub const _CACHE_SWEEP_SIZE: i64 = 8192;

// UNIMPLEMENTED: function `fallback_name` has unannotated parameter(s): user_id (core/general/user_names.py:27:0)

pub fn _cache_get(user_id: i64) -> Option<String> {
    let mut entry = __global__CACHE()
        .lock()
        .unwrap()
        .clone()
        .get(&user_id)
        .cloned();
    if entry.is_none() {
        return { None };
    }
    let (mut name, mut saved_at) = entry;
    if __xlate_monotonic() - saved_at > _CACHE_TTL {
        {
            let __ga0 = user_id;
            let __ga1 = ();
            let mut __g = __global__CACHE().lock().unwrap();
            __g.remove(&__ga0).unwrap_or(__ga1)
        };
        return { None };
    }
    name
}

pub fn _cache_put(user_id: i64, name: String) {
    if !(name).is_empty() {
        if ((__global__CACHE().lock().unwrap().clone()).len() as i64) >= _CACHE_SWEEP_SIZE {
            let mut now = __xlate_monotonic();
            for key in __global__CACHE()
                .lock()
                .unwrap()
                .clone()
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<_>>()
                .iter()
                .filter_map(|__comp_item| {
                    let (k, (_, saved_at)) = __comp_item.clone();
                    if now - saved_at > _CACHE_TTL {
                        Some(k)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
            {
                {
                    let __ga0 = key;
                    let __ga1 = ();
                    let mut __g = __global__CACHE().lock().unwrap();
                    __g.remove(&__ga0).unwrap_or(__ga1)
                };
            }
        }
        {
            let __k = user_id;
            let __v = (name, __xlate_monotonic());
            __global__CACHE().lock().unwrap().insert(__k, __v);
        }
    }
}

// UNIMPLEMENTED: function `cached_display_name` has unannotated parameter(s): bot, user_id (core/general/user_names.py:53:0)

// UNIMPLEMENTED: function `resolve_display_names` has unannotated parameter(s): bot, user_ids (core/general/user_names.py:77:0)

// UNIMPLEMENTED: function `display_name` has unannotated parameter(s): bot, user_id (core/general/user_names.py:123:0)

fn main() {}
