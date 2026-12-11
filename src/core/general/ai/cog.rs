//! !ai  のチャットモデルを呼び出す機能。バグが多すぎてつかれたんだよー(ちいかわ)

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        if lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import dataclasses (mapped)

// import io (mapped)

// import json (mapped)

// import logging (mapped)

// import re (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/general/ai/cog.py:12:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/general/ai/cog.py:13:0)

// project import `core.general.ai` resolved via crate::

pub fn _resolve_preferred(saved: Option<String>) -> String {
    let mut preferred = {
        let __v = (saved).clone();
        if __v.is_some() {
            __v
        } else {
            ""
        }
    }
    .strip();
    if !(preferred) {
        return crate::core::general::ai::ai_deepai_code::default_prefixed_model();
    }
    if preferred == crate::core::general::ai::ai_provider_router::AUTO_MODEL
        || preferred.contains(&"::")
    {
        return preferred;
    }
    crate::core::general::ai::ai_deepai_code::default_prefixed_model()
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/ai/cog.py:35:0)

pub const HISTORY_AUTO_DEFAULT: i64 = 10;

pub const HISTORY_AUTO_MAX: i64 = 50;

pub const HISTORY_JUDGE_PROMPT: &str = "あなたはDiscord Botの前処理です。ユーザーの依頼に答えるために、このチャンネルの直近の会話履歴が必要かだけを判定してください。\n必要な例: 「さっきの」「これ」「上の」「この会話」「要約して」「続き」「他の人の発言への返答」など、依頼文だけでは内容が特定できない場合。\n不要な例: 一般知識の質問、依頼文だけで完結する翻訳・計算・文章作成など。\n出力は次の形式のJSONのみ（説明文やコードフェンスは付けない）: {\"history\": true, \"count\": 5〜50の整数} または {\"history\": false}";

pub const HISTORY_JUDGE_TIMEOUT: i64 = 30;

// UNIMPLEMENTED: function _first_json_object: return type annotation has no Rust equivalent in v1 (core/general/ai/cog.py:78:0)

// UNIMPLEMENTED: function `_as_bool` has unannotated parameter(s): value (core/general/ai/cog.py:121:0)

pub fn _parse_history_decision(text: String) -> i64 {
    let mut raw = {
        let __v = (text).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    };
    let mut data = _first_json_object(raw);
    if data.is_some() {
        if _as_bool(data.get("history")) != true {
            return 0;
        }
        let mut count_value = data.get("count", HISTORY_AUTO_DEFAULT);
    } else if _HISTORY_TRUE_RE.search(raw) {
        let mut count_match = _HISTORY_COUNT_RE.search(raw);
        let mut count_value = if count_match {
            (count_match.group(1) as i64)
        } else {
            HISTORY_AUTO_DEFAULT
        };
    } else if _JUDGE_NEGATIVE_RE.search(raw) {
        return 0;
    } else if _JUDGE_POSITIVE_RE.search(raw) {
        let mut count_value = HISTORY_AUTO_DEFAULT;
    } else {
        return 0;
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (count) escape into enclosing scope (core/general/ai/cog.py:159:4)
    std::cmp::max(1, std::cmp::min(count, HISTORY_AUTO_MAX))
}

// UNIMPLEMENTED: function `_judge_history` has unannotated parameter(s): ask (core/general/ai/cog.py:166:0)

// UNIMPLEMENTED: function `_with_history` has unannotated parameter(s): options (core/general/ai/cog.py:190:0)

// UNIMPLEMENTED: class AICog: inheritance from commands.Cog is not supported in v1 (core/general/ai/cog.py:198:0)

// UNIMPLEMENTED: class AiChatPromptModal: inheritance from discord.ui.Modal is not supported in v1 (core/general/ai/cog.py:553:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/general/ai/cog.py:580:0)

pub fn main() {
    let mut logger = __XlateLogger::new("core.general.ai.cog");
    let mut _HISTORY_TRUE_RE = re.compile(
        "\"history\"\\s*:\\s*(?:\"true\"|true|1)(?![\\w.])",
        re.IGNORECASE,
    );
    let mut _HISTORY_COUNT_RE = re.compile("\"count\"\\s*:\\s*\"?(\\d{1,3})");
    let mut _HISTORY_HINT_RE = re.compile("さっき|先ほど|この会話|このチャンネル|会話履歴|チャット履歴|続き|要約|まとめ|振り返|これまでの|今までの|他の人の発言");
    let mut _JUDGE_NEGATIVE_RE =
        re.compile("不要|必要ありません|必要ない|必要ではあり?ません|いりません");
    let mut _JUDGE_POSITIVE_RE = re.compile("必要");
}
