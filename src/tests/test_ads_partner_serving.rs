//! 連携広告枠のパートナー広告配信（core/ads.py フェーズ2）のテスト。
//!
//! - 配信対象の選別（承認済み・guild_registry に現存するものだけ。
//!   掲載期限は無いので expires_at は無視する）
//! - 配分（承認広告がある間はハウス25%＋承認広告均等、0件なら従来どおり）
//! - キャッシュ（60秒TTL、読み込み失敗時は手元のキャッシュで継続）
//! - 裏読み込みの予約（pick_creative からのスケジュール）
//! Discord / DB には接続しない（KV はフェイクに差し替える）。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_ads_partner_serving.py:12:0)

// UNIMPLEMENTED: import itertools (/home/hatch/workspace/BOT-xlate-src/tests/test_ads_partner_serving.py:13:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_ads_partner_serving.py:16:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_ads_partner_serving.py:17:0)

// UNIMPLEMENTED: import core (/home/hatch/workspace/BOT-xlate-src/tests/test_ads_partner_serving.py:27:0)

const REGISTRY: &[(&str, &[(&str, &str)])] =
    &[("111", &[("name", "対象鯖")]), ("222", &[("name", "別鯖")])];

// UNIMPLEMENTED: function record: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_ads_partner_serving.py:35:0)

// UNIMPLEMENTED: class FakeKv: field `data` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_ads_partner_serving.py:48:0)

struct AdsStateMixin {}

impl AdsStateMixin {
    fn setUp(&mut self) {
        self._old = (
            ads._slot_counter,
            ads._house_counter,
            ads._partner_counter,
            ads._partner_creatives,
            ads._partner_loaded_at,
            ads._kv_factory,
        );
        ads._slot_counter = itertools::count();
        ads._house_counter = itertools::count();
        ads._partner_counter = itertools::count();
        ads._partner_creatives = vec![];
        ads._partner_loaded_at = ads.time.monotonic();
        self.addCleanup(self._restore);
    }

    fn _restore(&self) {
        (
            ads._slot_counter,
            ads._house_counter,
            ads._partner_counter,
            ads._partner_creatives,
            ads._partner_loaded_at,
            ads._kv_factory,
        ) = self._old;
    }
}

// UNIMPLEMENTED: class RecordFilterTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_ads_partner_serving.py:81:0)

// UNIMPLEMENTED: class DistributionTest: inheritance from AdsStateMixin, unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_ads_partner_serving.py:132:0)

// UNIMPLEMENTED: class RefreshTest: inheritance from AdsStateMixin, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_ads_partner_serving.py:160:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
        ("BOT_API_KEY", "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(_name, _value);
    }
    let mut NOW = datetime(2026, 11, 10, 0, 0, 0);
    let mut FUTURE = NOW + timedelta().isoformat();
    let mut PAST = NOW - timedelta().isoformat();
    unittest::main();
}
