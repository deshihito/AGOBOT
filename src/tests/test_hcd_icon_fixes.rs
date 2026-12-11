//! HCD監査 quick fix #9（失敗アイコンの一次統一）の回帰テスト。
//!
//! ユーザ向け失敗文の接頭辞 ⚠️ を core/emojis の FAILED に寄せた。
//! 警告そのものに意味がある箇所（UNO のドロー警告、ハニーポットの警告文、
//! 市場の取引停止の見出し、統計行、設定プレビューの注意書き等）は対象外として残す。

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

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_hcd_icon_fixes.py:12:0)

// project import `core.support` resolved via crate::

pub use crate::core::support::emojis::FAILED;

pub const CONVERTED_FILES: &[&str] = &[
    "core/support/globalchat/cog.py",
    "core/support/server_setup/cog.py",
    "core/game/shiritori/cog.py",
    "core/vc/karaoke/entry.py",
    "core/vc/rec/entry.py",
    "core/vc/saito.py",
    "core/vc/transcription/entry.py",
    "core/vc/voicechanger/entry.py",
    "core/support/messages.py",
    "core/vc/music/connection.py",
    "core/vc/globalvc/chat.py",
    "core/vc/globalvc/manage.py",
    "core/support/quest.py",
    "core/support/sns.py",
    "core/support/voice_trigger.py",
    "core/vc/hub.py",
    "core/vc/trigger.py",
    "core/vc/tts.py",
    "core/vc/voice_session.py",
];

pub const ALLOWED_MARKERS: (&str,) = ("アンダーラン",);

// UNIMPLEMENTED: class IconUnificationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hcd_icon_fixes.py:48:0)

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
