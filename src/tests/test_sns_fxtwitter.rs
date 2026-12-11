//! Tests for the X (FxTwitter / FxEmbed API) source of SNS notify.

use std::collections::HashMap;

use std::path::PathBuf;

fn __xlate_normpath(__p: &str) -> String {
    if __p.is_empty() {
        return ".".to_string();
    }
    let __absolute = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__x| *__x != "..") {
                    __parts.pop();
                } else if !__absolute {
                    __parts.push("..");
                }
            }
            _ => __parts.push(__part),
        }
    }
    let mut __out = if __absolute {
        format!("/{}", __parts.join("/"))
    } else if __parts.is_empty() {
        ".".to_string()
    } else {
        __parts.join("/")
    };
    if __out.is_empty() {
        __out = "/".to_string();
    }
    __out
}
fn __xlate_abspath(__p: &str) -> String {
    if __p.starts_with('/') {
        return __xlate_normpath(__p);
    }
    let __cwd = std::env::current_dir()
        .map(|__d| __d.to_string_lossy().into_owned())
        .unwrap_or_default();
    __xlate_normpath(&format!("{}/{}", __cwd.trim_end_matches('/'), __p))
}
fn __xlate_expanduser(__p: &str) -> String {
    if __p == "~" || __p.starts_with("~/") {
        if let Ok(__home) = std::env::var("HOME") {
            if !__home.is_empty() {
                return format!("{}{}", __home.trim_end_matches('/'), &__p[1..]);
            }
        }
    }
    __p.to_string()
}
fn __xlate_expandvars(__p: &str) -> String {
    let mut __out = String::new();
    let __bytes: Vec<char> = __p.chars().collect();
    let mut __i = 0usize;
    while __i < __bytes.len() {
        if __bytes[__i] == '$' && __i + 1 < __bytes.len() {
            if __bytes[__i + 1] == '{' {
                if let Some(__end) = __bytes[__i + 2..].iter().position(|__c| *__c == '}') {
                    let __name: String = __bytes[__i + 2..__i + 2 + __end].iter().collect();
                    match std::env::var(&__name) {
                        Ok(__v) => __out.push_str(&__v),
                        Err(_) => {
                            __out.push_str("${");
                            __out.push_str(&__name);
                            __out.push('}');
                        }
                    }
                    __i += 2 + __end + 1;
                    continue;
                }
            } else if __bytes[__i + 1].is_ascii_alphabetic() || __bytes[__i + 1] == '_' {
                let mut __j = __i + 1;
                while __j < __bytes.len()
                    && (__bytes[__j].is_ascii_alphanumeric() || __bytes[__j] == '_')
                {
                    __j += 1;
                }
                let __name: String = __bytes[__i + 1..__j].iter().collect();
                match std::env::var(&__name) {
                    Ok(__v) => __out.push_str(&__v),
                    Err(_) => {
                        __out.push('$');
                        __out.push_str(&__name);
                    }
                }
                __i = __j;
                continue;
            }
        }
        __out.push(__bytes[__i]);
        __i += 1;
    }
    __out
}

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_sns_fxtwitter.py:7:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_sns_fxtwitter.py:13:0)

pub use crate::core::support::sns::_sns_fx_base;
pub use crate::core::support::sns::sns_epoch;
pub use crate::core::support::sns::sns_metrics_text;
pub use crate::core::support::sns::SnsError;
pub use crate::core::support::sns::SnsItem;
pub use crate::core::support::sns::SnsMedia;
// UNIMPLEMENTED: project import `core.support.sns` has unresolved symbol(s): SnsFetcher, SnsNotifyMessage, parse_fx_profile, parse_fx_statuses (tests/test_sns_fxtwitter.py:15:0)

pub const OWNER: &[(&str, &str)] = &[("screen_name", "jack"), ("name", "jack"), ("id", "12")];

pub const OTHER: &[(&str, &str)] = &[
    ("screen_name", "willemaw"),
    ("name", "Willem"),
    ("id", "2045"),
];

// UNIMPLEMENTED: function `_status` has unannotated parameter(s): post_id, author, text, ts, reposted_by, replying_to, quote, created_at, metrics, media (tests/test_sns_fxtwitter.py:32:0)

pub const FX_PHOTO1: &[(&str, &str)] = &[
    ("type", "photo"),
    ("id", "111"),
    ("url", "https://pbs.twimg.com/media/AAA.jpg?name=orig"),
    ("width", 4096),
    ("height", 2732),
    ("altText", "写真1"),
];

pub const FX_PHOTO2: &[(&str, &str)] = &[
    ("type", "photo"),
    ("id", "112"),
    ("url", "https://pbs.twimg.com/media/BBB.jpg?name=orig"),
    ("width", 4096),
    ("height", 2731),
    ("altText", "写真2"),
];

pub const FX_VIDEO: &[(&str, &str)] = &[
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

pub const FX_GIF: &[(&str, &str)] = &[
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

pub const PROFILE_PAYLOAD: &[(&str, i64)] = &[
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

// UNIMPLEMENTED: class ParseFxStatusesTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_fxtwitter.py:141:0)

// UNIMPLEMENTED: class ParseFxMetricsMediaTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_fxtwitter.py:173:0)

// UNIMPLEMENTED: class SnsMetricsTextTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_fxtwitter.py:222:0)

// UNIMPLEMENTED: function `_walk_items` has unannotated parameter(s): view (tests/test_sns_fxtwitter.py:243:0)

// UNIMPLEMENTED: class XNotifyMessageTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_fxtwitter.py:256:0)

// UNIMPLEMENTED: class ParseFxProfileTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_fxtwitter.py:299:0)

// UNIMPLEMENTED: class _FakeResp: field `status` has no usable type annotation (from the __init__ parameter) (tests/test_sns_fxtwitter.py:317:0)

// UNIMPLEMENTED: class _FakeSession: field `routes` has no usable type annotation (from the __init__ parameter) (tests/test_sns_fxtwitter.py:332:0)

// UNIMPLEMENTED: class FxFetcherTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_sns_fxtwitter.py:346:0)

// UNIMPLEMENTED: class FxBaseTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_fxtwitter.py:385:0)

pub fn main() {
    let mut ROOT = std::path::Path::new(
        &std::path::Path::new(&__xlate_abspath(&std::path::PathBuf::from(file!())))
            .parent()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    )
    .parent()
    .map(|__s| __s.to_string_lossy().into_owned())
    .unwrap_or_default();
    if !Vec::<String>::new().contains(&ROOT) {
        {
            let _ = 0;
            let _ = ROOT;
        };
    }
    let mut MEDIA_PAYLOAD = serde_json::json!({ "code": 200, "results": vec![_status(3001, OWNER, "with photos", 1794030109, (), (), (), "Sat Nov 07 08:41:49 +0000 2026", HashMap::from([("views".to_string(), 131668), ("likes".to_string(), 333), ("reposts".to_string(), 32)]), HashMap::from([("all".to_string(), vec![FX_PHOTO1, FX_PHOTO2]), ("photos".to_string(), vec![FX_PHOTO1, FX_PHOTO2])])), _status(3002, OWNER, "with video", 1794030109, (), (), (), "Sat Nov 07 08:41:49 +0000 2026", HashMap::from([("views".to_string(), 5), ("likes".to_string(), 0), ("reposts".to_string(), 0)]), HashMap::from([("all".to_string(), vec![FX_VIDEO]), ("videos".to_string(), vec![FX_VIDEO])])), _status(3003, OWNER, "with gif", 1794030109, (), (), (), "Sat Nov 07 08:41:49 +0000 2026", HashMap::from([("views".to_string(), 0), ("likes".to_string(), 0), ("reposts".to_string(), 0)]), HashMap::from([("all".to_string(), vec![FX_GIF])])), _status(3004, OWNER, "quoting", 1794030109, (), (), serde_json::json!({ "id": "999", "text": "quoted", "media": HashMap::from([("all".to_string(), vec![FX_PHOTO1])]) }), "Sat Nov 07 08:41:49 +0000 2026", HashMap::from([("views".to_string(), 42), ("likes".to_string(), 1), ("reposts".to_string(), 0)]), ()), _status(3005, OWNER, "plain", 1794030109, (), (), (), "Sat Nov 07 08:41:49 +0000 2026", (), serde_json::json!({  })), _status(3006, OWNER, "weird", 1794030109, (), (), (), "Sat Nov 07 08:41:49 +0000 2026", serde_json::json!({ "views": "123", "likes": true, "reposts": -5 }), HashMap::from([("all".to_string(), vec![HashMap::from([("type".to_string(), "photo"), ("url".to_string(), "not-a-url")]), HashMap::from([("type".to_string(), "poll"), ("url".to_string(), "https://example.com/x")]), "junk".to_string()])]))] });
    let mut STATUSES_PAYLOAD = serde_json::json!({ "code": 200, "results": vec![_status(1001, OWNER, "first post", 1794030109, (), (), (), "Sat Nov 07 08:41:49 +0000 2026", (), ()), _status(1002, OTHER, "hello", 1794030109, OWNER, (), (), "Sat Nov 07 08:41:49 +0000 2026", (), ()), _status(1001, OWNER, "hello", 1794030109, OWNER, (), (), "Sat Nov 07 08:41:49 +0000 2026", (), ()), _status(1003, OWNER, "hello", 1794030109, (), HashMap::from([("screen_name".to_string(), "willemaw"), ("status".to_string(), "1000")]), (), "Sat Nov 07 08:41:49 +0000 2026", (), ()), _status(1004, OWNER, "hello", 1794030109, (), HashMap::from([("screen_name".to_string(), "jack"), ("status".to_string(), "1001")]), (), "Sat Nov 07 08:41:49 +0000 2026", (), ()), _status(1005, OWNER, "hello", 1794030109, (), (), HashMap::from([("id".to_string(), "999"), ("text".to_string(), "quoted")]), "Sat Nov 07 08:41:49 +0000 2026", (), ()), _status(1006, OWNER, "hello", (), (), (), (), "Sat Nov 07 08:41:49 +0000 2026", (), ())], "cursor": HashMap::from([("top".to_string(), "t"), ("bottom".to_string(), "b")]) });
    unittest.main();
}
