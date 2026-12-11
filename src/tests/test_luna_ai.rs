//! Tests for the Luna AI server-assist feature (channel-resident persona).

use std::path::PathBuf;

use serde_json::Value;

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

// import asyncio (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_luna_ai.py:9:0)

// import datetime (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_luna_ai.py:11:0)

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_luna_ai.py:18:0)

pub use crate::core::support::server_assist::discover_features;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): update_settings (tests/test_luna_ai.py:19:0)

// project import `core.support.server_assist.features` resolved via crate::

// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_luna_ai.py:21:0)

// UNIMPLEMENTED: function `fake_message` has unannotated parameter(s): content, name, bot, webhook_id, channel_id, guild_id (tests/test_luna_ai.py:24:0)

// UNIMPLEMENTED: class NormalizeSettingsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:40:0)

// UNIMPLEMENTED: class CustomPersonaTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:65:0)

// UNIMPLEMENTED: class ClassifyMessageTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:96:0)

// UNIMPLEMENTED: class GateStateTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:128:0)

// UNIMPLEMENTED: class SplitResponseTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:153:0)

// UNIMPLEMENTED: class PersonaPromptTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:177:0)

// UNIMPLEMENTED: class RagCorpusTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:194:0)

// UNIMPLEMENTED: class RagSearchTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:210:0)

// UNIMPLEMENTED: class MemoryPureTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:236:0)

// UNIMPLEMENTED: class LunaSettingsStoreTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_luna_ai.py:307:0)

// UNIMPLEMENTED: class FakeWebhook: field `name` has no usable type annotation (from the __init__ parameter) (tests/test_luna_ai.py:411:0)

// UNIMPLEMENTED: class FakeTextChannel: field `_webhooks` has no usable type annotation (from the __init__ parameter) (tests/test_luna_ai.py:423:0)

// UNIMPLEMENTED: class IconTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_luna_ai.py:438:0)

// UNIMPLEMENTED: class ReplyProbabilityTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:512:0)

// UNIMPLEMENTED: class PersonaKeyTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:544:0)

// UNIMPLEMENTED: class FakePostgrestQuery: field `store` has no usable type annotation (from the __init__ parameter) (tests/test_luna_ai.py:591:0)

pub struct FakePostgrestClient {
    pub store: Value,
}
impl FakePostgrestClient {
    pub fn new() -> Self {
        Self {
            store: serde_json::json!({}),
        }
    }
    // UNIMPLEMENTED: function `table` has unannotated parameter(s): name (tests/test_luna_ai.py:639:4)
}

// UNIMPLEMENTED: class PersonaMemoryDbTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:643:0)

// UNIMPLEMENTED: class SpeakerAttributionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:676:0)

// UNIMPLEMENTED: class WebSearchCueTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:737:0)

// UNIMPLEMENTED: class WebSearchFetchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_luna_ai.py:767:0)

// UNIMPLEMENTED: class SanitizeOutputTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:791:0)

// UNIMPLEMENTED: class SpeakerNameSanitizeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:815:0)

// UNIMPLEMENTED: class GuardPromptTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:839:0)

// UNIMPLEMENTED: class SendSanitizeTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_luna_ai.py:863:0)

// UNIMPLEMENTED: class SlimContextTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:875:0)

pub struct FakeLoadingMessage {
    pub deleted: bool,
}
impl FakeLoadingMessage {
    pub fn new() -> Self {
        Self { deleted: false }
    }
    pub async fn delete(&self) {
        self.deleted = true;
    }
}

pub struct FakeLoadingChannel {
    pub id: i64,
}
impl FakeLoadingChannel {
    pub fn new(channel_id: i64) -> Self {
        // UNIMPLEMENTED: annotated assignment target is unsupported (tests/test_luna_ai.py:907:8)
        // UNIMPLEMENTED: annotated assignment target is unsupported (tests/test_luna_ai.py:908:8)
        Self { id: channel_id }
    }
    // UNIMPLEMENTED: function `send` has unannotated parameter(s): content (tests/test_luna_ai.py:910:4)
}

// UNIMPLEMENTED: class LoadingPlaceholderTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_luna_ai.py:917:0)

// UNIMPLEMENTED: class LoggerLevelTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:972:0)

// UNIMPLEMENTED: class ModelSelectionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_luna_ai.py:981:0)

// UNIMPLEMENTED: class KiosapiTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_luna_ai.py:999:0)

// UNIMPLEMENTED: class ChatTextTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_luna_ai.py:1048:0)

// UNIMPLEMENTED: class _FakeSarashinaContent: field `_lines` has no usable type annotation (from the __init__ parameter) (tests/test_luna_ai.py:1074:0)

// UNIMPLEMENTED: class FakeSarashinaResponse: field `status` has no usable type annotation (from the __init__ parameter) (tests/test_luna_ai.py:1086:0)

pub struct FakeSarashinaSession {}
impl FakeSarashinaSession {
    fn __classvar_responses() -> Vec<String> {
        static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        DATA.get_or_init(|| vec![]).clone()
    }
    fn __classvar_captured() -> Vec<String> {
        static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        DATA.get_or_init(|| vec![]).clone()
    }
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): timeout (tests/test_luna_ai.py:1107:4)
    pub async fn __aenter__(&self) -> FakeSarashinaSession {
        self
    }
    pub async fn __aexit__(&self, exc: Vec<Value>) -> bool {
        false
    }
    // UNIMPLEMENTED: function `post` has unannotated parameter(s): url, headers, json (tests/test_luna_ai.py:1116:4)
}

// UNIMPLEMENTED: class SarashinaTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_luna_ai.py:1131:0)

// UNIMPLEMENTED: class DeepaiTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_luna_ai.py:1372:0)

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
    let mut SARASHINA_ENV_POP = ("SARASHINA_API_KEY",)
        + (2..11)
            .collect::<Vec<i64>>()
            .into_iter()
            .map(|i| format!("SARASHINA_API_KEY_{}", i))
            .iter()
            .cloned()
            .collect::<Vec<_>>()
        + (
            "SARASHINA_API_KEYS",
            "SARASHINA_BASE_URL",
            "LUNA_AI_MODEL",
            "LUNA_AI_INTEGRATION_MODEL",
        );
    unittest.main();
}
