//! DeepAI Code を限定的なチャット経路として呼び出す。
//!
//! DeepAI Code は公式の画像/動画 API とは別系統で、デスクトップアプリ向けの
//! `https://api.deepai.org/deepai_code` エンドポイントを使う。認証は
//! `Authorization` ではなく `Api-Key` ヘッダで、毎日の無料枠 (Theos) の付与には
//! マシン指紋ヘッダが必要になる（プロトコル実測: magpie-deepaicode の
//! PROTOCOL.md、2026-11 時点）。
//!
//! このモジュールは OmniRush と同じ「独立ルート」方式で、`AI_PROVIDER_ORDER`
//! の自動切替には組み込まない。モデルは固定リストを持たず、キーが設定されて
//! いる時だけ上流の目録を動的取得する。
//!
//! AGO に載せるのは free ティア（Theos を消費しない、`theosPerRequest` が 0）の
//! モデルだけという方針のため、目録のパース段で premier モデルを除外し、
//! 実行段でも free でないモデルは上流へ送らずに弾く。

use std::collections::HashMap;

#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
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

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (core/general/ai/ai_deepai_code.py:19:0)

// import logging (mapped)

// import os (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `secrets` has no Rust mapping (core/general/ai/ai_deepai_code.py:23:0)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/ai/ai_deepai_code.py:26:0)

pub const BASE_URL: &str = "https://api.deepai.org";

pub const PREFIX: &str = "deepaicode::";

pub const DEFAULT_MODEL: &str = "muse-ember";

pub fn configured_default_model() -> String {
    {
        let __v = (std::env::var(&"DEEPAI_DEFAULT_MODEL")
            .unwrap_or_else(|_| DEFAULT_MODEL.to_string())
            .trim()
            .to_string())
        .clone();
        if !__v.is_empty() {
            __v
        } else {
            DEFAULT_MODEL
        }
    }
}

pub fn default_prefixed_model() -> String {
    format!("{}{}", PREFIX, configured_default_model())
}

pub const USER_AGENT: &str = "AGO-BOT/deepai-code-route";

pub const MAX_PROMPT_CHARS: i64 = 32000;

pub const LANE_CANDIDATES: (&str, &str, &str, &str, &str, &str, &str) =
    ("4", "5", "6", "8", "12", "3", "2");

pub const _SYSTEM_FALLBACK: &str =
    "あなたはDiscord上の親切なアシスタントです。日本語で簡潔かつ正確に回答してください。";

// UNIMPLEMENTED: class DeepAICodeError: inheritance from RuntimeError is not supported in v1 (core/general/ai/ai_deepai_code.py:59:0)

// UNIMPLEMENTED: class DeepAICodeAuthError: inheritance from DeepAICodeError is not supported in v1 (core/general/ai/ai_deepai_code.py:63:0)

// UNIMPLEMENTED: class DeepAICodeModelNotAllowedError: inheritance from DeepAICodeError is not supported in v1 (core/general/ai/ai_deepai_code.py:67:0)

// UNIMPLEMENTED: class DeepAICodeBusy: inheritance from DeepAICodeError is not supported in v1 (core/general/ai/ai_deepai_code.py:71:0)

pub fn api_key() -> String {
    {
        let __v = (std::env::var(&"DEEPAI_CODE_API_KEY")
            .unwrap_or_else(|_| "".to_string())
            .trim()
            .to_string())
        .clone();
        if !__v.is_empty() {
            __v
        } else {
            std::env::var(&"DEEPAI_API_KEY")
                .unwrap_or_else(|_| "".to_string())
                .trim()
                .to_string()
        }
    }
}

pub fn _base_url() -> String {
    {
        let __v = ({
            let __chars = "/";
            std::env::var(&"DEEPAI_CODE_BASE_URL")
                .unwrap_or_else(|_| BASE_URL.to_string())
                .trim()
                .to_string()
                .trim_end_matches(|__c: char| __chars.contains(__c))
                .to_string()
        })
        .clone();
        if !__v.is_empty() {
            __v
        } else {
            BASE_URL
        }
    }
}

pub fn _raw_machine_id() -> String {
    for path in ("/sys/class/dmi/id/product_uuid", "/etc/machine-id").into_iter() {
        // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/general/ai/ai_deepai_code.py:94:8)
        if value {
            return value;
        }
    }
    "".to_string()
}

pub fn machine_fingerprint() -> String {
    let mut raw = _raw_machine_id()
        .split_whitespace()
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>()
        .join("")
        .to_lowercase();
    if !(!(raw).is_empty()) {
        return "".to_string();
    }
    hashlib.sha256(raw.as_bytes().to_vec()).hexdigest()
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/ai/ai_deepai_code.py:114:0)

// UNIMPLEMENTED: function `ensure_system_message` has unannotated parameter(s): messages (core/general/ai/ai_deepai_code.py:129:0)

pub fn _retry_after(value: Option<String>) -> f64 {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (seconds) escape into enclosing scope (core/general/ai/ai_deepai_code.py:141:4)
    (1.0).max(std::cmp::min(seconds, 30.0))
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/ai/ai_deepai_code.py:148:0)

// UNIMPLEMENTED: function `_raise_for_status` has unannotated parameter(s): payload (core/general/ai/ai_deepai_code.py:167:0)

// UNIMPLEMENTED: function `_resolve_lane` has unannotated parameter(s): session (core/general/ai/ai_deepai_code.py:196:0)

// UNIMPLEMENTED: function `_models_with_lane` has unannotated parameter(s): session (core/general/ai/ai_deepai_code.py:213:0)

// UNIMPLEMENTED: function `_is_free` has unannotated parameter(s): theos_per_request (core/general/ai/ai_deepai_code.py:226:0)

// UNIMPLEMENTED: function `_parse_models` has unannotated parameter(s): payload (core/general/ai/ai_deepai_code.py:239:0)

// UNIMPLEMENTED: function fetch_models: return type annotation has no Rust equivalent in v1 (core/general/ai/ai_deepai_code.py:275:0)

pub async fn model_choices() -> Vec<HashMap<String, String>> {
    if !(!(api_key()).is_empty()) {
        return vec![];
    }
    // UNIMPLEMENTED: except handler for unmodeled exception `DeepAICodeError` is unsupported (inheritance hierarchy cannot be verified statically) (core/general/ai/ai_deepai_code.py:296:4)
    models
        .into_iter()
        .map(|model| {
            HashMap::from([
                ("id".to_string(), format!("{}{}", PREFIX, model["id"])),
                (
                    "name".to_string(),
                    format!("DeepAI Code · {}", model["name"]),
                ),
            ])
        })
        .collect::<Vec<_>>()
}

pub fn model_name(model_id: Option<String>) -> String {
    let mut bare = {
        let __v = (model_id).clone();
        if __v.is_some() {
            __v
        } else {
            ""
        }
    }
    .removeprefix(PREFIX);
    for model in _models_cache {
        if model["id"] == bare {
            return format!("{}", model["name"]);
        }
    }
    bare || !("DeepAI Code").is_empty()
}

pub fn supports_images(model_id: String) -> bool {
    let mut bare = {
        let __v = (model_id).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    }
    .removeprefix(PREFIX);
    _models_cache
        .into_iter()
        .any(|model| *model["id"] == bare && *model.get("supports_images"))
}

pub fn supports_reasoning_efforts(model_id: String) -> Vec<String> {
    vec![]
}

pub async fn _ensure_free_model(bare: String) {
    let mut models = _models_cache || (fetch_models()).await;
    if !(models) {
        __xlate_raise("DeepAICodeError", format!("{}", "DeepAI Codeのモデル一覧を確認できないため、実行できませんでした。しばらくしてから再試行してください。"));
    }
    let mut r#match = models
        .into_iter()
        .filter(|model| model["id"] == bare)
        .map(|model| model)
        .into_iter()
        .next()
        .unwrap_or(());
    if r#match.is_none() || !(r#match.get("free")) {
        __xlate_raise("DeepAICodeModelNotAllowedError", format!("{}", format!("モデル `{}` は AGO では使えません。DeepAI Code は free ティア（Theos を消費しない）モデルだけ利用できます。`/general` の「チャットAIモデルを設定」で選び直してください。", bare)));
    }
}

// UNIMPLEMENTED: function fetch_theos: return type annotation has no Rust equivalent in v1 (core/general/ai/ai_deepai_code.py:350:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/ai/ai_deepai_code.py:361:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/ai/ai_deepai_code.py:408:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.general.ai.ai_deepai_code");
        let mut TIMEOUT = aiohttp.ClientTimeout();
        let mut _INSTANCE_ID = secrets.token_hex(16);
        let mut _lane_version: Option<String> = ();
        // UNIMPLEMENTED: annotated assignment `_models_cache` has an unsupported type annotation (core/general/ai/ai_deepai_code.py:56:0)
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
