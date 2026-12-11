//! MIQ の新フォーマット (漫画風/音楽再生風/LINE風/ニュース速報風/X投稿風/RPG風/
//! 設計図風/レトロゲーム風/トレカ風/ネオン風/ダーク風/ポップ風/パステル風/
//! チケット風/ノート風/ペアハート風/ゴールド縦書き風/和風縦書き風/小説風/
//! グラスカード風) のテスト。
//!
//! Discord に接続せず、生成したテスト用アバターで各レンダラが 1200x675 の
//! PNG を返すこと、prefs の format の扱い (既定はランダム)、ランダム解決で
//! LINE/ペアが選ばれないこと、LINE の返信チェーン収集 (最大4件・時系列順・循環防止)、
//! LINE のメディア合成 (写真/スタンプ/カスタム絵文字) を確認する。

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
fn __xlate_glob_match(__pat: &str, __name: &str) -> bool {
    let __p: Vec<char> = __pat.chars().collect();
    let __n: Vec<char> = __name.chars().collect();
    fn __m(__p: &[char], __n: &[char]) -> bool {
        if __p.is_empty() {
            return __n.is_empty();
        }
        match __p[0] {
            '*' => {
                for __i in 0..=__n.len() {
                    if __m(&__p[1..], &__n[__i..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__n.is_empty() && __m(&__p[1..], &__n[1..]),
            '[' => {
                if __n.is_empty() {
                    return false;
                }
                let mut __i = 1usize;
                let __neg = __i < __p.len() && (__p[__i] == '!' || __p[__i] == '^');
                if __neg {
                    __i += 1;
                }
                let mut __matched = false;
                let mut __first = true;
                while __i < __p.len() && (__p[__i] != ']' || __first) {
                    __first = false;
                    if __i + 2 < __p.len() && __p[__i + 1] == '-' && __p[__i + 2] != ']' {
                        if __p[__i] <= __n[0] && __n[0] <= __p[__i + 2] {
                            __matched = true;
                        }
                        __i += 3;
                    } else {
                        if __p[__i] == __n[0] {
                            __matched = true;
                        }
                        __i += 1;
                    }
                }
                if __i >= __p.len() {
                    return __n[0] == '[' && __m(&__p[1..], &__n[1..]);
                }
                (__matched != __neg) && __m(&__p[__i + 1..], &__n[1..])
            }
            __c => !__n.is_empty() && __n[0] == __c && __m(&__p[1..], &__n[1..]),
        }
    }
    __m(&__p, &__n)
}
fn __xlate_glob(
    __base: &std::path::Path,
    __pat: &str,
    __recursive: bool,
) -> Vec<std::path::PathBuf> {
    fn __walk(__dir: &std::path::Path, __parts: &[&str], __out: &mut Vec<std::path::PathBuf>) {
        if __parts.is_empty() {
            return;
        }
        let __head = __parts[0];
        if __head == "**" {
            __walk(__dir, &__parts[1..], __out);
            if let Ok(__rd) = std::fs::read_dir(__dir) {
                for __e in __rd.flatten() {
                    if __e.path().is_dir() {
                        __walk(&__e.path(), __parts, __out);
                    }
                }
            }
            return;
        }
        if let Ok(__rd) = std::fs::read_dir(__dir) {
            for __e in __rd.flatten() {
                let __name = __e.file_name().to_string_lossy().into_owned();
                if __xlate_glob_match(__head, &__name) {
                    if __parts.len() == 1 {
                        __out.push(__e.path());
                    } else if __e.path().is_dir() {
                        __walk(&__e.path(), &__parts[1..], __out);
                    }
                }
            }
        }
    }
    let mut __out = Vec::new();
    if __recursive {
        let mut __parts: Vec<&str> = vec!["**"];
        __parts.extend(__pat.split('/'));
        __walk(__base, &__parts, &mut __out);
    } else {
        let __parts: Vec<&str> = __pat.split('/').collect();
        __walk(__base, &__parts, &mut __out);
    }
    __out
}

// import asyncio (mapped)

// import io (mapped)

// import json (mapped)

// import os (mapped)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_miq_formats.py:18:0)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (tests/test_miq_formats.py:26:0)

// project import `core.general.entry` resolved via crate::

// UNIMPLEMENTED: function `_avatar_bytes` has unannotated parameter(s): color (tests/test_miq_formats.py:31:0)

// UNIMPLEMENTED: return type of `_font_path` cannot be determined uniquely from its return statements (tests/test_miq_formats.py:41:0)

// UNIMPLEMENTED: function `_entry` has unannotated parameter(s): name, text, author_key, minute, avatar (tests/test_miq_formats.py:46:0)

// UNIMPLEMENTED: class MiqRendererTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:56:0)

// UNIMPLEMENTED: class MiqFormatPrefsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:128:0)

// UNIMPLEMENTED: class MiqResolveFormatTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:196:0)

// UNIMPLEMENTED: class MiqNewRendererTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:240:0)

// UNIMPLEMENTED: class MiqExtraRendererTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:285:0)

// UNIMPLEMENTED: class MiqMoreFormatsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:389:0)

// UNIMPLEMENTED: class MiqHiddenVariationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:560:0)

// UNIMPLEMENTED: class MiqAgoOverlayTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:593:0)

// UNIMPLEMENTED: function `_solid_bytes` has unannotated parameter(s): color, size (tests/test_miq_formats.py:664:0)

// UNIMPLEMENTED: function `_has_color` has unannotated parameter(s): img, color (tests/test_miq_formats.py:671:0)

// UNIMPLEMENTED: class MiqLineMediaTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:677:0)

// UNIMPLEMENTED: class _FakeAuthor: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:770:0)

// UNIMPLEMENTED: class _FakeReference: field `message_id` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:777:0)

// UNIMPLEMENTED: class _FakeMessage: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:784:0)

// UNIMPLEMENTED: class MiqLineChainTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:795:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_miq_formats.py:845:0)

// project import `core.general.miq.miq` resolved via crate::

// project import `core.general.miq.miq_line` resolved via crate::

// project import `core.general.miq.miq_styles` resolved via crate::

// UNIMPLEMENTED: class MiqFontPathRegressionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:852:0)

// UNIMPLEMENTED: class MiqBundledOnlyRenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:911:0)

// UNIMPLEMENTED: import `types` has runtime use (_SimpleNamespace) and is not erased (tests/test_miq_formats.py:983:0)

// UNIMPLEMENTED: class _FakeCogForRegen: inheritance from g.MiqMixin is not supported in v1 (tests/test_miq_formats.py:986:0)

// UNIMPLEMENTED: class MiqRegenerateDispatchTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:1015:0)

// UNIMPLEMENTED: class _FakeViewMessage: field `edits` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1110:0)

// UNIMPLEMENTED: class _FakeInteractionResponse: field `messages` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1122:0)

// UNIMPLEMENTED: class _FakeInteractionFollowup: field `messages` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1134:0)

// UNIMPLEMENTED: class _FakeInteraction: field `user` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1142:0)

// UNIMPLEMENTED: class _FakeChannel: field `_target` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1151:0)

// UNIMPLEMENTED: class _FakeBotForOutput: field `_channel` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1162:0)

// UNIMPLEMENTED: class _FakeCogForOutputView: field `bot` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1170:0)

// UNIMPLEMENTED: class MiqOutputViewTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_miq_formats.py:1183:0)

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
    if !sys.path.contains(&ROOT) {
        {
            let _ = 0;
            let _ = ROOT;
        };
    }
    let mut _AGO_DIR = std::path::PathBuf::from(g.__file__)
        .canonicalize()
        .unwrap_or_else(|_| std::path::PathBuf::from(g.__file__).clone())
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .to_path_buf()
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .to_path_buf()
        .join("assets")
        .join("miq_ago");
    let mut _AGO_PRESENT = _AGO_DIR.is_dir()
        && ((__xlate_glob(&_AGO_DIR, &"ago_*.png", false)
            .iter()
            .cloned()
            .collect::<Vec<_>>())
        .len() as i64)
            == 5;
    let mut _needs_ago_assets =
        unittest.skipUnless(_AGO_PRESENT, "アゴアセット未配置のためスキップ");
    unittest.main();
}
