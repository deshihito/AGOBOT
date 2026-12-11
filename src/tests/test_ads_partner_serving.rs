//! 連携広告枠のパートナー広告配信（core/ads.py フェーズ2）のテスト。
//!
//! - 配信対象の選別（承認済み・guild_registry に現存するものだけ。
//!   掲載期限は無いので expires_at は無視する）
//! - 配分（承認広告がある間はハウス25%＋承認広告均等、0件なら従来どおり）
//! - キャッシュ（60秒TTL、読み込み失敗時は手元のキャッシュで継続）
//! - 裏読み込みの予約（pick_creative からのスケジュール）
//! Discord / DB には接続しない（KV はフェイクに差し替える）。

use std::collections::HashMap;

// import asyncio (mapped)

// UNIMPLEMENTED: import `itertools` has no Rust mapping (tests/test_ads_partner_serving.py:13:0)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_ads_partner_serving.py:16:0)

// import datetime (mapped)

// import pathlib (mapped)

// project import `core` resolved via crate::

pub const REGISTRY: &[(&str, &[(&str, &str)])] =
    &[("111", &[("name", "対象鯖")]), ("222", &[("name", "別鯖")])];

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_ads_partner_serving.py:35:0)

// UNIMPLEMENTED: class FakeKv: field `data` has no usable type annotation (from the __init__ parameter) (tests/test_ads_partner_serving.py:48:0)

pub struct AdsStateMixin {}
impl AdsStateMixin {
    pub fn setUp(&self) {
        self._old = (
            ads._slot_counter,
            ads._house_counter,
            ads._partner_counter,
            ads._partner_creatives,
            ads._partner_loaded_at,
            ads._kv_factory,
        );
        ads._slot_counter = itertools.count();
        ads._house_counter = itertools.count();
        ads._partner_counter = itertools.count();
        ads._partner_creatives = vec![];
        ads._partner_loaded_at = ads.time.monotonic();
        self.addCleanup(self._restore);
    }
    pub fn _restore(&self) {
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_ads_partner_serving.py:77:8)
    }
}

// UNIMPLEMENTED: class RecordFilterTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_ads_partner_serving.py:81:0)

// UNIMPLEMENTED: class DistributionTest: inheritance from AdsStateMixin, unittest.TestCase is not supported in v1 (tests/test_ads_partner_serving.py:132:0)

// UNIMPLEMENTED: class RefreshTest: inheritance from AdsStateMixin, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_ads_partner_serving.py:160:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL".to_string(), "http://127.0.0.1:8787"),
        ("BOT_API_KEY".to_string(), "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        {
            let __k = _name.to_string();
            let __d = _value.to_string();
            match std::env::var(&__k) {
                Ok(__v) => __v,
                Err(_) => {
                    std::env::set_var(&__k, &__d);
                    __d
                }
            }
        };
    }
    let mut NOW = datetime(2026, 11, 10, 0, 0, 0);
    let mut FUTURE = todo!("UNIMPLEMENTED: binary operator `+` on datetime types (None, Some("__XlateTimedelta")) is unsupported").isoformat();
    let mut PAST = todo!("UNIMPLEMENTED: binary operator `-` on datetime types (None, Some("__XlateTimedelta")) is unsupported").isoformat();
    unittest.main();
}
