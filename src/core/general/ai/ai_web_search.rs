//! DeepAI Code の tool calling と Web 検索 RAG を接続する処理。
//!
//! 旧 core/general/ai_tools/ai_tools.py から移設したもの。推論は
//! ai_deepai_code.chat_completion（tools 対応）経由に変わり、
//! reasoning_effort は DeepAI Code では送らない。

use std::collections::HashMap;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
}
fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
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
        std::panic::set_hook(std::boxed::Box::new(move |info| {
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
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.rsplit('.').next().unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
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
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
}

// from __future__ import annotations (compile-time only)

// import json (mapped)

// typing import (Any) (erased)

// project import `core.general` resolved via crate::

// project import `core.general.ai` resolved via crate::

pub fn __data_WEB_SEARCH_TOOL() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::Value::Object(vec![(("type").to_string(), serde_json::to_value(&("function")).unwrap()), (("function").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("web_search")).unwrap()), (("description").to_string(), serde_json::to_value(&("最新情報、時事情報、変化する仕様、外部ページの内容が必要な場合にWeb検索する。検索結果のURLを最終回答の根拠として示す。")).unwrap()), (("parameters").to_string(), (serde_json::Value::Object(vec![(("type").to_string(), serde_json::to_value(&("object")).unwrap()), (("properties").to_string(), (serde_json::Value::Object(vec![(("query").to_string(), (serde_json::Value::Object(vec![(("type").to_string(), serde_json::to_value(&("string")).unwrap()), (("description").to_string(), serde_json::to_value(&("検索エンジンに渡す具体的な検索語")).unwrap())].into_iter().collect())).clone()), (("max_results").to_string(), (serde_json::Value::Object(vec![(("type").to_string(), serde_json::to_value(&("integer")).unwrap()), (("minimum").to_string(), serde_json::to_value(&(1)).unwrap()), (("maximum").to_string(), serde_json::to_value(&(5)).unwrap()), (("default").to_string(), serde_json::to_value(&(3)).unwrap())].into_iter().collect())).clone())].into_iter().collect())).clone()), (("required").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("query").to_string())])).unwrap()), (("additionalProperties").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone())].into_iter().collect())).clone())].into_iter().collect()))
}

pub async fn answer_with_web_search(
    messages: Vec<Value>,
    model: Option<String>,
    max_tokens: i64,
) -> (String, Vec<HashMap<String, String>>) {
    let mut resolved_model = {
        let __v = (model).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            crate::core::general::ai::ai_deepai_code::default_prefixed_model()
        }
    };
    let mut working_messages = messages.iter().cloned().collect::<Vec<_>>();
    let mut sources: Vec<HashMap<String, String>> = Vec::<HashMap<String, String>>::new();
    let mut retrieved_contexts: Vec<String> = Vec::<String>::new();
    fn message_content(message: &Value) -> String {
        let mut content = __get(&message, "content");
        if (content.is_array()) {
            return (content
                .as_array()
                .unwrap()
                .clone()
                .iter()
                .cloned()
                .filter(|part| {
                    (part.is_object())
                        && std::collections::HashSet::from([
                            "text".to_string(),
                            "output_text".to_string(),
                        ])
                        .contains(&__get(&part, "type"))
                })
                .map(|part| format!("{}", __get_str(&part, "text", ""))))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();
        }
        __str_of(&{
            let __v = (content).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::String(("").to_string())
            }
        })
        .trim()
        .to_string()
    }
    async fn final_answer() -> String {
        let mut context = __xlate_slice_str(
            &retrieved_contexts.join("\n\n"),
            None,
            Some(18000 as i64),
            None,
        );
        let mut fallback_messages = (messages.iter().cloned().collect::<Vec<_>>()).iter().cloned().chain((vec![serde_json::Value::Object(vec![(("role").to_string(), serde_json::to_value(&("system")).unwrap()), (("content").to_string(), serde_json::to_value(&("検索処理は完了しています。検索結果を根拠として、必ず回答本文を日本語で生成してください。ツール呼び出しは追加せず、参照URLも含めてください。")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("role").to_string(), serde_json::to_value(&("user")).unwrap()), (("content").to_string(), serde_json::to_value(&(format!("以下はWeb検索で取得した参考資料です。内容を根拠として回答してください。\n{}", context))).unwrap())].into_iter().collect())]).iter().cloned()).collect::<Vec<_>>();
        let mut r#final = (crate::core::general::ai::ai_deepai_code::chat_completion(
            resolved_model,
            fallback_messages,
            max_tokens,
            { None },
            { None },
            { None },
        ))
        .await;
        let mut message = __get_or(
            &(__get_or(
                &r#final,
                "choices",
                serde_json::to_value(
                    &(vec![serde_json::Value::Object(vec![].into_iter().collect())]),
                )
                .unwrap(),
            ))
            .get((0) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone(),
            "message",
            serde_json::Value::Object(vec![].into_iter().collect()),
        );
        message_content(&(message))
    }
    for _ in 0..2 {
        let mut data = (crate::core::general::ai::ai_deepai_code::chat_completion(
            resolved_model,
            working_messages,
            max_tokens,
            { None },
            Some(vec![__data_WEB_SEARCH_TOOL()]),
            Some("auto".to_string()),
        ))
        .await;
        let mut message = __get_or(
            &(__get_or(
                &data,
                "choices",
                serde_json::to_value(
                    &(vec![serde_json::Value::Object(vec![].into_iter().collect())]),
                )
                .unwrap(),
            ))
            .get((0) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone(),
            "message",
            serde_json::Value::Object(vec![].into_iter().collect()),
        );
        let mut tool_calls = {
            let __v = (__get(&message, "tool_calls")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(vec![])).unwrap()
            }
        };
        if !(__truthy(&(tool_calls))) {
            let mut content = message_content(&(message));
            if !(content).is_empty() {
                return (content, sources);
            }
            if !(sources).is_empty() {
                return ((final_answer()).await, sources);
            }
            return ("".to_string(), sources);
        }
        working_messages.push(message.clone());
        for call in {
            let __v = (tool_calls);
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        } {
            let mut function = {
                let __v = (__get(&call, "function")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                }
            };
            let mut result: Value = serde_json::Value::Null;
            if __get(&function, "name").as_str() != Some("web_search") {
                result = serde_json::Value::Object(
                    vec![(
                        ("error").to_string(),
                        serde_json::to_value(&("許可されていないツールです。")).unwrap(),
                    )]
                    .into_iter()
                    .collect(),
                );
            } else {
                // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (arguments, documents, max_results, query) escape into enclosing scope (core/general/ai/ai_web_search.py:110:16)
            }
            working_messages.push(serde_json::Value::Object(
                vec![
                    (
                        ("role").to_string(),
                        serde_json::to_value(&("tool")).unwrap(),
                    ),
                    (
                        ("tool_call_id").to_string(),
                        serde_json::to_value(&(__get_str(&call, "id", "web_search"))).unwrap(),
                    ),
                    (
                        ("content").to_string(),
                        serde_json::to_value(&(serde_json::to_string(&result).unwrap())).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
    }
    ((final_answer()).await, sources)
}

fn main() {}
