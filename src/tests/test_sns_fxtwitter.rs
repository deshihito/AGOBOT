//! Tests for the X (FxTwitter / FxEmbed API) source of SNS notify.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:2:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:7:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:13:0)

// UNIMPLEMENTED: import core.support.sns (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:15:0)

const OWNER: &[(&str, &str)] = &[("screen_name", "jack"), ("name", "jack"), ("id", "12")];

const OTHER: &[(&str, &str)] = &[
    ("screen_name", "willemaw"),
    ("name", "Willem"),
    ("id", "2045"),
];

// UNIMPLEMENTED: function _status: parameter `post_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:32:0)

const FX_PHOTO1: &[(&str, &str)] = &[
    ("type", "photo"),
    ("id", "111"),
    ("url", "https://pbs.twimg.com/media/AAA.jpg?name=orig"),
    ("width", 4096),
    ("height", 2732),
    ("altText", "写真1"),
];

const FX_PHOTO2: &[(&str, &str)] = &[
    ("type", "photo"),
    ("id", "112"),
    ("url", "https://pbs.twimg.com/media/BBB.jpg?name=orig"),
    ("width", 4096),
    ("height", 2731),
    ("altText", "写真2"),
];

const FX_VIDEO: &[(&str, &str)] = &[
    ("type", "video"),
    ("id", "222"),
    (
        "url",
        "https://video.twimg.com/amplify_video/222/vid/avc1/1080x1920/xxx.mp4?tag=16",
    ),
    ("thumbnail_url", "https://pbs.twimg.com/media/CCC.jpg"),
    ("duration", 63.463),
    ("width", 1080),
    ("height", 1920),
    ("format", "video/mp4"),
    (
        "formats",
        &[&[
            (
                "url",
                "https://video.twimg.com/amplify_video/222/pl/abc.m3u8?tag=16",
            ),
            ("container", "m3u8"),
        ]],
    ),
];

const FX_GIF: &[(&str, &str)] = &[
    ("type", "gif"),
    ("id", "333"),
    ("url", "https://video.twimg.com/tweet_video/DDD.mp4"),
    (
        "thumbnail_url",
        "https://pbs.twimg.com/tweet_video_thumb/DDD.jpg",
    ),
    ("duration", 0),
    ("width", 500),
    ("height", 500),
    ("format", "video/mp4"),
    (
        "formats",
        &[&[
            ("url", "https://video.twimg.com/tweet_video/DDD.mp4"),
            ("bitrate", 0),
            ("container", "mp4"),
        ]],
    ),
];

const PROFILE_PAYLOAD: &[(&str, i64)] = &[
    ("code", 200),
    ("message", "OK"),
    (
        "user",
        &[
            ("id", "12"),
            ("screen_name", "jack"),
            ("name", "jack dorsey"),
            ("protected", false),
        ],
    ),
];

// UNIMPLEMENTED: class ParseFxStatusesTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:141:0)

// UNIMPLEMENTED: class ParseFxMetricsMediaTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:173:0)

// UNIMPLEMENTED: class SnsMetricsTextTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:222:0)

// UNIMPLEMENTED: function _walk_items: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:243:0)

// UNIMPLEMENTED: class XNotifyMessageTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:256:0)

// UNIMPLEMENTED: class ParseFxProfileTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:299:0)

// UNIMPLEMENTED: class _FakeResp: field `status` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:317:0)

// UNIMPLEMENTED: class _FakeSession: field `routes` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:332:0)

// UNIMPLEMENTED: class FxFetcherTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:346:0)

// UNIMPLEMENTED: class FxBaseTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_sns_fxtwitter.py:385:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    let mut MEDIA_PAYLOAD = HashMap::from([
        ("code", 200),
        (
            "results",
            vec![
                _status(3001, OWNER),
                _status(3002, OWNER),
                _status(3003, OWNER),
                _status(3004, OWNER),
                _status(3005, OWNER),
                _status(3006, OWNER),
            ],
        ),
    ]);
    let mut STATUSES_PAYLOAD = HashMap::from([
        ("code", 200),
        (
            "results",
            vec![
                _status(1001, OWNER),
                _status(1002, OTHER),
                _status(1001, OWNER),
                _status(1003, OWNER),
                _status(1004, OWNER),
                _status(1005, OWNER),
                _status(1006, OWNER),
            ],
        ),
        ("cursor", HashMap::from([("top", "t"), ("bottom", "b")])),
    ]);
    unittest::main();
}
