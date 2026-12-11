//! Tests for generic RSS subscriptions in SNS notify (feature gap #4).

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

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_sns_rss.py:6:0)

pub use crate::core::support::sns::normalize_rss_url;
pub use crate::core::support::sns::parse_generic_feed;
pub use crate::core::support::sns::SnsError;
pub use crate::core::support::sns::SNS_PLATFORMS;
// UNIMPLEMENTED: project import `core.support.sns` has unresolved symbol(s): get_sns_settings (tests/test_sns_rss.py:12:0)

pub const RSS20: &[u8] = vec![
    60u8, 63u8, 120u8, 109u8, 108u8, 32u8, 118u8, 101u8, 114u8, 115u8, 105u8, 111u8, 110u8, 61u8,
    34u8, 49u8, 46u8, 48u8, 34u8, 32u8, 101u8, 110u8, 99u8, 111u8, 100u8, 105u8, 110u8, 103u8,
    61u8, 34u8, 85u8, 84u8, 70u8, 45u8, 56u8, 34u8, 63u8, 62u8, 10u8, 60u8, 114u8, 115u8, 115u8,
    32u8, 118u8, 101u8, 114u8, 115u8, 105u8, 111u8, 110u8, 61u8, 34u8, 50u8, 46u8, 48u8, 34u8,
    62u8, 10u8, 32u8, 32u8, 60u8, 99u8, 104u8, 97u8, 110u8, 110u8, 101u8, 108u8, 62u8, 10u8, 32u8,
    32u8, 32u8, 32u8, 60u8, 116u8, 105u8, 116u8, 108u8, 101u8, 62u8, 227u8, 131u8, 134u8, 227u8,
    130u8, 185u8, 227u8, 131u8, 136u8, 227u8, 131u8, 150u8, 227u8, 131u8, 173u8, 227u8, 130u8,
    176u8, 60u8, 47u8, 116u8, 105u8, 116u8, 108u8, 101u8, 62u8, 10u8, 32u8, 32u8, 32u8, 32u8, 60u8,
    105u8, 116u8, 101u8, 109u8, 62u8, 10u8, 32u8, 32u8, 32u8, 32u8, 32u8, 32u8, 60u8, 116u8, 105u8,
    116u8, 108u8, 101u8, 62u8, 232u8, 168u8, 152u8, 228u8, 186u8, 139u8, 49u8, 60u8, 47u8, 116u8,
    105u8, 116u8, 108u8, 101u8, 62u8, 10u8, 32u8, 32u8, 32u8, 32u8, 32u8, 32u8, 60u8, 108u8, 105u8,
    110u8, 107u8, 62u8, 104u8, 116u8, 116u8, 112u8, 115u8, 58u8, 47u8, 47u8, 101u8, 120u8, 97u8,
    109u8, 112u8, 108u8, 101u8, 46u8, 99u8, 111u8, 109u8, 47u8, 101u8, 110u8, 116u8, 114u8, 121u8,
    47u8, 49u8, 60u8, 47u8, 108u8, 105u8, 110u8, 107u8, 62u8, 10u8, 32u8, 32u8, 32u8, 32u8, 32u8,
    32u8, 60u8, 103u8, 117u8, 105u8, 100u8, 62u8, 104u8, 116u8, 116u8, 112u8, 115u8, 58u8, 47u8,
    47u8, 101u8, 120u8, 97u8, 109u8, 112u8, 108u8, 101u8, 46u8, 99u8, 111u8, 109u8, 47u8, 101u8,
    110u8, 116u8, 114u8, 121u8, 47u8, 49u8, 60u8, 47u8, 103u8, 117u8, 105u8, 100u8, 62u8, 10u8,
    32u8, 32u8, 32u8, 32u8, 32u8, 32u8, 60u8, 112u8, 117u8, 98u8, 68u8, 97u8, 116u8, 101u8, 62u8,
    84u8, 104u8, 117u8, 44u8, 32u8, 48u8, 53u8, 32u8, 78u8, 111u8, 118u8, 32u8, 50u8, 48u8, 50u8,
    54u8, 32u8, 49u8, 48u8, 58u8, 48u8, 48u8, 58u8, 48u8, 48u8, 32u8, 71u8, 77u8, 84u8, 60u8, 47u8,
    112u8, 117u8, 98u8, 68u8, 97u8, 116u8, 101u8, 62u8, 10u8, 32u8, 32u8, 32u8, 32u8, 32u8, 32u8,
    60u8, 100u8, 101u8, 115u8, 99u8, 114u8, 105u8, 112u8, 116u8, 105u8, 111u8, 110u8, 62u8, 98u8,
    111u8, 100u8, 121u8, 60u8, 47u8, 100u8, 101u8, 115u8, 99u8, 114u8, 105u8, 112u8, 116u8, 105u8,
    111u8, 110u8, 62u8, 10u8, 32u8, 32u8, 32u8, 32u8, 60u8, 47u8, 105u8, 116u8, 101u8, 109u8, 62u8,
    10u8, 32u8, 32u8, 32u8, 32u8, 60u8, 105u8, 116u8, 101u8, 109u8, 62u8, 10u8, 32u8, 32u8, 32u8,
    32u8, 32u8, 32u8, 60u8, 116u8, 105u8, 116u8, 108u8, 101u8, 62u8, 232u8, 168u8, 152u8, 228u8,
    186u8, 139u8, 50u8, 60u8, 47u8, 116u8, 105u8, 116u8, 108u8, 101u8, 62u8, 10u8, 32u8, 32u8,
    32u8, 32u8, 32u8, 32u8, 60u8, 108u8, 105u8, 110u8, 107u8, 62u8, 104u8, 116u8, 116u8, 112u8,
    115u8, 58u8, 47u8, 47u8, 101u8, 120u8, 97u8, 109u8, 112u8, 108u8, 101u8, 46u8, 99u8, 111u8,
    109u8, 47u8, 101u8, 110u8, 116u8, 114u8, 121u8, 47u8, 50u8, 60u8, 47u8, 108u8, 105u8, 110u8,
    107u8, 62u8, 10u8, 32u8, 32u8, 32u8, 32u8, 32u8, 32u8, 60u8, 103u8, 117u8, 105u8, 100u8, 32u8,
    105u8, 115u8, 80u8, 101u8, 114u8, 109u8, 97u8, 76u8, 105u8, 110u8, 107u8, 61u8, 34u8, 102u8,
    97u8, 108u8, 115u8, 101u8, 34u8, 62u8, 105u8, 100u8, 45u8, 50u8, 60u8, 47u8, 103u8, 117u8,
    105u8, 100u8, 62u8, 10u8, 32u8, 32u8, 32u8, 32u8, 32u8, 32u8, 60u8, 112u8, 117u8, 98u8, 68u8,
    97u8, 116u8, 101u8, 62u8, 84u8, 104u8, 117u8, 44u8, 32u8, 48u8, 53u8, 32u8, 78u8, 111u8, 118u8,
    32u8, 50u8, 48u8, 50u8, 54u8, 32u8, 49u8, 49u8, 58u8, 48u8, 48u8, 58u8, 48u8, 48u8, 32u8, 71u8,
    77u8, 84u8, 60u8, 47u8, 112u8, 117u8, 98u8, 68u8, 97u8, 116u8, 101u8, 62u8, 10u8, 32u8, 32u8,
    32u8, 32u8, 60u8, 47u8, 105u8, 116u8, 101u8, 109u8, 62u8, 10u8, 32u8, 32u8, 60u8, 47u8, 99u8,
    104u8, 97u8, 110u8, 110u8, 101u8, 108u8, 62u8, 10u8, 60u8, 47u8, 114u8, 115u8, 115u8, 62u8,
    10u8,
];

pub const ATOM: &[u8] = vec![
    60u8, 63u8, 120u8, 109u8, 108u8, 32u8, 118u8, 101u8, 114u8, 115u8, 105u8, 111u8, 110u8, 61u8,
    34u8, 49u8, 46u8, 48u8, 34u8, 32u8, 101u8, 110u8, 99u8, 111u8, 100u8, 105u8, 110u8, 103u8,
    61u8, 34u8, 85u8, 84u8, 70u8, 45u8, 56u8, 34u8, 63u8, 62u8, 10u8, 60u8, 102u8, 101u8, 101u8,
    100u8, 32u8, 120u8, 109u8, 108u8, 110u8, 115u8, 61u8, 34u8, 104u8, 116u8, 116u8, 112u8, 58u8,
    47u8, 47u8, 119u8, 119u8, 119u8, 46u8, 119u8, 51u8, 46u8, 111u8, 114u8, 103u8, 47u8, 50u8,
    48u8, 48u8, 53u8, 47u8, 65u8, 116u8, 111u8, 109u8, 34u8, 62u8, 10u8, 32u8, 32u8, 60u8, 116u8,
    105u8, 116u8, 108u8, 101u8, 62u8, 65u8, 116u8, 111u8, 109u8, 32u8, 66u8, 108u8, 111u8, 103u8,
    60u8, 47u8, 116u8, 105u8, 116u8, 108u8, 101u8, 62u8, 10u8, 32u8, 32u8, 60u8, 101u8, 110u8,
    116u8, 114u8, 121u8, 62u8, 10u8, 32u8, 32u8, 32u8, 32u8, 60u8, 105u8, 100u8, 62u8, 116u8, 97u8,
    103u8, 58u8, 101u8, 120u8, 97u8, 109u8, 112u8, 108u8, 101u8, 46u8, 99u8, 111u8, 109u8, 44u8,
    50u8, 48u8, 50u8, 54u8, 58u8, 49u8, 60u8, 47u8, 105u8, 100u8, 62u8, 10u8, 32u8, 32u8, 32u8,
    32u8, 60u8, 116u8, 105u8, 116u8, 108u8, 101u8, 62u8, 65u8, 116u8, 111u8, 109u8, 32u8, 69u8,
    110u8, 116u8, 114u8, 121u8, 60u8, 47u8, 116u8, 105u8, 116u8, 108u8, 101u8, 62u8, 10u8, 32u8,
    32u8, 32u8, 32u8, 60u8, 108u8, 105u8, 110u8, 107u8, 32u8, 114u8, 101u8, 108u8, 61u8, 34u8,
    97u8, 108u8, 116u8, 101u8, 114u8, 110u8, 97u8, 116u8, 101u8, 34u8, 32u8, 104u8, 114u8, 101u8,
    102u8, 61u8, 34u8, 104u8, 116u8, 116u8, 112u8, 115u8, 58u8, 47u8, 47u8, 101u8, 120u8, 97u8,
    109u8, 112u8, 108u8, 101u8, 46u8, 99u8, 111u8, 109u8, 47u8, 97u8, 47u8, 49u8, 34u8, 47u8, 62u8,
    10u8, 32u8, 32u8, 32u8, 32u8, 60u8, 112u8, 117u8, 98u8, 108u8, 105u8, 115u8, 104u8, 101u8,
    100u8, 62u8, 50u8, 48u8, 50u8, 54u8, 45u8, 49u8, 49u8, 45u8, 48u8, 53u8, 84u8, 49u8, 48u8,
    58u8, 48u8, 48u8, 58u8, 48u8, 48u8, 90u8, 60u8, 47u8, 112u8, 117u8, 98u8, 108u8, 105u8, 115u8,
    104u8, 101u8, 100u8, 62u8, 10u8, 32u8, 32u8, 60u8, 47u8, 101u8, 110u8, 116u8, 114u8, 121u8,
    62u8, 10u8, 60u8, 47u8, 102u8, 101u8, 101u8, 100u8, 62u8, 10u8,
];

// UNIMPLEMENTED: class NormalizeRssUrlTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_rss.py:54:0)

// UNIMPLEMENTED: class ParseGenericFeedTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_rss.py:65:0)

// UNIMPLEMENTED: class FakeStore: field `raw` has no usable type annotation (from the __init__ parameter) (tests/test_sns_rss.py:86:0)

// UNIMPLEMENTED: class RssSettingsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_sns_rss.py:94:0)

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
    unittest.main();
}
