//! judgement と judge_comment の両機能がロードできることの回帰テスト。
//!
//! 両モジュールが同名の ``JudgeCog`` クラスを定義していたため、discord.py の
//! cog 名一意性チェック（ClientException: Cog named 'JudgeCog' already loaded）に
//! 引っかかり、後から読み込まれた方が常時ロード失敗していた（どちらが死ぬかは
//! os.listdir の順序依存）。judge_comment 側を ``JudgeCommentCog`` に改名したので、
//! 読み込み順序によらず両機能が共存できることを確認する。
//!
//! judgement はラズパイにだけ入っている ``needle`` に依存する。無い環境では
//! import 用の最小スタブを差し込んでテストする（実物がある環境ではそちらを使う）。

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

// import asyncio (mapped)

// UNIMPLEMENTED: import `importlib` has no Rust mapping (tests/test_judge_cog_collision.py:13:0)

// UNIMPLEMENTED: import `importlib.util` has no Rust mapping (tests/test_judge_cog_collision.py:14:0)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_judge_cog_collision.py:17:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_judge_cog_collision.py:18:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_judge_cog_collision.py:33:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_judge_cog_collision.py:34:0)

pub fn _install_needle_stub() -> bool {
    if importlib.util.find_spec("needle").is_some() {
        return false;
    }
    let mut stub = todo!("UNIMPLEMENTED: `types.ModuleType()` has no Rust equivalent");
    stub.extract = || ();
    // UNIMPLEMENTED: assignment target is unsupported (tests/test_judge_cog_collision.py:43:4)
    true
}

// UNIMPLEMENTED: class JudgeCogCollisionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_judge_cog_collision.py:47:0)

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
    for (name, value) in HashMap::from([
        ("BOT_API_BASE_URL".to_string(), "http://127.0.0.1:8787"),
        ("BOT_API_KEY".to_string(), "dummy-key"),
        ("GROQ_API_KEY".to_string(), "dummy-key"),
        ("GEMINI_API_KEY".to_string(), "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        {
            let __k = name.to_string();
            let __d = value.to_string();
            match std::env::var(&__k) {
                Ok(__v) => __v,
                Err(_) => {
                    std::env::set_var(&__k, &__d);
                    __d
                }
            }
        };
    }
    unittest.main();
}
