//! Tests for YouTube live notifications in SNS notify (feature gap #3).

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_sns_live.py:6:0)

pub use crate::core::support::sns::parse_youtube_feed;
pub use crate::core::support::sns::SnsItem;
// UNIMPLEMENTED: project import `core.support.sns` has unresolved symbol(s): SnsNotifyMessage, get_sns_settings, sns_youtube_kind_allowed (tests/test_sns_live.py:12:0)

pub const FEED_TEMPLATE: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\" xmlns:yt=\"http://www.youtube.com/xml/schemas/2015\" xmlns:media=\"http://search.yahoo.com/mrss/\">\n  <title>テストチャンネル</title>\n  <author><name>テストチャンネル</name></author>\n  {entries}\n</feed>\n";

pub const UPLOAD_ENTRY: &str = "\n  <entry>\n    <yt:videoId>upload12345</yt:videoId>\n    <title>通常の動画</title>\n    <link rel=\"alternate\" href=\"https://www.youtube.com/watch?v=upload12345\"/>\n    <published>2026-11-05T10:00:00+00:00</published>\n    <media:group>\n      <media:thumbnail url=\"https://i.ytimg.com/vi/upload12345/hqdefault.jpg\" width=\"480\" height=\"360\"/>\n      <media:community>\n        <media:starRating count=\"10\" average=\"5.00\" min=\"1\" max=\"5\"/>\n        <media:statistics views=\"100\"/>\n      </media:community>\n    </media:group>\n  </entry>\n";

pub const LIVE_ENTRY: &str = "\n  <entry>\n    <yt:videoId>live1234567</yt:videoId>\n    <title>ライブ配信タイトル</title>\n    <link rel=\"alternate\" href=\"https://www.youtube.com/watch?v=live1234567\"/>\n    <published>2026-11-05T11:00:00+00:00</published>\n    <media:group>\n      <media:thumbnail url=\"https://i.ytimg.com/vi/live1234567/hqdefault_live.jpg\" width=\"480\" height=\"360\"/>\n      <media:community>\n        <media:statistics views=\"3\"/>\n      </media:community>\n    </media:group>\n  </entry>\n";

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_sns_live.py:60:0)

// UNIMPLEMENTED: class ParseYoutubeLiveTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_live.py:64:0)

// UNIMPLEMENTED: class KindFilterTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_live.py:80:0)

// UNIMPLEMENTED: class FakeStore: field `raw` has no usable type annotation (from the __init__ parameter) (tests/test_sns_live.py:97:0)

// UNIMPLEMENTED: class SettingsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_live.py:105:0)

// UNIMPLEMENTED: class LiveMessageTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_live.py:120:0)

pub fn main() {
    let mut ROOT = std::path::Path::new(
        &std::path::Path::new(&os.path.abspath(std::path::PathBuf::from(file!())))
            .parent()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    )
    .parent()
    .map(|__s| __s.to_string_lossy().into_owned())
    .unwrap_or_default();
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest.main();
}
