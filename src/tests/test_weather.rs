//! 天気（core/general/weather）のテスト。
//!
//! 予報のパースは気象庁の実レスポンスを保存したフィクスチャで検証し、
//! 実APIには依存しない。取得は差し替え可能な fetcher 経由。

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:7:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:10:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:11:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:12:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:14:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:16:0)

// UNIMPLEMENTED: import core.general.weather (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:18:0)

// UNIMPLEMENTED: import core.general.weather.store (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:19:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:20:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:21:0)

fn load_fixture(code: String) -> Value {
    serde_json::from_str::<serde_json::Value>(
        &FIXTURES / format!("weather_forecast_{}.json", code).read_text(),
    )
    .unwrap()
}

// UNIMPLEMENTED: function use_temp_settings: parameter `test` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:33:0)

// UNIMPLEMENTED: class AreasTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:42:0)

// UNIMPLEMENTED: class ParseTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:67:0)

// UNIMPLEMENTED: class RenderTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:166:0)

// UNIMPLEMENTED: class UserStoreTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:186:0)

// UNIMPLEMENTED: class SettingsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:198:0)

// UNIMPLEMENTED: class CogFetchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_weather.py:232:0)

fn main() {
    let mut FIXTURES = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
        .join("fixtures");
    let mut JST = timezone(timedelta());
    let mut FETCHED = datetime(2026, 11, 10, 12, 5);
    unittest::main();
}
